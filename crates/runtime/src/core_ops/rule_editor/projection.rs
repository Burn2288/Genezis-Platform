//! DEV-34 Wave 2 (S4 ownership): `CR-09.rule.list.v1` (Frozen D2 paged rule list)
//! and `CR-09.rule.projection.v1` (read-only Rule Editor workspace snapshot).
//!
//! Security & architectural invariants:
//! - Strictly rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`).
//! - Role-free capability evaluation via `authz::{require_rule_capability,
//!   permitted_actions_for_subject}`; foreign tenants fail closed with `404 NOT_FOUND`.
//! - `CR-09.rule.list.v1` emits the exact 2 closed Frozen D2 keys (`items`, `next_cursor`)
//!   with exact 3-key items (`rule_id`, `version`, `state`).
//! - Strictly filters resources, rules, sample events, and audit entries to `tenant_id`.
//! - Uses caller-supplied UTC `ctx.now_secs` only; zero ambient clock calls, zero let-chains,
//!   zero reserved Rust 2024 `gen` identifiers, strictly ASCII English strings.

use super::{
    RuleEditorContext, RuleEditorError, RuleEditorOutcome, RuleEditorSecurityReferencesInput,
    RuleEditorWireScope, authz, ensure_not_bootstrap, format_utc_rfc3339, wrap_ok,
    model::{
        RuleAuditEntry, RuleEditorCapability, RuleEditorState, RuleRecord, RuleSampleEvent,
        RuleVersionRecord, is_valid_opaque_id,
    },
};
use crate::{
    authority::model::AuthorityState,
    core_ops::{
        entry::model::{
            EntryControlState, RESOURCE_ALPHA_PRIMARY, RESOURCE_BETA_PRIMARY, ResourceEntryMeta,
        },
        management_ops::ManagementOpsState,
    },
};
use serde::Deserialize;
use serde_json::{Value, json};

const DEFAULT_PAGE_LIMIT: usize = 50;
const MAX_PAGE_LIMIT: usize = 100;

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct PageInput {
    #[serde(default)]
    limit: Option<usize>,
    #[serde(default)]
    cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleListInput {
    page: PageInput,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleListRequest {
    request_id: String,
    scope: RuleEditorWireScope,
    input: RuleListInput,
    #[serde(default)]
    security_references: Option<RuleEditorSecurityReferencesInput>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleProjectionInput {
    #[serde(default)]
    resource_id: Option<String>,
    #[serde(default)]
    rule_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleProjectionRequest {
    request_id: String,
    scope: RuleEditorWireScope,
    #[serde(default)]
    input: RuleProjectionInput,
    #[serde(default)]
    security_references: Option<RuleEditorSecurityReferencesInput>,
}

fn parse_cursor_offset(cursor: Option<&str>) -> Result<usize, RuleEditorError> {
    let Some(raw) = cursor else {
        return Ok(0);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(0);
    }
    let numeric = trimmed.strip_prefix("off:").unwrap_or(trimmed);
    numeric.parse::<usize>().map_err(|_| {
        RuleEditorError::invalid_request_field("INVALID_CURSOR", "input.page.cursor", "FORMAT")
    })
}

fn version_to_wire(ver: &RuleVersionRecord) -> Value {
    json!({
        "rule_id": ver.rule_id,
        "version": ver.version,
        "state": ver.state.as_str(),
        "saved_at": format_utc_rfc3339(ver.saved_at_secs),
        "updated_by": ver.updated_by,
        "rolled_back_from_version": ver.rolled_back_from_version,
        "spec": ver.spec_json,
    })
}

fn rule_detail_to_wire(rule: &RuleRecord) -> Value {
    let versions: Vec<Value> = rule.versions.values().map(version_to_wire).collect();
    json!({
        "rule_id": rule.rule_id,
        "resource_id": rule.resource_id,
        "current_version": rule.current_version,
        "latest_state": rule.latest_state.as_str(),
        "published_version": rule.published_version,
        "versions": versions,
    })
}

fn sample_event_to_wire(sample: &RuleSampleEvent) -> Value {
    json!({
        "id": sample.id,
        "tenant_id": sample.tenant_id,
        "resource_id": sample.resource_id,
        "trigger": sample.trigger,
        "event_type": sample.event_type,
        "event_text": sample.event_text,
        "content_type": sample.content_type,
        "fact_kind": sample.fact_kind,
        "fact_count": sample.fact_count,
        "notification_eligible": sample.notification_eligible,
        "is_newcomer": sample.is_newcomer,
        "is_bot": sample.is_bot,
    })
}

fn audit_to_wire(item: &RuleAuditEntry) -> Value {
    json!({
        "id": item.id,
        "at": format_utc_rfc3339(item.at_secs),
        "tenant_id": item.tenant_id,
        "resource_id": item.resource_id,
        "actor_id": item.actor_id,
        "command_id": item.command_id,
        "rule_id": item.rule_id,
        "version": item.version,
        "outcome_state": item.outcome_state,
        "summary": item.summary,
    })
}

/// Handles `CR-09.rule.list.v1` (`rule.read`, read-only paged list).
pub fn handle_rule_list(
    authority: &AuthorityState,
    rule_editor: &RuleEditorState,
    ctx: &RuleEditorContext<'_>,
    req_val: &Value,
) -> Result<RuleEditorOutcome, RuleEditorError> {
    ensure_not_bootstrap(ctx)?;

    let req: RuleListRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| RuleEditorError::invalid_request("INVALID_RULE_LIST_REQUEST"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(RuleEditorError::invalid_request_field(
            "INVALID_REQUEST_ID",
            "request_id",
            "FORMAT",
        ));
    }
    let _sec_refs = &req.security_references;
    let (tenant_id, scope_res_id) = req.scope.require_tenant_scope()?;

    authz::require_rule_capability(
        authority,
        rule_editor,
        &tenant_id,
        ctx.subject_id,
        RuleEditorCapability::RuleRead,
        ctx.now_secs,
    )?;

    let limit = req
        .input
        .page
        .limit
        .unwrap_or(DEFAULT_PAGE_LIMIT)
        .clamp(1, MAX_PAGE_LIMIT);
    let offset = parse_cursor_offset(req.input.page.cursor.as_deref())?;

    let mut matching: Vec<&RuleRecord> = rule_editor
        .rules
        .values()
        .filter(|r| r.tenant_id == tenant_id)
        .filter(|r| match scope_res_id.as_deref() {
            Some(rid) => r.resource_id == rid,
            None => true,
        })
        .collect();
    matching.sort_by(|a, b| a.rule_id.cmp(&b.rule_id));

    let total = matching.len();
    let items: Vec<Value> = matching
        .into_iter()
        .skip(offset)
        .take(limit)
        .map(|r| {
            json!({
                "rule_id": r.rule_id,
                "version": r.current_version.max(1),
                "state": r.latest_state.as_str(),
            })
        })
        .collect();

    let next_cursor = if offset.saturating_add(items.len()) < total {
        Some(format!("off:{}", offset.saturating_add(items.len())))
    } else {
        None
    };

    // Exact 2 closed keys matching `CR-09.rule.list.v1.schema.json` (`additionalProperties: false`).
    let result = json!({
        "items": items,
        "next_cursor": next_cursor,
    });

    Ok(RuleEditorOutcome::read_only(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Handles `CR-09.rule.projection.v1` (`rule.read`, read-only UI workspace snapshot).
pub fn handle_rule_projection(
    authority: &AuthorityState,
    mgmt: &ManagementOpsState,
    entry: &EntryControlState,
    rule_editor: &RuleEditorState,
    ctx: &RuleEditorContext<'_>,
    req_val: &Value,
) -> Result<RuleEditorOutcome, RuleEditorError> {
    with_samples(authority, mgmt, entry, rule_editor, ctx, req_val, &rule_editor.sample_events)
}

pub(super) fn with_samples(
    authority: &AuthorityState,
    mgmt: &ManagementOpsState,
    entry: &EntryControlState,
    rule_editor: &RuleEditorState,
    ctx: &RuleEditorContext<'_>,
    req_val: &Value,
    events: &std::collections::BTreeMap<String, RuleSampleEvent>,
) -> Result<RuleEditorOutcome, RuleEditorError> {
    ensure_not_bootstrap(ctx)?;

    let req: RuleProjectionRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| RuleEditorError::invalid_request("INVALID_RULE_PROJECTION_REQUEST"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(RuleEditorError::invalid_request_field(
            "INVALID_REQUEST_ID",
            "request_id",
            "FORMAT",
        ));
    }
    if let Some(ref rid) = req.input.resource_id {
        if !is_valid_opaque_id(rid) {
            return Err(RuleEditorError::invalid_request_field(
                "INVALID_RESOURCE_ID",
                "input.resource_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref rule_id) = req.input.rule_id {
        if !is_valid_opaque_id(rule_id) {
            return Err(RuleEditorError::invalid_request_field(
                "INVALID_RULE_ID",
                "input.rule_id",
                "FORMAT",
            ));
        }
    }
    let _sec_refs = &req.security_references;
    let (tenant_id, scope_res_id) = req.scope.require_tenant_scope()?;

    authz::require_rule_capability(
        authority,
        rule_editor,
        &tenant_id,
        ctx.subject_id,
        RuleEditorCapability::RuleRead,
        ctx.now_secs,
    )?;

    // Reject cross-tenant explicit rule_id lookups fail-closed with 404.
    if let Some(ref requested_rule_id) = req.input.rule_id {
        if let Some(existing) = rule_editor.rules.get(requested_rule_id) {
            if existing.tenant_id != tenant_id {
                return Err(RuleEditorError::not_found("RULE_NOT_FOUND"));
            }
        }
    }

    // Collect tenant resources strictly scoped to `tenant_id`, ordered by `resource_id`.
    let mut tenant_meta: Vec<&ResourceEntryMeta> = entry
        .resource_meta
        .values()
        .filter(|m| m.tenant_id == tenant_id)
        .collect();
    tenant_meta.sort_by(|a, b| a.resource_id.cmp(&b.resource_id));

    let resources_json: Vec<Value> = tenant_meta
        .iter()
        .map(|meta| {
            let display_name = mgmt
                .resources
                .get(&meta.resource_id)
                .filter(|r| !r.name.is_empty() && r.name.is_ascii())
                .map(|r| r.name.as_str())
                .unwrap_or(meta.resource_id.as_str());
            json!({
                "resource_id": meta.resource_id,
                "name": display_name,
                "resource_type": meta.resource_kind.as_str(),
            })
        })
        .collect();

    // Resolve requested resource_id; fail closed 404 if explicitly requested and absent/foreign.
    let requested_res = req
        .input
        .resource_id
        .as_deref()
        .or(scope_res_id.as_deref());
    let resource_id = match requested_res {
        Some(rid) => {
            let Some(meta) = entry.resource_meta.get(rid) else {
                return Err(RuleEditorError::not_found("RESOURCE_NOT_FOUND"));
            };
            if meta.tenant_id != tenant_id {
                return Err(RuleEditorError::not_found("RESOURCE_NOT_FOUND"));
            }
            rid.to_owned()
        }
        None => {
            let preferred_primary = tenant_meta
                .iter()
                .find(|m| m.resource_id == RESOURCE_ALPHA_PRIMARY)
                .or_else(|| tenant_meta.first())
                .map(|m| m.resource_id.clone());
            match preferred_primary {
                Some(rid) => rid,
                None => {
                    if tenant_id == "proj-beta" {
                        RESOURCE_BETA_PRIMARY.to_owned()
                    } else {
                        RESOURCE_ALPHA_PRIMARY.to_owned()
                    }
                }
            }
        }
    };

    let community_id = entry
        .policies
        .get(&resource_id)
        .map(|p| p.community_id.clone())
        .or_else(|| {
            entry
                .resource_meta
                .get(&resource_id)
                .and_then(|m| m.community_id.clone())
        })
        .unwrap_or_else(|| {
            if tenant_id == "proj-beta" {
                "comm-beta".to_owned()
            } else {
                "comm-alpha".to_owned()
            }
        });

    // Rules strictly filtered to `(tenant_id, resource_id)`, ordered deterministically by `rule_id`.
    let mut matching_rules: Vec<&RuleRecord> = rule_editor
        .rules
        .values()
        .filter(|r| r.tenant_id == tenant_id && r.resource_id == resource_id)
        .collect();
    matching_rules.sort_by(|a, b| a.rule_id.cmp(&b.rule_id));
    let rules_json: Vec<Value> = matching_rules
        .iter()
        .map(|r| rule_detail_to_wire(r))
        .collect();

    // Sample events strictly filtered to `(tenant_id, resource_id)`, ordered by `id`.
    let mut matching_samples: Vec<&RuleSampleEvent> = events.values()
        .filter(|s| s.tenant_id == tenant_id && s.resource_id == resource_id)
        .collect();
    matching_samples.sort_by(|a, b| a.id.cmp(&b.id));
    let sample_events_json: Vec<Value> = matching_samples
        .iter()
        .map(|s| sample_event_to_wire(s))
        .collect();

    // Audit log strictly filtered to `tenant_id` (and `resource_id`), append order (newest last).
    let audit_log_json: Vec<Value> = rule_editor
        .audit_log
        .iter()
        .filter(|a| a.tenant_id == tenant_id && a.resource_id == resource_id)
        .map(audit_to_wire)
        .collect();

    let permitted_actions = authz::permitted_actions_for_subject(
        authority,
        rule_editor,
        &tenant_id,
        ctx.subject_id,
        ctx.now_secs,
    );

    let state_version = rule_editor.next_seq.max(1);

    let result = json!({
        "tenant_id": tenant_id,
        "community_id": community_id,
        "resource_id": resource_id,
        "state_version": state_version,
        "resources": resources_json,
        "rules": rules_json,
        "sample_events": sample_events_json,
        "durable_quota_used": rule_editor.durable_quota_used,
        "effects_emitted_count": rule_editor.effects_emitted_count,
        "audit_log": audit_log_json,
        "permitted_actions": permitted_actions,
    });

    Ok(RuleEditorOutcome::read_only(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        authority::model::{Membership, Role, Status},
        core_ops::{
            entry::model::{DEV29_SEED_TS_SECS, seed_dev29_fixtures},
            onboarding::model::OnboardingState,
            rule_editor::model::{
                DEV34_SEED_TS_SECS, SAMPLE_MSG_PROMO_LINK, SEED_RULE_LINKS_ID,
                SEED_RULE_SPAM_DISABLE_ID, seed_dev34_fixtures,
            },
        },
    };

    fn seeded() -> (
        AuthorityState,
        ManagementOpsState,
        EntryControlState,
        RuleEditorState,
    ) {
        let mut authority = AuthorityState::default();
        authority.memberships.insert(
            "mem-alpha-member".to_owned(),
            Membership {
                id: "mem-alpha-member".to_owned(),
                subject_id: "subj-dev25-member".to_owned(),
                project_id: "proj-alpha".to_owned(),
                role: Role::Member,
                epoch: 1,
                version: 1,
                status: Status::Active,
            },
        );
        let mut mgmt = ManagementOpsState::default();
        let mut onboarding = OnboardingState::default();
        let mut entry = EntryControlState::default();
        seed_dev29_fixtures(&mut entry, &mut mgmt, &mut onboarding, DEV29_SEED_TS_SECS);
        let mut rule_editor = RuleEditorState::default();
        seed_dev34_fixtures(&mut rule_editor, DEV34_SEED_TS_SECS);
        (authority, mgmt, entry, rule_editor)
    }

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> RuleEditorContext<'static> {
        RuleEditorContext {
            subject_id,
            session_id: "sess-rule-proj-1",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 3600,
            audience_bot_id: "bot-dev25-alpha",
            locale: "en",
            correlation_id: "corr-rule-proj",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    #[test]
    fn rule_list_paginates_with_exact_2_d2_keys_and_enforces_rbac() {
        let (auth, _mgmt, _entry, rule_editor) = seeded();
        let now = DEV34_SEED_TS_SECS + 60;
        let owner_ctx = make_ctx("subj-dev25-owner", now);

        // Page 1 (limit=1)
        let page1 = handle_rule_list(
            &auth,
            &rule_editor,
            &owner_ctx,
            &json!({
                "request_id": "req-rule-list-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "page": { "limit": 1 } },
            }),
        )
        .expect("owner list page 1 must succeed");
        assert!(!page1.mutated);
        let res1 = page1.envelope["result"].as_object().expect("result obj");
        assert_eq!(res1.len(), 2);
        let items1 = res1["items"].as_array().expect("items array");
        assert_eq!(items1.len(), 1);
        assert_eq!(items1[0].as_object().unwrap().len(), 3);
        assert_eq!(items1[0]["rule_id"], SEED_RULE_LINKS_ID);
        assert_eq!(items1[0]["version"], 2);
        assert_eq!(items1[0]["state"], "PUBLISHED");
        assert_eq!(res1["next_cursor"], "off:1");

        // Page 2 (cursor="off:1")
        let page2 = handle_rule_list(
            &auth,
            &rule_editor,
            &owner_ctx,
            &json!({
                "request_id": "req-rule-list-2",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "page": { "limit": 10, "cursor": "off:1" } },
            }),
        )
        .expect("owner list page 2 must succeed");
        let res2 = &page2.envelope["result"];
        let items2 = res2["items"].as_array().unwrap();
        assert_eq!(items2.len(), 1);
        assert_eq!(items2[0]["rule_id"], SEED_RULE_SPAM_DISABLE_ID);
        assert!(res2["next_cursor"].is_null());

        // Member lacks rule.read -> 403 FORBIDDEN
        let member_ctx = make_ctx("subj-dev25-member", now);
        let mem_err = handle_rule_list(
            &auth,
            &rule_editor,
            &member_ctx,
            &json!({
                "request_id": "req-rule-list-mem",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "page": { "limit": 10 } },
            }),
        )
        .expect_err("member cannot list rules");
        assert_eq!(mem_err.status, 403);

        // Foreign owner on proj-alpha -> 404 NOT_FOUND
        let foreign_ctx = make_ctx("subj-dev25-foreign", now);
        let for_err = handle_rule_list(
            &auth,
            &rule_editor,
            &foreign_ctx,
            &json!({
                "request_id": "req-rule-list-for",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "page": { "limit": 10 } },
            }),
        )
        .expect_err("foreign owner must be isolated with 404");
        assert_eq!(for_err.status, 404);
    }

    #[test]
    fn projection_returns_seeded_rules_samples_mod_read_only_and_isolates_foreign() {
        let (auth, mgmt, entry, rule_editor) = seeded();
        let now = DEV34_SEED_TS_SECS + 120;

        // Owner sees 2 seeded rules, 4 sample events, 6 permitted actions
        let owner_ctx = make_ctx("subj-dev25-owner", now);
        let out = handle_rule_projection(
            &auth,
            &mgmt,
            &entry,
            &rule_editor,
            &owner_ctx,
            &json!({
                "request_id": "req-rule-proj-owner",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {},
            }),
        )
        .expect("owner projection succeeds");
        assert!(!out.mutated);
        let res = &out.envelope["result"];
        assert_eq!(res["tenant_id"], "proj-alpha");
        assert_eq!(res["community_id"], "comm-alpha");
        assert_eq!(res["resource_id"], RESOURCE_ALPHA_PRIMARY);
        assert_eq!(res["durable_quota_used"], 0);
        assert_eq!(res["effects_emitted_count"], 0);
        assert_eq!(res["rules"].as_array().unwrap().len(), 2);
        assert_eq!(res["sample_events"].as_array().unwrap().len(), 4);
        assert!(
            res["sample_events"]
                .as_array()
                .unwrap()
                .iter()
                .any(|s| s["id"] == SAMPLE_MSG_PROMO_LINK)
        );
        assert_eq!(res["permitted_actions"].as_array().unwrap().len(), 6);
        assert!(
            !res["resources"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["resource_id"] == RESOURCE_BETA_PRIMARY)
        );

        // Moderator sees read-only permitted_actions: ONLY rule.read and rule.preview
        let mod_ctx = make_ctx("subj-dev25-mod", now);
        let mod_out = handle_rule_projection(
            &auth,
            &mgmt,
            &entry,
            &rule_editor,
            &mod_ctx,
            &json!({
                "request_id": "req-rule-proj-mod",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "resource_id": RESOURCE_ALPHA_PRIMARY },
            }),
        )
        .expect("mod projection succeeds");
        assert_eq!(
            mod_out.envelope["result"]["permitted_actions"],
            json!(["rule.read", "rule.preview"])
        );

        // Member -> 403 FORBIDDEN
        let member_ctx = make_ctx("subj-dev25-member", now);
        let mem_err = handle_rule_projection(
            &auth,
            &mgmt,
            &entry,
            &rule_editor,
            &member_ctx,
            &json!({
                "request_id": "req-rule-proj-mem",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {},
            }),
        )
        .expect_err("member must receive 403");
        assert_eq!(mem_err.status, 403);

        // Foreign tenant caller -> 404 NOT_FOUND
        let foreign_ctx = make_ctx("subj-dev25-foreign", now);
        let for_err = handle_rule_projection(
            &auth,
            &mgmt,
            &entry,
            &rule_editor,
            &foreign_ctx,
            &json!({
                "request_id": "req-rule-proj-for",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {},
            }),
        )
        .expect_err("foreign caller must receive 404");
        assert_eq!(for_err.status, 404);

        // Explicit foreign resource inside proj-alpha -> 404 RESOURCE_NOT_FOUND
        let cross_res_err = handle_rule_projection(
            &auth,
            &mgmt,
            &entry,
            &rule_editor,
            &owner_ctx,
            &json!({
                "request_id": "req-rule-proj-cross",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "resource_id": RESOURCE_BETA_PRIMARY },
            }),
        )
        .expect_err("cross-tenant resource must fail with 404");
        assert_eq!(cross_res_err.status, 404);
        assert_eq!(cross_res_err.detail_code, "RESOURCE_NOT_FOUND");
    }
}

/// Extend only the already authorized FT workspace. The editor and runtime
/// store separate snapshots, so an ID/version pair alone is not evidence.
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(super) fn attach_matches(
    outcome: &mut RuleEditorOutcome,
    ledger: &crate::rule_automation::model::CausalState,
    outbox: &crate::effect_outbox::model::OutboxState,
    tenant: &str,
    resource: &str,
    now: i64,
) {
    use crate::rule_automation::model::{CommitStatus, EvaluationMode, EvaluationState};
    use crate::rules::shared::InputFixture;
    use sha2::{Digest, Sha256};
    use std::{cmp::Reverse, collections::{BTreeMap, BinaryHeap}};

    let Some(rules) = outcome.envelope["result"]["rules"].as_array_mut() else { return };
    let mut versions = BTreeMap::new();
    for rule in rules.iter() {
        let Some(id) = rule["rule_id"].as_str() else { continue };
        let Some(history) = rule["versions"].as_array() else { continue };
        for snapshot in history {
            if snapshot["state"] != "PUBLISHED" || snapshot["rule_id"] != id { continue; }
            let Some(version) = snapshot["version"].as_u64() else { continue };
            let Ok(raw) = serde_json::to_vec(&snapshot["spec"]) else { continue };
            let Ok(validated) = crate::rules::syntax::parse_rule(&raw) else { continue };
            let spec = validated.spec();
            if !spec.enabled || spec.tenant_id != tenant || spec.resource_id != resource
                || spec.rule_id != id || snapshot["spec"]["version"] != version
            {
                continue;
            }
            // Same normalized bytes as rule_automation::bridge::resolve_source.
            let Ok(bytes) = serde_json::to_vec(spec) else { continue };
            let digest = format!("{:x}", Sha256::digest(bytes));
            versions.insert((id.to_owned(), spec.version.canonical()), (version, digest));
        }
    }

    // Keep at most 50 newest matches per rule. No input, actor, subject,
    // provider identifiers or action payloads leave the aggregate.
    let mut recent = BTreeMap::<String, BinaryHeap<Reverse<(i64, u64, u64, &'static str, &str)>>>::new();
    for (id, commit) in &ledger.commits {
        if commit.status != CommitStatus::Match || commit.id != *id || commit.committed_at > now
            || !(1..=8).contains(&commit.committed_intents)
        {
            continue;
        }
        let Some(ev) = ledger.evaluations.get(&commit.evaluation_id) else { continue };
        let coords = &ev.input.coordinates;
        // Only provider-backed observations, never demo inputs or previews.
        // Closed, non-identifying facts from rules/shared.rs. Never disclose the source.
        let kind = match ev.input.fixture {
            InputFixture::ProviderMembershipPresent => "TELEGRAM_MEMBERSHIP_PRESENT",
            InputFixture::ProviderMembershipAbsent => "TELEGRAM_MEMBERSHIP_ABSENT",
            _ => continue,
        };
        if ev.key.tenant_id != tenant || coords.project_id != tenant || coords.resource_id != resource
            || ev.key.mode != EvaluationMode::Execute || ev.state != EvaluationState::Planned
            || ev.id != commit.evaluation_id || ev.commit_id.as_ref() != Some(id)
            || ev.root_id != commit.root_id || ev.key.input_id != ev.input.id
            || ev.key.rule_id != ev.rule.rule_id || ev.key.rule_version != ev.rule.version
        {
            continue;
        }
        let key = (ev.rule.rule_id.clone(), ev.rule.version.canonical());
        let Some((version, digest)) = versions.get(&key) else { continue };
        if *digest != ev.rule.normalized_digest { continue; }
        let Some(plan) = commit.plan_id.as_ref().and_then(|pid| ledger.plans.get(pid)) else { continue };
        if commit.plan_id.as_ref() != Some(&plan.id)
            || plan.tenant_id != tenant || plan.commit_id != *id || plan.evaluation_id != ev.id
            || plan.root_id != ev.root_id || plan.rule != ev.rule || plan.input_id != ev.input.id
            || plan.item_ids.len() as u64 != commit.committed_intents
        {
            continue;
        }
        let items = recent.entry(key.0).or_default();
        items.push(Reverse((commit.committed_at, *version, commit.committed_intents, kind, plan.id.as_str())));
        if items.len() > 50 { items.pop(); }
    }
    for rule in rules {
        let Some(id) = rule["rule_id"].as_str() else { continue };
        let entries = recent.remove(id).unwrap_or_default().into_sorted_vec();
        rule["matches"] = Value::Array(entries.into_iter().filter_map(|Reverse((at, version, count, kind, plan_id))| {
            let plan = ledger.plans.get(plan_id)?;
            let ev = ledger.evaluations.get(&plan.evaluation_id)?;
            let mut warnings = Vec::new();
            let mut warning_blockers = Vec::new();
            for (ordinal, item_id) in plan.item_ids.iter().enumerate() {
                let item = ledger.items.get(item_id)?;
                if item.id != *item_id || item.plan_id != plan.id || item.resource_id != resource
                    || item.subject_id != ev.input.subject_id || usize::from(item.ordinal) != ordinal
                {
                    return None;
                }
                if !matches!(item.action, crate::rules::model::RuleAction::Warn) { continue; }
                let status = item.outbox.as_ref()
                    .filter(|_| item.state == crate::rule_automation::model::PlanItemState::Admitted)
                    .and_then(|link| crate::effect_outbox::creation::warning_operation(
                        outbox, &crate::rule_automation::bridge::plan_request(ev, item),
                        &ev.initiator, link,
                    ));
                // Expose a blocker only after checking the full authorized link.
                let blocker = status.and_then(|_| {
                    let link = item.outbox.as_ref()?;
                    crate::effect_outbox::runner::warning_blocker(outbox, &link.operation_id).ok()?
                });
                warning_blockers.push(blocker);
                warnings.push(status);
            }
            let utc = chrono::DateTime::<chrono::Utc>::from_timestamp(at, 0)?;
            Some(json!({
                "version": version,
                "at": utc.to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
                "planned_actions": count,
                "fact_kind": kind,
                "warning_operations": warnings,
                "warning_blockers": warning_blockers,
            }))
        }).collect());
    }
}

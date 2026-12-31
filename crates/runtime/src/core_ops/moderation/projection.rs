//! DEV-33 Wave 2 (S4 ownership): `CR-08.moderation.projection.v1` unified read-only
//! moderation workspace snapshot combining tenant resources, policy versions, observable
//! signals, active/lifted restrictions, combined effective subject evaluations, external
//! readback facts, audit log, and role-free `permitted_actions`.
//!
//! Security & architectural invariants:
//! - Strictly rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`).
//! - Role-free capability evaluation via `authz::{require_moderation_capability,
//!   permitted_actions_for_subject}`; foreign tenants fail closed with `404 NOT_FOUND`.
//! - Strictly filters resources, signals, restrictions, external facts, effective subjects,
//!   and audit entries to the authorized `tenant_id` (zero cross-tenant leakage).
//! - Uses caller-supplied UTC `ctx.now_secs` only; zero ambient clock calls, zero let-chains,
//!   zero reserved Rust 2024 `gen` identifiers, strictly ASCII English strings.

use super::{
    ModerationContext, ModerationError, ModerationOutcome, ModerationSecurityReferencesInput,
    ModerationWireScope, authz, effective, ensure_not_bootstrap, format_utc_rfc3339, wrap_ok,
    model::{
        EffectiveSubjectEvaluation, ExternalRestrictionFact, ModerationAuditEntry,
        ModerationCapability, ModerationSignalRecord, ModerationState, is_valid_opaque_id,
    },
};
use crate::{
    authority::model::AuthorityState,
    core_ops::{
        entry::model::{
            EntryControlState, ModerationRestrictionRecord, RESOURCE_ALPHA_PRIMARY,
            RESOURCE_BETA_PRIMARY, ResourceEntryMeta,
        },
        management_ops::ManagementOpsState,
    },
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct ModerationProjectionInput {
    #[serde(default)]
    resource_id: Option<String>,
    #[serde(default)]
    subject_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ModerationProjectionRequest {
    request_id: String,
    scope: ModerationWireScope,
    #[serde(default)]
    input: ModerationProjectionInput,
    #[serde(default)]
    security_references: Option<ModerationSecurityReferencesInput>,
}

fn signal_to_wire(sig: &ModerationSignalRecord) -> Value {
    json!({
        "signal_id": sig.id,
        "version": sig.version,
        "resource_id": sig.resource_id,
        "subject_id": sig.subject_id,
        "kind": sig.kind.as_str(),
        "provenance": sig.provenance,
        "evidence_basis": sig.evidence_basis.as_str(),
        "source_event_id": sig.source_event_id,
        "observed_at": format_utc_rfc3339(sig.observed_at_secs),
        "watermark_at": format_utc_rfc3339(sig.watermark_at_secs),
        "telegram_is_bot": sig.telegram_is_bot,
        "violation_proved": sig.violation_proved,
        "bot_proved": sig.bot_proved,
        "summary": sig.summary,
    })
}

fn restriction_to_wire(rec: &ModerationRestrictionRecord) -> Value {
    json!({
        "id": rec.id,
        "version": rec.version,
        "tenant_id": rec.tenant_id,
        "subject_id": rec.subject_id,
        "resource_id": rec.resource_id,
        "cause": rec.cause.as_str(),
        "reason_class": rec.reason_class,
        "reason": rec.reason,
        "dimensions": {
            "send_messages": rec.dimensions.send_messages,
            "send_media": rec.dimensions.send_media,
            "join": rec.dimensions.join,
        },
        "expires_at": rec.expires_at_secs.map(format_utc_rfc3339),
        "state": rec.state.as_str(),
        "apply_operation_id": rec.apply_operation_id,
        "lift_operation_id": rec.lift_operation_id,
        "created_at": format_utc_rfc3339(rec.created_at_secs),
        "updated_at": format_utc_rfc3339(rec.updated_at_secs),
    })
}

fn external_fact_to_wire(fact: &ExternalRestrictionFact) -> Value {
    json!({
        "id": fact.id,
        "version": fact.version,
        "tenant_id": fact.tenant_id,
        "resource_id": fact.resource_id,
        "subject_id": fact.subject_id,
        "readback_state": fact.readback_state.as_str(),
        "reason": fact.reason,
        "updated_at": format_utc_rfc3339(fact.updated_at_secs),
    })
}

fn effective_to_wire(ev: &EffectiveSubjectEvaluation) -> Value {
    json!({
        "subject_id": ev.subject_id,
        "resource_id": ev.resource_id,
        "evaluated_at": format_utc_rfc3339(ev.evaluated_at_secs),
        "effective_state": ev.effective_state.as_str(),
        "dimensions": {
            "send_messages": ev.send_messages,
            "send_media": ev.send_media,
            "join": ev.join,
        },
        "active_causes": ev.active_causes,
        "blocking_causes": ev.blocking_causes,
        "expired_causes": ev.expired_causes,
        "lifted_causes": ev.lifted_causes,
        "active_restriction_ids": ev.active_restriction_ids,
        "external_readback_state": ev.external_readback_state.as_str(),
        "external_denies": ev.external_denies,
        "raise_rights_deferred": ev.raise_rights_deferred,
        "explanation": ev.explanation,
    })
}

fn audit_to_wire(item: &ModerationAuditEntry) -> Value {
    json!({
        "id": item.id,
        "at": format_utc_rfc3339(item.at_secs),
        "tenant_id": item.tenant_id,
        "resource_id": item.resource_id,
        "actor_id": item.actor_id,
        "subject_id": item.subject_id,
        "command_id": item.command_id,
        "target_id": item.target_id,
        "outcome_state": item.outcome_state,
        "summary": item.summary,
    })
}

/// Handles `CR-08.moderation.projection.v1` (`moderation.read`, read-only session).
pub fn handle_moderation_projection(
    authority: &AuthorityState,
    mgmt: &ManagementOpsState,
    entry: &EntryControlState,
    moderation: &ModerationState,
    ctx: &ModerationContext<'_>,
    req_val: &Value,
) -> Result<ModerationOutcome, ModerationError> {
    ensure_not_bootstrap(ctx)?;

    let req: ModerationProjectionRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| ModerationError::invalid_request("INVALID_MODERATION_PROJECTION_REQUEST"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(ModerationError::invalid_request_field(
            "INVALID_REQUEST_ID",
            "request_id",
            "FORMAT",
        ));
    }
    if let Some(ref rid) = req.input.resource_id {
        if !is_valid_opaque_id(rid) {
            return Err(ModerationError::invalid_request_field(
                "INVALID_RESOURCE_ID",
                "input.resource_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref sid) = req.input.subject_id {
        if !is_valid_opaque_id(sid) {
            return Err(ModerationError::invalid_request_field(
                "INVALID_SUBJECT_ID",
                "input.subject_id",
                "FORMAT",
            ));
        }
    }
    let _sec_refs = &req.security_references;
    let (tenant_id, scope_res_id) = req.scope.require_tenant_scope()?;

    authz::require_moderation_capability(
        authority,
        moderation,
        &tenant_id,
        ctx.subject_id,
        ModerationCapability::ModerationRead,
        ctx.now_secs,
    )?;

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
            let policy_version = entry
                .policies
                .get(&meta.resource_id)
                .map(|p| p.version)
                .unwrap_or(1);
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
                "bot_is_admin": meta.bot_is_admin,
                "can_restrict_members": meta.can_restrict_members,
                "policy_version": policy_version,
            })
        })
        .collect();

    // Resolve requested resource_id; fail closed with 404 if explicitly requested and absent/foreign.
    let requested_res = req
        .input
        .resource_id
        .as_deref()
        .or(scope_res_id.as_deref());
    let resource_id = match requested_res {
        Some(rid) => {
            let Some(meta) = entry.resource_meta.get(rid) else {
                return Err(ModerationError::not_found("RESOURCE_NOT_FOUND"));
            };
            if meta.tenant_id != tenant_id {
                return Err(ModerationError::not_found("RESOURCE_NOT_FOUND"));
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

    let resource_policy_version = entry
        .policies
        .get(&resource_id)
        .map(|p| p.version)
        .unwrap_or(1);

    let permitted_actions = authz::permitted_actions_for_subject(
        authority,
        moderation,
        &tenant_id,
        ctx.subject_id,
        ctx.now_secs,
    );

    render(
        entry,
        moderation,
        ctx,
        req,
        tenant_id,
        community_id,
        resource_id,
        resource_policy_version,
        resources_json,
        permitted_actions,
        false,
    )
}

// Personal projects use a current, group-scoped Authority grant. Never infer
// provider rights from the local resource catalog or expose a sibling group's log.
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(super) fn personal_group(
    s: &crate::mfa::MfaState,
    ctx: &ModerationContext<'_>,
    value: &Value,
) -> Result<ModerationOutcome, ModerationError> {
    use super::ranks;
    let req: ModerationProjectionRequest = serde_json::from_value(value.clone())
        .map_err(|_| ModerationError::invalid_request("INVALID_MODERATION_PROJECTION_REQUEST"))?;
    let (p, scope) = req.scope.require_tenant_scope()?;
    let denied = || ModerationError::forbidden("GROUP_ACCESS_DENIED");
    let r = scope.ok_or_else(denied)?;
    if !is_valid_opaque_id(&req.request_id)
        || req.input.resource_id.as_ref() != Some(&r)
        || req.input.subject_id.is_some()
        || !ranks::verify_scope(s, &p, ctx)
        || !ranks::active_group(s, &p, &r)
        || !crate::core_ops::management_ops::subject_has_capability(
            &s.authority,
            &s.management_ops,
            ctx.subject_id,
            &p,
            Some(&r),
            "moderation.restrict",
            ctx.now_secs,
        )
    {
        return Err(denied());
    }
    let group = s.management_ops.resources.get(&r).ok_or_else(denied)?;
    let version = s.entry.policies.get(&r).map_or(1, |x| x.version);
    let resources = vec![
        json!({"resource_id":r,"name":group.name,"resource_type":group.resource_type,
        "bot_is_admin":null,"can_restrict_members":null,"policy_version":version}),
    ];
    render(
        &s.entry,
        &s.moderation,
        ctx,
        req,
        p,
        group.community_id.clone(),
        r,
        version,
        resources,
        vec!["moderation.read", "moderation.signals.read"],
        true,
    )
}

fn render(
    entry: &EntryControlState,
    moderation: &ModerationState,
    ctx: &ModerationContext<'_>,
    req: ModerationProjectionRequest,
    tenant_id: String,
    community_id: String,
    resource_id: String,
    resource_policy_version: u64,
    resources_json: Vec<Value>,
    permitted_actions: Vec<&'static str>,
    group_only: bool,
) -> Result<ModerationOutcome, ModerationError> {
    // Filter signals by `(tenant_id, resource_id)`, ordered deterministically by `id`.
    let mut matching_signals: Vec<&ModerationSignalRecord> = moderation
        .signals
        .values()
        .filter(|s| s.tenant_id == tenant_id && s.resource_id == resource_id)
        .collect();
    matching_signals.sort_by(|a, b| a.id.cmp(&b.id));
    let signals_json: Vec<Value> = matching_signals.iter().map(|s| signal_to_wire(s)).collect();

    // Filter restrictions by `(tenant_id, resource_id)`, ordered by `(created_at_secs, id)`.
    let mut matching_restrictions: Vec<&ModerationRestrictionRecord> = entry
        .restrictions
        .values()
        .filter(|r| r.tenant_id == tenant_id && r.resource_id == resource_id)
        .collect();
    matching_restrictions.sort_by(|a, b| {
        a.created_at_secs
            .cmp(&b.created_at_secs)
            .then_with(|| a.id.cmp(&b.id))
    });
    let restrictions_json: Vec<Value> = matching_restrictions
        .iter()
        .map(|r| restriction_to_wire(r))
        .collect();

    // Filter external facts by `(tenant_id, resource_id)`, ordered deterministically by `id`.
    let mut matching_facts: Vec<&ExternalRestrictionFact> = moderation
        .external_facts
        .values()
        .filter(|f| f.tenant_id == tenant_id && f.resource_id == resource_id)
        .collect();
    matching_facts.sort_by(|a, b| a.id.cmp(&b.id));
    let external_facts_json: Vec<Value> = matching_facts
        .iter()
        .map(|f| external_fact_to_wire(f))
        .collect();

    // Gather distinct subject_ids across signals, restrictions, external_facts, plus input.subject_id.
    let mut subject_ids: BTreeSet<String> = BTreeSet::new();
    for sig in &matching_signals {
        subject_ids.insert(sig.subject_id.clone());
    }
    for rec in &matching_restrictions {
        subject_ids.insert(rec.subject_id.clone());
    }
    for fact in &matching_facts {
        subject_ids.insert(fact.subject_id.clone());
    }
    if let Some(ref sid) = req.input.subject_id {
        subject_ids.insert(sid.clone());
    }

    let effective_subjects_json: Vec<Value> = subject_ids
        .into_iter()
        .map(|sid| {
            let ev = effective::read_effective_subject(
                entry,
                moderation,
                &tenant_id,
                &resource_id,
                &sid,
                ctx.now_secs,
            );
            effective_to_wire(&ev)
        })
        .collect();

    // Tenant-scoped audit log preserving append order (newest last).
    let audit_log_json: Vec<Value> = moderation
        .audit_log
        .iter()
        .filter(|a| a.tenant_id == tenant_id && (!group_only || a.resource_id == resource_id))
        .map(audit_to_wire)
        .collect();

    let result = json!({
        "tenant_id": tenant_id,
        "community_id": community_id,
        "resource_id": resource_id,
        "resource_policy_version": resource_policy_version,
        "moderation_version": moderation.version,
        "resources": resources_json,
        "signals": signals_json,
        "restrictions": restrictions_json,
        "effective_subjects": effective_subjects_json,
        "external_facts": external_facts_json,
        "audit_log": audit_log_json,
        "permitted_actions": permitted_actions,
    });

    Ok(ModerationOutcome::read_only(wrap_ok(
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
            entry::model::{
                DEV29_SEED_TS_SECS, RESOURCE_ALPHA_BASIC, RestrictionCause, RestrictionDimensions,
                RestrictionState, seed_dev29_fixtures,
            },
            moderation::model::{
                DEV33_SEED_TS_SECS, SEED_EXT_DENY_1, SEED_SIGNAL_BOT_1, SUBJECT_EXTDENY,
                SUBJECT_SPAMMER, seed_dev33_fixtures,
            },
            onboarding::model::OnboardingState,
        },
    };

    fn seeded() -> (
        AuthorityState,
        ManagementOpsState,
        EntryControlState,
        ModerationState,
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
        let mut moderation = ModerationState::default();
        seed_dev33_fixtures(&mut moderation, DEV33_SEED_TS_SECS);
        (authority, mgmt, entry, moderation)
    }

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> ModerationContext<'static> {
        ModerationContext {
            subject_id,
            session_id: "sess-mod-proj-1",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 3600,
            audience_bot_id: "bot-dev25-alpha",
            locale: "en",
            correlation_id: "corr-mod-proj",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    #[test]
    fn owner_and_mod_receive_complete_seeded_projection_with_policy_version_and_subjects() {
        let (auth, mgmt, mut entry, moderation) = seeded();
        let now = DEV33_SEED_TS_SECS + 60;

        // Bump policy version to 3 and add a restriction on res-alpha-1 to verify projection fidelity
        if let Some(pol) = entry.policies.get_mut(RESOURCE_ALPHA_PRIMARY) {
            pol.version = 3;
        }
        entry.restrictions.insert(
            "restr-proj-1".to_owned(),
            ModerationRestrictionRecord {
                id: "restr-proj-1".to_owned(),
                version: 1,
                created_at_secs: now,
                updated_at_secs: now,
                tenant_id: "proj-alpha".to_owned(),
                subject_id: SUBJECT_SPAMMER.to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                rule_version_id: None,
                cause: RestrictionCause::Spam,
                reason_class: "SPAM".to_owned(),
                reason: "Confirmed spam flood".to_owned(),
                dimensions: RestrictionDimensions {
                    send_messages: false,
                    send_media: false,
                    join: false,
                },
                expires_at_secs: Some(now + 3600),
                state: RestrictionState::InForce,
                apply_operation_id: "op-restr-1".to_owned(),
                lift_operation_id: None,
            },
        );

        let owner_ctx = make_ctx("subj-dev25-owner", now);
        let out = handle_moderation_projection(
            &auth,
            &mgmt,
            &entry,
            &moderation,
            &owner_ctx,
            &json!({
                "request_id": "req-mod-proj-owner",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "subject_id": "subj-custom-check" },
            }),
        )
        .expect("owner projection must succeed");
        assert!(!out.mutated);

        let res = &out.envelope["result"];
        assert_eq!(res["tenant_id"], "proj-alpha");
        assert_eq!(res["community_id"], "comm-alpha");
        assert_eq!(res["resource_id"], RESOURCE_ALPHA_PRIMARY);
        assert_eq!(res["resource_policy_version"], 3);
        assert_eq!(res["moderation_version"], 1);

        let resources = res["resources"].as_array().expect("resources array");
        assert!(resources.iter().any(|r| r["resource_id"] == RESOURCE_ALPHA_PRIMARY));
        assert!(resources.iter().any(|r| r["resource_id"] == RESOURCE_ALPHA_BASIC));
        assert!(!resources.iter().any(|r| r["resource_id"] == RESOURCE_BETA_PRIMARY));

        let signals = res["signals"].as_array().expect("signals array");
        assert_eq!(signals.len(), 4);
        assert!(signals.iter().any(|s| s["signal_id"] == SEED_SIGNAL_BOT_1));

        let restrictions = res["restrictions"].as_array().expect("restrictions array");
        assert_eq!(restrictions.len(), 1);
        assert_eq!(restrictions[0]["id"], "restr-proj-1");
        assert_eq!(restrictions[0]["cause"], "SPAM");

        let ext_facts = res["external_facts"].as_array().expect("external_facts array");
        assert_eq!(ext_facts.len(), 1);
        assert_eq!(ext_facts[0]["id"], SEED_EXT_DENY_1);

        // 4 signal subjects + 1 external fact subject + 1 explicit input.subject_id = 6 distinct subjects
        let effective_subjects = res["effective_subjects"]
            .as_array()
            .expect("effective_subjects array");
        assert_eq!(effective_subjects.len(), 6);
        assert!(effective_subjects.iter().any(|e| e["subject_id"] == SUBJECT_EXTDENY));
        assert!(effective_subjects.iter().any(|e| e["subject_id"] == "subj-custom-check"));

        // Moderator also succeeds with full moderation permitted_actions
        let mod_ctx = make_ctx("subj-dev25-mod", now);
        let mod_out = handle_moderation_projection(
            &auth,
            &mgmt,
            &entry,
            &moderation,
            &mod_ctx,
            &json!({
                "request_id": "req-mod-proj-mod",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "resource_id": RESOURCE_ALPHA_PRIMARY },
            }),
        )
        .expect("moderator projection must succeed");
        let perms = mod_out.envelope["result"]["permitted_actions"]
            .as_array()
            .expect("permitted_actions");
        assert_eq!(perms.len(), 3);
    }

    #[test]
    fn member_rejected_403_foreign_rejected_404_and_foreign_resource_rejected_404() {
        let (auth, mgmt, entry, moderation) = seeded();
        let now = DEV33_SEED_TS_SECS + 120;

        // Member belongs to proj-alpha in AuthorityState but lacks moderation.read -> 403 FORBIDDEN
        let member_ctx = make_ctx("subj-dev25-member", now);
        let mem_err = handle_moderation_projection(
            &auth,
            &mgmt,
            &entry,
            &moderation,
            &member_ctx,
            &json!({
                "request_id": "req-mod-proj-member",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {},
            }),
        )
        .expect_err("member without moderation.read must be rejected 403");
        assert_eq!(mem_err.status, 403);
        assert_eq!(mem_err.code, "FORBIDDEN");

        // Foreign owner on proj-alpha -> 404 NOT_FOUND
        let foreign_ctx = make_ctx("subj-dev25-foreign", now);
        let foreign_err = handle_moderation_projection(
            &auth,
            &mgmt,
            &entry,
            &moderation,
            &foreign_ctx,
            &json!({
                "request_id": "req-mod-proj-foreign",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {},
            }),
        )
        .expect_err("foreign tenant must be isolated with 404");
        assert_eq!(foreign_err.status, 404);

        // Alpha owner requesting beta resource inside proj-alpha -> 404 RESOURCE_NOT_FOUND
        let owner_ctx = make_ctx("subj-dev25-owner", now);
        let cross_res_err = handle_moderation_projection(
            &auth,
            &mgmt,
            &entry,
            &moderation,
            &owner_ctx,
            &json!({
                "request_id": "req-mod-proj-cross-res",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "resource_id": RESOURCE_BETA_PRIMARY },
            }),
        )
        .expect_err("foreign resource must return 404");
        assert_eq!(cross_res_err.status, 404);
        assert_eq!(cross_res_err.detail_code, "RESOURCE_NOT_FOUND");
    }
}

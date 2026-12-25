//! DEV-34 Wave 2 (S2 ownership): `FC-MOD-RULE` -- `CR-09.rule.draft.save.v1`
//! (`CREATE` / `UPDATE` draft save validating `RuleSpec` via `crate::rules::syntax::parse_rule`
//! and `crate::rules::evaluator::validate_compilation`, enforcing CAS `expected_version`,
//! pre-CAS idempotency, and immutable monotonic version history).
//!
//! Security & architectural invariants:
//! - Strictly rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`) and blank subjects
//!   (`401 UNAUTHENTICATED`).
//! - Role-free capability authorization via `authz::require_rule_capability`
//!   (`RuleEditorCapability::RuleDraft`): foreign tenants fail closed with `404 NOT_FOUND`;
//!   read/preview-only moderators, members, and revoked memberships fail closed with `403 FORBIDDEN`.
//! - Enforces full D2 RuleSpec syntax (`limitsVersion == 2`, trigger/field compatibility, bounds)
//!   and bounded RE2-subset compilation (`validate_compilation` under a fresh `Budget`) before
//!   persisting any draft snapshot (`400 INVALID_RULE_SPEC` on invalid schema or regex).
//! - Immutable version history: `UPDATE` appends `new_ver = current_version + 1` as `DRAFT`
//!   while keeping every prior version record and `published_version` completely untouched.
//! - Uses caller-supplied UTC `ctx.now_secs` only; zero ambient wall-clock calls.
//! - Strictly ASCII English strings across all responses, audit entries, and tests.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero reserved `gen` identifiers).

use super::{
    RuleEditorContext, RuleEditorError, RuleEditorOutcome, RuleEditorSecurityReferencesInput,
    RuleEditorWireScope, authz, check_idempotency, ensure_not_bootstrap, push_audit_entry,
    record_commit_receipt, sha256_payload_hex, store_idempotency, wrap_ok,
};
use super::model::{
    PreviewEvaluationState, RuleEditorCapability, RuleEditorState, RuleLifecycleState, RuleRecord,
    RuleVersionRecord, is_valid_opaque_id,
};
use crate::{
    authority::model::AuthorityState,
    core_ops::entry::model::EntryControlState,
    rules::{evaluator::validate_compilation, limits::Budget, syntax::parse_rule},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const CMD_RULE_DRAFT_SAVE: &str = "CR-09.rule.draft.save.v1";

// ============================================================================
// Strict Wire Deserializers (`deny_unknown_fields`)
// ============================================================================

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum WireWriteMode {
    Create,
    Update,
}

impl WireWriteMode {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Create => "CREATE",
            Self::Update => "UPDATE",
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireRuleDraftSaveInput {
    rule_id: String,
    rule_version: u64,
    rule: Value,
    write_mode: WireWriteMode,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireRuleDraftSaveRequest {
    request_id: String,
    scope: RuleEditorWireScope,
    input: WireRuleDraftSaveInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<RuleEditorSecurityReferencesInput>,
}

// ============================================================================
// Validation Helpers
// ============================================================================

fn validate_security_references(
    sec_refs: Option<&RuleEditorSecurityReferencesInput>,
) -> Result<(), RuleEditorError> {
    let Some(refs) = sec_refs else {
        return Ok(());
    };
    if let Some(ref pid) = refs.proof_id {
        if !is_valid_opaque_id(pid) {
            return Err(RuleEditorError::invalid_request_field(
                "PROOF_ID_INVALID",
                "security_references.proof_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref jit) = refs.jit_id {
        if !is_valid_opaque_id(jit) {
            return Err(RuleEditorError::invalid_request_field(
                "JIT_ID_INVALID",
                "security_references.jit_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref ids) = refs.approval_ids {
        if ids.is_empty() || ids.len() > 2 {
            return Err(RuleEditorError::invalid_request_field(
                "APPROVAL_IDS_INVALID",
                "security_references.approval_ids",
                "RANGE",
            ));
        }
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for id in ids {
            if !is_valid_opaque_id(id) || !seen.insert(id.as_str()) {
                return Err(RuleEditorError::invalid_request_field(
                    "APPROVAL_IDS_INVALID",
                    "security_references.approval_ids",
                    "FORMAT",
                ));
            }
        }
    }
    Ok(())
}

// ============================================================================
// Public Contract Entrypoint (`CR-09.rule.draft.save.v1`)
// ============================================================================

/// Handles `CR-09.rule.draft.save.v1` (`rule.draft`, CAS + idempotency).
pub fn handle_rule_draft_save(
    authority: &AuthorityState,
    entry: &EntryControlState,
    rule_editor: &mut RuleEditorState,
    ctx: &RuleEditorContext<'_>,
    req_val: &Value,
) -> Result<RuleEditorOutcome, RuleEditorError> {
    ensure_not_bootstrap(ctx)?;
    if ctx.subject_id.is_empty() {
        return Err(RuleEditorError::unauthenticated("SUBJECT_REQUIRED"));
    }

    let req = serde_json::from_value::<WireRuleDraftSaveRequest>(req_val.clone())
        .map_err(|_| RuleEditorError::invalid_request("RULE_DRAFT_SAVE_SCHEMA_INVALID"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(RuleEditorError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }

    let effective_idem_key = req
        .idempotency_key
        .as_deref()
        .or(ctx.idempotency_key)
        .ok_or_else(|| {
            RuleEditorError::invalid_request_field(
                "IDEMPOTENCY_KEY_REQUIRED",
                "idempotency_key",
                "REQUIRED",
            )
        })?;
    if !is_valid_opaque_id(effective_idem_key) {
        return Err(RuleEditorError::invalid_request_field(
            "IDEMPOTENCY_KEY_INVALID",
            "idempotency_key",
            "FORMAT",
        ));
    }

    let effective_expected_version = req
        .expected_version
        .or(ctx.expected_version)
        .ok_or_else(|| {
            RuleEditorError::invalid_request_field(
                "EXPECTED_VERSION_REQUIRED",
                "expected_version",
                "REQUIRED",
            )
        })?;
    if effective_expected_version < 1 {
        return Err(RuleEditorError::invalid_request_field(
            "EXPECTED_VERSION_RANGE",
            "expected_version",
            "RANGE",
        ));
    }

    if req.input.rule_version < 1 {
        return Err(RuleEditorError::invalid_request_field(
            "RULE_VERSION_RANGE",
            "input.rule_version",
            "RANGE",
        ));
    }
    if !is_valid_opaque_id(&req.input.rule_id) {
        return Err(RuleEditorError::invalid_request_field(
            "RULE_ID_INVALID",
            "input.rule_id",
            "FORMAT",
        ));
    }

    let (tenant_id, scope_res_id) = req.scope.require_tenant_scope()?;
    validate_security_references(req.security_references.as_ref())?;

    // Role-free capability authorization BEFORE checking idempotency, resource, or rule state.
    authz::require_rule_capability(
        authority,
        rule_editor,
        &tenant_id,
        ctx.subject_id,
        RuleEditorCapability::RuleDraft,
        ctx.now_secs,
    )?;

    // Pre-CAS idempotency check: exact replay returns stored receipt without mutation.
    let idem_payload = json!({
        "tenant_id": tenant_id,
        "scope_resource_id": scope_res_id,
        "rule_id": req.input.rule_id,
        "rule_version": req.input.rule_version,
        "write_mode": req.input.write_mode.as_str(),
        "rule": req.input.rule,
        "expected_version": effective_expected_version,
    });
    let payload_sha256 = sha256_payload_hex(CMD_RULE_DRAFT_SAVE, &idem_payload);
    if let Some(stored) = check_idempotency(
        rule_editor,
        CMD_RULE_DRAFT_SAVE,
        ctx.subject_id,
        effective_idem_key,
        &payload_sha256,
    )? {
        return Ok(RuleEditorOutcome::read_only(wrap_ok(
            &req.request_id,
            stored,
            ctx.correlation_id,
        )));
    }

    // Validate RuleSpec JSON object shape, scope bindings, syntax, and safe regex compilation.
    if !req.input.rule.is_object() {
        return Err(RuleEditorError::invalid_request_field(
            "INVALID_RULE_SPEC",
            "input.rule",
            "TYPE",
        ));
    }

    let rule_bytes = serde_json::to_vec(&req.input.rule).map_err(|_| {
        RuleEditorError::invalid_request_field("INVALID_RULE_SPEC", "input.rule", "FORMAT")
    })?;
    let validated = parse_rule(&rule_bytes).map_err(|_| {
        RuleEditorError::invalid_request_field("INVALID_RULE_SPEC", "input.rule", "FORMAT")
    })?;
    let mut budget = Budget::new();
    validate_compilation(&validated, &mut budget).map_err(|_| {
        RuleEditorError::invalid_request_field("INVALID_RULE_SPEC", "input.rule", "FORMAT")
    })?;

    // Reserve the group template for review only. No individual subject exists.
    use crate::core_ops::detectors::group_burst;
    if group_burst::references_group(&req.input.rule["predicate"])
        && group_burst::minimum(&req.input.rule).is_none()
    {
        return Err(RuleEditorError::invalid_request("INVALID_GROUP_BURST_RULE"));
    }
    let spec = validated.spec();
    if spec.tenant_id != tenant_id || spec.rule_id != req.input.rule_id {
        return Err(RuleEditorError::invalid_request_field(
            "INVALID_RULE_SCOPE",
            "input.rule",
            "FORMAT",
        ));
    }
    if let Some(ref srid) = scope_res_id {
        if *srid != spec.resource_id {
            return Err(RuleEditorError::invalid_request_field(
                "INVALID_RULE_SCOPE",
                "input.rule",
                "FORMAT",
            ));
        }
    }

    let resource_id = spec.resource_id.clone();
    let Some(meta) = entry.resource_meta.get(&resource_id) else {
        return Err(RuleEditorError::not_found("RESOURCE_NOT_FOUND"));
    };
    if meta.tenant_id != tenant_id {
        return Err(RuleEditorError::not_found("RESOURCE_NOT_FOUND"));
    }

    let community_id = entry
        .policies
        .get(&resource_id)
        .filter(|p| p.tenant_id == tenant_id)
        .map(|p| p.community_id.clone())
        .or_else(|| meta.community_id.clone())
        .unwrap_or_else(|| {
            if tenant_id == "proj-alpha" {
                "comm-alpha".to_owned()
            } else if tenant_id == "proj-beta" {
                "comm-beta".to_owned()
            } else {
                format!("comm-{tenant_id}")
            }
        });

    let new_version: u64 = match req.input.write_mode {
        WireWriteMode::Create => {
            if effective_expected_version != 1 {
                return Err(RuleEditorError::version_conflict(
                    "CREATE_EXPECTED_VERSION_CONFLICT",
                ));
            }
            if rule_editor.rules.contains_key(&req.input.rule_id) {
                return Err(RuleEditorError::invalid_state("RULE_ALREADY_EXISTS"));
            }

            let mut stored_spec = req.input.rule.clone();
            if let Some(obj) = stored_spec.as_object_mut() {
                obj.insert("version".to_owned(), json!(1u64));
            }

            let mut versions = BTreeMap::new();
            versions.insert(
                1,
                RuleVersionRecord {
                    rule_id: req.input.rule_id.clone(),
                    version: 1,
                    tenant_id: tenant_id.clone(),
                    community_id: community_id.clone(),
                    resource_id: resource_id.clone(),
                    state: RuleLifecycleState::Draft,
                    spec_json: stored_spec,
                    saved_at_secs: ctx.now_secs,
                    updated_by: ctx.subject_id.to_owned(),
                    rolled_back_from_version: None,
                },
            );

            rule_editor.rules.insert(
                req.input.rule_id.clone(),
                RuleRecord {
                    rule_id: req.input.rule_id.clone(),
                    tenant_id: tenant_id.clone(),
                    community_id,
                    resource_id: resource_id.clone(),
                    current_version: 1,
                    latest_state: RuleLifecycleState::Draft,
                    published_version: None,
                    versions,
                },
            );
            1
        }
        WireWriteMode::Update => {
            let Some(existing) = rule_editor.rules.get_mut(&req.input.rule_id) else {
                return Err(RuleEditorError::not_found("RULE_NOT_FOUND"));
            };
            if existing.tenant_id != tenant_id {
                return Err(RuleEditorError::not_found("RULE_NOT_FOUND"));
            }
            if existing.resource_id != resource_id {
                return Err(RuleEditorError::invalid_request_field(
                    "INVALID_RULE_SCOPE",
                    "input.rule",
                    "FORMAT",
                ));
            }
            if effective_expected_version != existing.current_version {
                return Err(RuleEditorError::version_conflict("RULE_VERSION_CONFLICT"));
            }

            let next_ver = existing.current_version.saturating_add(1);
            let mut stored_spec = req.input.rule.clone();
            if let Some(obj) = stored_spec.as_object_mut() {
                obj.insert("version".to_owned(), json!(next_ver));
            }

            existing.versions.insert(
                next_ver,
                RuleVersionRecord {
                    rule_id: req.input.rule_id.clone(),
                    version: next_ver,
                    tenant_id: tenant_id.clone(),
                    community_id: existing.community_id.clone(),
                    resource_id: resource_id.clone(),
                    state: RuleLifecycleState::Draft,
                    spec_json: stored_spec,
                    saved_at_secs: ctx.now_secs,
                    updated_by: ctx.subject_id.to_owned(),
                    rolled_back_from_version: None,
                },
            );
            existing.current_version = next_ver;
            existing.latest_state = RuleLifecycleState::Draft;
            next_ver
        }
    };

    push_audit_entry(
        rule_editor,
        ctx,
        &tenant_id,
        &resource_id,
        CMD_RULE_DRAFT_SAVE,
        &req.input.rule_id,
        new_version,
        RuleLifecycleState::Draft.as_str(),
        format!(
            "Saved rule draft v{new_version} ({})",
            req.input.write_mode.as_str()
        ),
    );
    let _receipt_id = record_commit_receipt(
        rule_editor,
        CMD_RULE_DRAFT_SAVE,
        ctx,
        &tenant_id,
        &req.input.rule_id,
        new_version,
    );

    let result = json!({
        "rule_id": req.input.rule_id,
        "version": new_version,
        "state": RuleLifecycleState::Draft.as_str(),
        "evaluation": PreviewEvaluationState::NotEvaluated.as_str(),
    });

    store_idempotency(
        rule_editor,
        CMD_RULE_DRAFT_SAVE,
        ctx.subject_id,
        effective_idem_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(RuleEditorOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core_ops::{
            browser_session::ensure_synthetic_dev25_fixtures,
            entry::model::{RESOURCE_ALPHA_PRIMARY, RESOURCE_BETA_PRIMARY},
            rule_editor::model::{DEV34_SEED_TS_SECS, SEED_RULE_LINKS_ID},
        },
        mfa::MfaState,
    };

    fn seeded_mfa() -> MfaState {
        let mut state = MfaState::default();
        let _ = ensure_synthetic_dev25_fixtures(&mut state);
        state
    }

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> RuleEditorContext<'static> {
        RuleEditorContext {
            subject_id,
            session_id: "sess-s2-dev34",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 900,
            audience_bot_id: "bot-dev25-alpha",
            locale: "en",
            correlation_id: "corr-s2-dev34",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    fn nested_regex_rule_spec(rule_id: &str, version: u64, pattern: &str) -> Value {
        json!({
            "ruleId": rule_id,
            "tenantId": "proj-alpha",
            "resourceId": RESOURCE_ALPHA_PRIMARY,
            "version": version,
            "enabled": true,
            "trigger": "MESSAGE",
            "predicate": {
                "op": "all",
                "args": [
                    {
                        "op": "eq",
                        "field": "subject.isNewcomer",
                        "value": true
                    },
                    {
                        "op": "regex",
                        "field": "event.text",
                        "value": pattern
                    }
                ]
            },
            "actions": [
                { "type": "warn" },
                {
                    "type": "restrict",
                    "durationSeconds": 300,
                    "dimension": "sendMessages"
                }
            ],
            "limitsVersion": 2,
            "priority": 75
        })
    }

    #[test]
    fn create_and_update_preserve_immutable_history_and_nested_all_regex_ast() {
        let mut state = seeded_mfa();
        let now = DEV34_SEED_TS_SECS + 60;
        let owner_ctx = make_ctx("subj-dev25-owner", now);
        let rule_id = "rule-alpha-newcomer-regex";

        // 1. CREATE v1 DRAFT with nested `all` + valid safe `regex` AST.
        let spec_v1 = nested_regex_rule_spec(rule_id, 1, "http://[a-z0-9]+\\.invalid");
        let create_req = json!({
            "request_id": "req-rule-create-1",
            "idempotency_key": "idem-rule-create-1",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "rule_id": rule_id,
                "rule_version": 1,
                "write_mode": "CREATE",
                "rule": spec_v1
            }
        });
        let create_out = handle_rule_draft_save(
            &state.authority,
            &state.entry,
            &mut state.rule_editor,
            &owner_ctx,
            &create_req,
        )
        .expect("create draft succeeds");
        assert!(create_out.mutated);
        let create_res = &create_out.envelope["result"];
        assert_eq!(create_res.as_object().expect("result obj").len(), 4);
        assert_eq!(create_res["rule_id"], rule_id);
        assert_eq!(create_res["version"], 1);
        assert_eq!(create_res["state"], "DRAFT");
        assert_eq!(create_res["evaluation"], "NOT_EVALUATED");

        // 2. Idempotent replay returns stored receipt cleanly (mutated=false).
        let replay = handle_rule_draft_save(
            &state.authority,
            &state.entry,
            &mut state.rule_editor,
            &owner_ctx,
            &create_req,
        )
        .expect("idempotent replay succeeds");
        assert!(!replay.mutated);
        assert_eq!(replay.envelope["result"]["version"], 1);

        // 3. Reusing same idempotency_key with changed payload -> 409 IDEMPOTENCY_CONFLICT.
        let conflict_req = json!({
            "request_id": "req-rule-create-conflict",
            "idempotency_key": "idem-rule-create-1",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "rule_id": rule_id,
                "rule_version": 1,
                "write_mode": "CREATE",
                "rule": nested_regex_rule_spec(rule_id, 1, "https://[a-z]+\\.invalid")
            }
        });
        let conflict_err = handle_rule_draft_save(
            &state.authority,
            &state.entry,
            &mut state.rule_editor,
            &owner_ctx,
            &conflict_req,
        )
        .expect_err("idempotency payload mismatch must return 409");
        assert_eq!(conflict_err.status, 409);
        assert_eq!(conflict_err.code, "IDEMPOTENCY_CONFLICT");

        // 4. Duplicate CREATE on existing rule_id -> 409 RULE_ALREADY_EXISTS.
        let dup_create_req = json!({
            "request_id": "req-rule-dup-create",
            "idempotency_key": "idem-rule-dup-create",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "rule_id": rule_id,
                "rule_version": 1,
                "write_mode": "CREATE",
                "rule": spec_v1
            }
        });
        let dup_err = handle_rule_draft_save(
            &state.authority,
            &state.entry,
            &mut state.rule_editor,
            &owner_ctx,
            &dup_create_req,
        )
        .expect_err("duplicate CREATE must fail with 409");
        assert_eq!(dup_err.status, 409);
        assert_eq!(dup_err.detail_code, "RULE_ALREADY_EXISTS");

        // 5. UPDATE existing seeded rule (v2 PUBLISHED -> v3 DRAFT), keeping v1/v2 & published_version=Some(2) intact.
        let update_spec = nested_regex_rule_spec(SEED_RULE_LINKS_ID, 2, "http://[a-z]+\\.invalid");
        let update_req = json!({
            "request_id": "req-rule-update-v3",
            "idempotency_key": "idem-rule-update-v3",
            "expected_version": 2,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "rule_id": SEED_RULE_LINKS_ID,
                "rule_version": 2,
                "write_mode": "UPDATE",
                "rule": update_spec
            }
        });
        let update_out = handle_rule_draft_save(
            &state.authority,
            &state.entry,
            &mut state.rule_editor,
            &owner_ctx,
            &update_req,
        )
        .expect("update draft succeeds");
        assert!(update_out.mutated);
        assert_eq!(update_out.envelope["result"]["version"], 3);
        assert_eq!(update_out.envelope["result"]["state"], "DRAFT");

        let links_rec = &state.rule_editor.rules[SEED_RULE_LINKS_ID];
        assert_eq!(links_rec.current_version, 3);
        assert_eq!(links_rec.latest_state, RuleLifecycleState::Draft);
        assert_eq!(links_rec.published_version, Some(2));
        assert_eq!(links_rec.versions.len(), 3);
        assert_eq!(links_rec.versions[&1].state, RuleLifecycleState::Draft);
        assert_eq!(links_rec.versions[&2].state, RuleLifecycleState::Published);
        assert_eq!(links_rec.versions[&3].state, RuleLifecycleState::Draft);
        assert_eq!(links_rec.versions[&3].spec_json["version"], 3);

        // 6. Stale CAS UPDATE (expected_version 2 != current 3) -> 409 VERSION_CONFLICT.
        let stale_update_req = json!({
            "request_id": "req-rule-update-stale",
            "idempotency_key": "idem-rule-update-stale",
            "expected_version": 2,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "rule_id": SEED_RULE_LINKS_ID,
                "rule_version": 2,
                "write_mode": "UPDATE",
                "rule": update_spec
            }
        });
        let cas_err = handle_rule_draft_save(
            &state.authority,
            &state.entry,
            &mut state.rule_editor,
            &owner_ctx,
            &stale_update_req,
        )
        .expect_err("stale CAS version must fail");
        assert_eq!(cas_err.status, 409);
        assert_eq!(cas_err.code, "VERSION_CONFLICT");
    }

    #[test]
    fn rejects_invalid_or_unsupported_regex_and_enforces_rbac_and_tenant_isolation() {
        let mut state = seeded_mfa();
        let now = DEV34_SEED_TS_SECS + 120;
        let owner_ctx = make_ctx("subj-dev25-owner", now);

        // 1. Invalid/unsupported regexes `(abc` (unbalanced grouping) and `a{1,5}` (counted repetition) -> 400 INVALID_RULE_SPEC.
        for (idx, bad_pattern) in ["(abc", "a{1,5}"].iter().enumerate() {
            let bad_req = json!({
                "request_id": format!("req-bad-regex-{idx}"),
                "idempotency_key": format!("idem-bad-regex-{idx}"),
                "expected_version": 1,
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "rule_id": format!("rule-bad-regex-{idx}"),
                    "rule_version": 1,
                    "write_mode": "CREATE",
                    "rule": nested_regex_rule_spec(
                        &format!("rule-bad-regex-{idx}"),
                        1,
                        bad_pattern
                    )
                }
            });
            let err = handle_rule_draft_save(
                &state.authority,
                &state.entry,
                &mut state.rule_editor,
                &owner_ctx,
                &bad_req,
            )
            .expect_err("bad regex must be rejected");
            assert_eq!(err.status, 400);
            assert_eq!(err.detail_code, "INVALID_RULE_SPEC");
        }

        // 2. Moderator (RuleRead + RulePreview ONLY) -> 403 FORBIDDEN on draft save.
        let valid_req = json!({
            "request_id": "req-rbac-draft",
            "idempotency_key": "idem-rbac-draft",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "rule_id": "rule-rbac-check",
                "rule_version": 1,
                "write_mode": "CREATE",
                "rule": nested_regex_rule_spec("rule-rbac-check", 1, "spam[0-9]+")
            }
        });
        let mod_ctx = make_ctx("subj-dev25-mod", now);
        let mod_err = handle_rule_draft_save(
            &state.authority,
            &state.entry,
            &mut state.rule_editor,
            &mod_ctx,
            &valid_req,
        )
        .expect_err("moderator must not save rule drafts");
        assert_eq!(mod_err.status, 403);
        assert_eq!(mod_err.code, "FORBIDDEN");

        // 3. Foreign tenant owner (proj-beta) targeting proj-alpha -> 404 NOT_FOUND.
        let foreign_ctx = make_ctx("subj-dev25-foreign", now);
        let foreign_err = handle_rule_draft_save(
            &state.authority,
            &state.entry,
            &mut state.rule_editor,
            &foreign_ctx,
            &valid_req,
        )
        .expect_err("foreign tenant must be isolated with 404");
        assert_eq!(foreign_err.status, 404);
        assert_eq!(foreign_err.code, "NOT_FOUND");

        // 4. Cross-tenant resourceId (res-beta-1 inside proj-alpha) -> 404 RESOURCE_NOT_FOUND.
        let mut cross_spec = nested_regex_rule_spec("rule-cross-res", 1, "spam[0-9]+");
        cross_spec["resourceId"] = json!(RESOURCE_BETA_PRIMARY);
        let cross_req = json!({
            "request_id": "req-cross-res",
            "idempotency_key": "idem-cross-res",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "rule_id": "rule-cross-res",
                "rule_version": 1,
                "write_mode": "CREATE",
                "rule": cross_spec
            }
        });
        let cross_err = handle_rule_draft_save(
            &state.authority,
            &state.entry,
            &mut state.rule_editor,
            &owner_ctx,
            &cross_req,
        )
        .expect_err("cross-tenant resource must fail with 404");
        assert_eq!(cross_err.status, 404);
        assert_eq!(cross_err.detail_code, "RESOURCE_NOT_FOUND");
    }
}

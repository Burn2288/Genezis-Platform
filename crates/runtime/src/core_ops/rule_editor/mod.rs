//! DEV-34 Wave 1 (S1): Rule Editor & Version Lifecycle shared execution context,
//! Step-Up helper, idempotency/receipt/audit/UTC helpers, contract routing predicates,
//! and dispatcher.
//!
//! Security & architectural invariants:
//! - Strictly rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`).
//! - Reuses accepted `management_ops::consume_step_up_proof_shared` so
//!   `ManagementOpsState::proofs` and `StepUpState::proofs` stay atomically synchronized.
//! - Uses caller-supplied UTC `now_secs` only; zero ambient `chrono::Utc::now()` calls.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero reserved `gen` identifiers).
#![allow(dead_code)]

pub mod authz;
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) mod group_review;
pub mod draft;
pub mod lifecycle;
pub mod model;
pub mod preview;
pub mod projection;

pub use model::RuleEditorError;

use crate::{
    core_ops::management_ops::{
        ManagementError, ManagementOpsState, consume_step_up_proof_shared,
    },
    mfa::step_up::StepUpState,
};
use chrono::{DateTime, SecondsFormat, Utc};
use model::{
    RuleAuditEntry, RuleCommitReceipt, RuleEditorState, RuleIdempotencyRecord, is_valid_opaque_id,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};

const RULE_EDITOR_IDEM_DOMAIN: &[u8] = b"DEV34_RULE_EDITOR_IDEM_V1\0";

// ============================================================================
// Shared Execution Context, Wire Scope & Outcome Types
// ============================================================================

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleEditorSecurityReferencesInput {
    #[serde(default)]
    pub proof_id: Option<String>,
    #[serde(default)]
    pub approval_ids: Option<Vec<String>>,
    #[serde(default)]
    pub jit_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleEditorWireScope {
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub tenant_id: Option<String>,
    #[serde(default)]
    pub resource_id: Option<String>,
}

impl RuleEditorWireScope {
    pub fn require_tenant_scope(&self) -> Result<(String, Option<String>), RuleEditorError> {
        if let Some(ref k) = self.kind {
            if k != "TENANT" {
                return Err(RuleEditorError::invalid_request_field(
                    "TENANT_SCOPE_REQUIRED",
                    "scope.kind",
                    "FORMAT",
                ));
            }
        }
        let Some(ref tenant_id) = self.tenant_id else {
            return Err(RuleEditorError::invalid_request_field(
                "TENANT_ID_REQUIRED",
                "scope.tenant_id",
                "REQUIRED",
            ));
        };
        if !is_valid_opaque_id(tenant_id) {
            return Err(RuleEditorError::invalid_request_field(
                "TENANT_ID_INVALID",
                "scope.tenant_id",
                "FORMAT",
            ));
        }
        if let Some(ref rid) = self.resource_id {
            if !is_valid_opaque_id(rid) {
                return Err(RuleEditorError::invalid_request_field(
                    "RESOURCE_ID_INVALID",
                    "scope.resource_id",
                    "FORMAT",
                ));
            }
        }
        Ok((tenant_id.clone(), self.resource_id.clone()))
    }
}

/// Authenticated execution context passed from `browser_session.rs` into DEV-34 handlers.
#[derive(Clone, Debug)]
pub struct RuleEditorContext<'a> {
    pub subject_id: &'a str,
    pub session_id: &'a str,
    pub session_purpose: &'a str,
    pub session_expires_at_secs: i64,
    pub audience_bot_id: &'a str,
    pub locale: &'a str,
    pub correlation_id: &'a str,
    pub now_secs: i64,
    pub idempotency_key: Option<&'a str>,
    pub expected_version: Option<u64>,
    pub security_references: Option<RuleEditorSecurityReferencesInput>,
}

#[derive(Clone, Debug)]
pub struct RuleEditorOutcome {
    pub envelope: Value,
    pub mutated: bool,
}

impl RuleEditorOutcome {
    pub fn read_only(envelope: Value) -> Self {
        Self {
            envelope,
            mutated: false,
        }
    }

    pub fn mutated(envelope: Value) -> Self {
        Self {
            envelope,
            mutated: true,
        }
    }
}

// ============================================================================
// Shared Security, Step-Up, Idempotency, Receipt, Audit & UTC Helpers
// ============================================================================

pub fn ensure_not_bootstrap(ctx: &RuleEditorContext<'_>) -> Result<(), RuleEditorError> {
    if ctx.session_purpose == "BOOTSTRAP_RESTRICTED" {
        return Err(RuleEditorError::forbidden("BOOTSTRAP_SESSION_RESTRICTED"));
    }
    Ok(())
}

pub fn format_utc_rfc3339(secs: i64) -> String {
    let dt = DateTime::<Utc>::from_timestamp(secs, 0)
        .unwrap_or_else(|| DateTime::<Utc>::from(SystemTime::now()));
    dt.to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

pub fn sha256_payload_hex(command_id: &str, payload: &Value) -> String {
    let mut hasher = Sha256::new();
    hasher.update(RULE_EDITOR_IDEM_DOMAIN);
    hasher.update(command_id.as_bytes());
    hasher.update(b"\0");
    let serialized = serde_json::to_vec(payload).unwrap_or_default();
    hasher.update(&serialized);
    encode_hex(&hasher.finalize())
}

pub fn fresh_id(rule_editor: &mut RuleEditorState, prefix: &str) -> String {
    let seq = rule_editor.alloc_seq();
    let mut bytes = [0u8; 8];
    if getrandom::getrandom(&mut bytes).is_ok() {
        format!("{prefix}-{seq}-{}", encode_hex(&bytes))
    } else {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        format!("{prefix}-{seq}-{ts}")
    }
}

pub fn wrap_ok(request_id: &str, result: Value, correlation_id: &str) -> Value {
    json!({
        "request_id": request_id,
        "result": result,
        "correlation_id": correlation_id,
    })
}

pub fn map_management_error(err: ManagementError) -> RuleEditorError {
    match err.contract_code {
        "INVALID_REQUEST" => RuleEditorError::invalid_request(err.detail_code),
        "UNAUTHENTICATED" => RuleEditorError::unauthenticated(err.detail_code),
        "STEP_UP_REQUIRED" => RuleEditorError::step_up_required(err.detail_code),
        "STEP_UP_EXPIRED" => RuleEditorError::step_up_expired(err.detail_code),
        "FORBIDDEN" | "BOT_TOKEN_NOT_OWNER_IDENTITY" => RuleEditorError::forbidden(err.detail_code),
        "NOT_FOUND" => RuleEditorError::not_found(err.detail_code),
        "VERSION_CONFLICT" => RuleEditorError::version_conflict(err.detail_code),
        "IDEMPOTENCY_CONFLICT" => RuleEditorError::idempotency_conflict(err.detail_code),
        "INVALID_STATE" => RuleEditorError::invalid_state(err.detail_code),
        "CHALLENGE_EXPIRED" => RuleEditorError::challenge_expired(err.detail_code),
        _ => RuleEditorError::unavailable(err.detail_code),
    }
}

pub fn check_idempotency(
    rule_editor: &RuleEditorState,
    command_id: &str,
    subject_id: &str,
    idempotency_key: &str,
    payload_sha256: &str,
) -> Result<Option<Value>, RuleEditorError> {
    let key = RuleEditorState::idempotency_key(command_id, subject_id, idempotency_key);
    let Some(existing) = rule_editor.idempotency.get(&key) else {
        return Ok(None);
    };
    if existing.payload_sha256 != payload_sha256 {
        return Err(RuleEditorError::idempotency_conflict(
            "IDEMPOTENCY_PAYLOAD_MISMATCH",
        ));
    }
    Ok(Some(existing.response.clone()))
}

pub fn store_idempotency(
    rule_editor: &mut RuleEditorState,
    command_id: &str,
    subject_id: &str,
    idempotency_key: &str,
    payload_sha256: String,
    result: Value,
    now_secs: i64,
) {
    let key = RuleEditorState::idempotency_key(command_id, subject_id, idempotency_key);
    rule_editor.idempotency.insert(
        key,
        RuleIdempotencyRecord {
            command_id: command_id.to_owned(),
            subject_id: subject_id.to_owned(),
            payload_sha256,
            response: result,
            recorded_at_secs: now_secs,
        },
    );
}

pub fn record_commit_receipt(
    rule_editor: &mut RuleEditorState,
    command_id: &str,
    ctx: &RuleEditorContext<'_>,
    tenant_id: &str,
    target_id: &str,
    version: u64,
) -> String {
    let receipt_id = fresh_id(rule_editor, "rcpt-rule");
    rule_editor.commit_receipts.push(RuleCommitReceipt {
        receipt_id: receipt_id.clone(),
        command_id: command_id.to_owned(),
        subject_id: ctx.subject_id.to_owned(),
        tenant_id: tenant_id.to_owned(),
        target_id: target_id.to_owned(),
        version,
        correlation_id: ctx.correlation_id.to_owned(),
        recorded_at_secs: ctx.now_secs,
    });
    receipt_id
}

#[allow(clippy::too_many_arguments)]
pub fn push_audit_entry(
    rule_editor: &mut RuleEditorState,
    ctx: &RuleEditorContext<'_>,
    tenant_id: &str,
    resource_id: &str,
    command_id: &str,
    rule_id: &str,
    version: u64,
    outcome_state: &str,
    summary: String,
) {
    let audit_id = fresh_id(rule_editor, "aud-rule");
    rule_editor.audit_log.push(RuleAuditEntry {
        id: audit_id,
        at_secs: ctx.now_secs,
        tenant_id: tenant_id.to_owned(),
        resource_id: resource_id.to_owned(),
        actor_id: ctx.subject_id.to_owned(),
        command_id: command_id.to_owned(),
        rule_id: rule_id.to_owned(),
        version,
        outcome_state: outcome_state.to_owned(),
        summary,
    });
}

/// Verifies and consumes a single-use intent-bound Step-Up proof reusing accepted
/// `management_ops::consume_step_up_proof_shared` so both `ManagementOpsState::proofs`
/// and `StepUpState::proofs` remain atomically synchronized.
#[allow(clippy::too_many_arguments)]
pub fn consume_rule_step_up(
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    sec_refs: Option<&RuleEditorSecurityReferencesInput>,
    ctx: &RuleEditorContext<'_>,
    expected_tenant_id: &str,
    expected_command_id: &str,
    expected_target_id: Option<&str>,
    require_target_match: bool,
) -> Result<String, RuleEditorError> {
    let proof_id_opt = sec_refs
        .or(ctx.security_references.as_ref())
        .and_then(|s| s.proof_id.as_deref());
    consume_step_up_proof_shared(
        mgmt,
        step_up,
        proof_id_opt,
        ctx.subject_id,
        ctx.session_id,
        ctx.session_purpose,
        ctx.now_secs,
        ctx.session_expires_at_secs,
        ctx.correlation_id,
        "TENANT",
        Some(expected_tenant_id),
        expected_command_id,
        expected_target_id,
        require_target_match,
    )
    .map(|consumed| consumed.reference_id)
    .map_err(map_management_error)
}

// ============================================================================
// DEV-34 Contract Routing Table & Dispatcher
// ============================================================================

/// Returns `true` for all 7 DEV-34 Rule Editor & Version Lifecycle contracts.
pub fn is_dev34_rule_editor_contract(child_id: &str) -> bool {
    matches!(
        child_id,
        "CR-09.rule.list.v1"
            | "CR-09.rule.draft.save.v1"
            | "CR-09.rule.preview.v1"
            | "CR-09.rule.publish.v1"
            | "CR-09.rule.rollback.v1"
            | "CR-09.rule.disable.v1"
            | "CR-09.rule.projection.v1"
    )
}

/// Returns `true` for DEV-34 mutating contracts requiring browser Origin + CSRF checks.
pub fn is_dev34_mutation_contract(child_id: &str) -> bool {
    matches!(
        child_id,
        "CR-09.rule.draft.save.v1"
            | "CR-09.rule.publish.v1"
            | "CR-09.rule.rollback.v1"
            | "CR-09.rule.disable.v1"
    )
}

/// Static audit operation name passed into `mfa_store::write_op` on durable commits.
pub fn dev34_audit_operation_name(child_id: &str) -> &'static str {
    match child_id {
        "CR-09.rule.draft.save.v1" => "dev34.rule.draft.save.v1",
        "CR-09.rule.publish.v1" => "dev34.rule.publish.v1",
        "CR-09.rule.rollback.v1" => "dev34.rule.rollback.v1",
        "CR-09.rule.disable.v1" => "dev34.rule.disable.v1",
        _ => "dev34.rule.op.v1",
    }
}

/// FT operator-v1 only. Caller authenticates the parent cookie and resolves
/// the selected tenant actor before acquiring the MFA write obligation.
/// The resource projection lives for this request only. No ACL is provisioned
/// from a read, a draft, a role label or a client-supplied identifier.
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) async fn dispatch_personal(
    child_id: &str,
    state: &mut crate::mfa::MfaState,
    actor: &crate::mfa::shared::VerifiedActor,
    uow: &mut crate::identity::store::IdentityUnitOfWork,
    clock: &crate::identity::store::DbUtc,
    provider: &crate::byob::resources::LiveResourceProvider,
    ctx: &RuleEditorContext<'_>,
    request: &Value,
) -> Result<RuleEditorOutcome, RuleEditorError> {
    use super::{entry::model::{EntryControlState, ResourceEntryMeta, ResourceKind}, ft_commands, ft_projects};
    use model::RuleEditorCapability::{RuleDisable, RuleDraft, RulePreview, RulePublish, RuleRead, RuleRollback};
    let denied = || RuleEditorError::forbidden("PERSONAL_RULE_SCOPE_REQUIRED");
    let tenant = actor.tenant_id().ok_or_else(denied)?;
    let scope = &request["scope"];
    let id = scope["resource_id"].as_str().ok_or_else(denied)?;
    let now = clock.value().timestamp();
    let capability = match child_id {
        "CR-09.rule.projection.v1" => RuleRead,
        "CR-09.rule.draft.save.v1" => RuleDraft,
        "CR-09.rule.preview.v1" => RulePreview,
        "CR-09.rule.publish.v1" => RulePublish,
        "CR-09.rule.disable.v1" => RuleDisable,
        "CR-09.rule.rollback.v1" => RuleRollback,
        _ => return Err(denied()),
    };
    if !ft_projects::is_personal_project(state, tenant)
        || ctx.session_purpose != "STANDARD" || ctx.session_expires_at_secs <= now
        || actor.subject_id() != ctx.subject_id || actor.audience() != ctx.audience_bot_id
        || scope["kind"] != "TENANT" || scope["tenant_id"] != tenant
        || !is_valid_opaque_id(id)
        || request.pointer("/input/resource_id").is_some_and(|v| v.as_str() != Some(id))
    {
        return Err(denied());
    }
    ft_projects::verify_personal(state, ctx.subject_id, tenant, ctx.audience_bot_id, now)
        .map_err(|_| denied())?;
    authz::require_rule_capability(
        &state.authority, &state.rule_editor, tenant, ctx.subject_id, RuleRead, now,
    )?;
    if capability != RuleRead {
        authz::require_rule_capability(
            &state.authority, &state.rule_editor, tenant, ctx.subject_id, capability, now,
        )?;
    }
    let record = state.byob.resources.records.get(id).ok_or_else(denied)?;
    let managed = state.management_ops.resources.get(id).ok_or_else(denied)?;
    let home = state.ux_home.projects.get(tenant).ok_or_else(denied)?;
    if managed.community_id != home.community_id || managed.role != "PRIMARY"
        || record.controller_subject_id != ctx.subject_id
        || record.audience != ctx.audience_bot_id
        || state.entry.resource_meta.get(id).is_some_and(|m| m.tenant_id != tenant
            || m.resource_id != id || m.community_id.as_ref() != Some(&home.community_id))
        || state.entry.policies.get(id).is_some_and(|p| p.tenant_id != tenant
            || p.resource_id != id || p.community_id != home.community_id)
    {
        return Err(denied());
    }
    // Reuse the live group check, including current owner, provider identity,
    // actor/UOW binding, resource, custody and binding epochs. No polling.
    ft_commands::group_expectation(state, actor, uow, clock, ft_commands::GroupSelector {
        project: tenant, binding: &record.target.binding_id, resource: id,
    }).await.map_err(|_| denied())?;
    let kind = crate::byob::resources::observed_group_type(
        &state.byob, record, managed.evidence_id.as_deref().ok_or_else(denied)?,
        provider, actor, uow, clock.value(),
    ).map_err(|_| denied())?;
    if capability == RuleRollback {
        // Rollback also publishes a new immutable version (D2 UX § Rules).
        authz::require_rule_capability(
            &state.authority, &state.rule_editor, tenant, ctx.subject_id, RulePublish, now,
        )?;
    }
    if matches!(capability, RulePublish | RuleDisable | RuleRollback) {
        let browser = RuleEditorContext { now_secs: now, ..ctx.clone() };
        return lifecycle::handle_personal(child_id, state, actor, uow, clock, &browser, request);
    }
    let mut entry = EntryControlState::default();
    entry.resource_meta.insert(id.into(), ResourceEntryMeta {
        resource_id: id.into(), tenant_id: tenant.into(),
        community_id: Some(home.community_id.clone()),
        resource_kind: match kind {
            "group" => ResourceKind::BasicGroup,
            "supergroup" => ResourceKind::Supergroup,
            _ => return Err(denied()),
        },
        ..Default::default()
    });
    let scoped = RuleEditorContext { session_id: actor.session_id(), now_secs: now, ..ctx.clone() };
    if child_id == "CR-09.rule.draft.save.v1" {
        return draft::handle_rule_draft_save(
            &state.authority, &entry, &mut state.rule_editor, &scoped, request,
        );
    }

    let events = personal_samples(tenant, id);
    if child_id == "CR-09.rule.preview.v1" {
        preview::with_samples(&state.authority, &state.rule_editor, &scoped, request, &events)
    } else {
        let mut outcome = projection::with_samples(
            &state.authority, &state.management_ops, &entry, &state.rule_editor, &scoped, request,
            &events,
        )?;
        projection::attach_matches(&mut outcome, &state.causal, &state.effect_outbox, tenant, id, now);
        Ok(outcome)
    }
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
fn personal_samples(tenant: &str, id: &str) -> std::collections::BTreeMap<String, model::RuleSampleEvent> {
    use model::RuleSampleEvent;
    // Identical request-local examples for projection and PREVIEW. Never
    // persist examples or read live messages into the editor.
    [
        ("sample-link", "MESSAGE"),
        ("sample-join", "JOIN_OBSERVED"),
        ("sample-flood", "MODERATION_FACT"),
        ("sample-flood-suppressed", "MODERATION_FACT"),
        ("sample-group-burst", "MODERATION_FACT"),
    ].into_iter().map(|(key, trigger)| {
        let message = trigger == "MESSAGE";
        let group = key == "sample-group-burst";
        let flood = matches!(key, "sample-flood" | "sample-flood-suppressed");
        (key.to_owned(), RuleSampleEvent {
            id: key.into(),
            tenant_id: tenant.into(),
            resource_id: id.into(),
            trigger: trigger.into(),
            event_type: trigger.into(),
            event_text: message.then(|| "https://example.invalid/".into()),
            content_type: message.then(|| "text".into()),
            fact_kind: if group { Some(super::detectors::group_burst::KIND.into()) }
                else { flood.then(|| "FLOOD_THRESHOLD_EXCEEDED".into()) },
            fact_count: (flood || group).then_some(8),
            notification_eligible: flood.then_some(key == "sample-flood"),
            is_newcomer: (!group).then_some(trigger == "JOIN_OBSERVED"),
            is_bot: (!group).then_some(false),
        })
    }).collect()
}

/// Dispatches all 7 DEV-34 Rule Editor contracts inside a single PostgreSQL UOW.
pub(crate) fn dispatch_rule_editor_contract(
    child_id: &str,
    state: &mut crate::mfa::MfaState,
    ctx: &RuleEditorContext<'_>,
    req_val: &Value,
) -> Result<RuleEditorOutcome, RuleEditorError> {
    ensure_not_bootstrap(ctx)?;
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    if req_val.pointer("/scope/tenant_id").and_then(Value::as_str)
        .is_some_and(|id| super::ft_projects::is_personal_project(state, id))
    {
        return Err(RuleEditorError::forbidden("PERSONAL_RULE_SCOPE_REQUIRED"));
    }

    match child_id {
        "CR-09.rule.list.v1" => projection::handle_rule_list(
            &state.authority,
            &state.rule_editor,
            ctx,
            req_val,
        ),
        "CR-09.rule.draft.save.v1" => draft::handle_rule_draft_save(
            &state.authority,
            &state.entry,
            &mut state.rule_editor,
            ctx,
            req_val,
        ),
        "CR-09.rule.preview.v1" => preview::handle_rule_preview(
            &state.authority,
            &state.rule_editor,
            ctx,
            req_val,
        ),
        "CR-09.rule.publish.v1" => lifecycle::handle_rule_publish(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &mut state.rule_editor,
            ctx,
            req_val,
        ),
        "CR-09.rule.rollback.v1" => lifecycle::handle_rule_rollback(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &mut state.rule_editor,
            ctx,
            req_val,
        ),
        "CR-09.rule.disable.v1" => lifecycle::handle_rule_disable(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &mut state.rule_editor,
            ctx,
            req_val,
        ),
        "CR-09.rule.projection.v1" => projection::handle_rule_projection(
            &state.authority,
            &state.management_ops,
            &state.entry,
            &state.rule_editor,
            ctx,
            req_val,
        ),
        _ => Err(RuleEditorError::not_found("UNKNOWN_RULE_EDITOR_COMMAND")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_ctx(now_secs: i64, purpose: &'static str) -> RuleEditorContext<'static> {
        RuleEditorContext {
            subject_id: "subj-dev25-owner",
            session_id: "sess-rule-1",
            session_purpose: purpose,
            session_expires_at_secs: now_secs + 900,
            audience_bot_id: "bot-dev25-alpha",
            locale: "ru",
            correlation_id: "corr-rule-1",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    #[test]
    fn rule_editor_dispatch_rejects_bootstrap_and_covers_all_dev34_contracts() {
        let mut mfa = crate::mfa::MfaState::default();
        let boot_ctx = test_ctx(model::DEV34_SEED_TS_SECS, "BOOTSTRAP_RESTRICTED");
        let err = dispatch_rule_editor_contract(
            "CR-09.rule.list.v1",
            &mut mfa,
            &boot_ctx,
            &json!({}),
        )
        .expect_err("bootstrap session must fail");
        assert_eq!(err.status, 403);
        assert_eq!(err.detail_code, "BOOTSTRAP_SESSION_RESTRICTED");

        let std_ctx = test_ctx(model::DEV34_SEED_TS_SECS, "STANDARD");
        let unk = dispatch_rule_editor_contract("CR-99.unknown.v1", &mut mfa, &std_ctx, &json!({}))
            .expect_err("unknown command must return 404");
        assert_eq!(unk.status, 404);

        for cid in [
            "CR-09.rule.list.v1",
            "CR-09.rule.draft.save.v1",
            "CR-09.rule.preview.v1",
            "CR-09.rule.publish.v1",
            "CR-09.rule.rollback.v1",
            "CR-09.rule.disable.v1",
            "CR-09.rule.projection.v1",
        ] {
            assert!(is_dev34_rule_editor_contract(cid));
        }
        assert!(is_dev34_mutation_contract("CR-09.rule.draft.save.v1"));
        assert!(is_dev34_mutation_contract("CR-09.rule.publish.v1"));
        assert!(is_dev34_mutation_contract("CR-09.rule.rollback.v1"));
        assert!(is_dev34_mutation_contract("CR-09.rule.disable.v1"));
        assert!(!is_dev34_mutation_contract("CR-09.rule.list.v1"));
        assert!(!is_dev34_mutation_contract("CR-09.rule.preview.v1"));
        assert!(!is_dev34_mutation_contract("CR-09.rule.projection.v1"));
    }
}

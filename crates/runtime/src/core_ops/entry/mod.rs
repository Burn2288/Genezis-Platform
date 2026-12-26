//! DEV-29 Wave 1 (S1): Entry Control, Guard, Fallback, Reminder, ModerationRestriction
//! and Unified Operations shared context, Step-Up helper, idempotency/receipt/audit
//! helpers, contract dispatcher, and synthetic `/v2/testing/entry-event` dispatcher.
//!
//! Security & architectural invariants:
//! - Strictly rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`).
//! - Reuses accepted DEV-26/DEV-27 `management_ops::consume_step_up_proof_shared` so
//!   `ManagementOpsState::proofs` and `StepUpState::proofs` stay atomically synchronized.
//! - Uses caller-supplied UTC `now_secs` only; zero ambient `chrono::Utc::now()` calls.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains).
#![allow(dead_code)]

pub mod fallback;
pub mod flexible;
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) mod lift_recheck;
pub mod guard;
pub mod model;
pub mod operations;
pub mod policy;
pub mod reminder;
pub mod strict;

use crate::{
    core_ops::management_ops::{
        ActorContext, ManagementError, ManagementOpsState, consume_step_up_proof_shared,
    },
    mfa::step_up::StepUpState,
};
use chrono::{DateTime, SecondsFormat, Utc};
use model::{
    EntryAuditEvent, EntryCommitReceipt, EntryControlState, EntryError, EntryEventRecord,
    EntryIdempotencyRecord, is_valid_opaque_id,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};

const ENTRY_IDEM_DOMAIN: &[u8] = b"DEV29_ENTRY_IDEM_V1\0";

// ============================================================================
// Shared Execution Context, Wire Scope & Outcome Types
// ============================================================================

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntrySecurityReferencesInput {
    #[serde(default)]
    pub proof_id: Option<String>,
    #[serde(default)]
    pub approval_ids: Option<Vec<String>>,
    #[serde(default)]
    pub jit_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntryWireScope {
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub tenant_id: Option<String>,
    #[serde(default)]
    pub resource_id: Option<String>,
}

impl EntryWireScope {
    pub fn require_tenant_scope(&self) -> Result<(String, Option<String>), EntryError> {
        if let Some(ref k) = self.kind {
            if k != "TENANT" {
                return Err(EntryError::invalid_request_field(
                    "TENANT_SCOPE_REQUIRED",
                    "scope.kind",
                    "TENANT_REQUIRED",
                ));
            }
        }
        let Some(ref tenant_id) = self.tenant_id else {
            return Err(EntryError::invalid_request_field(
                "TENANT_ID_REQUIRED",
                "scope.tenant_id",
                "REQUIRED",
            ));
        };
        if !is_valid_opaque_id(tenant_id) {
            return Err(EntryError::invalid_request_field(
                "TENANT_ID_INVALID",
                "scope.tenant_id",
                "FORMAT",
            ));
        }
        if let Some(ref rid) = self.resource_id {
            if !is_valid_opaque_id(rid) {
                return Err(EntryError::invalid_request_field(
                    "RESOURCE_ID_INVALID",
                    "scope.resource_id",
                    "FORMAT",
                ));
            }
        }
        Ok((tenant_id.clone(), self.resource_id.clone()))
    }
}

/// Authenticated execution context passed from `browser_session.rs` into DEV-29 handlers.
#[derive(Clone, Debug)]
pub struct EntryContext<'a> {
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
    pub security_references: Option<EntrySecurityReferencesInput>,
}

impl<'a> EntryContext<'a> {
    pub fn as_actor_context(&self) -> ActorContext<'a> {
        ActorContext {
            subject_id: self.subject_id,
            session_id: self.session_id,
            purpose: self.session_purpose,
            now_secs: self.now_secs,
            session_expires_at_secs: self.session_expires_at_secs,
            correlation_id: self.correlation_id,
        }
    }
}

#[derive(Clone, Debug)]
pub struct EntryOutcome {
    pub envelope: Value,
    pub mutated: bool,
}

impl EntryOutcome {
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
// Shared Security, Step-Up, Idempotency, Receipt & Audit Helpers for S2..S8
// ============================================================================

pub fn ensure_not_bootstrap(ctx: &EntryContext<'_>) -> Result<(), EntryError> {
    if ctx.session_purpose == "BOOTSTRAP_RESTRICTED" {
        return Err(EntryError::forbidden("BOOTSTRAP_SESSION_RESTRICTED"));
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
    hasher.update(ENTRY_IDEM_DOMAIN);
    hasher.update(command_id.as_bytes());
    hasher.update(b"\0");
    let serialized = serde_json::to_vec(payload).unwrap_or_default();
    hasher.update(&serialized);
    encode_hex(&hasher.finalize())
}

pub fn fresh_id(entry: &mut EntryControlState, prefix: &str) -> String {
    let seq = entry.next_seq();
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

pub fn map_management_error(err: ManagementError) -> EntryError {
    match err.contract_code {
        "INVALID_REQUEST" => EntryError::invalid_request(err.detail_code),
        "UNAUTHENTICATED" => EntryError::unauthenticated(err.detail_code),
        "FORBIDDEN" | "BOT_TOKEN_NOT_OWNER_IDENTITY" => EntryError::forbidden(err.detail_code),
        "NOT_FOUND" => EntryError::not_found(err.detail_code),
        "VERSION_CONFLICT" => EntryError::version_conflict(err.detail_code),
        "IDEMPOTENCY_CONFLICT" => EntryError::idempotency_conflict(err.detail_code),
        "INVALID_STATE" => EntryError::invalid_state(err.detail_code),
        "CHALLENGE_EXPIRED" => EntryError::challenge_expired(err.detail_code),
        _ => EntryError::unavailable(err.detail_code),
    }
}

pub fn check_idempotency(
    entry: &EntryControlState,
    command_id: &str,
    subject_id: &str,
    idempotency_key: &str,
    payload_sha256: &str,
) -> Result<Option<Value>, EntryError> {
    let key = EntryControlState::idempotency_key(command_id, subject_id, idempotency_key);
    let Some(existing) = entry.idempotency.get(&key) else {
        return Ok(None);
    };
    if existing.payload_sha256 != payload_sha256 {
        return Err(EntryError::idempotency_conflict(
            "IDEMPOTENCY_PAYLOAD_MISMATCH",
        ));
    }
    Ok(Some(existing.response.clone()))
}

pub fn store_idempotency(
    entry: &mut EntryControlState,
    command_id: &str,
    subject_id: &str,
    idempotency_key: &str,
    payload_sha256: String,
    result: Value,
    now_secs: i64,
) {
    let key = EntryControlState::idempotency_key(command_id, subject_id, idempotency_key);
    entry.idempotency.insert(
        key,
        EntryIdempotencyRecord {
            command_id: command_id.to_owned(),
            subject_id: subject_id.to_owned(),
            payload_sha256,
            response: result,
            recorded_at_secs: now_secs,
        },
    );
}

pub fn record_commit_receipt(
    entry: &mut EntryControlState,
    command_id: &str,
    ctx: &EntryContext<'_>,
    tenant_id: &str,
    target_id: &str,
    version: u64,
) -> String {
    let receipt_id = fresh_id(entry, "rcpt-entry");
    entry.commit_receipts.push(EntryCommitReceipt {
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

pub fn push_audit_event(
    entry: &mut EntryControlState,
    ctx: &EntryContext<'_>,
    command_id: &str,
    tenant_id: &str,
    target_id: &str,
    outcome: &str,
) {
    let audit_id = fresh_id(entry, "aud-entry");
    entry.audit_events.push(EntryAuditEvent {
        audit_id,
        command_id: command_id.to_owned(),
        actor_subject_id: ctx.subject_id.to_owned(),
        tenant_id: tenant_id.to_owned(),
        target_id: target_id.to_owned(),
        outcome: outcome.to_owned(),
        correlation_id: ctx.correlation_id.to_owned(),
        recorded_at_secs: ctx.now_secs,
    });
}

pub fn push_event(
    entry: &mut EntryControlState,
    event_type: &str,
    tenant_id: &str,
    resource_id: &str,
    target_id: &str,
    ctx: &EntryContext<'_>,
    payload: Value,
) {
    let event_id = fresh_id(entry, "evt-entry");
    entry.events.push(EntryEventRecord {
        event_id,
        event_type: event_type.to_owned(),
        tenant_id: tenant_id.to_owned(),
        resource_id: resource_id.to_owned(),
        target_id: target_id.to_owned(),
        subject_id: ctx.subject_id.to_owned(),
        correlation_id: ctx.correlation_id.to_owned(),
        payload,
        recorded_at_secs: ctx.now_secs,
    });
}

/// Verifies and consumes a single-use intent-bound Step-Up proof reusing accepted
/// DEV-26/DEV-27 `management_ops::consume_step_up_proof_shared` so both
/// `ManagementOpsState::proofs` and `StepUpState::proofs` stay atomically synchronized.
#[allow(clippy::too_many_arguments)]
pub fn verify_and_consume_entry_step_up(
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    sec_refs: Option<&EntrySecurityReferencesInput>,
    ctx: &EntryContext<'_>,
    expected_tenant_id: &str,
    expected_command_id: &str,
    expected_target_id: Option<&str>,
    require_target_match: bool,
) -> Result<String, EntryError> {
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
// DEV-29 Contract Routing Table & Unified Dispatchers
// ============================================================================

/// Returns `true` for the 6 new DEV-29 entry contracts.
pub fn is_dev29_entry_contract(child_id: &str) -> bool {
    matches!(
        child_id,
        "CR-08.restriction.apply.v1"
            | "CR-08.restriction.lift.v1"
            | "CR-10.operation.reconcile.v1"
            | "CR-10.operation.cancel.v1"
            | "CR-04.entry.projection.v1"
            | "CR-04.entry.action.v1"
    )
}

/// Returns `true` for all contracts handled by the unified DEV-29 entry dispatcher
/// (the 6 new DEV-29 contracts + unified DEV-26/DEV-29 `CR-01.resource.update.v1`
/// and `CR-10.operation.{list,read}.v1`).
pub fn is_dev29_unified_contract(child_id: &str) -> bool {
    is_dev29_entry_contract(child_id)
        || matches!(
            child_id,
            "CR-01.resource.update.v1"
                | "CR-10.operation.list.v1"
                | "CR-10.operation.read.v1"
        )
}

/// Returns `true` for new DEV-29 mutating contracts requiring browser Origin + CSRF checks.
pub fn is_dev29_mutation_contract(child_id: &str) -> bool {
    matches!(
        child_id,
        "CR-08.restriction.apply.v1"
            | "CR-08.restriction.lift.v1"
            | "CR-10.operation.reconcile.v1"
            | "CR-10.operation.cancel.v1"
            | "CR-04.entry.action.v1"
    )
}

/// Static audit operation name passed into `mfa_store::write_op` on durable commits.
pub fn dev29_audit_operation_name(child_id: &str) -> &'static str {
    match child_id {
        "CR-01.resource.update.v1" => "dev26.resource.update.v1",
        "CR-08.restriction.apply.v1" => "dev29.restriction.apply.v1",
        "CR-08.restriction.lift.v1" => "dev29.restriction.lift.v1",
        "CR-10.operation.reconcile.v1" => "dev29.operation.reconcile.v1",
        "CR-10.operation.cancel.v1" => "dev29.operation.cancel.v1",
        "CR-04.entry.action.v1" => "dev29.entry.action.v1",
        _ => "dev29.entry.op.v1",
    }
}

/// Dispatches DEV-29 entry/restriction/operation contracts + unified DEV-26/29 resource
/// update & operation list/read inside a single PostgreSQL UOW.
pub(crate) fn dispatch_entry_contract(
    child_id: &str,
    state: &mut crate::mfa::MfaState,
    ctx: &EntryContext<'_>,
    req_val: &Value,
) -> Result<EntryOutcome, EntryError> {
    ensure_not_bootstrap(ctx)?;

    match child_id {
        "CR-01.resource.update.v1" => policy::handle_resource_update_unified(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &mut state.onboarding,
            &mut state.entry,
            ctx,
            req_val,
        ),
        "CR-08.restriction.apply.v1" => {
            flexible::handle_restriction_apply(&state.authority, &mut state.entry, ctx, req_val)
        }
        "CR-08.restriction.lift.v1" => {
            flexible::handle_restriction_lift(&state.authority, &mut state.entry, ctx, req_val)
        }
        "CR-10.operation.list.v1" => operations::handle_operation_list_unified(
            &state.authority,
            &state.management_ops,
            &state.entry,
            ctx,
            req_val,
        ),
        "CR-10.operation.read.v1" => operations::handle_operation_read_unified(
            &state.authority,
            &state.management_ops,
            &state.entry,
            ctx,
            req_val,
        ),
        "CR-10.operation.reconcile.v1" => {
            operations::handle_operation_reconcile(&state.authority, &mut state.entry, ctx, req_val)
        }
        "CR-10.operation.cancel.v1" => {
            operations::handle_operation_cancel(&state.authority, &mut state.entry, ctx, req_val)
        }
        "CR-04.entry.projection.v1" => operations::handle_entry_projection(
            &state.authority,
            &state.management_ops,
            &state.onboarding,
            &state.entry,
            ctx,
            req_val,
        ),
        "CR-04.entry.action.v1" => {
            let intent = req_val
                .get("input")
                .and_then(|i| i.get("intent"))
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    EntryError::invalid_request_field(
                        "ENTRY_ACTION_INTENT_REQUIRED",
                        "input.intent",
                        "REQUIRED",
                    )
                })?;
            match intent {
                "VERIFY_GUARD_CONFIG" => guard::handle_verify_guard_config(
                    &state.authority,
                    &mut state.management_ops,
                    &mut state.entry,
                    ctx,
                    req_val,
                ),
                "ANSWER_GUARD_QUERY" => {
                    guard::handle_answer_guard_query(&state.authority, &mut state.entry, ctx, req_val)
                }
                "COMPLETE_FLEXIBLE_ONBOARDING" => flexible::handle_complete_flexible_onboarding(
                    &state.authority,
                    &mut state.onboarding,
                    &mut state.entry,
                    ctx,
                    req_val,
                ),
                "REQUEST_FALLBACK_RECOVERY" => fallback::handle_request_fallback_recovery(
                    &state.authority,
                    &state.onboarding,
                    &mut state.entry,
                    ctx,
                    req_val,
                ),
                "SCHEDULE_REMINDER" => {
                    reminder::handle_schedule_reminder(&state.authority, &mut state.entry, ctx, req_val)
                }
                "EVALUATE_REMINDERS" => reminder::handle_evaluate_reminders(
                    &state.authority,
                    &mut state.entry,
                    ctx,
                    req_val,
                ),
                "CANCEL_REMINDER" => {
                    reminder::handle_cancel_reminder(&state.authority, &mut state.entry, ctx, req_val)
                }
                _ => Err(EntryError::invalid_request_field(
                    "UNKNOWN_ENTRY_ACTION_INTENT",
                    "input.intent",
                    "UNSUPPORTED",
                )),
            }
        }
        _ => Err(EntryError::not_found("UNKNOWN_ENTRY_COMMAND")),
    }
}

/// Dispatches loopback synthetic testing events (`POST /v2/testing/entry-event`) into
/// the owning Wave 2 submodules inside a single PostgreSQL UOW.
pub(crate) fn dispatch_entry_testing_event(
    kind: &str,
    state: &mut crate::mfa::MfaState,
    payload: &Value,
    now_secs: i64,
) -> Result<(&'static str, Value), EntryError> {
    match kind {
        "GUARD_CAPABILITY_UPDATE" => {
            let res = guard::handle_testing_guard_capability_update(
                &mut state.entry,
                &mut state.management_ops,
                payload,
                now_secs,
            )?;
            Ok(("dev29.testing.guard_capability_update.v1", res))
        }
        "GUARD_ASSIGNMENT_UPDATE" => {
            let res = guard::handle_testing_guard_assignment_update(
                &mut state.entry,
                &mut state.management_ops,
                payload,
                now_secs,
            )?;
            Ok(("dev29.testing.guard_assignment_update.v1", res))
        }
        "CHAT_JOIN_REQUEST" => {
            let res = strict::handle_testing_chat_join_request(
                &mut state.entry,
                &state.onboarding,
                payload,
                now_secs,
            )?;
            Ok(("dev29.testing.chat_join_request.v1", res))
        }
        "GUARD_QUERY_EXPIRE" => {
            let res = guard::handle_testing_guard_query_expire(&mut state.entry, payload, now_secs)?;
            Ok(("dev29.testing.guard_query_expire.v1", res))
        }
        "CHAT_MEMBER_JOIN_DIRECT" => {
            let res = fallback::handle_testing_chat_member_join_direct(
                &mut state.entry,
                &state.onboarding,
                payload,
                now_secs,
            )?;
            Ok(("dev29.testing.chat_member_join_direct.v1", res))
        }
        "MY_CHAT_MEMBER_RIGHTS_CHANGE" => {
            let res = guard::handle_testing_my_chat_member_rights_change(
                &mut state.entry,
                &mut state.management_ops,
                payload,
                now_secs,
            )?;
            Ok(("dev29.testing.my_chat_member_rights_change.v1", res))
        }
        "CHANNEL_DISCUSSION_EVENT" => {
            let res = fallback::handle_testing_channel_discussion_event(
                &mut state.entry,
                payload,
                now_secs,
            )?;
            Ok(("dev29.testing.channel_discussion_event.v1", res))
        }
        "REMINDER_TICK" => {
            let res = reminder::handle_testing_reminder_tick(&mut state.entry, payload, now_secs)?;
            Ok(("dev29.testing.reminder_tick.v1", res))
        }
        "OPERATION_OUTCOME_REPORT" => {
            let res = operations::handle_testing_operation_outcome_report(
                &mut state.entry,
                payload,
                now_secs,
            )?;
            Ok(("dev29.testing.operation_outcome_report.v1", res))
        }
        _ => Err(EntryError::invalid_request("UNKNOWN_ENTRY_EVENT_KIND")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_ctx(now_secs: i64, purpose: &'static str) -> EntryContext<'static> {
        EntryContext {
            subject_id: "subj-dev25-owner",
            session_id: "sess-entry-1",
            session_purpose: purpose,
            session_expires_at_secs: now_secs + 900,
            audience_bot_id: "bot-dev25-alpha",
            locale: "ru",
            correlation_id: "corr-entry-1",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    #[test]
    fn entry_dispatch_rejects_bootstrap_sessions_and_unknown_commands() {
        let mut mfa = crate::mfa::MfaState::default();
        let boot_ctx = test_ctx(1_796_600_000, "BOOTSTRAP_RESTRICTED");
        let err = dispatch_entry_contract("CR-04.entry.projection.v1", &mut mfa, &boot_ctx, &json!({}))
            .expect_err("bootstrap session must fail");
        assert_eq!(err.status, 403);
        assert_eq!(err.detail_code, "BOOTSTRAP_SESSION_RESTRICTED");

        let std_ctx = test_ctx(1_796_600_000, "STANDARD");
        let unk = dispatch_entry_contract("CR-99.unknown.v1", &mut mfa, &std_ctx, &json!({}))
            .expect_err("unknown command must return 404");
        assert_eq!(unk.status, 404);
    }

    #[test]
    fn entry_contract_routing_predicates_cover_all_dev29_contracts() {
        assert!(is_dev29_entry_contract("CR-08.restriction.apply.v1"));
        assert!(is_dev29_entry_contract("CR-08.restriction.lift.v1"));
        assert!(is_dev29_entry_contract("CR-10.operation.reconcile.v1"));
        assert!(is_dev29_entry_contract("CR-10.operation.cancel.v1"));
        assert!(is_dev29_entry_contract("CR-04.entry.projection.v1"));
        assert!(is_dev29_entry_contract("CR-04.entry.action.v1"));
        assert!(!is_dev29_mutation_contract("CR-04.entry.projection.v1"));
        assert!(is_dev29_mutation_contract("CR-08.restriction.apply.v1"));
        assert!(is_dev29_unified_contract("CR-01.resource.update.v1"));
        assert!(is_dev29_unified_contract("CR-10.operation.list.v1"));
        assert!(is_dev29_unified_contract("CR-10.operation.read.v1"));
    }
}

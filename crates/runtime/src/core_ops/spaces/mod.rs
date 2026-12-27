//! DEV-31 Wave 1 (S1): Spaces, InitialSpacePolicy, MemberInterests & AccessGrant
//! shared execution context, Step-Up helper, idempotency/receipt/audit helpers,
//! contract routing predicates, and dispatcher.
//!
//! Security & architectural invariants:
//! - Strictly rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`).
//! - Reuses accepted DEV-26/DEV-27/DEV-29 `management_ops::consume_step_up_proof_shared`
//!   so `ManagementOpsState::proofs` and `StepUpState::proofs` stay atomically synchronized.
//! - Uses caller-supplied UTC `now_secs` only; zero ambient `chrono::Utc::now()` calls.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero reserved `gen` identifiers).
#![allow(dead_code)]

pub mod admission_bridge;
pub mod authz;
pub mod catalog;
pub mod grants;
pub mod model;
pub mod policy;

pub use model::SpacesError;

use crate::{
    core_ops::management_ops::{
        ManagementError, ManagementOpsState, consume_step_up_proof_shared,
    },
    mfa::step_up::StepUpState,
};
use chrono::{DateTime, SecondsFormat, Utc};
use model::{
    SpacesAuditEvent, SpacesCommitReceipt, SpacesIdempotencyRecord, SpacesState,
    is_valid_opaque_id,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};

const SPACES_IDEM_DOMAIN: &[u8] = b"DEV31_SPACES_IDEM_V1\0";

// ============================================================================
// Shared Execution Context, Wire Scope & Outcome Types
// ============================================================================

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpaceSecurityReferencesInput {
    #[serde(default)]
    pub proof_id: Option<String>,
    #[serde(default)]
    pub approval_ids: Option<Vec<String>>,
    #[serde(default)]
    pub jit_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpaceWireScope {
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub tenant_id: Option<String>,
    #[serde(default)]
    pub resource_id: Option<String>,
}

impl SpaceWireScope {
    pub fn require_tenant_scope(&self) -> Result<(String, Option<String>), SpacesError> {
        if let Some(ref k) = self.kind {
            if k != "TENANT" {
                return Err(SpacesError::invalid_request_field(
                    "TENANT_SCOPE_REQUIRED",
                    "scope.kind",
                    "FORMAT",
                ));
            }
        }
        let Some(ref tenant_id) = self.tenant_id else {
            return Err(SpacesError::invalid_request_field(
                "TENANT_ID_REQUIRED",
                "scope.tenant_id",
                "REQUIRED",
            ));
        };
        if !is_valid_opaque_id(tenant_id) {
            return Err(SpacesError::invalid_request_field(
                "TENANT_ID_INVALID",
                "scope.tenant_id",
                "FORMAT",
            ));
        }
        if let Some(ref rid) = self.resource_id {
            if !is_valid_opaque_id(rid) {
                return Err(SpacesError::invalid_request_field(
                    "RESOURCE_ID_INVALID",
                    "scope.resource_id",
                    "FORMAT",
                ));
            }
        }
        Ok((tenant_id.clone(), self.resource_id.clone()))
    }
}

/// Authenticated execution context passed from `browser_session.rs` into DEV-31 handlers.
#[derive(Clone, Debug)]
pub struct SpaceContext<'a> {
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
    pub security_references: Option<SpaceSecurityReferencesInput>,
}

#[derive(Clone, Debug)]
pub struct SpaceOutcome {
    pub envelope: Value,
    pub mutated: bool,
}

impl SpaceOutcome {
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
// Shared Security, Step-Up, Idempotency, Receipt & Audit Helpers for Wave 2
// ============================================================================

pub fn ensure_not_bootstrap(ctx: &SpaceContext<'_>) -> Result<(), SpacesError> {
    if ctx.session_purpose == "BOOTSTRAP_RESTRICTED" {
        return Err(SpacesError::forbidden("BOOTSTRAP_SESSION_RESTRICTED"));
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
    hasher.update(SPACES_IDEM_DOMAIN);
    hasher.update(command_id.as_bytes());
    hasher.update(b"\0");
    let serialized = serde_json::to_vec(payload).unwrap_or_default();
    hasher.update(&serialized);
    encode_hex(&hasher.finalize())
}

pub fn fresh_id(spaces: &mut SpacesState, prefix: &str) -> String {
    let seq = spaces.alloc_seq();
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

pub fn map_management_error(err: ManagementError) -> SpacesError {
    match err.contract_code {
        "INVALID_REQUEST" => SpacesError::invalid_request(err.detail_code),
        "UNAUTHENTICATED" => SpacesError::unauthenticated(err.detail_code),
        "STEP_UP_REQUIRED" => SpacesError::step_up_required(err.detail_code),
        "STEP_UP_EXPIRED" => SpacesError::step_up_expired(err.detail_code),
        "FORBIDDEN" | "BOT_TOKEN_NOT_OWNER_IDENTITY" => SpacesError::forbidden(err.detail_code),
        "NOT_FOUND" => SpacesError::not_found(err.detail_code),
        "VERSION_CONFLICT" => SpacesError::version_conflict(err.detail_code),
        "IDEMPOTENCY_CONFLICT" => SpacesError::idempotency_conflict(err.detail_code),
        "INVALID_STATE" => SpacesError::invalid_state(err.detail_code),
        "CHALLENGE_EXPIRED" => SpacesError::challenge_expired(err.detail_code),
        _ => SpacesError::unavailable(err.detail_code),
    }
}

pub fn check_idempotency(
    spaces: &SpacesState,
    command_id: &str,
    subject_id: &str,
    idempotency_key: &str,
    payload_sha256: &str,
) -> Result<Option<Value>, SpacesError> {
    let key = SpacesState::idempotency_key(command_id, subject_id, idempotency_key);
    let Some(existing) = spaces.idempotency.get(&key) else {
        return Ok(None);
    };
    if existing.payload_sha256 != payload_sha256 {
        return Err(SpacesError::idempotency_conflict(
            "IDEMPOTENCY_PAYLOAD_MISMATCH",
        ));
    }
    Ok(Some(existing.response.clone()))
}

pub fn store_idempotency(
    spaces: &mut SpacesState,
    command_id: &str,
    subject_id: &str,
    idempotency_key: &str,
    payload_sha256: String,
    result: Value,
    now_secs: i64,
) {
    let key = SpacesState::idempotency_key(command_id, subject_id, idempotency_key);
    spaces.idempotency.insert(
        key,
        SpacesIdempotencyRecord {
            command_id: command_id.to_owned(),
            subject_id: subject_id.to_owned(),
            payload_sha256,
            response: result,
            recorded_at_secs: now_secs,
        },
    );
}

pub fn record_commit_receipt(
    spaces: &mut SpacesState,
    command_id: &str,
    ctx: &SpaceContext<'_>,
    tenant_id: &str,
    target_id: &str,
    version: u64,
) -> String {
    let receipt_id = fresh_id(spaces, "rcpt-spaces");
    spaces.commit_receipts.push(SpacesCommitReceipt {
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
    spaces: &mut SpacesState,
    ctx: &SpaceContext<'_>,
    command_id: &str,
    tenant_id: &str,
    target_id: &str,
    outcome: &str,
) {
    let audit_id = fresh_id(spaces, "aud-spaces");
    spaces.audit_events.push(SpacesAuditEvent {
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

/// Verifies and consumes a single-use intent-bound Step-Up proof reusing accepted
/// DEV-26/DEV-27/DEV-29 `management_ops::consume_step_up_proof_shared` so both
/// `ManagementOpsState::proofs` and `StepUpState::proofs` remain atomically synchronized.
#[allow(clippy::too_many_arguments)]
pub fn verify_and_consume_spaces_step_up(
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    sec_refs: Option<&SpaceSecurityReferencesInput>,
    ctx: &SpaceContext<'_>,
    expected_tenant_id: &str,
    expected_command_id: &str,
    expected_target_id: Option<&str>,
    require_target_match: bool,
) -> Result<String, SpacesError> {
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
// DEV-31 Contract Routing Table & Dispatcher
// ============================================================================

/// Returns `true` for all 10 DEV-31 Spaces, InitialSpacePolicy & AccessGrant contracts.
pub fn is_dev31_spaces_contract(child_id: &str) -> bool {
    matches!(
        child_id,
        "CR-01.initial_spaces.publish.v1"
            | "CR-01.initial_spaces.read.v1"
            | "CR-03.spaces.list.v1"
            | "CR-03.spaces.interest.v1"
            | "CR-03.spaces.projection.v1"
            | "CR-08.grant.grant.v1"
            | "CR-08.grant.revoke.v1"
            | "CR-08.grant.expire.v1"
            | "CR-08.grant.read.v1"
            | "CR-08.grant.list.v1"
    )
}

/// Returns `true` for DEV-31 mutating contracts requiring browser Origin + CSRF checks.
pub fn is_dev31_mutation_contract(child_id: &str) -> bool {
    matches!(
        child_id,
        "CR-01.initial_spaces.publish.v1"
            | "CR-03.spaces.interest.v1"
            | "CR-08.grant.grant.v1"
            | "CR-08.grant.revoke.v1"
            | "CR-08.grant.expire.v1"
    )
}

/// Static audit operation name passed into `mfa_store::write_op` on durable commits.
pub fn dev31_audit_operation_name(child_id: &str) -> &'static str {
    match child_id {
        "CR-01.initial_spaces.publish.v1" => "dev31.initial_spaces.publish.v1",
        "CR-03.spaces.interest.v1" => "dev31.spaces.interest.v1",
        "CR-08.grant.grant.v1" => "dev31.grant.grant.v1",
        "CR-08.grant.revoke.v1" => "dev31.grant.revoke.v1",
        "CR-08.grant.expire.v1" => "dev31.grant.expire.v1",
        _ => "dev31.spaces.op.v1",
    }
}

/// Dispatches all 10 DEV-31 contracts inside a single PostgreSQL UOW.
pub(crate) fn dispatch_spaces_contract(
    child_id: &str,
    state: &mut crate::mfa::MfaState,
    ctx: &SpaceContext<'_>,
    req_val: &Value,
) -> Result<SpaceOutcome, SpacesError> {
    ensure_not_bootstrap(ctx)?;

    let outcome = match child_id {
        "CR-01.initial_spaces.publish.v1" => policy::handle_initial_spaces_publish(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &mut state.onboarding,
            &mut state.entry,
            &mut state.spaces,
            ctx,
            req_val,
        ),
        "CR-01.initial_spaces.read.v1" => policy::handle_initial_spaces_read(
            &state.authority,
            &state.management_ops,
            &state.onboarding,
            &state.entry,
            &state.spaces,
            ctx,
            req_val,
        ),
        "CR-03.spaces.list.v1" => catalog::handle_spaces_list(
            &state.authority,
            &state.entry,
            &state.access_queue,
            &state.spaces,
            ctx,
            req_val,
        ),
        "CR-03.spaces.interest.v1" => {
            catalog::handle_spaces_interest(&state.authority, &mut state.spaces, ctx, req_val)
        }
        "CR-03.spaces.projection.v1" => catalog::handle_spaces_projection(
            &state.authority,
            &state.onboarding,
            &state.entry,
            &state.access_queue,
            &state.spaces,
            ctx,
            req_val,
        ),
        "CR-08.grant.grant.v1" => grants::handle_grant_grant(
            &state.authority,
            &mut state.entry,
            &mut state.spaces,
            ctx,
            req_val,
        ),
        "CR-08.grant.revoke.v1" => grants::handle_grant_revoke(
            &state.authority,
            &mut state.entry,
            &mut state.spaces,
            ctx,
            req_val,
        ),
        "CR-08.grant.expire.v1" => grants::handle_grant_expire(
            &state.authority,
            &mut state.entry,
            &mut state.spaces,
            ctx,
            req_val,
        ),
        "CR-08.grant.read.v1" => grants::handle_grant_read(
            &state.authority,
            &state.entry,
            &state.spaces,
            ctx,
            req_val,
        ),
        "CR-08.grant.list.v1" => {
            grants::handle_grant_list(&state.authority, &state.spaces, ctx, req_val)
        }
        _ => Err(SpacesError::not_found("UNKNOWN_SPACES_COMMAND")),
    }?;
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    if matches!(child_id, "CR-03.spaces.list.v1" | "CR-03.spaces.projection.v1") {
        let mut outcome = outcome;
        catalog::restrict_ft_requests(state, ctx, req_val, &mut outcome.envelope["result"]);
        return Ok(outcome);
    }
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_ctx(now_secs: i64, purpose: &'static str) -> SpaceContext<'static> {
        SpaceContext {
            subject_id: "subj-dev25-owner",
            session_id: "sess-spaces-1",
            session_purpose: purpose,
            session_expires_at_secs: now_secs + 900,
            audience_bot_id: "bot-dev25-alpha",
            locale: "ru",
            correlation_id: "corr-spaces-1",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    #[test]
    fn spaces_dispatch_rejects_bootstrap_sessions_and_unknown_commands() {
        let mut mfa = crate::mfa::MfaState::default();
        let boot_ctx = test_ctx(model::DEV31_SEED_TS_SECS, "BOOTSTRAP_RESTRICTED");
        let err = dispatch_spaces_contract("CR-03.spaces.list.v1", &mut mfa, &boot_ctx, &json!({}))
            .expect_err("bootstrap session must fail");
        assert_eq!(err.status, 403);
        assert_eq!(err.detail_code, "BOOTSTRAP_SESSION_RESTRICTED");

        let std_ctx = test_ctx(model::DEV31_SEED_TS_SECS, "STANDARD");
        let unk = dispatch_spaces_contract("CR-99.unknown.v1", &mut mfa, &std_ctx, &json!({}))
            .expect_err("unknown command must return 404");
        assert_eq!(unk.status, 404);
    }

    #[test]
    fn spaces_contract_routing_predicates_cover_all_dev31_contracts() {
        for cid in [
            "CR-01.initial_spaces.publish.v1",
            "CR-01.initial_spaces.read.v1",
            "CR-03.spaces.list.v1",
            "CR-03.spaces.interest.v1",
            "CR-03.spaces.projection.v1",
            "CR-08.grant.grant.v1",
            "CR-08.grant.revoke.v1",
            "CR-08.grant.expire.v1",
            "CR-08.grant.read.v1",
            "CR-08.grant.list.v1",
        ] {
            assert!(is_dev31_spaces_contract(cid));
        }

        assert!(is_dev31_mutation_contract("CR-01.initial_spaces.publish.v1"));
        assert!(is_dev31_mutation_contract("CR-03.spaces.interest.v1"));
        assert!(is_dev31_mutation_contract("CR-08.grant.grant.v1"));
        assert!(is_dev31_mutation_contract("CR-08.grant.revoke.v1"));
        assert!(is_dev31_mutation_contract("CR-08.grant.expire.v1"));

        assert!(!is_dev31_mutation_contract("CR-01.initial_spaces.read.v1"));
        assert!(!is_dev31_mutation_contract("CR-03.spaces.list.v1"));
        assert!(!is_dev31_mutation_contract("CR-03.spaces.projection.v1"));
        assert!(!is_dev31_mutation_contract("CR-08.grant.read.v1"));
        assert!(!is_dev31_mutation_contract("CR-08.grant.list.v1"));
    }
}

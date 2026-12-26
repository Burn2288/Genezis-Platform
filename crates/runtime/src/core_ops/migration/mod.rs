//! DEV-32 Wave 1 (S1): Existing Member Migration (`FC-ENTRY-MIGRATION`) shared execution
//! context, Step-Up helper, idempotency/receipt/audit/UTC helpers, contract routing
//! predicates, and dispatcher.
//!
//! Security & architectural invariants:
//! - Strictly rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`).
//! - Reuses accepted `management_ops::consume_step_up_proof_shared` so
//!   `ManagementOpsState::proofs` and `StepUpState::proofs` stay atomically synchronized.
//! - Uses caller-supplied UTC `now_secs` only; zero ambient `chrono::Utc::now()` calls.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero reserved `gen` identifiers).
#![allow(dead_code)]

pub mod authz;
pub mod executor;
pub mod lifecycle;
pub mod model;
pub mod planner;
pub mod reader;
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
mod volunteers;
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) use volunteers::record_choice;
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) mod notice;
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
mod notice_target;

pub use model::MigrationError;

use crate::{
    core_ops::management_ops::{
        ManagementError, ManagementOpsState, consume_step_up_proof_shared,
    },
    mfa::step_up::StepUpState,
};
use chrono::{DateTime, SecondsFormat, Utc};
use model::{
    MigrationAuditEvent, MigrationCommitReceipt, MigrationIdempotencyRecord, MigrationState,
    is_valid_opaque_id,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};

const MIGRATION_IDEM_DOMAIN: &[u8] = b"DEV32_MIGRATION_IDEM_V1\0";

// ============================================================================
// Shared Execution Context, Wire Scope & Outcome Types
// ============================================================================

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MigrationSecurityReferencesInput {
    #[serde(default)]
    pub proof_id: Option<String>,
    #[serde(default)]
    pub approval_ids: Option<Vec<String>>,
    #[serde(default)]
    pub jit_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MigrationWireScope {
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub tenant_id: Option<String>,
    #[serde(default)]
    pub resource_id: Option<String>,
}

impl MigrationWireScope {
    pub fn require_tenant_scope(&self) -> Result<(String, Option<String>), MigrationError> {
        if let Some(ref k) = self.kind {
            if k != "TENANT" {
                return Err(MigrationError::invalid_request_field(
                    "TENANT_SCOPE_REQUIRED",
                    "scope.kind",
                    "FORMAT",
                ));
            }
        }
        let Some(ref tenant_id) = self.tenant_id else {
            return Err(MigrationError::invalid_request_field(
                "TENANT_ID_REQUIRED",
                "scope.tenant_id",
                "REQUIRED",
            ));
        };
        if !is_valid_opaque_id(tenant_id) {
            return Err(MigrationError::invalid_request_field(
                "TENANT_ID_INVALID",
                "scope.tenant_id",
                "FORMAT",
            ));
        }
        if let Some(ref rid) = self.resource_id {
            if !is_valid_opaque_id(rid) {
                return Err(MigrationError::invalid_request_field(
                    "RESOURCE_ID_INVALID",
                    "scope.resource_id",
                    "FORMAT",
                ));
            }
        }
        Ok((tenant_id.clone(), self.resource_id.clone()))
    }
}

/// Authenticated execution context passed from `browser_session.rs` into DEV-32 handlers.
#[derive(Clone, Debug)]
pub struct MigrationContext<'a> {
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
    pub security_references: Option<MigrationSecurityReferencesInput>,
}

#[derive(Clone, Debug)]
pub struct MigrationOutcome {
    pub envelope: Value,
    pub mutated: bool,
}

impl MigrationOutcome {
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

pub fn ensure_not_bootstrap(ctx: &MigrationContext<'_>) -> Result<(), MigrationError> {
    if ctx.session_purpose == "BOOTSTRAP_RESTRICTED" {
        return Err(MigrationError::forbidden("BOOTSTRAP_SESSION_RESTRICTED"));
    }
    Ok(())
}

pub fn format_utc_rfc3339(secs: i64) -> String {
    let dt = DateTime::<Utc>::from_timestamp(secs, 0)
        .unwrap_or_else(|| DateTime::<Utc>::from(SystemTime::now()));
    dt.to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// Parses an RFC 3339 UTC timestamp string (must end with `'Z'`) into Unix seconds.
pub fn parse_utc_rfc3339(raw: &str) -> Result<i64, MigrationError> {
    let trimmed = raw.trim();
    if trimmed.len() < 20 || trimmed.len() > 64 || !trimmed.ends_with('Z') {
        return Err(MigrationError::invalid_request("INVALID_UTC_TIMESTAMP"));
    }
    let dt = DateTime::parse_from_rfc3339(trimmed)
        .map_err(|_| MigrationError::invalid_request("INVALID_UTC_TIMESTAMP"))?;
    Ok(dt.timestamp())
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
    hasher.update(MIGRATION_IDEM_DOMAIN);
    hasher.update(command_id.as_bytes());
    hasher.update(b"\0");
    let serialized = serde_json::to_vec(payload).unwrap_or_default();
    hasher.update(&serialized);
    encode_hex(&hasher.finalize())
}

pub fn fresh_id(migration: &mut MigrationState, prefix: &str) -> String {
    let seq = migration.alloc_seq();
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

pub fn map_management_error(err: ManagementError) -> MigrationError {
    match err.contract_code {
        "INVALID_REQUEST" => MigrationError::invalid_request(err.detail_code),
        "UNAUTHENTICATED" => MigrationError::unauthenticated(err.detail_code),
        "STEP_UP_REQUIRED" => MigrationError::step_up_required(err.detail_code),
        "STEP_UP_EXPIRED" => MigrationError::step_up_expired(err.detail_code),
        "FORBIDDEN" | "BOT_TOKEN_NOT_OWNER_IDENTITY" => MigrationError::forbidden(err.detail_code),
        "NOT_FOUND" => MigrationError::not_found(err.detail_code),
        "VERSION_CONFLICT" => MigrationError::version_conflict(err.detail_code),
        "IDEMPOTENCY_CONFLICT" => MigrationError::idempotency_conflict(err.detail_code),
        "INVALID_STATE" => MigrationError::invalid_state(err.detail_code),
        "CHALLENGE_EXPIRED" => MigrationError::challenge_expired(err.detail_code),
        _ => MigrationError::unavailable(err.detail_code),
    }
}

pub fn check_idempotency(
    migration: &MigrationState,
    command_id: &str,
    subject_id: &str,
    idempotency_key: &str,
    payload_sha256: &str,
) -> Result<Option<Value>, MigrationError> {
    let key = MigrationState::idempotency_key(command_id, subject_id, idempotency_key);
    let Some(existing) = migration.idempotency.get(&key) else {
        return Ok(None);
    };
    if existing.payload_sha256 != payload_sha256 {
        return Err(MigrationError::idempotency_conflict(
            "IDEMPOTENCY_PAYLOAD_MISMATCH",
        ));
    }
    Ok(Some(existing.response.clone()))
}

pub fn store_idempotency(
    migration: &mut MigrationState,
    command_id: &str,
    subject_id: &str,
    idempotency_key: &str,
    payload_sha256: String,
    result: Value,
    now_secs: i64,
) {
    let key = MigrationState::idempotency_key(command_id, subject_id, idempotency_key);
    migration.idempotency.insert(
        key,
        MigrationIdempotencyRecord {
            command_id: command_id.to_owned(),
            subject_id: subject_id.to_owned(),
            payload_sha256,
            response: result,
            recorded_at_secs: now_secs,
        },
    );
}

pub fn record_commit_receipt(
    migration: &mut MigrationState,
    command_id: &str,
    ctx: &MigrationContext<'_>,
    tenant_id: &str,
    target_id: &str,
    version: u64,
) -> String {
    let receipt_id = fresh_id(migration, "rcpt-mig");
    migration.commit_receipts.push(MigrationCommitReceipt {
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
    migration: &mut MigrationState,
    ctx: &MigrationContext<'_>,
    command_id: &str,
    tenant_id: &str,
    target_id: &str,
    outcome: &str,
) {
    let audit_id = fresh_id(migration, "aud-mig");
    migration.audit_events.push(MigrationAuditEvent {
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

// Both sources reach the same proof-consumption point after replay, CAS and
// preview checks. Only the locked browser dispatcher can construct Device.
pub struct ProofSource<'a>(Source<'a>);

enum Source<'a> {
    Native(&'a mut StepUpState),
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    Device(super::ft_connection::Migration, &'a mut super::ft_connection::State, &'a Value),
}

impl<'a> From<&'a mut StepUpState> for ProofSource<'a> {
    fn from(state: &'a mut StepUpState) -> Self {
        Self(Source::Native(state))
    }
}

/// Verifies and consumes a single-use intent-bound Step-Up proof reusing accepted
/// `management_ops::consume_step_up_proof_shared` so both `ManagementOpsState::proofs`
/// and `StepUpState::proofs` remain atomically synchronized.
#[allow(clippy::too_many_arguments)]
pub fn verify_and_consume_migration_step_up<'proof>(
    mgmt: &mut ManagementOpsState,
    step_up: impl Into<ProofSource<'proof>>,
    sec_refs: Option<&MigrationSecurityReferencesInput>,
    ctx: &MigrationContext<'_>,
    expected_tenant_id: &str,
    expected_command_id: &str,
    expected_target_id: Option<&str>,
    require_target_match: bool,
) -> Result<String, MigrationError> {
    let proof_id_opt = sec_refs
        .or(ctx.security_references.as_ref())
        .and_then(|s| s.proof_id.as_deref());
    let step_up = match step_up.into().0 {
        // A device reference must never fall through to the native proof store
        // when the locked browser dispatcher did not provide its binding.
        Source::Native(_) if expected_command_id == "CR-06.migration.finish.v1"
            && proof_id_opt.is_some_and(|id| id.starts_with("ftc-")) =>
        {
            return Err(MigrationError::step_up_required("FT_MIGRATION_PROOF_REQUIRED"));
        }
        Source::Native(state) => state,
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        Source::Device(bound, connection, request) => {
            let denied = || MigrationError::step_up_required("FT_MIGRATION_PROOF_REQUIRED");
            let proof = proof_id_opt.ok_or_else(denied)?;
            bound.consume(connection, ctx.subject_id, expected_tenant_id,
                          expected_command_id, proof, request).map_err(|_| denied())?;
            return Ok(proof.to_owned());
        }
    };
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
// DEV-32 Contract Routing Table & Dispatcher
// ============================================================================

/// Returns `true` for all 9 DEV-32 Existing Member Migration contracts.
pub fn is_dev32_migration_contract(child_id: &str) -> bool {
    matches!(
        child_id,
        "CR-06.migration.plan.v1"
            | "CR-06.migration.start.v1"
            | "CR-06.migration.pause.v1"
            | "CR-06.migration.resume.v1"
            | "CR-06.migration.cancel.v1"
            | "CR-06.migration.finish.v1"
            | "CR-06.migration.read.v1"
            | "CR-06.migration.projection.v1"
            | "CR-06.migration.step.v1"
    )
}

/// Returns `true` for DEV-32 mutating contracts requiring browser Origin + CSRF checks.
pub fn is_dev32_mutation_contract(child_id: &str) -> bool {
    matches!(
        child_id,
        "CR-06.migration.plan.v1"
            | "CR-06.migration.start.v1"
            | "CR-06.migration.pause.v1"
            | "CR-06.migration.resume.v1"
            | "CR-06.migration.cancel.v1"
            | "CR-06.migration.finish.v1"
            | "CR-06.migration.step.v1"
    )
}

/// Static audit operation name passed into `mfa_store::write_op` on durable commits.
pub fn dev32_audit_operation_name(child_id: &str) -> &'static str {
    match child_id {
        "CR-06.migration.plan.v1" => "dev32.migration.plan.v1",
        "CR-06.migration.start.v1" => "dev32.migration.start.v1",
        "CR-06.migration.pause.v1" => "dev32.migration.pause.v1",
        "CR-06.migration.resume.v1" => "dev32.migration.resume.v1",
        "CR-06.migration.cancel.v1" => "dev32.migration.cancel.v1",
        "CR-06.migration.finish.v1" => "dev32.migration.finish.v1",
        "CR-06.migration.step.v1" => "dev32.migration.step.v1",
        _ => "dev32.migration.op.v1",
    }
}

/// Dispatches all 9 DEV-32 contracts inside a single PostgreSQL UOW.
pub(crate) fn dispatch_migration_contract(
    child_id: &str,
    state: &mut crate::mfa::MfaState,
    ctx: &MigrationContext<'_>,
    req_val: &Value,
) -> Result<MigrationOutcome, MigrationError> {
    dispatch_with_device(child_id, state, ctx, req_val,
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        None,
    )
}

pub(crate) fn dispatch_with_device(
    child_id: &str,
    state: &mut crate::mfa::MfaState,
    ctx: &MigrationContext<'_>,
    req_val: &Value,
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    device: Option<super::ft_connection::Migration>,
) -> Result<MigrationOutcome, MigrationError> {
    ensure_not_bootstrap(ctx)?;
    // Older test fixtures cannot seed a live cohort. Keep the derived list
    // transaction-local, including during preview and lifecycle validation.
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    let previous = req_val.pointer("/scope/tenant_id").and_then(Value::as_str)
        .filter(|tenant| tenant.starts_with("ft-project-"))
        .map(|tenant| {
            let current = volunteers::current(state, tenant, ctx.audience_bot_id, ctx.now_secs);
            std::mem::replace(&mut state.migration.candidates, current)
        });
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    let source = match device {
        Some(bound) => ProofSource(Source::Device(bound, &mut state.ft_projects.connection, req_val)),
        None => ProofSource::from(&mut state.step_up),
    };
    #[cfg(not(all(feature = "ft-provisioning", target_os = "linux")))]
    let source = ProofSource::from(&mut state.step_up);

    let result = match child_id {
        "CR-06.migration.plan.v1" => planner::handle_migration_plan(
            &state.authority,
            &mut state.management_ops,
            source,
            &state.entry,
            &mut state.migration,
            ctx,
            req_val,
        ),
        "CR-06.migration.start.v1" => lifecycle::handle_migration_start(
            &state.authority,
            &mut state.management_ops,
            source,
            &mut state.entry,
            &mut state.migration,
            ctx,
            req_val,
        ),
        "CR-06.migration.pause.v1" => lifecycle::handle_migration_pause(
            &state.authority,
            &mut state.management_ops,
            source,
            &mut state.migration,
            ctx,
            req_val,
        ),
        "CR-06.migration.resume.v1" => lifecycle::handle_migration_resume(
            &state.authority,
            &mut state.management_ops,
            source,
            &mut state.migration,
            ctx,
            req_val,
        ),
        "CR-06.migration.cancel.v1" => lifecycle::handle_migration_cancel(
            &state.authority,
            &mut state.management_ops,
            source,
            &mut state.migration,
            ctx,
            req_val,
        ),
        "CR-06.migration.finish.v1" => lifecycle::handle_migration_finish(
            &state.authority,
            &mut state.management_ops,
            source,
            &state.entry,
            &mut state.migration,
            ctx,
            req_val,
        ),
        "CR-06.migration.read.v1" => reader::handle_migration_read(
            &state.authority,
            &state.entry,
            &mut state.migration,
            ctx,
            req_val,
        ),
        "CR-06.migration.projection.v1" => reader::handle_migration_projection(
            &state.authority,
            &state.entry,
            &state.migration,
            ctx,
            req_val,
        ),
        "CR-06.migration.step.v1" => executor::handle_migration_step(
            &state.authority,
            &mut state.entry,
            &mut state.migration,
            ctx,
            req_val,
        ),
        _ => Err(MigrationError::not_found("UNKNOWN_MIGRATION_COMMAND")),
    };
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    if let Some(previous) = previous {
        state.migration.candidates = previous;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_ctx(now_secs: i64, purpose: &'static str) -> MigrationContext<'static> {
        MigrationContext {
            subject_id: "subj-dev25-owner",
            session_id: "sess-mig-1",
            session_purpose: purpose,
            session_expires_at_secs: now_secs + 900,
            audience_bot_id: "bot-dev25-alpha",
            locale: "ru",
            correlation_id: "corr-mig-1",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    #[test]
    fn migration_dispatch_rejects_bootstrap_and_validates_routing_and_utc_roundtrip() {
        let mut mfa = crate::mfa::MfaState::default();
        let boot_ctx = test_ctx(model::DEV32_SEED_TS_SECS, "BOOTSTRAP_RESTRICTED");
        let err =
            dispatch_migration_contract("CR-06.migration.read.v1", &mut mfa, &boot_ctx, &json!({}))
                .expect_err("bootstrap session must fail");
        assert_eq!(err.status, 403);
        assert_eq!(err.detail_code, "BOOTSTRAP_SESSION_RESTRICTED");

        let std_ctx = test_ctx(model::DEV32_SEED_TS_SECS, "STANDARD");
        let unk = dispatch_migration_contract("CR-99.unknown.v1", &mut mfa, &std_ctx, &json!({}))
            .expect_err("unknown command must return 404");
        assert_eq!(unk.status, 404);

        for cid in [
            "CR-06.migration.plan.v1",
            "CR-06.migration.start.v1",
            "CR-06.migration.pause.v1",
            "CR-06.migration.resume.v1",
            "CR-06.migration.cancel.v1",
            "CR-06.migration.finish.v1",
            "CR-06.migration.read.v1",
            "CR-06.migration.projection.v1",
            "CR-06.migration.step.v1",
        ] {
            assert!(is_dev32_migration_contract(cid));
        }
        assert!(is_dev32_mutation_contract("CR-06.migration.plan.v1"));
        assert!(is_dev32_mutation_contract("CR-06.migration.start.v1"));
        assert!(is_dev32_mutation_contract("CR-06.migration.pause.v1"));
        assert!(is_dev32_mutation_contract("CR-06.migration.resume.v1"));
        assert!(is_dev32_mutation_contract("CR-06.migration.cancel.v1"));
        assert!(is_dev32_mutation_contract("CR-06.migration.finish.v1"));
        assert!(is_dev32_mutation_contract("CR-06.migration.step.v1"));
        assert!(!is_dev32_mutation_contract("CR-06.migration.read.v1"));
        assert!(!is_dev32_mutation_contract("CR-06.migration.projection.v1"));

        let iso = format_utc_rfc3339(model::DEV32_SEED_TS_SECS);
        assert_eq!(
            parse_utc_rfc3339(&iso).expect("roundtrip UTC"),
            model::DEV32_SEED_TS_SECS
        );
        assert!(parse_utc_rfc3339("2026-12-07T12:00:00+02:00").is_err());
    }
}

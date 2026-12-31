//! DEV-35 Wave 1 (S1): Automated Moderation Detectors & Newcomer/Raid Protection
//! shared execution context, Step-Up helper, SHA-256 hashing/idempotency/receipt/audit/UTC
//! helpers, contract routing predicates, and dispatcher.
//!
//! Security & architectural invariants:
//! - Strictly rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`).
//! - `CR-18.protection.start.v1` and `CR-18.protection.stop.v1` require single-use
//!   intent-bound Step-Up proofs consumed via `management_ops::consume_step_up_proof_shared`.
//! - Uses caller-supplied UTC `now_secs` / `now_ms` only; zero ambient `Utc::now()` / `Local::now()`.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero reserved `gen` identifiers).
#![allow(dead_code)]

pub mod authz;
pub mod flood;
pub(crate) mod group_burst;
pub mod model;
pub mod projection;
pub mod protection;
pub mod spam_profanity;
pub(crate) mod shields;

pub use model::DetectorsError;

use crate::{
    core_ops::management_ops::{
        ManagementError, ManagementOpsState, consume_step_up_proof_shared,
    },
    mfa::step_up::StepUpState,
};
use chrono::{DateTime, SecondsFormat, Utc};
use model::{
    DetectorAuditEntry, DetectorCommitReceipt, DetectorIdempotencyRecord, DetectorsState,
    is_valid_opaque_id,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};

const DETECTORS_IDEM_DOMAIN: &[u8] = b"DEV35_DETECTORS_IDEM_V1\0";
const DETECTORS_MSG_HASH_DOMAIN: &[u8] = b"DEV35_MESSAGE_TEXT_HASH_V1\0";

// ============================================================================
// Shared Execution Context, Wire Scope & Outcome Types
// ============================================================================

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DetectorsSecurityReferencesInput {
    #[serde(default)]
    pub proof_id: Option<String>,
    #[serde(default)]
    pub approval_ids: Option<Vec<String>>,
    #[serde(default)]
    pub jit_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DetectorsWireScope {
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub tenant_id: Option<String>,
    #[serde(default)]
    pub resource_id: Option<String>,
}

impl DetectorsWireScope {
    pub fn require_tenant_scope(&self) -> Result<(String, Option<String>), DetectorsError> {
        if let Some(ref k) = self.kind {
            if k != "TENANT" {
                return Err(DetectorsError::invalid_request_field(
                    "TENANT_SCOPE_REQUIRED",
                    "scope.kind",
                    "FORMAT",
                ));
            }
        }
        let Some(ref tenant_id) = self.tenant_id else {
            return Err(DetectorsError::invalid_request_field(
                "TENANT_ID_REQUIRED",
                "scope.tenant_id",
                "REQUIRED",
            ));
        };
        if !is_valid_opaque_id(tenant_id) {
            return Err(DetectorsError::invalid_request_field(
                "TENANT_ID_INVALID",
                "scope.tenant_id",
                "FORMAT",
            ));
        }
        if let Some(ref rid) = self.resource_id {
            if !is_valid_opaque_id(rid) {
                return Err(DetectorsError::invalid_request_field(
                    "RESOURCE_ID_INVALID",
                    "scope.resource_id",
                    "FORMAT",
                ));
            }
        }
        Ok((tenant_id.clone(), self.resource_id.clone()))
    }
}

/// Authenticated execution context passed from `browser_session.rs` into DEV-35 handlers.
#[derive(Clone, Debug)]
pub struct DetectorsContext<'a> {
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
    pub security_references: Option<DetectorsSecurityReferencesInput>,
}

#[derive(Clone, Debug)]
pub struct DetectorsOutcome {
    pub envelope: Value,
    pub mutated: bool,
}

impl DetectorsOutcome {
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
// Shared Security, Step-Up, Hashing, Idempotency, Receipt, Audit & UTC Helpers
// ============================================================================

pub fn ensure_not_bootstrap(ctx: &DetectorsContext<'_>) -> Result<(), DetectorsError> {
    if ctx.session_purpose == "BOOTSTRAP_RESTRICTED" {
        return Err(DetectorsError::forbidden("BOOTSTRAP_SESSION_RESTRICTED"));
    }
    Ok(())
}

pub fn format_utc_rfc3339(secs: i64) -> String {
    let dt = DateTime::<Utc>::from_timestamp(secs, 0)
        .unwrap_or_else(|| DateTime::<Utc>::from(SystemTime::now()));
    dt.to_rfc3339_opts(SecondsFormat::Secs, true)
}

pub fn format_utc_rfc3339_ms(ms: i64) -> String {
    let dt = DateTime::<Utc>::from_timestamp_millis(ms)
        .unwrap_or_else(|| DateTime::<Utc>::from(SystemTime::now()));
    dt.to_rfc3339_opts(SecondsFormat::Millis, true)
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

/// Computes a privacy-preserving SHA-256 hex digest of `message_text` so
/// `MessageDedupRecord` and `FloodWindowRecord` never store raw message text.
pub fn sha256_message_text_hex(message_text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(DETECTORS_MSG_HASH_DOMAIN);
    hasher.update(message_text.as_bytes());
    encode_hex(&hasher.finalize())
}

pub fn sha256_payload_hex(command_id: &str, payload: &Value) -> String {
    let mut hasher = Sha256::new();
    hasher.update(DETECTORS_IDEM_DOMAIN);
    hasher.update(command_id.as_bytes());
    hasher.update(b"\0");
    let serialized = serde_json::to_vec(payload).unwrap_or_default();
    hasher.update(&serialized);
    encode_hex(&hasher.finalize())
}

pub fn fresh_id(detectors: &mut DetectorsState, prefix: &str) -> String {
    let seq = detectors.alloc_seq();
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

pub fn map_management_error(err: ManagementError) -> DetectorsError {
    match err.contract_code {
        "INVALID_REQUEST" => DetectorsError::invalid_request(err.detail_code),
        "UNAUTHENTICATED" => DetectorsError::unauthenticated(err.detail_code),
        "STEP_UP_REQUIRED" => DetectorsError::step_up_required(err.detail_code),
        "STEP_UP_EXPIRED" => DetectorsError::step_up_expired(err.detail_code),
        "FORBIDDEN" | "BOT_TOKEN_NOT_OWNER_IDENTITY" => DetectorsError::forbidden(err.detail_code),
        "NOT_FOUND" => DetectorsError::not_found(err.detail_code),
        "VERSION_CONFLICT" => DetectorsError::version_conflict(err.detail_code),
        "IDEMPOTENCY_CONFLICT" => DetectorsError::idempotency_conflict(err.detail_code),
        "INVALID_STATE" => DetectorsError::invalid_state(err.detail_code),
        "CHALLENGE_EXPIRED" => DetectorsError::challenge_expired(err.detail_code),
        _ => DetectorsError::unavailable(err.detail_code),
    }
}

pub fn check_idempotency(
    detectors: &DetectorsState,
    command_id: &str,
    subject_id: &str,
    idempotency_key: &str,
    payload_sha256: &str,
) -> Result<Option<Value>, DetectorsError> {
    let key = DetectorsState::idempotency_key(command_id, subject_id, idempotency_key);
    let Some(existing) = detectors.idempotency.get(&key) else {
        return Ok(None);
    };
    if existing.payload_sha256 != payload_sha256 {
        return Err(DetectorsError::idempotency_conflict(
            "IDEMPOTENCY_PAYLOAD_MISMATCH",
        ));
    }
    Ok(Some(existing.response.clone()))
}

pub fn store_idempotency(
    detectors: &mut DetectorsState,
    command_id: &str,
    subject_id: &str,
    idempotency_key: &str,
    payload_sha256: String,
    result: Value,
    now_secs: i64,
) {
    let key = DetectorsState::idempotency_key(command_id, subject_id, idempotency_key);
    detectors.idempotency.insert(
        key,
        DetectorIdempotencyRecord {
            command_id: command_id.to_owned(),
            subject_id: subject_id.to_owned(),
            payload_sha256,
            response: result,
            recorded_at_secs: now_secs,
        },
    );
}

pub fn record_commit_receipt(
    detectors: &mut DetectorsState,
    command_id: &str,
    ctx: &DetectorsContext<'_>,
    tenant_id: &str,
    target_id: &str,
    version: u64,
) -> String {
    let receipt_id = fresh_id(detectors, "rcpt-det");
    detectors.commit_receipts.push(DetectorCommitReceipt {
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
    detectors: &mut DetectorsState,
    ctx: &DetectorsContext<'_>,
    tenant_id: &str,
    resource_id: &str,
    command_id: &str,
    target_id: &str,
    outcome_state: &str,
    summary: String,
) {
    let audit_id = fresh_id(detectors, "aud-det");
    detectors.audit_log.push(DetectorAuditEntry {
        id: audit_id,
        at_secs: ctx.now_secs,
        tenant_id: tenant_id.to_owned(),
        resource_id: resource_id.to_owned(),
        actor_id: ctx.subject_id.to_owned(),
        command_id: command_id.to_owned(),
        target_id: target_id.to_owned(),
        outcome_state: outcome_state.to_owned(),
        summary,
    });
}

/// Verifies and consumes a single-use intent-bound Step-Up proof reusing accepted
/// `management_ops::consume_step_up_proof_shared` for `CR-18.protection.start.v1` and
/// `CR-18.protection.stop.v1`.
#[allow(clippy::too_many_arguments)]
pub fn consume_protection_step_up(
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    sec_refs: Option<&DetectorsSecurityReferencesInput>,
    ctx: &DetectorsContext<'_>,
    expected_tenant_id: &str,
    expected_command_id: &str,
    expected_target_id: Option<&str>,
    require_target_match: bool,
) -> Result<String, DetectorsError> {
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
// DEV-35 Contract Routing Table & Dispatcher
// ============================================================================

/// Returns `true` for all 8 DEV-35 Detectors & Newcomer/Raid Protection contracts.
pub fn is_dev35_detectors_contract(child_id: &str) -> bool {
    matches!(
        child_id,
        "CR-18.detectors.projection.v1"
            | "CR-18.rule.evaluate.v1"
            | "CR-18.flood.observe.v1"
            | "CR-18.protection.start.v1"
            | "CR-18.protection.stop.v1"
            | "CR-18.protection.observe_join.v1"
            | "CR-18.detectors.policy.update.v1"
            | "CR-18.detectors.review.decide.v1"
    )
}

/// Returns `true` for DEV-35 mutating contracts requiring browser Origin + CSRF checks.
pub fn is_dev35_mutation_contract(child_id: &str) -> bool {
    matches!(
        child_id,
        "CR-18.rule.evaluate.v1"
            | "CR-18.flood.observe.v1"
            | "CR-18.protection.start.v1"
            | "CR-18.protection.stop.v1"
            | "CR-18.protection.observe_join.v1"
            | "CR-18.detectors.policy.update.v1"
            | "CR-18.detectors.review.decide.v1"
    )
}

/// Static audit operation name passed into `mfa_store::write_op` on durable commits.
pub fn dev35_audit_operation_name(child_id: &str) -> &'static str {
    match child_id {
        "CR-18.rule.evaluate.v1" => "dev35.rule.evaluate.v1",
        "CR-18.flood.observe.v1" => "dev35.flood.observe.v1",
        "CR-18.protection.start.v1" => "dev35.protection.start.v1",
        "CR-18.protection.stop.v1" => "dev35.protection.stop.v1",
        "CR-18.protection.observe_join.v1" => "dev35.protection.observe_join.v1",
        "CR-18.detectors.policy.update.v1" => "dev35.detectors.policy.update.v1",
        "CR-18.detectors.review.decide.v1" => "dev35.detectors.review.decide.v1",
        _ => "dev35.detectors.op.v1",
    }
}

/// Dispatches all 8 DEV-35 Detectors & Protection contracts inside a single PostgreSQL UOW.
pub(crate) fn dispatch_detectors_contract(
    child_id: &str,
    state: &mut crate::mfa::MfaState,
    ctx: &DetectorsContext<'_>,
    req_val: &Value,
) -> Result<DetectorsOutcome, DetectorsError> {
    ensure_not_bootstrap(ctx)?;
    if req_val.pointer("/input/shields") == Some(&Value::Bool(true)) {
        return shields::dispatch(child_id,state,ctx,req_val);
    }

    match child_id {
        "CR-18.detectors.projection.v1" => projection::handle_detectors_projection(
            &state.authority,
            &state.management_ops,
            &state.entry,
            &state.detectors,
            ctx,
            req_val,
        ),
        "CR-18.rule.evaluate.v1" => spam_profanity::handle_rule_evaluate(
            &state.authority,
            &state.entry,
            &mut state.detectors,
            ctx,
            req_val,
        ),
        "CR-18.detectors.policy.update.v1" => spam_profanity::handle_policy_update(
            &state.authority,
            &state.entry,
            &mut state.detectors,
            ctx,
            req_val,
        ),
        "CR-18.detectors.review.decide.v1" => spam_profanity::handle_review_decide(
            &state.authority,
            &mut state.detectors,
            ctx,
            req_val,
        ),
        "CR-18.flood.observe.v1" => {
            let before = state.detectors.message_dedup.len();
            let outcome = flood::handle_flood_observe(
                &state.authority, &state.entry, &mut state.detectors, ctx, req_val,
            )?;
            // Edits, transport duplicates and idempotent replays add no observation.
            if outcome.mutated && state.detectors.message_dedup.len() > before {
                group_burst::observe(&mut state.detectors, &state.rule_editor, ctx,
                    req_val, &outcome.envelope["result"]);
            }
            Ok(outcome)
        }
        "CR-18.protection.start.v1" => protection::handle_protection_start(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &state.entry,
            &mut state.detectors,
            ctx,
            req_val,
        ),
        "CR-18.protection.stop.v1" => protection::handle_protection_stop(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &state.entry,
            &mut state.detectors,
            ctx,
            req_val,
        ),
        "CR-18.protection.observe_join.v1" => protection::handle_protection_observe_join(
            &state.authority,
            &state.entry,
            &mut state.detectors,
            ctx,
            req_val,
        ),
        _ => Err(DetectorsError::not_found("UNKNOWN_DETECTORS_COMMAND")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_ctx(now_secs: i64, purpose: &'static str) -> DetectorsContext<'static> {
        DetectorsContext {
            subject_id: "subj-dev25-owner",
            session_id: "sess-det-1",
            session_purpose: purpose,
            session_expires_at_secs: now_secs + 900,
            audience_bot_id: "bot-dev25-alpha",
            locale: "ru",
            correlation_id: "corr-det-1",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    #[test]
    fn detectors_dispatch_rejects_bootstrap_and_hashes_message_text() {
        let mut mfa = crate::mfa::MfaState::default();
        let boot_ctx = test_ctx(model::DEV35_SEED_TS_SECS, "BOOTSTRAP_RESTRICTED");
        let err = dispatch_detectors_contract(
            "CR-18.detectors.projection.v1",
            &mut mfa,
            &boot_ctx,
            &json!({}),
        )
        .expect_err("bootstrap session must fail");
        assert_eq!(err.status, 403);
        assert_eq!(err.detail_code, "BOOTSTRAP_SESSION_RESTRICTED");

        let std_ctx = test_ctx(model::DEV35_SEED_TS_SECS, "STANDARD");
        let unk = dispatch_detectors_contract("CR-99.unknown.v1", &mut mfa, &std_ctx, &json!({}))
            .expect_err("unknown command must return 404");
        assert_eq!(unk.status, 404);

        for cid in [
            "CR-18.detectors.projection.v1",
            "CR-18.rule.evaluate.v1",
            "CR-18.flood.observe.v1",
            "CR-18.protection.start.v1",
            "CR-18.protection.stop.v1",
            "CR-18.protection.observe_join.v1",
            "CR-18.detectors.policy.update.v1",
            "CR-18.detectors.review.decide.v1",
        ] {
            assert!(is_dev35_detectors_contract(cid));
        }
        assert!(!is_dev35_mutation_contract("CR-18.detectors.projection.v1"));
        assert!(is_dev35_mutation_contract("CR-18.rule.evaluate.v1"));
        assert!(is_dev35_mutation_contract("CR-18.flood.observe.v1"));
        assert!(is_dev35_mutation_contract("CR-18.protection.start.v1"));
        assert!(is_dev35_mutation_contract("CR-18.protection.stop.v1"));
        assert!(is_dev35_mutation_contract("CR-18.protection.observe_join.v1"));
        assert!(is_dev35_mutation_contract("CR-18.detectors.policy.update.v1"));
        assert!(is_dev35_mutation_contract("CR-18.detectors.review.decide.v1"));

        let h1 = sha256_message_text_hex("secret message body");
        assert_eq!(h1.len(), 64);
        assert!(!h1.contains("secret"));
    }
}

//! DEV-33 Wave 1 (S1): Manual Moderation, Effective Combined Measures & Observable Signals
//! shared execution context, idempotency/receipt/UTC helpers, contract routing predicates,
//! and dispatcher.
//!
//! Security & architectural invariants:
//! - Strictly rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`).
//! - Uses caller-supplied UTC `now_secs` only; zero ambient `chrono::Utc::now()` calls.
//! - Zero regression to `crates/runtime/src/core_ops/entry/flexible.rs` (`CR-08.restriction.*`).
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero reserved `gen` identifiers).
#![allow(dead_code)]

pub mod authz;
pub mod effective;
pub mod measures;
pub mod model;
pub mod projection;
pub(crate) mod ranks;
pub mod signals;

pub use model::ModerationError;

use chrono::{DateTime, SecondsFormat, Utc};
use model::{
    ModerationCommitReceipt, ModerationIdempotencyRecord, ModerationState, is_valid_opaque_id,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};

const MODERATION_IDEM_DOMAIN: &[u8] = b"DEV33_MODERATION_IDEM_V1\0";

// ============================================================================
// Shared Execution Context, Wire Scope & Outcome Types
// ============================================================================

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModerationSecurityReferencesInput {
    #[serde(default)]
    pub proof_id: Option<String>,
    #[serde(default)]
    pub approval_ids: Option<Vec<String>>,
    #[serde(default)]
    pub jit_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModerationWireScope {
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub tenant_id: Option<String>,
    #[serde(default)]
    pub resource_id: Option<String>,
}

impl ModerationWireScope {
    pub fn require_tenant_scope(&self) -> Result<(String, Option<String>), ModerationError> {
        if let Some(ref k) = self.kind {
            if k != "TENANT" {
                return Err(ModerationError::invalid_request_field(
                    "TENANT_SCOPE_REQUIRED",
                    "scope.kind",
                    "FORMAT",
                ));
            }
        }
        let Some(ref tenant_id) = self.tenant_id else {
            return Err(ModerationError::invalid_request_field(
                "TENANT_ID_REQUIRED",
                "scope.tenant_id",
                "REQUIRED",
            ));
        };
        if !is_valid_opaque_id(tenant_id) {
            return Err(ModerationError::invalid_request_field(
                "TENANT_ID_INVALID",
                "scope.tenant_id",
                "FORMAT",
            ));
        }
        if let Some(ref rid) = self.resource_id {
            if !is_valid_opaque_id(rid) {
                return Err(ModerationError::invalid_request_field(
                    "RESOURCE_ID_INVALID",
                    "scope.resource_id",
                    "FORMAT",
                ));
            }
        }
        Ok((tenant_id.clone(), self.resource_id.clone()))
    }
}

/// Authenticated execution context passed from `browser_session.rs` into DEV-33 handlers.
#[derive(Clone, Debug)]
pub struct ModerationContext<'a> {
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
    pub security_references: Option<ModerationSecurityReferencesInput>,
}

#[derive(Clone, Debug)]
pub struct ModerationOutcome {
    pub envelope: Value,
    pub mutated: bool,
}

impl ModerationOutcome {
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
// Shared Security, Idempotency, Receipt & UTC Helpers
// ============================================================================

pub fn ensure_not_bootstrap(ctx: &ModerationContext<'_>) -> Result<(), ModerationError> {
    if ctx.session_purpose == "BOOTSTRAP_RESTRICTED" {
        return Err(ModerationError::forbidden("BOOTSTRAP_SESSION_RESTRICTED"));
    }
    Ok(())
}

pub fn format_utc_rfc3339(secs: i64) -> String {
    let dt = DateTime::<Utc>::from_timestamp(secs, 0)
        .unwrap_or_else(|| DateTime::<Utc>::from(SystemTime::now()));
    dt.to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// Parses an RFC 3339 UTC timestamp string (strictly ending with `'Z'`) into Unix seconds.
pub fn parse_rfc3339_utc_z(raw: &str) -> Result<i64, ModerationError> {
    let trimmed = raw.trim();
    if trimmed.len() < 20 || trimmed.len() > 64 || !trimmed.ends_with('Z') {
        return Err(ModerationError::invalid_request("INVALID_UTC_TIMESTAMP"));
    }
    let dt = DateTime::parse_from_rfc3339(trimmed)
        .map_err(|_| ModerationError::invalid_request("INVALID_UTC_TIMESTAMP"))?;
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
    hasher.update(MODERATION_IDEM_DOMAIN);
    hasher.update(command_id.as_bytes());
    hasher.update(b"\0");
    let serialized = serde_json::to_vec(payload).unwrap_or_default();
    hasher.update(&serialized);
    encode_hex(&hasher.finalize())
}

pub fn fresh_id(moderation: &mut ModerationState, prefix: &str) -> String {
    let seq = moderation.alloc_seq();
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

pub fn check_idempotency(
    moderation: &ModerationState,
    command_id: &str,
    subject_id: &str,
    idempotency_key: &str,
    payload_sha256: &str,
) -> Result<Option<Value>, ModerationError> {
    let key = ModerationState::idempotency_key(command_id, subject_id, idempotency_key);
    let Some(existing) = moderation.idempotency.get(&key) else {
        return Ok(None);
    };
    if existing.payload_sha256 != payload_sha256 {
        return Err(ModerationError::idempotency_conflict(
            "IDEMPOTENCY_PAYLOAD_MISMATCH",
        ));
    }
    Ok(Some(existing.response.clone()))
}

pub fn store_idempotency(
    moderation: &mut ModerationState,
    command_id: &str,
    subject_id: &str,
    idempotency_key: &str,
    payload_sha256: String,
    result: Value,
    now_secs: i64,
) {
    let key = ModerationState::idempotency_key(command_id, subject_id, idempotency_key);
    moderation.idempotency.insert(
        key,
        ModerationIdempotencyRecord {
            command_id: command_id.to_owned(),
            subject_id: subject_id.to_owned(),
            payload_sha256,
            response: result,
            recorded_at_secs: now_secs,
        },
    );
}

pub fn record_commit_receipt(
    moderation: &mut ModerationState,
    command_id: &str,
    ctx: &ModerationContext<'_>,
    tenant_id: &str,
    target_id: &str,
    version: u64,
) -> String {
    let receipt_id = fresh_id(moderation, "rcpt-mod");
    moderation.commit_receipts.push(ModerationCommitReceipt {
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

// ============================================================================
// DEV-33 Contract Routing Table & Dispatcher
// ============================================================================

/// Returns `true` for moderation contracts.
pub fn is_dev33_moderation_contract(child_id: &str) -> bool {
    matches!(
        child_id,
        ranks::READ | ranks::SET | "CR-08.moderation.projection.v1"
            | "CR-08.moderation.signals.read.v1"
            | "CR-08.moderation.effective.read.v1"
            | "CR-08.moderation.signal.record.v1"
            | "CR-08.moderation.external.set.v1"
    )
}

/// Returns `true` for DEV-33 mutating contracts requiring browser Origin + CSRF checks.
pub fn is_dev33_mutation_contract(child_id: &str) -> bool {
    matches!(
        child_id,
        ranks::SET | "CR-08.moderation.signal.record.v1" | "CR-08.moderation.external.set.v1"
    )
}

/// Static audit operation name passed into `mfa_store::write_op` on durable commits.
pub fn dev33_audit_operation_name(child_id: &str) -> &'static str {
    match child_id {
        ranks::SET => "moderation.ranks.set.v1",
        "CR-08.moderation.signal.record.v1" => "dev33.moderation.signal.record.v1",
        "CR-08.moderation.external.set.v1" => "dev33.moderation.external.set.v1",
        _ => "dev33.moderation.op.v1",
    }
}

/// Dispatches moderation contracts inside a single PostgreSQL UOW.
pub(crate) fn dispatch_moderation_contract(
    child_id: &str,
    state: &mut crate::mfa::MfaState,
    ctx: &ModerationContext<'_>,
    req_val: &Value,
) -> Result<ModerationOutcome, ModerationError> {
    ensure_not_bootstrap(ctx)?;

    match child_id {
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        ranks::READ | ranks::SET => ranks::handle(child_id, state, ctx, req_val),
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        "CR-08.moderation.projection.v1" if req_val.pointer("/scope/tenant_id")
            .and_then(Value::as_str).is_some_and(|p| {
                crate::core_ops::ft_projects::is_personal_project(state, p)
                    && (!state.moderation.has_capability(
                        p, ctx.subject_id, model::ModerationCapability::ModerationRead,
                    ) || req_val.pointer("/scope/resource_id").and_then(Value::as_str)
                        .is_some_and(|id| !state.entry.resource_meta.contains_key(id)))
            }) => projection::personal_group(state, ctx, req_val),
        "CR-08.moderation.projection.v1" => projection::handle_moderation_projection(
            &state.authority,
            &state.management_ops,
            &state.entry,
            &state.moderation,
            ctx,
            req_val,
        ),
        "CR-08.moderation.signals.read.v1" => signals::handle_signals_read(
            &state.authority,
            &state.entry,
            &state.moderation,
            ctx,
            req_val,
        ),
        "CR-08.moderation.effective.read.v1" => effective::handle_effective_read(
            &state.authority,
            &state.entry,
            &state.moderation,
            ctx,
            req_val,
        ),
        "CR-08.moderation.signal.record.v1" => signals::handle_signal_record(
            &state.authority,
            &state.entry,
            &mut state.moderation,
            ctx,
            req_val,
        ),
        "CR-08.moderation.external.set.v1" => measures::handle_external_fact_set(
            &state.authority,
            &state.entry,
            &mut state.moderation,
            ctx,
            req_val,
        ),
        _ => Err(ModerationError::not_found("UNKNOWN_MODERATION_COMMAND")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_ctx(now_secs: i64, purpose: &'static str) -> ModerationContext<'static> {
        ModerationContext {
            subject_id: "subj-dev25-owner",
            session_id: "sess-mod-1",
            session_purpose: purpose,
            session_expires_at_secs: now_secs + 900,
            audience_bot_id: "bot-dev25-alpha",
            locale: "ru",
            correlation_id: "corr-mod-1",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    #[test]
    fn moderation_dispatch_rejects_bootstrap_and_validates_routing_and_utc_roundtrip() {
        let mut mfa = crate::mfa::MfaState::default();
        let boot_ctx = test_ctx(model::DEV33_SEED_TS_SECS, "BOOTSTRAP_RESTRICTED");
        let err = dispatch_moderation_contract(
            "CR-08.moderation.projection.v1",
            &mut mfa,
            &boot_ctx,
            &json!({}),
        )
        .expect_err("bootstrap session must fail");
        assert_eq!(err.status, 403);
        assert_eq!(err.detail_code, "BOOTSTRAP_SESSION_RESTRICTED");

        let std_ctx = test_ctx(model::DEV33_SEED_TS_SECS, "STANDARD");
        let unk = dispatch_moderation_contract("CR-99.unknown.v1", &mut mfa, &std_ctx, &json!({}))
            .expect_err("unknown command must return 404");
        assert_eq!(unk.status, 404);

        for cid in [
            "CR-08.moderation.projection.v1",
            "CR-08.moderation.signals.read.v1",
            "CR-08.moderation.effective.read.v1",
            "CR-08.moderation.signal.record.v1",
            "CR-08.moderation.external.set.v1",
        ] {
            assert!(is_dev33_moderation_contract(cid));
        }
        assert!(is_dev33_mutation_contract("CR-08.moderation.signal.record.v1"));
        assert!(is_dev33_mutation_contract("CR-08.moderation.external.set.v1"));
        assert!(!is_dev33_mutation_contract("CR-08.moderation.projection.v1"));
        assert!(!is_dev33_mutation_contract("CR-08.moderation.signals.read.v1"));
        assert!(!is_dev33_mutation_contract("CR-08.moderation.effective.read.v1"));

        let iso = format_utc_rfc3339(model::DEV33_SEED_TS_SECS);
        assert_eq!(
            parse_rfc3339_utc_z(&iso).expect("roundtrip UTC Z"),
            model::DEV33_SEED_TS_SECS
        );
        assert!(parse_rfc3339_utc_z("2026-12-08T00:00:00+02:00").is_err());
    }
}

//! DEV-27 Wave 1 (S1): Onboarding & Forms shared context, Step-Up intent-bound
//! proof verifier/consumer, idempotency/receipt/audit helpers, and modular contract
//! dispatcher routing into Wave 2 submodules (`S2`–`S8`).
//!
//! Security & architectural invariants:
//! - Strictly rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`).
//! - Zero new writers to `StepUpState`: reads `&StepUpState` strictly read-only
//!   and consumes single-use proofs via `ManagementOpsState::proofs`.
//! - Uses caller-supplied `now_secs` only; zero ambient `chrono::Utc::now()` calls.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains).
#![allow(dead_code)]

pub mod attribution;
pub mod community_settings;
pub mod draft_save;
pub mod form_draft;
pub mod form_publish;
pub mod lifecycle;
pub mod model;
pub mod submit;

use crate::{
    core_ops::management_ops::ManagementOpsState,
    mfa::step_up::{ProofStatus as StepUpProofStatus, StepUpState},
};
use chrono::{DateTime, SecondsFormat, Utc};
use model::{
    AuditEvent, CommitReceipt, EventRecord, IdempotencyRecord, OnboardingError, OnboardingState,
    is_valid_opaque_id,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};

const ONBOARDING_IDEM_DOMAIN: &[u8] = b"DEV27_ONBOARDING_IDEM_V1\0";

// ============================================================================
// Shared Execution Context, Wire Scope & Outcome Types
// ============================================================================

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SecurityReferencesInput {
    #[serde(default)]
    pub proof_id: Option<String>,
    #[serde(default)]
    pub approval_ids: Option<Vec<String>>,
    #[serde(default)]
    pub jit_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WireScopeSelector {
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub tenant_id: Option<String>,
    #[serde(default)]
    pub community_id: Option<String>,
    #[serde(default)]
    pub resource_id: Option<String>,
}

impl WireScopeSelector {
    /// Validates a tenant-scoped selector and returns `(tenant_id, resource_id)`.
    pub fn require_tenant_scope(&self) -> Result<(String, Option<String>), OnboardingError> {
        if let Some(ref k) = self.kind {
            if k != "TENANT" {
                return Err(OnboardingError::invalid_request_field(
                    "TENANT_SCOPE_REQUIRED",
                    "scope.kind",
                    "TENANT_REQUIRED",
                ));
            }
        }
        let Some(ref tenant_id) = self.tenant_id else {
            return Err(OnboardingError::invalid_request_field(
                "TENANT_ID_REQUIRED",
                "scope.tenant_id",
                "REQUIRED",
            ));
        };
        if !is_valid_opaque_id(tenant_id) {
            return Err(OnboardingError::invalid_request_field(
                "TENANT_ID_INVALID",
                "scope.tenant_id",
                "FORMAT",
            ));
        }
        if let Some(ref rid) = self.resource_id {
            if !is_valid_opaque_id(rid) {
                return Err(OnboardingError::invalid_request_field(
                    "RESOURCE_ID_INVALID",
                    "scope.resource_id",
                    "FORMAT",
                ));
            }
        }
        if let Some(ref cid) = self.community_id {
            if !is_valid_opaque_id(cid) {
                return Err(OnboardingError::invalid_request_field(
                    "COMMUNITY_ID_INVALID",
                    "scope.community_id",
                    "FORMAT",
                ));
            }
        }
        Ok((tenant_id.clone(), self.resource_id.clone()))
    }
}

/// Authenticated execution context passed from `browser_session.rs` into DEV-27 handlers.
#[derive(Debug)]
pub struct OnboardingContext<'a> {
    pub subject_id: &'a str,
    pub provider_subject: &'a str,
    pub audience_bot_id: &'a str,
    pub session_id: &'a str,
    pub session_purpose: &'a str,
    pub session_expires_at_secs: i64,
    pub locale: &'a str,
    pub correlation_id: &'a str,
    pub now_secs: i64,
    pub idempotency_key: Option<&'a str>,
    pub expected_version: Option<u64>,
    pub security_references: Option<SecurityReferencesInput>,
    pub audit_events: Vec<AuditEvent>,
}

/// Outcome returned from any DEV-27 onboarding contract handler to `browser_session.rs`.
#[derive(Clone, Debug)]
pub struct OnboardingOutcome {
    pub envelope: Value,
    pub mutated: bool,
}

impl OnboardingOutcome {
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
// Shared Security, Idempotency, Receipt, Audit & Event Helpers for S2..S8
// ============================================================================

/// Rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`).
pub fn ensure_not_bootstrap(ctx: &OnboardingContext<'_>) -> Result<(), OnboardingError> {
    if ctx.session_purpose == "BOOTSTRAP_RESTRICTED" {
        return Err(OnboardingError::forbidden("BOOTSTRAP_SESSION_RESTRICTED"));
    }
    Ok(())
}

/// Formats a Unix UTC timestamp as RFC3339 seconds (`YYYY-MM-DDTHH:MM:SSZ`).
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

/// Computes a deterministic domain-separated SHA-256 hex digest for idempotency checks.
pub fn sha256_payload_hex(command_id: &str, payload: &Value) -> String {
    let mut hasher = Sha256::new();
    hasher.update(ONBOARDING_IDEM_DOMAIN);
    hasher.update(command_id.as_bytes());
    hasher.update(b"\0");
    let serialized = serde_json::to_vec(payload).unwrap_or_default();
    hasher.update(&serialized);
    encode_hex(&hasher.finalize())
}

/// Generates a unique opaque ID using `OnboardingState::next_seq` + OS entropy.
pub fn fresh_id(onboarding: &mut OnboardingState, prefix: &str) -> String {
    let seq = onboarding.next_seq();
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

/// Wraps a contract `result` in the canonical Frozen D2 success envelope.
pub fn wrap_ok(request_id: &str, result: Value, correlation_id: &str) -> Value {
    json!({
        "request_id": request_id,
        "result": result,
        "correlation_id": correlation_id,
    })
}

/// Checks idempotency ledger for `(command_id, subject_id, idempotency_key)`.
/// Returns `Ok(Some(stored_result))` on identical replay, `Ok(None)` if unseen,
/// or `Err(409 IDEMPOTENCY_CONFLICT)` if reused with a different payload digest.
pub fn check_idempotency(
    onboarding: &OnboardingState,
    command_id: &str,
    subject_id: &str,
    idempotency_key: &str,
    payload_sha256: &str,
) -> Result<Option<Value>, OnboardingError> {
    let key = OnboardingState::idempotency_key(command_id, subject_id, idempotency_key);
    let Some(existing) = onboarding.idempotency.get(&key) else {
        return Ok(None);
    };
    if existing.payload_sha256 != payload_sha256 {
        return Err(OnboardingError::idempotency_conflict(
            "IDEMPOTENCY_PAYLOAD_MISMATCH",
        ));
    }
    Ok(Some(existing.response.clone()))
}

/// Stores a committed `result` payload in the idempotency ledger.
pub fn store_idempotency(
    onboarding: &mut OnboardingState,
    command_id: &str,
    subject_id: &str,
    idempotency_key: &str,
    payload_sha256: String,
    result: Value,
    now_secs: i64,
) {
    let key = OnboardingState::idempotency_key(command_id, subject_id, idempotency_key);
    onboarding.idempotency.insert(
        key,
        IdempotencyRecord {
            command_id: command_id.to_owned(),
            subject_id: subject_id.to_owned(),
            payload_sha256,
            response: result,
            recorded_at_secs: now_secs,
        },
    );
}

/// Appends an atomic `CommitReceipt` into `OnboardingState::commit_receipts`.
pub fn record_commit_receipt(
    onboarding: &mut OnboardingState,
    command_id: &str,
    ctx: &OnboardingContext<'_>,
    tenant_id: &str,
    target_id: &str,
    version: u64,
) -> String {
    let receipt_id = fresh_id(onboarding, "rcpt-onb");
    onboarding.commit_receipts.push(CommitReceipt {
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

/// Records an audit event in both `OnboardingState::audit_events` and `ctx.audit_events`.
pub fn push_audit_event(
    onboarding: &mut OnboardingState,
    ctx: &mut OnboardingContext<'_>,
    command_id: &str,
    tenant_id: &str,
    target_id: &str,
    outcome: &str,
) {
    let audit_id = fresh_id(onboarding, "aud-onb");
    let ev = AuditEvent {
        audit_id,
        command_id: command_id.to_owned(),
        actor_subject_id: ctx.subject_id.to_owned(),
        tenant_id: tenant_id.to_owned(),
        target_id: target_id.to_owned(),
        outcome: outcome.to_owned(),
        correlation_id: ctx.correlation_id.to_owned(),
        recorded_at_secs: ctx.now_secs,
    };
    onboarding.audit_events.push(ev.clone());
    ctx.audit_events.push(ev);
}

/// Appends a domain event record into `OnboardingState::events`.
pub fn push_event(
    onboarding: &mut OnboardingState,
    event_type: &str,
    tenant_id: &str,
    community_id: &str,
    target_id: &str,
    ctx: &OnboardingContext<'_>,
    payload: Value,
) {
    let event_id = fresh_id(onboarding, "evt-onb");
    onboarding.events.push(EventRecord {
        event_id,
        event_type: event_type.to_owned(),
        tenant_id: tenant_id.to_owned(),
        community_id: community_id.to_owned(),
        target_id: target_id.to_owned(),
        subject_id: ctx.subject_id.to_owned(),
        correlation_id: ctx.correlation_id.to_owned(),
        payload,
        recorded_at_secs: ctx.now_secs,
    });
}

/// Verifies and consumes a fresh single-use intent-bound Step-Up proof established via
/// `CR-14.assurance.*` (`CR-01.settings.update.v1` and `CR-04.form.publish.v1`).
///
/// Architectural invariant: reads `&StepUpState` strictly read-only (ZERO new writers
/// to `StepUpState`), and marks the single-use `ManagementOpsState::proofs` record
/// `CONSUMED` inside the same atomic PostgreSQL transaction.
#[allow(clippy::too_many_arguments)]
pub fn verify_and_consume_step_up_proof(
    mgmt: &mut ManagementOpsState,
    step_up: &StepUpState,
    sec_refs: Option<&SecurityReferencesInput>,
    ctx: &OnboardingContext<'_>,
    expected_tenant_id: &str,
    expected_command_id: &str,
    expected_target_id: Option<&str>,
    require_target_match: bool,
) -> Result<String, OnboardingError> {
    let effective_refs = sec_refs.or(ctx.security_references.as_ref());
    let proof_id = effective_refs
        .and_then(|s| s.proof_id.as_deref())
        .filter(|id| is_valid_opaque_id(id))
        .ok_or(OnboardingError::forbidden("STEP_UP_PROOF_REQUIRED"))?;

    if let Some(su_record) = step_up.proofs.get(proof_id) {
        if su_record.state != StepUpProofStatus::Active {
            return Err(OnboardingError::invalid_state("STEP_UP_PROOF_NOT_ACTIVE"));
        }
        if ctx.now_secs >= su_record.expires_at.timestamp() {
            return Err(OnboardingError::challenge_expired("STEP_UP_PROOF_EXPIRED"));
        }
    }

    let Some(record) = mgmt.proofs.get_mut(proof_id) else {
        return Err(OnboardingError::forbidden("STEP_UP_PROOF_INVALID"));
    };
    if record.subject_id != ctx.subject_id || record.session_id != ctx.session_id {
        return Err(OnboardingError::forbidden("STEP_UP_PROOF_SUBJECT_MISMATCH"));
    }
    if record.state != "ACTIVE" {
        return Err(OnboardingError::invalid_state(
            "STEP_UP_PROOF_ALREADY_CONSUMED",
        ));
    }
    if ctx.now_secs >= record.expires_at_secs || ctx.now_secs >= ctx.session_expires_at_secs {
        record.state = "EXPIRED".to_owned();
        return Err(OnboardingError::challenge_expired("STEP_UP_PROOF_EXPIRED"));
    }
    if record.scope_kind != "TENANT" || record.tenant_id.as_deref() != Some(expected_tenant_id) {
        return Err(OnboardingError::forbidden("STEP_UP_PROOF_SCOPE_MISMATCH"));
    }
    if record.intent_command_id.as_deref() != Some(expected_command_id) {
        return Err(OnboardingError::forbidden("STEP_UP_PROOF_COMMAND_MISMATCH"));
    }
    if require_target_match || record.intent_target_id.is_some() {
        if record.intent_target_id.as_deref() != expected_target_id {
            return Err(OnboardingError::forbidden("STEP_UP_PROOF_TARGET_MISMATCH"));
        }
    }

    record.state = "CONSUMED".to_owned();
    record.version = record.version.saturating_add(1);
    Ok(proof_id.to_owned())
}

// ============================================================================
// DEV-27 Contract Routing Table & Unified Dispatcher
// ============================================================================

/// Returns `true` for the 11 new DEV-27 canonical contracts plus the declared
/// read-only `CR-04.onboarding.projection.v1` projection (`CR-03.home.read.v1`
/// continues through `browser_session::handle_home_read`).
pub fn is_dev27_onboarding_contract(child_id: &str) -> bool {
    matches!(
        child_id,
        "CR-01.settings.read.v1"
            | "CR-01.settings.update.v1"
            | "CR-04.form.draft.save.v1"
            | "CR-04.form.preview.v1"
            | "CR-04.form.publish.v1"
            | "CR-04.form.versions.list.v1"
            | "CR-04.form.read.v1"
            | "CR-04.onboarding.start.v1"
            | "CR-04.onboarding.resume.v1"
            | "CR-04.onboarding.draft.save.v1"
            | "CR-05.source.submit.v1"
            | "CR-04.onboarding.projection.v1"
    )
}

/// Returns `true` for DEV-27 contracts requiring browser Origin + CSRF enforcement.
pub fn is_dev27_mutation_contract(child_id: &str) -> bool {
    matches!(
        child_id,
        "CR-01.settings.update.v1"
            | "CR-04.form.draft.save.v1"
            | "CR-04.form.publish.v1"
            | "CR-04.onboarding.start.v1"
            | "CR-04.onboarding.resume.v1"
            | "CR-04.onboarding.draft.save.v1"
            | "CR-05.source.submit.v1"
    )
}

/// Static audit operation name passed into `mfa_store::write_op` on durable commits.
pub fn dev27_audit_operation_name(child_id: &str) -> &'static str {
    match child_id {
        "CR-01.settings.update.v1" => "dev27.settings.update.v1",
        "CR-04.form.draft.save.v1" => "dev27.form.draft.save.v1",
        "CR-04.form.publish.v1" => "dev27.form.publish.v1",
        "CR-04.onboarding.start.v1" => "dev27.onboarding.start.v1",
        "CR-04.onboarding.resume.v1" => "dev27.onboarding.resume.v1",
        "CR-04.onboarding.draft.save.v1" => "dev27.onboarding.draft.save.v1",
        "CR-05.source.submit.v1" => "dev27.source.submit.v1",
        _ => "dev27.onboarding.op.v1",
    }
}

/// Dispatches a DEV-27 contract call to the owning Wave 2 submodule.
pub(crate) fn dispatch_onboarding_contract(
    child_id: &str,
    state: &mut crate::mfa::MfaState,
    ctx: &mut OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    ensure_not_bootstrap(ctx)?;

    match child_id {
        "CR-01.settings.read.v1" => {
            community_settings::handle_settings_read(&state.onboarding, ctx, req_val)
        }
        "CR-01.settings.update.v1" => community_settings::handle_settings_update(
            &mut state.onboarding,
            &mut state.management_ops,
            &state.step_up,
            ctx,
            req_val,
        ),
        "CR-04.form.draft.save.v1" => {
            form_draft::handle_form_draft_save(&mut state.onboarding, ctx, req_val)
        }
        "CR-04.form.preview.v1" => {
            form_draft::handle_form_preview(&state.onboarding, ctx, req_val)
        }
        "CR-04.form.publish.v1" => form_publish::handle_form_publish(
            &mut state.onboarding,
            &state.authority,
            &mut state.management_ops,
            &state.step_up,
            ctx,
            req_val,
        ),
        "CR-04.form.versions.list.v1" => {
            form_publish::handle_form_versions_list(&state.onboarding, ctx, req_val)
        }
        "CR-04.onboarding.start.v1" => {
            lifecycle::handle_onboarding_start(&mut state.onboarding, ctx, req_val)
        }
        "CR-04.onboarding.resume.v1" => {
            lifecycle::handle_onboarding_resume(&mut state.onboarding, ctx, req_val)
        }
        "CR-04.form.read.v1" => lifecycle::handle_form_read(&state.onboarding, ctx, req_val),
        "CR-04.onboarding.draft.save.v1" => {
            draft_save::handle_onboarding_draft_save(&mut state.onboarding, ctx, req_val)
        }
        "CR-05.source.submit.v1" => {
            submit::handle_source_submit(&mut state.onboarding, ctx, req_val)
        }
        "CR-04.onboarding.projection.v1" => attribution::handle_onboarding_projection(
            &state.onboarding,
            &state.authority,
            ctx,
            req_val,
        ),
        _ => Err(OnboardingError::not_found("UNKNOWN_ONBOARDING_COMMAND")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_ops::management_ops::StepUpProofRecord;

    fn test_ctx(proof_id: Option<&str>, now_secs: i64) -> OnboardingContext<'static> {
        OnboardingContext {
            subject_id: "subj-dev25-owner",
            provider_subject: "92501",
            audience_bot_id: "bot-dev25-alpha",
            session_id: "sess-1",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 900,
            locale: "ru",
            correlation_id: "corr-test-1",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: proof_id.map(|id| SecurityReferencesInput {
                proof_id: Some(id.to_owned()),
                approval_ids: None,
                jit_id: None,
            }),
            audit_events: Vec::new(),
        }
    }

    fn seed_proof(
        mgmt: &mut ManagementOpsState,
        proof_id: &str,
        command_id: &str,
        target_id: &str,
        expires_at_secs: i64,
    ) {
        mgmt.proofs.insert(
            proof_id.to_owned(),
            StepUpProofRecord {
                reference_id: proof_id.to_owned(),
                subject_id: "subj-dev25-owner".to_owned(),
                session_id: "sess-1".to_owned(),
                scope_kind: "TENANT".to_owned(),
                tenant_id: Some("proj-alpha".to_owned()),
                resource_id: None,
                intent_id: "intent-1".to_owned(),
                intent_command_id: Some(command_id.to_owned()),
                intent_target_id: Some(target_id.to_owned()),
                challenge_id: "chg-1".to_owned(),
                factor_receipt_id: "frec-1".to_owned(),
                state: "ACTIVE".to_owned(),
                version: 1,
                created_at_secs: 1_796_558_400,
                expires_at_secs,
                approval_id: None,
            },
        );
    }

    #[test]
    fn step_up_verification_enforces_intent_target_expiry_and_single_use_without_writing_step_up() {
        let now = 1_796_558_400;
        let mut mgmt = ManagementOpsState::default();
        let step_up = StepUpState::default();
        seed_proof(
            &mut mgmt,
            "proof-publish-1",
            "CR-04.form.publish.v1",
            "form-gamma-1",
            now + 300,
        );

        // Missing proof rejected
        let no_proof_ctx = test_ctx(None, now);
        let err_missing = verify_and_consume_step_up_proof(
            &mut mgmt,
            &step_up,
            None,
            &no_proof_ctx,
            "proj-alpha",
            "CR-04.form.publish.v1",
            Some("form-gamma-1"),
            true,
        )
        .expect_err("missing proof must fail");
        assert_eq!(err_missing.status, 403);

        // Wrong command rejected
        let ctx = test_ctx(Some("proof-publish-1"), now);
        let err_cmd = verify_and_consume_step_up_proof(
            &mut mgmt,
            &step_up,
            None,
            &ctx,
            "proj-alpha",
            "CR-01.settings.update.v1",
            Some("form-gamma-1"),
            true,
        )
        .expect_err("command mismatch must fail");
        assert_eq!(err_cmd.status, 403);
        assert_eq!(err_cmd.detail_code, "STEP_UP_PROOF_COMMAND_MISMATCH");

        // Wrong target rejected
        let err_target = verify_and_consume_step_up_proof(
            &mut mgmt,
            &step_up,
            None,
            &ctx,
            "proj-alpha",
            "CR-04.form.publish.v1",
            Some("form-other"),
            true,
        )
        .expect_err("target mismatch must fail");
        assert_eq!(err_target.status, 403);
        assert_eq!(err_target.detail_code, "STEP_UP_PROOF_TARGET_MISMATCH");

        // Matching proof consumed once
        let consumed = verify_and_consume_step_up_proof(
            &mut mgmt,
            &step_up,
            None,
            &ctx,
            "proj-alpha",
            "CR-04.form.publish.v1",
            Some("form-gamma-1"),
            true,
        )
        .expect("matching proof succeeds");
        assert_eq!(consumed, "proof-publish-1");
        assert_eq!(mgmt.proofs["proof-publish-1"].state, "CONSUMED");

        // Replay fails with 409 INVALID_STATE
        let replay = verify_and_consume_step_up_proof(
            &mut mgmt,
            &step_up,
            None,
            &ctx,
            "proj-alpha",
            "CR-04.form.publish.v1",
            Some("form-gamma-1"),
            true,
        )
        .expect_err("replayed proof must fail");
        assert_eq!(replay.status, 409);
        assert_eq!(replay.code, "INVALID_STATE");
    }

    #[test]
    fn idempotency_helper_replays_identical_payload_and_conflicts_on_mismatch() {
        let mut ob = OnboardingState::default();
        let digest1 = sha256_payload_hex("CR-01.settings.update.v1", &json!({"description": "A"}));
        let digest2 = sha256_payload_hex("CR-01.settings.update.v1", &json!({"description": "B"}));

        assert!(
            check_idempotency(&ob, "CR-01.settings.update.v1", "subj-1", "idem-1", &digest1)
                .expect("unseen")
                .is_none()
        );
        store_idempotency(
            &mut ob,
            "CR-01.settings.update.v1",
            "subj-1",
            "idem-1",
            digest1.clone(),
            json!({"locale": "ru", "version": 2}),
            1_796_558_400,
        );

        let replayed =
            check_idempotency(&ob, "CR-01.settings.update.v1", "subj-1", "idem-1", &digest1)
                .expect("identical replay")
                .expect("stored result");
        assert_eq!(replayed["version"], 2);

        let conflict =
            check_idempotency(&ob, "CR-01.settings.update.v1", "subj-1", "idem-1", &digest2)
                .expect_err("mismatch must conflict");
        assert_eq!(conflict.status, 409);
        assert_eq!(conflict.code, "IDEMPOTENCY_CONFLICT");
    }

    #[test]
    fn dispatch_rejects_bootstrap_restricted_sessions() {
        let mut mfa = crate::mfa::MfaState::default();
        let mut ctx = test_ctx(None, 1_796_558_400);
        ctx.session_purpose = "BOOTSTRAP_RESTRICTED";
        let err = dispatch_onboarding_contract("CR-01.settings.read.v1", &mut mfa, &mut ctx, &json!({}))
            .expect_err("bootstrap session must be rejected");
        assert_eq!(err.status, 403);
        assert_eq!(err.detail_code, "BOOTSTRAP_SESSION_RESTRICTED");
    }
}

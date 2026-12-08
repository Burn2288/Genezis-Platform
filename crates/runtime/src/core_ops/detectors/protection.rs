//! DEV-35 Wave 2 (S5 ownership): `FC-MOD-NEWCOMER-RAID` --
//! `CR-18.protection.start.v1`, `CR-18.protection.stop.v1`, and
//! `CR-18.protection.observe_join.v1`.
//!
//! Security & architectural invariants:
//! - Strictly fail-closed: rejects `BOOTSTRAP_RESTRICTED` (`403`), foreign tenants (`404`),
//!   foreign/unknown resources (`404`), revoked memberships (`403`), and callers lacking
//!   explicit role-free `DetectorCapability` (`403`).
//! - `CR-18.protection.start.v1` and `CR-18.protection.stop.v1` require single-use
//!   intent-bound Step-Up proofs consumed via `consume_protection_step_up`
//!   (`management_ops::consume_step_up_proof_shared`): missing proof -> `403`,
//!   replayed consumed proof -> `409`.
//! - Evaluates idempotency BEFORE Step-Up consumption & CAS so exact replay returns
//!   the cached receipt without burning a Step-Up proof or mutating state.
//! - Never claims unknown history is a newcomer or bot (`UNKNOWN_HISTORY`, 0 reviews).
//! - Emits `NEWCOMER_PROTECTION_REVIEW` with `action_intent = "REVIEW"` ONLY (never
//!   auto-ban or mute) and updates an independent `"PROTECTION"` rolling 86_400s
//!   `SuppressionState` separate from `"FLOOD"`.
//! - Uses caller-supplied timestamps only; zero ambient clock calls; Rust 1.85.0 clean.

use super::{
    DetectorsContext, DetectorsOutcome, DetectorsSecurityReferencesInput, DetectorsWireScope,
    authz, check_idempotency, consume_protection_step_up, ensure_not_bootstrap, fresh_id,
    push_audit_entry, record_commit_receipt, sha256_payload_hex, store_idempotency, wrap_ok,
    model::{
        DEFAULT_NOTICE_COOLDOWN_MS, DEFAULT_PROTECTION_DURATION_SECS,
        DEFAULT_PROTECTION_MAX_PER_MIN, DEFAULT_PROTECTION_MAX_TOTAL, DetectorCapability,
        DetectorReviewItemRecord, DetectorsError, DetectorsState, MAX_PROTECTION_DURATION_SECS,
        MIN_PROTECTION_DURATION_SECS, NewcomerEpisodeRecord, ProtectionCoverage,
        ProtectionModeRecord, ProtectionModeState, ProtectionPolicyRecord, ProtectionReasonCode,
        ReviewItemDecision, SuppressionStateRecord, is_valid_opaque_id,
    },
};
use crate::{
    authority::model::AuthorityState,
    core_ops::{entry::model::EntryControlState, management_ops::ManagementOpsState},
    mfa::step_up::StepUpState,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const CMD_PROTECTION_START: &str = "CR-18.protection.start.v1";
const CMD_PROTECTION_STOP: &str = "CR-18.protection.stop.v1";
const CMD_PROTECTION_OBSERVE_JOIN: &str = "CR-18.protection.observe_join.v1";
const NOTICE_KIND_PROTECTION: &str = "PROTECTION";
const REVIEW_SOURCE_NEWCOMER_PROTECTION: &str = "NEWCOMER_PROTECTION_REVIEW";
const REVIEW_ACTION_INTENT: &str = "REVIEW";

// ============================================================================
// Strict Wire Envelopes & Inputs (`API_SEAMS.md` Section 1.4-1.6)
// ============================================================================

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProtectionStartEnvelope {
    request_id: String,
    scope: DetectorsWireScope,
    input: ProtectionStartInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<DetectorsSecurityReferencesInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProtectionStartInput {
    resource_id: String,
    duration_seconds: i64,
    reason_code: ProtectionReasonCode,
    activated_at_ms: i64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProtectionStopEnvelope {
    request_id: String,
    scope: DetectorsWireScope,
    input: ProtectionStopInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<DetectorsSecurityReferencesInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProtectionStopInput {
    resource_id: String,
    mode_id: String,
    stopped_at_ms: i64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProtectionObserveJoinEnvelope {
    request_id: String,
    scope: DetectorsWireScope,
    input: ProtectionObserveJoinInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<DetectorsSecurityReferencesInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProtectionObserveJoinInput {
    resource_id: String,
    subject_id: String,
    #[serde(default)]
    provider_join_event_key: Option<String>,
    history_known: bool,
    #[serde(default)]
    observed_join_at_ms: Option<i64>,
    now_ms: i64,
}

// ============================================================================
// Shared Validation, Resource Resolution & Step-Up Pre-Check Helpers
// ============================================================================

fn validate_request_id(request_id: &str) -> Result<(), DetectorsError> {
    if !is_valid_opaque_id(request_id) {
        return Err(DetectorsError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    Ok(())
}

fn require_idempotency_key<'a>(
    envelope_key: Option<&'a str>,
    ctx_key: Option<&'a str>,
) -> Result<&'a str, DetectorsError> {
    let Some(key) = envelope_key.or(ctx_key) else {
        return Err(DetectorsError::invalid_request_field(
            "IDEMPOTENCY_KEY_REQUIRED",
            "idempotency_key",
            "REQUIRED",
        ));
    };
    if !is_valid_opaque_id(key) {
        return Err(DetectorsError::invalid_request_field(
            "IDEMPOTENCY_KEY_INVALID",
            "idempotency_key",
            "FORMAT",
        ));
    }
    Ok(key)
}

fn require_expected_version(
    envelope_version: Option<u64>,
    ctx: &DetectorsContext<'_>,
) -> Result<u64, DetectorsError> {
    let Some(version) = envelope_version.or(ctx.expected_version) else {
        return Err(DetectorsError::invalid_request_field(
            "EXPECTED_VERSION_REQUIRED",
            "expected_version",
            "REQUIRED",
        ));
    };
    if version < 1 {
        return Err(DetectorsError::invalid_request_field(
            "EXPECTED_VERSION_INVALID",
            "expected_version",
            "RANGE",
        ));
    }
    Ok(version)
}

fn validate_resource_scope_alignment(
    scope_resource_id: Option<&str>,
    input_resource_id: &str,
) -> Result<(), DetectorsError> {
    if !is_valid_opaque_id(input_resource_id) {
        return Err(DetectorsError::invalid_request_field(
            "RESOURCE_ID_INVALID",
            "input.resource_id",
            "FORMAT",
        ));
    }
    if let Some(srid) = scope_resource_id {
        if srid != input_resource_id {
            return Err(DetectorsError::invalid_request_field(
                "RESOURCE_SCOPE_MISMATCH",
                "input.resource_id",
                "MISMATCH",
            ));
        }
    }
    Ok(())
}

fn resolve_protection_policy(
    entry: &EntryControlState,
    detectors: &DetectorsState,
    tenant_id: &str,
    resource_id: &str,
) -> Result<ProtectionPolicyRecord, DetectorsError> {
    if let Some(meta) = entry.resource_meta.get(resource_id) {
        if meta.tenant_id != tenant_id {
            return Err(DetectorsError::not_found("RESOURCE_NOT_FOUND"));
        }
    }

    if let Some(policy) = detectors.protection_policy.get(resource_id) {
        if policy.tenant_id != tenant_id {
            return Err(DetectorsError::not_found("RESOURCE_NOT_FOUND"));
        }
        return Ok(policy.clone());
    }

    if let Some(meta) = entry.resource_meta.get(resource_id) {
        let community_id = meta
            .community_id
            .clone()
            .unwrap_or_else(|| format!("comm-{tenant_id}"));
        return Ok(ProtectionPolicyRecord {
            policy_id: format!("pol-prot-{resource_id}"),
            version: 1,
            tenant_id: tenant_id.to_owned(),
            community_id,
            resource_id: resource_id.to_owned(),
            default_duration_seconds: DEFAULT_PROTECTION_DURATION_SECS,
            min_duration_seconds: MIN_PROTECTION_DURATION_SECS,
            max_duration_seconds: MAX_PROTECTION_DURATION_SECS,
            max_facts_per_minute: DEFAULT_PROTECTION_MAX_PER_MIN,
            max_facts_total: DEFAULT_PROTECTION_MAX_TOTAL,
            updated_at_secs: 0,
        });
    }

    Err(DetectorsError::not_found("RESOURCE_NOT_FOUND"))
}

fn precheck_step_up_presence_and_replay(
    mgmt: &ManagementOpsState,
    sec_refs: Option<&DetectorsSecurityReferencesInput>,
    ctx: &DetectorsContext<'_>,
) -> Result<String, DetectorsError> {
    let proof_id = sec_refs
        .or(ctx.security_references.as_ref())
        .and_then(|s| s.proof_id.as_deref())
        .filter(|id| is_valid_opaque_id(id))
        .ok_or(DetectorsError::step_up_required("STEP_UP_PROOF_REQUIRED"))?;

    if let Some(record) = mgmt.proofs.get(proof_id) {
        if record.subject_id == ctx.subject_id
            && record.session_id == ctx.session_id
            && record.state != "ACTIVE"
        {
            return Err(DetectorsError::invalid_state(
                "STEP_UP_PROOF_ALREADY_CONSUMED",
            ));
        }
    }

    Ok(proof_id.to_owned())
}

fn next_generation_for_resource(detectors: &DetectorsState, resource_id: &str) -> u64 {
    let current_generation = detectors
        .protection_modes
        .get(resource_id)
        .map_or(0, |m| m.generation);
    let history_max = detectors
        .protection_history
        .iter()
        .filter(|m| m.resource_id == resource_id)
        .map(|m| m.generation)
        .max()
        .unwrap_or(0);
    current_generation.max(history_max).saturating_add(1)
}

fn current_suppression_next_eligible(
    detectors: &DetectorsState,
    tenant_id: &str,
    community_id: &str,
    subject_id: &str,
) -> Option<i64> {
    let key = DetectorsState::suppression_key(
        tenant_id,
        community_id,
        subject_id,
        NOTICE_KIND_PROTECTION,
    );
    detectors
        .suppression_states
        .get(&key)
        .filter(|s| s.last_accepted_at_ms.is_some())
        .map(|s| s.next_eligible_at_ms)
}

#[allow(clippy::too_many_arguments)]
fn build_observe_join_result(
    outcome: &str,
    mode_id: Option<&str>,
    mode_state: ProtectionModeState,
    mode_coverage: ProtectionCoverage,
    observed_join_at_ms: Option<i64>,
    newcomer_until_ms: Option<i64>,
    notification_eligible: bool,
    next_eligible_at_ms: Option<i64>,
    review_item_id: Option<&str>,
    review_created: bool,
    state_version: u64,
) -> Value {
    json!({
        "outcome": outcome,
        "mode_id": mode_id,
        "mode_state": mode_state.as_str(),
        "mode_coverage": mode_coverage.as_str(),
        "observed_join_at_ms": observed_join_at_ms,
        "newcomer_until_ms": newcomer_until_ms,
        "notification_eligible": notification_eligible,
        "next_eligible_at_ms": next_eligible_at_ms,
        "review_item_id": review_item_id,
        "review_created": review_created,
        "state_version": state_version,
    })
}

// ============================================================================
// 1. `CR-18.protection.start.v1`
// ============================================================================

/// `CR-18.protection.start.v1` handler (Wave 2 implemented by S5).
#[allow(clippy::too_many_arguments)]
pub fn handle_protection_start(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    entry: &EntryControlState,
    detectors: &mut DetectorsState,
    ctx: &DetectorsContext<'_>,
    req_val: &Value,
) -> Result<DetectorsOutcome, DetectorsError> {
    ensure_not_bootstrap(ctx)?;

    let env: ProtectionStartEnvelope = serde_json::from_value(req_val.clone())
        .map_err(|_| DetectorsError::invalid_request("INVALID_REQUEST_PAYLOAD"))?;
    validate_request_id(&env.request_id)?;
    let (tenant_id, scope_resource_id) = env.scope.require_tenant_scope()?;
    let idem_key = require_idempotency_key(env.idempotency_key.as_deref(), ctx.idempotency_key)?;
    let expected_version = require_expected_version(env.expected_version, ctx)?;
    validate_resource_scope_alignment(scope_resource_id.as_deref(), &env.input.resource_id)?;

    if env.input.activated_at_ms < 0 {
        return Err(DetectorsError::invalid_request_field(
            "ACTIVATED_AT_INVALID",
            "input.activated_at_ms",
            "RANGE",
        ));
    }

    authz::require_session_detector_capability(
        authority,
        detectors,
        ctx,
        &tenant_id,
        DetectorCapability::DetectorsProtectionManage,
    )?;

    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "resource_id": env.input.resource_id,
        "duration_seconds": env.input.duration_seconds,
        "reason_code": env.input.reason_code.as_str(),
        "activated_at_ms": env.input.activated_at_ms,
    });
    let payload_sha256 = sha256_payload_hex(CMD_PROTECTION_START, &canonical_payload);
    if let Some(cached) = check_idempotency(
        detectors,
        CMD_PROTECTION_START,
        ctx.subject_id,
        idem_key,
        &payload_sha256,
    )? {
        return Ok(DetectorsOutcome::read_only(wrap_ok(
            &env.request_id,
            cached,
            ctx.correlation_id,
        )));
    }

    let policy = resolve_protection_policy(entry, detectors, &tenant_id, &env.input.resource_id)?;

    let min_dur = policy.min_duration_seconds.max(MIN_PROTECTION_DURATION_SECS);
    let max_dur = policy.max_duration_seconds.min(MAX_PROTECTION_DURATION_SECS);
    if env.input.duration_seconds < min_dur || env.input.duration_seconds > max_dur {
        return Err(DetectorsError::invalid_request_field(
            "DURATION_OUT_OF_RANGE",
            "input.duration_seconds",
            "RANGE",
        ));
    }
    let duration_ms = env
        .input
        .duration_seconds
        .checked_mul(1_000)
        .ok_or_else(|| {
            DetectorsError::invalid_request_field(
                "DURATION_OVERFLOW",
                "input.duration_seconds",
                "RANGE",
            )
        })?;
    let expires_at_ms = env
        .input
        .activated_at_ms
        .checked_add(duration_ms)
        .ok_or_else(|| {
            DetectorsError::invalid_request_field(
                "EXPIRES_AT_OVERFLOW",
                "input.activated_at_ms",
                "RANGE",
            )
        })?;

    // Check missing Step-Up (403) & already-consumed replay (409) BEFORE CAS / ALREADY_ACTIVE,
    // without consuming a valid unconsumed proof until every precondition succeeds.
    let _proof_id = precheck_step_up_presence_and_replay(
        mgmt,
        env.security_references.as_ref(),
        ctx,
    )?;

    if expected_version != detectors.version {
        return Err(DetectorsError::version_conflict(
            "EXPECTED_VERSION_MISMATCH",
        ));
    }

    let mut stale_active_to_expire: Option<ProtectionModeRecord> = None;
    if let Some(existing) = detectors.protection_modes.get(&env.input.resource_id) {
        if existing.state == ProtectionModeState::Active {
            if env.input.activated_at_ms < existing.expires_at_ms {
                return Err(DetectorsError::invalid_state("ALREADY_ACTIVE"));
            }
            let mut expired = existing.clone();
            expired.state = ProtectionModeState::Expired;
            expired.version = expired.version.saturating_add(1);
            stale_active_to_expire = Some(expired);
        }
    }

    consume_protection_step_up(
        mgmt,
        step_up,
        env.security_references.as_ref(),
        ctx,
        &tenant_id,
        CMD_PROTECTION_START,
        Some(&env.input.resource_id),
        false,
    )?;

    if let Some(expired) = stale_active_to_expire {
        detectors.protection_history.push(expired);
    }

    let next_generation = next_generation_for_resource(detectors, &env.input.resource_id);
    let mode_id = fresh_id(detectors, "prot-mode");
    detectors.version = detectors.version.saturating_add(1);
    let state_version = detectors.version;

    let record = ProtectionModeRecord {
        mode_id: mode_id.clone(),
        version: 1,
        generation: next_generation,
        tenant_id: tenant_id.clone(),
        community_id: policy.community_id.clone(),
        resource_id: env.input.resource_id.clone(),
        state: ProtectionModeState::Active,
        reason_code: env.input.reason_code,
        coverage: ProtectionCoverage::ObservedOnly,
        activated_at_ms: env.input.activated_at_ms,
        expires_at_ms,
        stopped_at_ms: None,
        facts_emitted_total: 0,
        minute_bucket: env.input.activated_at_ms.div_euclid(60_000),
        facts_emitted_in_minute: 0,
        activated_by: ctx.subject_id.to_owned(),
        stopped_by: None,
    };

    detectors
        .protection_modes
        .insert(env.input.resource_id.clone(), record.clone());
    detectors.protection_history.push(record.clone());

    push_audit_entry(
        detectors,
        ctx,
        &tenant_id,
        &env.input.resource_id,
        CMD_PROTECTION_START,
        &mode_id,
        ProtectionModeState::Active.as_str(),
        format!(
            "protection started mode={} generation={} reason={} duration_s={}",
            mode_id,
            next_generation,
            env.input.reason_code.as_str(),
            env.input.duration_seconds
        ),
    );
    record_commit_receipt(
        detectors,
        CMD_PROTECTION_START,
        ctx,
        &tenant_id,
        &mode_id,
        state_version,
    );

    let result = json!({
        "mode_id": record.mode_id,
        "version": record.version,
        "generation": record.generation,
        "state": record.state.as_str(),
        "reason_code": record.reason_code.as_str(),
        "coverage": record.coverage.as_str(),
        "activated_at_ms": record.activated_at_ms,
        "expires_at_ms": record.expires_at_ms,
        "state_version": state_version,
    });

    store_idempotency(
        detectors,
        CMD_PROTECTION_START,
        ctx.subject_id,
        idem_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(DetectorsOutcome::mutated(wrap_ok(
        &env.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// 2. `CR-18.protection.stop.v1`
// ============================================================================

/// `CR-18.protection.stop.v1` handler (Wave 2 implemented by S5).
#[allow(clippy::too_many_arguments)]
pub fn handle_protection_stop(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    entry: &EntryControlState,
    detectors: &mut DetectorsState,
    ctx: &DetectorsContext<'_>,
    req_val: &Value,
) -> Result<DetectorsOutcome, DetectorsError> {
    ensure_not_bootstrap(ctx)?;

    let env: ProtectionStopEnvelope = serde_json::from_value(req_val.clone())
        .map_err(|_| DetectorsError::invalid_request("INVALID_REQUEST_PAYLOAD"))?;
    validate_request_id(&env.request_id)?;
    let (tenant_id, scope_resource_id) = env.scope.require_tenant_scope()?;
    let idem_key = require_idempotency_key(env.idempotency_key.as_deref(), ctx.idempotency_key)?;
    let expected_version = require_expected_version(env.expected_version, ctx)?;
    validate_resource_scope_alignment(scope_resource_id.as_deref(), &env.input.resource_id)?;

    if !is_valid_opaque_id(&env.input.mode_id) {
        return Err(DetectorsError::invalid_request_field(
            "MODE_ID_INVALID",
            "input.mode_id",
            "FORMAT",
        ));
    }
    if env.input.stopped_at_ms < 0 {
        return Err(DetectorsError::invalid_request_field(
            "STOPPED_AT_INVALID",
            "input.stopped_at_ms",
            "RANGE",
        ));
    }

    authz::require_session_detector_capability(
        authority,
        detectors,
        ctx,
        &tenant_id,
        DetectorCapability::DetectorsProtectionManage,
    )?;

    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "resource_id": env.input.resource_id,
        "mode_id": env.input.mode_id,
        "stopped_at_ms": env.input.stopped_at_ms,
    });
    let payload_sha256 = sha256_payload_hex(CMD_PROTECTION_STOP, &canonical_payload);
    if let Some(cached) = check_idempotency(
        detectors,
        CMD_PROTECTION_STOP,
        ctx.subject_id,
        idem_key,
        &payload_sha256,
    )? {
        return Ok(DetectorsOutcome::read_only(wrap_ok(
            &env.request_id,
            cached,
            ctx.correlation_id,
        )));
    }

    let _policy = resolve_protection_policy(entry, detectors, &tenant_id, &env.input.resource_id)?;

    let proof_id = precheck_step_up_presence_and_replay(
        mgmt,
        env.security_references.as_ref(),
        ctx,
    )?;

    let current_match = detectors
        .protection_modes
        .get(&env.input.resource_id)
        .filter(|m| m.mode_id == env.input.mode_id && m.tenant_id == tenant_id)
        .cloned();
    let target_mode = match current_match {
        Some(m) => m,
        None => detectors
            .protection_history
            .iter()
            .rev()
            .find(|m| {
                m.mode_id == env.input.mode_id
                    && m.resource_id == env.input.resource_id
                    && m.tenant_id == tenant_id
            })
            .cloned()
            .ok_or(DetectorsError::not_found("PROTECTION_MODE_NOT_FOUND"))?,
    };

    let bound_to_resource = mgmt
        .proofs
        .get(&proof_id)
        .and_then(|r| r.intent_target_id.as_deref())
        == Some(env.input.resource_id.as_str());
    let expected_target = if bound_to_resource {
        env.input.resource_id.as_str()
    } else {
        env.input.mode_id.as_str()
    };

    if target_mode.state.is_terminal() {
        consume_protection_step_up(
            mgmt,
            step_up,
            env.security_references.as_ref(),
            ctx,
            &tenant_id,
            CMD_PROTECTION_STOP,
            Some(expected_target),
            false,
        )?;

        let result = json!({
            "mode_id": target_mode.mode_id,
            "version": target_mode.version,
            "generation": target_mode.generation,
            "state": target_mode.state.as_str(),
            "stopped_at_ms": target_mode.stopped_at_ms,
            "already_terminal": true,
            "state_version": detectors.version,
        });
        store_idempotency(
            detectors,
            CMD_PROTECTION_STOP,
            ctx.subject_id,
            idem_key,
            payload_sha256,
            result.clone(),
            ctx.now_secs,
        );
        return Ok(DetectorsOutcome::mutated(wrap_ok(
            &env.request_id,
            result,
            ctx.correlation_id,
        )));
    }

    if target_mode.state != ProtectionModeState::Active {
        return Err(DetectorsError::invalid_state("PROTECTION_MODE_NOT_ACTIVE"));
    }

    if expected_version != detectors.version {
        return Err(DetectorsError::version_conflict(
            "EXPECTED_VERSION_MISMATCH",
        ));
    }

    consume_protection_step_up(
        mgmt,
        step_up,
        env.security_references.as_ref(),
        ctx,
        &tenant_id,
        CMD_PROTECTION_STOP,
        Some(expected_target),
        false,
    )?;

    let mut updated = target_mode;
    updated.state = ProtectionModeState::Stopped;
    updated.version = updated.version.saturating_add(1);
    updated.stopped_at_ms = Some(env.input.stopped_at_ms);
    updated.stopped_by = Some(ctx.subject_id.to_owned());

    detectors
        .protection_modes
        .insert(env.input.resource_id.clone(), updated.clone());
    detectors.protection_history.push(updated.clone());
    detectors.version = detectors.version.saturating_add(1);
    let state_version = detectors.version;

    push_audit_entry(
        detectors,
        ctx,
        &tenant_id,
        &env.input.resource_id,
        CMD_PROTECTION_STOP,
        &updated.mode_id,
        ProtectionModeState::Stopped.as_str(),
        format!(
            "protection stopped mode={} generation={} stopped_at_ms={}",
            updated.mode_id, updated.generation, env.input.stopped_at_ms
        ),
    );
    record_commit_receipt(
        detectors,
        CMD_PROTECTION_STOP,
        ctx,
        &tenant_id,
        &updated.mode_id,
        state_version,
    );

    let result = json!({
        "mode_id": updated.mode_id,
        "version": updated.version,
        "generation": updated.generation,
        "state": updated.state.as_str(),
        "stopped_at_ms": updated.stopped_at_ms,
        "already_terminal": false,
        "state_version": state_version,
    });

    store_idempotency(
        detectors,
        CMD_PROTECTION_STOP,
        ctx.subject_id,
        idem_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(DetectorsOutcome::mutated(wrap_ok(
        &env.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// 3. `CR-18.protection.observe_join.v1`
// ============================================================================

/// `CR-18.protection.observe_join.v1` handler (Wave 2 implemented by S5).
pub fn handle_protection_observe_join(
    authority: &AuthorityState,
    entry: &EntryControlState,
    detectors: &mut DetectorsState,
    ctx: &DetectorsContext<'_>,
    req_val: &Value,
) -> Result<DetectorsOutcome, DetectorsError> {
    ensure_not_bootstrap(ctx)?;

    let env: ProtectionObserveJoinEnvelope = serde_json::from_value(req_val.clone())
        .map_err(|_| DetectorsError::invalid_request("INVALID_REQUEST_PAYLOAD"))?;
    validate_request_id(&env.request_id)?;
    let (tenant_id, scope_resource_id) = env.scope.require_tenant_scope()?;
    let idem_key = require_idempotency_key(env.idempotency_key.as_deref(), ctx.idempotency_key)?;
    let _expected_version = require_expected_version(env.expected_version, ctx)?;
    let _ = &env.security_references;
    validate_resource_scope_alignment(scope_resource_id.as_deref(), &env.input.resource_id)?;

    if !is_valid_opaque_id(&env.input.subject_id) {
        return Err(DetectorsError::invalid_request_field(
            "SUBJECT_ID_INVALID",
            "input.subject_id",
            "FORMAT",
        ));
    }
    if env.input.now_ms < 0 {
        return Err(DetectorsError::invalid_request_field(
            "NOW_MS_INVALID",
            "input.now_ms",
            "RANGE",
        ));
    }
    if let Some(join_ts) = env.input.observed_join_at_ms {
        if join_ts < 0 {
            return Err(DetectorsError::invalid_request_field(
                "OBSERVED_JOIN_AT_INVALID",
                "input.observed_join_at_ms",
                "RANGE",
            ));
        }
    }

    let norm_join_key = env
        .input
        .provider_join_event_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let Some(jk) = norm_join_key {
        if !is_valid_opaque_id(jk) {
            return Err(DetectorsError::invalid_request_field(
                "JOIN_EVENT_KEY_INVALID",
                "input.provider_join_event_key",
                "FORMAT",
            ));
        }
    }

    authz::require_session_detector_capability(
        authority,
        detectors,
        ctx,
        &tenant_id,
        DetectorCapability::DetectorsEvaluate,
    )?;

    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "resource_id": env.input.resource_id,
        "subject_id": env.input.subject_id,
        "provider_join_event_key": norm_join_key,
        "history_known": env.input.history_known,
        "observed_join_at_ms": env.input.observed_join_at_ms,
        "now_ms": env.input.now_ms,
    });
    let payload_sha256 = sha256_payload_hex(CMD_PROTECTION_OBSERVE_JOIN, &canonical_payload);
    if let Some(cached) = check_idempotency(
        detectors,
        CMD_PROTECTION_OBSERVE_JOIN,
        ctx.subject_id,
        idem_key,
        &payload_sha256,
    )? {
        return Ok(DetectorsOutcome::read_only(wrap_ok(
            &env.request_id,
            cached,
            ctx.correlation_id,
        )));
    }

    let policy = resolve_protection_policy(entry, detectors, &tenant_id, &env.input.resource_id)?;
    let existing_supp_next = current_suppression_next_eligible(
        detectors,
        &tenant_id,
        &policy.community_id,
        &env.input.subject_id,
    );
    let episode_key =
        DetectorsState::newcomer_key(&tenant_id, &env.input.resource_id, &env.input.subject_id);

    // 1. Check current ProtectionMode and auto-expire if `now_ms >= mode.expires_at_ms`.
    let current_mode_opt = detectors
        .protection_modes
        .get(&env.input.resource_id)
        .filter(|m| m.tenant_id == tenant_id)
        .cloned();

    let mut mode = match current_mode_opt {
        None => {
            let existing_ep = detectors.newcomer_episodes.get(&episode_key);
            let result = build_observe_join_result(
                "MODE_INACTIVE",
                None,
                ProtectionModeState::Inactive,
                ProtectionCoverage::ObservedOnly,
                existing_ep.and_then(|e| e.observed_join_at_ms),
                existing_ep.and_then(|e| e.newcomer_until_ms),
                false,
                existing_supp_next,
                None,
                false,
                detectors.version,
            );
            store_idempotency(
                detectors,
                CMD_PROTECTION_OBSERVE_JOIN,
                ctx.subject_id,
                idem_key,
                payload_sha256,
                result.clone(),
                ctx.now_secs,
            );
            return Ok(DetectorsOutcome::mutated(wrap_ok(
                &env.request_id,
                result,
                ctx.correlation_id,
            )));
        }
        Some(mut m) => {
            if m.state == ProtectionModeState::Active && env.input.now_ms >= m.expires_at_ms {
                m.state = ProtectionModeState::Expired;
                m.version = m.version.saturating_add(1);
                detectors
                    .protection_modes
                    .insert(env.input.resource_id.clone(), m.clone());
                detectors.protection_history.push(m.clone());
                detectors.version = detectors.version.saturating_add(1);
                let state_version = detectors.version;

                push_audit_entry(
                    detectors,
                    ctx,
                    &tenant_id,
                    &env.input.resource_id,
                    CMD_PROTECTION_OBSERVE_JOIN,
                    &m.mode_id,
                    ProtectionModeState::Expired.as_str(),
                    format!(
                        "protection expired mode={} generation={} now_ms={}",
                        m.mode_id, m.generation, env.input.now_ms
                    ),
                );
                record_commit_receipt(
                    detectors,
                    CMD_PROTECTION_OBSERVE_JOIN,
                    ctx,
                    &tenant_id,
                    &m.mode_id,
                    state_version,
                );

                let existing_ep = detectors.newcomer_episodes.get(&episode_key);
                let result = build_observe_join_result(
                    "MODE_EXPIRED",
                    Some(&m.mode_id),
                    ProtectionModeState::Expired,
                    m.coverage,
                    existing_ep.and_then(|e| e.observed_join_at_ms),
                    existing_ep.and_then(|e| e.newcomer_until_ms),
                    false,
                    existing_supp_next,
                    None,
                    false,
                    state_version,
                );
                store_idempotency(
                    detectors,
                    CMD_PROTECTION_OBSERVE_JOIN,
                    ctx.subject_id,
                    idem_key,
                    payload_sha256,
                    result.clone(),
                    ctx.now_secs,
                );
                return Ok(DetectorsOutcome::mutated(wrap_ok(
                    &env.request_id,
                    result,
                    ctx.correlation_id,
                )));
            }

            if m.state == ProtectionModeState::Expired {
                let existing_ep = detectors.newcomer_episodes.get(&episode_key);
                let result = build_observe_join_result(
                    "MODE_EXPIRED",
                    Some(&m.mode_id),
                    ProtectionModeState::Expired,
                    m.coverage,
                    existing_ep.and_then(|e| e.observed_join_at_ms),
                    existing_ep.and_then(|e| e.newcomer_until_ms),
                    false,
                    existing_supp_next,
                    None,
                    false,
                    detectors.version,
                );
                store_idempotency(
                    detectors,
                    CMD_PROTECTION_OBSERVE_JOIN,
                    ctx.subject_id,
                    idem_key,
                    payload_sha256,
                    result.clone(),
                    ctx.now_secs,
                );
                return Ok(DetectorsOutcome::mutated(wrap_ok(
                    &env.request_id,
                    result,
                    ctx.correlation_id,
                )));
            }

            if m.state != ProtectionModeState::Active {
                let existing_ep = detectors.newcomer_episodes.get(&episode_key);
                let result = build_observe_join_result(
                    "MODE_INACTIVE",
                    Some(&m.mode_id),
                    m.state,
                    m.coverage,
                    existing_ep.and_then(|e| e.observed_join_at_ms),
                    existing_ep.and_then(|e| e.newcomer_until_ms),
                    false,
                    existing_supp_next,
                    None,
                    false,
                    detectors.version,
                );
                store_idempotency(
                    detectors,
                    CMD_PROTECTION_OBSERVE_JOIN,
                    ctx.subject_id,
                    idem_key,
                    payload_sha256,
                    result.clone(),
                    ctx.now_secs,
                );
                return Ok(DetectorsOutcome::mutated(wrap_ok(
                    &env.request_id,
                    result,
                    ctx.correlation_id,
                )));
            }

            m
        }
    };

    // 2. Unknown history: NEVER claim unknown history is a newcomer or bot!
    let Some(input_observed_join_at_ms) = env
        .input
        .observed_join_at_ms
        .filter(|_| env.input.history_known)
    else {
        let ep_entry = detectors
            .newcomer_episodes
            .entry(episode_key.clone())
            .or_insert_with(|| NewcomerEpisodeRecord {
                episode_key: episode_key.clone(),
                tenant_id: tenant_id.clone(),
                community_id: policy.community_id.clone(),
                resource_id: env.input.resource_id.clone(),
                subject_id: env.input.subject_id.clone(),
                history_known: false,
                first_provider_join_event_key: None,
                observed_join_at_ms: None,
                newcomer_until_ms: None,
                seen_join_event_keys: BTreeSet::new(),
                last_review_mode_id: None,
                last_review_item_id: None,
                updated_at_ms: env.input.now_ms,
            });
        ep_entry.updated_at_ms = env.input.now_ms;

        detectors.version = detectors.version.saturating_add(1);
        let state_version = detectors.version;
        push_audit_entry(
            detectors,
            ctx,
            &tenant_id,
            &env.input.resource_id,
            CMD_PROTECTION_OBSERVE_JOIN,
            &env.input.subject_id,
            "UNKNOWN_HISTORY",
            format!(
                "join observed with unknown history subject={} mode={} review_created=false",
                env.input.subject_id, mode.mode_id
            ),
        );
        record_commit_receipt(
            detectors,
            CMD_PROTECTION_OBSERVE_JOIN,
            ctx,
            &tenant_id,
            &env.input.subject_id,
            state_version,
        );

        let result = build_observe_join_result(
            "UNKNOWN_HISTORY",
            Some(&mode.mode_id),
            mode.state,
            mode.coverage,
            None,
            None,
            false,
            existing_supp_next,
            None,
            false,
            state_version,
        );
        store_idempotency(
            detectors,
            CMD_PROTECTION_OBSERVE_JOIN,
            ctx.subject_id,
            idem_key,
            payload_sha256,
            result.clone(),
            ctx.now_secs,
        );
        return Ok(DetectorsOutcome::mutated(wrap_ok(
            &env.request_id,
            result,
            ctx.correlation_id,
        )));
    };

    // 3. Dedup NewcomerObservation per `(tenant_id, resource_id, subject_id)`:
    // duplicate `provider_join_event_key` NEVER extends `newcomer_until_ms` and NEVER creates
    // a duplicate review.
    let mut episode = match detectors.newcomer_episodes.get(&episode_key).cloned() {
        Some(existing) if existing.history_known && existing.newcomer_until_ms.is_some() => {
            let duplicate_key = match norm_join_key {
                Some(jk) => {
                    existing.seen_join_event_keys.contains(jk)
                        || existing.first_provider_join_event_key.as_deref() == Some(jk)
                }
                None => false,
            };
            let already_reviewed_in_mode =
                existing.last_review_mode_id.as_deref() == Some(mode.mode_id.as_str());

            if duplicate_key || already_reviewed_in_mode {
                let mut preserved = existing;
                if let Some(jk) = norm_join_key {
                    preserved.seen_join_event_keys.insert(jk.to_owned());
                }
                preserved.updated_at_ms = env.input.now_ms;
                let kept_join = preserved.observed_join_at_ms;
                let kept_until = preserved.newcomer_until_ms;
                let kept_review = preserved.last_review_item_id.clone();
                detectors
                    .newcomer_episodes
                    .insert(episode_key.clone(), preserved);

                let result = build_observe_join_result(
                    "DUPLICATE_JOIN_DEDUP",
                    Some(&mode.mode_id),
                    mode.state,
                    mode.coverage,
                    kept_join,
                    kept_until,
                    false,
                    existing_supp_next,
                    kept_review.as_deref(),
                    false,
                    detectors.version,
                );
                store_idempotency(
                    detectors,
                    CMD_PROTECTION_OBSERVE_JOIN,
                    ctx.subject_id,
                    idem_key,
                    payload_sha256,
                    result.clone(),
                    ctx.now_secs,
                );
                return Ok(DetectorsOutcome::mutated(wrap_ok(
                    &env.request_id,
                    result,
                    ctx.correlation_id,
                )));
            }

            let mut updated_ep = existing;
            if let Some(jk) = norm_join_key {
                updated_ep.seen_join_event_keys.insert(jk.to_owned());
            }
            updated_ep.updated_at_ms = env.input.now_ms;
            updated_ep
        }
        _ => {
            let newcomer_until_ms = input_observed_join_at_ms
                .checked_add(DEFAULT_NOTICE_COOLDOWN_MS)
                .ok_or_else(|| {
                    DetectorsError::invalid_request_field(
                        "NEWCOMER_UNTIL_OVERFLOW",
                        "input.observed_join_at_ms",
                        "RANGE",
                    )
                })?;
            let mut seen = BTreeSet::new();
            if let Some(jk) = norm_join_key {
                seen.insert(jk.to_owned());
            }
            NewcomerEpisodeRecord {
                episode_key: episode_key.clone(),
                tenant_id: tenant_id.clone(),
                community_id: policy.community_id.clone(),
                resource_id: env.input.resource_id.clone(),
                subject_id: env.input.subject_id.clone(),
                history_known: true,
                first_provider_join_event_key: norm_join_key.map(str::to_owned),
                observed_join_at_ms: Some(input_observed_join_at_ms),
                newcomer_until_ms: Some(newcomer_until_ms),
                seen_join_event_keys: seen,
                last_review_mode_id: None,
                last_review_item_id: None,
                updated_at_ms: env.input.now_ms,
            }
        }
    };

    let effective_join_ms = episode.observed_join_at_ms.unwrap_or(input_observed_join_at_ms);
    let effective_until_ms = episode
        .newcomer_until_ms
        .unwrap_or_else(|| effective_join_ms.saturating_add(DEFAULT_NOTICE_COOLDOWN_MS));

    // 4. Verify subject is still a newcomer (`now_ms < newcomer_until_ms`).
    if env.input.now_ms >= effective_until_ms {
        detectors
            .newcomer_episodes
            .insert(episode_key.clone(), episode);
        detectors.version = detectors.version.saturating_add(1);
        let state_version = detectors.version;

        push_audit_entry(
            detectors,
            ctx,
            &tenant_id,
            &env.input.resource_id,
            CMD_PROTECTION_OBSERVE_JOIN,
            &env.input.subject_id,
            "NOT_NEWCOMER",
            format!(
                "join outside newcomer window subject={} mode={} review_created=false",
                env.input.subject_id, mode.mode_id
            ),
        );
        record_commit_receipt(
            detectors,
            CMD_PROTECTION_OBSERVE_JOIN,
            ctx,
            &tenant_id,
            &env.input.subject_id,
            state_version,
        );

        let result = build_observe_join_result(
            "NOT_NEWCOMER",
            Some(&mode.mode_id),
            mode.state,
            mode.coverage,
            Some(effective_join_ms),
            Some(effective_until_ms),
            false,
            existing_supp_next,
            None,
            false,
            state_version,
        );
        store_idempotency(
            detectors,
            CMD_PROTECTION_OBSERVE_JOIN,
            ctx.subject_id,
            idem_key,
            payload_sha256,
            result.clone(),
            ctx.now_secs,
        );
        return Ok(DetectorsOutcome::mutated(wrap_ok(
            &env.request_id,
            result,
            ctx.correlation_id,
        )));
    }

    // 5. Enforce per-minute (100) and per-mode (1000) quotas -> `coverage = LIMITED`.
    let current_minute_bucket = env.input.now_ms.div_euclid(60_000);
    if current_minute_bucket != mode.minute_bucket {
        mode.minute_bucket = current_minute_bucket;
        mode.facts_emitted_in_minute = 0;
    }

    let max_per_min = policy.max_facts_per_minute.max(1);
    let max_total = policy.max_facts_total.max(1);
    if mode.facts_emitted_in_minute >= max_per_min || mode.facts_emitted_total >= max_total {
        mode.coverage = ProtectionCoverage::Limited;
        mode.version = mode.version.saturating_add(1);
        detectors
            .protection_modes
            .insert(env.input.resource_id.clone(), mode.clone());
        detectors.protection_history.push(mode.clone());
        detectors
            .newcomer_episodes
            .insert(episode_key.clone(), episode);
        detectors.version = detectors.version.saturating_add(1);
        let state_version = detectors.version;

        push_audit_entry(
            detectors,
            ctx,
            &tenant_id,
            &env.input.resource_id,
            CMD_PROTECTION_OBSERVE_JOIN,
            &mode.mode_id,
            "QUOTA_LIMITED",
            format!(
                "protection quota reached mode={} per_min={}/{} total={}/{} coverage=LIMITED",
                mode.mode_id,
                mode.facts_emitted_in_minute,
                max_per_min,
                mode.facts_emitted_total,
                max_total
            ),
        );
        record_commit_receipt(
            detectors,
            CMD_PROTECTION_OBSERVE_JOIN,
            ctx,
            &tenant_id,
            &mode.mode_id,
            state_version,
        );

        let result = build_observe_join_result(
            "QUOTA_LIMITED",
            Some(&mode.mode_id),
            mode.state,
            ProtectionCoverage::Limited,
            Some(effective_join_ms),
            Some(effective_until_ms),
            false,
            existing_supp_next,
            None,
            false,
            state_version,
        );
        store_idempotency(
            detectors,
            CMD_PROTECTION_OBSERVE_JOIN,
            ctx.subject_id,
            idem_key,
            payload_sha256,
            result.clone(),
            ctx.now_secs,
        );
        return Ok(DetectorsOutcome::mutated(wrap_ok(
            &env.request_id,
            result,
            ctx.correlation_id,
        )));
    }

    // 6. Within quota: create ONE `NEWCOMER_PROTECTION_REVIEW` item (`action_intent = "REVIEW"`
    // only, NEVER auto-ban/mute) and update independent `"PROTECTION"` rolling 86_400s suppression.
    mode.facts_emitted_in_minute = mode.facts_emitted_in_minute.saturating_add(1);
    mode.facts_emitted_total = mode.facts_emitted_total.saturating_add(1);
    mode.version = mode.version.saturating_add(1);
    detectors
        .protection_modes
        .insert(env.input.resource_id.clone(), mode.clone());

    let review_item_id = fresh_id(detectors, "rev-prot");
    detectors.review_items.insert(
        review_item_id.clone(),
        DetectorReviewItemRecord {
            review_item_id: review_item_id.clone(),
            version: 1,
            tenant_id: tenant_id.clone(),
            community_id: policy.community_id.clone(),
            resource_id: env.input.resource_id.clone(),
            subject_id: env.input.subject_id.clone(),
            source_kind: REVIEW_SOURCE_NEWCOMER_PROTECTION.to_owned(),
            policy_id: policy.policy_id.clone(),
            policy_locale: None,
            matched_token_or_domain: Some(mode.reason_code.as_str().to_owned()),
            action_intent: REVIEW_ACTION_INTENT.to_owned(),
            decision: ReviewItemDecision::Pending,
            decision_reason: None,
            decided_by: None,
            created_at_ms: env.input.now_ms,
            updated_at_ms: env.input.now_ms,
        },
    );

    episode.last_review_mode_id = Some(mode.mode_id.clone());
    episode.last_review_item_id = Some(review_item_id.clone());
    episode.updated_at_ms = env.input.now_ms;
    detectors
        .newcomer_episodes
        .insert(episode_key, episode);

    let supp_key = DetectorsState::suppression_key(
        &tenant_id,
        &policy.community_id,
        &env.input.subject_id,
        NOTICE_KIND_PROTECTION,
    );
    let supp_entry = detectors
        .suppression_states
        .entry(supp_key.clone())
        .or_insert_with(|| SuppressionStateRecord {
            suppression_key: supp_key,
            tenant_id: tenant_id.clone(),
            community_id: policy.community_id.clone(),
            subject_id: env.input.subject_id.clone(),
            notice_kind: NOTICE_KIND_PROTECTION.to_owned(),
            last_accepted_at_ms: None,
            next_eligible_at_ms: 0,
            suppressed_count: 0,
        });

    let notification_eligible = supp_entry.last_accepted_at_ms.is_none()
        || env.input.now_ms >= supp_entry.next_eligible_at_ms;
    if notification_eligible {
        supp_entry.last_accepted_at_ms = Some(env.input.now_ms);
        supp_entry.next_eligible_at_ms = env.input.now_ms.saturating_add(DEFAULT_NOTICE_COOLDOWN_MS);
    } else {
        supp_entry.suppressed_count = supp_entry.suppressed_count.saturating_add(1);
    }
    let next_eligible_at_ms = Some(supp_entry.next_eligible_at_ms);

    detectors.version = detectors.version.saturating_add(1);
    let state_version = detectors.version;

    push_audit_entry(
        detectors,
        ctx,
        &tenant_id,
        &env.input.resource_id,
        CMD_PROTECTION_OBSERVE_JOIN,
        &review_item_id,
        REVIEW_SOURCE_NEWCOMER_PROTECTION,
        format!(
            "newcomer protection review created review={} subject={} mode={} notification_eligible={}",
            review_item_id, env.input.subject_id, mode.mode_id, notification_eligible
        ),
    );
    record_commit_receipt(
        detectors,
        CMD_PROTECTION_OBSERVE_JOIN,
        ctx,
        &tenant_id,
        &review_item_id,
        state_version,
    );

    let result = build_observe_join_result(
        REVIEW_SOURCE_NEWCOMER_PROTECTION,
        Some(&mode.mode_id),
        mode.state,
        mode.coverage,
        Some(effective_join_ms),
        Some(effective_until_ms),
        notification_eligible,
        next_eligible_at_ms,
        Some(&review_item_id),
        true,
        state_version,
    );

    store_idempotency(
        detectors,
        CMD_PROTECTION_OBSERVE_JOIN,
        ctx.subject_id,
        idem_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(DetectorsOutcome::mutated(wrap_ok(
        &env.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// Unit Tests (`DEV-35 Wave 2 S5`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        authority::model::{Membership, Project, ProjectStatus, Role, Status},
        core_ops::{
            detectors::model::DEV35_SEED_TS_SECS,
            entry::model::{RESOURCE_ALPHA_PRIMARY, RESOURCE_BETA_PRIMARY},
            management_ops::StepUpProofRecord,
        },
    };

    const TEST_SESSION_ID: &str = "sess-dev35-prot";
    // 2026-12-10T12:00:00.000Z in epoch milliseconds
    const TS_12_00_Z_MS: i64 = 1_796_904_000_000;
    // 2026-12-10T23:59:00.000Z in epoch milliseconds
    const TS_23_59_Z_MS: i64 = 1_796_947_140_000;

    fn seeded_fixture(
        now_secs: i64,
    ) -> (
        AuthorityState,
        ManagementOpsState,
        StepUpState,
        EntryControlState,
        DetectorsState,
    ) {
        let mut auth = AuthorityState::default();
        auth.projects.insert(
            "proj-alpha".to_owned(),
            Project {
                id: "proj-alpha".to_owned(),
                owner_subject_id: "subj-dev25-owner".to_owned(),
                ownership_epoch: 1,
                version: 1,
                status: ProjectStatus::Active,
            },
        );
        auth.projects.insert(
            "proj-beta".to_owned(),
            Project {
                id: "proj-beta".to_owned(),
                owner_subject_id: "subj-dev25-foreign".to_owned(),
                ownership_epoch: 1,
                version: 1,
                status: ProjectStatus::Active,
            },
        );
        for (id, subj, proj, role) in [
            ("mem-owner", "subj-dev25-owner", "proj-alpha", Role::Owner),
            ("mem-mod", "subj-dev25-mod", "proj-alpha", Role::Moderator),
            ("mem-member", "subj-dev25-member", "proj-alpha", Role::Member),
            ("mem-foreign", "subj-dev25-foreign", "proj-beta", Role::Owner),
        ] {
            auth.memberships.insert(
                id.to_owned(),
                Membership {
                    id: id.to_owned(),
                    subject_id: subj.to_owned(),
                    project_id: proj.to_owned(),
                    role,
                    epoch: 1,
                    version: 1,
                    status: Status::Active,
                },
            );
        }

        let mgmt = ManagementOpsState::default();
        let step_up = StepUpState::default();
        let entry = EntryControlState::default();
        let mut detectors = DetectorsState::default();
        detectors.seed_synthetic_dev35(now_secs);
        (auth, mgmt, step_up, entry, detectors)
    }

    fn make_ctx<'a>(subject_id: &'a str, purpose: &'a str, now_secs: i64) -> DetectorsContext<'a> {
        DetectorsContext {
            subject_id,
            session_id: TEST_SESSION_ID,
            session_purpose: purpose,
            session_expires_at_secs: now_secs + 3_600,
            audience_bot_id: "bot-dev25-alpha",
            locale: "en",
            correlation_id: "corr-dev35-s5",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    fn seed_step_up_proof(
        mgmt: &mut ManagementOpsState,
        proof_id: &str,
        subject_id: &str,
        command_id: &str,
        target_id: Option<&str>,
        now_secs: i64,
    ) {
        mgmt.proofs.insert(
            proof_id.to_owned(),
            StepUpProofRecord {
                reference_id: proof_id.to_owned(),
                subject_id: subject_id.to_owned(),
                session_id: TEST_SESSION_ID.to_owned(),
                scope_kind: "TENANT".to_owned(),
                tenant_id: Some("proj-alpha".to_owned()),
                resource_id: None,
                intent_id: format!("intent-{proof_id}"),
                intent_command_id: Some(command_id.to_owned()),
                intent_target_id: target_id.map(str::to_owned),
                challenge_id: format!("chg-{proof_id}"),
                factor_receipt_id: format!("frec-{proof_id}"),
                state: "ACTIVE".to_owned(),
                version: 1,
                created_at_secs: now_secs,
                expires_at_secs: now_secs + 300,
                approval_id: None,
            },
        );
    }

    #[test]
    fn protection_1200_plus_900s_exact_1215_boundary_and_lifecycle_stop_terminal() {
        let t0 = DEV35_SEED_TS_SECS;
        let (auth, mut mgmt, mut step_up, entry, mut detectors) = seeded_fixture(t0);
        let owner_ctx = make_ctx("subj-dev25-owner", "STANDARD", t0);

        // Out-of-range duration (< 60 or > 3600) returns 400 without consuming Step-Up proof.
        seed_step_up_proof(
            &mut mgmt,
            "proof-start-1",
            "subj-dev25-owner",
            CMD_PROTECTION_START,
            Some(RESOURCE_ALPHA_PRIMARY),
            t0,
        );
        let too_short = handle_protection_start(
            &auth,
            &mut mgmt,
            &mut step_up,
            &entry,
            &mut detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-short",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "duration_seconds": 59,
                    "reason_code": "MANUAL_RAID",
                    "activated_at_ms": TS_12_00_Z_MS,
                },
                "idempotency_key": "idem-short",
                "expected_version": 1,
                "security_references": { "proof_id": "proof-start-1" },
            }),
        )
        .expect_err("duration < 60 must fail");
        assert_eq!(too_short.status, 400);
        assert_eq!(mgmt.proofs["proof-start-1"].state, "ACTIVE");

        let too_long = handle_protection_start(
            &auth,
            &mut mgmt,
            &mut step_up,
            &entry,
            &mut detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-long",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "duration_seconds": 3601,
                    "reason_code": "MANUAL_RAID",
                    "activated_at_ms": TS_12_00_Z_MS,
                },
                "idempotency_key": "idem-long",
                "expected_version": 1,
                "security_references": { "proof_id": "proof-start-1" },
            }),
        )
        .expect_err("duration > 3600 must fail");
        assert_eq!(too_long.status, 400);
        assert_eq!(mgmt.proofs["proof-start-1"].state, "ACTIVE");

        // Start protection at 12:00:00Z for 900s -> expires_at_ms = 12:15:00.000Z exclusive.
        let started = handle_protection_start(
            &auth,
            &mut mgmt,
            &mut step_up,
            &entry,
            &mut detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-start-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "duration_seconds": 900,
                    "reason_code": "MANUAL_RAID",
                    "activated_at_ms": TS_12_00_Z_MS,
                },
                "idempotency_key": "idem-start-1",
                "expected_version": 1,
                "security_references": { "proof_id": "proof-start-1" },
            }),
        )
        .expect("start at 12:00Z for 900s must succeed");
        assert!(started.mutated);
        let mode_id_1 = started.envelope["result"]["mode_id"]
            .as_str()
            .expect("mode_id")
            .to_owned();
        let expires_12_15_ms = TS_12_00_Z_MS + 900_000;
        assert_eq!(started.envelope["result"]["state"], "ACTIVE");
        assert_eq!(started.envelope["result"]["coverage"], "OBSERVED_ONLY");
        assert_eq!(started.envelope["result"]["generation"], 1);
        assert_eq!(started.envelope["result"]["expires_at_ms"], expires_12_15_ms);
        assert_eq!(mgmt.proofs["proof-start-1"].state, "CONSUMED");

        // Second start before 12:15:00Z -> 409 ALREADY_ACTIVE without burning fresh proof.
        seed_step_up_proof(
            &mut mgmt,
            "proof-start-active",
            "subj-dev25-owner",
            CMD_PROTECTION_START,
            None,
            t0,
        );
        let expected_ver = detectors.version;
        let already = handle_protection_start(
            &auth,
            &mut mgmt,
            &mut step_up,
            &entry,
            &mut detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-start-dup",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "duration_seconds": 900,
                    "reason_code": "NEWCOMER_REVIEW",
                    "activated_at_ms": expires_12_15_ms - 1,
                },
                "idempotency_key": "idem-start-dup",
                "expected_version": expected_ver,
                "security_references": { "proof_id": "proof-start-active" },
            }),
        )
        .expect_err("unexpired active mode must reject with 409 ALREADY_ACTIVE");
        assert_eq!(already.status, 409);
        assert_eq!(already.detail_code, "ALREADY_ACTIVE");
        assert_eq!(mgmt.proofs["proof-start-active"].state, "ACTIVE");

        // Join at 12:14:59.999Z (1ms before exclusive expiry) -> ACTIVE -> creates REVIEW item.
        let join_before = handle_protection_observe_join(
            &auth,
            &entry,
            &mut detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-join-before",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "subject_id": "subj-new-1",
                    "provider_join_event_key": "join-evt-1",
                    "history_known": true,
                    "observed_join_at_ms": TS_12_00_Z_MS + 60_000,
                    "now_ms": expires_12_15_ms - 1,
                },
                "idempotency_key": "idem-join-before",
                "expected_version": 1,
            }),
        )
        .expect("join at 12:14:59.999Z must succeed");
        assert_eq!(
            join_before.envelope["result"]["outcome"],
            "NEWCOMER_PROTECTION_REVIEW"
        );
        assert_eq!(join_before.envelope["result"]["review_created"], true);
        let review_id = join_before.envelope["result"]["review_item_id"]
            .as_str()
            .expect("review_item_id");
        assert_eq!(detectors.review_items[review_id].action_intent, "REVIEW");

        // Join at exact 12:15:00.000Z -> auto-expires ACTIVE -> EXPIRED, 0 review created.
        let join_at_expiry = handle_protection_observe_join(
            &auth,
            &entry,
            &mut detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-join-exp",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "subject_id": "subj-new-2",
                    "provider_join_event_key": "join-evt-2",
                    "history_known": true,
                    "observed_join_at_ms": expires_12_15_ms,
                    "now_ms": expires_12_15_ms,
                },
                "idempotency_key": "idem-join-exp",
                "expected_version": 1,
            }),
        )
        .expect("join at exact 12:15:00Z must expire mode");
        assert_eq!(join_at_expiry.envelope["result"]["outcome"], "MODE_EXPIRED");
        assert_eq!(join_at_expiry.envelope["result"]["mode_state"], "EXPIRED");
        assert_eq!(join_at_expiry.envelope["result"]["review_created"], false);
        assert_eq!(
            detectors.protection_modes[RESOURCE_ALPHA_PRIMARY].state,
            ProtectionModeState::Expired
        );

        // Stop on already EXPIRED mode -> already_terminal = true.
        seed_step_up_proof(
            &mut mgmt,
            "proof-stop-expired",
            "subj-dev25-owner",
            CMD_PROTECTION_STOP,
            Some(&mode_id_1),
            t0,
        );
        let expected_ver = detectors.version;
        let stop_expired = handle_protection_stop(
            &auth,
            &mut mgmt,
            &mut step_up,
            &entry,
            &mut detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-stop-exp",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "mode_id": mode_id_1,
                    "stopped_at_ms": expires_12_15_ms + 1_000,
                },
                "idempotency_key": "idem-stop-exp",
                "expected_version": expected_ver,
                "security_references": { "proof_id": "proof-stop-expired" },
            }),
        )
        .expect("stop on expired mode returns already_terminal");
        assert_eq!(stop_expired.envelope["result"]["already_terminal"], true);
        assert_eq!(stop_expired.envelope["result"]["state"], "EXPIRED");

        // Start generation 2 using the unburned proof-start-active, then manually stop it.
        let expected_ver = detectors.version;
        let started_2 = handle_protection_start(
            &auth,
            &mut mgmt,
            &mut step_up,
            &entry,
            &mut detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-start-2",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "duration_seconds": 600,
                    "reason_code": "NEWCOMER_REVIEW",
                    "activated_at_ms": expires_12_15_ms + 5_000,
                },
                "idempotency_key": "idem-start-2",
                "expected_version": expected_ver,
                "security_references": { "proof_id": "proof-start-active" },
            }),
        )
        .expect("generation 2 start succeeds");
        assert_eq!(started_2.envelope["result"]["generation"], 2);
        let mode_id_2 = started_2.envelope["result"]["mode_id"]
            .as_str()
            .expect("mode_id_2")
            .to_owned();

        // Manual stop transitions ACTIVE -> STOPPED, then repeat stop -> already_terminal=true.
        seed_step_up_proof(
            &mut mgmt,
            "proof-stop-2",
            "subj-dev25-owner",
            CMD_PROTECTION_STOP,
            Some(&mode_id_2),
            t0,
        );
        let expected_ver = detectors.version;
        let stopped_2 = handle_protection_stop(
            &auth,
            &mut mgmt,
            &mut step_up,
            &entry,
            &mut detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-stop-2",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "mode_id": mode_id_2,
                    "stopped_at_ms": expires_12_15_ms + 10_000,
                },
                "idempotency_key": "idem-stop-2",
                "expected_version": expected_ver,
                "security_references": { "proof_id": "proof-stop-2" },
            }),
        )
        .expect("manual stop succeeds");
        assert_eq!(stopped_2.envelope["result"]["state"], "STOPPED");
        assert_eq!(stopped_2.envelope["result"]["already_terminal"], false);
        assert_eq!(
            stopped_2.envelope["result"]["stopped_at_ms"],
            expires_12_15_ms + 10_000
        );

        seed_step_up_proof(
            &mut mgmt,
            "proof-stop-2-again",
            "subj-dev25-owner",
            CMD_PROTECTION_STOP,
            Some(&mode_id_2),
            t0,
        );
        let stopped_again = handle_protection_stop(
            &auth,
            &mut mgmt,
            &mut step_up,
            &entry,
            &mut detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-stop-2-again",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "mode_id": mode_id_2,
                    "stopped_at_ms": expires_12_15_ms + 20_000,
                },
                "idempotency_key": "idem-stop-2-again",
                "expected_version": 1,
                "security_references": { "proof_id": "proof-stop-2-again" },
            }),
        )
        .expect("second stop returns already_terminal");
        assert_eq!(stopped_again.envelope["result"]["already_terminal"], true);
        assert_eq!(stopped_again.envelope["result"]["state"], "STOPPED");
    }

    #[test]
    fn unknown_history_duplicate_join_dedup_and_non_newcomer_invariants() {
        let t0 = DEV35_SEED_TS_SECS;
        let (auth, mut mgmt, mut step_up, entry, mut detectors) = seeded_fixture(t0);
        let owner_ctx = make_ctx("subj-dev25-owner", "STANDARD", t0);

        seed_step_up_proof(
            &mut mgmt,
            "proof-s1",
            "subj-dev25-owner",
            CMD_PROTECTION_START,
            None,
            t0,
        );
        let expected_ver = detectors.version;
        handle_protection_start(
            &auth,
            &mut mgmt,
            &mut step_up,
            &entry,
            &mut detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-s1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "duration_seconds": 900,
                    "reason_code": "NEWCOMER_REVIEW",
                    "activated_at_ms": TS_12_00_Z_MS,
                },
                "idempotency_key": "idem-s1",
                "expected_version": expected_ver,
                "security_references": { "proof_id": "proof-s1" },
            }),
        )
        .expect("start mode");

        // 1. Unknown history -> UNKNOWN_HISTORY, 0 reviews created.
        let unknown = handle_protection_observe_join(
            &auth,
            &entry,
            &mut detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-unk",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "subject_id": "subj-unknown-hist",
                    "provider_join_event_key": null,
                    "history_known": false,
                    "observed_join_at_ms": null,
                    "now_ms": TS_12_00_Z_MS + 10_000,
                },
                "idempotency_key": "idem-unk",
                "expected_version": 1,
            }),
        )
        .expect("unknown history must return UNKNOWN_HISTORY");
        assert_eq!(unknown.envelope["result"]["outcome"], "UNKNOWN_HISTORY");
        assert_eq!(unknown.envelope["result"]["review_created"], false);
        assert!(unknown.envelope["result"]["newcomer_until_ms"].is_null());
        assert!(detectors.review_items.is_empty());

        // 2. Known younger newcomer join -> 1 review created, newcomer_until_ms = join + 86_400_000.
        let join_ts = TS_12_00_Z_MS + 20_000;
        let expected_until = join_ts + DEFAULT_NOTICE_COOLDOWN_MS;
        let first_join = handle_protection_observe_join(
            &auth,
            &entry,
            &mut detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-j1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "subject_id": "subj-fresh",
                    "provider_join_event_key": "tg-join-dup-key",
                    "history_known": true,
                    "observed_join_at_ms": join_ts,
                    "now_ms": TS_12_00_Z_MS + 30_000,
                },
                "idempotency_key": "idem-j1",
                "expected_version": 1,
            }),
        )
        .expect("first known join succeeds");
        assert_eq!(
            first_join.envelope["result"]["outcome"],
            "NEWCOMER_PROTECTION_REVIEW"
        );
        assert_eq!(first_join.envelope["result"]["review_created"], true);
        assert_eq!(first_join.envelope["result"]["newcomer_until_ms"], expected_until);
        assert_eq!(detectors.review_items.len(), 1);

        // 3. Duplicate join key with later observed_join_at_ms MUST NOT extend newcomer_until_ms
        //    and MUST NOT create a duplicate review.
        let dup_join = handle_protection_observe_join(
            &auth,
            &entry,
            &mut detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-j2",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "subject_id": "subj-fresh",
                    "provider_join_event_key": "tg-join-dup-key",
                    "history_known": true,
                    "observed_join_at_ms": join_ts + 120_000,
                    "now_ms": TS_12_00_Z_MS + 150_000,
                },
                "idempotency_key": "idem-j2",
                "expected_version": 1,
            }),
        )
        .expect("duplicate join dedup succeeds");
        assert_eq!(dup_join.envelope["result"]["outcome"], "DUPLICATE_JOIN_DEDUP");
        assert_eq!(dup_join.envelope["result"]["review_created"], false);
        assert_eq!(dup_join.envelope["result"]["observed_join_at_ms"], join_ts);
        assert_eq!(dup_join.envelope["result"]["newcomer_until_ms"], expected_until);
        assert_eq!(detectors.review_items.len(), 1);

        // 4. Older veteran member (joined > 24h ago) -> NOT_NEWCOMER, 0 reviews created.
        let veteran = handle_protection_observe_join(
            &auth,
            &entry,
            &mut detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-vet",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "subject_id": "subj-veteran",
                    "provider_join_event_key": "tg-join-vet",
                    "history_known": true,
                    "observed_join_at_ms": TS_12_00_Z_MS - DEFAULT_NOTICE_COOLDOWN_MS,
                    "now_ms": TS_12_00_Z_MS + 5_000,
                },
                "idempotency_key": "idem-vet",
                "expected_version": 1,
            }),
        )
        .expect("veteran join returns NOT_NEWCOMER");
        assert_eq!(veteran.envelope["result"]["outcome"], "NOT_NEWCOMER");
        assert_eq!(veteran.envelope["result"]["review_created"], false);
        assert_eq!(detectors.review_items.len(), 1);
    }

    #[test]
    fn quota_per_minute_and_per_mode_transition_coverage_to_limited() {
        let t0 = DEV35_SEED_TS_SECS;
        let (auth, mut mgmt, mut step_up, entry, mut detectors) = seeded_fixture(t0);
        let owner_ctx = make_ctx("subj-dev25-owner", "STANDARD", t0);

        seed_step_up_proof(
            &mut mgmt,
            "proof-quota-1",
            "subj-dev25-owner",
            CMD_PROTECTION_START,
            None,
            t0,
        );
        let expected_ver = detectors.version;
        handle_protection_start(
            &auth,
            &mut mgmt,
            &mut step_up,
            &entry,
            &mut detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-q-start",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "duration_seconds": 900,
                    "reason_code": "MANUAL_RAID",
                    "activated_at_ms": TS_12_00_Z_MS,
                },
                "idempotency_key": "idem-q-start",
                "expected_version": expected_ver,
                "security_references": { "proof_id": "proof-quota-1" },
            }),
        )
        .expect("start mode");

        // Emit exactly 100 joins in the same minute -> all succeed with OBSERVED_ONLY.
        for idx in 0..DEFAULT_PROTECTION_MAX_PER_MIN {
            let res = handle_protection_observe_join(
                &auth,
                &entry,
                &mut detectors,
                &owner_ctx,
                &json!({
                    "request_id": format!("req-q-{idx}"),
                    "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                    "input": {
                        "resource_id": RESOURCE_ALPHA_PRIMARY,
                        "subject_id": format!("subj-raid-{idx}"),
                        "provider_join_event_key": format!("join-raid-{idx}"),
                        "history_known": true,
                        "observed_join_at_ms": TS_12_00_Z_MS + 1_000,
                        "now_ms": TS_12_00_Z_MS + 10_000,
                    },
                    "idempotency_key": format!("idem-q-{idx}"),
                    "expected_version": 1,
                }),
            )
            .expect("within 100/min quota");
            assert_eq!(res.envelope["result"]["review_created"], true);
            assert_eq!(res.envelope["result"]["mode_coverage"], "OBSERVED_ONLY");
        }

        // 101st join in the same minute -> QUOTA_LIMITED and coverage flips to LIMITED.
        let over = handle_protection_observe_join(
            &auth,
            &entry,
            &mut detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-q-101",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "subject_id": "subj-raid-101",
                    "provider_join_event_key": "join-raid-101",
                    "history_known": true,
                    "observed_join_at_ms": TS_12_00_Z_MS + 1_000,
                    "now_ms": TS_12_00_Z_MS + 11_000,
                },
                "idempotency_key": "idem-q-101",
                "expected_version": 1,
            }),
        )
        .expect("over-quota returns QUOTA_LIMITED");
        assert_eq!(over.envelope["result"]["outcome"], "QUOTA_LIMITED");
        assert_eq!(over.envelope["result"]["mode_coverage"], "LIMITED");
        assert_eq!(over.envelope["result"]["review_created"], false);
        assert_eq!(detectors.review_items.len(), 100);
        assert_eq!(
            detectors.protection_modes[RESOURCE_ALPHA_PRIMARY].coverage,
            ProtectionCoverage::Limited
        );

        // Verify per-mode total cap across minutes (e.g. next minute when total reaches limit).
        let total_limit = detectors.protection_policy[RESOURCE_ALPHA_PRIMARY].max_facts_total;
        if let Some(mode_rec) = detectors.protection_modes.get_mut(RESOURCE_ALPHA_PRIMARY) {
            mode_rec.coverage = ProtectionCoverage::ObservedOnly;
            mode_rec.facts_emitted_total = total_limit;
            mode_rec.facts_emitted_in_minute = 0;
        }
        let over_total = handle_protection_observe_join(
            &auth,
            &entry,
            &mut detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-q-total",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "subject_id": "subj-raid-total",
                    "provider_join_event_key": "join-raid-total",
                    "history_known": true,
                    "observed_join_at_ms": TS_12_00_Z_MS + 61_000,
                    "now_ms": TS_12_00_Z_MS + 65_000,
                },
                "idempotency_key": "idem-q-total",
                "expected_version": 1,
            }),
        )
        .expect("over-total returns QUOTA_LIMITED");
        assert_eq!(over_total.envelope["result"]["outcome"], "QUOTA_LIMITED");
        assert_eq!(over_total.envelope["result"]["mode_coverage"], "LIMITED");
        assert_eq!(over_total.envelope["result"]["review_created"], false);
        assert_eq!(
            detectors.protection_modes[RESOURCE_ALPHA_PRIMARY].coverage,
            ProtectionCoverage::Limited
        );
    }

    #[test]
    fn step_up_missing_replay_idempotency_and_rbac_isolation() {
        let t0 = DEV35_SEED_TS_SECS;
        let (auth, mut mgmt, mut step_up, entry, mut detectors) = seeded_fixture(t0);
        let owner_ctx = make_ctx("subj-dev25-owner", "STANDARD", t0);
        let mod_ctx = make_ctx("subj-dev25-mod", "STANDARD", t0);
        let member_ctx = make_ctx("subj-dev25-member", "STANDARD", t0);
        let foreign_ctx = make_ctx("subj-dev25-foreign", "STANDARD", t0);
        let boot_ctx = make_ctx("subj-dev25-owner", "BOOTSTRAP_RESTRICTED", t0);

        // Bootstrap rejected -> 403
        let boot_err = handle_protection_start(
            &auth,
            &mut mgmt,
            &mut step_up,
            &entry,
            &mut detectors,
            &boot_ctx,
            &json!({}),
        )
        .expect_err("bootstrap blocked");
        assert_eq!(boot_err.status, 403);

        // Mod lacks detectors.protection.manage -> 403 on start
        let mod_start_err = handle_protection_start(
            &auth,
            &mut mgmt,
            &mut step_up,
            &entry,
            &mut detectors,
            &mod_ctx,
            &json!({
                "request_id": "req-mod-start",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "duration_seconds": 900,
                    "reason_code": "MANUAL_RAID",
                    "activated_at_ms": TS_12_00_Z_MS,
                },
                "idempotency_key": "idem-mod-start",
                "expected_version": 1,
            }),
        )
        .expect_err("mod cannot start protection");
        assert_eq!(mod_start_err.status, 403);

        // Foreign tenant on proj-alpha -> 404
        let foreign_err = handle_protection_start(
            &auth,
            &mut mgmt,
            &mut step_up,
            &entry,
            &mut detectors,
            &foreign_ctx,
            &json!({
                "request_id": "req-for-start",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "duration_seconds": 900,
                    "reason_code": "MANUAL_RAID",
                    "activated_at_ms": TS_12_00_Z_MS,
                },
                "idempotency_key": "idem-for-start",
                "expected_version": 1,
            }),
        )
        .expect_err("foreign tenant must get 404");
        assert_eq!(foreign_err.status, 404);

        // Owner on proj-alpha targeting proj-beta resource -> 404 RESOURCE_NOT_FOUND
        let cross_res_err = handle_protection_start(
            &auth,
            &mut mgmt,
            &mut step_up,
            &entry,
            &mut detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-cross-res",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_BETA_PRIMARY,
                    "duration_seconds": 900,
                    "reason_code": "MANUAL_RAID",
                    "activated_at_ms": TS_12_00_Z_MS,
                },
                "idempotency_key": "idem-cross-res",
                "expected_version": 1,
            }),
        )
        .expect_err("cross-tenant resource must get 404");
        assert_eq!(cross_res_err.status, 404);

        // Missing Step-Up proof -> 403 STEP_UP_REQUIRED
        let missing_su = handle_protection_start(
            &auth,
            &mut mgmt,
            &mut step_up,
            &entry,
            &mut detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-no-su",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "duration_seconds": 900,
                    "reason_code": "MANUAL_RAID",
                    "activated_at_ms": TS_12_00_Z_MS,
                },
                "idempotency_key": "idem-no-su",
                "expected_version": 1,
            }),
        )
        .expect_err("missing Step-Up proof must return 403");
        assert_eq!(missing_su.status, 403);
        assert_eq!(missing_su.code, "STEP_UP_REQUIRED");

        // Valid start + exact idempotency replay + consumed proof replay (409)
        seed_step_up_proof(
            &mut mgmt,
            "proof-once",
            "subj-dev25-owner",
            CMD_PROTECTION_START,
            None,
            t0,
        );
        let req_start = json!({
            "request_id": "req-su-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "duration_seconds": 900,
                "reason_code": "MANUAL_RAID",
                "activated_at_ms": TS_12_00_Z_MS,
            },
            "idempotency_key": "idem-su-1",
            "expected_version": 1,
            "security_references": { "proof_id": "proof-once" },
        });
        let first = handle_protection_start(
            &auth,
            &mut mgmt,
            &mut step_up,
            &entry,
            &mut detectors,
            &owner_ctx,
            &req_start,
        )
        .expect("first start succeeds");
        assert!(first.mutated);

        // Exact idempotent replay succeeds without re-consuming Step-Up proof.
        let replay = handle_protection_start(
            &auth,
            &mut mgmt,
            &mut step_up,
            &entry,
            &mut detectors,
            &owner_ctx,
            &req_start,
        )
        .expect("exact idempotent replay must succeed");
        assert!(!replay.mutated);
        assert_eq!(replay.envelope["result"], first.envelope["result"]);

        // Replaying consumed proof with a new idempotency key -> 409 INVALID_STATE.
        let expected_ver = detectors.version;
        let proof_replay = handle_protection_start(
            &auth,
            &mut mgmt,
            &mut step_up,
            &entry,
            &mut detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-su-replay",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "duration_seconds": 900,
                    "reason_code": "MANUAL_RAID",
                    "activated_at_ms": TS_12_00_Z_MS + 1_000_000,
                },
                "idempotency_key": "idem-su-replay",
                "expected_version": expected_ver,
                "security_references": { "proof_id": "proof-once" },
            }),
        )
        .expect_err("consumed proof replay must return 409");
        assert_eq!(proof_replay.status, 409);
        assert_eq!(proof_replay.detail_code, "STEP_UP_PROOF_ALREADY_CONSUMED");

        // Mod CAN call observe_join (holds detectors.evaluate); member CANNOT (403).
        let mod_join = handle_protection_observe_join(
            &auth,
            &entry,
            &mut detectors,
            &mod_ctx,
            &json!({
                "request_id": "req-mod-join",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "subject_id": "subj-mod-check",
                    "provider_join_event_key": "join-mod-1",
                    "history_known": true,
                    "observed_join_at_ms": TS_12_00_Z_MS + 1_000,
                    "now_ms": TS_12_00_Z_MS + 2_000,
                },
                "idempotency_key": "idem-mod-join",
                "expected_version": 1,
            }),
        )
        .expect("mod holds detectors.evaluate");
        assert_eq!(mod_join.envelope["result"]["review_created"], true);

        let member_err = handle_protection_observe_join(
            &auth,
            &entry,
            &mut detectors,
            &member_ctx,
            &json!({
                "request_id": "req-mem-join",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "subject_id": "subj-mem-check",
                    "provider_join_event_key": "join-mem-1",
                    "history_known": true,
                    "observed_join_at_ms": TS_12_00_Z_MS + 1_000,
                    "now_ms": TS_12_00_Z_MS + 2_000,
                },
                "idempotency_key": "idem-mem-join",
                "expected_version": 1,
            }),
        )
        .expect_err("member lacks detectors.evaluate");
        assert_eq!(member_err.status, 403);
    }

    #[test]
    fn independent_protection_rolling_24h_suppression_across_utc_midnight() {
        let t0 = DEV35_SEED_TS_SECS;
        let (auth, mut mgmt, mut step_up, entry, mut detectors) = seeded_fixture(t0);
        let owner_ctx = make_ctx("subj-dev25-owner", "STANDARD", t0);

        // Pre-seed a FLOOD suppression at 23:59:00Z to prove PROTECTION is completely independent.
        let flood_supp_key = DetectorsState::suppression_key(
            "proj-alpha",
            "comm-alpha",
            "subj-midnight",
            "FLOOD",
        );
        detectors.suppression_states.insert(
            flood_supp_key.clone(),
            SuppressionStateRecord {
                suppression_key: flood_supp_key.clone(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                subject_id: "subj-midnight".to_owned(),
                notice_kind: "FLOOD".to_owned(),
                last_accepted_at_ms: Some(TS_23_59_Z_MS),
                next_eligible_at_ms: TS_23_59_Z_MS + DEFAULT_NOTICE_COOLDOWN_MS,
                suppressed_count: 0,
            },
        );

        // Generation 1 active at 23:59:00Z
        seed_step_up_proof(
            &mut mgmt,
            "proof-m-start-1",
            "subj-dev25-owner",
            CMD_PROTECTION_START,
            None,
            t0,
        );
        let expected_ver = detectors.version;
        let s1 = handle_protection_start(
            &auth,
            &mut mgmt,
            &mut step_up,
            &entry,
            &mut detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-ms1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "duration_seconds": 60,
                    "reason_code": "NEWCOMER_REVIEW",
                    "activated_at_ms": TS_23_59_Z_MS,
                },
                "idempotency_key": "idem-ms1",
                "expected_version": expected_ver,
                "security_references": { "proof_id": "proof-m-start-1" },
            }),
        )
        .expect("start gen 1 at 23:59Z");
        assert_eq!(s1.envelope["result"]["generation"], 1);

        // First PROTECTION notice at 23:59:00Z -> eligible=true despite FLOOD suppression!
        let obs1 = handle_protection_observe_join(
            &auth,
            &entry,
            &mut detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-mo1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "subject_id": "subj-midnight",
                    "provider_join_event_key": "join-m-1",
                    "history_known": true,
                    "observed_join_at_ms": TS_23_59_Z_MS + 1_000,
                    "now_ms": TS_23_59_Z_MS,
                },
                "idempotency_key": "idem-mo1",
                "expected_version": 1,
            }),
        )
        .expect("first protection notice at 23:59Z");
        assert_eq!(obs1.envelope["result"]["notification_eligible"], true);
        assert_eq!(
            obs1.envelope["result"]["next_eligible_at_ms"],
            TS_23_59_Z_MS + DEFAULT_NOTICE_COOLDOWN_MS
        );

        // Start generation 2 at 00:01:00Z (2 minutes later, across UTC midnight; gen 1 expired at 00:00Z).
        let ts_00_01_z_ms = TS_23_59_Z_MS + 120_000;
        seed_step_up_proof(
            &mut mgmt,
            "proof-m-start-2",
            "subj-dev25-owner",
            CMD_PROTECTION_START,
            None,
            t0,
        );
        let expected_ver = detectors.version;
        let s2 = handle_protection_start(
            &auth,
            &mut mgmt,
            &mut step_up,
            &entry,
            &mut detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-ms2",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "duration_seconds": 60,
                    "reason_code": "NEWCOMER_REVIEW",
                    "activated_at_ms": ts_00_01_z_ms,
                },
                "idempotency_key": "idem-ms2",
                "expected_version": expected_ver,
                "security_references": { "proof_id": "proof-m-start-2" },
            }),
        )
        .expect("start gen 2 at 00:01Z");
        assert_eq!(s2.envelope["result"]["generation"], 2);

        // Second PROTECTION trigger at 00:01:00Z -> suppressed (notification_eligible=false)!
        let obs2 = handle_protection_observe_join(
            &auth,
            &entry,
            &mut detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-mo2",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "subject_id": "subj-midnight",
                    "provider_join_event_key": "join-m-2",
                    "history_known": true,
                    "observed_join_at_ms": ts_00_01_z_ms,
                    "now_ms": ts_00_01_z_ms,
                },
                "idempotency_key": "idem-mo2",
                "expected_version": 1,
            }),
        )
        .expect("second protection trigger at 00:01Z");
        assert_eq!(obs2.envelope["result"]["review_created"], true);
        assert_eq!(obs2.envelope["result"]["notification_eligible"], false);
        assert_eq!(
            obs2.envelope["result"]["next_eligible_at_ms"],
            TS_23_59_Z_MS + DEFAULT_NOTICE_COOLDOWN_MS
        );

        let prot_supp_key = DetectorsState::suppression_key(
            "proj-alpha",
            "comm-alpha",
            "subj-midnight",
            NOTICE_KIND_PROTECTION,
        );
        assert_eq!(detectors.suppression_states[&prot_supp_key].suppressed_count, 1);
        assert_eq!(detectors.suppression_states[&flood_supp_key].suppressed_count, 0);

        // Generation 3 at exact +86_400_000ms (24h later): notification_eligible flips back to true!
        let ts_next_23_59_ms = TS_23_59_Z_MS + DEFAULT_NOTICE_COOLDOWN_MS;
        seed_step_up_proof(
            &mut mgmt,
            "proof-m-start-3",
            "subj-dev25-owner",
            CMD_PROTECTION_START,
            None,
            t0,
        );
        let expected_ver = detectors.version;
        handle_protection_start(
            &auth,
            &mut mgmt,
            &mut step_up,
            &entry,
            &mut detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-ms3",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "duration_seconds": 60,
                    "reason_code": "NEWCOMER_REVIEW",
                    "activated_at_ms": ts_next_23_59_ms,
                },
                "idempotency_key": "idem-ms3",
                "expected_version": expected_ver,
                "security_references": { "proof_id": "proof-m-start-3" },
            }),
        )
        .expect("start gen 3 at +24h");

        let obs3 = handle_protection_observe_join(
            &auth,
            &entry,
            &mut detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-mo3",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "subject_id": "subj-midnight",
                    "provider_join_event_key": "join-m-3",
                    "history_known": true,
                    "observed_join_at_ms": ts_next_23_59_ms,
                    "now_ms": ts_next_23_59_ms,
                },
                "idempotency_key": "idem-mo3",
                "expected_version": 1,
            }),
        )
        .expect("protection notice re-eligible at +24h");
        assert_eq!(obs3.envelope["result"]["review_created"], true);
        assert_eq!(obs3.envelope["result"]["notification_eligible"], true);
        assert_eq!(
            obs3.envelope["result"]["next_eligible_at_ms"],
            ts_next_23_59_ms + DEFAULT_NOTICE_COOLDOWN_MS
        );
    }
}

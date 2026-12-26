//! DEV-32 Wave 2 (S5 ownership): `FC-ENTRY-MIGRATION` lifecycle state machine —
//! `CR-06.migration.{start,pause,resume,cancel,finish}.v1` (Step-Up proof consumption,
//! fresh `preview_token` verification, CAS `expected_version`, idempotency, explicit
//! post-grace `AUTHORIZE_ENFORCEMENT`, and terminal `finish` honesty preserving `UNKNOWN`
//! operations unmasked).
//!
//! Security & architectural invariants:
//! - Strictly fail-closed: rejects `BOOTSTRAP_RESTRICTED` (`403`), foreign tenants (`404`),
//!   and callers lacking explicit `MigrationCapability::MigrationManage` (`403`).
//! - Validates CAS `expected_version`, plan state, grace completion, and `preview_token`
//!   BEFORE consuming single-use Step-Up proof so rejected calls never burn proofs/previews.
//! - `handle_migration_finish` NEVER modifies, masks, or hides `UNKNOWN` cohort items or
//!   operations.
//! - Uses caller-supplied UTC `ctx.now_secs` only; zero ambient clock calls.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero reserved `gen` identifiers).

use super::{
    MigrationContext, MigrationError, MigrationOutcome, MigrationSecurityReferencesInput,
    MigrationWireScope, authz, check_idempotency, ensure_not_bootstrap, fresh_id, push_audit_event,
    record_commit_receipt, sha256_payload_hex, store_idempotency,
    verify_and_consume_migration_step_up, wrap_ok,
    model::{
        CohortItemState, MigrationCapability, MigrationPhase, MigrationPlanRecord,
        MigrationPlanState, MigrationState, is_valid_opaque_id,
    },
};
use crate::{
    authority::model::AuthorityState,
    core_ops::{
        entry::model::{
            EntryControlState, EntryOperationRecord, EntryOperationState, ObservationPresence,
        },
        management_ops::ManagementOpsState,
    },
};
use serde::Deserialize;
use serde_json::{Value, json};

const CMD_MIGRATION_START: &str = "CR-06.migration.start.v1";
const CMD_MIGRATION_PAUSE: &str = "CR-06.migration.pause.v1";
const CMD_MIGRATION_RESUME: &str = "CR-06.migration.resume.v1";
const CMD_MIGRATION_CANCEL: &str = "CR-06.migration.cancel.v1";
const CMD_MIGRATION_FINISH: &str = "CR-06.migration.finish.v1";

// ============================================================================
// Strict Frozen D2 Wire Input DTOs (`CR-06.migration.*.v1.schema.json`)
// ============================================================================

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LifecycleEnvelope<T> {
    request_id: String,
    scope: MigrationWireScope,
    input: T,
    idempotency_key: String,
    expected_version: u64,
    #[serde(default)]
    security_references: Option<MigrationSecurityReferencesInput>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum StartIntent {
    Activate,
    AuthorizeEnforcement,
}

impl StartIntent {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Activate => "ACTIVATE",
            Self::AuthorizeEnforcement => "AUTHORIZE_ENFORCEMENT",
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MigrationStartInput {
    intent: StartIntent,
    migration_id: String,
    preview_token: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MigrationPauseInput {
    migration_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MigrationResumeInput {
    migration_id: String,
    preview_token: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MigrationTerminalInput {
    migration_id: String,
    reason_code: String,
}

// ============================================================================
// Internal Validation & Pre-Flight Helpers
// ============================================================================

fn validate_common_envelope<T>(
    req: &LifecycleEnvelope<T>,
) -> Result<(String, Option<String>), MigrationError> {
    if !is_valid_opaque_id(&req.request_id) {
        return Err(MigrationError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    if req.scope.kind.as_deref() != Some("TENANT") {
        return Err(MigrationError::invalid_request_field(
            "TENANT_SCOPE_REQUIRED",
            "scope.kind",
            "REQUIRED",
        ));
    }
    let (tenant_id, scope_resource_id) = req.scope.require_tenant_scope()?;
    if !is_valid_opaque_id(&req.idempotency_key) {
        return Err(MigrationError::invalid_request_field(
            "IDEMPOTENCY_KEY_INVALID",
            "idempotency_key",
            "FORMAT",
        ));
    }
    if req.expected_version < 1 {
        return Err(MigrationError::invalid_request_field(
            "EXPECTED_VERSION_INVALID",
            "expected_version",
            "RANGE",
        ));
    }
    Ok((tenant_id, scope_resource_id))
}

fn lookup_plan_checked(
    migration: &MigrationState,
    tenant_id: &str,
    scope_resource_id: Option<&str>,
    migration_id: &str,
    expected_version: u64,
) -> Result<MigrationPlanRecord, MigrationError> {
    let Some(plan) = migration.plans.get(migration_id) else {
        return Err(MigrationError::not_found("MIGRATION_PLAN_NOT_FOUND"));
    };
    if plan.tenant_id != tenant_id {
        return Err(MigrationError::not_found("MIGRATION_PLAN_NOT_FOUND"));
    }
    if let Some(srid) = scope_resource_id {
        if plan.resource_id != srid {
            return Err(MigrationError::not_found("MIGRATION_PLAN_RESOURCE_MISMATCH"));
        }
    }
    if plan.version != expected_version {
        return Err(MigrationError::version_conflict("MIGRATION_VERSION_CONFLICT"));
    }
    Ok(plan.clone())
}

// Only transitions that open or extend work reserve the resource.
// Never shorten a saved grace period to make a legacy plan runnable.
pub(super) fn require_ft_window(
    migration: &MigrationState,
    plan: &MigrationPlanRecord,
    now: i64,
) -> Result<(), MigrationError> {
    if !plan.tenant_id.starts_with("ft-project-") {
        return Ok(());
    }
    const GRACE_SECS: i64 = 14 * 24 * 60 * 60;
    if now >= plan.deadline_at {
        return Err(MigrationError::invalid_state("MIGRATION_DEADLINE_REACHED"));
    }
    if plan.notice_at.checked_add(GRACE_SECS) != Some(plan.grace_until)
        || plan.grace_until >= plan.deadline_at
        || (plan.state == MigrationPlanState::Draft && now > plan.notice_at)
    {
        return Err(MigrationError::invalid_state("FT_MIGRATION_INVALID_WINDOW"));
    }
    if migration.plans.iter().any(|(id, other)| {
        id != &plan.migration_id
            && other.tenant_id == plan.tenant_id
            && other.resource_id == plan.resource_id
            && matches!(other.state, MigrationPlanState::Running | MigrationPlanState::Paused)
    }) {
        return Err(MigrationError::invalid_state("FT_MIGRATION_RESOURCE_BUSY"));
    }
    Ok(())
}

fn require_ft_candidates(
    migration: &MigrationState,
    plan: &MigrationPlanRecord,
) -> Result<(), MigrationError> {
    if !plan.tenant_id.starts_with("ft-project-") {
        return Ok(());
    }
    // Dispatch refreshes candidates under the same lock. A new observation
    // for the same subject cannot authorize the old cohort snapshot.
    let rows = migration.cohorts_for_plan(&plan.migration_id);
    if rows.is_empty() || rows.len() as u64 != plan.known_count || rows.iter().any(|row| {
        row.tenant_id != plan.tenant_id || row.source_observation_id.trim().is_empty()
            || !migration.candidates.values().any(|candidate| {
                candidate.verification == super::model::CandidateVerification::VerifiedEligible
                    && candidate.tenant_id == plan.tenant_id
                    && candidate.community_id == plan.community_id
                    && candidate.resource_id == plan.resource_id
                    && candidate.subject_id == row.subject_id
                    && candidate.source_observation_id == row.source_observation_id
            })
    }) {
        return Err(MigrationError::invalid_state("FT_MIGRATION_CANDIDATES_CHANGED"));
    }
    Ok(())
}

fn validate_preview_token_readonly(
    migration: &MigrationState,
    plan: &MigrationPlanRecord,
    preview_token: &str,
    expected_purpose: &str,
    now_secs: i64,
) -> Result<(), MigrationError> {
    if !is_valid_opaque_id(preview_token) {
        return Err(MigrationError::invalid_request_field(
            "PREVIEW_TOKEN_INVALID",
            "input.preview_token",
            "FORMAT",
        ));
    }
    let Some(preview) = migration.previews.get(preview_token) else {
        return Err(MigrationError::preview_required("PREVIEW_TOKEN_NOT_FOUND"));
    };
    if preview.consumed {
        return Err(MigrationError::preview_mismatch(
            "PREVIEW_TOKEN_ALREADY_CONSUMED",
        ));
    }
    if now_secs >= preview.valid_until_secs {
        return Err(MigrationError::preview_expired("PREVIEW_TOKEN_EXPIRED"));
    }
    if preview.tenant_id != plan.tenant_id
        || preview.resource_id != plan.resource_id
        || preview.community_id != plan.community_id
        || preview.binding_epoch != plan.binding_epoch
        || preview.entry_policy_revision != plan.entry_policy_revision
        || preview.purpose != expected_purpose
        || preview.migration_id.as_deref() != Some(plan.migration_id.as_str())
    {
        return Err(MigrationError::preview_mismatch("PREVIEW_TOKEN_MISMATCH"));
    }
    if let Some(pv) = preview.plan_version {
        if pv != plan.version {
            return Err(MigrationError::preview_mismatch(
                "PREVIEW_PLAN_VERSION_MISMATCH",
            ));
        }
    }
    if !preview.eligibility_watermark.is_empty()
        && !plan.preview_digest.is_empty()
        && preview.eligibility_watermark != plan.preview_digest
    {
        return Err(MigrationError::preview_mismatch(
            "PREVIEW_WATERMARK_MISMATCH",
        ));
    }
    Ok(())
}

fn require_and_consume_step_up<'proof>(
    mgmt: &mut ManagementOpsState,
    step_up: impl Into<super::ProofSource<'proof>>,
    sec_refs: Option<&MigrationSecurityReferencesInput>,
    ctx: &MigrationContext<'_>,
    tenant_id: &str,
    command_id: &str,
    migration_id: &str,
) -> Result<String, MigrationError> {
    let has_proof = sec_refs
        .or(ctx.security_references.as_ref())
        .and_then(|s| s.proof_id.as_deref())
        .map(str::trim)
        .is_some_and(|s| !s.is_empty());
    if !has_proof {
        return Err(MigrationError::step_up_required("STEP_UP_PROOF_REQUIRED"));
    }
    verify_and_consume_migration_step_up(
        mgmt,
        step_up,
        sec_refs,
        ctx,
        tenant_id,
        command_id,
        Some(migration_id),
        false,
    )
}

fn validate_reason_code(raw: &str) -> Result<String, MigrationError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || !is_valid_opaque_id(trimmed) {
        return Err(MigrationError::invalid_request_field(
            "REASON_CODE_INVALID",
            "input.reason_code",
            "FORMAT",
        ));
    }
    Ok(trimmed.to_owned())
}

// ============================================================================
// Public Contract Handlers (`CR-06.migration.{start,pause,resume,cancel,finish}.v1`)
// ============================================================================

/// Handles `CR-06.migration.start.v1` (`ACTIVATE` | `AUTHORIZE_ENFORCEMENT`, Step-Up).
#[allow(clippy::too_many_arguments)]
pub fn handle_migration_start<'proof>(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: impl Into<super::ProofSource<'proof>>,
    entry: &mut EntryControlState,
    migration: &mut MigrationState,
    ctx: &MigrationContext<'_>,
    req_val: &Value,
) -> Result<MigrationOutcome, MigrationError> {
    ensure_not_bootstrap(ctx)?;

    let req: LifecycleEnvelope<MigrationStartInput> = serde_json::from_value(req_val.clone())
        .map_err(|_| MigrationError::invalid_request("MIGRATION_START_SCHEMA_INVALID"))?;

    let (tenant_id, scope_resource_id) = validate_common_envelope(&req)?;
    if !is_valid_opaque_id(&req.input.migration_id) {
        return Err(MigrationError::invalid_request_field(
            "MIGRATION_ID_INVALID",
            "input.migration_id",
            "FORMAT",
        ));
    }

    authz::require_migration_capability(
        authority,
        migration,
        &tenant_id,
        ctx.subject_id,
        MigrationCapability::MigrationManage,
        ctx.now_secs,
    )?;

    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "scope_resource_id": scope_resource_id,
        "intent": req.input.intent.as_str(),
        "migration_id": req.input.migration_id,
        "preview_token": req.input.preview_token,
        "expected_version": req.expected_version,
    });
    let payload_sha256 = sha256_payload_hex(CMD_MIGRATION_START, &canonical_payload);
    if let Some(cached) = check_idempotency(
        migration,
        CMD_MIGRATION_START,
        ctx.subject_id,
        &req.idempotency_key,
        &payload_sha256,
    )? {
        return Ok(MigrationOutcome::read_only(wrap_ok(
            &req.request_id,
            cached,
            ctx.correlation_id,
        )));
    }

    let plan_snap = lookup_plan_checked(
        migration,
        &tenant_id,
        scope_resource_id.as_deref(),
        &req.input.migration_id,
        req.expected_version,
    )?;

    // Validate state transitions, grace precondition, and preview_token BEFORE consuming Step-Up.
    match req.input.intent {
        StartIntent::Activate => {
            if plan_snap.state != MigrationPlanState::Draft {
                return Err(MigrationError::invalid_state(
                    "MIGRATION_START_REQUIRES_DRAFT",
                ));
            }
            if ctx.now_secs >= plan_snap.deadline_at {
                return Err(MigrationError::invalid_state("MIGRATION_DEADLINE_REACHED"));
            }
            validate_preview_token_readonly(
                migration,
                &plan_snap,
                &req.input.preview_token,
                "ACTIVATE",
                ctx.now_secs,
            )?;
        }
        StartIntent::AuthorizeEnforcement => {
            if plan_snap.state != MigrationPlanState::Running {
                return Err(MigrationError::invalid_state(
                    "MIGRATION_ENFORCEMENT_REQUIRES_RUNNING",
                ));
            }
            if plan_snap.enforcement_authorized {
                return Err(MigrationError::invalid_state(
                    "MIGRATION_ENFORCEMENT_ALREADY_AUTHORIZED",
                ));
            }
            if ctx.now_secs >= plan_snap.deadline_at || ctx.now_secs < plan_snap.grace_until
                || plan_snap.last_committed_ordinal < 1
            {
                return Err(MigrationError::grace_not_complete(
                    "MIGRATION_GRACE_NOT_COMPLETE",
                ));
            }
            validate_preview_token_readonly(
                migration,
                &plan_snap,
                &req.input.preview_token,
                "AUTHORIZE_ENFORCEMENT",
                ctx.now_secs,
            )?;
        }
    }

    require_ft_window(migration, &plan_snap, ctx.now_secs)?;
    require_ft_candidates(migration, &plan_snap)?;
    let consumed_proof_id = require_and_consume_step_up(
        mgmt,
        step_up,
        req.security_references.as_ref(),
        ctx,
        &tenant_id,
        CMD_MIGRATION_START,
        &plan_snap.migration_id,
    )?;

    if let Some(preview) = migration.previews.get_mut(&req.input.preview_token) {
        preview.consumed = true;
    }

    let next_version = plan_snap.version.saturating_add(1);
    let (enforcement_authorized, enforcement_receipt_id, audit_outcome) = match req.input.intent {
        StartIntent::Activate => {
            if let Some(plan) = migration.plans.get_mut(&plan_snap.migration_id) {
                plan.state = MigrationPlanState::Running;
                plan.phase = Some(MigrationPhase::Grace);
                plan.version = next_version;
                plan.enforcement_authorized = false;
                plan.enforcement_receipt_id = None;
                plan.updated_at_secs = ctx.now_secs;
            }
            (false, None, "MIGRATION_ACTIVATED_OK")
        }
        StartIntent::AuthorizeEnforcement => {
            let receipt_id = fresh_id(migration, "enfrc");
            let op_id = fresh_id(migration, "op-mig-enf");
            if let Some(plan) = migration.plans.get_mut(&plan_snap.migration_id) {
                plan.state = MigrationPlanState::Running;
                plan.phase = Some(MigrationPhase::Enforcing);
                plan.version = next_version;
                plan.enforcement_authorized = true;
                plan.enforcement_receipt_id = Some(receipt_id.clone());
                plan.updated_at_secs = ctx.now_secs;
            }
            entry.operations.insert(
                op_id.clone(),
                EntryOperationRecord {
                    id: op_id,
                    version: 1,
                    created_at_secs: ctx.now_secs,
                    updated_at_secs: ctx.now_secs,
                    tenant_id: tenant_id.clone(),
                    resource_id: plan_snap.resource_id.clone(),
                    actor_id: ctx.subject_id.to_owned(),
                    intent_id: "AUTHORIZE_ENFORCEMENT".to_owned(),
                    command_id: CMD_MIGRATION_START.to_owned(),
                    decision_version: next_version,
                    binding_epoch: plan_snap.binding_epoch.max(1),
                    proof_id: Some(consumed_proof_id),
                    cause_root_id: Some(plan_snap.migration_id.clone()),
                    deadline_secs: Some(plan_snap.deadline_at),
                    reason_code: Some("ENFORCEMENT_AUTHORIZED".to_owned()),
                    state: EntryOperationState::Confirmed,
                    dispatched_at_secs: Some(ctx.now_secs),
                    observed_at_secs: ctx.now_secs,
                    telegram_observation: ObservationPresence::Unknown,
                    local_decision_ref: Some(receipt_id.clone()),
                    summary: format!(
                        "Authorized enforcement for migration {} (receipt {})",
                        plan_snap.migration_id, receipt_id
                    ),
                },
            );
            (true, Some(receipt_id), "MIGRATION_ENFORCEMENT_AUTHORIZED_OK")
        }
    };

    let _ = record_commit_receipt(
        migration,
        CMD_MIGRATION_START,
        ctx,
        &tenant_id,
        &plan_snap.migration_id,
        next_version,
    );
    push_audit_event(
        migration,
        ctx,
        CMD_MIGRATION_START,
        &tenant_id,
        &plan_snap.migration_id,
        audit_outcome,
    );

    // Exact Frozen D2 `CR-06.migration.start.v1.schema.json#/$defs/result`.
    let result = json!({
        "migration_id": plan_snap.migration_id,
        "version": next_version,
        "state": MigrationPlanState::Running.as_str(),
        "enforcement_authorized": enforcement_authorized,
        "enforcement_receipt_id": enforcement_receipt_id,
    });

    store_idempotency(
        migration,
        CMD_MIGRATION_START,
        ctx.subject_id,
        &req.idempotency_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(MigrationOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Handles `CR-06.migration.pause.v1` (`RUNNING -> PAUSED`, Step-Up, preserves cursor).
#[allow(clippy::too_many_arguments)]
pub fn handle_migration_pause<'proof>(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: impl Into<super::ProofSource<'proof>>,
    migration: &mut MigrationState,
    ctx: &MigrationContext<'_>,
    req_val: &Value,
) -> Result<MigrationOutcome, MigrationError> {
    ensure_not_bootstrap(ctx)?;

    let req: LifecycleEnvelope<MigrationPauseInput> = serde_json::from_value(req_val.clone())
        .map_err(|_| MigrationError::invalid_request("MIGRATION_PAUSE_SCHEMA_INVALID"))?;

    let (tenant_id, scope_resource_id) = validate_common_envelope(&req)?;
    if !is_valid_opaque_id(&req.input.migration_id) {
        return Err(MigrationError::invalid_request_field(
            "MIGRATION_ID_INVALID",
            "input.migration_id",
            "FORMAT",
        ));
    }

    authz::require_migration_capability(
        authority,
        migration,
        &tenant_id,
        ctx.subject_id,
        MigrationCapability::MigrationManage,
        ctx.now_secs,
    )?;

    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "scope_resource_id": scope_resource_id,
        "migration_id": req.input.migration_id,
        "expected_version": req.expected_version,
    });
    let payload_sha256 = sha256_payload_hex(CMD_MIGRATION_PAUSE, &canonical_payload);
    if let Some(cached) = check_idempotency(
        migration,
        CMD_MIGRATION_PAUSE,
        ctx.subject_id,
        &req.idempotency_key,
        &payload_sha256,
    )? {
        return Ok(MigrationOutcome::read_only(wrap_ok(
            &req.request_id,
            cached,
            ctx.correlation_id,
        )));
    }

    let plan_snap = lookup_plan_checked(
        migration,
        &tenant_id,
        scope_resource_id.as_deref(),
        &req.input.migration_id,
        req.expected_version,
    )?;

    if plan_snap.state != MigrationPlanState::Running {
        return Err(MigrationError::invalid_state(
            "MIGRATION_PAUSE_REQUIRES_RUNNING",
        ));
    }

    let _ = require_and_consume_step_up(
        mgmt,
        step_up,
        req.security_references.as_ref(),
        ctx,
        &tenant_id,
        CMD_MIGRATION_PAUSE,
        &plan_snap.migration_id,
    )?;

    let next_version = plan_snap.version.saturating_add(1);
    if let Some(plan) = migration.plans.get_mut(&plan_snap.migration_id) {
        // Keep the snapshot and cursor, revoke authority for future enforcement.
        plan.enforcement_authorized = false;
        plan.enforcement_receipt_id = None;
        if plan.phase == Some(MigrationPhase::Enforcing) {
            plan.phase = Some(MigrationPhase::ReadyForReview);
        }
        plan.state = MigrationPlanState::Paused;
        plan.version = next_version;
        plan.updated_at_secs = ctx.now_secs;
    }

    let _ = record_commit_receipt(
        migration,
        CMD_MIGRATION_PAUSE,
        ctx,
        &tenant_id,
        &plan_snap.migration_id,
        next_version,
    );
    push_audit_event(
        migration,
        ctx,
        CMD_MIGRATION_PAUSE,
        &tenant_id,
        &plan_snap.migration_id,
        "MIGRATION_PAUSED_OK",
    );

    // Exact Frozen D2 `CR-06.migration.pause.v1.schema.json#/$defs/result`.
    let result = json!({
        "migration_id": plan_snap.migration_id,
        "version": next_version,
        "state": MigrationPlanState::Paused.as_str(),
    });

    store_idempotency(
        migration,
        CMD_MIGRATION_PAUSE,
        ctx.subject_id,
        &req.idempotency_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(MigrationOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Handles `CR-06.migration.resume.v1` (`PAUSED -> RUNNING` via fresh `RESUME` preview + Step-Up).
#[allow(clippy::too_many_arguments)]
pub fn handle_migration_resume<'proof>(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: impl Into<super::ProofSource<'proof>>,
    migration: &mut MigrationState,
    ctx: &MigrationContext<'_>,
    req_val: &Value,
) -> Result<MigrationOutcome, MigrationError> {
    ensure_not_bootstrap(ctx)?;

    let req: LifecycleEnvelope<MigrationResumeInput> = serde_json::from_value(req_val.clone())
        .map_err(|_| MigrationError::invalid_request("MIGRATION_RESUME_SCHEMA_INVALID"))?;

    let (tenant_id, scope_resource_id) = validate_common_envelope(&req)?;
    if !is_valid_opaque_id(&req.input.migration_id) {
        return Err(MigrationError::invalid_request_field(
            "MIGRATION_ID_INVALID",
            "input.migration_id",
            "FORMAT",
        ));
    }

    authz::require_migration_capability(
        authority,
        migration,
        &tenant_id,
        ctx.subject_id,
        MigrationCapability::MigrationManage,
        ctx.now_secs,
    )?;

    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "scope_resource_id": scope_resource_id,
        "migration_id": req.input.migration_id,
        "preview_token": req.input.preview_token,
        "expected_version": req.expected_version,
    });
    let payload_sha256 = sha256_payload_hex(CMD_MIGRATION_RESUME, &canonical_payload);
    if let Some(cached) = check_idempotency(
        migration,
        CMD_MIGRATION_RESUME,
        ctx.subject_id,
        &req.idempotency_key,
        &payload_sha256,
    )? {
        return Ok(MigrationOutcome::read_only(wrap_ok(
            &req.request_id,
            cached,
            ctx.correlation_id,
        )));
    }

    let plan_snap = lookup_plan_checked(
        migration,
        &tenant_id,
        scope_resource_id.as_deref(),
        &req.input.migration_id,
        req.expected_version,
    )?;

    if plan_snap.state != MigrationPlanState::Paused {
        return Err(MigrationError::invalid_state(
            "MIGRATION_RESUME_REQUIRES_PAUSED",
        ));
    }

    if ctx.now_secs >= plan_snap.deadline_at {
        return Err(MigrationError::invalid_state("MIGRATION_DEADLINE_REACHED"));
    }
    validate_preview_token_readonly(
        migration,
        &plan_snap,
        &req.input.preview_token,
        "RESUME",
        ctx.now_secs,
    )?;

    require_ft_window(migration, &plan_snap, ctx.now_secs)?;
    require_ft_candidates(migration, &plan_snap)?;
    let _ = require_and_consume_step_up(
        mgmt,
        step_up,
        req.security_references.as_ref(),
        ctx,
        &tenant_id,
        CMD_MIGRATION_RESUME,
        &plan_snap.migration_id,
    )?;

    if let Some(preview) = migration.previews.get_mut(&req.input.preview_token) {
        preview.consumed = true;
    }

    let next_version = plan_snap.version.saturating_add(1);
    if let Some(plan) = migration.plans.get_mut(&plan_snap.migration_id) {
        // Never restore stale authority from a previously paused plan.
        plan.enforcement_authorized = false;
        plan.enforcement_receipt_id = None;
        if plan.phase == Some(MigrationPhase::Enforcing) {
            plan.phase = Some(MigrationPhase::ReadyForReview);
        }
        plan.state = MigrationPlanState::Running;
        plan.version = next_version;
        plan.updated_at_secs = ctx.now_secs;
    }

    let _ = record_commit_receipt(
        migration,
        CMD_MIGRATION_RESUME,
        ctx,
        &tenant_id,
        &plan_snap.migration_id,
        next_version,
    );
    push_audit_event(
        migration,
        ctx,
        CMD_MIGRATION_RESUME,
        &tenant_id,
        &plan_snap.migration_id,
        "MIGRATION_RESUMED_OK",
    );

    // Exact Frozen D2 `CR-06.migration.resume.v1.schema.json#/$defs/result`.
    let result = json!({
        "migration_id": plan_snap.migration_id,
        "version": next_version,
        "state": MigrationPlanState::Running.as_str(),
        "enforcement_authorized": false,
        "enforcement_receipt_id": null,
    });

    store_idempotency(
        migration,
        CMD_MIGRATION_RESUME,
        ctx.subject_id,
        &req.idempotency_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(MigrationOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Handles `CR-06.migration.cancel.v1` (`-> CANCELLED`, Step-Up).
#[allow(clippy::too_many_arguments)]
pub fn handle_migration_cancel<'proof>(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: impl Into<super::ProofSource<'proof>>,
    migration: &mut MigrationState,
    ctx: &MigrationContext<'_>,
    req_val: &Value,
) -> Result<MigrationOutcome, MigrationError> {
    ensure_not_bootstrap(ctx)?;

    let req: LifecycleEnvelope<MigrationTerminalInput> = serde_json::from_value(req_val.clone())
        .map_err(|_| MigrationError::invalid_request("MIGRATION_CANCEL_SCHEMA_INVALID"))?;

    let (tenant_id, scope_resource_id) = validate_common_envelope(&req)?;
    if !is_valid_opaque_id(&req.input.migration_id) {
        return Err(MigrationError::invalid_request_field(
            "MIGRATION_ID_INVALID",
            "input.migration_id",
            "FORMAT",
        ));
    }
    let clean_reason = validate_reason_code(&req.input.reason_code)?;

    authz::require_migration_capability(
        authority,
        migration,
        &tenant_id,
        ctx.subject_id,
        MigrationCapability::MigrationManage,
        ctx.now_secs,
    )?;

    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "scope_resource_id": scope_resource_id,
        "migration_id": req.input.migration_id,
        "reason_code": clean_reason,
        "expected_version": req.expected_version,
    });
    let payload_sha256 = sha256_payload_hex(CMD_MIGRATION_CANCEL, &canonical_payload);
    if let Some(cached) = check_idempotency(
        migration,
        CMD_MIGRATION_CANCEL,
        ctx.subject_id,
        &req.idempotency_key,
        &payload_sha256,
    )? {
        return Ok(MigrationOutcome::read_only(wrap_ok(
            &req.request_id,
            cached,
            ctx.correlation_id,
        )));
    }

    let plan_snap = lookup_plan_checked(
        migration,
        &tenant_id,
        scope_resource_id.as_deref(),
        &req.input.migration_id,
        req.expected_version,
    )?;

    if !matches!(
        plan_snap.state,
        MigrationPlanState::Draft | MigrationPlanState::Running | MigrationPlanState::Paused
    ) {
        return Err(MigrationError::invalid_state(
            "MIGRATION_CANCEL_INVALID_STATE",
        ));
    }

    let _ = require_and_consume_step_up(
        mgmt,
        step_up,
        req.security_references.as_ref(),
        ctx,
        &tenant_id,
        CMD_MIGRATION_CANCEL,
        &plan_snap.migration_id,
    )?;

    // Cancel strictly ONLY unprocessed `Pending` cohort items; NEVER touch `Confirmed` / `Unknown`!
    for cohort in migration.cohorts.values_mut() {
        if cohort.plan_id == plan_snap.migration_id
            && cohort.tenant_id == tenant_id
            && cohort.state == CohortItemState::Pending
        {
            cohort.state = CohortItemState::Cancelled;
            cohort.updated_at_secs = ctx.now_secs;
        }
    }

    let next_version = plan_snap.version.saturating_add(1);
    if let Some(plan) = migration.plans.get_mut(&plan_snap.migration_id) {
        plan.enforcement_authorized = false;
        plan.enforcement_receipt_id = None;
        if plan.phase == Some(MigrationPhase::Enforcing) {
            plan.phase = Some(MigrationPhase::ReadyForReview);
        }
        plan.state = MigrationPlanState::Cancelled;
        plan.version = next_version;
        plan.pending_count = 0;
        plan.finish_reason = Some(clean_reason);
        plan.updated_at_secs = ctx.now_secs;
    }

    let _ = record_commit_receipt(
        migration,
        CMD_MIGRATION_CANCEL,
        ctx,
        &tenant_id,
        &plan_snap.migration_id,
        next_version,
    );
    push_audit_event(
        migration,
        ctx,
        CMD_MIGRATION_CANCEL,
        &tenant_id,
        &plan_snap.migration_id,
        "MIGRATION_CANCELLED_OK",
    );

    // Exact Frozen D2 `CR-06.migration.cancel.v1.schema.json#/$defs/result`.
    let result = json!({
        "migration_id": plan_snap.migration_id,
        "version": next_version,
        "state": MigrationPlanState::Cancelled.as_str(),
    });

    store_idempotency(
        migration,
        CMD_MIGRATION_CANCEL,
        ctx.subject_id,
        &req.idempotency_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(MigrationOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Handles `CR-06.migration.finish.v1` (`-> COMPLETED`, Step-Up; NEVER hides `UNKNOWN` operations).
#[allow(clippy::too_many_arguments)]
pub fn handle_migration_finish<'proof>(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: impl Into<super::ProofSource<'proof>>,
    entry: &EntryControlState,
    migration: &mut MigrationState,
    ctx: &MigrationContext<'_>,
    req_val: &Value,
) -> Result<MigrationOutcome, MigrationError> {
    ensure_not_bootstrap(ctx)?;

    let req: LifecycleEnvelope<MigrationTerminalInput> = serde_json::from_value(req_val.clone())
        .map_err(|_| MigrationError::invalid_request("MIGRATION_FINISH_SCHEMA_INVALID"))?;

    let (tenant_id, scope_resource_id) = validate_common_envelope(&req)?;
    if !is_valid_opaque_id(&req.input.migration_id) {
        return Err(MigrationError::invalid_request_field(
            "MIGRATION_ID_INVALID",
            "input.migration_id",
            "FORMAT",
        ));
    }
    let clean_reason = validate_reason_code(&req.input.reason_code)?;

    authz::require_migration_capability(
        authority,
        migration,
        &tenant_id,
        ctx.subject_id,
        MigrationCapability::MigrationManage,
        ctx.now_secs,
    )?;

    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "scope_resource_id": scope_resource_id,
        "migration_id": req.input.migration_id,
        "reason_code": clean_reason,
        "expected_version": req.expected_version,
    });
    let payload_sha256 = sha256_payload_hex(CMD_MIGRATION_FINISH, &canonical_payload);
    if let Some(cached) = check_idempotency(
        migration,
        CMD_MIGRATION_FINISH,
        ctx.subject_id,
        &req.idempotency_key,
        &payload_sha256,
    )? {
        return Ok(MigrationOutcome::read_only(wrap_ok(
            &req.request_id,
            cached,
            ctx.correlation_id,
        )));
    }

    let plan_snap = lookup_plan_checked(
        migration,
        &tenant_id,
        scope_resource_id.as_deref(),
        &req.input.migration_id,
        req.expected_version,
    )?;

    if !matches!(
        plan_snap.state,
        MigrationPlanState::Running | MigrationPlanState::Paused
    ) {
        return Err(MigrationError::invalid_state(
            "MIGRATION_FINISH_INVALID_STATE",
        ));
    }

    if tenant_id.starts_with("ft-project-")
        && !super::reader::finish_reconciled(migration, entry, &plan_snap)
    {
        return Err(MigrationError::invalid_state("FT_MIGRATION_RECEIPTS_REQUIRED"));
    }
    let snapshot = migration.cohorts_for_plan(&plan_snap.migration_id);
    if plan_snap.pending_count != 0 || plan_snap.last_committed_ordinal != plan_snap.known_count
        || snapshot.len() as u64 != plan_snap.known_count
        || snapshot.iter().any(|c| c.tenant_id != tenant_id
            || matches!(c.state, CohortItemState::Pending | CohortItemState::Queued))
    {
        return Err(MigrationError::invalid_state("MIGRATION_WORK_REMAINING"));
    }

    let _ = require_and_consume_step_up(
        mgmt,
        step_up,
        req.security_references.as_ref(),
        ctx,
        &tenant_id,
        CMD_MIGRATION_FINISH,
        &plan_snap.migration_id,
    )?;

    // CRITICAL INVARIANT: `finish` NEVER modifies, masks, or hides any individual cohort item
    // or `UNKNOWN` operation (`cohort.state == Unknown` and `external_observation == "UNKNOWN"`
    // remain permanently preserved for honest audit & reconciliation).
    let next_version = plan_snap.version.saturating_add(1);
    if let Some(plan) = migration.plans.get_mut(&plan_snap.migration_id) {
        plan.state = MigrationPlanState::Completed;
        plan.version = next_version;
        plan.finish_reason = Some(clean_reason);
        plan.updated_at_secs = ctx.now_secs;
    }

    let _ = record_commit_receipt(
        migration,
        CMD_MIGRATION_FINISH,
        ctx,
        &tenant_id,
        &plan_snap.migration_id,
        next_version,
    );
    push_audit_event(
        migration,
        ctx,
        CMD_MIGRATION_FINISH,
        &tenant_id,
        &plan_snap.migration_id,
        "MIGRATION_COMPLETED_OK",
    );

    // Exact Frozen D2 `CR-06.migration.finish.v1.schema.json#/$defs/result`.
    let result = json!({
        "migration_id": plan_snap.migration_id,
        "version": next_version,
        "state": MigrationPlanState::Completed.as_str(),
    });

    store_idempotency(
        migration,
        CMD_MIGRATION_FINISH,
        ctx.subject_id,
        &req.idempotency_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(MigrationOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// Unit Tests (`FC-ENTRY-MIGRATION` Lifecycle)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mfa::step_up::StepUpState;
    use crate::core_ops::{
        entry::model::RESOURCE_ALPHA_PRIMARY,
        management_ops::StepUpProofRecord,
        migration::model::{
            DEV32_SEED_TS_SECS, MIGRATION_PREVIEW_TTL_SECS, MigrationCohortRecord,
            MigrationPreviewRecord, SUBJECT_MIG_1, SUBJECT_MIG_2, SUBJECT_MIG_3,
            seed_dev32_fixtures,
        },
    };

    const TEST_SESSION_ID: &str = "sess-s5-dev32";
    const TEST_PLAN_ID: &str = "mig-plan-alpha-1";
    const TEST_DIGEST: &str = "digest-alpha-v1";

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> MigrationContext<'static> {
        MigrationContext {
            subject_id,
            session_id: TEST_SESSION_ID,
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 900,
            audience_bot_id: "bot-dev25-alpha",
            locale: "ru",
            correlation_id: "corr-s5-dev32",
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
        target_id: &str,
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
                intent_target_id: Some(target_id.to_owned()),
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

    fn seed_preview(
        migration: &mut MigrationState,
        token: &str,
        purpose: &str,
        plan_version: u64,
        now_secs: i64,
        valid_until_secs: i64,
    ) {
        migration.previews.insert(
            token.to_owned(),
            MigrationPreviewRecord {
                preview_token: token.to_owned(),
                purpose: purpose.to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                migration_id: Some(TEST_PLAN_ID.to_owned()),
                plan_version: Some(plan_version),
                subject_selectors: vec![SUBJECT_MIG_1.to_owned(), SUBJECT_MIG_2.to_owned()],
                eligible_subject_ids: vec![SUBJECT_MIG_1.to_owned(), SUBJECT_MIG_2.to_owned()],
                eligible_count: 2,
                excluded_count: 1,
                unverified_count: 1,
                unknown_count: Some(1),
                coverage_state: "PARTIAL".to_owned(),
                binding_epoch: 1,
                entry_policy_revision: 1,
                eligibility_watermark: TEST_DIGEST.to_owned(),
                preview_digest: TEST_DIGEST.to_owned(),
                notice_at_secs: Some(now_secs + 60),
                deadline_at_secs: Some(now_secs + 3600),
                created_by: "subj-dev25-owner".to_owned(),
                created_at_secs: now_secs,
                valid_until_secs,
                consumed: false,
            },
        );
    }

    fn seeded_fixture(
        now_secs: i64,
    ) -> (
        AuthorityState,
        ManagementOpsState,
        StepUpState,
        EntryControlState,
        MigrationState,
    ) {
        let authority = AuthorityState::default();
        let mgmt = ManagementOpsState::default();
        let step_up = StepUpState::default();
        let entry = EntryControlState::default();
        let mut migration = MigrationState::default();
        seed_dev32_fixtures(&mut migration, now_secs);

        migration.plans.insert(
            TEST_PLAN_ID.to_owned(),
            MigrationPlanRecord {
                migration_id: TEST_PLAN_ID.to_owned(),
                version: 1,
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                entry_policy_id: "pol-alpha-1".to_owned(),
                entry_policy_revision: 1,
                binding_epoch: 1,
                cohort_snapshot_id: "snap-alpha-1".to_owned(),
                coverage_kind: "OBSERVED_PARTIAL".to_owned(),
                coverage_state: "PARTIAL".to_owned(),
                known_count: 3,
                unknown_count: Some(1),
                notice_at: now_secs + 60,
                grace_until: now_secs + 1800,
                deadline_at: now_secs + 3600,
                observed_as_of: now_secs,
                completed_count: 0,
                pending_count: 3,
                failed_count: 0,
                last_committed_ordinal: 0,
                progress_watermark: "0".to_owned(),
                state: MigrationPlanState::Draft,
                phase: None,
                enforcement_authorized: false,
                enforcement_receipt_id: None,
                instruction_ru: "Подтвердите участие".to_owned(),
                instruction_en: "Complete migration onboarding".to_owned(),
                preview_digest: TEST_DIGEST.to_owned(),
                created_at_secs: now_secs,
                updated_at_secs: now_secs,
                finish_reason: None,
            },
        );

        for (ord, (cid, subj)) in [
            ("coh-1", SUBJECT_MIG_1),
            ("coh-2", SUBJECT_MIG_2),
            ("coh-3", SUBJECT_MIG_3),
        ]
        .iter()
        .enumerate()
        {
            migration.cohorts.insert(
                (*cid).to_owned(),
                MigrationCohortRecord {
                    cohort_id: (*cid).to_owned(),
                    plan_id: TEST_PLAN_ID.to_owned(),
                    tenant_id: "proj-alpha".to_owned(),
                    subject_id: (*subj).to_owned(),
                    source_observation_id: format!("obs-{ord}"),
                    snapshot_ordinal: (ord as u64) + 1,
                    state: CohortItemState::Pending,
                    operation_id: None,
                    external_observation: "UNKNOWN".to_owned(),
                    last_error: None,
                    updated_at_secs: now_secs,
                },
            );
        }

        (authority, mgmt, step_up, entry, migration)
    }

    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    #[test]
    fn ft_public_finish_requires_distinct_receipts_and_bound_device() {
        use crate::core_ops::{
            entry::{self, EntryContext},
            ft_connection::tests::exercise_leaf_proof,
            migration::{dispatch_with_device, model::MigrationCheckpointRecord},
        };
        use crate::mfa::{MfaState, step_up::{ActorBinding, EpochBinding, IntentBinding, IntentScope}};
        let now = DEV32_SEED_TS_SECS + 200;
        let ctx = make_ctx("subj-dev25-owner", now);
        let tenant = "ft-project-finish";
        let mut state = MfaState::default();
        state.migration = seeded_fixture(now).4;
        state.migration.grant_capabilities(tenant, ctx.subject_id, &[
            MigrationCapability::MigrationRead, MigrationCapability::MigrationManage,
        ]);
        let plan = state.migration.plans.get_mut(TEST_PLAN_ID).unwrap();
        plan.tenant_id = tenant.into();
        plan.state = MigrationPlanState::Running;
        plan.version = 3;
        plan.last_committed_ordinal = 3;
        plan.pending_count = 0;
        plan.completed_count = 3;
        let mut request = json!({
            "request_id":"finish-request", "scope":{"kind":"TENANT","tenant_id":tenant},
            "expected_version":3, "idempotency_key":"finish-once",
            "input":{"migration_id":TEST_PLAN_ID,"reason_code":"COHORT_REVIEW_COMPLETE"}
        });
        let actor = ActorBinding {
            subject_id: ctx.subject_id.into(), session_id: ctx.session_id.into(),
            audience: ctx.audience_bot_id.into(), scope: IntentScope::Tenant { tenant_id: tenant.into() },
            epochs: EpochBinding { identity: "1".parse().unwrap(), session: "1".parse().unwrap(),
                membership: Some("1".parse().unwrap()), binding: None },
        };
        // This signer exercises real challenge/prove/take and returns a spent
        // reference. It cannot stand in for Migration::bind or authorize finish.
        let intent = |version: &str| IntentBinding::new(actor.clone(), CMD_MIGRATION_FINISH,
            &plan.resource_id, version.parse().unwrap(), &serde_json::to_vec(&request).unwrap()).unwrap();
        let proof = exercise_leaf_proof(&mut state.ft_projects.connection, tenant,
            &intent("3"), &intent("4"), &request, now);
        request["security_references"] = json!({"proof_id": proof});
        let entry_ctx = EntryContext {
            subject_id: ctx.subject_id, session_id: ctx.session_id, session_purpose: ctx.session_purpose,
            session_expires_at_secs: ctx.session_expires_at_secs, audience_bot_id: ctx.audience_bot_id,
            locale: ctx.locale, correlation_id: ctx.correlation_id, now_secs: now,
            idempotency_key: None, expected_version: None, security_references: None,
        };
        let command = "CR-06.migration.notice";
        for row in state.migration.cohorts.values_mut().filter(|r| r.plan_id == TEST_PLAN_ID) {
            let id = format!("notice-{}", row.snapshot_ordinal);
            row.tenant_id = tenant.into();
            row.operation_id = Some(id.clone());
            row.state = CohortItemState::Confirmed;
            row.external_observation = "PRESENT".into();
            state.entry.operations.insert(id.clone(), EntryOperationRecord {
                id: id.clone(), tenant_id: tenant.into(), resource_id: plan.resource_id.clone(),
                binding_epoch: plan.binding_epoch, intent_id: TEST_PLAN_ID.into(),
                cause_root_id: Some(row.cohort_id.clone()), command_id: command.into(),
                version: 1, decision_version: 3, observed_at_secs: now,
                state: EntryOperationState::Confirmed, telegram_observation: ObservationPresence::Present,
                ..Default::default()
            });
            if row.snapshot_ordinal < 3 {
                entry::record_commit_receipt(&mut state.entry, command, &entry_ctx, tenant, &id, 1);
            }
        }
        let commit_id = record_commit_receipt(&mut state.migration, "CR-06.migration.step.v1",
            &ctx, tenant, TEST_PLAN_ID, 3);
        state.migration.checkpoints.insert("cp".into(), MigrationCheckpointRecord {
            checkpoint_id: "cp".into(), tenant_id: tenant.into(), plan_id: TEST_PLAN_ID.into(),
            version: 3, last_committed_ordinal: 3, completed_count: 3, commit_id: commit_id.clone(),
            created_at_secs: now, ..Default::default()
        });
        let reject = |state: &mut MfaState, reason: &str| {
            let before = state.migration.clone();
            let connection = serde_json::to_value(&state.ft_projects.connection).unwrap();
            let err = dispatch_with_device(CMD_MIGRATION_FINISH, state, &ctx, &request, None).unwrap_err();
            assert_eq!(err.detail_code, reason);
            assert_eq!(state.migration, before);
            assert_eq!(serde_json::to_value(&state.ft_projects.connection).unwrap(), connection);
        };
        reject(&mut state, "FT_MIGRATION_RECEIPTS_REQUIRED");
        let separate = entry::record_commit_receipt(&mut state.entry, command, &entry_ctx,
            tenant, "notice-3", 1);
        state.entry.commit_receipts.last_mut().unwrap().receipt_id = commit_id;
        reject(&mut state, "FT_MIGRATION_RECEIPTS_REQUIRED");
        state.entry.commit_receipts.last_mut().unwrap().receipt_id = separate;
        reject(&mut state, "FT_MIGRATION_PROOF_REQUIRED");
    }

    #[test]
    fn ft_migration_window_and_exclusive_resource() {
        use MigrationPlanState::*;
        let mut state = MigrationState::default();
        let mut plan = MigrationPlanRecord {
            tenant_id: "ft-project-test".into(),
            resource_id: "group".into(),
            migration_id: "plan".into(),
            notice_at: 100,
            grace_until: 1_209_700,
            deadline_at: 1_209_701,
            ..Default::default()
        };
        for phase in [Draft, Paused, Running] {
            plan.state = phase;
            state.plans.insert(plan.migration_id.clone(), plan.clone());
            let now = if phase == Draft { plan.notice_at } else { plan.grace_until };
            assert!(require_ft_window(&state, &plan, now).is_ok());
            assert!(require_ft_window(&state, &plan, plan.deadline_at).is_err());
            let mut invalid = plan.clone();
            invalid.deadline_at = plan.grace_until;
            assert!(require_ft_window(&state, &invalid, plan.notice_at).is_err());
            invalid.grace_until -= 1;
            assert!(require_ft_window(&state, &invalid, plan.notice_at).is_err());
            if phase == Draft {
                assert!(require_ft_window(&state, &plan, plan.notice_at + 1).is_err());
            }
            let mut other = plan.clone();
            other.migration_id = "other".into();
            for status in [Running, Paused, Draft, Completed, Cancelled, Expired] {
                other.state = status;
                state.plans.insert(other.migration_id.clone(), other.clone());
                assert_eq!(require_ft_window(&state, &plan, now).is_err(), matches!(status, Running | Paused));
            }
            other.state = Running;
            other.resource_id = "another".into();
            state.plans.insert(other.migration_id.clone(), other);
            assert!(require_ft_window(&state, &plan, now).is_ok());
        }
    }

    #[test]
    fn ft_migration_requires_current_observation_for_each_subject() {
        use crate::core_ops::migration::model::{CandidateVerification, MigrationCandidateRecord};
        let mut state = MigrationState::default();
        let mut plan = MigrationPlanRecord {
            tenant_id: "ft-project-test".into(), community_id: "community".into(),
            resource_id: "group".into(), migration_id: "plan".into(), known_count: 2,
            ..Default::default()
        };
        for id in ["a", "b"] {
            state.cohorts.insert(id.into(), MigrationCohortRecord {
                cohort_id: id.into(), plan_id: plan.migration_id.clone(),
                tenant_id: plan.tenant_id.clone(), subject_id: id.into(),
                source_observation_id: format!("obs-{id}"), ..Default::default()
            });
            state.candidates.insert(id.into(), MigrationCandidateRecord {
                candidate_id: id.into(), tenant_id: plan.tenant_id.clone(),
                community_id: plan.community_id.clone(), resource_id: plan.resource_id.clone(),
                subject_id: id.into(), source_observation_id: format!("obs-{id}"),
                verification: CandidateVerification::VerifiedEligible, ..Default::default()
            });
        }
        assert!(require_ft_candidates(&state, &plan).is_ok());
        let original = state.candidates.remove("b").unwrap();
        assert!(require_ft_candidates(&state, &plan).is_err());
        for changed in [
            MigrationCandidateRecord { tenant_id: "other".into(), ..original.clone() },
            MigrationCandidateRecord { community_id: "other".into(), ..original.clone() },
            MigrationCandidateRecord { resource_id: "other".into(), ..original.clone() },
            MigrationCandidateRecord { subject_id: "a".into(), ..original.clone() },
            MigrationCandidateRecord { source_observation_id: "new".into(), ..original.clone() },
            MigrationCandidateRecord { verification: CandidateVerification::UnverifiedUnknown, ..original.clone() },
            MigrationCandidateRecord { verification: CandidateVerification::ExcludedOrExempt, ..original },
        ] {
            state.candidates.insert("b".into(), changed);
            assert!(require_ft_candidates(&state, &plan).is_err());
        }
        plan.tenant_id = "proj-alpha".into();
        assert!(require_ft_candidates(&state, &plan).is_ok());
    }

    #[test]
    fn ft18_checkpoint_survives_reload_and_resume_without_replaying_unknown() {
        use crate::core_ops::migration::{executor::handle_migration_step, reader::handle_migration_read};
        let now = DEV32_SEED_TS_SECS + 100;
        let (auth, mut mgmt, mut proofs, mut entry, mut state) = seeded_fixture(now);
        let owner = "subj-dev25-owner";
        let ctx = make_ctx(owner, now);
        let plan = state.plans.get_mut(TEST_PLAN_ID).unwrap();
        plan.preview_digest = "a".repeat(64);
        plan.progress_watermark = "1".into();
        let request = |key: &str, version: u64, input: Value| json!({
            "request_id":format!("req-{key}"),"scope":{"kind":"TENANT","tenant_id":"proj-alpha"},
            "input":input,"expected_version":version,"idempotency_key":key,
            "security_references":{"proof_id":key}
        });
        let preview = |state: &mut MigrationState, entry: &EntryControlState, ctx: &MigrationContext<'_>, intent: &str| {
            handle_migration_read(&auth, entry, state, ctx, &json!({
                "request_id":"read-preview","scope":{"kind":"TENANT","tenant_id":"proj-alpha"},
                "input":{"migration_id":TEST_PLAN_ID,"preview_for":intent}
            })).unwrap().envelope["result"].clone()
        };
        let start = preview(&mut state, &entry, &ctx, "ACTIVATE");
        seed_step_up_proof(&mut mgmt, "start", owner, CMD_MIGRATION_START, TEST_PLAN_ID, now);
        handle_migration_start(&auth, &mut mgmt, &mut proofs, &mut entry, &mut state, &ctx,
            &request("start", 1, json!({"migration_id":TEST_PLAN_ID,"intent":"ACTIVATE",
                "preview_token":start["preview"]["preview_token"]}))).unwrap();
        let now = now + 61;
        let ctx = make_ctx(owner, now);
        let step = |version: u64| json!({
            "request_id":format!("batch-{version}"),"scope":{"kind":"TENANT","tenant_id":"proj-alpha"},
            "input":{"migration_id":TEST_PLAN_ID,"batch_size":1},
            "expected_version":version,"idempotency_key":format!("step-{version}")
        });
        handle_migration_step(&auth, &mut entry, &mut state, &ctx, &step(2)).unwrap();
        let first = state.cohorts["coh-1"].clone();
        assert_eq!(first.state, CohortItemState::Unknown);
        assert!(first.operation_id.is_some());
        seed_step_up_proof(&mut mgmt, "pause", owner, CMD_MIGRATION_PAUSE, TEST_PLAN_ID, now);
        handle_migration_pause(&auth, &mut mgmt, &mut proofs, &mut state, &ctx,
            &request("pause", 3, json!({"migration_id":TEST_PLAN_ID}))).unwrap();
        let bytes = serde_json::to_vec(&(state, entry)).unwrap();
        let (mut state, mut entry): (MigrationState, EntryControlState) = serde_json::from_slice(&bytes).unwrap();
        assert!(state.checkpoints.values().any(|c| c.plan_id == TEST_PLAN_ID
            && c.last_committed_ordinal == 1 && c.pending_count == 2 && c.version == 3));
        assert!(handle_migration_step(&auth, &mut entry, &mut state, &ctx, &step(4)).is_err());
        let paused = preview(&mut state, &entry, &ctx, "RESUME");
        assert_eq!(paused["last_committed_ordinal"], 1);
        assert_eq!(paused["progress_watermark"], 2);
        seed_step_up_proof(&mut mgmt, "resume", owner, CMD_MIGRATION_RESUME, TEST_PLAN_ID, now);
        handle_migration_resume(&auth, &mut mgmt, &mut proofs, &mut state, &ctx,
            &request("resume", 4, json!({"migration_id":TEST_PLAN_ID,
                "preview_token":paused["preview"]["preview_token"]}))).unwrap();
        let batch = handle_migration_step(&auth, &mut entry, &mut state, &ctx, &step(5)).unwrap();
        assert_eq!(batch.envelope["result"]["processed_cohort_ids"], json!(["coh-2"]));
        assert_eq!(entry.operations.len(), 2);
        assert_eq!(state.cohorts["coh-1"], first);
        let early = handle_migration_finish(&auth, &mut mgmt, &mut proofs, &entry, &mut state, &ctx,
            &request("finish", 6, json!({"migration_id":TEST_PLAN_ID,"reason_code":"COHORT_REVIEW_COMPLETE"})))
            .expect_err("one pending row must block finish");
        assert_eq!(early.detail_code, "MIGRATION_WORK_REMAINING");
        seed_step_up_proof(&mut mgmt, "cancel", owner, CMD_MIGRATION_CANCEL, TEST_PLAN_ID, now);
        handle_migration_cancel(&auth, &mut mgmt, &mut proofs, &mut state, &ctx,
            &request("cancel", 6, json!({"migration_id":TEST_PLAN_ID,"reason_code":"OPERATOR_ABORT"}))).unwrap();
        assert_eq!(state.cohorts["coh-3"].state, CohortItemState::Cancelled);
        assert_eq!(state.cohorts["coh-1"], first);
        assert_eq!(state.plans[TEST_PLAN_ID].last_committed_ordinal, 2);
        assert!(handle_migration_step(&auth, &mut entry, &mut state, &ctx, &step(7)).is_err());
    }

    #[test]
    fn full_lifecycle_activate_pause_resume_enforce_and_finish_preserves_unknown_operations() {
        let t0 = DEV32_SEED_TS_SECS + 100;
        let (authority, mut mgmt, mut step_up, mut entry, mut migration) = seeded_fixture(t0);
        let ctx = make_ctx("subj-dev25-owner", t0);

        // 1. ACTIVATE (Draft v1 -> Running v2, Grace, enforcement_authorized=false)
        seed_preview(
            &mut migration,
            "prev-act-1",
            "ACTIVATE",
            1,
            t0,
            t0 + MIGRATION_PREVIEW_TTL_SECS,
        );
        seed_step_up_proof(
            &mut mgmt,
            "proof-act-1",
            "subj-dev25-owner",
            CMD_MIGRATION_START,
            TEST_PLAN_ID,
            t0,
        );
        let act = handle_migration_start(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut entry,
            &mut migration,
            &ctx,
            &json!({
                "request_id": "req-act-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "intent": "ACTIVATE",
                    "migration_id": TEST_PLAN_ID,
                    "preview_token": "prev-act-1",
                },
                "idempotency_key": "idem-act-1",
                "expected_version": 1,
                "security_references": { "proof_id": "proof-act-1" },
            }),
        )
        .expect("ACTIVATE must succeed");
        assert!(act.mutated);
        assert_eq!(act.envelope["result"]["version"], 2);
        assert_eq!(act.envelope["result"]["state"], "RUNNING");
        assert_eq!(act.envelope["result"]["enforcement_authorized"], false);
        assert!(act.envelope["result"]["enforcement_receipt_id"].is_null());
        assert!(migration.previews["prev-act-1"].consumed);

        // Simulate executor stepping ordinal 1 (Confirmed) and ordinal 2 (UNKNOWN)
        {
            let c1 = migration.cohorts.get_mut("coh-1").unwrap();
            c1.state = CohortItemState::Confirmed;
            c1.operation_id = Some("op-coh-1".to_owned());
            c1.external_observation = "PRESENT".to_owned();

            let c2 = migration.cohorts.get_mut("coh-2").unwrap();
            c2.state = CohortItemState::Unknown;
            c2.operation_id = Some("op-coh-2-unknown".to_owned());
            c2.external_observation = "UNKNOWN".to_owned();

            let p = migration.plans.get_mut(TEST_PLAN_ID).unwrap();
            p.last_committed_ordinal = 2;
            p.completed_count = 1;
            p.pending_count = 1;
        }

        // 2. PAUSE (Running v2 -> Paused v3, cursor preserved)
        seed_step_up_proof(
            &mut mgmt,
            "proof-pause-1",
            "subj-dev25-owner",
            CMD_MIGRATION_PAUSE,
            TEST_PLAN_ID,
            t0,
        );
        let paused = handle_migration_pause(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut migration,
            &ctx,
            &json!({
                "request_id": "req-pause-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "migration_id": TEST_PLAN_ID },
                "idempotency_key": "idem-pause-1",
                "expected_version": 2,
                "security_references": { "proof_id": "proof-pause-1" },
            }),
        )
        .expect("PAUSE must succeed");
        assert_eq!(paused.envelope["result"]["version"], 3);
        assert_eq!(paused.envelope["result"]["state"], "PAUSED");
        assert_eq!(migration.plans[TEST_PLAN_ID].last_committed_ordinal, 2);

        // Double PAUSE -> 409 INVALID_STATE
        seed_step_up_proof(
            &mut mgmt,
            "proof-pause-2",
            "subj-dev25-owner",
            CMD_MIGRATION_PAUSE,
            TEST_PLAN_ID,
            t0,
        );
        let double_pause = handle_migration_pause(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut migration,
            &ctx,
            &json!({
                "request_id": "req-pause-2",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "migration_id": TEST_PLAN_ID },
                "idempotency_key": "idem-pause-2",
                "expected_version": 3,
                "security_references": { "proof_id": "proof-pause-2" },
            }),
        )
        .expect_err("double pause must fail with 409 INVALID_STATE");
        assert_eq!(double_pause.status, 409);
        assert_eq!(double_pause.code, "INVALID_STATE");
        // Proof was NOT burned because state check ran first!
        assert_eq!(mgmt.proofs["proof-pause-2"].state, "ACTIVE");

        // 3. RESUME (Paused v3 -> Running v4 with fresh RESUME preview, cursor preserved)
        seed_preview(
            &mut migration,
            "prev-res-1",
            "RESUME",
            3,
            t0,
            t0 + MIGRATION_PREVIEW_TTL_SECS,
        );
        seed_step_up_proof(
            &mut mgmt,
            "proof-res-1",
            "subj-dev25-owner",
            CMD_MIGRATION_RESUME,
            TEST_PLAN_ID,
            t0,
        );
        let resumed = handle_migration_resume(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut migration,
            &ctx,
            &json!({
                "request_id": "req-res-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "migration_id": TEST_PLAN_ID,
                    "preview_token": "prev-res-1",
                },
                "idempotency_key": "idem-res-1",
                "expected_version": 3,
                "security_references": { "proof_id": "proof-res-1" },
            }),
        )
        .expect("RESUME must succeed");
        assert_eq!(resumed.envelope["result"]["version"], 4);
        assert_eq!(resumed.envelope["result"]["state"], "RUNNING");
        assert_eq!(migration.plans[TEST_PLAN_ID].last_committed_ordinal, 2);
        assert_eq!(
            migration.cohorts["coh-2"].operation_id.as_deref(),
            Some("op-coh-2-unknown")
        );

        migration.plans.get_mut(TEST_PLAN_ID).unwrap().grace_until = t0;
        // 4. AUTHORIZE_ENFORCEMENT (Running v4 -> Running v5, Enforcing, receipt + entry op)
        seed_preview(
            &mut migration,
            "prev-enf-1",
            "AUTHORIZE_ENFORCEMENT",
            4,
            t0,
            t0 + MIGRATION_PREVIEW_TTL_SECS,
        );
        seed_step_up_proof(
            &mut mgmt,
            "proof-enf-1",
            "subj-dev25-owner",
            CMD_MIGRATION_START,
            TEST_PLAN_ID,
            t0,
        );
        let enf = handle_migration_start(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut entry,
            &mut migration,
            &ctx,
            &json!({
                "request_id": "req-enf-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "intent": "AUTHORIZE_ENFORCEMENT",
                    "migration_id": TEST_PLAN_ID,
                    "preview_token": "prev-enf-1",
                },
                "idempotency_key": "idem-enf-1",
                "expected_version": 4,
                "security_references": { "proof_id": "proof-enf-1" },
            }),
        )
        .expect("AUTHORIZE_ENFORCEMENT must succeed after grace progress");
        assert_eq!(enf.envelope["result"]["version"], 5);
        assert_eq!(enf.envelope["result"]["state"], "RUNNING");
        assert_eq!(enf.envelope["result"]["enforcement_authorized"], true);
        let receipt_id = enf.envelope["result"]["enforcement_receipt_id"]
            .as_str()
            .expect("enforcement_receipt_id");
        assert!(receipt_id.starts_with("enfrc-"));
        assert_eq!(migration.plans[TEST_PLAN_ID].phase, Some(MigrationPhase::Enforcing));
        assert!(
            entry
                .operations
                .values()
                .any(|op| op.intent_id == "AUTHORIZE_ENFORCEMENT"
                    && op.local_decision_ref.as_deref() == Some(receipt_id))
        );

        migration.cohorts.get_mut("coh-3").unwrap().state = CohortItemState::Skipped;
        let plan = migration.plans.get_mut(TEST_PLAN_ID).unwrap();
        plan.last_committed_ordinal = 3;
        plan.pending_count = 0;
        // 5. FINISH (Running v5 -> Completed v6; MUST preserve UNKNOWN cohort untouched!)
        seed_step_up_proof(
            &mut mgmt,
            "proof-fin-1",
            "subj-dev25-owner",
            CMD_MIGRATION_FINISH,
            TEST_PLAN_ID,
            t0,
        );
        let fin = handle_migration_finish(
            &authority,
            &mut mgmt,
            &mut step_up,
            &entry,
            &mut migration,
            &ctx,
            &json!({
                "request_id": "req-fin-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "migration_id": TEST_PLAN_ID,
                    "reason_code": "COHORT_REVIEW_COMPLETE",
                },
                "idempotency_key": "idem-fin-1",
                "expected_version": 5,
                "security_references": { "proof_id": "proof-fin-1" },
            }),
        )
        .expect("FINISH must succeed");
        assert_eq!(fin.envelope["result"]["version"], 6);
        assert_eq!(fin.envelope["result"]["state"], "COMPLETED");
        assert_eq!(
            migration.plans[TEST_PLAN_ID].finish_reason.as_deref(),
            Some("COHORT_REVIEW_COMPLETE")
        );

        // CRITICAL INVARIANT: UNKNOWN cohort item and external_observation are strictly unmasked!
        let unk = &migration.cohorts["coh-2"];
        assert_eq!(unk.state, CohortItemState::Unknown);
        assert_eq!(unk.external_observation, "UNKNOWN");
        assert_eq!(unk.operation_id.as_deref(), Some("op-coh-2-unknown"));
    }

    #[test]
    fn authorize_enforcement_before_grace_progress_returns_409_grace_not_complete() {
        let t0 = DEV32_SEED_TS_SECS + 200;
        let (authority, mut mgmt, mut step_up, mut entry, mut migration) = seeded_fixture(t0);
        let ctx = make_ctx("subj-dev25-owner", t0);

        // Put plan in Running v2 with last_committed_ordinal == 0
        {
            let p = migration.plans.get_mut(TEST_PLAN_ID).unwrap();
            p.state = MigrationPlanState::Running;
            p.phase = Some(MigrationPhase::Grace);
            p.version = 2;
            p.last_committed_ordinal = 0;
        }
        seed_preview(
            &mut migration,
            "prev-enf-early",
            "AUTHORIZE_ENFORCEMENT",
            2,
            t0,
            t0 + MIGRATION_PREVIEW_TTL_SECS,
        );
        seed_step_up_proof(
            &mut mgmt,
            "proof-enf-early",
            "subj-dev25-owner",
            CMD_MIGRATION_START,
            TEST_PLAN_ID,
            t0,
        );

        let err = handle_migration_start(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut entry,
            &mut migration,
            &ctx,
            &json!({
                "request_id": "req-enf-early",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "intent": "AUTHORIZE_ENFORCEMENT",
                    "migration_id": TEST_PLAN_ID,
                    "preview_token": "prev-enf-early",
                },
                "idempotency_key": "idem-enf-early",
                "expected_version": 2,
                "security_references": { "proof_id": "proof-enf-early" },
            }),
        )
        .expect_err("enforcement before grace progress must fail with GRACE_NOT_COMPLETE");
        assert_eq!(err.status, 409);
        assert_eq!(err.code, "GRACE_NOT_COMPLETE");
        assert_eq!(mgmt.proofs["proof-enf-early"].state, "ACTIVE");
        assert!(!migration.previews["prev-enf-early"].consumed);
    }

    #[test]
    fn cas_conflict_missing_step_up_and_step_up_replay_are_rejected() {
        let t0 = DEV32_SEED_TS_SECS + 300;
        let (authority, mut mgmt, mut step_up, mut entry, mut migration) = seeded_fixture(t0);
        let ctx = make_ctx("subj-dev25-owner", t0);

        seed_preview(
            &mut migration,
            "prev-cas-1",
            "ACTIVATE",
            1,
            t0,
            t0 + MIGRATION_PREVIEW_TTL_SECS,
        );
        seed_step_up_proof(
            &mut mgmt,
            "proof-cas-1",
            "subj-dev25-owner",
            CMD_MIGRATION_START,
            TEST_PLAN_ID,
            t0,
        );

        // Stale CAS expected_version=99 -> 409 VERSION_CONFLICT (proof & preview unburned)
        let cas_err = handle_migration_start(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut entry,
            &mut migration,
            &ctx,
            &json!({
                "request_id": "req-cas-stale",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "intent": "ACTIVATE",
                    "migration_id": TEST_PLAN_ID,
                    "preview_token": "prev-cas-1",
                },
                "idempotency_key": "idem-cas-stale",
                "expected_version": 99,
                "security_references": { "proof_id": "proof-cas-1" },
            }),
        )
        .expect_err("stale CAS must return 409 VERSION_CONFLICT");
        assert_eq!(cas_err.status, 409);
        assert_eq!(cas_err.code, "VERSION_CONFLICT");
        assert_eq!(mgmt.proofs["proof-cas-1"].state, "ACTIVE");
        assert!(!migration.previews["prev-cas-1"].consumed);

        // Missing Step-Up proof -> 403 STEP_UP_REQUIRED (preview unburned)
        let missing_su = handle_migration_start(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut entry,
            &mut migration,
            &ctx,
            &json!({
                "request_id": "req-no-su",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "intent": "ACTIVATE",
                    "migration_id": TEST_PLAN_ID,
                    "preview_token": "prev-cas-1",
                },
                "idempotency_key": "idem-no-su",
                "expected_version": 1,
            }),
        )
        .expect_err("missing Step-Up proof must return 403 STEP_UP_REQUIRED");
        assert_eq!(missing_su.status, 403);
        assert_eq!(missing_su.code, "STEP_UP_REQUIRED");
        assert!(!migration.previews["prev-cas-1"].consumed);

        // Consume proof-cas-1 legitimately
        let _ = handle_migration_start(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut entry,
            &mut migration,
            &ctx,
            &json!({
                "request_id": "req-act-ok",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "intent": "ACTIVATE",
                    "migration_id": TEST_PLAN_ID,
                    "preview_token": "prev-cas-1",
                },
                "idempotency_key": "idem-act-ok",
                "expected_version": 1,
                "security_references": { "proof_id": "proof-cas-1" },
            }),
        )
        .expect("ACTIVATE succeeds");

        // Reach the authorization window so the replay guard is exercised.
        migration.plans.get_mut(TEST_PLAN_ID).unwrap().grace_until = t0;
        // Attempt to replay already-consumed proof-cas-1 on AUTHORIZE_ENFORCEMENT -> 409 STEP_UP_PROOF_ALREADY_CONSUMED
        migration.plans.get_mut(TEST_PLAN_ID).unwrap().last_committed_ordinal = 1;
        seed_preview(
            &mut migration,
            "prev-enf-replay",
            "AUTHORIZE_ENFORCEMENT",
            2,
            t0,
            t0 + MIGRATION_PREVIEW_TTL_SECS,
        );
        let replay_err = handle_migration_start(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut entry,
            &mut migration,
            &ctx,
            &json!({
                "request_id": "req-su-replay",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "intent": "AUTHORIZE_ENFORCEMENT",
                    "migration_id": TEST_PLAN_ID,
                    "preview_token": "prev-enf-replay",
                },
                "idempotency_key": "idem-su-replay",
                "expected_version": 2,
                "security_references": { "proof_id": "proof-cas-1" },
            }),
        )
        .expect_err("replayed Step-Up proof must fail with 409");
        assert_eq!(replay_err.status, 409);
        assert_eq!(replay_err.detail_code, "STEP_UP_PROOF_ALREADY_CONSUMED");
    }

    #[test]
    fn preview_token_expired_and_wrong_purpose_are_rejected() {
        let t0 = DEV32_SEED_TS_SECS + 400;
        let (authority, mut mgmt, mut step_up, mut entry, mut migration) = seeded_fixture(t0);
        let ctx = make_ctx("subj-dev25-owner", t0);

        seed_preview(&mut migration, "prev-expired", "ACTIVATE", 1, t0 - 100, t0 - 1);
        seed_preview(
            &mut migration,
            "prev-wrong-purpose",
            "RESUME",
            1,
            t0,
            t0 + MIGRATION_PREVIEW_TTL_SECS,
        );
        seed_step_up_proof(
            &mut mgmt,
            "proof-prev-check",
            "subj-dev25-owner",
            CMD_MIGRATION_START,
            TEST_PLAN_ID,
            t0,
        );

        let exp_err = handle_migration_start(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut entry,
            &mut migration,
            &ctx,
            &json!({
                "request_id": "req-prev-exp",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "intent": "ACTIVATE",
                    "migration_id": TEST_PLAN_ID,
                    "preview_token": "prev-expired",
                },
                "idempotency_key": "idem-prev-exp",
                "expected_version": 1,
                "security_references": { "proof_id": "proof-prev-check" },
            }),
        )
        .expect_err("expired preview must fail with 409 PREVIEW_EXPIRED");
        assert_eq!(exp_err.status, 409);
        assert_eq!(exp_err.code, "PREVIEW_EXPIRED");

        let mismatch_err = handle_migration_start(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut entry,
            &mut migration,
            &ctx,
            &json!({
                "request_id": "req-prev-mismatch",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "intent": "ACTIVATE",
                    "migration_id": TEST_PLAN_ID,
                    "preview_token": "prev-wrong-purpose",
                },
                "idempotency_key": "idem-prev-mismatch",
                "expected_version": 1,
                "security_references": { "proof_id": "proof-prev-check" },
            }),
        )
        .expect_err("wrong preview purpose must fail with 409 PREVIEW_MISMATCH");
        assert_eq!(mismatch_err.status, 409);
        assert_eq!(mismatch_err.code, "PREVIEW_MISMATCH");
    }

    #[test]
    fn cancel_cancels_only_pending_cohorts_and_preserves_confirmed_and_unknown() {
        let t0 = DEV32_SEED_TS_SECS + 500;
        let (authority, mut mgmt, mut step_up, _entry, mut migration) = seeded_fixture(t0);
        let ctx = make_ctx("subj-dev25-owner", t0);

        migration.plans.get_mut(TEST_PLAN_ID).unwrap().state = MigrationPlanState::Running;
        migration.cohorts.get_mut("coh-1").unwrap().state = CohortItemState::Confirmed;
        migration.cohorts.get_mut("coh-2").unwrap().state = CohortItemState::Unknown;
        migration.cohorts.get_mut("coh-3").unwrap().state = CohortItemState::Pending;

        seed_step_up_proof(
            &mut mgmt,
            "proof-cancel-1",
            "subj-dev25-owner",
            CMD_MIGRATION_CANCEL,
            TEST_PLAN_ID,
            t0,
        );

        let out = handle_migration_cancel(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut migration,
            &ctx,
            &json!({
                "request_id": "req-cancel-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "migration_id": TEST_PLAN_ID,
                    "reason_code": "OPERATOR_ABORT",
                },
                "idempotency_key": "idem-cancel-1",
                "expected_version": 1,
                "security_references": { "proof_id": "proof-cancel-1" },
            }),
        )
        .expect("CANCEL must succeed");

        assert_eq!(out.envelope["result"]["state"], "CANCELLED");
        assert_eq!(out.envelope["result"]["version"], 2);
        assert_eq!(migration.plans[TEST_PLAN_ID].pending_count, 0);
        assert_eq!(migration.cohorts["coh-1"].state, CohortItemState::Confirmed);
        assert_eq!(migration.cohorts["coh-2"].state, CohortItemState::Unknown);
        assert_eq!(migration.cohorts["coh-3"].state, CohortItemState::Cancelled);
    }

    #[test]
    fn rbac_moderator_403_foreign_404_and_idempotency_replay_vs_conflict() {
        let t0 = DEV32_SEED_TS_SECS + 600;
        let (authority, mut mgmt, mut step_up, _entry, mut migration) = seeded_fixture(t0);
        migration.plans.get_mut(TEST_PLAN_ID).unwrap().state = MigrationPlanState::Running;

        let pause_req = json!({
            "request_id": "req-rbac-pause",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "migration_id": TEST_PLAN_ID },
            "idempotency_key": "idem-rbac-pause",
            "expected_version": 1,
            "security_references": { "proof_id": "proof-rbac-1" },
        });

        // Moderator with MigrationRead only -> 403 FORBIDDEN
        let mod_ctx = make_ctx("subj-dev25-mod", t0);
        let mod_err = handle_migration_pause(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut migration,
            &mod_ctx,
            &pause_req,
        )
        .expect_err("moderator lacking MigrationManage must receive 403");
        assert_eq!(mod_err.status, 403);

        // Foreign tenant actor -> 404 NOT_FOUND
        let foreign_ctx = make_ctx("subj-dev25-foreign", t0);
        let foreign_err = handle_migration_pause(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut migration,
            &foreign_ctx,
            &pause_req,
        )
        .expect_err("foreign tenant must receive 404");
        assert_eq!(foreign_err.status, 404);

        // Owner commits + replays idempotently + payload mismatch returns 409 IDEMPOTENCY_CONFLICT
        let owner_ctx = make_ctx("subj-dev25-owner", t0);
        seed_step_up_proof(
            &mut mgmt,
            "proof-rbac-1",
            "subj-dev25-owner",
            CMD_MIGRATION_PAUSE,
            TEST_PLAN_ID,
            t0,
        );
        let first = handle_migration_pause(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut migration,
            &owner_ctx,
            &pause_req,
        )
        .expect("owner pause succeeds");
        assert!(first.mutated);

        let replay = handle_migration_pause(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut migration,
            &owner_ctx,
            &pause_req,
        )
        .expect("idempotent replay succeeds");
        assert!(!replay.mutated);
        assert_eq!(replay.envelope["result"], first.envelope["result"]);

        let mismatch = handle_migration_pause(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut migration,
            &owner_ctx,
            &json!({
                "request_id": "req-rbac-mismatch",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "migration_id": TEST_PLAN_ID },
                "idempotency_key": "idem-rbac-pause",
                "expected_version": 2,
                "security_references": { "proof_id": "proof-rbac-1" },
            }),
        )
        .expect_err("different payload under same idempotency_key must return 409");
        assert_eq!(mismatch.status, 409);
        assert_eq!(mismatch.code, "IDEMPOTENCY_CONFLICT");
    }
}

//! DEV-32 Wave 2 (S8 ownership): `FC-ENTRY-MIGRATION` deterministic batch step executor —
//! `CR-06.migration.step.v1` (monotonic cursor advancement at `last_committed_ordinal`,
//! checkpoint commits, linked `EntryOperationRecord` creation readable via
//! `CR-10.operation.read.v1`, honest `UNKNOWN` outcome preservation, and strict exclusion
//! of unverified candidates).
//!
//! Security & domain invariants:
//! - Rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`) and enforces role-free
//!   `MigrationCapability::MigrationManage` via `authz::require_migration_capability`
//!   (foreign tenants fail closed with `404 NOT_FOUND`, read-only roles with `403 FORBIDDEN`).
//! - Strictly deserializes requests with `#[serde(deny_unknown_fields)]`, validates
//!   `idempotency_key`, `expected_version >= 1`, `batch_size` (`1..=100`, default `2`),
//!   and `simulate_outcome` (`"UNKNOWN"` | `"CONFIRMED"` | `"FAILED"`, default `"UNKNOWN"`).
//! - Executes ONLY when `plan.state == MigrationPlanState::Running` (`409 INVALID_STATE`
//!   on `Draft` / `Paused` / `Completed` / `Cancelled` / `Expired`) and enforces CAS
//!   `expected_version == plan.version` (`409 VERSION_CONFLICT`).
//! - Blocks `MigrationPhase::Enforcing` when `!plan.enforcement_authorized` with
//!   `409 ENFORCEMENT_NOT_AUTHORIZED`.
//! - NEVER schedules unverified (`CandidateVerification::UnverifiedUnknown`) candidates and
//!   NEVER duplicates `EntryOperationRecord`s when `cohort.operation_id.is_some()`.
//! - NEVER fabricates `"PRESENT"` or `"CONFIRMED"` when outcome is `"UNKNOWN"`.
//! - Uses caller-supplied UTC `ctx.now_secs` only; Rust 1.85.0 (edition 2024) clean
//!   (zero let-chains, zero reserved `gen` identifiers, zero ambient wall-clock calls).

use super::{
    MigrationContext, MigrationError, MigrationOutcome, MigrationSecurityReferencesInput,
    MigrationWireScope, authz, check_idempotency, ensure_not_bootstrap, fresh_id, push_audit_event,
    record_commit_receipt, sha256_payload_hex, store_idempotency, wrap_ok,
    model::{
        CandidateVerification, CohortItemState, MigrationCapability, MigrationCheckpointRecord,
        MigrationPhase, MigrationPlanState, MigrationState, is_valid_opaque_id,
    },
};
use crate::{
    authority::model::AuthorityState,
    core_ops::entry::model::{
        EntryAuditEvent, EntryControlState, EntryOperationRecord, EntryOperationState,
        ObservationPresence,
    },
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const CMD_MIGRATION_STEP: &str = "CR-06.migration.step.v1";
const OP_CMD_MIGRATION_NOTICE: &str = "CR-06.migration.notice";
const OP_CMD_MIGRATION_ENFORCE: &str = "CR-06.migration.enforce";
const DEFAULT_BATCH_SIZE: usize = 2;
const MAX_BATCH_SIZE: usize = 100;

// ============================================================================
// Strict Wire Request Deserializers (`deny_unknown_fields`)
// ============================================================================

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MigrationStepInput {
    migration_id: String,
    #[serde(default)]
    batch_size: Option<usize>,
    #[serde(default)]
    advance_phase: Option<MigrationPhase>,
    #[serde(default)]
    simulate_outcome: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MigrationStepRequest {
    request_id: String,
    scope: MigrationWireScope,
    input: MigrationStepInput,
    idempotency_key: String,
    expected_version: u64,
    #[serde(default)]
    security_references: Option<MigrationSecurityReferencesInput>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum StepOutcomeMode {
    Unknown,
    Confirmed,
    Failed,
}

impl StepOutcomeMode {
    fn parse(raw: Option<&str>) -> Result<Self, MigrationError> {
        match raw {
            None => Ok(Self::Unknown),
            Some("UNKNOWN") => Ok(Self::Unknown),
            Some("CONFIRMED") => Ok(Self::Confirmed),
            Some("FAILED") => Ok(Self::Failed),
            Some(_) => Err(MigrationError::invalid_request_field(
                "INVALID_SIMULATE_OUTCOME",
                "input.simulate_outcome",
                "FORMAT",
            )),
        }
    }

    const fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "UNKNOWN",
            Self::Confirmed => "CONFIRMED",
            Self::Failed => "FAILED",
        }
    }
}

fn validate_security_references(
    sec_refs: Option<&MigrationSecurityReferencesInput>,
) -> Result<(), MigrationError> {
    let Some(refs) = sec_refs else {
        return Ok(());
    };
    if let Some(ref pid) = refs.proof_id {
        if !is_valid_opaque_id(pid) {
            return Err(MigrationError::invalid_request_field(
                "PROOF_ID_INVALID",
                "security_references.proof_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref jit) = refs.jit_id {
        if !is_valid_opaque_id(jit) {
            return Err(MigrationError::invalid_request_field(
                "JIT_ID_INVALID",
                "security_references.jit_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref ids) = refs.approval_ids {
        if ids.is_empty() || ids.len() > 2 {
            return Err(MigrationError::invalid_request_field(
                "APPROVAL_IDS_INVALID",
                "security_references.approval_ids",
                "RANGE",
            ));
        }
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for id in ids {
            if !is_valid_opaque_id(id) || !seen.insert(id.as_str()) {
                return Err(MigrationError::invalid_request_field(
                    "APPROVAL_IDS_INVALID",
                    "security_references.approval_ids",
                    "FORMAT",
                ));
            }
        }
    }
    Ok(())
}

fn is_unverified_candidate(
    migration: &MigrationState,
    tenant_id: &str,
    resource_id: &str,
    subject_id: &str,
) -> bool {
    migration.candidates.values().any(|cand| {
        cand.tenant_id == tenant_id
            && cand.resource_id == resource_id
            && cand.subject_id == subject_id
            && cand.verification == CandidateVerification::UnverifiedUnknown
    })
}

fn next_progress_watermark(current: &str) -> String {
    let next = current
        .trim()
        .parse::<u64>()
        .unwrap_or(0)
        .saturating_add(1)
        .max(1);
    next.to_string()
}

// ============================================================================
// `CR-06.migration.step.v1` Deterministic Batch Executor
// ============================================================================

/// Handles `CR-06.migration.step.v1` (`migration.manage`, CAS `expected_version`, idempotent).
pub fn handle_migration_step(
    authority: &AuthorityState,
    entry: &mut EntryControlState,
    migration: &mut MigrationState,
    ctx: &MigrationContext<'_>,
    req_val: &Value,
) -> Result<MigrationOutcome, MigrationError> {
    ensure_not_bootstrap(ctx)?;
    if ctx.subject_id.is_empty() {
        return Err(MigrationError::unauthenticated("SUBJECT_REQUIRED"));
    }

    let req: MigrationStepRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| MigrationError::invalid_request("INVALID_MIGRATION_STEP_REQUEST"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(MigrationError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.idempotency_key) {
        return Err(MigrationError::invalid_request_field(
            "IDEMPOTENCY_KEY_INVALID",
            "idempotency_key",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.migration_id) {
        return Err(MigrationError::invalid_request_field(
            "MIGRATION_ID_INVALID",
            "input.migration_id",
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
    validate_security_references(req.security_references.as_ref())?;

    let (tenant_id, scope_resource_id) = req.scope.require_tenant_scope()?;

    authz::require_migration_capability(
        authority,
        migration,
        &tenant_id,
        ctx.subject_id,
        MigrationCapability::MigrationManage,
        ctx.now_secs,
    )?;

    // DEV-32 accepts caller-selected outcomes, including a default UNKNOWN
    // that still advances the cursor. Never use it to drive FT projects.
    if tenant_id.starts_with("ft-project-") {
        return Err(MigrationError::forbidden("FT_MIGRATION_EXECUTOR_UNAVAILABLE"));
    }

    let batch_size = req.input.batch_size.unwrap_or(DEFAULT_BATCH_SIZE);
    if batch_size == 0 || batch_size > MAX_BATCH_SIZE {
        return Err(MigrationError::invalid_request_field(
            "BATCH_SIZE_OUT_OF_RANGE",
            "input.batch_size",
            "RANGE",
        ));
    }
    let outcome_mode = StepOutcomeMode::parse(req.input.simulate_outcome.as_deref())?;

    // Pre-mutation idempotency check (strictly scoped to command + subject + key).
    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "scope_resource_id": scope_resource_id,
        "migration_id": req.input.migration_id,
        "batch_size": batch_size,
        "advance_phase": req.input.advance_phase.map(|p| p.as_str()),
        "simulate_outcome": outcome_mode.as_str(),
        "expected_version": req.expected_version,
    });
    let payload_sha256 = sha256_payload_hex(CMD_MIGRATION_STEP, &canonical_payload);
    if let Some(cached) = check_idempotency(
        migration,
        CMD_MIGRATION_STEP,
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

    // Lookup target plan with tenant & optional resource scoping.
    let Some(plan_snapshot) = migration.plans.get(&req.input.migration_id).cloned() else {
        return Err(MigrationError::not_found("MIGRATION_PLAN_NOT_FOUND"));
    };
    if plan_snapshot.tenant_id != tenant_id {
        return Err(MigrationError::not_found("MIGRATION_PLAN_NOT_FOUND"));
    }
    if let Some(ref srid) = scope_resource_id {
        if plan_snapshot.resource_id != *srid {
            return Err(MigrationError::not_found("MIGRATION_PLAN_RESOURCE_MISMATCH"));
        }
    }

    // Enforce CAS expected_version before state transition checks.
    if plan_snapshot.version != req.expected_version {
        return Err(MigrationError::version_conflict(
            "MIGRATION_PLAN_VERSION_CONFLICT",
        ));
    }

    // Batch execution is allowed ONLY while plan is actively RUNNING.
    if plan_snapshot.state != MigrationPlanState::Running {
        return Err(MigrationError::invalid_state("MIGRATION_PLAN_NOT_RUNNING"));
    }

    if ctx.now_secs < plan_snapshot.notice_at || ctx.now_secs >= plan_snapshot.deadline_at {
        return Err(MigrationError::invalid_state("MIGRATION_OUTSIDE_DISPATCH_WINDOW"));
    }

    // Explicit enforcement authorization guard: Enforcing phase is blocked unless authorized.
    if req.input.advance_phase == Some(MigrationPhase::Enforcing)
        && !plan_snapshot.enforcement_authorized
    {
        return Err(MigrationError::enforcement_not_authorized(
            "ENFORCEMENT_NOT_AUTHORIZED",
        ));
    }
    if plan_snapshot.phase == Some(MigrationPhase::Enforcing)
        && !plan_snapshot.enforcement_authorized
    {
        return Err(MigrationError::enforcement_not_authorized(
            "ENFORCEMENT_NOT_AUTHORIZED",
        ));
    }

    let step_phase = match req.input.advance_phase {
        Some(requested_phase) => requested_phase,
        None => match plan_snapshot.phase {
            Some(existing) => existing,
            None => {
                if plan_snapshot.enforcement_authorized {
                    MigrationPhase::Enforcing
                } else {
                    MigrationPhase::Grace
                }
            }
        },
    };

    let (op_command_id, checkpoint_job_kind) = if step_phase == MigrationPhase::Enforcing {
        (OP_CMD_MIGRATION_ENFORCE, "ENFORCE")
    } else {
        (OP_CMD_MIGRATION_NOTICE, "NOTICE")
    };

    let new_version = plan_snapshot.version.saturating_add(1);

    // Collect deterministic cohort items strictly from this plan's committed snapshot
    // (ordinal > last_committed_ordinal, state == Pending, never UnverifiedUnknown).
    let snapshot = migration.cohorts_for_plan(&plan_snapshot.migration_id);
    if snapshot.len() as u64 != plan_snapshot.known_count
        || plan_snapshot.last_committed_ordinal > plan_snapshot.known_count
        || snapshot.iter().enumerate().any(|(i, c)| {
            c.tenant_id != tenant_id || c.snapshot_ordinal != i as u64 + 1
                || (c.state == CohortItemState::Pending &&
                    (c.snapshot_ordinal <= plan_snapshot.last_committed_ordinal || c.operation_id.is_some()))
        })
    {
        return Err(MigrationError::invalid_state("MIGRATION_CURSOR_MISMATCH"));
    }
    let selected_cohort_ids: Vec<String> = snapshot.into_iter()
        .filter(|c| c.snapshot_ordinal > plan_snapshot.last_committed_ordinal
            && c.state == CohortItemState::Pending)
        .take(batch_size)
        .map(|c| c.cohort_id.clone())
        .collect();

    if selected_cohort_ids.is_empty() && req.input.advance_phase.is_none() {
        return Err(MigrationError::invalid_state("MIGRATION_NO_PENDING_WORK"));
    }
    // Never advance past a temporarily ineligible row and lose it on resume.
    if selected_cohort_ids.iter().any(|id| is_unverified_candidate(
        migration, &tenant_id, &plan_snapshot.resource_id, &migration.cohorts[id].subject_id,
    )) {
        return Err(MigrationError::invalid_state("MIGRATION_CANDIDATE_UNVERIFIED"));
    }

    let mut processed_cohort_ids: Vec<String> = Vec::with_capacity(selected_cohort_ids.len());
    let mut created_operation_ids: Vec<String> = Vec::with_capacity(selected_cohort_ids.len());
    let mut max_committed_ordinal = plan_snapshot.last_committed_ordinal;

    for cohort_id in selected_cohort_ids {
        let Some(cohort) = migration.cohorts.get_mut(&cohort_id) else {
            continue;
        };
        if cohort.tenant_id != tenant_id || cohort.plan_id != plan_snapshot.migration_id {
            continue;
        }

        // Strict idempotency guard: if an operation already exists for this cohort item,
        // NEVER emit a duplicate EntryOperationRecord.
        if cohort.operation_id.is_some() {
            if cohort.snapshot_ordinal > max_committed_ordinal {
                max_committed_ordinal = cohort.snapshot_ordinal;
            }
            continue;
        }

        let (
            new_cohort_state,
            new_ext_obs,
            new_last_error,
            op_state,
            tg_obs,
            op_reason_code,
            dispatched_at_secs,
        ) = match outcome_mode {
            StepOutcomeMode::Confirmed => (
                CohortItemState::Confirmed,
                "PRESENT",
                None,
                EntryOperationState::Confirmed,
                ObservationPresence::Present,
                "MIGRATION_STEP_CONFIRMED",
                Some(ctx.now_secs),
            ),
            StepOutcomeMode::Failed => (
                CohortItemState::Failed,
                "ABSENT",
                Some("MIGRATION_STEP_FAILED".to_owned()),
                EntryOperationState::Failed,
                ObservationPresence::Absent,
                "MIGRATION_STEP_FAILED",
                Some(ctx.now_secs),
            ),
            StepOutcomeMode::Unknown => (
                CohortItemState::Unknown,
                "UNKNOWN",
                None,
                EntryOperationState::Unknown,
                ObservationPresence::Unknown,
                "EXTERNAL_OUTCOME_UNKNOWN",
                None,
            ),
        };

        let op_seq = entry.next_seq();
        let op_id = format!("op-mig-{op_seq}");
        let op_summary = format!(
            "Migration {} ({}) cohort {} ordinal={} subject={}",
            plan_snapshot.migration_id,
            checkpoint_job_kind,
            cohort.cohort_id,
            cohort.snapshot_ordinal,
            cohort.subject_id
        );

        entry.operations.insert(
            op_id.clone(),
            EntryOperationRecord {
                id: op_id.clone(),
                version: 1,
                created_at_secs: ctx.now_secs,
                updated_at_secs: ctx.now_secs,
                tenant_id: tenant_id.clone(),
                resource_id: plan_snapshot.resource_id.clone(),
                actor_id: ctx.subject_id.to_owned(),
                intent_id: plan_snapshot.migration_id.clone(),
                command_id: op_command_id.to_owned(),
                decision_version: new_version,
                binding_epoch: plan_snapshot.binding_epoch,
                proof_id: None,
                cause_root_id: Some(cohort.cohort_id.clone()),
                deadline_secs: Some(plan_snapshot.deadline_at),
                reason_code: Some(op_reason_code.to_owned()),
                state: op_state,
                dispatched_at_secs,
                observed_at_secs: ctx.now_secs,
                telegram_observation: tg_obs,
                local_decision_ref: Some(cohort.cohort_id.clone()),
                summary: op_summary,
            },
        );

        let entry_audit_seq = entry.next_seq();
        entry.audit_events.push(EntryAuditEvent {
            audit_id: format!("aud-entry-{entry_audit_seq}"),
            command_id: op_command_id.to_owned(),
            actor_subject_id: ctx.subject_id.to_owned(),
            tenant_id: tenant_id.clone(),
            target_id: op_id.clone(),
            outcome: op_reason_code.to_owned(),
            correlation_id: ctx.correlation_id.to_owned(),
            recorded_at_secs: ctx.now_secs,
        });

        cohort.state = new_cohort_state;
        cohort.external_observation = new_ext_obs.to_owned();
        cohort.last_error = new_last_error;
        cohort.operation_id = Some(op_id.clone());
        cohort.updated_at_secs = ctx.now_secs;

        if cohort.snapshot_ordinal > max_committed_ordinal {
            max_committed_ordinal = cohort.snapshot_ordinal;
        }
        processed_cohort_ids.push(cohort.cohort_id.clone());
        created_operation_ids.push(op_id);
    }

    // Recompute authoritative counters across the entire cohort snapshot of this plan.
    let mut completed_count: u64 = 0;
    let mut pending_count: u64 = 0;
    let mut failed_count: u64 = 0;
    let mut unknown_operations_count: u64 = 0;

    for cohort in migration.cohorts_for_plan(&plan_snapshot.migration_id) {
        if cohort.tenant_id != tenant_id {
            continue;
        }
        match cohort.state {
            CohortItemState::Confirmed => completed_count += 1,
            CohortItemState::Pending => pending_count += 1,
            CohortItemState::Failed => failed_count += 1,
            CohortItemState::Unknown => unknown_operations_count += 1,
            CohortItemState::Queued | CohortItemState::Skipped | CohortItemState::Cancelled => {
                if let Some(ref oid) = cohort.operation_id {
                    if entry
                        .operations
                        .get(oid)
                        .is_some_and(|op| op.state == EntryOperationState::Unknown)
                    {
                        unknown_operations_count += 1;
                    }
                }
            }
        }
    }

    let final_phase = match step_phase {
        MigrationPhase::Scheduled => {
            if pending_count == 0 && !plan_snapshot.enforcement_authorized {
                MigrationPhase::ReadyForReview
            } else if !processed_cohort_ids.is_empty() {
                MigrationPhase::Grace
            } else {
                MigrationPhase::Scheduled
            }
        }
        MigrationPhase::Grace => {
            if pending_count == 0 && !plan_snapshot.enforcement_authorized {
                MigrationPhase::ReadyForReview
            } else {
                MigrationPhase::Grace
            }
        }
        MigrationPhase::ReadyForReview => MigrationPhase::ReadyForReview,
        MigrationPhase::Enforcing => MigrationPhase::Enforcing,
    };

    let next_watermark = next_progress_watermark(&plan_snapshot.progress_watermark);

    // Update authoritative MigrationPlanRecord in place.
    let Some(plan_mut) = migration.plans.get_mut(&plan_snapshot.migration_id) else {
        return Err(MigrationError::not_found("MIGRATION_PLAN_NOT_FOUND"));
    };
    plan_mut.version = new_version;
    plan_mut.last_committed_ordinal = max_committed_ordinal;
    plan_mut.completed_count = completed_count;
    plan_mut.pending_count = pending_count;
    plan_mut.failed_count = failed_count;
    plan_mut.progress_watermark = next_watermark;
    plan_mut.phase = Some(final_phase);
    plan_mut.observed_as_of = ctx.now_secs;
    plan_mut.updated_at_secs = ctx.now_secs;

    let receipt_id = record_commit_receipt(
        migration,
        CMD_MIGRATION_STEP,
        ctx,
        &tenant_id,
        &plan_snapshot.migration_id,
        new_version,
    );

    let checkpoint_id = fresh_id(migration, "chk-mig");
    migration.checkpoints.insert(
        checkpoint_id.clone(),
        MigrationCheckpointRecord {
            checkpoint_id,
            plan_id: plan_snapshot.migration_id.clone(),
            tenant_id: tenant_id.clone(),
            version: new_version,
            last_committed_ordinal: max_committed_ordinal,
            completed_count,
            pending_count,
            failed_count,
            commit_id: receipt_id,
            job_kind: checkpoint_job_kind.to_owned(),
            created_at_secs: ctx.now_secs,
        },
    );

    let audit_outcome = format!(
        "STEP_OK:phase={}:processed={}:ordinal={}",
        final_phase.as_str(),
        processed_cohort_ids.len(),
        max_committed_ordinal
    );
    push_audit_event(
        migration,
        ctx,
        CMD_MIGRATION_STEP,
        &tenant_id,
        &plan_snapshot.migration_id,
        &audit_outcome,
    );

    let result = json!({
        "migration_id": plan_snapshot.migration_id,
        "version": new_version,
        "phase": final_phase.as_str(),
        "last_committed_ordinal": max_committed_ordinal,
        "processed_cohort_ids": processed_cohort_ids,
        "created_operation_ids": created_operation_ids,
        "completed_count": completed_count,
        "pending_count": pending_count,
        "failed_count": failed_count,
        "unknown_operations_count": unknown_operations_count,
    });

    store_idempotency(
        migration,
        CMD_MIGRATION_STEP,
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
// Unit Tests (`FC-ENTRY-MIGRATION` Batch Executor & Cursor Invariants)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_ops::{
        entry::model::RESOURCE_ALPHA_PRIMARY,
        migration::model::{
            DEV32_SEED_TS_SECS, MigrationCohortRecord, MigrationPlanRecord, SUBJECT_MIG_1,
            SUBJECT_MIG_2, SUBJECT_MIG_3, SUBJECT_MIG_UNVERIFIED, seed_dev32_fixtures,
        },
    };

    const NOW: i64 = DEV32_SEED_TS_SECS + 500;
    const OWNER_ID: &str = "subj-dev25-owner";
    const MOD_ID: &str = "subj-dev25-mod";
    const FOREIGN_ID: &str = "subj-dev25-foreign";
    const PLAN_ID: &str = "mig-plan-exec-1";

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> MigrationContext<'static> {
        MigrationContext {
            subject_id,
            session_id: "sess-mig-exec-1",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 3_600,
            audience_bot_id: "bot-dev25-alpha",
            locale: "ru",
            correlation_id: "corr-mig-exec-1",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    fn seeded_running_plan() -> (AuthorityState, EntryControlState, MigrationState) {
        let authority = AuthorityState::default();
        let entry = EntryControlState::default();
        let mut migration = MigrationState::default();
        seed_dev32_fixtures(&mut migration, DEV32_SEED_TS_SECS);

        migration.plans.insert(
            PLAN_ID.to_owned(),
            MigrationPlanRecord {
                migration_id: PLAN_ID.to_owned(),
                version: 2,
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                entry_policy_id: "pol-alpha-1".to_owned(),
                entry_policy_revision: 1,
                binding_epoch: 1,
                cohort_snapshot_id: "snap-exec-1".to_owned(),
                coverage_kind: "OBSERVED_SUBSET".to_owned(),
                coverage_state: "PARTIAL".to_owned(),
                known_count: 3,
                unknown_count: Some(1),
                notice_at: NOW - 600,
                grace_until: NOW + 3_600,
                deadline_at: NOW + 7_200,
                observed_as_of: NOW - 600,
                completed_count: 0,
                pending_count: 3,
                failed_count: 0,
                last_committed_ordinal: 0,
                progress_watermark: "1".to_owned(),
                state: MigrationPlanState::Running,
                phase: Some(MigrationPhase::Grace),
                enforcement_authorized: false,
                enforcement_receipt_id: None,
                instruction_ru: "Подтвердите участие.".to_owned(),
                instruction_en: "Please confirm participation.".to_owned(),
                preview_digest:
                    "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_owned(),
                created_at_secs: NOW - 600,
                updated_at_secs: NOW - 300,
                finish_reason: None,
            },
        );

        let members = [
            ("coh-exec-1", SUBJECT_MIG_1, "obs-dev32-alpha-02", 1u64),
            ("coh-exec-2", SUBJECT_MIG_2, "obs-dev32-alpha-03", 2u64),
            ("coh-exec-3", SUBJECT_MIG_3, "obs-dev32-alpha-04", 3u64),
        ];
        for (cid, subj, obs_id, ordinal) in members {
            migration.cohorts.insert(
                cid.to_owned(),
                MigrationCohortRecord {
                    cohort_id: cid.to_owned(),
                    plan_id: PLAN_ID.to_owned(),
                    tenant_id: "proj-alpha".to_owned(),
                    subject_id: subj.to_owned(),
                    source_observation_id: obs_id.to_owned(),
                    snapshot_ordinal: ordinal,
                    state: CohortItemState::Pending,
                    operation_id: None,
                    external_observation: "UNKNOWN".to_owned(),
                    last_error: None,
                    updated_at_secs: NOW - 300,
                },
            );
        }

        (authority, entry, migration)
    }

    fn step_req(
        tenant_id: &str,
        migration_id: &str,
        expected_version: u64,
        idem: &str,
        batch_size: Option<usize>,
        advance_phase: Option<&str>,
        simulate_outcome: Option<&str>,
    ) -> Value {
        let mut input = serde_json::Map::new();
        input.insert("migration_id".to_owned(), json!(migration_id));
        if let Some(bs) = batch_size {
            input.insert("batch_size".to_owned(), json!(bs));
        }
        if let Some(ph) = advance_phase {
            input.insert("advance_phase".to_owned(), json!(ph));
        }
        if let Some(out) = simulate_outcome {
            input.insert("simulate_outcome".to_owned(), json!(out));
        }
        json!({
            "request_id": format!("req-step-{idem}"),
            "scope": { "kind": "TENANT", "tenant_id": tenant_id },
            "input": Value::Object(input),
            "idempotency_key": idem,
            "expected_version": expected_version,
        })
    }

    #[test]
    fn cursor_advances_monotonically_across_pause_resume_with_zero_duplicate_ops_and_unknown_preserved()
    {
        let (authority, mut entry, mut migration) = seeded_running_plan();
        let ctx = make_ctx(OWNER_ID, NOW);

        // 1. Batch 1 (batch_size=1, default simulate_outcome => UNKNOWN): processes ordinal 1 only.
        let req1 = step_req("proj-alpha", PLAN_ID, 2, "idem-step-1", Some(1), None, None);
        let out1 = handle_migration_step(&authority, &mut entry, &mut migration, &ctx, &req1)
            .expect("step 1 ok");
        assert!(out1.mutated);
        let res1 = &out1.envelope["result"];
        assert_eq!(res1["version"], 3);
        assert_eq!(res1["phase"], "GRACE");
        assert_eq!(res1["last_committed_ordinal"], 1);
        assert_eq!(res1["processed_cohort_ids"], json!(["coh-exec-1"]));
        assert_eq!(res1["completed_count"], 0);
        assert_eq!(res1["pending_count"], 2);
        assert_eq!(res1["failed_count"], 0);
        assert_eq!(res1["unknown_operations_count"], 1);

        let op1_id = res1["created_operation_ids"][0]
            .as_str()
            .expect("op1 created")
            .to_owned();
        let op1 = entry.operations.get(&op1_id).expect("op1 in entry");
        assert_eq!(op1.command_id, OP_CMD_MIGRATION_NOTICE);
        assert_eq!(op1.intent_id, PLAN_ID);
        assert_eq!(op1.cause_root_id.as_deref(), Some("coh-exec-1"));
        assert_eq!(op1.state, EntryOperationState::Unknown);
        assert_eq!(op1.telegram_observation, ObservationPresence::Unknown);

        let coh1 = &migration.cohorts["coh-exec-1"];
        assert_eq!(coh1.state, CohortItemState::Unknown);
        assert_eq!(coh1.external_observation, "UNKNOWN");
        assert_eq!(coh1.operation_id.as_deref(), Some(op1_id.as_str()));

        // Replay with same idempotency_key returns cached read-only result and creates 0 new ops.
        let replay1 = handle_migration_step(&authority, &mut entry, &mut migration, &ctx, &req1)
            .expect("idempotent replay ok");
        assert!(!replay1.mutated);
        assert_eq!(replay1.envelope["result"], *res1);
        assert_eq!(entry.operations.len(), 1);

        // 2. Simulate Pause -> step MUST fail with 409 INVALID_STATE.
        migration.plans.get_mut(PLAN_ID).expect("plan").state = MigrationPlanState::Paused;
        let req_paused = step_req("proj-alpha", PLAN_ID, 3, "idem-paused", Some(1), None, None);
        let err_paused =
            handle_migration_step(&authority, &mut entry, &mut migration, &ctx, &req_paused)
                .expect_err("paused plan must reject step");
        assert_eq!(err_paused.status, 409);
        assert_eq!(err_paused.code, "INVALID_STATE");
        assert_eq!(entry.operations.len(), 1);

        // 3. Simulate Resume -> next batch starts strictly at last_committed_ordinal + 1 (ordinal 2).
        migration.plans.get_mut(PLAN_ID).expect("plan").state = MigrationPlanState::Running;
        let req2 = step_req(
            "proj-alpha",
            PLAN_ID,
            3,
            "idem-step-2",
            Some(1),
            None,
            Some("CONFIRMED"),
        );
        let out2 = handle_migration_step(&authority, &mut entry, &mut migration, &ctx, &req2)
            .expect("step 2 ok");
        let res2 = &out2.envelope["result"];
        assert_eq!(res2["version"], 4);
        assert_eq!(res2["last_committed_ordinal"], 2);
        assert_eq!(res2["processed_cohort_ids"], json!(["coh-exec-2"]));
        assert_eq!(res2["completed_count"], 1);
        assert_eq!(res2["pending_count"], 1);
        assert_eq!(res2["unknown_operations_count"], 1);
        assert_eq!(entry.operations.len(), 2, "zero duplicate ops for ordinal 1");

        let op2_id = res2["created_operation_ids"][0].as_str().expect("op2");
        assert_eq!(entry.operations[op2_id].state, EntryOperationState::Confirmed);
        assert_eq!(
            entry.operations[op2_id].telegram_observation,
            ObservationPresence::Present
        );
        assert_eq!(migration.cohorts["coh-exec-2"].external_observation, "PRESENT");
        // Ordinal 1's UNKNOWN state remains preserved untouched.
        assert_eq!(migration.cohorts["coh-exec-1"].state, CohortItemState::Unknown);
        assert_eq!(migration.cohorts["coh-exec-1"].operation_id.as_deref(), Some(op1_id.as_str()));

        // 4. Final pending item (ordinal 3, FAILED) completes Grace -> ReadyForReview when !enforcement_authorized.
        let req3 = step_req(
            "proj-alpha",
            PLAN_ID,
            4,
            "idem-step-3",
            Some(2),
            None,
            Some("FAILED"),
        );
        let out3 = handle_migration_step(&authority, &mut entry, &mut migration, &ctx, &req3)
            .expect("step 3 ok");
        let res3 = &out3.envelope["result"];
        assert_eq!(res3["version"], 5);
        assert_eq!(res3["phase"], "READY_FOR_REVIEW");
        assert_eq!(res3["last_committed_ordinal"], 3);
        assert_eq!(res3["processed_cohort_ids"], json!(["coh-exec-3"]));
        assert_eq!(res3["completed_count"], 1);
        assert_eq!(res3["pending_count"], 0);
        assert_eq!(res3["failed_count"], 1);
        assert_eq!(res3["unknown_operations_count"], 1);
        assert_eq!(entry.operations.len(), 3);
        assert_eq!(migration.checkpoints.len(), 3);

        // Unverified candidate never gets an operation.
        assert!(
            entry
                .operations
                .values()
                .all(|op| !op.summary.contains(SUBJECT_MIG_UNVERIFIED))
        );
    }

    #[test]
    fn enforcing_blocked_without_authorization_and_authz_cas_enforced() {
        let (authority, mut entry, mut migration) = seeded_running_plan();
        let owner_ctx = make_ctx(OWNER_ID, NOW);

        // 1. advance_phase=ENFORCING blocked when !enforcement_authorized -> 409 ENFORCEMENT_NOT_AUTHORIZED.
        let req_enf = step_req(
            "proj-alpha",
            PLAN_ID,
            2,
            "idem-enf-blocked",
            Some(1),
            Some("ENFORCING"),
            None,
        );
        let err_enf =
            handle_migration_step(&authority, &mut entry, &mut migration, &owner_ctx, &req_enf)
                .expect_err("unauthorised enforcing must fail");
        assert_eq!(err_enf.status, 409);
        assert_eq!(err_enf.code, "ENFORCEMENT_NOT_AUTHORIZED");
        assert!(entry.operations.is_empty());

        // 2. Stale expected_version -> 409 VERSION_CONFLICT.
        let req_stale = step_req("proj-alpha", PLAN_ID, 1, "idem-stale", Some(1), None, None);
        let err_stale =
            handle_migration_step(&authority, &mut entry, &mut migration, &owner_ctx, &req_stale)
                .expect_err("stale version must fail");
        assert_eq!(err_stale.status, 409);
        assert_eq!(err_stale.code, "VERSION_CONFLICT");

        // 3. Moderator (MigrationRead only) -> 403 FORBIDDEN; Foreign owner -> 404 NOT_FOUND.
        let mod_ctx = make_ctx(MOD_ID, NOW);
        let req_mod = step_req("proj-alpha", PLAN_ID, 2, "idem-mod", Some(1), None, None);
        let err_mod =
            handle_migration_step(&authority, &mut entry, &mut migration, &mod_ctx, &req_mod)
                .expect_err("mod cannot step migration");
        assert_eq!(err_mod.status, 403);

        let foreign_ctx = make_ctx(FOREIGN_ID, NOW);
        let req_foreign = step_req("proj-alpha", PLAN_ID, 2, "idem-foreign", Some(1), None, None);
        let err_foreign = handle_migration_step(
            &authority,
            &mut entry,
            &mut migration,
            &foreign_ctx,
            &req_foreign,
        )
        .expect_err("foreign tenant isolated");
        assert_eq!(err_foreign.status, 404);

        // 4. Once enforcement_authorized=true, ENFORCING step emits CR-06.migration.enforce ops.
        migration
            .plans
            .get_mut(PLAN_ID)
            .expect("plan")
            .enforcement_authorized = true;
        let req_enf_ok = step_req(
            "proj-alpha",
            PLAN_ID,
            2,
            "idem-enf-ok",
            Some(1),
            Some("ENFORCING"),
            None,
        );
        let out_enf =
            handle_migration_step(&authority, &mut entry, &mut migration, &owner_ctx, &req_enf_ok)
                .expect("authorized enforcing succeeds");
        assert_eq!(out_enf.envelope["result"]["phase"], "ENFORCING");
        let op_id = out_enf.envelope["result"]["created_operation_ids"][0]
            .as_str()
            .expect("enforce op id");
        assert_eq!(entry.operations[op_id].command_id, OP_CMD_MIGRATION_ENFORCE);
        assert_eq!(entry.operations[op_id].state, EntryOperationState::Unknown);
        assert_eq!(
            entry.operations[op_id].telegram_observation,
            ObservationPresence::Unknown
        );
    }
}

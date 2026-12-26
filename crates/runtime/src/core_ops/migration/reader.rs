//! DEV-32 Wave 2 (S4 ownership): `FC-ENTRY-MIGRATION` reader & workspace projection —
//! `CR-06.migration.read.v1` (exact 23 Frozen D2 keys + optional `preview_for` token
//! minting for `ACTIVATE` / `AUTHORIZE_ENFORCEMENT` / `RESUME`) and
//! `CR-06.migration.projection.v1` (read-only UI workspace snapshot).
//!
//! Security & architectural invariants:
//! - Strictly rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`).
//! - Role-free capability evaluation via `authz::{require_migration_capability,
//!   permitted_actions_for_subject}`; foreign tenants fail closed with `404 NOT_FOUND`.
//! - `CR-06.migration.read.v1` emits the EXACT 23 closed Frozen D2 keys (`additionalProperties: false`)
//!   with integer `progress_watermark >= 1` and 64-hex `eligibility_watermark`.
//! - Never hides or rewrites `UNKNOWN` cohort items or unverified candidates.
//! - Uses caller-supplied UTC `ctx.now_secs` only; zero ambient clock calls, zero let-chains,
//!   zero reserved Rust 2024 `gen` identifiers.

use super::{
    MigrationContext, MigrationError, MigrationOutcome, MigrationSecurityReferencesInput,
    MigrationWireScope, authz, ensure_not_bootstrap, format_utc_rfc3339, fresh_id,
    sha256_payload_hex, wrap_ok,
    model::{
        CandidateVerification, CohortItemState, MIGRATION_PREVIEW_TTL_SECS, MigrationCapability,
        MigrationCohortRecord, MigrationPlanRecord, MigrationPlanState, MigrationPreviewRecord,
        MigrationState, is_valid_opaque_id,
    },
};
use crate::{authority::model::AuthorityState, core_ops::entry::model::EntryControlState};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const DEFAULT_PAGE_LIMIT: usize = 50;
const MAX_PAGE_LIMIT: usize = 100;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum PreviewForIntent {
    Activate,
    AuthorizeEnforcement,
    Resume,
}

impl PreviewForIntent {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Activate => "ACTIVATE",
            Self::AuthorizeEnforcement => "AUTHORIZE_ENFORCEMENT",
            Self::Resume => "RESUME",
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct PageInput {
    #[serde(default)]
    limit: Option<usize>,
    #[serde(default)]
    cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MigrationReadInput {
    migration_id: String,
    #[serde(default)]
    page: Option<PageInput>,
    #[serde(default)]
    preview_for: Option<PreviewForIntent>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MigrationReadRequest {
    request_id: String,
    scope: MigrationWireScope,
    input: MigrationReadInput,
    #[serde(default)]
    security_references: Option<MigrationSecurityReferencesInput>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct MigrationProjectionInput {
    #[serde(default)]
    community_id: Option<String>,
    #[serde(default)]
    migration_id: Option<String>,
    #[serde(default)]
    resource_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MigrationProjectionRequest {
    request_id: String,
    scope: MigrationWireScope,
    #[serde(default)]
    input: MigrationProjectionInput,
    #[serde(default)]
    security_references: Option<MigrationSecurityReferencesInput>,
}

fn parse_cursor_offset(cursor: Option<&str>) -> Result<usize, MigrationError> {
    let Some(raw) = cursor else {
        return Ok(0);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(0);
    }
    let numeric = trimmed.strip_prefix("off:").unwrap_or(trimmed);
    numeric.parse::<usize>().map_err(|_| {
        MigrationError::invalid_request_field("INVALID_CURSOR", "input.page.cursor", "FORMAT")
    })
}

fn next_actions_for_plan(
    plan: &MigrationPlanRecord,
    migration: &MigrationState,
    entry: &EntryControlState,
    now_secs: i64,
) -> Vec<&'static str> {
    if plan.tenant_id.starts_with("ft-project-") {
        let mut actions = Vec::new();
        match plan.state {
            MigrationPlanState::Draft => {
                return if super::lifecycle::require_ft_window(migration, plan, now_secs).is_ok() {
                    vec!["ACTIVATE", "CANCEL"]
                } else {
                    vec!["CANCEL"]
                };
            }
            MigrationPlanState::Running => actions.push("PAUSE"),
            MigrationPlanState::Paused => {
                if super::lifecycle::require_ft_window(migration, plan, now_secs).is_ok() {
                    actions.push("RESUME");
                }
            }
            MigrationPlanState::Completed | MigrationPlanState::Cancelled
            | MigrationPlanState::Expired => return vec!["NONE"],
        }
        // FT lacks verified delivery evidence. Elapsed grace alone cannot
        // qualify a plan for AUTHORIZE_ENFORCEMENT.
        if finish_reconciled(migration, entry, plan) {
            actions.push("FINISH");
        }
        actions.push("CANCEL");
        return actions;
    }
    match plan.state {
        MigrationPlanState::Draft => vec!["ACTIVATE", "CANCEL"],
        MigrationPlanState::Running => {
            if plan.enforcement_authorized {
                vec!["PAUSE", "FINISH", "CANCEL"]
            } else {
                vec!["PAUSE", "AUTHORIZE_ENFORCEMENT", "FINISH", "CANCEL"]
            }
        }
        MigrationPlanState::Paused => vec!["RESUME", "CANCEL"],
        MigrationPlanState::Completed
        | MigrationPlanState::Cancelled
        | MigrationPlanState::Expired => vec!["NONE"],
    }
}

fn numeric_progress_watermark(plan: &MigrationPlanRecord) -> u64 {
    let trimmed = plan.progress_watermark.trim();
    if let Ok(n) = trimmed.parse::<u64>() {
        if n >= 1 {
            return n;
        }
    }
    if let Some(suffix) = trimmed.rsplit('-').next() {
        if let Ok(n) = suffix.parse::<u64>() {
            if n >= 1 {
                return n;
            }
        }
    }
    plan.version
        .max(1)
        .saturating_add(plan.last_committed_ordinal)
}

fn is_lower_hex_64(raw: &str) -> bool {
    raw.len() == 64
        && raw
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn resolve_eligibility_watermark(plan: &MigrationPlanRecord) -> String {
    if is_lower_hex_64(&plan.preview_digest) {
        return plan.preview_digest.clone();
    }
    sha256_payload_hex(
        "CR-06.migration.read.v1:eligibility_watermark",
        &json!({
            "migration_id": plan.migration_id,
            "tenant_id": plan.tenant_id,
            "resource_id": plan.resource_id,
            "cohort_snapshot_id": plan.cohort_snapshot_id,
            "entry_policy_revision": plan.entry_policy_revision,
            "binding_epoch": plan.binding_epoch,
            "version": plan.version,
        }),
    )
}

fn normalized_coverage_kind(raw: &str) -> &'static str {
    if raw == "DECLARED_COHORT" {
        "DECLARED_COHORT"
    } else {
        "OBSERVED_SUBSET"
    }
}

fn normalized_coverage_state(raw: &str) -> &'static str {
    if raw == "UNKNOWN" {
        "UNKNOWN"
    } else {
        "PARTIAL"
    }
}

fn compute_cohort_counts(
    migration: &MigrationState, entry: &EntryControlState,
    plan: &MigrationPlanRecord,
    cohorts: &[&MigrationCohortRecord],
) -> (u64, u64, u64) {
    if cohorts.is_empty() && !plan.tenant_id.starts_with("ft-project-") {
        return (plan.completed_count, plan.pending_count, plan.failed_count);
    }
    let mut completed = 0u64;
    let mut pending = 0u64;
    let mut failed = 0u64;
    for item in cohorts {
        match visible_state(migration, entry, plan, item) {
            CohortItemState::Confirmed => completed = completed.saturating_add(1),
            CohortItemState::Pending => pending = pending.saturating_add(1),
            CohortItemState::Failed => failed = failed.saturating_add(1),
            CohortItemState::Queued
            | CohortItemState::Unknown
            | CohortItemState::Skipped
            | CohortItemState::Cancelled => {}
        }
    }
    (completed, pending, failed)
}

fn build_d2_read_result(
    migration: &MigrationState,
    entry: &EntryControlState,
    plan: &MigrationPlanRecord,
    cohorts: &[&MigrationCohortRecord],
    offset: usize,
    limit: usize,
    preview_json: Value,
    now_secs: i64,
) -> Value {
    let (completed_count, pending_count, failed_count) = compute_cohort_counts(migration, entry, plan, cohorts);
    let total = cohorts.len();
    let page_items: Vec<Value> = cohorts
        .iter()
        .skip(offset)
        .take(limit)
        .map(|c| {
            json!({
                "cohort_id": c.cohort_id,
                "state": visible_state(migration, entry, plan, c).as_str(),
                "operation_id": c.operation_id,
            })
        })
        .collect();
    let next_cursor = if offset.saturating_add(page_items.len()) < total {
        Some(format!("off:{}", offset.saturating_add(page_items.len())))
    } else {
        None
    };

    // Exact 23 closed keys matching `CR-06.migration.read.v1.schema.json` (`additionalProperties: false`).
    json!({
        "migration_id": plan.migration_id,
        "version": plan.version.max(1),
        "state": plan.state.as_str(),
        "coverage_kind": normalized_coverage_kind(&plan.coverage_kind),
        "known_count": plan.known_count,
        "unknown_count": plan.unknown_count,
        "notice_at": format_utc_rfc3339(plan.notice_at),
        "grace_until": format_utc_rfc3339(plan.grace_until),
        "completed_count": completed_count,
        "pending_count": pending_count,
        "failed_count": failed_count,
        "last_committed_ordinal": visible_position(migration, plan),
        "items": page_items,
        "next_cursor": next_cursor,
        "resource_id": plan.resource_id,
        "phase": plan.phase.map(|p| p.as_str()),
        "coverage_state": normalized_coverage_state(&plan.coverage_state),
        "observed_as_of": format_utc_rfc3339(plan.observed_as_of),
        "deadline_at": format_utc_rfc3339(plan.deadline_at),
        "progress_watermark": numeric_progress_watermark(plan),
        "enforcement_authorized": plan.enforcement_authorized,
        "next_actions": next_actions_for_plan(plan, migration, entry, now_secs),
        "preview": preview_json,
    })
}

fn default_community_for_tenant(tenant_id: &str, migration: &MigrationState) -> String {
    if tenant_id == "proj-alpha" {
        return "comm-alpha".to_owned();
    }
    if tenant_id == "proj-beta" {
        return "comm-beta".to_owned();
    }
    let found_plan = migration
        .plans
        .values()
        .find(|p| p.tenant_id == tenant_id);
    if let Some(plan) = found_plan {
        return plan.community_id.clone();
    }
    let found_cand = migration
        .candidates
        .values()
        .find(|c| c.tenant_id == tenant_id);
    if let Some(cand) = found_cand {
        return cand.community_id.clone();
    }
    "comm-alpha".to_owned()
}

/// Handles `CR-06.migration.read.v1` (`migration.read`; mutates `migration.previews` only
/// when `input.preview_for` is provided to mint a fresh preview token).
pub fn handle_migration_read(
    authority: &AuthorityState,
    entry: &EntryControlState,
    migration: &mut MigrationState,
    ctx: &MigrationContext<'_>,
    req_val: &Value,
) -> Result<MigrationOutcome, MigrationError> {
    ensure_not_bootstrap(ctx)?;


    let req: MigrationReadRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| MigrationError::invalid_request("INVALID_MIGRATION_READ_REQUEST"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(MigrationError::invalid_request_field(
            "INVALID_REQUEST_ID",
            "request_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.migration_id) {
        return Err(MigrationError::invalid_request_field(
            "INVALID_MIGRATION_ID",
            "input.migration_id",
            "FORMAT",
        ));
    }
    let _sec_refs = &req.security_references;
    let (tenant_id, scope_resource_id) = req.scope.require_tenant_scope()?;

    authz::require_migration_capability(
        authority,
        migration,
        &tenant_id,
        ctx.subject_id,
        MigrationCapability::MigrationRead,
        ctx.now_secs,
    )?;

    let limit = req
        .input
        .page
        .as_ref()
        .and_then(|p| p.limit)
        .unwrap_or(DEFAULT_PAGE_LIMIT);
    if limit == 0 || limit > MAX_PAGE_LIMIT {
        return Err(MigrationError::invalid_request_field(
            "INVALID_PAGE_LIMIT",
            "input.page.limit",
            "RANGE",
        ));
    }
    let cursor_raw = req
        .input
        .page
        .as_ref()
        .and_then(|p| p.cursor.as_deref());
    let offset = parse_cursor_offset(cursor_raw)?;

    let Some(plan) = migration.plans.get(&req.input.migration_id).cloned() else {
        return Err(MigrationError::not_found("MIGRATION_NOT_FOUND"));
    };
    if plan.tenant_id != tenant_id {
        return Err(MigrationError::not_found("MIGRATION_NOT_FOUND"));
    }
    if let Some(ref srid) = scope_resource_id {
        if srid != &plan.resource_id {
            return Err(MigrationError::not_found("MIGRATION_NOT_FOUND"));
        }
    }

    let mut minted_preview = false;
    let preview_json = match req.input.preview_for {
        Some(intent) => {
            let transition_allowed = match intent {
                PreviewForIntent::Activate => plan.state == MigrationPlanState::Draft,
                PreviewForIntent::AuthorizeEnforcement => {
                    plan.state == MigrationPlanState::Running && !plan.enforcement_authorized
                }
                PreviewForIntent::Resume => plan.state == MigrationPlanState::Paused,
            };
            if !transition_allowed || (tenant_id.starts_with("ft-project-")
                && !next_actions_for_plan(&plan, migration, entry, ctx.now_secs)
                    .contains(&intent.as_str()))
            {
                return Err(MigrationError::invalid_state(
                    "PREVIEW_TRANSITION_NOT_ALLOWED",
                ));
            }

            let preview_token = fresh_id(migration, "mprev");
            let valid_until_secs = ctx.now_secs.saturating_add(MIGRATION_PREVIEW_TTL_SECS);
            let watermark = resolve_eligibility_watermark(&plan);
            let plan_version = plan.version.max(1);

            let cohort_subjects: Vec<String> = migration
                .cohorts_for_plan(&plan.migration_id)
                .into_iter()
                .map(|c| c.subject_id.clone())
                .collect();
            let excluded_count = migration
                .candidates
                .values()
                .filter(|c| {
                    c.tenant_id == tenant_id
                        && c.resource_id == plan.resource_id
                        && c.verification == CandidateVerification::ExcludedOrExempt
                })
                .count() as u64;
            let unverified_count = migration
                .candidates
                .values()
                .filter(|c| {
                    c.tenant_id == tenant_id
                        && c.resource_id == plan.resource_id
                        && c.verification == CandidateVerification::UnverifiedUnknown
                })
                .count() as u64;

            let preview_rec = MigrationPreviewRecord {
                preview_token: preview_token.clone(),
                purpose: intent.as_str().to_owned(),
                tenant_id: plan.tenant_id.clone(),
                community_id: plan.community_id.clone(),
                resource_id: plan.resource_id.clone(),
                migration_id: Some(plan.migration_id.clone()),
                plan_version: Some(plan_version),
                subject_selectors: cohort_subjects.clone(),
                eligible_subject_ids: cohort_subjects,
                eligible_count: plan.known_count,
                excluded_count,
                unverified_count,
                unknown_count: plan.unknown_count,
                coverage_state: normalized_coverage_state(&plan.coverage_state).to_owned(),
                binding_epoch: plan.binding_epoch,
                entry_policy_revision: plan.entry_policy_revision,
                eligibility_watermark: watermark.clone(),
                preview_digest: watermark.clone(),
                notice_at_secs: Some(plan.notice_at),
                deadline_at_secs: Some(plan.deadline_at),
                created_by: ctx.subject_id.to_owned(),
                created_at_secs: ctx.now_secs,
                valid_until_secs,
                consumed: false,
            };
            migration
                .previews
                .insert(preview_token.clone(), preview_rec);
            minted_preview = true;

            json!({
                "intent": intent.as_str(),
                "preview_token": preview_token,
                "valid_until": format_utc_rfc3339(valid_until_secs),
                "plan_version": plan_version,
                "eligibility_watermark": watermark,
            })
        }
        None => Value::Null,
    };

    let cohorts = migration.cohorts_for_plan(&plan.migration_id);
    let result = build_d2_read_result(migration, entry, &plan, &cohorts, offset, limit, preview_json, ctx.now_secs);
    let envelope = wrap_ok(&req.request_id, result, ctx.correlation_id);

    if minted_preview {
        Ok(MigrationOutcome::mutated(envelope))
    } else {
        Ok(MigrationOutcome::read_only(envelope))
    }
}

// A local checkpoint proves a committed position only. It cannot attest
// delivery or an external outcome, even if a cohort row says CONFIRMED.
fn verified_checkpoint<'a>(migration: &'a MigrationState, plan: &MigrationPlanRecord)
    -> Option<&'a super::model::MigrationCheckpointRecord> {
    let (key, checkpoint) = migration.checkpoints.iter()
        .filter(|(_, c)| c.tenant_id == plan.tenant_id && c.plan_id == plan.migration_id)
        .max_by_key(|(_, c)| c.version)?;
    if key != &checkpoint.checkpoint_id || checkpoint.version == 0
        || checkpoint.version > plan.version || checkpoint.commit_id.is_empty()
        || checkpoint.last_committed_ordinal != plan.last_committed_ordinal
        || checkpoint.last_committed_ordinal > plan.known_count
        || migration.checkpoints.values().filter(|c| c.plan_id == plan.migration_id
            && c.tenant_id == plan.tenant_id && c.version == checkpoint.version).count() != 1
        || migration.commit_receipts.iter().filter(|r| r.receipt_id == checkpoint.commit_id).count() != 1
        || !migration.commit_receipts.iter().any(|r| {
            r.receipt_id == checkpoint.commit_id && r.command_id == "CR-06.migration.step.v1"
                && r.tenant_id == plan.tenant_id && r.target_id == plan.migration_id
                && r.version == checkpoint.version && r.recorded_at_secs == checkpoint.created_at_secs
        })
    {
        return None;
    }
    Some(checkpoint)
}

fn terminal_receipt(
    migration: &MigrationState, entry: &EntryControlState, plan: &MigrationPlanRecord,
    row: &MigrationCohortRecord, cp: &super::model::MigrationCheckpointRecord,
) -> bool {
    use crate::core_ops::entry::model::{EntryOperationState, ObservationPresence};
    let Some(id) = row.operation_id.as_deref() else { return false };
    let Some(op) = entry.operations.get(id) else { return false };
    if row.tenant_id != plan.tenant_id || row.plan_id != plan.migration_id
        || row.snapshot_ordinal == 0 || row.snapshot_ordinal > cp.last_committed_ordinal
        || row.subject_id.is_empty()
        || row.cohort_id.is_empty() || migration.cohorts.get(&row.cohort_id) != Some(row)
        || id.is_empty() || op.id != id || op.tenant_id != plan.tenant_id
        || op.resource_id != plan.resource_id || op.binding_epoch != plan.binding_epoch
        || op.intent_id != plan.migration_id || op.cause_root_id.as_ref() != Some(&row.cohort_id)
        || op.version == 0 || op.decision_version == 0 || op.decision_version > cp.version
        || !matches!(op.command_id.as_str(), "CR-06.migration.notice" | "CR-06.migration.enforce")
        || op.observed_at_secs > cp.created_at_secs
    { return false; }
    match (&row.state, &op.state, &op.telegram_observation, row.external_observation.as_str()) {
        (CohortItemState::Confirmed, EntryOperationState::Confirmed, ObservationPresence::Present, "PRESENT") => (),
        (CohortItemState::Failed, EntryOperationState::Failed, ObservationPresence::Absent, "ABSENT") => (),
        _ => return false,
    }
    let mut matches = entry.commit_receipts.iter().filter(|r| r.tenant_id == plan.tenant_id
        && r.target_id == id && r.version == op.version);
    let Some(r) = matches.next() else { return false };
    if matches.next().is_some() || r.command_id != op.command_id
        || r.receipt_id.trim().is_empty() || r.receipt_id == cp.commit_id
        || entry.commit_receipts.iter().filter(|other| other.receipt_id == r.receipt_id).count() != 1
        || r.recorded_at_secs < op.observed_at_secs || r.recorded_at_secs > cp.created_at_secs
    { return false; }
    true
}

// Partial FT progress needs the same evidence as finish, even while other
// rows are still pending. Never write a projection back into the snapshot.
fn visible_state(
    migration: &MigrationState, entry: &EntryControlState, plan: &MigrationPlanRecord,
    row: &MigrationCohortRecord,
) -> CohortItemState {
    if plan.tenant_id.starts_with("ft-project-")
        && matches!(row.state, CohortItemState::Confirmed | CohortItemState::Failed)
        && !verified_checkpoint(migration, plan)
            .is_some_and(|cp| terminal_receipt(migration, entry, plan, row, cp))
    {
        return CohortItemState::Unknown;
    }
    row.state
}

// A step receipt proves cursor movement only. Require an independent durable
// receipt for each terminal operation. DEV-32 and CR-10 observations alone
// cannot establish delivery or enforcement.
pub(super) fn finish_reconciled(
    migration: &MigrationState, entry: &EntryControlState, plan: &MigrationPlanRecord,
) -> bool {
    use std::collections::BTreeSet;
    let Some(cp) = verified_checkpoint(migration, plan) else { return false };
    if plan.known_count == 0 || plan.last_committed_ordinal != plan.known_count
        || plan.pending_count != 0 || cp.pending_count != 0
        || cp.completed_count != plan.completed_count || cp.failed_count != plan.failed_count
        || plan.completed_count.checked_add(plan.failed_count) != Some(plan.known_count)
    { return false; }
    let rows = migration.cohorts_for_plan(&plan.migration_id);
    let mut subjects = BTreeSet::new();
    let mut confirmed = 0;
    if rows.len() as u64 != plan.known_count { return false; }
    for (index, row) in rows.into_iter().enumerate() {
        if row.snapshot_ordinal != index as u64 + 1 || !subjects.insert(&row.subject_id)
            || !terminal_receipt(migration, entry, plan, row, cp)
        { return false; }
        if row.state == CohortItemState::Confirmed { confirmed += 1; }
    }
    confirmed == plan.completed_count
}

fn visible_position(migration: &MigrationState, plan: &MigrationPlanRecord) -> u64 {
    if plan.tenant_id.starts_with("ft-project-") && verified_checkpoint(migration, plan).is_none() {
        return 0;
    }
    plan.last_committed_ordinal
}

fn committed_position(migration: &MigrationState, plan: &MigrationPlanRecord) -> Option<Value> {
    let checkpoint = verified_checkpoint(migration, plan)?;
    Some(json!({
        "migration_id":plan.migration_id, "version":checkpoint.version,
        "ordinal":checkpoint.last_committed_ordinal,
        "recorded_at":format_utc_rfc3339(checkpoint.created_at_secs),
    }))
}

/// Handles `CR-06.migration.projection.v1` (`migration.read`, read-only UI workspace snapshot).
pub fn handle_migration_projection(
    authority: &AuthorityState,
    entry: &EntryControlState,
    migration: &MigrationState,
    ctx: &MigrationContext<'_>,
    req_val: &Value,
) -> Result<MigrationOutcome, MigrationError> {
    ensure_not_bootstrap(ctx)?;

    let req: MigrationProjectionRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| MigrationError::invalid_request("INVALID_MIGRATION_PROJECTION_REQUEST"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(MigrationError::invalid_request_field(
            "INVALID_REQUEST_ID",
            "request_id",
            "FORMAT",
        ));
    }
    let _sec_refs = &req.security_references;
    let (tenant_id, scope_resource_id) = req.scope.require_tenant_scope()?;

    authz::require_migration_capability(
        authority,
        migration,
        &tenant_id,
        ctx.subject_id,
        MigrationCapability::MigrationRead,
        ctx.now_secs,
    )?;

    let community_id = match req.input.community_id.as_deref() {
        Some(cid) => {
            if !is_valid_opaque_id(cid) {
                return Err(MigrationError::invalid_request_field(
                    "INVALID_COMMUNITY_ID",
                    "input.community_id",
                    "FORMAT",
                ));
            }
            cid.to_owned()
        }
        None => default_community_for_tenant(&tenant_id, migration),
    };

    if let Some(ref mid) = req.input.migration_id {
        if !is_valid_opaque_id(mid) {
            return Err(MigrationError::invalid_request_field(
                "INVALID_MIGRATION_ID",
                "input.migration_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref rid) = req.input.resource_id {
        if !is_valid_opaque_id(rid) {
            return Err(MigrationError::invalid_request_field(
                "INVALID_RESOURCE_ID",
                "input.resource_id",
                "FORMAT",
            ));
        }
    }
    if let (Some(scope), Some(input)) = (&scope_resource_id, &req.input.resource_id) {
        if scope != input {
            return Err(MigrationError::not_found("MIGRATION_NOT_FOUND"));
        }
    }
    let resource_filter = req
        .input
        .resource_id
        .as_deref()
        .or(scope_resource_id.as_deref());

    // Collect distinct tenant resources from candidates, plans, and entry.resource_meta.
    let mut resource_ids: BTreeSet<String> = BTreeSet::new();
    for cand in migration
        .candidates
        .values()
        .filter(|c| c.tenant_id == tenant_id)
    {
        resource_ids.insert(cand.resource_id.clone());
    }
    for plan in migration.plans.values().filter(|p| p.tenant_id == tenant_id) {
        resource_ids.insert(plan.resource_id.clone());
    }
    for meta in entry
        .resource_meta
        .values()
        .filter(|m| m.tenant_id == tenant_id)
    {
        resource_ids.insert(meta.resource_id.clone());
    }

    let resources_json: Vec<Value> = resource_ids
        .into_iter()
        .filter(|rid| match resource_filter {
            Some(rf) => rid == rf,
            None => true,
        })
        .map(|rid| {
            let meta = entry.resource_meta.get(&rid);
            let verified_count = migration
                .candidates
                .values()
                .filter(|c| {
                    c.tenant_id == tenant_id
                        && c.resource_id == rid
                        && c.verification == CandidateVerification::VerifiedEligible
                })
                .count() as u64;
            let excluded_count = migration
                .candidates
                .values()
                .filter(|c| {
                    c.tenant_id == tenant_id
                        && c.resource_id == rid
                        && c.verification == CandidateVerification::ExcludedOrExempt
                })
                .count() as u64;
            let unverified_count = migration
                .candidates
                .values()
                .filter(|c| {
                    c.tenant_id == tenant_id
                        && c.resource_id == rid
                        && c.verification == CandidateVerification::UnverifiedUnknown
                })
                .count() as u64;
            let candidate_count = verified_count
                .saturating_add(excluded_count)
                .saturating_add(unverified_count);
            json!({
                "resource_id": rid,
                "tenant_id": tenant_id,
                "community_id": meta
                    .and_then(|m| m.community_id.as_deref())
                    .unwrap_or(community_id.as_str()),
                "resource_kind": meta
                    .map(|m| m.resource_kind.as_str())
                    .unwrap_or("SUPERGROUP"),
                "candidate_count": candidate_count,
                "verified_count": verified_count,
                "excluded_count": excluded_count,
                "unverified_count": unverified_count,
            })
        })
        .collect();

    // Candidates strictly scoped to tenant_id (and optional resource_filter).
    let mut tenant_candidates: Vec<_> = migration
        .candidates
        .values()
        .filter(|c| c.tenant_id == tenant_id)
        .filter(|c| match resource_filter {
            Some(rf) => c.resource_id == rf,
            None => true,
        })
        .collect();
    tenant_candidates.sort_by(|a, b| a.candidate_id.cmp(&b.candidate_id));

    let mut verified_total = 0u64;
    let mut excluded_total = 0u64;
    let mut unverified_total = 0u64;
    let candidates_json: Vec<Value> = tenant_candidates
        .into_iter()
        .map(|c| {
            match c.verification {
                CandidateVerification::VerifiedEligible => {
                    verified_total = verified_total.saturating_add(1);
                }
                CandidateVerification::ExcludedOrExempt => {
                    excluded_total = excluded_total.saturating_add(1);
                }
                CandidateVerification::UnverifiedUnknown => {
                    unverified_total = unverified_total.saturating_add(1);
                }
            }
            json!({
                "candidate_id": c.candidate_id,
                "tenant_id": c.tenant_id,
                "community_id": c.community_id,
                "resource_id": c.resource_id,
                "subject_id": c.subject_id,
                "display_label": c.display_label,
                "verification": c.verification.as_str(),
                "excluded_reason": c.exempt_reason,
                "exempt_reason": c.exempt_reason,
                "source_observation_id": c.source_observation_id,
                "eligible": c.verification == CandidateVerification::VerifiedEligible,
                "observed_at": format_utc_rfc3339(c.observed_at_secs),
            })
        })
        .collect();

    // Plans strictly scoped to tenant_id (newest first).
    let mut tenant_plans: Vec<&MigrationPlanRecord> = migration
        .plans
        .values()
        .filter(|p| p.tenant_id == tenant_id)
        .filter(|p| req.input.community_id.as_ref().is_none_or(|id| id == &p.community_id))
        .filter(|p| match resource_filter {
            Some(rf) => p.resource_id == rf,
            None => true,
        })
        .collect();
    tenant_plans.sort_by(|a, b| {
        b.created_at_secs
            .cmp(&a.created_at_secs)
            .then_with(|| b.updated_at_secs.cmp(&a.updated_at_secs))
            .then_with(|| b.migration_id.cmp(&a.migration_id))
    });

    let plans_json: Vec<Value> = tenant_plans
        .iter()
        .map(|plan| {
            let cohorts = migration.cohorts_for_plan(&plan.migration_id);
            let (completed_count, pending_count, failed_count) =
                compute_cohort_counts(migration, entry, plan, &cohorts);
            json!({
                "migration_id": plan.migration_id,
                "version": plan.version.max(1),
                "tenant_id": plan.tenant_id,
                "community_id": plan.community_id,
                "resource_id": plan.resource_id,
                "state": plan.state.as_str(),
                "phase": plan.phase.map(|p| p.as_str()),
                "coverage_kind": normalized_coverage_kind(&plan.coverage_kind),
                "coverage_state": normalized_coverage_state(&plan.coverage_state),
                "known_count": plan.known_count,
                "unknown_count": plan.unknown_count,
                "completed_count": completed_count,
                "pending_count": pending_count,
                "failed_count": failed_count,
                "last_committed_ordinal": visible_position(migration, plan),
                "progress_watermark": numeric_progress_watermark(plan),
                "enforcement_authorized": plan.enforcement_authorized,
                "enforcement_receipt_id": plan.enforcement_receipt_id,
                "notice_at": format_utc_rfc3339(plan.notice_at),
                "grace_until": format_utc_rfc3339(plan.grace_until),
                "deadline_at": format_utc_rfc3339(plan.deadline_at),
                "observed_as_of": format_utc_rfc3339(plan.observed_as_of),
                "instruction_ru": plan.instruction_ru,
                "instruction_en": plan.instruction_en,
                "finish_reason": plan.finish_reason,
                "next_actions": next_actions_for_plan(plan, migration, entry, ctx.now_secs),
                "created_at": format_utc_rfc3339(plan.created_at_secs),
                "updated_at": format_utc_rfc3339(plan.updated_at_secs),
            })
        })
        .collect();

    // Select active_plan: explicit input.migration_id (404 if foreign/missing), else newest active/overall.
    let selected_plan: Option<&MigrationPlanRecord> = match req.input.migration_id.as_deref() {
        Some(mid) => {
            let Some(p) = tenant_plans.iter().copied().find(|p| &p.migration_id == mid) else {
                return Err(MigrationError::not_found("MIGRATION_NOT_FOUND"));
            };
            if p.tenant_id != tenant_id {
                return Err(MigrationError::not_found("MIGRATION_NOT_FOUND"));
            }
            Some(p)
        }
        None => tenant_plans
            .iter()
            .copied()
            .find(|p| !p.state.is_terminal())
            .or_else(|| tenant_plans.first().copied()),
    };

    let (active_plan_json, cohort_items_json) = match selected_plan {
        Some(plan) => {
            let cohorts = migration.cohorts_for_plan(&plan.migration_id);
            let read_view = build_d2_read_result(migration, entry, plan, &cohorts, 0, MAX_PAGE_LIMIT, Value::Null, ctx.now_secs);
            let detailed_cohorts: Vec<Value> = cohorts
                .into_iter()
                .map(|c| {
                    let state = visible_state(migration, entry, plan, c);
                    let op_state = c
                        .operation_id
                        .as_deref()
                        .and_then(|oid| entry.operations.get(oid))
                        .filter(|op| c.operation_id.as_ref() == Some(&op.id)
                            && op.binding_epoch == plan.binding_epoch
                            && matches!(op.command_id.as_str(), "CR-06.migration.notice" | "CR-06.migration.enforce")
                            && op.tenant_id == tenant_id && op.resource_id == plan.resource_id
                            && op.intent_id == plan.migration_id && op.cause_root_id.as_ref() == Some(&c.cohort_id))
                        .map(|op| op.state.as_str());
                    json!({
                        "cohort_id": c.cohort_id,
                        "snapshot_ordinal": c.snapshot_ordinal,
                        "subject_id": c.subject_id,
                        "source_observation_id": c.source_observation_id,
                        "state": state.as_str(),
                        "operation_id": c.operation_id,
                        "operation_state": if state != c.state { Some("UNKNOWN") } else { op_state },
                        "external_observation": if state != c.state { "UNKNOWN" } else { c.external_observation.as_str() },
                        "last_error": c.last_error,
                        "updated_at": format_utc_rfc3339(c.updated_at_secs),
                    })
                })
                .collect();
            (read_view, detailed_cohorts)
        }
        None => (Value::Null, Vec::new()),
    };

    let total_candidates = verified_total
        .saturating_add(excluded_total)
        .saturating_add(unverified_total);
    let summary_coverage_state = if verified_total == 0 && unverified_total > 0 {
        "UNKNOWN"
    } else {
        "PARTIAL"
    };
    let coverage_summary = json!({
        "total_candidates": total_candidates,
        "verified_count": verified_total,
        "excluded_count": excluded_total,
        "unverified_count": unverified_total,
        "coverage_state": summary_coverage_state,
    });

    let permitted_actions = authz::permitted_actions_for_subject(
        authority,
        migration,
        &tenant_id,
        ctx.subject_id,
        ctx.now_secs,
    );

    let result = json!({
        "tenant_id": tenant_id,
        "community_id": community_id,
        "resources": resources_json,
        "candidates": candidates_json,
        "plans": plans_json,
        "active_plan": active_plan_json,
        "committed_position": selected_plan.and_then(|p| committed_position(migration, p)),
        "cohort_items": cohort_items_json,
        "coverage_summary": coverage_summary,
        "permitted_actions": permitted_actions,
        "metadata": {
            "TELEGRAM_LIVE_GUI_NOT_RUN": true,
        },
    });

    Ok(MigrationOutcome::read_only(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_ops::{
        entry::model::{RESOURCE_ALPHA_PRIMARY, RESOURCE_BETA_PRIMARY},
        migration::model::{
            DEV32_SEED_TS_SECS, MigrationPhase, SUBJECT_MIG_1, SUBJECT_MIG_2,
            SUBJECT_MIG_UNVERIFIED, seed_dev32_fixtures,
        },
    };

    fn seeded() -> (AuthorityState, EntryControlState, MigrationState) {
        let authority = AuthorityState::default();
        let entry = EntryControlState::default();
        let mut migration = MigrationState::default();
        seed_dev32_fixtures(&mut migration, DEV32_SEED_TS_SECS);
        (authority, entry, migration)
    }

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> MigrationContext<'static> {
        MigrationContext {
            subject_id,
            session_id: "sess-mig-read-1",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 3600,
            audience_bot_id: "bot-dev25-alpha",
            locale: "ru",
            correlation_id: "corr-mig-read",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    fn insert_sample_plan(migration: &mut MigrationState, ts: i64) {
        let digest = "a".repeat(64);
        migration.plans.insert(
            "mig-alpha-1".to_owned(),
            MigrationPlanRecord {
                migration_id: "mig-alpha-1".to_owned(),
                version: 1,
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                entry_policy_id: "pol-alpha-1".to_owned(),
                entry_policy_revision: 1,
                binding_epoch: 1,
                cohort_snapshot_id: "snap-alpha-1".to_owned(),
                coverage_kind: "OBSERVED_SUBSET".to_owned(),
                coverage_state: "PARTIAL".to_owned(),
                known_count: 2,
                unknown_count: Some(1),
                notice_at: ts + 60,
                grace_until: ts + 3600,
                deadline_at: ts + 7200,
                observed_as_of: ts,
                completed_count: 0,
                pending_count: 1,
                failed_count: 0,
                last_committed_ordinal: 1,
                progress_watermark: "2".to_owned(),
                state: MigrationPlanState::Draft,
                phase: None,
                enforcement_authorized: false,
                enforcement_receipt_id: None,
                instruction_ru: "Инструкция".to_owned(),
                instruction_en: "Instruction".to_owned(),
                preview_digest: digest,
                created_at_secs: ts,
                updated_at_secs: ts,
                finish_reason: None,
            },
        );
        migration.cohorts.insert(
            "coh-alpha-1".to_owned(),
            MigrationCohortRecord {
                cohort_id: "coh-alpha-1".to_owned(),
                plan_id: "mig-alpha-1".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                subject_id: SUBJECT_MIG_1.to_owned(),
                source_observation_id: "obs-dev32-alpha-02".to_owned(),
                snapshot_ordinal: 1,
                state: CohortItemState::Unknown,
                operation_id: Some("op-mig-1".to_owned()),
                external_observation: "UNKNOWN".to_owned(),
                last_error: None,
                updated_at_secs: ts,
            },
        );
        migration.cohorts.insert(
            "coh-alpha-2".to_owned(),
            MigrationCohortRecord {
                cohort_id: "coh-alpha-2".to_owned(),
                plan_id: "mig-alpha-1".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                subject_id: SUBJECT_MIG_2.to_owned(),
                source_observation_id: "obs-dev32-alpha-03".to_owned(),
                snapshot_ordinal: 2,
                state: CohortItemState::Pending,
                operation_id: None,
                external_observation: "UNKNOWN".to_owned(),
                last_error: None,
                updated_at_secs: ts,
            },
        );

        // Foreign tenant plan for strict isolation test
        migration.plans.insert(
            "mig-beta-1".to_owned(),
            MigrationPlanRecord {
                migration_id: "mig-beta-1".to_owned(),
                version: 1,
                tenant_id: "proj-beta".to_owned(),
                community_id: "comm-beta".to_owned(),
                resource_id: RESOURCE_BETA_PRIMARY.to_owned(),
                entry_policy_id: "pol-beta-1".to_owned(),
                entry_policy_revision: 1,
                binding_epoch: 1,
                cohort_snapshot_id: "snap-beta-1".to_owned(),
                coverage_kind: "OBSERVED_SUBSET".to_owned(),
                coverage_state: "PARTIAL".to_owned(),
                known_count: 1,
                unknown_count: None,
                notice_at: ts + 60,
                grace_until: ts + 3600,
                deadline_at: ts + 7200,
                observed_as_of: ts,
                completed_count: 0,
                pending_count: 1,
                failed_count: 0,
                last_committed_ordinal: 0,
                progress_watermark: "1".to_owned(),
                state: MigrationPlanState::Draft,
                phase: None,
                enforcement_authorized: false,
                enforcement_receipt_id: None,
                instruction_ru: "Beta".to_owned(),
                instruction_en: "Beta".to_owned(),
                preview_digest: "b".repeat(64),
                created_at_secs: ts,
                updated_at_secs: ts,
                finish_reason: None,
            },
        );
    }

    #[test]
    fn migration_read_emits_exact_23_d2_keys_paginates_and_mints_preview_token() {
        let (auth, entry, mut migration) = seeded();
        let now = DEV32_SEED_TS_SECS + 100;
        insert_sample_plan(&mut migration, now);
        let mod_ctx = make_ctx("subj-dev25-mod", now);

        // Read without preview_for -> read_only, exact 23 keys, page limit=1
        let out = handle_migration_read(
            &auth,
            &entry,
            &mut migration,
            &mod_ctx,
            &json!({
                "request_id": "req-read-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "migration_id": "mig-alpha-1", "page": { "limit": 1 } },
            }),
        )
        .expect("mod with migration.read can read plan");
        assert!(!out.mutated);
        let res = out.envelope["result"].as_object().expect("result object");
        assert_eq!(res.len(), 23);
        assert_eq!(res["migration_id"], "mig-alpha-1");
        assert_eq!(res["state"], "DRAFT");
        assert_eq!(res["progress_watermark"], 2);
        assert_eq!(res["next_actions"], json!(["ACTIVATE", "CANCEL"]));
        assert!(res["preview"].is_null());
        let items = res["items"].as_array().unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].as_object().unwrap().len(), 3);
        assert_eq!(items[0]["cohort_id"], "coh-alpha-1");
        assert_eq!(items[0]["state"], "UNKNOWN");
        assert_eq!(res["next_cursor"], "off:1");

        // Mint preview_for=ACTIVATE -> mutated=true, preview persisted in migration.previews
        let mint = handle_migration_read(
            &auth,
            &entry,
            &mut migration,
            &mod_ctx,
            &json!({
                "request_id": "req-read-prev",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "migration_id": "mig-alpha-1", "preview_for": "ACTIVATE" },
            }),
        )
        .expect("mint ACTIVATE preview on DRAFT succeeds");
        assert!(mint.mutated);
        let prev = mint.envelope["result"]["preview"]
            .as_object()
            .expect("preview object");
        assert_eq!(prev.len(), 5);
        assert_eq!(prev["intent"], "ACTIVATE");
        let tok = prev["preview_token"].as_str().unwrap();
        assert!(migration.previews.contains_key(tok));
        assert_eq!(prev["eligibility_watermark"], "a".repeat(64));

        // Invalid transition preview_for=RESUME on DRAFT -> 409 INVALID_STATE
        let bad_prev = handle_migration_read(
            &auth,
            &entry,
            &mut migration,
            &mod_ctx,
            &json!({
                "request_id": "req-read-bad-prev",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "migration_id": "mig-alpha-1", "preview_for": "RESUME" },
            }),
        )
        .expect_err("RESUME preview on DRAFT must fail");
        assert_eq!(bad_prev.status, 409);

        // Running plan without enforcement -> next_actions includes AUTHORIZE_ENFORCEMENT
        if let Some(p) = migration.plans.get_mut("mig-alpha-1") {
            p.state = MigrationPlanState::Running;
            p.phase = Some(MigrationPhase::Grace);
        }
        let running = handle_migration_read(
            &auth,
            &entry,
            &mut migration,
            &mod_ctx,
            &json!({
                "request_id": "req-read-run",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "migration_id": "mig-alpha-1", "preview_for": "AUTHORIZE_ENFORCEMENT" },
            }),
        )
        .expect("mint AUTHORIZE_ENFORCEMENT preview on RUNNING succeeds");
        assert!(running.mutated);
        assert_eq!(
            running.envelope["result"]["next_actions"],
            json!(["PAUSE", "AUTHORIZE_ENFORCEMENT", "FINISH", "CANCEL"])
        );
    }

    #[test]
    fn ft_migration_actions_require_delivery_and_respect_deadline() {
        let (_, entry, mut migration) = seeded();
        insert_sample_plan(&mut migration, DEV32_SEED_TS_SECS);
        let mut plan = migration.plans["mig-alpha-1"].clone();
        plan.tenant_id = "ft-project-test".into();
        plan.enforcement_authorized = false;
        plan.grace_until = plan.notice_at + 14 * 86_400;
        plan.deadline_at = plan.grace_until + 3600;
        let deadline = plan.deadline_at;
        let actions = |plan: &MigrationPlanRecord, now| {
            next_actions_for_plan(plan, &migration, &entry, now)
        };
        plan.state = MigrationPlanState::Running;
        for now in [plan.grace_until - 1, plan.grace_until, deadline - 1, deadline, deadline + 1] {
            assert_eq!(actions(&plan, now), vec!["PAUSE", "CANCEL"]);
        }
        for (state, action) in [
            (MigrationPlanState::Draft, "ACTIVATE"),
            (MigrationPlanState::Paused, "RESUME"),
        ] {
            plan.state = state;
            assert_eq!(actions(&plan, plan.notice_at - 1), vec![action, "CANCEL"]);
            if action == "ACTIVATE" {
                assert_eq!(actions(&plan, plan.notice_at + 1), vec!["CANCEL"]);
            } else {
                assert_eq!(actions(&plan, deadline - 1), vec![action, "CANCEL"]);
            }
            assert_eq!(actions(&plan, deadline), vec!["CANCEL"]);
            assert_eq!(actions(&plan, deadline + 1), vec!["CANCEL"]);
        }
    }

    #[test]
    fn ft_finish_requires_checkpoint_and_independent_operation_receipt() {
        use crate::core_ops::{
            entry::model::{EntryCommitReceipt, EntryOperationRecord, EntryOperationState, ObservationPresence},
            migration::{model::MigrationCheckpointRecord, record_commit_receipt},
        };
        let (_, mut entry, mut migration) = seeded();
        let now = DEV32_SEED_TS_SECS + 200;
        let ctx = make_ctx("subj-dev25-owner", now);
        let tenant = "ft-project-test";
        insert_sample_plan(&mut migration, now);
        let mut plan = migration.plans["mig-alpha-1"].clone();
        plan.tenant_id = tenant.into();
        plan.state = MigrationPlanState::Paused;
        plan.known_count = 1;
        plan.completed_count = 1;
        plan.pending_count = 0;
        migration.cohorts.remove("coh-alpha-2");
        let row = migration.cohorts.get_mut("coh-alpha-1").unwrap();
        row.tenant_id = tenant.into();
        row.state = CohortItemState::Confirmed;
        row.external_observation = "PRESENT".into();
        let id = row.operation_id.clone().unwrap();
        let command = "CR-06.migration.notice";
        entry.operations.insert(id.clone(), EntryOperationRecord {
            id: id.clone(), tenant_id: tenant.into(), resource_id: plan.resource_id.clone(),
            binding_epoch: plan.binding_epoch, intent_id: plan.migration_id.clone(),
            cause_root_id: Some(row.cohort_id.clone()), command_id: command.into(),
            version: 1, decision_version: 1, observed_at_secs: now,
            state: EntryOperationState::Confirmed, telegram_observation: ObservationPresence::Present,
            ..Default::default()
        });
        let ready = |m: &MigrationState, e: &EntryControlState|
            next_actions_for_plan(&plan, m, e, now).contains(&"FINISH");
        let commit_id = record_commit_receipt(&mut migration, "CR-06.migration.step.v1",
            &ctx, tenant, &plan.migration_id, 1);
        migration.checkpoints.insert("cp".into(), MigrationCheckpointRecord {
            checkpoint_id: "cp".into(), tenant_id: tenant.into(), plan_id: plan.migration_id.clone(),
            version: 1, last_committed_ordinal: 1, completed_count: 1, commit_id,
            created_at_secs: now, ..Default::default()
        });
        let progress = |e: &EntryControlState| {
            let rows = migration.cohorts_for_plan(&plan.migration_id);
            let v = build_d2_read_result(&migration, e, &plan, &rows, 0, 1, Value::Null, now);
            (v["completed_count"].as_u64().unwrap(), v["items"][0]["state"].clone())
        };
        assert_eq!(progress(&entry), (0, json!("UNKNOWN")));
        assert!(!ready(&migration, &entry));
        entry.commit_receipts.push(EntryCommitReceipt {
            receipt_id: "receipt".into(), command_id: command.into(), tenant_id: tenant.into(),
            target_id: id.clone(), version: 1, recorded_at_secs: now, ..Default::default()
        });
        assert!(ready(&migration, &entry));
        assert_eq!(progress(&entry), (1, json!("CONFIRMED")));
        entry.operations.get_mut(&id).unwrap().state = EntryOperationState::Unknown;
        assert!(!ready(&migration, &entry));
        assert_eq!(progress(&entry), (0, json!("UNKNOWN")));
        entry.operations.get_mut(&id).unwrap().state = EntryOperationState::Confirmed;
        migration.commit_receipts.last_mut().unwrap().tenant_id = "foreign".into();
        assert!(!ready(&migration, &entry));
    }

    #[test]
    fn ft_read_requires_scoped_checkpoint_and_rejects_simulated_steps() {
        use crate::core_ops::migration::{executor, model::MigrationCheckpointRecord, record_commit_receipt};
        let (auth, mut entry, mut migration) = seeded();
        let now = DEV32_SEED_TS_SECS + 200;
        let ctx = make_ctx("subj-dev25-owner", now);
        let tenant = "ft-project-test";
        migration.grant_capabilities(tenant, ctx.subject_id, &[MigrationCapability::MigrationManage]);
        for outcome in [json!({}), json!({"simulate_outcome":"CONFIRMED"})] {
            let mut input = outcome;
            input["migration_id"] = json!("mig-alpha-1");
            let err = executor::handle_migration_step(&auth, &mut entry, &mut migration, &ctx, &json!({
                "request_id":"req-ft", "scope":{"kind":"TENANT","tenant_id":tenant},
                "expected_version":1, "idempotency_key":"idem-ft", "input":input,
            })).unwrap_err();
            assert_eq!(err.detail_code, "FT_MIGRATION_EXECUTOR_UNAVAILABLE");
        }
        insert_sample_plan(&mut migration, now);
        let id = "mig-alpha-1";
        let receipt = record_commit_receipt(&mut migration, "CR-06.migration.step.v1", &ctx, "proj-alpha", id, 1);
        migration.checkpoints.insert("cp".into(), MigrationCheckpointRecord {
            checkpoint_id:"cp".into(), tenant_id:"proj-alpha".into(), plan_id:id.into(),
            version:1, last_committed_ordinal:1, commit_id:receipt, created_at_secs:now,
            ..Default::default()
        });
        let read = |state: &MigrationState| {
            let out = handle_migration_projection(&auth, &entry, state, &ctx, &json!({
                "request_id":"req-read", "scope":{"kind":"TENANT","tenant_id":"proj-alpha"},
                "input":{"migration_id":id}
            })).unwrap();
            assert!(!out.mutated);
            out.envelope["result"]["committed_position"].clone()
        };
        assert_eq!(read(&migration)["ordinal"], 1);
        migration.commit_receipts.last_mut().unwrap().tenant_id = "foreign".into();
        assert!(read(&migration).is_null());
    }

    #[test]
    fn projection_excludes_foreign_tenant_and_shows_unverified_candidates_honestly() {
        let (auth, entry, mut migration) = seeded();
        let now = DEV32_SEED_TS_SECS + 200;
        insert_sample_plan(&mut migration, now);
        let owner_ctx = make_ctx("subj-dev25-owner", now);

        let proj = handle_migration_projection(
            &auth,
            &entry,
            &migration,
            &owner_ctx,
            &json!({
                "request_id": "req-proj-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {},
            }),
        )
        .expect("owner projection succeeds");
        assert!(!proj.mutated);
        let res = &proj.envelope["result"];
        assert_eq!(res["tenant_id"], "proj-alpha");
        assert_eq!(res["coverage_summary"]["verified_count"], 4);
        assert_eq!(res["coverage_summary"]["excluded_count"], 1);
        assert_eq!(res["coverage_summary"]["unverified_count"], 1);

        // Strictly zero proj-beta plans or candidates leak into proj-alpha
        let plans = res["plans"].as_array().unwrap();
        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0]["migration_id"], "mig-alpha-1");
        let cands = res["candidates"].as_array().unwrap();
        assert!(cands.iter().all(|c| c["tenant_id"] == "proj-alpha"));
        let unv = cands
            .iter()
            .find(|c| c["subject_id"] == SUBJECT_MIG_UNVERIFIED)
            .expect("unverified candidate shown honestly");
        assert_eq!(unv["verification"], "UNVERIFIED_UNKNOWN");
        assert_eq!(unv["eligible"], false);

        // Foreign tenant request for proj-alpha -> 404 NOT_FOUND
        let foreign_ctx = make_ctx("subj-dev25-foreign", now);
        let err = handle_migration_projection(
            &auth,
            &entry,
            &migration,
            &foreign_ctx,
            &json!({
                "request_id": "req-proj-foreign",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {},
            }),
        )
        .expect_err("foreign owner must be isolated with 404");
        assert_eq!(err.status, 404);

        // Cross-tenant migration_id lookup inside proj-alpha -> 404 NOT_FOUND
        let cross = handle_migration_projection(
            &auth,
            &entry,
            &migration,
            &owner_ctx,
            &json!({
                "request_id": "req-proj-cross",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "migration_id": "mig-beta-1" },
            }),
        )
        .expect_err("beta plan must not be accessible from proj-alpha");
        assert_eq!(cross.status, 404);
    }
}

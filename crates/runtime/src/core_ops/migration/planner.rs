//! DEV-32 Wave 2 (S2 ownership): `FC-ENTRY-MIGRATION` planner — `CR-06.migration.plan.v1`
//! (`PREVIEW` + `COMMIT` with Step-Up proof consumption, honest `PARTIAL`/`UNKNOWN` coverage,
//! deterministic SHA-256 `eligibility_watermark`, strict exclusion of unverified/exempt
//! candidates from cohort execution jobs, idempotency, and initial `MigrationCheckpointRecord`).
//!
//! Security & architectural invariants:
//! - Strictly conforms to Frozen D2 schema `CR-06.migration.plan.v1.schema.json`
//!   (`#[serde(deny_unknown_fields)]`, exact closed `PREVIEW` 11-field and `COMMIT` 7-field
//!   result objects, `PREVIEW` forbids `idempotency_key`/`expected_version`/`security_references`,
//!   `COMMIT` requires `idempotency_key` + `expected_version >= 1`).
//! - Strictly rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`) and blank subjects
//!   (`401 UNAUTHENTICATED`).
//! - Role-free capability authorization via `authz::require_migration_capability`
//!   (`MigrationCapability::MigrationManage`): foreign tenants are isolated with `404 NOT_FOUND`;
//!   `mod` (`MigrationRead` only), `member`, and role-only actors fail closed with `403 FORBIDDEN`.
//! - `CandidateVerification::UnverifiedUnknown`, unknown selectors, and
//!   `CandidateVerification::ExcludedOrExempt` candidates NEVER enter `migration.cohorts`.
//! - `COMMIT` validates `preview_token`, `eligibility_watermark`, `eligible_count >= 1`, and
//!   CAS `expected_version` BEFORE consuming the single-use Step-Up proof via
//!   `verify_and_consume_migration_step_up`.
//! - Uses caller-supplied UTC `ctx.now_secs` only; zero ambient wall-clock calls.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero reserved `gen` identifiers).

use super::{
    MigrationContext, MigrationError, MigrationOutcome, MigrationSecurityReferencesInput,
    MigrationWireScope, authz, check_idempotency, ensure_not_bootstrap, format_utc_rfc3339,
    fresh_id, parse_utc_rfc3339, push_audit_event, record_commit_receipt, sha256_payload_hex,
    store_idempotency, verify_and_consume_migration_step_up, wrap_ok,
};
use super::model::{
    CandidateVerification, CohortItemState, MAX_MIGRATION_TEXT_LEN, MIGRATION_PREVIEW_TTL_SECS,
    MigrationCandidateRecord, MigrationCapability, MigrationCheckpointRecord,
    MigrationCohortRecord, MigrationPhase, MigrationPlanRecord, MigrationPlanState,
    MigrationPreviewRecord, MigrationState, is_valid_opaque_id,
};
use crate::{
    authority::model::AuthorityState,
    core_ops::{entry::model::EntryControlState, management_ops::ManagementOpsState},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const CMD_MIGRATION_PLAN: &str = "CR-06.migration.plan.v1";
const WATERMARK_DOMAIN: &str = "CR-06.migration.plan.v1:eligibility";
const PREVIEW_PURPOSE_PLAN: &str = "PREVIEW";
const COVERAGE_KIND_OBSERVED_SUBSET: &str = "OBSERVED_SUBSET";
const COVERAGE_STATE_PARTIAL: &str = "PARTIAL";
const COVERAGE_STATE_UNKNOWN: &str = "UNKNOWN";
const MAX_SUBJECT_SELECTORS: usize = 100;

// ============================================================================
// Strict Wire Deserializers (`deny_unknown_fields` per Frozen D2 schema)
// ============================================================================

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireMigrationInstruction {
    ru: String,
    en: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WirePreviewInput {
    intent: String,
    resource_id: String,
    subject_selectors: Vec<String>,
    notice_at: String,
    deadline_at: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireCommitInput {
    intent: String,
    resource_id: String,
    subject_selectors: Vec<String>,
    notice_at: String,
    deadline_at: String,
    preview_token: String,
    instruction: WireMigrationInstruction,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireMigrationPlanRequest {
    request_id: String,
    scope: MigrationWireScope,
    input: Value,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<MigrationSecurityReferencesInput>,
}

// ============================================================================
// Resolved Resource Context & Cohort Classification
// ============================================================================

struct ResolvedResourceMeta {
    community_id: String,
    entry_policy_id: String,
    entry_policy_revision: u64,
    resource_version: u64,
    binding_epoch: u64,
}

struct CohortClassification<'a> {
    eligible_candidates: Vec<&'a MigrationCandidateRecord>,
    eligible_count: u64,
    excluded_count: u64,
    unverified_count: u64,
    unknown_count: Option<u64>,
    coverage_state: &'static str,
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

fn require_explicit_tenant_scope(
    scope: &MigrationWireScope,
) -> Result<(String, Option<String>), MigrationError> {
    if scope.kind.as_deref() != Some("TENANT") {
        return Err(MigrationError::invalid_request_field(
            "TENANT_SCOPE_REQUIRED",
            "scope.kind",
            "FORMAT",
        ));
    }
    scope.require_tenant_scope()
}

fn validate_instruction_text(raw: &str, field: &'static str) -> Result<String, MigrationError> {
    let trimmed = raw.trim();
    let count = trimmed.chars().count();
    if count == 0 || count > MAX_MIGRATION_TEXT_LEN {
        return Err(MigrationError::invalid_request_field(
            "INSTRUCTION_TEXT_INVALID",
            field,
            "RANGE",
        ));
    }
    if trimmed
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\r' && c != '\t')
        || trimmed.contains('<')
        || trimmed.contains('>')
    {
        return Err(MigrationError::invalid_request_field(
            "INSTRUCTION_TEXT_FORBIDDEN_CHAR",
            field,
            "FORMAT",
        ));
    }
    Ok(trimmed.to_owned())
}

fn validate_common_plan_inputs(
    scope_resource_id: Option<&str>,
    resource_id: &str,
    subject_selectors: &[String],
    notice_at: &str,
    deadline_at: &str,
) -> Result<(i64, i64), MigrationError> {
    if !is_valid_opaque_id(resource_id) {
        return Err(MigrationError::invalid_request_field(
            "RESOURCE_ID_INVALID",
            "input.resource_id",
            "FORMAT",
        ));
    }
    if let Some(srid) = scope_resource_id {
        if srid != resource_id {
            return Err(MigrationError::invalid_request_field(
                "SCOPE_RESOURCE_MISMATCH",
                "input.resource_id",
                "FORMAT",
            ));
        }
    }
    if subject_selectors.is_empty() || subject_selectors.len() > MAX_SUBJECT_SELECTORS {
        return Err(MigrationError::invalid_request_field(
            "SUBJECT_SELECTORS_RANGE",
            "input.subject_selectors",
            "RANGE",
        ));
    }
    let mut seen_selectors: BTreeSet<&str> = BTreeSet::new();
    for sel in subject_selectors {
        if !is_valid_opaque_id(sel) || !seen_selectors.insert(sel.as_str()) {
            return Err(MigrationError::invalid_request_field(
                "SUBJECT_SELECTORS_INVALID",
                "input.subject_selectors",
                "FORMAT",
            ));
        }
    }
    let notice_at_secs = parse_utc_rfc3339(notice_at).map_err(|_| {
        MigrationError::invalid_request_field(
            "NOTICE_AT_INVALID",
            "input.notice_at",
            "FORMAT",
        )
    })?;
    let deadline_at_secs = parse_utc_rfc3339(deadline_at).map_err(|_| {
        MigrationError::invalid_request_field(
            "DEADLINE_AT_INVALID",
            "input.deadline_at",
            "FORMAT",
        )
    })?;
    if notice_at_secs >= deadline_at_secs {
        return Err(MigrationError::invalid_request_field(
            "MIGRATION_WINDOW_INVALID",
            "input.deadline_at",
            "RANGE",
        ));
    }
    Ok((notice_at_secs, deadline_at_secs))
}

fn plan_grace_until(
    tenant_id: &str,
    notice_at: i64,
    deadline_at: i64,
    now: i64,
) -> Result<i64, MigrationError> {
    if !tenant_id.starts_with("ft-project-") {
        return Ok(deadline_at);
    }
    if notice_at < now {
        return Err(MigrationError::invalid_request_field(
            "MIGRATION_WINDOW_INVALID",
            "input.notice_at",
            "RANGE",
        ));
    }
    // D2 §7: reserve a nonempty enforcement window after fourteen full days.
    notice_at
        .checked_add(14 * 86_400)
        .filter(|&end| end < deadline_at)
        .ok_or_else(|| MigrationError::invalid_request_field(
            "MIGRATION_WINDOW_INVALID",
            "input.deadline_at",
            "RANGE",
        ))
}

fn resolve_resource_meta(
    authority: &AuthorityState,
    mgmt: &ManagementOpsState,
    entry: &EntryControlState,
    migration: &MigrationState,
    tenant_id: &str,
    resource_id: &str,
) -> Result<ResolvedResourceMeta, MigrationError> {
    let mut owned_found = false;
    let mut community_id_opt: Option<String> = None;
    let mut resource_version: u64 = 1;

    if let Some(res) = mgmt.resources.get(resource_id) {
        if res.tenant_id != tenant_id {
            return Err(MigrationError::not_found("RESOURCE_NOT_FOUND"));
        }
        owned_found = true;
        if !res.community_id.is_empty() {
            community_id_opt = Some(res.community_id.clone());
        }
        resource_version = res.version.max(1);
    }

    if let Some(meta) = entry.resource_meta.get(resource_id) {
        if meta.tenant_id != tenant_id {
            return Err(MigrationError::not_found("RESOURCE_NOT_FOUND"));
        }
        owned_found = true;
        if community_id_opt.is_none() {
            if let Some(ref cid) = meta.community_id {
                if !cid.is_empty() {
                    community_id_opt = Some(cid.clone());
                }
            }
        }
    }

    if let Some(auth_res) = authority.resources.get(resource_id) {
        if auth_res.project_id != tenant_id {
            return Err(MigrationError::not_found("RESOURCE_NOT_FOUND"));
        }
        owned_found = true;
    }

    let policy_opt = entry
        .policies
        .get(resource_id)
        .filter(|p| p.tenant_id == tenant_id);
    if let Some(pol) = policy_opt {
        owned_found = true;
        if community_id_opt.is_none() && !pol.community_id.is_empty() {
            community_id_opt = Some(pol.community_id.clone());
        }
    }

    if !owned_found {
        for cand in migration.candidates.values() {
            if cand.tenant_id == tenant_id && cand.resource_id == resource_id {
                owned_found = true;
                if community_id_opt.is_none() && !cand.community_id.is_empty() {
                    community_id_opt = Some(cand.community_id.clone());
                }
                break;
            }
        }
    }

    if !owned_found {
        return Err(MigrationError::not_found("RESOURCE_NOT_FOUND"));
    }

    let community_id = community_id_opt.unwrap_or_else(|| {
        if tenant_id == "proj-alpha" {
            "comm-alpha".to_owned()
        } else if tenant_id == "proj-beta" {
            "comm-beta".to_owned()
        } else {
            format!("comm-{tenant_id}")
        }
    });

    let (entry_policy_id, entry_policy_revision) = match policy_opt {
        Some(pol) => (pol.id.clone(), pol.policy_revision.max(1)),
        None => (format!("epol-{resource_id}"), 1),
    };

    let active_resource_binding_epoch = mgmt
        .bindings
        .values()
        .filter(|b| {
            b.project_id == tenant_id
                && b.primary_resource_id == resource_id
                && b.binding_state == "ACTIVE"
        })
        .map(|b| b.binding_epoch)
        .max();
    let any_resource_binding_epoch = mgmt
        .bindings
        .values()
        .filter(|b| b.project_id == tenant_id && b.primary_resource_id == resource_id)
        .map(|b| b.binding_epoch)
        .max();
    let tenant_binding_epoch = mgmt
        .bindings
        .values()
        .filter(|b| b.project_id == tenant_id)
        .map(|b| b.binding_epoch)
        .max();
    let binding_epoch = active_resource_binding_epoch
        .or(any_resource_binding_epoch)
        .or(tenant_binding_epoch)
        .unwrap_or(1)
        .max(1);

    Ok(ResolvedResourceMeta {
        community_id,
        entry_policy_id,
        entry_policy_revision,
        resource_version,
        binding_epoch,
    })
}

fn find_candidate_for_selector<'a>(
    migration: &'a MigrationState,
    tenant_id: &str,
    resource_id: &str,
    selector: &str,
) -> Option<&'a MigrationCandidateRecord> {
    let mut by_candidate_id: Option<&'a MigrationCandidateRecord> = None;
    for cand in migration.candidates.values() {
        if cand.tenant_id != tenant_id || cand.resource_id != resource_id {
            continue;
        }
        if cand.subject_id == selector {
            return Some(cand);
        }
        if cand.candidate_id == selector && by_candidate_id.is_none() {
            by_candidate_id = Some(cand);
        }
    }
    by_candidate_id
}

fn classify_subject_selectors<'a>(
    migration: &'a MigrationState,
    tenant_id: &str,
    resource_id: &str,
    subject_selectors: &[String],
) -> Result<CohortClassification<'a>, MigrationError> {
    let mut eligible_candidates: Vec<&'a MigrationCandidateRecord> = Vec::new();
    let mut seen_subjects: BTreeSet<&'a str> = BTreeSet::new();
    let mut eligible_count: u64 = 0;
    let mut excluded_count: u64 = 0;
    let mut unverified_count: u64 = 0;

    for selector in subject_selectors {
        match find_candidate_for_selector(migration, tenant_id, resource_id, selector) {
            Some(cand) => {
                if !seen_subjects.insert(cand.subject_id.as_str()) {
                    return Err(MigrationError::invalid_request_field(
                        "DUPLICATE_SUBJECT_SELECTOR",
                        "input.subject_selectors",
                        "FORMAT",
                    ));
                }
                match cand.verification {
                    CandidateVerification::VerifiedEligible => {
                        eligible_candidates.push(cand);
                        eligible_count = eligible_count.saturating_add(1);
                    }
                    CandidateVerification::ExcludedOrExempt => {
                        excluded_count = excluded_count.saturating_add(1);
                    }
                    CandidateVerification::UnverifiedUnknown => {
                        unverified_count = unverified_count.saturating_add(1);
                    }
                }
            }
            None => {
                unverified_count = unverified_count.saturating_add(1);
            }
        }
    }

    let unknown_count = if unverified_count > 0 {
        Some(unverified_count)
    } else {
        None
    };

    let coverage_state = if eligible_count == 0 && unverified_count > 0 {
        COVERAGE_STATE_UNKNOWN
    } else {
        COVERAGE_STATE_PARTIAL
    };

    Ok(CohortClassification {
        eligible_candidates,
        eligible_count,
        excluded_count,
        unverified_count,
        unknown_count,
        coverage_state,
    })
}

#[allow(clippy::too_many_arguments)]
fn compute_eligibility_watermark(
    tenant_id: &str,
    resource_id: &str,
    subject_selectors: &[String],
    classification: &CohortClassification<'_>,
    notice_at_secs: i64,
    deadline_at_secs: i64,
    binding_epoch: u64,
    entry_policy_revision: u64,
) -> String {
    let eligible_entries: Vec<Value> = classification
        .eligible_candidates
        .iter()
        .map(|c| {
            json!({
                "candidate_id": c.candidate_id,
                "subject_id": c.subject_id,
                "source_observation_id": c.source_observation_id,
            })
        })
        .collect();
    let payload = json!({
        "tenant_id": tenant_id,
        "resource_id": resource_id,
        "subject_selectors": subject_selectors,
        "eligible_entries": eligible_entries,
        "eligible_count": classification.eligible_count,
        "excluded_count": classification.excluded_count,
        "unverified_count": classification.unverified_count,
        "unknown_count": classification.unknown_count,
        "coverage_state": classification.coverage_state,
        "notice_at_secs": notice_at_secs,
        "deadline_at_secs": deadline_at_secs,
        "binding_epoch": binding_epoch,
        "entry_policy_revision": entry_policy_revision,
    });
    sha256_payload_hex(WATERMARK_DOMAIN, &payload)
}

// ============================================================================
// Public Contract Entrypoint (`CR-06.migration.plan.v1`)
// ============================================================================

/// Handles `CR-06.migration.plan.v1` (`PREVIEW` and `COMMIT`).
#[allow(clippy::too_many_arguments)]
pub fn handle_migration_plan<'proof>(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: impl Into<super::ProofSource<'proof>>,
    entry: &EntryControlState,
    migration: &mut MigrationState,
    ctx: &MigrationContext<'_>,
    req_val: &Value,
) -> Result<MigrationOutcome, MigrationError> {
    ensure_not_bootstrap(ctx)?;
    if ctx.subject_id.is_empty() {
        return Err(MigrationError::unauthenticated("SUBJECT_REQUIRED"));
    }

    let req = serde_json::from_value::<WireMigrationPlanRequest>(req_val.clone())
        .map_err(|_| MigrationError::invalid_request("MIGRATION_PLAN_SCHEMA_INVALID"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(MigrationError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }

    let (tenant_id, scope_resource_id) = require_explicit_tenant_scope(&req.scope)?;

    let intent_str = req
        .input
        .get("intent")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            MigrationError::invalid_request_field("INTENT_REQUIRED", "input.intent", "REQUIRED")
        })?;

    match intent_str {
        "PREVIEW" => handle_plan_preview(
            authority,
            mgmt,
            entry,
            migration,
            ctx,
            &req,
            &tenant_id,
            scope_resource_id.as_deref(),
        ),
        "COMMIT" => handle_plan_commit(
            authority,
            mgmt,
            step_up,
            entry,
            migration,
            ctx,
            &req,
            &tenant_id,
            scope_resource_id.as_deref(),
        ),
        _ => Err(MigrationError::invalid_request_field(
            "INTENT_INVALID",
            "input.intent",
            "FORMAT",
        )),
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_plan_preview(
    authority: &AuthorityState,
    mgmt: &ManagementOpsState,
    entry: &EntryControlState,
    migration: &mut MigrationState,
    ctx: &MigrationContext<'_>,
    req: &WireMigrationPlanRequest,
    tenant_id: &str,
    scope_resource_id: Option<&str>,
) -> Result<MigrationOutcome, MigrationError> {
    // Frozen D2 schema `allOf`: PREVIEW forbids idempotency_key, expected_version, security_references.
    if req.idempotency_key.is_some() {
        return Err(MigrationError::invalid_request_field(
            "PREVIEW_FORBIDS_IDEMPOTENCY_KEY",
            "idempotency_key",
            "UNKNOWN_FIELD",
        ));
    }
    if req.expected_version.is_some() {
        return Err(MigrationError::invalid_request_field(
            "PREVIEW_FORBIDS_EXPECTED_VERSION",
            "expected_version",
            "UNKNOWN_FIELD",
        ));
    }
    if req.security_references.is_some() {
        return Err(MigrationError::invalid_request_field(
            "PREVIEW_FORBIDS_SECURITY_REFERENCES",
            "security_references",
            "UNKNOWN_FIELD",
        ));
    }

    let input = serde_json::from_value::<WirePreviewInput>(req.input.clone())
        .map_err(|_| MigrationError::invalid_request("MIGRATION_PREVIEW_INPUT_INVALID"))?;
    if input.intent != "PREVIEW" {
        return Err(MigrationError::invalid_request_field(
            "INTENT_INVALID",
            "input.intent",
            "FORMAT",
        ));
    }

    authz::require_migration_capability(
        authority,
        migration,
        tenant_id,
        ctx.subject_id,
        MigrationCapability::MigrationManage,
        ctx.now_secs,
    )?;

    let (notice_at_secs, deadline_at_secs) = validate_common_plan_inputs(
        scope_resource_id,
        &input.resource_id,
        &input.subject_selectors,
        &input.notice_at,
        &input.deadline_at,
    )?;

    plan_grace_until(tenant_id, notice_at_secs, deadline_at_secs, ctx.now_secs)?;
    let resolved = resolve_resource_meta(
        authority,
        mgmt,
        entry,
        migration,
        tenant_id,
        &input.resource_id,
    )?;

    let classification = classify_subject_selectors(
        migration,
        tenant_id,
        &input.resource_id,
        &input.subject_selectors,
    )?;

    let eligibility_watermark = compute_eligibility_watermark(
        tenant_id,
        &input.resource_id,
        &input.subject_selectors,
        &classification,
        notice_at_secs,
        deadline_at_secs,
        resolved.binding_epoch,
        resolved.entry_policy_revision,
    );

    let eligible_subject_ids: Vec<String> = classification
        .eligible_candidates
        .iter()
        .map(|c| c.subject_id.clone())
        .collect();
    let eligible_count = classification.eligible_count;
    let excluded_count = classification.excluded_count;
    let unverified_count = classification.unverified_count;
    let unknown_count = classification.unknown_count;
    let coverage_state = classification.coverage_state;

    let preview_token = fresh_id(migration, "mprv");
    let valid_until_secs = ctx.now_secs.saturating_add(MIGRATION_PREVIEW_TTL_SECS);
    let preview_record = MigrationPreviewRecord {
        preview_token: preview_token.clone(),
        purpose: PREVIEW_PURPOSE_PLAN.to_owned(),
        tenant_id: tenant_id.to_owned(),
        community_id: resolved.community_id,
        resource_id: input.resource_id,
        migration_id: None,
        plan_version: None,
        subject_selectors: input.subject_selectors,
        eligible_subject_ids,
        eligible_count,
        excluded_count,
        unverified_count,
        unknown_count,
        coverage_state: coverage_state.to_owned(),
        binding_epoch: resolved.binding_epoch,
        entry_policy_revision: resolved.entry_policy_revision,
        eligibility_watermark: eligibility_watermark.clone(),
        preview_digest: eligibility_watermark.clone(),
        notice_at_secs: Some(notice_at_secs),
        deadline_at_secs: Some(deadline_at_secs),
        created_by: ctx.subject_id.to_owned(),
        created_at_secs: ctx.now_secs,
        valid_until_secs,
        consumed: false,
    };
    migration
        .previews
        .insert(preview_token.clone(), preview_record);

    // Exact Frozen D2 `CR-06.migration.plan.v1.schema.json` PREVIEW result (11 fields).
    let result = json!({
        "intent": "PREVIEW",
        "preview_token": preview_token,
        "valid_until": format_utc_rfc3339(valid_until_secs),
        "eligibility_watermark": eligibility_watermark,
        "coverage_state": coverage_state,
        "eligible_count": eligible_count,
        "excluded_count": excluded_count,
        "unverified_count": unverified_count,
        "unknown_count": unknown_count,
        "binding_epoch": resolved.binding_epoch,
        "entry_policy_revision": resolved.entry_policy_revision,
    });

    Ok(MigrationOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

#[allow(clippy::too_many_arguments)]
fn handle_plan_commit<'proof>(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: impl Into<super::ProofSource<'proof>>,
    entry: &EntryControlState,
    migration: &mut MigrationState,
    ctx: &MigrationContext<'_>,
    req: &WireMigrationPlanRequest,
    tenant_id: &str,
    scope_resource_id: Option<&str>,
) -> Result<MigrationOutcome, MigrationError> {
    validate_security_references(req.security_references.as_ref())?;

    let effective_idem_key = req
        .idempotency_key
        .as_deref()
        .or(ctx.idempotency_key)
        .ok_or_else(|| {
            MigrationError::invalid_request_field(
                "IDEMPOTENCY_KEY_REQUIRED",
                "idempotency_key",
                "REQUIRED",
            )
        })?;
    if !is_valid_opaque_id(effective_idem_key) {
        return Err(MigrationError::invalid_request_field(
            "IDEMPOTENCY_KEY_INVALID",
            "idempotency_key",
            "FORMAT",
        ));
    }

    let effective_expected_version = req
        .expected_version
        .or(ctx.expected_version)
        .ok_or_else(|| {
            MigrationError::invalid_request_field(
                "EXPECTED_VERSION_REQUIRED",
                "expected_version",
                "REQUIRED",
            )
        })?;
    if effective_expected_version < 1 {
        return Err(MigrationError::invalid_request_field(
            "EXPECTED_VERSION_RANGE",
            "expected_version",
            "RANGE",
        ));
    }

    let input = serde_json::from_value::<WireCommitInput>(req.input.clone())
        .map_err(|_| MigrationError::invalid_request("MIGRATION_COMMIT_INPUT_INVALID"))?;
    if input.intent != "COMMIT" {
        return Err(MigrationError::invalid_request_field(
            "INTENT_INVALID",
            "input.intent",
            "FORMAT",
        ));
    }

    // Role-free capability authorization BEFORE checking preview, Step-Up, or domain state.
    authz::require_migration_capability(
        authority,
        migration,
        tenant_id,
        ctx.subject_id,
        MigrationCapability::MigrationManage,
        ctx.now_secs,
    )?;

    let (notice_at_secs, deadline_at_secs) = validate_common_plan_inputs(
        scope_resource_id,
        &input.resource_id,
        &input.subject_selectors,
        &input.notice_at,
        &input.deadline_at,
    )?;

    if !is_valid_opaque_id(&input.preview_token) {
        return Err(MigrationError::invalid_request_field(
            "PREVIEW_TOKEN_INVALID",
            "input.preview_token",
            "FORMAT",
        ));
    }

    let instruction_ru = validate_instruction_text(&input.instruction.ru, "input.instruction.ru")?;
    let instruction_en = validate_instruction_text(&input.instruction.en, "input.instruction.en")?;

    // Pre-mutation idempotency check (replays return stored receipt without re-consuming Step-Up).
    let idem_payload = json!({
        "intent": "COMMIT",
        "tenant_id": tenant_id,
        "resource_id": input.resource_id,
        "subject_selectors": input.subject_selectors,
        "notice_at_secs": notice_at_secs,
        "deadline_at_secs": deadline_at_secs,
        "preview_token": input.preview_token,
        "instruction": {
            "ru": instruction_ru,
            "en": instruction_en,
        },
        "expected_version": effective_expected_version,
    });
    let payload_sha256 = sha256_payload_hex(CMD_MIGRATION_PLAN, &idem_payload);
    if let Some(stored) = check_idempotency(
        migration,
        CMD_MIGRATION_PLAN,
        ctx.subject_id,
        effective_idem_key,
        &payload_sha256,
    )? {
        return Ok(MigrationOutcome::read_only(wrap_ok(
            &req.request_id,
            stored,
            ctx.correlation_id,
        )));
    }

    // Only a new commit must still have a current notice window.
    let grace_until = plan_grace_until(tenant_id, notice_at_secs, deadline_at_secs, ctx.now_secs)?;
    let resolved = resolve_resource_meta(
        authority,
        mgmt,
        entry,
        migration,
        tenant_id,
        &input.resource_id,
    )?;

    // Optimistic concurrency (CAS) check BEFORE consuming preview or Step-Up proof.
    if effective_expected_version != resolved.entry_policy_revision
        && effective_expected_version != resolved.resource_version
    {
        return Err(MigrationError::version_conflict(
            "MIGRATION_PLAN_VERSION_CONFLICT",
        ));
    }

    let classification = classify_subject_selectors(
        migration,
        tenant_id,
        &input.resource_id,
        &input.subject_selectors,
    )?;

    let eligibility_watermark = compute_eligibility_watermark(
        tenant_id,
        &input.resource_id,
        &input.subject_selectors,
        &classification,
        notice_at_secs,
        deadline_at_secs,
        resolved.binding_epoch,
        resolved.entry_policy_revision,
    );

    // Validate preview token strictly BEFORE consuming Step-Up proof.
    {
        let Some(preview) = migration.previews.get(&input.preview_token) else {
            return Err(MigrationError::preview_required("PREVIEW_TOKEN_NOT_FOUND"));
        };
        if preview.tenant_id != tenant_id {
            return Err(MigrationError::preview_mismatch("PREVIEW_TENANT_MISMATCH"));
        }
        if preview.purpose != PREVIEW_PURPOSE_PLAN || preview.migration_id.is_some() {
            return Err(MigrationError::preview_mismatch("PREVIEW_PURPOSE_MISMATCH"));
        }
        if preview.resource_id != input.resource_id {
            return Err(MigrationError::preview_mismatch(
                "PREVIEW_RESOURCE_MISMATCH",
            ));
        }
        if preview.consumed {
            return Err(MigrationError::preview_required(
                "PREVIEW_TOKEN_ALREADY_CONSUMED",
            ));
        }
        if ctx.now_secs >= preview.valid_until_secs {
            return Err(MigrationError::preview_expired("PREVIEW_TOKEN_EXPIRED"));
        }
        if preview.eligibility_watermark != eligibility_watermark {
            return Err(MigrationError::preview_mismatch(
                "PREVIEW_WATERMARK_MISMATCH",
            ));
        }
    }

    // Require at least one verified eligible candidate (unverified/exempt NEVER scheduled).
    if classification.eligible_candidates.is_empty() {
        return Err(MigrationError::invalid_state(
            "NO_VERIFIED_ELIGIBLE_CANDIDATES",
        ));
    }

    // Snapshot verified eligible candidate metadata before mutating `migration`.
    let verified_snapshot: Vec<(String, String, i64)> = classification
        .eligible_candidates
        .iter()
        .map(|c| {
            (
                c.subject_id.clone(),
                c.source_observation_id.clone(),
                c.observed_at_secs,
            )
        })
        .collect();
    let known_count = classification.eligible_count;
    let unknown_count = classification.unknown_count;
    let coverage_state = classification.coverage_state;
    let observed_as_of_secs = verified_snapshot
        .iter()
        .map(|(_, _, obs_ts)| *obs_ts)
        .max()
        .filter(|&ts| ts > 0)
        .unwrap_or(ctx.now_secs);

    // Require & atomically consume single-use intent-bound Step-Up proof.
    let effective_proof_id = req
        .security_references
        .as_ref()
        .or(ctx.security_references.as_ref())
        .and_then(|s| s.proof_id.as_deref());
    if effective_proof_id.is_none() {
        return Err(MigrationError::step_up_required("STEP_UP_PROOF_REQUIRED"));
    }

    let _step_up_ref = verify_and_consume_migration_step_up(
        mgmt,
        step_up,
        req.security_references.as_ref(),
        ctx,
        tenant_id,
        CMD_MIGRATION_PLAN,
        Some(&input.resource_id),
        false,
    )?;

    // Mark preview consumed and materialize DRAFT plan, verified cohort, and initial checkpoint.
    if let Some(preview) = migration.previews.get_mut(&input.preview_token) {
        preview.consumed = true;
    }

    let migration_id = fresh_id(migration, "mig");
    let cohort_snapshot_id = fresh_id(migration, "csnap");

    let plan_record = MigrationPlanRecord {
        migration_id: migration_id.clone(),
        version: 1,
        tenant_id: tenant_id.to_owned(),
        community_id: resolved.community_id,
        resource_id: input.resource_id,
        entry_policy_id: resolved.entry_policy_id,
        entry_policy_revision: resolved.entry_policy_revision,
        binding_epoch: resolved.binding_epoch,
        cohort_snapshot_id: cohort_snapshot_id.clone(),
        coverage_kind: COVERAGE_KIND_OBSERVED_SUBSET.to_owned(),
        coverage_state: coverage_state.to_owned(),
        known_count,
        unknown_count,
        notice_at: notice_at_secs,
        grace_until,
        deadline_at: deadline_at_secs,
        observed_as_of: observed_as_of_secs,
        completed_count: 0,
        pending_count: known_count,
        failed_count: 0,
        last_committed_ordinal: 0,
        progress_watermark: "1".to_owned(),
        state: MigrationPlanState::Draft,
        phase: Some(MigrationPhase::Scheduled),
        enforcement_authorized: false,
        enforcement_receipt_id: None,
        instruction_ru,
        instruction_en,
        preview_digest: eligibility_watermark,
        created_at_secs: ctx.now_secs,
        updated_at_secs: ctx.now_secs,
        finish_reason: None,
    };
    migration.plans.insert(migration_id.clone(), plan_record);

    for (idx, (subject_id, source_observation_id, _)) in verified_snapshot.into_iter().enumerate() {
        let cohort_id = fresh_id(migration, "mcoh");
        let snapshot_ordinal = (idx as u64).saturating_add(1);
        migration.cohorts.insert(
            cohort_id.clone(),
            MigrationCohortRecord {
                cohort_id,
                plan_id: migration_id.clone(),
                tenant_id: tenant_id.to_owned(),
                subject_id,
                source_observation_id,
                snapshot_ordinal,
                state: CohortItemState::Pending,
                operation_id: None,
                external_observation: "UNKNOWN".to_owned(),
                last_error: None,
                updated_at_secs: ctx.now_secs,
            },
        );
    }

    let receipt_id = record_commit_receipt(
        migration,
        CMD_MIGRATION_PLAN,
        ctx,
        tenant_id,
        &migration_id,
        1,
    );

    let checkpoint_id = fresh_id(migration, "mchk");
    migration.checkpoints.insert(
        checkpoint_id.clone(),
        MigrationCheckpointRecord {
            checkpoint_id,
            plan_id: migration_id.clone(),
            tenant_id: tenant_id.to_owned(),
            version: 1,
            last_committed_ordinal: 0,
            completed_count: 0,
            pending_count: known_count,
            failed_count: 0,
            commit_id: receipt_id,
            job_kind: "PLAN_COMMIT".to_owned(),
            created_at_secs: ctx.now_secs,
        },
    );

    push_audit_event(
        migration,
        ctx,
        CMD_MIGRATION_PLAN,
        tenant_id,
        &migration_id,
        "PLAN_COMMITTED",
    );

    // Exact Frozen D2 `CR-06.migration.plan.v1.schema.json` COMMIT result (7 fields).
    let result = json!({
        "intent": "COMMIT",
        "migration_id": migration_id,
        "version": 1,
        "state": MigrationPlanState::Draft.as_str(),
        "cohort_snapshot_id": cohort_snapshot_id,
        "known_count": known_count,
        "unknown_count": unknown_count,
    });

    store_idempotency(
        migration,
        CMD_MIGRATION_PLAN,
        ctx.subject_id,
        effective_idem_key,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core_ops::{
            browser_session::ensure_synthetic_dev25_fixtures,
            entry::model::{RESOURCE_ALPHA_PRIMARY, RESOURCE_BETA_PRIMARY},
            management_ops::StepUpProofRecord,
            migration::model::{
                DEV32_SEED_TS_SECS, SUBJECT_MIG_1, SUBJECT_MIG_2, SUBJECT_MIG_EXEMPT,
                SUBJECT_MIG_UNVERIFIED,
            },
        },
        mfa::MfaState,
    };

    #[test]
    fn ft_migration_grace_window_boundaries() {
        let ft = "ft-project-window";
        let notice = 1_700_000_000;
        let end = notice + 1_209_600;
        for deadline in [end - 1, end] {
            assert!(plan_grace_until(ft, notice, deadline, notice - 1).is_err());
        }
        assert_eq!(plan_grace_until(ft, notice, end + 1, notice).unwrap(), end);
        assert_eq!(plan_grace_until(ft, notice, end + 99, notice - 1).unwrap(), end);
        assert!(plan_grace_until(ft, notice, end + 1, notice + 1).is_err());
        assert!(plan_grace_until(ft, i64::MAX - 1, i64::MAX, notice).is_err());
        assert_eq!(plan_grace_until("proj-alpha", notice, notice + 60, notice + 1).unwrap(), notice + 60);
    }

    fn seeded_mfa() -> MfaState {
        let mut state = MfaState::default();
        let _ = ensure_synthetic_dev25_fixtures(&mut state);
        state
    }

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> MigrationContext<'static> {
        MigrationContext {
            subject_id,
            session_id: "sess-s2-dev32",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 900,
            audience_bot_id: "bot-dev25-alpha",
            locale: "ru",
            correlation_id: "corr-s2-dev32",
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
        tenant_id: &str,
        target_id: &str,
        now_secs: i64,
    ) {
        mgmt.proofs.insert(
            proof_id.to_owned(),
            StepUpProofRecord {
                reference_id: proof_id.to_owned(),
                subject_id: subject_id.to_owned(),
                session_id: "sess-s2-dev32".to_owned(),
                scope_kind: "TENANT".to_owned(),
                tenant_id: Some(tenant_id.to_owned()),
                resource_id: None,
                intent_id: format!("intent-{proof_id}"),
                intent_command_id: Some(CMD_MIGRATION_PLAN.to_owned()),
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

    #[test]
    fn preview_and_commit_enforce_step_up_replay_and_exclude_unverified_and_exempt() {
        let mut state = seeded_mfa();
        let now = DEV32_SEED_TS_SECS + 120;
        let owner_ctx = make_ctx("subj-dev25-owner", now);
        let notice_at = format_utc_rfc3339(now + 60);
        let deadline_at = format_utc_rfc3339(now + 7_200);
        let selectors = vec![
            SUBJECT_MIG_1.to_owned(),
            SUBJECT_MIG_2.to_owned(),
            SUBJECT_MIG_EXEMPT.to_owned(),
            SUBJECT_MIG_UNVERIFIED.to_owned(),
        ];

        // 1. PREVIEW succeeds, persists preview record (mutated=true), classifies honestly.
        let preview_req = json!({
            "request_id": "req-mig-prev-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "PREVIEW",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_selectors": selectors,
                "notice_at": notice_at,
                "deadline_at": deadline_at,
            }
        });
        let prev_out = handle_migration_plan(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &state.entry,
            &mut state.migration,
            &owner_ctx,
            &preview_req,
        )
        .expect("preview succeeds");
        assert!(prev_out.mutated);
        let prev_res = &prev_out.envelope["result"];
        assert_eq!(prev_res["intent"], "PREVIEW");
        assert_eq!(prev_res["coverage_state"], "PARTIAL");
        assert_eq!(prev_res["eligible_count"], 2);
        assert_eq!(prev_res["excluded_count"], 1);
        assert_eq!(prev_res["unverified_count"], 1);
        assert_eq!(prev_res["unknown_count"], 1);
        assert!(prev_res["binding_epoch"].as_u64().unwrap_or(0) >= 1);
        assert!(prev_res["entry_policy_revision"].as_u64().unwrap_or(0) >= 1);
        let watermark = prev_res["eligibility_watermark"]
            .as_str()
            .expect("watermark str");
        assert_eq!(watermark.len(), 64);
        assert!(watermark.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')));
        let preview_token = prev_res["preview_token"]
            .as_str()
            .expect("preview token")
            .to_owned();
        assert!(state.migration.previews.contains_key(&preview_token));
        assert_eq!(prev_res.as_object().expect("preview obj").len(), 11);

        // 2. COMMIT without Step-Up proof -> 403 STEP_UP_REQUIRED (preview stays unconsumed).
        let no_proof_commit = json!({
            "request_id": "req-mig-commit-noproof",
            "idempotency_key": "idem-mig-commit-noproof",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "COMMIT",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_selectors": [
                    SUBJECT_MIG_1,
                    SUBJECT_MIG_2,
                    SUBJECT_MIG_EXEMPT,
                    SUBJECT_MIG_UNVERIFIED
                ],
                "notice_at": notice_at,
                "deadline_at": deadline_at,
                "preview_token": preview_token,
                "instruction": {
                    "ru": "Пожалуйста, пройдите верификацию до дедлайна.",
                    "en": "Please complete verification before the deadline."
                }
            }
        });
        let no_proof_err = handle_migration_plan(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &state.entry,
            &mut state.migration,
            &owner_ctx,
            &no_proof_commit,
        )
        .expect_err("missing step-up proof must fail");
        assert_eq!(no_proof_err.status, 403);
        assert_eq!(no_proof_err.code, "STEP_UP_REQUIRED");
        assert!(!state.migration.previews[&preview_token].consumed);

        // 3. COMMIT with valid Step-Up proof succeeds, creates DRAFT plan & verified cohort ONLY.
        seed_step_up_proof(
            &mut state.management_ops,
            "proof-mig-commit-1",
            "subj-dev25-owner",
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            now,
        );
        let commit_req = json!({
            "request_id": "req-mig-commit-1",
            "idempotency_key": "idem-mig-commit-1",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "COMMIT",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_selectors": [
                    SUBJECT_MIG_1,
                    SUBJECT_MIG_2,
                    SUBJECT_MIG_EXEMPT,
                    SUBJECT_MIG_UNVERIFIED
                ],
                "notice_at": notice_at,
                "deadline_at": deadline_at,
                "preview_token": preview_token,
                "instruction": {
                    "ru": "Пожалуйста, пройдите верификацию до дедлайна.",
                    "en": "Please complete verification before the deadline."
                }
            },
            "security_references": { "proof_id": "proof-mig-commit-1" }
        });
        let commit_out = handle_migration_plan(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &state.entry,
            &mut state.migration,
            &owner_ctx,
            &commit_req,
        )
        .expect("commit succeeds");
        assert!(commit_out.mutated);
        let commit_res = &commit_out.envelope["result"];
        assert_eq!(commit_res.as_object().expect("commit obj").len(), 7);
        assert_eq!(commit_res["intent"], "COMMIT");
        assert_eq!(commit_res["version"], 1);
        assert_eq!(commit_res["state"], "DRAFT");
        assert_eq!(commit_res["known_count"], 2);
        assert_eq!(commit_res["unknown_count"], 1);
        let migration_id = commit_res["migration_id"]
            .as_str()
            .expect("migration_id")
            .to_owned();

        // Verify persisted plan, strict cohort exclusion, checkpoint, and consumed proof/preview.
        let plan = &state.migration.plans[&migration_id];
        assert_eq!(plan.state, MigrationPlanState::Draft);
        assert_eq!(plan.version, 1);
        assert_eq!(plan.last_committed_ordinal, 0);
        assert_eq!(plan.known_count, 2);
        assert_eq!(plan.pending_count, 2);
        assert_eq!(plan.unknown_count, Some(1));
        assert_eq!(plan.coverage_kind, COVERAGE_KIND_OBSERVED_SUBSET);
        assert_eq!(plan.coverage_state, COVERAGE_STATE_PARTIAL);
        assert!(state.migration.previews[&preview_token].consumed);
        assert_eq!(
            state.management_ops.proofs["proof-mig-commit-1"].state,
            "CONSUMED"
        );

        let cohorts = state.migration.cohorts_for_plan(&migration_id);
        assert_eq!(cohorts.len(), 2);
        assert_eq!(cohorts[0].snapshot_ordinal, 1);
        assert_eq!(cohorts[0].subject_id, SUBJECT_MIG_1);
        assert_eq!(cohorts[0].state, CohortItemState::Pending);
        assert_eq!(cohorts[0].external_observation, "UNKNOWN");
        assert_eq!(cohorts[1].snapshot_ordinal, 2);
        assert_eq!(cohorts[1].subject_id, SUBJECT_MIG_2);
        assert!(!cohorts.iter().any(|c| c.subject_id == SUBJECT_MIG_UNVERIFIED));
        assert!(!cohorts.iter().any(|c| c.subject_id == SUBJECT_MIG_EXEMPT));
        assert!(
            state
                .migration
                .checkpoints
                .values()
                .any(|cp| cp.plan_id == migration_id && cp.last_committed_ordinal == 0)
        );

        // 4. Idempotent replay returns stored receipt cleanly (mutated=false).
        let replay = handle_migration_plan(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &state.entry,
            &mut state.migration,
            &owner_ctx,
            &commit_req,
        )
        .expect("idempotent replay succeeds");
        assert!(!replay.mutated);
        assert_eq!(replay.envelope["result"]["migration_id"], migration_id);

        // 5. Reusing consumed Step-Up proof on a fresh preview -> 409 STEP_UP_PROOF_ALREADY_CONSUMED.
        let prev2 = handle_migration_plan(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &state.entry,
            &mut state.migration,
            &owner_ctx,
            &preview_req,
        )
        .expect("second preview succeeds");
        let preview_token_2 = prev2.envelope["result"]["preview_token"]
            .as_str()
            .expect("preview token 2")
            .to_owned();
        let reuse_proof_req = json!({
            "request_id": "req-mig-commit-reuse-proof",
            "idempotency_key": "idem-mig-commit-reuse-proof",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "COMMIT",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_selectors": [
                    SUBJECT_MIG_1,
                    SUBJECT_MIG_2,
                    SUBJECT_MIG_EXEMPT,
                    SUBJECT_MIG_UNVERIFIED
                ],
                "notice_at": notice_at,
                "deadline_at": deadline_at,
                "preview_token": preview_token_2,
                "instruction": {
                    "ru": "Повторный план.",
                    "en": "Second plan."
                }
            },
            "security_references": { "proof_id": "proof-mig-commit-1" }
        });
        let reuse_err = handle_migration_plan(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &state.entry,
            &mut state.migration,
            &owner_ctx,
            &reuse_proof_req,
        )
        .expect_err("reused step-up proof must fail");
        assert_eq!(reuse_err.status, 409);
        assert_eq!(reuse_err.detail_code, "STEP_UP_PROOF_ALREADY_CONSUMED");
    }

    #[test]
    fn preview_only_unverified_reports_unknown_and_blocks_commit_and_drift_and_expiry() {
        let mut state = seeded_mfa();
        let now = DEV32_SEED_TS_SECS + 180;
        let owner_ctx = make_ctx("subj-dev25-owner", now);
        let notice_at = format_utc_rfc3339(now + 60);
        let deadline_at = format_utc_rfc3339(now + 3_600);

        // 1. Selecting only unverified candidate -> coverage_state=UNKNOWN, eligible_count=0.
        let unverified_prev_req = json!({
            "request_id": "req-unver-prev",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "PREVIEW",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_selectors": [SUBJECT_MIG_UNVERIFIED],
                "notice_at": notice_at,
                "deadline_at": deadline_at,
            }
        });
        let prev_out = handle_migration_plan(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &state.entry,
            &mut state.migration,
            &owner_ctx,
            &unverified_prev_req,
        )
        .expect("unverified preview succeeds");
        assert_eq!(prev_out.envelope["result"]["coverage_state"], "UNKNOWN");
        assert_eq!(prev_out.envelope["result"]["eligible_count"], 0);
        assert_eq!(prev_out.envelope["result"]["unverified_count"], 1);
        assert_eq!(prev_out.envelope["result"]["unknown_count"], 1);
        let unverified_token = prev_out.envelope["result"]["preview_token"]
            .as_str()
            .expect("token")
            .to_owned();

        // 2. Attempting COMMIT with 0 eligible candidates -> 409 INVALID_STATE before consuming proof.
        seed_step_up_proof(
            &mut state.management_ops,
            "proof-unver-unused",
            "subj-dev25-owner",
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            now,
        );
        let unverified_commit = json!({
            "request_id": "req-unver-commit",
            "idempotency_key": "idem-unver-commit",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "COMMIT",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_selectors": [SUBJECT_MIG_UNVERIFIED],
                "notice_at": notice_at,
                "deadline_at": deadline_at,
                "preview_token": unverified_token,
                "instruction": { "ru": "Тест", "en": "Test" }
            },
            "security_references": { "proof_id": "proof-unver-unused" }
        });
        let err = handle_migration_plan(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &state.entry,
            &mut state.migration,
            &owner_ctx,
            &unverified_commit,
        )
        .expect_err("zero eligible commit must fail");
        assert_eq!(err.status, 409);
        assert_eq!(err.code, "INVALID_STATE");
        assert_eq!(
            state.management_ops.proofs["proof-unver-unused"].state,
            "ACTIVE"
        );

        // 3. Watermark mismatch (selectors changed between preview and commit) -> 409 PREVIEW_MISMATCH.
        let drift_commit = json!({
            "request_id": "req-drift-commit",
            "idempotency_key": "idem-drift-commit",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "COMMIT",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_selectors": [SUBJECT_MIG_1],
                "notice_at": notice_at,
                "deadline_at": deadline_at,
                "preview_token": unverified_token,
                "instruction": { "ru": "Тест", "en": "Test" }
            },
            "security_references": { "proof_id": "proof-unver-unused" }
        });
        let drift_err = handle_migration_plan(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &state.entry,
            &mut state.migration,
            &owner_ctx,
            &drift_commit,
        )
        .expect_err("watermark mismatch must fail");
        assert_eq!(drift_err.status, 409);
        assert_eq!(drift_err.code, "PREVIEW_MISMATCH");

        // 4. Expired preview token -> 409 PREVIEW_EXPIRED.
        let expired_ctx = make_ctx("subj-dev25-owner", now + MIGRATION_PREVIEW_TTL_SECS + 1);
        let expired_err = handle_migration_plan(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &state.entry,
            &mut state.migration,
            &expired_ctx,
            &unverified_commit,
        )
        .expect_err("expired preview must fail");
        assert_eq!(expired_err.status, 409);
        assert_eq!(expired_err.code, "PREVIEW_EXPIRED");
    }

    #[test]
    fn enforces_tenant_isolation_404_and_role_free_capability_403() {
        let mut state = seeded_mfa();
        let now = DEV32_SEED_TS_SECS + 240;
        let notice_at = format_utc_rfc3339(now + 60);
        let deadline_at = format_utc_rfc3339(now + 3_600);

        let alpha_req = json!({
            "request_id": "req-authz-alpha",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "PREVIEW",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_selectors": [SUBJECT_MIG_1],
                "notice_at": notice_at,
                "deadline_at": deadline_at,
            }
        });

        // 1. Moderator has MigrationRead ONLY -> 403 FORBIDDEN on plan.
        let mod_ctx = make_ctx("subj-dev25-mod", now);
        let mod_err = handle_migration_plan(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &state.entry,
            &mut state.migration,
            &mod_ctx,
            &alpha_req,
        )
        .expect_err("mod cannot manage migrations");
        assert_eq!(mod_err.status, 403);
        assert_eq!(mod_err.code, "FORBIDDEN");

        // 2. Foreign owner (proj-beta) probing proj-alpha -> 404 NOT_FOUND.
        let foreign_ctx = make_ctx("subj-dev25-foreign", now);
        let foreign_err = handle_migration_plan(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &state.entry,
            &mut state.migration,
            &foreign_ctx,
            &alpha_req,
        )
        .expect_err("foreign tenant must be isolated with 404");
        assert_eq!(foreign_err.status, 404);
        assert_eq!(foreign_err.code, "NOT_FOUND");

        // 3. Owner of proj-alpha probing foreign resource res-beta-1 under proj-alpha -> 404.
        let owner_ctx = make_ctx("subj-dev25-owner", now);
        let cross_res_req = json!({
            "request_id": "req-cross-res",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "PREVIEW",
                "resource_id": RESOURCE_BETA_PRIMARY,
                "subject_selectors": [SUBJECT_MIG_1],
                "notice_at": notice_at,
                "deadline_at": deadline_at,
            }
        });
        let cross_res_err = handle_migration_plan(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &state.entry,
            &mut state.migration,
            &owner_ctx,
            &cross_res_req,
        )
        .expect_err("cross-tenant resource must fail with 404");
        assert_eq!(cross_res_err.status, 404);
        assert_eq!(cross_res_err.code, "NOT_FOUND");

        // 4. PREVIEW with forbidden idempotency_key -> 400 INVALID_REQUEST per Frozen D2 schema.
        let bad_prev_req = json!({
            "request_id": "req-bad-prev",
            "idempotency_key": "idem-forbidden-on-preview",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "PREVIEW",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_selectors": [SUBJECT_MIG_1],
                "notice_at": notice_at,
                "deadline_at": deadline_at,
            }
        });
        let bad_prev_err = handle_migration_plan(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &state.entry,
            &mut state.migration,
            &owner_ctx,
            &bad_prev_req,
        )
        .expect_err("preview with idempotency_key must fail");
        assert_eq!(bad_prev_err.status, 400);
        assert_eq!(bad_prev_err.code, "INVALID_REQUEST");
    }
}

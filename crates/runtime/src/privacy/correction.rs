//! CR-13 submission correction, deletion, immediate visibility denial,
//! global owner profile deletion, and tenant subject purge.
//! Enforces strict TENANT vs GLOBAL_OWNER separation, sealed 5-lane
//! privacy watermarks, non-reidentifying tombstones, and idempotent receipts.
#![allow(dead_code)]

use super::{
    authority::{
        VerifiedPrivacyActor, authorize_global_profile_owner, authorize_submission_action,
        enforce_read_gate, ensure_authority_open, has_explicit_grant, resolve_scope,
    },
    model::{
        ConsumerMember, CorrectionActionKind, CorrectionJob, CorrectionJobStatus,
        ExternalPrivacyControlState, GlobalProfileState, PrivacyError, PrivacyScope,
        PrivacyScopeInput, PrivacyState, PrivacyWatermark, SubmissionState,
        SyntheticGlobalProfile, SyntheticSubmission, TombstoneMarker, WatermarkState,
    },
    register::{
        CANONICAL_LANES, ConsumerLane, DataCategory, DataPurpose, DataRegister,
        RETENTION_PRIVACY_LEDGER_MIN_SECS, RegisterUsage,
    },
    store,
};
use crate::authority::model::{Action, AuthorityState};
use serde::Serialize;
use serde_json::{Value, json};

const TARGET_KIND_SUBMISSION: &str = "ANSWER_SUBMISSION";
const TARGET_KIND_GLOBAL_PROFILE: &str = "GLOBAL_PROFILE";
const TARGET_KIND_TENANT_SUBJECT: &str = "TENANT_SUBJECT";

#[derive(Serialize)]
struct CorrectSubmissionDigest<'a> {
    op: &'static str,
    scope: &'a PrivacyScope,
    submission_id: &'a str,
    new_choice_id: &'a str,
    new_answer_text: Option<&'a str>,
    expected_version: u64,
    reason_code: Option<&'a str>,
}

#[derive(Serialize)]
struct DeleteSubmissionDigest<'a> {
    op: &'static str,
    scope: &'a PrivacyScope,
    submission_id: &'a str,
    expected_version: u64,
    reason_code: Option<&'a str>,
}

#[derive(Serialize)]
struct DeleteGlobalProfileDigest<'a> {
    op: &'static str,
    scope: &'a PrivacyScope,
    profile_id: &'a str,
    expected_version: u64,
}

fn canonical_request_digest<T: Serialize>(payload: &T) -> Result<String, PrivacyError> {
    let bytes = serde_json_canonicalizer::to_vec(payload)
        .map_err(|_| PrivacyError::InvalidRequest)?;
    Ok(store::sha256_hex(&bytes))
}

fn lane_label(lane: ConsumerLane) -> &'static str {
    match lane {
        ConsumerLane::Source => "SOURCE",
        ConsumerLane::Projection => "PROJECTION",
        ConsumerLane::Jobs => "JOBS",
        ConsumerLane::Cache => "CACHE",
        ConsumerLane::Restore => "RESTORE",
    }
}

fn correction_status_label(status: CorrectionJobStatus) -> &'static str {
    match status {
        CorrectionJobStatus::Accepted => "ACCEPTED",
        CorrectionJobStatus::Applying => "APPLYING",
        CorrectionJobStatus::Confirmed => "CONFIRMED",
        CorrectionJobStatus::Failed => "FAILED",
    }
}

fn sync_derived_store_generations(state: &mut PrivacyState) {
    if state.projections.generation == 0 {
        state.projections.generation = state
            .store_registry
            .generations
            .get(&ConsumerLane::Projection)
            .copied()
            .unwrap_or(1);
    }
    if state.cache.generation == 0 {
        state.cache.generation = state
            .store_registry
            .generations
            .get(&ConsumerLane::Cache)
            .copied()
            .unwrap_or(1);
    }
    if state.jobs.generation == 0 {
        state.jobs.generation = state
            .store_registry
            .generations
            .get(&ConsumerLane::Jobs)
            .copied()
            .unwrap_or(1);
    }
}

#[allow(clippy::too_many_arguments)]
fn build_sealed_watermark(
    state: &PrivacyState,
    ext: &ExternalPrivacyControlState,
    scope: &PrivacyScope,
    target_kind: &str,
    target_id: &str,
    action: CorrectionActionKind,
    target_revision: u64,
    now: i64,
) -> Result<PrivacyWatermark, PrivacyError> {
    if target_revision == 0 {
        return Err(PrivacyError::InvalidRequest);
    }
    let mut required_consumers = Vec::with_capacity(CANONICAL_LANES.len());
    for lane in CANONICAL_LANES {
        let store_generation = state
            .store_registry
            .generations
            .get(&lane)
            .copied()
            .unwrap_or(0);
        if store_generation == 0 {
            return Err(PrivacyError::InvalidState);
        }
        let store_id = state
            .store_registry
            .store_ids
            .get(&lane)
            .filter(|id| !id.is_empty())
            .ok_or(PrivacyError::InvalidState)?
            .clone();
        required_consumers.push(ConsumerMember {
            lane,
            store_id,
            store_generation,
            projection_kind: None,
        });
    }

    let watermark_id = store::fresh_id("wm")?;
    let manifest_digest = store::compute_manifest_digest(
        scope,
        target_kind,
        target_id,
        1,
        target_revision,
        &required_consumers,
    )?;

    let min_retention = now.saturating_add(RETENTION_PRIVACY_LEDGER_MIN_SECS);
    let retention_until = match ext.restore_horizon_ts {
        Some(horizon) => min_retention.max(horizon),
        None => min_retention,
    };

    Ok(PrivacyWatermark {
        id: watermark_id,
        version: 1,
        scope: scope.clone(),
        target_kind: target_kind.to_owned(),
        target_id: target_id.to_owned(),
        action,
        target_revision,
        effective_at: now,
        state: WatermarkState::Pending,
        sealed: true,
        required_consumers,
        manifest_digest,
        created_at: now,
        updated_at: now,
        retention_until,
    })
}

fn build_tombstone(
    scope: &PrivacyScope,
    category: DataCategory,
    target_kind: &str,
    target_id: &str,
    watermark_id: &str,
    erased_at: i64,
    retention_until: i64,
) -> Result<TombstoneMarker, PrivacyError> {
    let tombstone_id = store::fresh_id("tomb")?;
    let target_id_hash = store::sha256_hex(
        format!(
            "DEV22_TOMBSTONE_V1:{}:{target_kind}:{target_id}",
            scope.scope_key()
        )
        .as_bytes(),
    );
    Ok(TombstoneMarker {
        id: tombstone_id,
        scope: scope.clone(),
        category,
        target_id_hash,
        watermark_id: watermark_id.to_owned(),
        erased_at,
        retention_until,
    })
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn seed_synthetic_submission(
    state: &mut PrivacyState,
    ext: &mut ExternalPrivacyControlState,
    tenant_id: &str,
    owner_subject_id: &str,
    choice_id: &str,
    answer_text: Option<String>,
    internal_custody_note: Option<String>,
    retention_anchor_at: i64,
    now: i64,
) -> Result<SyntheticSubmission, PrivacyError> {
    store::validate_opaque_id(tenant_id)?;
    store::validate_opaque_id(owner_subject_id)?;
    store::validate_opaque_id(choice_id)?;
    let _ = ext;

    sync_derived_store_generations(state);
    let _ = store::next_seq(state);
    let id = store::fresh_id("sub")?;

    let submission = SyntheticSubmission {
        id: id.clone(),
        tenant_id: tenant_id.to_owned(),
        owner_subject_id: owner_subject_id.to_owned(),
        version: 1,
        choice_id: choice_id.to_owned(),
        answer_text,
        state: SubmissionState::Current,
        created_at: now,
        updated_at: now,
        retention_anchor_at,
        internal_custody_note,
    };

    let visible_summary = format!("v1:{choice_id}");
    state.submissions.insert(id.clone(), submission.clone());
    state
        .projections
        .submissions
        .insert(id.clone(), visible_summary.clone());
    state.projections.invalidated_ids.remove(&id);
    state.projections.stale_cache_bypassed.remove(&id);
    state.cache.entries.insert(id.clone(), visible_summary);
    state.cache.evicted_ids.remove(&id);

    Ok(submission)
}

pub(crate) fn seed_global_profile(
    state: &mut PrivacyState,
    owner_subject_id: &str,
    display_name: Option<String>,
    bio: Option<String>,
    now: i64,
) -> Result<SyntheticGlobalProfile, PrivacyError> {
    store::validate_opaque_id(owner_subject_id)?;

    sync_derived_store_generations(state);
    let _ = store::next_seq(state);
    let profile_id = store::fresh_id("gprof")?;
    let scope = PrivacyScope::GlobalOwner {
        owner_subject_id: owner_subject_id.to_owned(),
    };
    let privacy_epoch = store::scope_epoch(state, &scope);

    let profile = SyntheticGlobalProfile {
        profile_id: profile_id.clone(),
        owner_subject_id: owner_subject_id.to_owned(),
        version: 1,
        display_name,
        bio,
        context_ids: vec![format!("ctx:{owner_subject_id}")],
        state: GlobalProfileState::Published,
        privacy_epoch,
        created_at: now,
        updated_at: now,
    };

    state
        .global_profiles
        .insert(profile_id.clone(), profile.clone());
    state
        .cache
        .entries
        .insert(profile_id.clone(), "profile:v1:PUBLISHED".to_owned());
    state.cache.evicted_ids.remove(&profile_id);

    Ok(profile)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn correct_submission(
    state: &mut PrivacyState,
    authority: &AuthorityState,
    ext: &mut ExternalPrivacyControlState,
    actor: &VerifiedPrivacyActor,
    scope_input: PrivacyScopeInput,
    submission_id: &str,
    new_choice_id: &str,
    new_answer_text: Option<String>,
    expected_version: u64,
    reason_code: Option<String>,
    idempotency_key: &str,
    now: i64,
) -> Result<Value, PrivacyError> {
    let scope = resolve_scope(scope_input, actor)?;
    let PrivacyScope::Tenant { ref tenant_id } = scope else {
        return Err(PrivacyError::WrongRealm);
    };

    store::validate_opaque_id(submission_id)?;
    store::validate_opaque_id(new_choice_id)?;
    store::validate_opaque_id(idempotency_key)?;
    if let Some(ref rc) = reason_code {
        store::validate_opaque_id(rc)?;
    }
    if expected_version == 0 {
        return Err(PrivacyError::InvalidRequest);
    }

    ensure_authority_open(state, ext, actor, &scope)?;
    let existing = state
        .submissions
        .get(submission_id)
        .cloned()
        .ok_or(PrivacyError::NotFound)?;
    if existing.tenant_id != *tenant_id {
        return Err(PrivacyError::Forbidden);
    }

    let request_digest = canonical_request_digest(&CorrectSubmissionDigest {
        op: "CR13_SUBMISSION_CORRECT",
        scope: &scope,
        submission_id,
        new_choice_id,
        new_answer_text: new_answer_text.as_deref(),
        expected_version,
        reason_code: reason_code.as_deref(),
    })?;
    let idem_scope_tag = format!("cr13.submission.correct:{}:{}", scope.scope_key(), actor.subject_id);

    let actor_permitted = existing.owner_subject_id == actor.subject_id
        || has_explicit_grant(
            authority,
            &actor.subject_id,
            tenant_id,
            Action::SubmissionPrivacy,
            now,
            ext,
        );
    if !actor_permitted {
        return Err(PrivacyError::Forbidden);
    }
    DataRegister::check_usage(
        DataCategory::AnswerSubmission,
        RegisterUsage::Correct,
        scope.kind_str(),
        DataPurpose::SubmissionProcessing,
    )
    .map_err(|_| PrivacyError::PurposeDenied)?;

    if let Some(cached_json) =
        store::check_idempotency(state, &idem_scope_tag, idempotency_key, &request_digest)?
    {
        return serde_json::from_str(&cached_json).map_err(|_| PrivacyError::StorageUnavailable);
    }

    authorize_submission_action(
        state,
        authority,
        ext,
        actor,
        &scope,
        &existing,
        RegisterUsage::Correct,
        now,
    )?;

    if matches!(
        existing.state,
        SubmissionState::DeletionPending | SubmissionState::Deleted
    ) {
        return Err(PrivacyError::InvalidState);
    }
    if existing.version != expected_version {
        return Err(PrivacyError::VersionConflict);
    }

    let new_version = expected_version
        .checked_add(1)
        .ok_or(PrivacyError::InvalidState)?;
    let correction_id = store::fresh_id("corr")?;
    let watermark = build_sealed_watermark(
        state,
        ext,
        &scope,
        TARGET_KIND_SUBMISSION,
        submission_id,
        CorrectionActionKind::Correct,
        new_version,
        now,
    )?;
    let watermark_id = watermark.id.clone();

    sync_derived_store_generations(state);
    let _ = store::next_seq(state);

    let sub = state
        .submissions
        .get_mut(submission_id)
        .ok_or(PrivacyError::NotFound)?;
    sub.choice_id = new_choice_id.to_owned();
    sub.answer_text = new_answer_text;
    sub.version = new_version;
    sub.state = SubmissionState::Corrected;
    sub.updated_at = now;

    let _ = store::bump_scope_epoch(state, &scope);

    state.projections.submissions.remove(submission_id);
    state
        .projections
        .invalidated_ids
        .insert(submission_id.to_owned());
    state
        .projections
        .stale_cache_bypassed
        .insert(submission_id.to_owned());
    state.cache.entries.remove(submission_id);
    state.cache.evicted_ids.insert(submission_id.to_owned());
    state.jobs.pending_job_ids.insert(submission_id.to_owned());

    state
        .watermarks
        .insert(watermark_id.clone(), watermark.clone());
    ext.watermarks.push(watermark);

    let job = CorrectionJob {
        correction_id: correction_id.clone(),
        version: 1,
        scope,
        owner_subject_id: existing.owner_subject_id,
        target_kind: TARGET_KIND_SUBMISSION.to_owned(),
        target_id: submission_id.to_owned(),
        action: CorrectionActionKind::Correct,
        reason_code,
        watermark_id,
        status: CorrectionJobStatus::Accepted,
        source_applied: 0,
        projections_applied: 0,
        jobs_applied: 0,
        cache_applied: 0,
        restore_applied: 0,
        remaining_consumers: CANONICAL_LANES.to_vec(),
        created_at: now,
        updated_at: now,
        idempotency_key: idempotency_key.to_owned(),
        request_digest: request_digest.clone(),
    };
    state.correction_jobs.insert(correction_id.clone(), job);

    let result = json!({
        "submission_id": submission_id,
        "version": new_version,
        "state": "CORRECTED",
        "correction_id": correction_id,
    });
    store::record_idempotency(
        state,
        &idem_scope_tag,
        idempotency_key,
        &request_digest,
        &result.to_string(),
    );

    Ok(result)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn delete_submission(
    state: &mut PrivacyState,
    authority: &AuthorityState,
    ext: &mut ExternalPrivacyControlState,
    actor: &VerifiedPrivacyActor,
    scope_input: PrivacyScopeInput,
    submission_id: &str,
    expected_version: u64,
    reason_code: Option<String>,
    idempotency_key: &str,
    now: i64,
) -> Result<Value, PrivacyError> {
    let scope = resolve_scope(scope_input, actor)?;
    let PrivacyScope::Tenant { ref tenant_id } = scope else {
        return Err(PrivacyError::WrongRealm);
    };

    store::validate_opaque_id(submission_id)?;
    store::validate_opaque_id(idempotency_key)?;
    if let Some(ref rc) = reason_code {
        store::validate_opaque_id(rc)?;
    }
    if expected_version == 0 {
        return Err(PrivacyError::InvalidRequest);
    }

    ensure_authority_open(state, ext, actor, &scope)?;
    let existing = state
        .submissions
        .get(submission_id)
        .cloned()
        .ok_or(PrivacyError::NotFound)?;
    if existing.tenant_id != *tenant_id {
        return Err(PrivacyError::Forbidden);
    }

    let actor_permitted = existing.owner_subject_id == actor.subject_id
        || has_explicit_grant(
            authority,
            &actor.subject_id,
            tenant_id,
            Action::SubmissionPrivacy,
            now,
            ext,
        );
    if !actor_permitted {
        return Err(PrivacyError::Forbidden);
    }
    DataRegister::check_usage(
        DataCategory::AnswerSubmission,
        RegisterUsage::Delete,
        scope.kind_str(),
        DataPurpose::SubmissionProcessing,
    )
    .map_err(|_| PrivacyError::PurposeDenied)?;

    let request_digest = canonical_request_digest(&DeleteSubmissionDigest {
        op: "CR13_SUBMISSION_DELETE",
        scope: &scope,
        submission_id,
        expected_version,
        reason_code: reason_code.as_deref(),
    })?;
    let idem_scope_tag = format!("cr13.submission.delete:{}:{}", scope.scope_key(), actor.subject_id);

    if let Some(cached_json) =
        store::check_idempotency(state, &idem_scope_tag, idempotency_key, &request_digest)?
    {
        return serde_json::from_str(&cached_json).map_err(|_| PrivacyError::StorageUnavailable);
    }

    authorize_submission_action(
        state,
        authority,
        ext,
        actor,
        &scope,
        &existing,
        RegisterUsage::Delete,
        now,
    )?;

    if matches!(
        existing.state,
        SubmissionState::DeletionPending | SubmissionState::Deleted
    ) {
        return Err(PrivacyError::InvalidState);
    }
    if existing.version != expected_version {
        return Err(PrivacyError::VersionConflict);
    }

    let new_version = expected_version
        .checked_add(1)
        .ok_or(PrivacyError::InvalidState)?;
    let correction_id = store::fresh_id("corr")?;
    let watermark = build_sealed_watermark(
        state,
        ext,
        &scope,
        TARGET_KIND_SUBMISSION,
        submission_id,
        CorrectionActionKind::Delete,
        new_version,
        now,
    )?;
    let watermark_id = watermark.id.clone();
    let tombstone = build_tombstone(
        &scope,
        DataCategory::AnswerSubmission,
        TARGET_KIND_SUBMISSION,
        submission_id,
        &watermark_id,
        now,
        watermark.retention_until,
    )?;

    sync_derived_store_generations(state);
    let _ = store::next_seq(state);

    let sub = state
        .submissions
        .get_mut(submission_id)
        .ok_or(PrivacyError::NotFound)?;
    sub.answer_text = None;
    sub.internal_custody_note = None;
    sub.state = SubmissionState::DeletionPending;
    sub.version = new_version;
    sub.updated_at = now;

    let _ = store::bump_scope_epoch(state, &scope);

    state.projections.submissions.remove(submission_id);
    state
        .projections
        .invalidated_ids
        .insert(submission_id.to_owned());
    state
        .projections
        .stale_cache_bypassed
        .insert(submission_id.to_owned());
    state.cache.entries.remove(submission_id);
    state.cache.evicted_ids.insert(submission_id.to_owned());
    state.jobs.pending_job_ids.insert(submission_id.to_owned());

    state
        .tombstones
        .insert(tombstone.id.clone(), tombstone.clone());
    ext.tombstones.push(tombstone);

    state
        .watermarks
        .insert(watermark_id.clone(), watermark.clone());
    ext.watermarks.push(watermark);

    let job = CorrectionJob {
        correction_id: correction_id.clone(),
        version: 1,
        scope,
        owner_subject_id: existing.owner_subject_id,
        target_kind: TARGET_KIND_SUBMISSION.to_owned(),
        target_id: submission_id.to_owned(),
        action: CorrectionActionKind::Delete,
        reason_code,
        watermark_id,
        status: CorrectionJobStatus::Applying,
        source_applied: 0,
        projections_applied: 0,
        jobs_applied: 0,
        cache_applied: 0,
        restore_applied: 0,
        remaining_consumers: CANONICAL_LANES.to_vec(),
        created_at: now,
        updated_at: now,
        idempotency_key: idempotency_key.to_owned(),
        request_digest: request_digest.clone(),
    };
    state.correction_jobs.insert(correction_id.clone(), job);

    let result = json!({
        "submission_id": submission_id,
        "version": new_version,
        "state": "DELETION_PENDING",
        "correction_id": correction_id,
    });
    store::record_idempotency(
        state,
        &idem_scope_tag,
        idempotency_key,
        &request_digest,
        &result.to_string(),
    );

    Ok(result)
}

pub(crate) fn read_correction(
    state: &PrivacyState,
    authority: &AuthorityState,
    ext: &ExternalPrivacyControlState,
    actor: &VerifiedPrivacyActor,
    scope_input: PrivacyScopeInput,
    correction_id: &str,
    now: i64,
) -> Result<Value, PrivacyError> {
    let scope = resolve_scope(scope_input, actor)?;
    store::validate_opaque_id(correction_id)?;
    ensure_authority_open(state, ext, actor, &scope)?;

    let job = state
        .correction_jobs
        .get(correction_id)
        .ok_or(PrivacyError::NotFound)?;
    if job.scope != scope {
        return Err(PrivacyError::Forbidden);
    }

    let allowed = if job.owner_subject_id == actor.subject_id {
        true
    } else if let PrivacyScope::Tenant { ref tenant_id } = scope {
        has_explicit_grant(
            authority,
            &actor.subject_id,
            tenant_id,
            Action::SubmissionPrivacy,
            now,
            ext,
        )
    } else {
        false
    };
    if !allowed {
        return Err(PrivacyError::Forbidden);
    }

    let remaining_projections: Vec<&'static str> = job
        .remaining_consumers
        .iter()
        .copied()
        .map(lane_label)
        .collect();

    Ok(json!({
        "correction_id": job.correction_id,
        "state": correction_status_label(job.status),
        "version": job.version,
        "remaining_projections": remaining_projections,
    }))
}

pub(crate) fn read_submission_current(
    state: &PrivacyState,
    authority: &AuthorityState,
    ext: &ExternalPrivacyControlState,
    actor: &VerifiedPrivacyActor,
    scope_input: PrivacyScopeInput,
    submission_id: &str,
    now: i64,
) -> Result<Value, PrivacyError> {
    let scope = resolve_scope(scope_input, actor)?;
    let PrivacyScope::Tenant { ref tenant_id } = scope else {
        return Err(PrivacyError::WrongRealm);
    };
    store::validate_opaque_id(submission_id)?;

    enforce_read_gate(
        state,
        ext,
        DataCategory::AnswerSubmission,
        DataPurpose::SubmissionProcessing,
        actor,
        &scope,
        submission_id,
        now,
    )?;

    let sub = state
        .submissions
        .get(submission_id)
        .ok_or(PrivacyError::NotFound)?;
    if sub.tenant_id != *tenant_id {
        return Err(PrivacyError::Forbidden);
    }

    authorize_submission_action(
        state,
        authority,
        ext,
        actor,
        &scope,
        sub,
        RegisterUsage::Read,
        now,
    )?;

    if matches!(
        sub.state,
        SubmissionState::DeletionPending | SubmissionState::Deleted
    ) {
        return Err(PrivacyError::NotFound);
    }
    if DataRegister::is_retention_expired(
        DataCategory::AnswerSubmission,
        sub.retention_anchor_at,
        now,
        ext.restore_horizon_ts,
    ) {
        return Err(PrivacyError::Expired);
    }

    Ok(json!({
        "submission_id": sub.id,
        "tenant_id": sub.tenant_id,
        "version": sub.version,
        "choice_id": sub.choice_id,
        "answer_text": sub.answer_text,
        "state": sub.state,
        "updated_at": store::format_rfc3339_utc(sub.updated_at),
    }))
}

pub(crate) fn delete_global_profile(
    state: &mut PrivacyState,
    ext: &mut ExternalPrivacyControlState,
    actor: &VerifiedPrivacyActor,
    expected_version: u64,
    idempotency_key: &str,
    now: i64,
) -> Result<Value, PrivacyError> {
    let scope = resolve_scope(PrivacyScopeInput::GlobalOwner {}, actor)?;
    store::validate_opaque_id(idempotency_key)?;
    if expected_version == 0 {
        return Err(PrivacyError::InvalidRequest);
    }

    ensure_authority_open(state, ext, actor, &scope)?;
    DataRegister::check_usage(
        DataCategory::Profile,
        RegisterUsage::Delete,
        scope.kind_str(),
        DataPurpose::OptionalProfile,
    )
    .map_err(|_| PrivacyError::PurposeDenied)?;

    let existing = state
        .global_profiles
        .values()
        .find(|p| {
            p.owner_subject_id == actor.subject_id
                && !matches!(
                    p.state,
                    GlobalProfileState::DeletionPending | GlobalProfileState::Deleted
                )
        })
        .or_else(|| {
            state
                .global_profiles
                .values()
                .find(|p| p.owner_subject_id == actor.subject_id)
        })
        .cloned()
        .ok_or(PrivacyError::NotFound)?;
    let profile_id = existing.profile_id.clone();

    let request_digest = canonical_request_digest(&DeleteGlobalProfileDigest {
        op: "CR13_GLOBAL_PROFILE_DELETE",
        scope: &scope,
        profile_id: &profile_id,
        expected_version,
    })?;
    let idem_scope_tag = format!(
        "cr13.global_profile.delete:{}:{}",
        scope.scope_key(),
        actor.subject_id
    );

    if let Some(cached_json) =
        store::check_idempotency(state, &idem_scope_tag, idempotency_key, &request_digest)?
    {
        return serde_json::from_str(&cached_json).map_err(|_| PrivacyError::StorageUnavailable);
    }

    authorize_global_profile_owner(state, ext, actor, &scope, Some(&existing))?;

    if matches!(
        existing.state,
        GlobalProfileState::DeletionPending | GlobalProfileState::Deleted
    ) {
        return Err(PrivacyError::InvalidState);
    }
    if existing.version != expected_version {
        return Err(PrivacyError::VersionConflict);
    }

    let new_version = expected_version
        .checked_add(1)
        .ok_or(PrivacyError::InvalidState)?;
    let correction_id = store::fresh_id("corr")?;
    let watermark = build_sealed_watermark(
        state,
        ext,
        &scope,
        TARGET_KIND_GLOBAL_PROFILE,
        &profile_id,
        CorrectionActionKind::GlobalProfileDelete,
        new_version,
        now,
    )?;
    let watermark_id = watermark.id.clone();
    let tombstone = build_tombstone(
        &scope,
        DataCategory::Profile,
        TARGET_KIND_GLOBAL_PROFILE,
        &profile_id,
        &watermark_id,
        now,
        watermark.retention_until,
    )?;

    sync_derived_store_generations(state);
    let _ = store::next_seq(state);
    let privacy_epoch = store::bump_scope_epoch(state, &scope);

    let profile = state
        .global_profiles
        .get_mut(&profile_id)
        .ok_or(PrivacyError::NotFound)?;
    profile.version = new_version;
    profile.display_name = None;
    profile.bio = None;
    profile.context_ids.clear();
    profile.state = GlobalProfileState::DeletionPending;
    profile.privacy_epoch = privacy_epoch;
    profile.updated_at = now;

    state.cache.entries.remove(&profile_id);
    state.cache.evicted_ids.insert(profile_id.clone());
    state.projections.invalidated_ids.insert(profile_id.clone());
    state.jobs.pending_job_ids.insert(profile_id.clone());

    state
        .tombstones
        .insert(tombstone.id.clone(), tombstone.clone());
    ext.tombstones.push(tombstone);

    state
        .watermarks
        .insert(watermark_id.clone(), watermark.clone());
    ext.watermarks.push(watermark);

    let job = CorrectionJob {
        correction_id: correction_id.clone(),
        version: 1,
        scope,
        owner_subject_id: actor.subject_id.clone(),
        target_kind: TARGET_KIND_GLOBAL_PROFILE.to_owned(),
        target_id: profile_id.clone(),
        action: CorrectionActionKind::GlobalProfileDelete,
        reason_code: Some("GLOBAL_PROFILE_DELETE".to_owned()),
        watermark_id: watermark_id.clone(),
        status: CorrectionJobStatus::Applying,
        source_applied: 0,
        projections_applied: 0,
        jobs_applied: 0,
        cache_applied: 0,
        restore_applied: 0,
        remaining_consumers: CANONICAL_LANES.to_vec(),
        created_at: now,
        updated_at: now,
        idempotency_key: idempotency_key.to_owned(),
        request_digest: request_digest.clone(),
    };
    state.correction_jobs.insert(correction_id.clone(), job);

    let result = json!({
        "profile_id": profile_id,
        "version": new_version,
        "state": "DELETION_PENDING",
        "correction_id": correction_id,
        "watermark_id": watermark_id,
    });
    store::record_idempotency(
        state,
        &idem_scope_tag,
        idempotency_key,
        &request_digest,
        &result.to_string(),
    );

    Ok(result)
}

pub(crate) fn purge_tenant_subject(
    state: &mut PrivacyState,
    ext: &mut ExternalPrivacyControlState,
    actor: &VerifiedPrivacyActor,
    tenant_id: &str,
    target_subject_id: &str,
    now: i64,
) -> Result<Value, PrivacyError> {
    store::validate_opaque_id(tenant_id)?;
    store::validate_opaque_id(target_subject_id)?;

    if actor.session_scope_kind != "TENANT" || actor.session_scope_id != tenant_id {
        return Err(PrivacyError::WrongRealm);
    }
    let scope = resolve_scope(
        PrivacyScopeInput::Tenant {
            tenant_id: tenant_id.to_owned(),
        },
        actor,
    )?;
    ensure_authority_open(state, ext, actor, &scope)?;
    DataRegister::check_usage(
        DataCategory::AnswerSubmission,
        RegisterUsage::Delete,
        scope.kind_str(),
        DataPurpose::SubmissionProcessing,
    )
    .map_err(|_| PrivacyError::PurposeDenied)?;

    let matching_ids: Vec<(String, u64)> = state
        .submissions
        .values()
        .filter(|s| s.tenant_id == tenant_id && s.owner_subject_id == target_subject_id)
        .map(|s| {
            let target_ver = if matches!(
                s.state,
                SubmissionState::DeletionPending | SubmissionState::Deleted
            ) {
                s.version
            } else {
                s.version.saturating_add(1)
            };
            (s.id.clone(), target_ver)
        })
        .collect();

    let purge_watermark = build_sealed_watermark(
        state,
        ext,
        &scope,
        TARGET_KIND_TENANT_SUBJECT,
        target_subject_id,
        CorrectionActionKind::TenantPurge,
        1,
        now,
    )?;
    let purge_tombstone = build_tombstone(
        &scope,
        DataCategory::AnswerSubmission,
        TARGET_KIND_TENANT_SUBJECT,
        target_subject_id,
        &purge_watermark.id,
        now,
        purge_watermark.retention_until,
    )?;
    let purge_correction_id = store::fresh_id("corr")?;

    let mut sub_artifacts: Vec<(String, u64, String, PrivacyWatermark, TombstoneMarker)> =
        Vec::with_capacity(matching_ids.len());
    for (sub_id, next_ver) in matching_ids {
        let corr_id = store::fresh_id("corr")?;
        let wm = build_sealed_watermark(
            state,
            ext,
            &scope,
            TARGET_KIND_SUBMISSION,
            &sub_id,
            CorrectionActionKind::TenantPurge,
            next_ver,
            now,
        )?;
        let tomb = build_tombstone(
            &scope,
            DataCategory::AnswerSubmission,
            TARGET_KIND_SUBMISSION,
            &sub_id,
            &wm.id,
            now,
            wm.retention_until,
        )?;
        sub_artifacts.push((sub_id, next_ver, corr_id, wm, tomb));
    }

    sync_derived_store_generations(state);
    let _ = store::next_seq(state);
    let _ = store::bump_scope_epoch(state, &scope);

    state
        .tenant_purged_subjects
        .insert(format!("{tenant_id}|{target_subject_id}"));

    let mut purged_submission_ids = Vec::with_capacity(sub_artifacts.len());
    let mut submission_watermark_ids = Vec::with_capacity(sub_artifacts.len());

    for (sub_id, next_ver, corr_id, wm, tomb) in sub_artifacts {
        if let Some(sub) = state.submissions.get_mut(&sub_id) {
            sub.answer_text = None;
            sub.internal_custody_note = None;
            if !matches!(
                sub.state,
                SubmissionState::DeletionPending | SubmissionState::Deleted
            ) {
                sub.state = SubmissionState::DeletionPending;
                sub.version = next_ver;
                sub.updated_at = now;
            }
        }
        state.projections.submissions.remove(&sub_id);
        state.projections.invalidated_ids.insert(sub_id.clone());
        state
            .projections
            .stale_cache_bypassed
            .insert(sub_id.clone());
        state.cache.entries.remove(&sub_id);
        state.cache.evicted_ids.insert(sub_id.clone());
        state.jobs.pending_job_ids.insert(sub_id.clone());

        let wm_id = wm.id.clone();
        state.tombstones.insert(tomb.id.clone(), tomb.clone());
        ext.tombstones.push(tomb);
        state.watermarks.insert(wm_id.clone(), wm.clone());
        ext.watermarks.push(wm);

        let sub_digest = store::sha256_hex(
            format!("DEV22_TENANT_PURGE_SUB:{tenant_id}:{target_subject_id}:{sub_id}:{now}")
                .as_bytes(),
        );
        let sub_job = CorrectionJob {
            correction_id: corr_id.clone(),
            version: 1,
            scope: scope.clone(),
            owner_subject_id: target_subject_id.to_owned(),
            target_kind: TARGET_KIND_SUBMISSION.to_owned(),
            target_id: sub_id.clone(),
            action: CorrectionActionKind::TenantPurge,
            reason_code: Some("TENANT_SUBJECT_PURGE".to_owned()),
            watermark_id: wm_id.clone(),
            status: CorrectionJobStatus::Applying,
            source_applied: 0,
            projections_applied: 0,
            jobs_applied: 0,
            cache_applied: 0,
            restore_applied: 0,
            remaining_consumers: CANONICAL_LANES.to_vec(),
            created_at: now,
            updated_at: now,
            idempotency_key: format!("purge-{corr_id}"),
            request_digest: sub_digest,
        };
        state.correction_jobs.insert(corr_id, sub_job);

        purged_submission_ids.push(sub_id);
        submission_watermark_ids.push(wm_id);
    }

    let purge_watermark_id = purge_watermark.id.clone();
    state
        .jobs
        .pending_job_ids
        .insert(target_subject_id.to_owned());
    state
        .tombstones
        .insert(purge_tombstone.id.clone(), purge_tombstone.clone());
    ext.tombstones.push(purge_tombstone);
    state
        .watermarks
        .insert(purge_watermark_id.clone(), purge_watermark.clone());
    ext.watermarks.push(purge_watermark);

    let purge_digest = store::sha256_hex(
        format!("DEV22_TENANT_PURGE_SUBJECT:{tenant_id}:{target_subject_id}:{now}").as_bytes(),
    );
    let purge_job = CorrectionJob {
        correction_id: purge_correction_id.clone(),
        version: 1,
        scope,
        owner_subject_id: target_subject_id.to_owned(),
        target_kind: TARGET_KIND_TENANT_SUBJECT.to_owned(),
        target_id: target_subject_id.to_owned(),
        action: CorrectionActionKind::TenantPurge,
        reason_code: Some("TENANT_SUBJECT_PURGE".to_owned()),
        watermark_id: purge_watermark_id.clone(),
        status: CorrectionJobStatus::Applying,
        source_applied: 0,
        projections_applied: 0,
        jobs_applied: 0,
        cache_applied: 0,
        restore_applied: 0,
        remaining_consumers: CANONICAL_LANES.to_vec(),
        created_at: now,
        updated_at: now,
        idempotency_key: format!("purge-{purge_correction_id}"),
        request_digest: purge_digest,
    };
    state
        .correction_jobs
        .insert(purge_correction_id.clone(), purge_job);

    Ok(json!({
        "tenant_id": tenant_id,
        "target_subject_id": target_subject_id,
        "purged": true,
        "purged_submission_ids": purged_submission_ids,
        "submission_watermark_ids": submission_watermark_ids,
        "watermark_id": purge_watermark_id,
        "correction_id": purge_correction_id,
    }))
}

// ============================================================================
// DEV-28 Onboarding Privacy Bridge (Reuses DEV-22 Watermarks, Tombstones & Jobs)
// ============================================================================

/// Ensures `PrivacyState::store_registry` has all 5 canonical consumer lanes initialized
/// (`Source`, `Projection`, `Jobs`, `Cache`, `Restore`) with non-zero generations so
/// sealed 5-lane watermarks (`>=37d`) always succeed cleanly.
pub(crate) fn ensure_store_registry_initialized(state: &mut PrivacyState, now: i64) {
    let _ = now;
    if state.store_registry.revision == 0 {
        state.store_registry.revision = 1;
    }
    for lane in CANONICAL_LANES {
        let gen_entry = state.store_registry.generations.entry(lane).or_insert(1);
        if *gen_entry == 0 {
            *gen_entry = 1;
        }
    }
    state
        .store_registry
        .store_ids
        .entry(ConsumerLane::Source)
        .or_insert_with(|| "source-primary-1".to_owned());
    let proj_id = state
        .store_registry
        .store_ids
        .entry(ConsumerLane::Projection)
        .or_insert_with(|| "dev28_onboarding_analytics_projection".to_owned());
    if proj_id.is_empty() || proj_id == "projection-view-1" {
        *proj_id = "dev28_onboarding_analytics_projection".to_owned();
    }
    state
        .store_registry
        .store_ids
        .entry(ConsumerLane::Jobs)
        .or_insert_with(|| "jobs-queue-1".to_owned());
    state
        .store_registry
        .store_ids
        .entry(ConsumerLane::Cache)
        .or_insert_with(|| "cache-edge-1".to_owned());
    state
        .store_registry
        .store_ids
        .entry(ConsumerLane::Restore)
        .or_insert_with(|| "restore-vault-1".to_owned());
    sync_derived_store_generations(state);
}

/// Synchronizes a submitted onboarding record into `PrivacyState::submissions` (zero PII
/// text stored in summary projections) so DEV-22 correction/deletion watermarks attach
/// cleanly to the exact `submission_id`.
pub(crate) fn upsert_onboarding_submission_privacy(
    state: &mut PrivacyState,
    tenant_id: &str,
    submission_id: &str,
    owner_subject_id: &str,
    choice_id: &str,
    now: i64,
) -> Result<(), PrivacyError> {
    store::validate_opaque_id(tenant_id)?;
    store::validate_opaque_id(submission_id)?;
    store::validate_opaque_id(owner_subject_id)?;
    store::validate_opaque_id(choice_id)?;
    ensure_store_registry_initialized(state, now);

    if let Some(existing) = state.submissions.get_mut(submission_id) {
        if existing.tenant_id != tenant_id {
            return Err(PrivacyError::Forbidden);
        }
        if matches!(
            existing.state,
            SubmissionState::DeletionPending | SubmissionState::Deleted
        ) {
            return Err(PrivacyError::InvalidState);
        }
        existing.choice_id = choice_id.to_owned();
        existing.updated_at = now;
        return Ok(());
    }

    let _ = store::next_seq(state);
    let sub = SyntheticSubmission {
        id: submission_id.to_owned(),
        tenant_id: tenant_id.to_owned(),
        owner_subject_id: owner_subject_id.to_owned(),
        version: 1,
        choice_id: choice_id.to_owned(),
        answer_text: None,
        state: SubmissionState::Current,
        created_at: now,
        updated_at: now,
        retention_anchor_at: now,
        internal_custody_note: None,
    };
    let summary = format!("v1:{choice_id}");
    state.submissions.insert(submission_id.to_owned(), sub);
    state
        .projections
        .submissions
        .insert(submission_id.to_owned(), summary.clone());
    state.projections.invalidated_ids.remove(submission_id);
    state.projections.stale_cache_bypassed.remove(submission_id);
    state
        .cache
        .entries
        .insert(submission_id.to_owned(), summary);
    state.cache.evicted_ids.remove(submission_id);
    Ok(())
}

/// Records an onboarding `Correct` or `Delete` privacy action directly in `PrivacyState`,
/// reusing DEV-22 `build_sealed_watermark` (5 canonical lanes, `>=37d` retention),
/// `build_tombstone` (on `Delete`), and `CorrectionJob` (`APPLYING` with pending
/// `ConsumerLane::Restore` until the restore barrier confirms).
///
/// Returns `Ok((correction_id, target_revision))`; inspect `watermark_id_for_correction`
/// to read the sealed 5-lane `watermark_id`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn record_onboarding_privacy_action(
    state: &mut PrivacyState,
    authority: &AuthorityState,
    tenant_id: &str,
    submission_id: &str,
    actor_subject_id: &str,
    owner_subject_id: &str,
    choice_id: &str,
    action: CorrectionActionKind,
    now: i64,
    reason_code: Option<&str>,
) -> Result<(String, u64), PrivacyError> {
    store::validate_opaque_id(tenant_id)?;
    store::validate_opaque_id(submission_id)?;
    store::validate_opaque_id(actor_subject_id)?;
    store::validate_opaque_id(owner_subject_id)?;
    store::validate_opaque_id(choice_id)?;
    if let Some(rc) = reason_code {
        store::validate_opaque_id(rc)?;
    }
    if !matches!(
        action,
        CorrectionActionKind::Correct | CorrectionActionKind::Delete
    ) {
        return Err(PrivacyError::InvalidRequest);
    }

    ensure_store_registry_initialized(state, now);
    let ext = ExternalPrivacyControlState::default();

    if actor_subject_id != owner_subject_id && !authority.projects.is_empty() {
        let permitted = has_explicit_grant(
            authority,
            actor_subject_id,
            tenant_id,
            Action::SubmissionPrivacy,
            now,
            &ext,
        );
        if !permitted {
            return Err(PrivacyError::Forbidden);
        }
    }

    let scope = PrivacyScope::Tenant {
        tenant_id: tenant_id.to_owned(),
    };
    let register_usage = match action {
        CorrectionActionKind::Correct => RegisterUsage::Correct,
        CorrectionActionKind::Delete => RegisterUsage::Delete,
        _ => return Err(PrivacyError::InvalidRequest),
    };
    DataRegister::check_usage(
        DataCategory::AnswerSubmission,
        register_usage,
        scope.kind_str(),
        DataPurpose::SubmissionProcessing,
    )
    .map_err(|_| PrivacyError::PurposeDenied)?;

    if !state.submissions.contains_key(submission_id) {
        upsert_onboarding_submission_privacy(
            state,
            tenant_id,
            submission_id,
            owner_subject_id,
            choice_id,
            now,
        )?;
    }

    let existing_ver = {
        let existing = state
            .submissions
            .get(submission_id)
            .ok_or(PrivacyError::NotFound)?;
        if existing.tenant_id != tenant_id {
            return Err(PrivacyError::Forbidden);
        }
        if matches!(
            existing.state,
            SubmissionState::DeletionPending | SubmissionState::Deleted
        ) {
            return Err(PrivacyError::InvalidState);
        }
        existing.version
    };

    let target_revision = existing_ver
        .checked_add(1)
        .ok_or(PrivacyError::InvalidState)?;
    let correction_id = store::fresh_id("corr")?;
    let watermark = build_sealed_watermark(
        state,
        &ext,
        &scope,
        TARGET_KIND_SUBMISSION,
        submission_id,
        action,
        target_revision,
        now,
    )?;
    let watermark_id = watermark.id.clone();
    let retention_until = watermark.retention_until;

    let _ = store::next_seq(state);
    if let Some(sub) = state.submissions.get_mut(submission_id) {
        sub.version = target_revision;
        sub.updated_at = now;
        sub.answer_text = None;
        match action {
            CorrectionActionKind::Correct => {
                sub.choice_id = choice_id.to_owned();
                sub.state = SubmissionState::Corrected;
            }
            CorrectionActionKind::Delete => {
                sub.choice_id = "DELETED".to_owned();
                sub.state = SubmissionState::DeletionPending;
            }
            _ => {}
        }
    }

    let _ = store::bump_scope_epoch(state, &scope);

    state.projections.submissions.remove(submission_id);
    state
        .projections
        .invalidated_ids
        .insert(submission_id.to_owned());
    state
        .projections
        .stale_cache_bypassed
        .insert(submission_id.to_owned());
    state.cache.entries.remove(submission_id);
    state.cache.evicted_ids.insert(submission_id.to_owned());
    state.jobs.pending_job_ids.insert(submission_id.to_owned());

    if action == CorrectionActionKind::Delete {
        let tombstone = build_tombstone(
            &scope,
            DataCategory::AnswerSubmission,
            TARGET_KIND_SUBMISSION,
            submission_id,
            &watermark_id,
            now,
            retention_until,
        )?;
        state.tombstones.insert(tombstone.id.clone(), tombstone);
    }

    state.watermarks.insert(watermark_id.clone(), watermark);

    let req_digest = store::sha256_hex(
        format!(
            "DEV28_PRIVACY_ACTION:{}:{}:{}:{}:{}",
            tenant_id, submission_id, target_revision, choice_id, now
        )
        .as_bytes(),
    );
    let job = CorrectionJob {
        correction_id: correction_id.clone(),
        version: 1,
        scope,
        owner_subject_id: owner_subject_id.to_owned(),
        target_kind: TARGET_KIND_SUBMISSION.to_owned(),
        target_id: submission_id.to_owned(),
        action,
        reason_code: reason_code.map(str::to_owned),
        watermark_id,
        status: CorrectionJobStatus::Applying,
        source_applied: 1,
        projections_applied: 1,
        jobs_applied: 1,
        cache_applied: 1,
        restore_applied: 0,
        remaining_consumers: vec![ConsumerLane::Restore],
        created_at: now,
        updated_at: now,
        idempotency_key: format!("onb-{correction_id}"),
        request_digest: req_digest,
    };
    state.correction_jobs.insert(correction_id.clone(), job);

    Ok((correction_id, target_revision))
}

/// Returns the sealed `watermark_id` attached to `correction_id`, if present.
pub(crate) fn watermark_id_for_correction<'a>(
    state: &'a PrivacyState,
    correction_id: &str,
) -> Option<&'a str> {
    state
        .correction_jobs
        .get(correction_id)
        .map(|j| j.watermark_id.as_str())
}

/// Confirms the synthetic restore barrier for either a specific `correction_id` or all
/// currently `Applying` onboarding correction/deletion jobs, transitioning them to
/// `Confirmed`, marking watermarks `Confirmed`, and advancing `DeletionPending -> Deleted`.
///
/// Returns the confirmed submission IDs whose deletion jobs reached `Deleted`.
pub(crate) fn confirm_onboarding_restore_barrier(
    state: &mut PrivacyState,
    correction_id: Option<&str>,
    now: i64,
) -> Result<Vec<String>, PrivacyError> {
    ensure_store_registry_initialized(state, now);
    let target_ids: Vec<String> = match correction_id {
        Some(cid) => {
            store::validate_opaque_id(cid)?;
            if !state.correction_jobs.contains_key(cid) {
                return Err(PrivacyError::NotFound);
            }
            vec![cid.to_owned()]
        }
        None => state
            .correction_jobs
            .iter()
            .filter(|(_, job)| {
                job.target_kind == TARGET_KIND_SUBMISSION
                    && matches!(
                        job.status,
                        CorrectionJobStatus::Accepted | CorrectionJobStatus::Applying
                    )
            })
            .map(|(k, _)| k.clone())
            .collect(),
    };

    let mut confirmed_deleted_submissions = Vec::new();
    for cid in target_ids {
        let (wm_id, sub_id, is_delete) = {
            let Some(job) = state.correction_jobs.get_mut(&cid) else {
                continue;
            };
            job.restore_applied = 1;
            job.remaining_consumers.clear();
            job.status = CorrectionJobStatus::Confirmed;
            job.version = job.version.saturating_add(1);
            job.updated_at = now;
            (
                job.watermark_id.clone(),
                job.target_id.clone(),
                job.action == CorrectionActionKind::Delete,
            )
        };
        if let Some(wm) = state.watermarks.get_mut(&wm_id) {
            wm.state = WatermarkState::Confirmed;
            wm.version = wm.version.saturating_add(1);
            wm.updated_at = now;
        }
        state.restore_barrier.applied_watermark_ids.insert(wm_id);
        state.restore_barrier.last_transition_at = Some(now);
        state.jobs.pending_job_ids.remove(&sub_id);
        state.jobs.completed_job_ids.insert(sub_id.clone());
        if is_delete {
            if let Some(sub) = state.submissions.get_mut(&sub_id) {
                if sub.state == SubmissionState::DeletionPending {
                    sub.state = SubmissionState::Deleted;
                    sub.updated_at = now;
                }
            }
            confirmed_deleted_submissions.push(sub_id);
        }
    }
    Ok(confirmed_deleted_submissions)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_actor(subject_id: &str, tenant_id: &str) -> VerifiedPrivacyActor {
        VerifiedPrivacyActor::from_subject_session(
            subject_id,
            "sess-1",
            1,
            1,
            1,
            "TENANT",
            tenant_id,
        )
    }

    fn test_ext() -> ExternalPrivacyControlState {
        ExternalPrivacyControlState {
            control_epoch: 1,
            current_restore_generation: 1,
            ..ExternalPrivacyControlState::default()
        }
    }

    #[test]
    fn delete_global_profile_sets_deletion_pending_and_wipes_fields_until_quorum() {
        let mut state = PrivacyState::default();
        let mut ext = test_ext();
        let authority = AuthorityState::default();
        let actor = test_actor("subj-global-1", "tenant-a");
        let now = 1_700_000_100;

        let seeded = seed_global_profile(
            &mut state,
            "subj-global-1",
            Some("Alice Secret Name".to_owned()),
            Some("Alice Secret Bio".to_owned()),
            now,
        )
        .expect("seed global profile");
        assert_eq!(seeded.state, GlobalProfileState::Published);
        assert_eq!(seeded.version, 1);

        let res = delete_global_profile(
            &mut state,
            &mut ext,
            &actor,
            1,
            "idem-gprof-del-1",
            now + 10,
        )
        .expect("delete global profile");

        assert_eq!(res["profile_id"], seeded.profile_id);
        assert_eq!(res["version"], 2);
        assert_eq!(res["state"], "DELETION_PENDING");
        let corr_id = res["correction_id"].as_str().expect("correction_id");
        let wm_id = res["watermark_id"].as_str().expect("watermark_id");

        let persisted = state
            .global_profiles
            .get(&seeded.profile_id)
            .expect("persisted profile");
        assert_eq!(persisted.state, GlobalProfileState::DeletionPending);
        assert_eq!(persisted.version, 2);
        assert!(persisted.display_name.is_none());
        assert!(persisted.bio.is_none());
        assert!(persisted.context_ids.is_empty());

        let wm = state.watermarks.get(wm_id).expect("sealed watermark");
        assert!(wm.sealed);
        assert_eq!(wm.state, WatermarkState::Pending);
        assert_eq!(wm.required_consumers.len(), CANONICAL_LANES.len());

        let job = state.correction_jobs.get(corr_id).expect("correction job");
        assert_eq!(job.status, CorrectionJobStatus::Applying);
        assert_eq!(job.remaining_consumers, CANONICAL_LANES.to_vec());

        let read_corr = read_correction(
            &state,
            &authority,
            &ext,
            &actor,
            PrivacyScopeInput::GlobalOwner {},
            corr_id,
            now + 11,
        )
        .expect("read_correction works while DELETION_PENDING");
        assert_eq!(read_corr["correction_id"], corr_id);
        assert_eq!(read_corr["state"], "APPLYING");
        assert_eq!(
            read_corr["remaining_projections"].as_array().map(Vec::len),
            Some(5)
        );
        let read_corr_str = read_corr.to_string();
        assert!(!read_corr_str.contains("Alice Secret"));

        let scope = PrivacyScope::GlobalOwner {
            owner_subject_id: "subj-global-1".to_owned(),
        };
        assert_eq!(
            enforce_read_gate(
                &state,
                &ext,
                DataCategory::Profile,
                DataPurpose::OptionalProfile,
                &actor,
                &scope,
                &seeded.profile_id,
                now + 11,
            ),
            Err(PrivacyError::QuorumIncomplete)
        );

        let replay = delete_global_profile(
            &mut state,
            &mut ext,
            &actor,
            1,
            "idem-gprof-del-1",
            now + 12,
        )
        .expect("idempotent replay succeeds");
        assert_eq!(replay, res);

        assert_eq!(
            delete_global_profile(
                &mut state,
                &mut ext,
                &actor,
                2,
                "idem-gprof-del-2",
                now + 13,
            ),
            Err(PrivacyError::InvalidState)
        );
    }

    #[test]
    fn delete_global_profile_never_touches_tenant_submissions_or_purged_subjects() {
        let mut state = PrivacyState::default();
        let mut ext = test_ext();
        let actor = test_actor("subj-dual-1", "tenant-a");
        let now = 1_700_000_200;

        let sub = seed_synthetic_submission(
            &mut state,
            &mut ext,
            "tenant-a",
            "subj-dual-1",
            "choice-1",
            Some("tenant answer".to_owned()),
            None,
            now,
            now,
        )
        .expect("seed submission");
        let _prof = seed_global_profile(
            &mut state,
            "subj-dual-1",
            Some("Public Name".to_owned()),
            None,
            now,
        )
        .expect("seed profile");

        let res = delete_global_profile(
            &mut state,
            &mut ext,
            &actor,
            1,
            "idem-dual-1",
            now + 5,
        )
        .expect("delete global profile");
        assert_eq!(res["state"], "DELETION_PENDING");

        assert!(state.tenant_purged_subjects.is_empty());
        let stored_sub = state.submissions.get(&sub.id).expect("tenant submission");
        assert_eq!(stored_sub.state, SubmissionState::Current);
        assert_eq!(stored_sub.version, 1);
    }

    #[test]
    fn onboarding_privacy_bridge_seals_5_lane_watermark_tombstone_and_confirms_restore_barrier() {
        let mut state = PrivacyState::default();
        let authority = AuthorityState::default();
        let now = 1_796_558_400;

        ensure_store_registry_initialized(&mut state, now);
        assert_eq!(state.store_registry.generations.len(), CANONICAL_LANES.len());

        let (corr_id, rev_c) = record_onboarding_privacy_action(
            &mut state,
            &authority,
            "proj-alpha",
            "sub-onb-1",
            "subj-applicant",
            "subj-applicant",
            "ch-tg",
            CorrectionActionKind::Correct,
            now,
            Some("USER_CORRECTION"),
        )
        .expect("correct action succeeds");
        assert_eq!(rev_c, 2);
        let wm_c = watermark_id_for_correction(&state, &corr_id)
            .expect("watermark attached")
            .to_owned();
        assert_eq!(state.watermarks[&wm_c].required_consumers.len(), 5);
        assert!(state.watermarks[&wm_c].retention_until >= now + RETENTION_PRIVACY_LEDGER_MIN_SECS);
        assert_eq!(state.correction_jobs[&corr_id].status, CorrectionJobStatus::Applying);
        assert_eq!(
            state.correction_jobs[&corr_id].remaining_consumers,
            vec![ConsumerLane::Restore]
        );

        let (del_id, rev_d) = record_onboarding_privacy_action(
            &mut state,
            &authority,
            "proj-alpha",
            "sub-onb-1",
            "subj-applicant",
            "subj-applicant",
            "DELETED",
            CorrectionActionKind::Delete,
            now + 10,
            Some("USER_DELETE"),
        )
        .expect("delete action succeeds");
        assert_eq!(rev_d, 3);
        assert_eq!(
            state.submissions["sub-onb-1"].state,
            SubmissionState::DeletionPending
        );
        assert_eq!(state.tombstones.len(), 1);

        let confirmed = confirm_onboarding_restore_barrier(&mut state, Some(&del_id), now + 20)
            .expect("confirm restore barrier");
        assert_eq!(confirmed, vec!["sub-onb-1".to_owned()]);
        assert_eq!(state.submissions["sub-onb-1"].state, SubmissionState::Deleted);
        assert_eq!(state.correction_jobs[&del_id].status, CorrectionJobStatus::Confirmed);
        assert!(state.correction_jobs[&del_id].remaining_consumers.is_empty());
    }
}

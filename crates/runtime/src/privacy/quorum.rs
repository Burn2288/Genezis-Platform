//! Sealed 5-lane privacy manifests, real consumer execution, and exact quorum matching.
//! Completion requires distinct lane ACKs matching exact scope, target, revision,
//! manifest digest, and current store/restore generations; integer count alone never passes.
#![allow(dead_code)]

use super::{
    model::{
        ConsumerMember, CorrectionActionKind, CorrectionJobStatus, ExternalPrivacyControlState,
        GlobalProfileState, PrivacyError, PrivacyScope, PrivacyState, PrivacyStoreAck,
        PrivacyWatermark, SubmissionState, TombstoneMarker, WatermarkState,
    },
    register::{CANONICAL_LANES, ConsumerLane, DataCategory, RETENTION_PRIVACY_LEDGER_MIN_SECS},
    store,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const FOUR_CLEANUP_LANES: [ConsumerLane; 4] = [
    ConsumerLane::Source,
    ConsumerLane::Projection,
    ConsumerLane::Jobs,
    ConsumerLane::Cache,
];

fn validate_scope(scope: &PrivacyScope) -> Result<(), PrivacyError> {
    match scope {
        PrivacyScope::Tenant { tenant_id } => store::validate_opaque_id(tenant_id),
        PrivacyScope::GlobalOwner { owner_subject_id } => {
            store::validate_opaque_id(owner_subject_id)
        }
    }
}

fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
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

fn action_label(action: CorrectionActionKind) -> &'static str {
    match action {
        CorrectionActionKind::Correct => "CORRECT",
        CorrectionActionKind::Delete => "DELETE",
        CorrectionActionKind::TenantPurge => "TENANT_PURGE",
        CorrectionActionKind::GlobalProfileDelete => "GLOBAL_PROFILE_DELETE",
    }
}

fn upsert_ext_watermark(ext: &mut ExternalPrivacyControlState, wm: PrivacyWatermark) {
    if let Some(existing) = ext.watermarks.iter_mut().find(|entry| entry.id == wm.id) {
        *existing = wm;
    } else {
        ext.watermarks.push(wm);
    }
}

fn upsert_ack_vec(acks: &mut Vec<PrivacyStoreAck>, ack: PrivacyStoreAck) {
    if let Some(existing) = acks.iter_mut().find(|entry| {
        entry.watermark_id == ack.watermark_id
            && entry.lane == ack.lane
            && entry.store_id == ack.store_id
    }) {
        *existing = ack;
    } else {
        acks.push(ack);
    }
}

fn find_watermark<'a>(
    state: &'a PrivacyState,
    ext: &'a ExternalPrivacyControlState,
    watermark_id: &str,
) -> Result<&'a PrivacyWatermark, PrivacyError> {
    store::validate_opaque_id(watermark_id)?;
    let in_state = state.watermarks.get(watermark_id);
    let in_ext = ext
        .watermarks
        .iter()
        .rev()
        .find(|entry| entry.id == watermark_id);

    match (in_state, in_ext) {
        (Some(sw), Some(ew)) => {
            if sw.scope != ew.scope
                || sw.target_kind != ew.target_kind
                || sw.target_id != ew.target_id
                || sw.version != ew.version
                || sw.target_revision != ew.target_revision
                || sw.manifest_digest != ew.manifest_digest
                || sw.sealed != ew.sealed
            {
                return Err(PrivacyError::InvalidState);
            }
            Ok(sw)
        }
        (Some(sw), None) => Ok(sw),
        (None, Some(ew)) => Ok(ew),
        (None, None) => Err(PrivacyError::NotFound),
    }
}

fn verify_sealed_manifest(wm: &PrivacyWatermark) -> Result<(), PrivacyError> {
    if !wm.sealed || wm.version == 0 || wm.target_revision == 0 || wm.required_consumers.is_empty()
    {
        return Err(PrivacyError::InvalidState);
    }
    if !is_sha256_hex(&wm.manifest_digest) {
        return Err(PrivacyError::InvalidState);
    }

    let mut seen_lanes = BTreeSet::new();
    for member in &wm.required_consumers {
        if member.store_id.is_empty() || member.store_generation == 0 {
            return Err(PrivacyError::InvalidState);
        }
        if !seen_lanes.insert(member.lane) {
            return Err(PrivacyError::InvalidState);
        }
    }

    let recomputed = store::compute_manifest_digest(
        &wm.scope,
        &wm.target_kind,
        &wm.target_id,
        wm.version,
        wm.target_revision,
        &wm.required_consumers,
    )?;
    if recomputed != wm.manifest_digest {
        return Err(PrivacyError::InvalidState);
    }
    Ok(())
}

fn find_required_member<'a>(
    wm: &'a PrivacyWatermark,
    lane: ConsumerLane,
) -> Result<&'a ConsumerMember, PrivacyError> {
    wm.required_consumers
        .iter()
        .find(|member| member.lane == lane)
        .ok_or(PrivacyError::QuorumIncomplete)
}

fn verify_current_registry_for_member(
    state: &PrivacyState,
    ext: &ExternalPrivacyControlState,
    member: &ConsumerMember,
) -> Result<u64, PrivacyError> {
    let reg_store_id = state
        .store_registry
        .store_ids
        .get(&member.lane)
        .ok_or(PrivacyError::InvalidState)?;
    if reg_store_id.is_empty() || reg_store_id != &member.store_id {
        return Err(PrivacyError::StaleGeneration);
    }

    let reg_gen = state
        .store_registry
        .generations
        .get(&member.lane)
        .copied()
        .unwrap_or(0);
    if reg_gen == 0 || member.store_generation == 0 || reg_gen != member.store_generation {
        return Err(PrivacyError::StaleGeneration);
    }

    if member.lane == ConsumerLane::Restore
        && (ext.current_restore_generation == 0
            || ext.current_restore_generation != reg_gen
            || state.restore_barrier.restore_generation != ext.current_restore_generation)
    {
        return Err(PrivacyError::StaleGeneration);
    }

    Ok(reg_gen)
}

fn validate_ack_against_watermark(
    state: &PrivacyState,
    ext: &ExternalPrivacyControlState,
    wm: &PrivacyWatermark,
    ack: &PrivacyStoreAck,
) -> Result<(), PrivacyError> {
    store::validate_opaque_id(&ack.id)?;
    store::validate_opaque_id(&ack.watermark_id)?;
    store::validate_opaque_id(&ack.target_id)?;
    store::validate_opaque_id(&ack.store_id)?;
    if ack.version == 0 || ack.target_kind.is_empty() || ack.execution_digest.is_empty() {
        return Err(PrivacyError::InvalidRequest);
    }
    if ack.watermark_id != wm.id {
        return Err(PrivacyError::QuorumIncomplete);
    }
    if ack.scope != wm.scope {
        return Err(PrivacyError::Forbidden);
    }
    if ack.target_kind != wm.target_kind || ack.target_id != wm.target_id {
        return Err(PrivacyError::QuorumIncomplete);
    }
    if ack.watermark_revision != wm.version
        || ack.target_revision != wm.target_revision
        || ack.applied_revision < wm.target_revision
    {
        return Err(PrivacyError::StaleGeneration);
    }
    if !is_sha256_hex(&ack.manifest_digest) || ack.manifest_digest != wm.manifest_digest {
        return Err(PrivacyError::QuorumIncomplete);
    }

    let member = find_required_member(wm, ack.lane)?;
    if ack.store_id != member.store_id || ack.projection_kind != member.projection_kind {
        return Err(PrivacyError::QuorumIncomplete);
    }

    let current_gen = verify_current_registry_for_member(state, ext, member)?;
    if ack.store_generation == 0
        || ack.store_generation != member.store_generation
        || ack.store_generation != current_gen
    {
        return Err(PrivacyError::StaleGeneration);
    }
    if ack.lane == ConsumerLane::Restore && ack.store_generation != ext.current_restore_generation {
        return Err(PrivacyError::StaleGeneration);
    }

    Ok(())
}

struct QuorumSummary {
    watermark_id: String,
    watermark_revision: u64,
    target_revision: u64,
    scope: PrivacyScope,
    manifest_digest: String,
    confirmed: bool,
    present_lanes: Vec<ConsumerLane>,
    missing_lanes: Vec<ConsumerLane>,
    source_applied: u64,
    projections_applied: u64,
    jobs_applied: u64,
    cache_applied: u64,
    restore_applied: u64,
    checkpoint_ids: Vec<String>,
    missing_consumer_ids: Vec<String>,
}

impl QuorumSummary {
    fn into_json(self) -> Value {
        json!({
            "watermark_id": self.watermark_id,
            "watermark_revision": self.watermark_revision,
            "target_revision": self.target_revision,
            "scope": self.scope,
            "manifest_digest": self.manifest_digest,
            "confirmed": self.confirmed,
            "present_lanes": self.present_lanes,
            "missing_lanes": self.missing_lanes,
            "source_applied": self.source_applied,
            "projections_applied": self.projections_applied,
            "jobs_applied": self.jobs_applied,
            "cache_applied": self.cache_applied,
            "restore_applied": self.restore_applied,
            "checkpoint_ids": self.checkpoint_ids,
            "missing_consumer_ids": self.missing_consumer_ids,
        })
    }
}

fn evaluate_quorum_internal(
    state: &PrivacyState,
    ext: &ExternalPrivacyControlState,
    watermark_id: &str,
    require_restore_lane: bool,
) -> Result<QuorumSummary, PrivacyError> {
    let wm = find_watermark(state, ext, watermark_id)?;
    verify_sealed_manifest(wm)?;

    let checked_lanes: &[ConsumerLane] = if require_restore_lane {
        &CANONICAL_LANES
    } else {
        &FOUR_CLEANUP_LANES
    };

    let mut valid_by_lane: BTreeMap<ConsumerLane, String> = BTreeMap::new();
    for ack in ext.external_acks.iter().chain(state.acks.iter()) {
        if ack.watermark_id != wm.id {
            continue;
        }
        if valid_by_lane.contains_key(&ack.lane) {
            continue;
        }
        if validate_ack_against_watermark(state, ext, wm, ack).is_ok() {
            valid_by_lane.insert(ack.lane, ack.id.clone());
        }
    }

    let mut present_lanes = Vec::new();
    let mut missing_lanes = Vec::new();
    let mut checkpoint_ids = Vec::new();
    let mut missing_consumer_ids = Vec::new();

    for &lane in &CANONICAL_LANES {
        if let Some(ack_id) = valid_by_lane.get(&lane) {
            present_lanes.push(lane);
            checkpoint_ids.push(ack_id.clone());
        } else if checked_lanes.contains(&lane) {
            missing_lanes.push(lane);
            let missing_id = wm
                .required_consumers
                .iter()
                .find(|member| member.lane == lane)
                .map(|member| member.store_id.clone())
                .unwrap_or_else(|| format!("missing-{}", lane_label(lane)));
            missing_consumer_ids.push(missing_id);
        }
    }

    let job = state
        .correction_jobs
        .values()
        .find(|entry| entry.watermark_id == wm.id);

    let lane_applied = |lane: ConsumerLane, job_counter: u64| -> u64 {
        if valid_by_lane.contains_key(&lane) {
            job_counter.max(1)
        } else {
            0
        }
    };

    let source_applied = lane_applied(
        ConsumerLane::Source,
        job.map_or(0, |entry| entry.source_applied),
    );
    let projections_applied = lane_applied(
        ConsumerLane::Projection,
        job.map_or(0, |entry| entry.projections_applied),
    );
    let jobs_applied = lane_applied(
        ConsumerLane::Jobs,
        job.map_or(0, |entry| entry.jobs_applied),
    );
    let cache_applied = lane_applied(
        ConsumerLane::Cache,
        job.map_or(0, |entry| entry.cache_applied),
    );
    let restore_applied = lane_applied(
        ConsumerLane::Restore,
        job.map_or(0, |entry| entry.restore_applied),
    );

    let all_required_declared = checked_lanes
        .iter()
        .all(|lane| wm.required_consumers.iter().any(|m| m.lane == *lane));
    let confirmed = all_required_declared && missing_lanes.is_empty();

    Ok(QuorumSummary {
        watermark_id: wm.id.clone(),
        watermark_revision: wm.version,
        target_revision: wm.target_revision,
        scope: wm.scope.clone(),
        manifest_digest: wm.manifest_digest.clone(),
        confirmed,
        present_lanes,
        missing_lanes,
        source_applied,
        projections_applied,
        jobs_applied,
        cache_applied,
        restore_applied,
        checkpoint_ids,
        missing_consumer_ids,
    })
}

fn ensure_tombstone(
    state: &mut PrivacyState,
    ext: &mut ExternalPrivacyControlState,
    wm: &PrivacyWatermark,
    category: DataCategory,
    now: i64,
) -> Result<(), PrivacyError> {
    let exists_in_state = state
        .tombstones
        .values()
        .any(|marker| marker.watermark_id == wm.id);
    if !exists_in_state {
        let id = store::fresh_id("tomb")?;
        let target_id_hash = store::sha256_hex(
            format!("DEV22_TOMBSTONE_V1\0{}\0{}", wm.scope.scope_key(), wm.target_id).as_bytes(),
        );
        let marker = TombstoneMarker {
            id: id.clone(),
            scope: wm.scope.clone(),
            category,
            target_id_hash,
            watermark_id: wm.id.clone(),
            erased_at: now,
            retention_until: wm.retention_until,
        };
        state.tombstones.insert(id, marker.clone());
        if !ext
            .tombstones
            .iter()
            .any(|existing| existing.watermark_id == wm.id)
        {
            ext.tombstones.push(marker);
        }
    }
    Ok(())
}

fn collect_tenant_subject_submission_ids(
    state: &PrivacyState,
    tenant_id: &str,
    target_id: &str,
) -> Vec<String> {
    state
        .submissions
        .values()
        .filter(|sub| {
            sub.tenant_id == tenant_id
                && (sub.owner_subject_id == target_id || sub.id == target_id)
        })
        .map(|sub| sub.id.clone())
        .collect()
}

fn execute_source_lane(
    state: &mut PrivacyState,
    ext: &mut ExternalPrivacyControlState,
    wm: &PrivacyWatermark,
    now: i64,
) -> Result<String, PrivacyError> {
    let mut mutated_count: u64 = 0;

    match wm.action {
        CorrectionActionKind::Delete => {
            if let Some(sub) = state.submissions.get_mut(&wm.target_id) {
                if let Some(tid) = wm.scope.tenant_id() {
                    if sub.tenant_id != tid {
                        return Err(PrivacyError::Forbidden);
                    }
                }
                sub.answer_text = None;
                sub.internal_custody_note = None;
                sub.state = SubmissionState::DeletionPending;
                sub.updated_at = now;
                mutated_count = mutated_count.saturating_add(1);
            }
            ensure_tombstone(state, ext, wm, DataCategory::AnswerSubmission, now)?;
        }
        CorrectionActionKind::Correct => {
            if let Some(sub) = state.submissions.get_mut(&wm.target_id) {
                if let Some(tid) = wm.scope.tenant_id() {
                    if sub.tenant_id != tid {
                        return Err(PrivacyError::Forbidden);
                    }
                }
                if matches!(
                    sub.state,
                    SubmissionState::DeletionPending | SubmissionState::Deleted
                ) {
                    return Err(PrivacyError::InvalidState);
                }
                sub.state = SubmissionState::Corrected;
                sub.updated_at = now;
                mutated_count = mutated_count.saturating_add(1);
            }
        }
        CorrectionActionKind::GlobalProfileDelete => {
            let Some(owner_id) = wm.scope.global_owner_id() else {
                return Err(PrivacyError::Forbidden);
            };
            for profile in state.global_profiles.values_mut() {
                if profile.owner_subject_id == owner_id
                    && (profile.profile_id == wm.target_id
                        || profile.owner_subject_id == wm.target_id)
                {
                    profile.display_name = None;
                    profile.bio = None;
                    profile.context_ids.clear();
                    profile.state = GlobalProfileState::DeletionPending;
                    profile.updated_at = now;
                    mutated_count = mutated_count.saturating_add(1);
                }
            }
            ensure_tombstone(state, ext, wm, DataCategory::Profile, now)?;
        }
        CorrectionActionKind::TenantPurge => {
            let Some(tenant_id) = wm.scope.tenant_id() else {
                return Err(PrivacyError::Forbidden);
            };
            state
                .tenant_purged_subjects
                .insert(format!("{tenant_id}|{}", wm.target_id));
            let target_ids = collect_tenant_subject_submission_ids(state, tenant_id, &wm.target_id);
            for sub_id in target_ids {
                if let Some(sub) = state.submissions.get_mut(&sub_id) {
                    sub.answer_text = None;
                    sub.internal_custody_note = None;
                    sub.state = SubmissionState::DeletionPending;
                    sub.updated_at = now;
                    mutated_count = mutated_count.saturating_add(1);
                }
            }
            ensure_tombstone(state, ext, wm, DataCategory::AnswerSubmission, now)?;
        }
    }

    if let Some(job) = state
        .correction_jobs
        .values_mut()
        .find(|entry| entry.watermark_id == wm.id)
    {
        job.source_applied = job.source_applied.saturating_add(1);
        job.updated_at = now;
    }

    Ok(store::sha256_hex(
        format!(
            "DEV22_LANE_EXEC_V1\0SOURCE\0{}\0{}\0{}\0{}\0{}",
            wm.id,
            wm.target_id,
            action_label(wm.action),
            mutated_count,
            now
        )
        .as_bytes(),
    ))
}

fn execute_projection_lane(
    state: &mut PrivacyState,
    wm: &PrivacyWatermark,
    reg_gen: u64,
    now: i64,
) -> String {
    let mut touched_ids = vec![wm.target_id.clone()];
    if wm.action == CorrectionActionKind::TenantPurge {
        if let Some(tenant_id) = wm.scope.tenant_id() {
            touched_ids.extend(collect_tenant_subject_submission_ids(
                state,
                tenant_id,
                &wm.target_id,
            ));
        }
    }

    let mut updated_count: u64 = 0;
    for id in &touched_ids {
        if state.projections.submissions.remove(id).is_some() {
            updated_count = updated_count.saturating_add(1);
        }
        state.projections.invalidated_ids.insert(id.clone());
        state.projections.stale_cache_bypassed.insert(id.clone());
    }

    if wm.action == CorrectionActionKind::Correct {
        if let Some(sub) = state.submissions.get(&wm.target_id) {
            if sub.state == SubmissionState::Corrected {
                state
                    .projections
                    .submissions
                    .insert(sub.id.clone(), sub.choice_id.clone());
                updated_count = updated_count.saturating_add(1);
            }
        }
    }

    state.projections.generation = reg_gen;

    if let Some(job) = state
        .correction_jobs
        .values_mut()
        .find(|entry| entry.watermark_id == wm.id)
    {
        job.projections_applied = job.projections_applied.saturating_add(1);
        job.updated_at = now;
    }

    store::sha256_hex(
        format!(
            "DEV22_LANE_EXEC_V1\0PROJECTION\0{}\0{}\0{}\0{}\0{}",
            wm.id, wm.target_id, reg_gen, updated_count, now
        )
        .as_bytes(),
    )
}

fn execute_jobs_lane(
    state: &mut PrivacyState,
    wm: &PrivacyWatermark,
    reg_gen: u64,
    now: i64,
) -> String {
    let mut match_tokens = vec![wm.id.clone(), wm.target_id.clone()];
    if wm.action == CorrectionActionKind::TenantPurge {
        if let Some(tenant_id) = wm.scope.tenant_id() {
            match_tokens.extend(collect_tenant_subject_submission_ids(
                state,
                tenant_id,
                &wm.target_id,
            ));
        }
    }

    let matched_pending: Vec<String> = state
        .jobs
        .pending_job_ids
        .iter()
        .filter(|job_id| match_tokens.iter().any(|tok| job_id.contains(tok.as_str())))
        .cloned()
        .collect();

    let mut processed_count: u64 = 0;
    for job_id in matched_pending {
        state.jobs.pending_job_ids.remove(&job_id);
        match wm.action {
            CorrectionActionKind::Correct => {
                state.jobs.completed_job_ids.insert(job_id);
            }
            CorrectionActionKind::Delete
            | CorrectionActionKind::TenantPurge
            | CorrectionActionKind::GlobalProfileDelete => {
                state.jobs.cancelled_job_ids.insert(job_id);
            }
        }
        processed_count = processed_count.saturating_add(1);
    }

    let marker_job_id = format!("privacy-lane:{}:{}", wm.id, wm.target_id);
    state.jobs.completed_job_ids.insert(marker_job_id);
    // unknown_effect_ids is intentionally NEVER modified or auto-replayed.
    state.jobs.generation = reg_gen;

    if let Some(job) = state
        .correction_jobs
        .values_mut()
        .find(|entry| entry.watermark_id == wm.id)
    {
        job.jobs_applied = job.jobs_applied.saturating_add(1);
        job.updated_at = now;
    }

    store::sha256_hex(
        format!(
            "DEV22_LANE_EXEC_V1\0JOBS\0{}\0{}\0{}\0{}\0{}",
            wm.id, wm.target_id, reg_gen, processed_count, now
        )
        .as_bytes(),
    )
}

fn execute_cache_lane(
    state: &mut PrivacyState,
    wm: &PrivacyWatermark,
    reg_gen: u64,
    now: i64,
) -> String {
    let mut match_tokens = vec![wm.target_id.clone()];
    if wm.action == CorrectionActionKind::TenantPurge {
        if let Some(tenant_id) = wm.scope.tenant_id() {
            match_tokens.extend(collect_tenant_subject_submission_ids(
                state,
                tenant_id,
                &wm.target_id,
            ));
        }
    }

    let keys_to_evict: Vec<String> = state
        .cache
        .entries
        .keys()
        .filter(|key| match_tokens.iter().any(|tok| key.contains(tok.as_str())))
        .cloned()
        .collect();

    let mut evicted_count: u64 = 0;
    for key in keys_to_evict {
        if state.cache.entries.remove(&key).is_some() {
            evicted_count = evicted_count.saturating_add(1);
        }
        state.cache.evicted_ids.insert(key);
    }
    for tok in match_tokens {
        state.cache.evicted_ids.insert(tok);
    }

    state.cache.generation = reg_gen;

    if let Some(job) = state
        .correction_jobs
        .values_mut()
        .find(|entry| entry.watermark_id == wm.id)
    {
        job.cache_applied = job.cache_applied.saturating_add(1);
        job.updated_at = now;
    }

    store::sha256_hex(
        format!(
            "DEV22_LANE_EXEC_V1\0CACHE\0{}\0{}\0{}\0{}\0{}",
            wm.id, wm.target_id, reg_gen, evicted_count, now
        )
        .as_bytes(),
    )
}

fn execute_restore_lane(
    state: &mut PrivacyState,
    ext: &ExternalPrivacyControlState,
    wm: &PrivacyWatermark,
    reg_gen: u64,
    now: i64,
) -> Result<String, PrivacyError> {
    if ext.current_restore_generation == 0
        || ext.current_restore_generation != reg_gen
        || state.restore_barrier.restore_generation != ext.current_restore_generation
    {
        return Err(PrivacyError::StaleGeneration);
    }

    state
        .restore_barrier
        .applied_watermark_ids
        .insert(wm.id.clone());

    if let Some(job) = state
        .correction_jobs
        .values_mut()
        .find(|entry| entry.watermark_id == wm.id)
    {
        job.restore_applied = job.restore_applied.saturating_add(1);
        job.updated_at = now;
    }

    Ok(store::sha256_hex(
        format!(
            "DEV22_LANE_EXEC_V1\0RESTORE\0{}\0{}\0{}\0{}\0{}",
            wm.id, ext.current_restore_generation, state.restore_barrier.fence_token, wm.manifest_digest, now
        )
        .as_bytes(),
    ))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn seal_watermark_manifest(
    state: &mut PrivacyState,
    ext: &mut ExternalPrivacyControlState,
    scope: &PrivacyScope,
    target_kind: &str,
    target_id: &str,
    action: CorrectionActionKind,
    target_revision: u64,
    now: i64,
) -> Result<PrivacyWatermark, PrivacyError> {
    validate_scope(scope)?;
    if target_kind.is_empty() || target_kind.len() > 128 || target_revision == 0 {
        return Err(PrivacyError::InvalidRequest);
    }
    store::validate_opaque_id(target_id)?;

    let mut required_consumers = Vec::with_capacity(CANONICAL_LANES.len());
    for lane in CANONICAL_LANES {
        let store_id = state
            .store_registry
            .store_ids
            .get(&lane)
            .ok_or(PrivacyError::InvalidState)?;
        store::validate_opaque_id(store_id).map_err(|_| PrivacyError::InvalidState)?;

        let store_generation = state
            .store_registry
            .generations
            .get(&lane)
            .copied()
            .unwrap_or(0);
        if store_generation == 0 {
            return Err(PrivacyError::InvalidState);
        }

        if lane == ConsumerLane::Restore {
            if ext.current_restore_generation == 0 {
                return Err(PrivacyError::InvalidState);
            }
            if ext.current_restore_generation != store_generation
                || state.restore_barrier.restore_generation != ext.current_restore_generation
            {
                return Err(PrivacyError::StaleGeneration);
            }
        }

        required_consumers.push(ConsumerMember {
            lane,
            store_id: store_id.clone(),
            store_generation,
            projection_kind: None,
        });
    }

    let version = 1u64;
    let manifest_digest = store::compute_manifest_digest(
        scope,
        target_kind,
        target_id,
        version,
        target_revision,
        &required_consumers,
    )?;

    let min_retention = now.saturating_add(RETENTION_PRIVACY_LEDGER_MIN_SECS);
    let retention_until = ext
        .restore_horizon_ts
        .map_or(min_retention, |horizon| min_retention.max(horizon));

    let id = store::fresh_id("wm")?;
    let _seq = store::next_seq(state);

    let watermark = PrivacyWatermark {
        id: id.clone(),
        version,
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
    };

    state.watermarks.insert(id, watermark.clone());
    upsert_ext_watermark(ext, watermark.clone());
    Ok(watermark)
}

pub(crate) fn run_consumer_lane(
    state: &mut PrivacyState,
    ext: &mut ExternalPrivacyControlState,
    watermark_id: &str,
    lane: ConsumerLane,
    now: i64,
) -> Result<PrivacyStoreAck, PrivacyError> {
    let wm = find_watermark(state, ext, watermark_id)?.clone();
    verify_sealed_manifest(&wm)?;
    let member = find_required_member(&wm, lane)?.clone();
    let reg_gen = verify_current_registry_for_member(state, ext, &member)?;

    let execution_digest = match lane {
        ConsumerLane::Source => execute_source_lane(state, ext, &wm, now)?,
        ConsumerLane::Projection => execute_projection_lane(state, &wm, reg_gen, now),
        ConsumerLane::Jobs => execute_jobs_lane(state, &wm, reg_gen, now),
        ConsumerLane::Cache => execute_cache_lane(state, &wm, reg_gen, now),
        ConsumerLane::Restore => execute_restore_lane(state, ext, &wm, reg_gen, now)?,
    };

    let ack_generation = if lane == ConsumerLane::Restore {
        ext.current_restore_generation
    } else {
        member.store_generation
    };

    let ack = PrivacyStoreAck {
        id: store::fresh_id("ack")?,
        version: 1,
        watermark_id: wm.id.clone(),
        scope: wm.scope.clone(),
        target_kind: wm.target_kind.clone(),
        target_id: wm.target_id.clone(),
        lane,
        store_id: member.store_id.clone(),
        store_generation: ack_generation,
        projection_kind: member.projection_kind.clone(),
        watermark_revision: wm.version,
        target_revision: wm.target_revision,
        applied_revision: wm.target_revision,
        manifest_digest: wm.manifest_digest.clone(),
        execution_digest,
        acknowledged_at: now,
    };

    let _ = record_external_ack(state, ext, ack.clone(), now)?;
    Ok(ack)
}

pub(crate) fn run_four_cleanup_consumers(
    state: &mut PrivacyState,
    ext: &mut ExternalPrivacyControlState,
    watermark_id: &str,
    now: i64,
) -> Result<Vec<PrivacyStoreAck>, PrivacyError> {
    let mut acks = Vec::with_capacity(FOUR_CLEANUP_LANES.len());
    for lane in FOUR_CLEANUP_LANES {
        acks.push(run_consumer_lane(state, ext, watermark_id, lane, now)?);
    }
    Ok(acks)
}

pub(crate) fn run_restore_consumer_ack(
    state: &mut PrivacyState,
    ext: &mut ExternalPrivacyControlState,
    watermark_id: &str,
    now: i64,
) -> Result<PrivacyStoreAck, PrivacyError> {
    run_consumer_lane(state, ext, watermark_id, ConsumerLane::Restore, now)
}

fn finalize_confirmed_target_state(state: &mut PrivacyState, wm: &PrivacyWatermark, now: i64) {
    match wm.action {
        CorrectionActionKind::Delete => {
            if let Some(tid) = wm.scope.tenant_id() {
                if let Some(sub) = state.submissions.get_mut(&wm.target_id) {
                    if sub.tenant_id == tid {
                        sub.answer_text = None;
                        sub.internal_custody_note = None;
                        sub.state = SubmissionState::Deleted;
                        sub.updated_at = now;
                    }
                }
            }
        }
        CorrectionActionKind::GlobalProfileDelete => {
            if let Some(owner_id) = wm.scope.global_owner_id() {
                for profile in state.global_profiles.values_mut() {
                    if profile.owner_subject_id == owner_id
                        && (profile.profile_id == wm.target_id
                            || profile.owner_subject_id == wm.target_id)
                    {
                        profile.display_name = None;
                        profile.bio = None;
                        profile.context_ids.clear();
                        profile.state = GlobalProfileState::Deleted;
                        profile.updated_at = now;
                    }
                }
            }
        }
        CorrectionActionKind::TenantPurge => {
            if let Some(tenant_id) = wm.scope.tenant_id() {
                let target_ids =
                    collect_tenant_subject_submission_ids(state, tenant_id, &wm.target_id);
                for sub_id in target_ids {
                    if let Some(sub) = state.submissions.get_mut(&sub_id) {
                        sub.answer_text = None;
                        sub.internal_custody_note = None;
                        sub.state = SubmissionState::Deleted;
                        sub.updated_at = now;
                    }
                }
            }
        }
        CorrectionActionKind::Correct => {}
    }
}

pub(crate) fn record_external_ack(
    state: &mut PrivacyState,
    ext: &mut ExternalPrivacyControlState,
    ack: PrivacyStoreAck,
    now: i64,
) -> Result<Value, PrivacyError> {
    let wm = find_watermark(state, ext, &ack.watermark_id)?.clone();
    verify_sealed_manifest(&wm)?;
    validate_ack_against_watermark(state, ext, &wm, &ack)?;

    if ack.lane == ConsumerLane::Restore {
        state
            .restore_barrier
            .applied_watermark_ids
            .insert(wm.id.clone());
    }

    upsert_ack_vec(&mut state.acks, ack.clone());
    upsert_ack_vec(&mut ext.external_acks, ack);

    let summary = evaluate_quorum_internal(state, ext, &wm.id, true)?;

    if let Some(job) = state
        .correction_jobs
        .values_mut()
        .find(|entry| entry.watermark_id == wm.id)
    {
        let prev_status = job.status;
        job.remaining_consumers = summary.missing_lanes.clone();
        if summary.confirmed {
            job.status = CorrectionJobStatus::Confirmed;
        } else if job.status == CorrectionJobStatus::Accepted && !summary.present_lanes.is_empty() {
            job.status = CorrectionJobStatus::Applying;
        }
        if job.status != prev_status {
            job.version = job.version.saturating_add(1);
        }
        job.updated_at = now;
    }

    if summary.confirmed {
        finalize_confirmed_target_state(state, &wm, now);
        let mut confirmed_wm = wm.clone();
        confirmed_wm.state = WatermarkState::Confirmed;
        confirmed_wm.updated_at = now;
        state
            .watermarks
            .insert(confirmed_wm.id.clone(), confirmed_wm.clone());
        upsert_ext_watermark(ext, confirmed_wm);
    }

    Ok(summary.into_json())
}

pub(crate) fn evaluate_quorum(
    state: &PrivacyState,
    ext: &ExternalPrivacyControlState,
    watermark_id: &str,
    require_restore_lane: bool,
) -> Result<Value, PrivacyError> {
    evaluate_quorum_internal(state, ext, watermark_id, require_restore_lane)
        .map(QuorumSummary::into_json)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::privacy::model::{
        CorrectionJob, SyntheticGlobalProfile, SyntheticSubmission,
    };

    fn fresh_states() -> (PrivacyState, ExternalPrivacyControlState) {
        let state = PrivacyState::default();
        let ext = ExternalPrivacyControlState {
            control_epoch: 1,
            current_restore_generation: 1,
            ..ExternalPrivacyControlState::default()
        };
        (state, ext)
    }

    fn seed_submission_with_caches(
        state: &mut PrivacyState,
        sub_id: &str,
        tenant_id: &str,
        owner_subject_id: &str,
        now: i64,
    ) {
        state.submissions.insert(
            sub_id.to_owned(),
            SyntheticSubmission {
                id: sub_id.to_owned(),
                tenant_id: tenant_id.to_owned(),
                owner_subject_id: owner_subject_id.to_owned(),
                version: 2,
                choice_id: "choice-a".to_owned(),
                answer_text: Some("private answer text".to_owned()),
                state: SubmissionState::DeletionPending,
                created_at: now - 100,
                updated_at: now,
                retention_anchor_at: now - 100,
                internal_custody_note: Some("internal custody secret".to_owned()),
            },
        );
        state
            .projections
            .submissions
            .insert(sub_id.to_owned(), "choice-a".to_owned());
        state
            .cache
            .entries
            .insert(format!("cache:{sub_id}"), "choice-a".to_owned());
        state
            .jobs
            .pending_job_ids
            .insert(format!("job:index:{sub_id}"));
        state
            .jobs
            .unknown_effect_ids
            .insert("unknown-eff-1".to_owned());
    }

    fn seed_job(
        state: &mut PrivacyState,
        correction_id: &str,
        wm: &PrivacyWatermark,
        owner_subject_id: &str,
        now: i64,
    ) {
        state.correction_jobs.insert(
            correction_id.to_owned(),
            CorrectionJob {
                correction_id: correction_id.to_owned(),
                version: 1,
                scope: wm.scope.clone(),
                owner_subject_id: owner_subject_id.to_owned(),
                target_kind: wm.target_kind.clone(),
                target_id: wm.target_id.clone(),
                action: wm.action,
                reason_code: Some("USER_REQUEST".to_owned()),
                watermark_id: wm.id.clone(),
                status: CorrectionJobStatus::Accepted,
                source_applied: 0,
                projections_applied: 0,
                jobs_applied: 0,
                cache_applied: 0,
                restore_applied: 0,
                remaining_consumers: CANONICAL_LANES.to_vec(),
                created_at: now,
                updated_at: now,
                idempotency_key: format!("idem-{correction_id}"),
                request_digest: store::sha256_hex(correction_id.as_bytes()),
            },
        );
    }

    #[test]
    fn seal_manifest_and_five_lane_quorum_for_tenant_and_global_owner() {
        let now = 1_700_000_000_i64;
        let (mut state, mut ext) = fresh_states();
        ext.restore_horizon_ts = Some(now + 45 * 86_400);

        seed_submission_with_caches(&mut state, "sub-1", "tenant-a", "subj-1", now);

        let tenant_scope = PrivacyScope::Tenant {
            tenant_id: "tenant-a".to_owned(),
        };
        let wm = seal_watermark_manifest(
            &mut state,
            &mut ext,
            &tenant_scope,
            "ANSWER_SUBMISSION",
            "sub-1",
            CorrectionActionKind::Delete,
            2,
            now,
        )
        .expect("seal tenant watermark");
        assert!(wm.sealed);
        assert_eq!(wm.required_consumers.len(), 5);
        assert_eq!(wm.retention_until, now + 45 * 86_400);
        seed_job(&mut state, "corr-1", &wm, "subj-1", now);

        let four_acks = run_four_cleanup_consumers(&mut state, &mut ext, &wm.id, now + 1)
            .expect("four cleanup lanes succeed");
        assert_eq!(four_acks.len(), 4);

        let sub = state.submissions.get("sub-1").expect("submission exists");
        assert_eq!(sub.state, SubmissionState::DeletionPending);
        assert_eq!(sub.answer_text, None);
        assert_eq!(sub.internal_custody_note, None);
        assert!(!state.projections.submissions.contains_key("sub-1"));
        assert!(state.projections.invalidated_ids.contains("sub-1"));
        assert!(!state.cache.entries.contains_key("cache:sub-1"));
        assert!(state.cache.evicted_ids.contains("cache:sub-1"));
        assert!(!state.jobs.pending_job_ids.contains("job:index:sub-1"));
        assert!(state.jobs.cancelled_job_ids.contains("job:index:sub-1"));
        assert!(state.jobs.unknown_effect_ids.contains("unknown-eff-1"));

        let partial_eval =
            evaluate_quorum(&state, &ext, &wm.id, true).expect("evaluate partial quorum");
        assert_eq!(partial_eval["confirmed"], false);
        assert_eq!(partial_eval["missing_lanes"], json!(["RESTORE"]));
        assert_eq!(partial_eval["restore_applied"], 0);
        assert_eq!(state.watermarks[&wm.id].state, WatermarkState::Pending);
        assert_eq!(
            state.correction_jobs["corr-1"].status,
            CorrectionJobStatus::Applying
        );

        let restore_ack = run_restore_consumer_ack(&mut state, &mut ext, &wm.id, now + 2)
            .expect("restore lane ack");
        assert_eq!(restore_ack.lane, ConsumerLane::Restore);
        assert!(state.restore_barrier.applied_watermark_ids.contains(&wm.id));

        let full_eval = evaluate_quorum(&state, &ext, &wm.id, true).expect("full 5-lane quorum");
        assert_eq!(full_eval["confirmed"], true);
        assert_eq!(full_eval["missing_lanes"], json!([]));
        assert_eq!(full_eval["source_applied"], 1);
        assert_eq!(full_eval["projections_applied"], 1);
        assert_eq!(full_eval["jobs_applied"], 1);
        assert_eq!(full_eval["cache_applied"], 1);
        assert_eq!(full_eval["restore_applied"], 1);
        assert_eq!(state.submissions["sub-1"].state, SubmissionState::Deleted);
        assert_eq!(state.watermarks[&wm.id].state, WatermarkState::Confirmed);
        assert_eq!(
            ext.watermarks
                .iter()
                .find(|entry| entry.id == wm.id)
                .map(|entry| entry.state),
            Some(WatermarkState::Confirmed)
        );
        assert_eq!(
            state.correction_jobs["corr-1"].status,
            CorrectionJobStatus::Confirmed
        );
        assert!(state.correction_jobs["corr-1"].remaining_consumers.is_empty());

        // Separate GLOBAL_OWNER 5-lane quorum flow.
        state.global_profiles.insert(
            "prof-1".to_owned(),
            SyntheticGlobalProfile {
                profile_id: "prof-1".to_owned(),
                owner_subject_id: "subj-1".to_owned(),
                version: 2,
                display_name: Some("Alice".to_owned()),
                bio: Some("Bio".to_owned()),
                context_ids: vec!["ctx-1".to_owned()],
                state: GlobalProfileState::DeletionPending,
                privacy_epoch: 2,
                created_at: now - 50,
                updated_at: now,
            },
        );
        let global_scope = PrivacyScope::GlobalOwner {
            owner_subject_id: "subj-1".to_owned(),
        };
        let gwm = seal_watermark_manifest(
            &mut state,
            &mut ext,
            &global_scope,
            "GLOBAL_PROFILE",
            "prof-1",
            CorrectionActionKind::GlobalProfileDelete,
            2,
            now + 5,
        )
        .expect("seal global watermark");
        seed_job(&mut state, "corr-global-1", &gwm, "subj-1", now + 5);

        // After SOURCE alone, personal fields are wiped but state MUST stay DeletionPending.
        run_consumer_lane(&mut state, &mut ext, &gwm.id, ConsumerLane::Source, now + 6)
            .expect("global source lane");
        let after_source = &state.global_profiles["prof-1"];
        assert_eq!(after_source.state, GlobalProfileState::DeletionPending);
        assert_eq!(after_source.display_name, None);
        assert_eq!(after_source.bio, None);
        assert!(after_source.context_ids.is_empty());
        assert_eq!(state.watermarks[&gwm.id].state, WatermarkState::Pending);
        assert_eq!(
            state.correction_jobs["corr-global-1"].status,
            CorrectionJobStatus::Applying
        );

        // After all 4 cleanup lanes (missing RESTORE), profile MUST still stay DeletionPending.
        run_consumer_lane(
            &mut state,
            &mut ext,
            &gwm.id,
            ConsumerLane::Projection,
            now + 6,
        )
        .expect("global projection lane");
        run_consumer_lane(&mut state, &mut ext, &gwm.id, ConsumerLane::Jobs, now + 6)
            .expect("global jobs lane");
        run_consumer_lane(&mut state, &mut ext, &gwm.id, ConsumerLane::Cache, now + 6)
            .expect("global cache lane");
        assert_eq!(
            state.global_profiles["prof-1"].state,
            GlobalProfileState::DeletionPending
        );
        let global_partial = evaluate_quorum(&state, &ext, &gwm.id, true).expect("global partial");
        assert_eq!(global_partial["confirmed"], false);
        assert_eq!(global_partial["missing_lanes"], json!(["RESTORE"]));
        assert_eq!(state.watermarks[&gwm.id].state, WatermarkState::Pending);
        assert_eq!(
            state.correction_jobs["corr-global-1"].status,
            CorrectionJobStatus::Applying
        );

        // Only exact 5th RESTORE ACK promotes profile, job, and watermark atomically.
        run_restore_consumer_ack(&mut state, &mut ext, &gwm.id, now + 7)
            .expect("global restore lane");
        let global_eval = evaluate_quorum(&state, &ext, &gwm.id, true).expect("global quorum");
        assert_eq!(global_eval["confirmed"], true);
        let profile = &state.global_profiles["prof-1"];
        assert_eq!(profile.state, GlobalProfileState::Deleted);
        assert_eq!(profile.display_name, None);
        assert_eq!(profile.bio, None);
        assert!(profile.context_ids.is_empty());
        assert_eq!(state.watermarks[&gwm.id].state, WatermarkState::Confirmed);
        assert_eq!(
            ext.watermarks
                .iter()
                .find(|entry| entry.id == gwm.id)
                .map(|entry| entry.state),
            Some(WatermarkState::Confirmed)
        );
        assert_eq!(
            state.correction_jobs["corr-global-1"].status,
            CorrectionJobStatus::Confirmed
        );
        assert!(
            state.correction_jobs["corr-global-1"]
                .remaining_consumers
                .is_empty()
        );
    }

    #[test]
    fn rejects_duplicate_lane_inflation_wrong_scope_target_digest_and_stale_generation() {
        let now = 1_700_000_000_i64;
        let (mut state, mut ext) = fresh_states();
        let tenant_scope = PrivacyScope::Tenant {
            tenant_id: "tenant-a".to_owned(),
        };
        let wm = seal_watermark_manifest(
            &mut state,
            &mut ext,
            &tenant_scope,
            "ANSWER_SUBMISSION",
            "sub-2",
            CorrectionActionKind::Delete,
            3,
            now,
        )
        .expect("seal watermark");

        // Submitting 5 duplicate SOURCE ACKs must NEVER reach 5-lane quorum.
        for i in 0..5 {
            let dup_ack = PrivacyStoreAck {
                id: format!("ack-src-{i}"),
                version: 1,
                watermark_id: wm.id.clone(),
                scope: tenant_scope.clone(),
                target_kind: wm.target_kind.clone(),
                target_id: wm.target_id.clone(),
                lane: ConsumerLane::Source,
                store_id: "source-primary-1".to_owned(),
                store_generation: 1,
                projection_kind: None,
                watermark_revision: wm.version,
                target_revision: wm.target_revision,
                applied_revision: wm.target_revision,
                manifest_digest: wm.manifest_digest.clone(),
                execution_digest: store::sha256_hex(format!("dup-{i}").as_bytes()),
                acknowledged_at: now + i,
            };
            let res = record_external_ack(&mut state, &mut ext, dup_ack, now + i)
                .expect("valid single lane ack");
            assert_eq!(res["confirmed"], false);
            assert_eq!(res["present_lanes"], json!(["SOURCE"]));
        }

        let base_ack = PrivacyStoreAck {
            id: "ack-proj-1".to_owned(),
            version: 1,
            watermark_id: wm.id.clone(),
            scope: tenant_scope.clone(),
            target_kind: wm.target_kind.clone(),
            target_id: wm.target_id.clone(),
            lane: ConsumerLane::Projection,
            store_id: "projection-view-1".to_owned(),
            store_generation: 1,
            projection_kind: None,
            watermark_revision: wm.version,
            target_revision: wm.target_revision,
            applied_revision: wm.target_revision,
            manifest_digest: wm.manifest_digest.clone(),
            execution_digest: store::sha256_hex(b"proj-exec"),
            acknowledged_at: now + 10,
        };

        // Wrong scope (GLOBAL_OWNER ACK on TENANT watermark).
        let mut wrong_scope = base_ack.clone();
        wrong_scope.scope = PrivacyScope::GlobalOwner {
            owner_subject_id: "subj-1".to_owned(),
        };
        assert_eq!(
            record_external_ack(&mut state, &mut ext, wrong_scope, now + 10),
            Err(PrivacyError::Forbidden)
        );

        // Wrong target id.
        let mut wrong_target = base_ack.clone();
        wrong_target.target_id = "sub-other".to_owned();
        assert_eq!(
            record_external_ack(&mut state, &mut ext, wrong_target, now + 10),
            Err(PrivacyError::QuorumIncomplete)
        );

        // Wrong manifest digest.
        let mut wrong_digest = base_ack.clone();
        wrong_digest.manifest_digest = "0".repeat(64);
        assert_eq!(
            record_external_ack(&mut state, &mut ext, wrong_digest, now + 10),
            Err(PrivacyError::QuorumIncomplete)
        );

        // Stale target revision.
        let mut stale_rev = base_ack.clone();
        stale_rev.target_revision = 2;
        assert_eq!(
            record_external_ack(&mut state, &mut ext, stale_rev, now + 10),
            Err(PrivacyError::StaleGeneration)
        );

        // Stale store generation.
        let mut stale_gen = base_ack;
        stale_gen.store_generation = 99;
        assert_eq!(
            record_external_ack(&mut state, &mut ext, stale_gen, now + 10),
            Err(PrivacyError::StaleGeneration)
        );

        // Advance external restore generation: stale gen-1 RESTORE ACK must fail closed.
        ext.current_restore_generation = 2;
        state.restore_barrier.restore_generation = 2;
        state
            .store_registry
            .generations
            .insert(ConsumerLane::Restore, 2);
        let stale_restore_ack = PrivacyStoreAck {
            id: "ack-restore-old".to_owned(),
            version: 1,
            watermark_id: wm.id.clone(),
            scope: tenant_scope,
            target_kind: wm.target_kind.clone(),
            target_id: wm.target_id.clone(),
            lane: ConsumerLane::Restore,
            store_id: "restore-vault-1".to_owned(),
            store_generation: 1,
            projection_kind: None,
            watermark_revision: wm.version,
            target_revision: wm.target_revision,
            applied_revision: wm.target_revision,
            manifest_digest: wm.manifest_digest.clone(),
            execution_digest: store::sha256_hex(b"old-restore"),
            acknowledged_at: now + 11,
        };
        assert_eq!(
            record_external_ack(&mut state, &mut ext, stale_restore_ack, now + 11),
            Err(PrivacyError::StaleGeneration)
        );

        // Unsealed watermark must fail closed in evaluate_quorum and run_consumer_lane.
        if let Some(entry) = state.watermarks.get_mut(&wm.id) {
            entry.sealed = false;
        }
        if let Some(entry) = ext.watermarks.iter_mut().find(|w| w.id == wm.id) {
            entry.sealed = false;
        }
        assert_eq!(
            evaluate_quorum(&state, &ext, &wm.id, true),
            Err(PrivacyError::InvalidState)
        );
    }

    #[test]
    fn tenant_purge_preserves_global_profile_and_unknown_effects() {
        let now = 1_700_000_000_i64;
        let (mut state, mut ext) = fresh_states();
        seed_submission_with_caches(&mut state, "sub-9", "tenant-a", "subj-9", now);
        state.global_profiles.insert(
            "prof-9".to_owned(),
            SyntheticGlobalProfile {
                profile_id: "prof-9".to_owned(),
                owner_subject_id: "subj-9".to_owned(),
                version: 1,
                display_name: Some("Keep Me".to_owned()),
                bio: Some("Global Bio".to_owned()),
                context_ids: vec!["ctx-global".to_owned()],
                state: GlobalProfileState::Published,
                privacy_epoch: 1,
                created_at: now - 10,
                updated_at: now - 10,
            },
        );

        let wm = seal_watermark_manifest(
            &mut state,
            &mut ext,
            &PrivacyScope::Tenant {
                tenant_id: "tenant-a".to_owned(),
            },
            "TENANT_SUBJECT",
            "subj-9",
            CorrectionActionKind::TenantPurge,
            1,
            now,
        )
        .expect("seal purge watermark");

        run_four_cleanup_consumers(&mut state, &mut ext, &wm.id, now + 1).expect("4 lanes");
        assert_eq!(
            state.submissions["sub-9"].state,
            SubmissionState::DeletionPending
        );
        assert_eq!(state.submissions["sub-9"].answer_text, None);
        assert_eq!(state.submissions["sub-9"].internal_custody_note, None);

        run_restore_consumer_ack(&mut state, &mut ext, &wm.id, now + 2).expect("restore");

        assert!(state.tenant_purged_subjects.contains("tenant-a|subj-9"));
        assert_eq!(state.submissions["sub-9"].state, SubmissionState::Deleted);
        assert_eq!(state.global_profiles["prof-9"].state, GlobalProfileState::Published);
        assert_eq!(
            state.global_profiles["prof-9"].display_name.as_deref(),
            Some("Keep Me")
        );
        assert!(state.jobs.unknown_effect_ids.contains("unknown-eff-1"));
    }
}

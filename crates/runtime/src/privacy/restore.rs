//! DEV-22 Restore Barriers: synthetic PG snapshot capture, fail-closed restore
//! into `RESTORE_LOCKED`, unrolled external privacy/revocation enforcement, and
//! strict multi-target post-5-lane-quorum reopen for the current restore generation.
#![cfg_attr(
    not(all(feature = "dev07-isolated-harness", debug_assertions)),
    allow(dead_code)
)]

use super::{
    model::{
        CorrectionActionKind, CorrectionJobStatus, DownloadReceiptState,
        ExternalPrivacyControlState, GlobalProfileState, PrivacyError, PrivacyScope, PrivacyState,
        PrivacyWatermark, RestoreBarrierStatus, RestoreTargetRequirement, SubmissionState,
        SyntheticGlobalProfile, SyntheticSubmission, WatermarkState,
    },
    quorum,
    register::{ConsumerLane, DataRegister},
    store::{self, ExternalControlStore, SnapshotStore},
};
use crate::authority::model::{AuthorityState, Status};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SyntheticPgSnapshot {
    snapshot_id: String,
    captured_at: i64,
    authority: AuthorityState,
    privacy: PrivacyState,
}

/// Captures `(authority, privacy)` into the isolated `SnapshotStore` and advances
/// `ext.restore_horizon_ts` so privacy ledger retention cannot expire early.
pub(crate) fn capture_synthetic_snapshot(
    privacy: &PrivacyState,
    authority: &AuthorityState,
    storage_root: &Path,
    snapshot_id: &str,
    ext: &mut ExternalPrivacyControlState,
    now: i64,
) -> Result<Value, PrivacyError> {
    store::validate_opaque_id(snapshot_id)?;
    let horizon = DataRegister::backup_deadline(now).ok_or(PrivacyError::InvalidRequest)?;
    if ext.snapshot_sha256.contains_key(snapshot_id) {
        return Err(PrivacyError::IdempotencyConflict);
    }
    let snapshot = SyntheticPgSnapshot {
        snapshot_id: snapshot_id.to_owned(),
        captured_at: now,
        authority: authority.clone(),
        privacy: privacy.clone(),
    };
    let bytes = serde_json::to_vec(&snapshot).map_err(|_| PrivacyError::StorageUnavailable)?;
    let snapshot_sha256 = store::sha256_hex(&bytes);
    SnapshotStore::write_snapshot(storage_root, snapshot_id, &bytes)?;

    let mut next = ext.clone();
    next.snapshot_sha256.insert(snapshot_id.to_owned(), snapshot_sha256.clone());
    next.restore_horizon_ts = Some(
        ext.restore_horizon_ts
            .map_or(horizon, |prev| prev.max(horizon)),
    );
    ExternalControlStore::save(storage_root, &next)?;
    *ext = next;

    Ok(json!({
        "snapshot_id": snapshot_id,
        "captured_at": store::format_rfc3339_utc(now),
        "restore_horizon_ts": ext.restore_horizon_ts,
        "snapshot_sha256": snapshot_sha256,
        "submission_count": privacy.submissions.len(),
        "global_profile_count": privacy.global_profiles.len(),
    }))
}

fn revoke_authority_from_external(
    authority: &mut AuthorityState,
    ext: &ExternalPrivacyControlState,
) {
    let mut revoked_grants: BTreeSet<String> = ext.revoked_grant_ids.clone();

    for grant in authority.grants.values() {
        if ext.revoked_subject_ids.contains(&grant.subject_id)
            || ext.revoked_subject_ids.contains(&grant.issuer_subject_id)
        {
            revoked_grants.insert(grant.id.clone());
        }
    }

    // Transitively revoke descendants of any revoked grant so rolled-back
    // delegated grants can never resurrect.
    loop {
        let mut added = false;
        for grant in authority.grants.values() {
            if let Some(parent_id) = &grant.parent_grant_id {
                if revoked_grants.contains(parent_id) && revoked_grants.insert(grant.id.clone()) {
                    added = true;
                }
            }
        }
        if !added {
            break;
        }
    }

    let mut mutated = false;
    for grant_id in &revoked_grants {
        if let Some(grant) = authority.grants.get_mut(grant_id) {
            if grant.status != Status::Revoked {
                grant.status = Status::Revoked;
                grant.version = grant.version.saturating_add(1);
                mutated = true;
            }
        }
    }

    for member in authority.memberships.values_mut() {
        if ext.revoked_subject_ids.contains(&member.subject_id) && member.status != Status::Revoked
        {
            member.status = Status::Revoked;
            member.epoch = member.epoch.saturating_add(1);
            member.version = member.version.saturating_add(1);
            mutated = true;
        }
    }

    if mutated {
        authority.version = authority.version.saturating_add(1);
    }
}

fn target_diverged_or_incomplete(
    wm: &PrivacyWatermark,
    snap_watermarks: &BTreeMap<String, PrivacyWatermark>,
    snap_submissions: &BTreeMap<String, SyntheticSubmission>,
    snap_profiles: &BTreeMap<String, SyntheticGlobalProfile>,
    snap_purged: &BTreeSet<String>,
) -> bool {
    if wm.state != WatermarkState::Confirmed {
        return true;
    }

    let snap_confirmed_same_target = snap_watermarks.values().any(|sw| {
        sw.scope == wm.scope
            && sw.target_kind == wm.target_kind
            && sw.target_id == wm.target_id
            && sw.state == WatermarkState::Confirmed
            && sw.target_revision >= wm.target_revision
    });
    if !snap_confirmed_same_target {
        return true;
    }

    match wm.action {
        CorrectionActionKind::Delete => snap_submissions
            .get(&wm.target_id)
            .is_some_and(|sub| sub.state != SubmissionState::Deleted || sub.version < wm.target_revision),
        CorrectionActionKind::TenantPurge => {
            if let Some(tenant_id) = wm.scope.tenant_id() {
                if wm.target_kind == "TENANT_SUBJECT" {
                    let purge_key = format!("{tenant_id}|{}", wm.target_id);
                    if !snap_purged.contains(&purge_key) {
                        return true;
                    }
                    snap_submissions.values().any(|sub| {
                        sub.tenant_id == tenant_id
                            && sub.owner_subject_id == wm.target_id
                            && (sub.state != SubmissionState::Deleted
                                || sub.version < wm.target_revision)
                    })
                } else {
                    snap_submissions.get(&wm.target_id).is_some_and(|sub| {
                        sub.tenant_id == tenant_id
                            && (sub.state != SubmissionState::Deleted
                                || sub.version < wm.target_revision)
                    })
                }
            } else {
                true
            }
        }
        CorrectionActionKind::GlobalProfileDelete => {
            if let Some(owner_id) = wm.scope.global_owner_id() {
                snap_profiles.values().any(|profile| {
                    profile.owner_subject_id == owner_id
                        && (profile.profile_id == wm.target_id
                            || profile.owner_subject_id == wm.target_id)
                        && (profile.state != GlobalProfileState::Deleted
                            || profile.version < wm.target_revision)
                })
            } else {
                true
            }
        }
        CorrectionActionKind::Correct => snap_submissions
            .get(&wm.target_id)
            .is_some_and(|sub| sub.version < wm.target_revision),
    }
}

/// Restores `(authority, privacy)` from a prior snapshot and STRICTLY enforces
/// `ExternalControlStore::load_strict`. Always enters `RestoreLocked` with
/// `ready_acknowledged = false`, increments `current_restore_generation` and
/// `fence_token`, replays unrolled external watermarks/tombstones/revocations/epochs
/// without promoting unfinished (`Pending`) deletions to terminal `Deleted`,
/// seals generation-bound mandatory `required_restore_targets`, invalidates
/// projections/cache/pending jobs, and preserves `unknown_effect_ids`.
pub(crate) fn restore_from_snapshot(
    privacy: &mut PrivacyState,
    authority: &mut AuthorityState,
    storage_root: &Path,
    snapshot_id: &str,
    now: i64,
) -> Result<(ExternalPrivacyControlState, Value), PrivacyError> {
    store::validate_opaque_id(snapshot_id)?;
    // Verify against the independent journal before replacing either primary state.
    lock_barrier(privacy);
    let mut ext = ExternalControlStore::load_strict(storage_root)?;
    let bytes = SnapshotStore::read_snapshot(storage_root, snapshot_id)?;
    if ext.snapshot_sha256.get(snapshot_id) != Some(&store::sha256_hex(&bytes)) {
        return Err(PrivacyError::InvalidState);
    }
    let snap: SyntheticPgSnapshot =
        serde_json::from_slice(&bytes).map_err(|_| PrivacyError::StorageUnavailable)?;
    if snap.snapshot_id != snapshot_id || snap.captured_at > now {
        return Err(PrivacyError::InvalidState);
    }
    let deadline = DataRegister::backup_deadline(snap.captured_at)
        .ok_or(PrivacyError::InvalidState)?;
    if now >= deadline {
        return Err(PrivacyError::Expired);
    }
    if ext.restore_horizon_ts.is_none_or(|horizon| horizon < deadline) {
        return Err(PrivacyError::InvalidState);
    }

    // Preserve pre-replay snapshot facts so we know every external target that
    // diverged from the snapshot or remains unfinished.
    let snap_watermarks = snap.privacy.watermarks.clone();
    let snap_submissions = snap.privacy.submissions.clone();
    let snap_profiles = snap.privacy.global_profiles.clone();
    let snap_purged = snap.privacy.tenant_purged_subjects.clone();

    // Genuinely roll back primary PG state to snapshot contents.
    *authority = snap.authority;
    let unknown = std::mem::take(&mut privacy.jobs.unknown_effect_ids);
    *privacy = snap.privacy;
    privacy.jobs.unknown_effect_ids.extend(unknown);

    // Reapply the lock after replacing primary state (ignore any
    // snapshot ready_acknowledged: true or Normal status).
    privacy.restore_barrier.status = RestoreBarrierStatus::RestoreLocked;
    privacy.restore_barrier.ready_acknowledged = false;
    privacy.restore_barrier.active_snapshot_id = Some(snapshot_id.to_owned());
    privacy.restore_barrier.applied_watermark_ids.clear();
    privacy.restore_barrier.required_restore_targets.clear();
    privacy.restore_barrier.last_transition_at = Some(now);

    let next_restore_gen = ext
        .current_restore_generation
        .max(privacy.restore_barrier.restore_generation)
        .saturating_add(1);
    let next_fence = ext
        .fence_token
        .max(privacy.restore_barrier.fence_token)
        .saturating_add(1);

    ext.current_restore_generation = next_restore_gen;
    ext.fence_token = next_fence;

    privacy
        .store_registry
        .generations
        .insert(ConsumerLane::Restore, next_restore_gen);
    privacy.store_registry.revision = privacy.store_registry.revision.saturating_add(1);

    privacy.restore_barrier.status = RestoreBarrierStatus::RestoreLocked;
    privacy.restore_barrier.restore_generation = next_restore_gen;
    privacy.restore_barrier.fence_token = next_fence;
    privacy.restore_barrier.active_snapshot_id = Some(snapshot_id.to_owned());
    privacy.restore_barrier.applied_watermark_ids.clear();
    privacy.restore_barrier.required_restore_targets.clear();
    privacy.restore_barrier.ready_acknowledged = false;
    privacy.restore_barrier.last_transition_at = Some(now);

    // Discard any stale terminal RESTORE ACKs copied from the old snapshot.
    privacy.acks.retain(|ack| {
        ack.lane != ConsumerLane::Restore || ack.store_generation == next_restore_gen
    });

    // Apply unrolled external minimum privacy epochs per scope.
    for (scope_key, &min_epoch) in &ext.min_privacy_epoch_by_scope {
        let current = privacy
            .privacy_epochs_by_scope
            .get(scope_key)
            .copied()
            .unwrap_or(1);
        privacy
            .privacy_epochs_by_scope
            .insert(scope_key.clone(), current.max(min_epoch));
    }
    for profile in privacy.global_profiles.values_mut() {
        let key = format!("GLOBAL_OWNER:{}", profile.owner_subject_id);
        if let Some(&min_epoch) = ext.min_privacy_epoch_by_scope.get(&key) {
            profile.privacy_epoch = profile.privacy_epoch.max(min_epoch);
        }
    }

    // Apply unrolled external grant/subject revocations onto restored authority.
    revoke_authority_from_external(authority, &ext);

    // Revoke any restored issued download receipts belonging to revoked sessions/subjects.
    for receipt in privacy.export_receipts.values_mut() {
        if (ext.revoked_session_ids.contains(&receipt.session_id)
            || ext.revoked_subject_ids.contains(&receipt.subject_id))
            && receipt.state == DownloadReceiptState::Issued
        {
            receipt.state = DownloadReceiptState::Revoked;
            receipt.version = receipt.version.saturating_add(1);
            receipt.updated_at = now;
        }
    }

    // Preserve all unrolled tombstones without resurrecting erased personal data.
    for tomb in &ext.tombstones {
        privacy.tombstones.insert(tomb.id.clone(), tomb.clone());
    }

    // Snapshot pre-existing external watermarks before sealing fresh gen watermarks.
    let existing_ext_watermarks = ext.watermarks.clone();

    // Re-apply all unrolled external watermarks so deleted/purged/corrected
    // records cannot resurrect from the old snapshot, while preserving
    // `DeletionPending` for any unfinished (`Pending`) deletion.
    for wm in &existing_ext_watermarks {
        privacy.watermarks.insert(wm.id.clone(), wm.clone());
        let is_confirmed = wm.state == WatermarkState::Confirmed;
        match wm.action {
            CorrectionActionKind::Delete => {
                if let Some(sub) = privacy.submissions.get_mut(&wm.target_id) {
                    sub.answer_text = None;
                    sub.internal_custody_note = None;
                    sub.state = if is_confirmed {
                        SubmissionState::Deleted
                    } else {
                        SubmissionState::DeletionPending
                    };
                    sub.version = sub.version.max(wm.target_revision);
                    sub.updated_at = now;
                }
            }
            CorrectionActionKind::TenantPurge => {
                if let Some(tenant_id) = wm.scope.tenant_id() {
                    let target_state = if is_confirmed {
                        SubmissionState::Deleted
                    } else {
                        SubmissionState::DeletionPending
                    };
                    if wm.target_kind == "TENANT_SUBJECT" {
                        privacy
                            .tenant_purged_subjects
                            .insert(format!("{tenant_id}|{}", wm.target_id));
                        for sub in privacy.submissions.values_mut() {
                            if sub.tenant_id == tenant_id && sub.owner_subject_id == wm.target_id {
                                sub.answer_text = None;
                                sub.internal_custody_note = None;
                                sub.state = target_state;
                                sub.version = sub.version.max(wm.target_revision);
                                sub.updated_at = now;
                            }
                        }
                    } else if let Some(sub) = privacy.submissions.get_mut(&wm.target_id) {
                        if sub.tenant_id == tenant_id {
                            sub.answer_text = None;
                            sub.internal_custody_note = None;
                            sub.state = target_state;
                            sub.version = sub.version.max(wm.target_revision);
                            sub.updated_at = now;
                        }
                    }
                }
            }
            CorrectionActionKind::GlobalProfileDelete => {
                if let Some(owner_id) = wm.scope.global_owner_id() {
                    let target_state = if is_confirmed {
                        GlobalProfileState::Deleted
                    } else {
                        GlobalProfileState::DeletionPending
                    };
                    for profile in privacy.global_profiles.values_mut() {
                        if profile.owner_subject_id == owner_id
                            && (profile.profile_id == wm.target_id
                                || profile.owner_subject_id == wm.target_id)
                        {
                            profile.display_name = None;
                            profile.bio = None;
                            profile.context_ids.clear();
                            profile.state = target_state;
                            profile.version = profile.version.max(wm.target_revision);
                            profile.updated_at = now;
                        }
                    }
                }
            }
            CorrectionActionKind::Correct => {
                privacy.projections.submissions.remove(&wm.target_id);
                privacy.projections.invalidated_ids.insert(wm.target_id.clone());
                privacy
                    .projections
                    .stale_cache_bypassed
                    .insert(wm.target_id.clone());
            }
        }

        if let Some(job) = privacy
            .correction_jobs
            .values_mut()
            .find(|entry| entry.watermark_id == wm.id)
        {
            if is_confirmed {
                if job.status != CorrectionJobStatus::Confirmed {
                    job.status = CorrectionJobStatus::Confirmed;
                    job.remaining_consumers.clear();
                    job.version = job.version.saturating_add(1);
                    job.updated_at = now;
                }
            } else if job.status != CorrectionJobStatus::Applying {
                job.status = CorrectionJobStatus::Applying;
                job.updated_at = now;
            }
        }
    }

    // Collect the latest external watermark per distinct `(scope, target_kind, target_id)`.
    let mut latest_by_target: BTreeMap<(PrivacyScope, String, String), PrivacyWatermark> =
        BTreeMap::new();
    for wm in &existing_ext_watermarks {
        let key = (
            wm.scope.clone(),
            wm.target_kind.clone(),
            wm.target_id.clone(),
        );
        latest_by_target.insert(key, wm.clone());
    }

    let mut mandatory_targets: Vec<PrivacyWatermark> = latest_by_target
        .values()
        .filter(|wm| {
            target_diverged_or_incomplete(
                wm,
                &snap_watermarks,
                &snap_submissions,
                &snap_profiles,
                &snap_purged,
            )
        })
        .cloned()
        .collect();
    if mandatory_targets.is_empty() && !latest_by_target.is_empty() {
        mandatory_targets = latest_by_target.values().cloned().collect();
    }

    // Seal a fresh generation-bound restore watermark for EVERY mandatory target.
    privacy.restore_barrier.required_restore_targets.clear();
    for wm in &mandatory_targets {
        let required_target_revision = wm.target_revision.max(1);
        let new_wm = quorum::seal_watermark_manifest(
            privacy,
            &mut ext,
            &wm.scope,
            &wm.target_kind,
            &wm.target_id,
            wm.action,
            required_target_revision,
            now,
        )?;
        privacy
            .restore_barrier
            .required_restore_targets
            .push(RestoreTargetRequirement {
                scope: wm.scope.clone(),
                target_kind: wm.target_kind.clone(),
                target_id: wm.target_id.clone(),
                action: wm.action,
                required_target_revision,
                required_restore_generation: next_restore_gen,
                required_watermark_id: new_wm.id.clone(),
            });
    }

    // Ensure barrier stays strictly locked after sealing restore watermarks.
    privacy.restore_barrier.status = RestoreBarrierStatus::RestoreLocked;
    privacy.restore_barrier.ready_acknowledged = false;

    // Invalidate all restored projections, caches, and pending jobs without
    // touching or replaying `unknown_effect_ids`.
    let old_proj_keys: Vec<String> = privacy.projections.submissions.keys().cloned().collect();
    privacy.projections.submissions.clear();
    for id in old_proj_keys {
        privacy.projections.invalidated_ids.insert(id.clone());
        privacy.projections.stale_cache_bypassed.insert(id);
    }

    let old_cache_keys: Vec<String> = privacy.cache.entries.keys().cloned().collect();
    privacy.cache.entries.clear();
    for key in old_cache_keys {
        privacy.cache.evicted_ids.insert(key);
    }

    let old_pending_jobs: Vec<String> = privacy.jobs.pending_job_ids.iter().cloned().collect();
    privacy.jobs.pending_job_ids.clear();
    for job_id in old_pending_jobs {
        privacy.jobs.cancelled_job_ids.insert(job_id);
    }
    // `privacy.jobs.unknown_effect_ids` is deliberately preserved untouched.

    ExternalControlStore::save(storage_root, &ext)?;

    let required_targets_json: Vec<Value> = privacy
        .restore_barrier
        .required_restore_targets
        .iter()
        .map(|req| {
            json!({
                "scope": req.scope,
                "target_kind": req.target_kind,
                "target_id": req.target_id,
                "action": req.action,
                "required_target_revision": req.required_target_revision,
                "required_restore_generation": req.required_restore_generation,
                "required_watermark_id": req.required_watermark_id,
            })
        })
        .collect();

    let summary = json!({
        "restored": true,
        "snapshot_id": snapshot_id,
        "status": "RESTORE_LOCKED",
        "ready_acknowledged": false,
        "restore_generation": next_restore_gen,
        "fence_token": next_fence,
        "store_registry_revision": privacy.store_registry.revision,
        "applied_external_watermarks": existing_ext_watermarks.len(),
        "preserved_tombstones": privacy.tombstones.len(),
        "unknown_effect_ids_preserved": privacy.jobs.unknown_effect_ids.len(),
        "required_restore_targets": required_targets_json,
    });

    Ok((ext, summary))
}

fn lock_barrier(state: &mut PrivacyState) {
    state.restore_barrier.status = RestoreBarrierStatus::RestoreLocked;
    state.restore_barrier.ready_acknowledged = false;
}

/// Promotes `restore_barrier` from `RestoreLocked` to `Normal` (`ready_acknowledged = true`)
/// strictly ONLY after EVERY mandatory target in `state.restore_barrier.required_restore_targets`
/// has a complete valid 5-lane quorum matching the exact current `ext.current_restore_generation`.
/// An optional `watermark_id` hint MUST belong to `required_restore_targets` and never bypasses
/// checking all remaining mandatory restore targets.
pub(crate) fn attempt_restore_reopen(
    state: &mut PrivacyState,
    ext: &ExternalPrivacyControlState,
    watermark_id: Option<&str>,
    now: i64,
) -> Result<Value, PrivacyError> {
    if let Some(hint) = watermark_id {
        store::validate_opaque_id(hint)?;
    }

    if ext.current_restore_generation == 0
        || state.restore_barrier.restore_generation != ext.current_restore_generation
        || state.store_registry.generations.get(&ConsumerLane::Restore)
            != Some(&ext.current_restore_generation)
    {
        lock_barrier(state);
        return Err(PrivacyError::StaleGeneration);
    }

    let required_targets = state.restore_barrier.required_restore_targets.clone();
    if required_targets.is_empty() {
        lock_barrier(state);
        return Err(PrivacyError::QuorumIncomplete);
    }

    if let Some(hint) = watermark_id {
        let hint_is_required = required_targets
            .iter()
            .any(|req| req.required_watermark_id == hint);
        if !hint_is_required {
            let is_stale_wm = state
                .watermarks
                .get(hint)
                .or_else(|| ext.watermarks.iter().rev().find(|w| w.id == hint))
                .and_then(|wm| {
                    wm.required_consumers
                        .iter()
                        .find(|m| m.lane == ConsumerLane::Restore)
                })
                .is_some_and(|m| m.store_generation != ext.current_restore_generation);
            lock_barrier(state);
            return Err(if is_stale_wm {
                PrivacyError::StaleGeneration
            } else {
                PrivacyError::Forbidden
            });
        }
    }

    let mut verified_watermark_ids = Vec::with_capacity(required_targets.len());
    let mut quorums = Vec::with_capacity(required_targets.len());

    for req in &required_targets {
        if req.required_restore_generation != ext.current_restore_generation {
            lock_barrier(state);
            return Err(PrivacyError::StaleGeneration);
        }

        let Some(wm) = state
            .watermarks
            .get(&req.required_watermark_id)
            .or_else(|| {
                ext.watermarks
                    .iter()
                    .rev()
                    .find(|w| w.id == req.required_watermark_id)
            })
            .cloned()
        else {
            lock_barrier(state);
            return Err(PrivacyError::NotFound);
        };

        if wm.scope != req.scope
            || wm.target_kind != req.target_kind
            || wm.target_id != req.target_id
            || wm.target_revision != req.required_target_revision
        {
            lock_barrier(state);
            return Err(PrivacyError::InvalidState);
        }

        let Some(restore_member) = wm
            .required_consumers
            .iter()
            .find(|m| m.lane == ConsumerLane::Restore)
        else {
            lock_barrier(state);
            return Err(PrivacyError::QuorumIncomplete);
        };
        if restore_member.store_generation != ext.current_restore_generation {
            lock_barrier(state);
            return Err(PrivacyError::StaleGeneration);
        }

        let summary = quorum::evaluate_quorum(state, ext, &req.required_watermark_id, true)?;
        if summary["confirmed"].as_bool() != Some(true) {
            let has_stale_restore_ack = ext
                .external_acks
                .iter()
                .chain(state.acks.iter())
                .any(|ack| {
                    ack.watermark_id == req.required_watermark_id
                        && ack.lane == ConsumerLane::Restore
                        && ack.store_generation != ext.current_restore_generation
                });
            lock_barrier(state);
            return Err(if has_stale_restore_ack {
                PrivacyError::StaleGeneration
            } else {
                PrivacyError::QuorumIncomplete
            });
        }

        let has_current_restore_ack = ext
            .external_acks
            .iter()
            .chain(state.acks.iter())
            .any(|ack| {
                ack.watermark_id == req.required_watermark_id
                    && ack.lane == ConsumerLane::Restore
                    && ack.store_generation == ext.current_restore_generation
                    && ack.manifest_digest == wm.manifest_digest
            });
        if !has_current_restore_ack {
            lock_barrier(state);
            return Err(PrivacyError::StaleGeneration);
        }

        verified_watermark_ids.push(req.required_watermark_id.clone());
        quorums.push(summary);
    }

    for wm_id in &verified_watermark_ids {
        state
            .restore_barrier
            .applied_watermark_ids
            .insert(wm_id.clone());
    }
    state.restore_barrier.status = RestoreBarrierStatus::Normal;
    state.restore_barrier.ready_acknowledged = true;
    state.restore_barrier.last_transition_at = Some(now);

    let primary_wm_id = watermark_id
        .map(str::to_owned)
        .unwrap_or_else(|| verified_watermark_ids.first().cloned().unwrap_or_default());

    Ok(json!({
        "reopened": true,
        "status": "NORMAL",
        "ready_acknowledged": true,
        "restore_generation": ext.current_restore_generation,
        "fence_token": state.restore_barrier.fence_token,
        "watermark_id": primary_wm_id,
        "verified_target_count": verified_watermark_ids.len(),
        "verified_watermark_ids": verified_watermark_ids,
        "required_restore_targets_count": required_targets.len(),
        "quorum": quorums.first().cloned().unwrap_or(Value::Null),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::privacy::{authority::VerifiedPrivacyActor, correction};
    use std::fs;

    fn temp_root(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "dev22-restore-test-{tag}-{}-{}",
            std::process::id(),
            store::fresh_id("dir").unwrap()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn ft28c_registered_snapshot_is_bound_to_bytes_and_retention() {
        let root = temp_root("ft28c");
        let mut privacy = PrivacyState::default();
        let mut authority = AuthorityState::default();
        let mut ext = ExternalControlStore::load_or_init(&root, 1).unwrap();
        let now = 1_700_000_000;
        let id = "ft28c";
        let receipt = capture_synthetic_snapshot(&privacy, &authority, &root, id, &mut ext, now)
            .unwrap();
        assert_eq!(receipt["snapshot_sha256"], ext.snapshot_sha256[id]);
        assert_eq!(ext.restore_horizon_ts, Some(now + 30 * 86_400));
        assert_eq!(
            capture_synthetic_snapshot(&privacy, &authority, &root, id, &mut ext, now),
            Err(PrivacyError::IdempotencyConflict)
        );
        let mut bytes = SnapshotStore::read_snapshot(&root, id).unwrap();
        privacy.jobs.unknown_effect_ids.insert("keep".into());
        let expired = restore_from_snapshot(&mut privacy, &mut authority, &root, id, now + 30 * 86_400);
        assert_eq!(expired.unwrap_err(), PrivacyError::Expired);
        bytes.push(b' ');
        SnapshotStore::write_snapshot(&root, id, &bytes).unwrap();
        let changed = restore_from_snapshot(&mut privacy, &mut authority, &root, id, now + 1);
        assert_eq!(changed.unwrap_err(), PrivacyError::InvalidState);
        assert!(privacy.jobs.unknown_effect_ids.contains("keep"));
        assert_eq!(privacy.restore_barrier.status, RestoreBarrierStatus::RestoreLocked);
        assert!(!privacy.restore_barrier.ready_acknowledged);
        bytes.pop();
        SnapshotStore::write_snapshot(&root, id, &bytes).unwrap();
        let (_, report) = restore_from_snapshot(&mut privacy, &mut authority, &root, id, now + 2)
            .unwrap();
        assert_eq!(report["status"], "RESTORE_LOCKED");
        assert!(privacy.jobs.unknown_effect_ids.contains("keep"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn restore_fails_closed_without_external_control_and_reopens_only_on_multi_target_new_gen_quorum()
    {
        let root = temp_root("multi-target");
        let now = 1_700_000_000_i64;
        let mut privacy = PrivacyState::default();
        let mut authority = AuthorityState::default();
        let mut ext = ExternalControlStore::load_or_init(&root, 1).unwrap();

        let sub_a = correction::seed_synthetic_submission(
            &mut privacy,
            &mut ext,
            "tenant.a",
            "subj.1",
            "choice.1",
            Some("secret answer a".into()),
            Some("custody note a".into()),
            now,
            now,
        )
        .unwrap();
        let sub_b = correction::seed_synthetic_submission(
            &mut privacy,
            &mut ext,
            "tenant.a",
            "subj.2",
            "choice.2",
            Some("secret answer b".into()),
            Some("custody note b".into()),
            now,
            now,
        )
        .unwrap();
        privacy.jobs.unknown_effect_ids.insert("eff.unknown.1".into());

        // Capture snapshot before deletions.
        capture_synthetic_snapshot(&privacy, &authority, &root, "snap-1", &mut ext, now).unwrap();
        assert!(ext.restore_horizon_ts.is_some());

        // Simulate two post-snapshot deletions recorded in external control at gen-1.
        let scope = PrivacyScope::Tenant {
            tenant_id: "tenant.a".into(),
        };
        let wm_old_a = quorum::seal_watermark_manifest(
            &mut privacy,
            &mut ext,
            &scope,
            "ANSWER_SUBMISSION",
            &sub_a.id,
            CorrectionActionKind::Delete,
            2,
            now + 10,
        )
        .unwrap();
        let _ =
            quorum::run_four_cleanup_consumers(&mut privacy, &mut ext, &wm_old_a.id, now + 11)
                .unwrap();
        let _ = quorum::run_restore_consumer_ack(&mut privacy, &mut ext, &wm_old_a.id, now + 12)
            .unwrap();

        let wm_old_b = quorum::seal_watermark_manifest(
            &mut privacy,
            &mut ext,
            &scope,
            "ANSWER_SUBMISSION",
            &sub_b.id,
            CorrectionActionKind::Delete,
            2,
            now + 13,
        )
        .unwrap();
        let _ =
            quorum::run_four_cleanup_consumers(&mut privacy, &mut ext, &wm_old_b.id, now + 14)
                .unwrap();
        let _ = quorum::run_restore_consumer_ack(&mut privacy, &mut ext, &wm_old_b.id, now + 15)
            .unwrap();
        ExternalControlStore::save(&root, &ext).unwrap();

        // Missing external control fails closed with ControlUnavailable & RestoreLocked.
        let saved_ext = ext.clone();
        ExternalControlStore::delete_for_negative_test(&root).unwrap();
        let err = restore_from_snapshot(&mut privacy, &mut authority, &root, "snap-1", now + 20)
            .unwrap_err();
        assert_eq!(err, PrivacyError::ControlUnavailable);
        assert_eq!(
            privacy.restore_barrier.status,
            RestoreBarrierStatus::RestoreLocked
        );
        assert!(!privacy.restore_barrier.ready_acknowledged);

        // Restore external control and run real restore.
        ExternalControlStore::save(&root, &saved_ext).unwrap();
        let (mut ext2, summary) =
            restore_from_snapshot(&mut privacy, &mut authority, &root, "snap-1", now + 30).unwrap();
        assert_eq!(summary["status"], "RESTORE_LOCKED");
        assert_eq!(ext2.current_restore_generation, 2);
        assert_eq!(privacy.restore_barrier.restore_generation, 2);
        assert!(!privacy.restore_barrier.ready_acknowledged);
        assert_eq!(privacy.restore_barrier.required_restore_targets.len(), 2);
        assert_eq!(privacy.submissions[&sub_a.id].state, SubmissionState::Deleted);
        assert_eq!(privacy.submissions[&sub_a.id].answer_text, None);
        assert_eq!(privacy.submissions[&sub_b.id].state, SubmissionState::Deleted);
        assert_eq!(privacy.submissions[&sub_b.id].answer_text, None);
        assert!(privacy.projections.submissions.is_empty());
        assert!(privacy.cache.entries.is_empty());
        assert!(privacy.jobs.unknown_effect_ids.contains("eff.unknown.1"));

        let req_wm_1 = privacy.restore_barrier.required_restore_targets[0]
            .required_watermark_id
            .clone();
        let req_wm_2 = privacy.restore_barrier.required_restore_targets[1]
            .required_watermark_id
            .clone();

        // Old gen-1 watermark cannot reopen gen-2 restore barrier.
        assert_eq!(
            attempt_restore_reopen(&mut privacy, &ext2, Some(&wm_old_a.id), now + 35),
            Err(PrivacyError::StaleGeneration)
        );

        // Arbitrary newly-sealed gen-2 watermark (even 5-lane confirmed) cannot substitute.
        let wm_bogus = quorum::seal_watermark_manifest(
            &mut privacy,
            &mut ext2,
            &scope,
            "ANSWER_SUBMISSION",
            "sub.arbitrary",
            CorrectionActionKind::Delete,
            1,
            now + 36,
        )
        .unwrap();
        let _ =
            quorum::run_four_cleanup_consumers(&mut privacy, &mut ext2, &wm_bogus.id, now + 37)
                .unwrap();
        let _ = quorum::run_restore_consumer_ack(&mut privacy, &mut ext2, &wm_bogus.id, now + 38)
            .unwrap();
        assert_eq!(
            attempt_restore_reopen(&mut privacy, &ext2, Some(&wm_bogus.id), now + 39),
            Err(PrivacyError::Forbidden)
        );
        assert_eq!(
            privacy.restore_barrier.status,
            RestoreBarrierStatus::RestoreLocked
        );

        // Confirm all 5 lanes on target 1, but ONLY 4 lanes (no RESTORE) on target 2.
        let _ =
            quorum::run_four_cleanup_consumers(&mut privacy, &mut ext2, &req_wm_1, now + 40)
                .unwrap();
        let _ = quorum::run_restore_consumer_ack(&mut privacy, &mut ext2, &req_wm_1, now + 41)
            .unwrap();
        let _ =
            quorum::run_four_cleanup_consumers(&mut privacy, &mut ext2, &req_wm_2, now + 42)
                .unwrap();
        assert_eq!(
            attempt_restore_reopen(&mut privacy, &ext2, Some(&req_wm_1), now + 43),
            Err(PrivacyError::QuorumIncomplete)
        );
        assert_eq!(
            attempt_restore_reopen(&mut privacy, &ext2, None, now + 44),
            Err(PrivacyError::QuorumIncomplete)
        );
        assert_eq!(
            privacy.restore_barrier.status,
            RestoreBarrierStatus::RestoreLocked
        );

        // Complete 5th RESTORE lane on target 2 -> reopen succeeds for both mandatory targets!
        let _ = quorum::run_restore_consumer_ack(&mut privacy, &mut ext2, &req_wm_2, now + 45)
            .unwrap();
        let reopened = attempt_restore_reopen(&mut privacy, &ext2, None, now + 46).unwrap();
        assert_eq!(reopened["status"], "NORMAL");
        assert_eq!(reopened["ready_acknowledged"], true);
        assert_eq!(reopened["verified_target_count"], 2);
        assert_eq!(reopened["required_restore_targets_count"], 2);
        assert_eq!(privacy.restore_barrier.status, RestoreBarrierStatus::Normal);
        assert!(privacy.restore_barrier.ready_acknowledged);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn unfinished_global_profile_delete_replay_stays_deletion_pending_until_gen_quorum() {
        let root = temp_root("profile-pending");
        let now = 1_700_000_000_i64;
        let mut privacy = PrivacyState::default();
        let mut authority = AuthorityState::default();
        let mut ext = ExternalControlStore::load_or_init(&root, 1).unwrap();

        let profile = correction::seed_global_profile(
            &mut privacy,
            "subj.owner.1",
            Some("Alice".into()),
            Some("Private bio".into()),
            now,
        )
        .unwrap();
        capture_synthetic_snapshot(&privacy, &authority, &root, "snap-prof", &mut ext, now)
            .unwrap();

        let actor = VerifiedPrivacyActor::from_subject_session(
            "subj.owner.1",
            "sess.owner.1",
            1,
            1,
            1,
            "GLOBAL_OWNER",
            "subj.owner.1",
        );
        let del = correction::delete_global_profile(
            &mut privacy,
            &mut ext,
            &actor,
            profile.version,
            "idem.prof.del.1",
            now + 5,
        )
        .unwrap();
        assert_eq!(del["state"], "DELETION_PENDING");
        assert_eq!(
            privacy.global_profiles[&profile.profile_id].state,
            GlobalProfileState::DeletionPending
        );
        ExternalControlStore::save(&root, &ext).unwrap();

        // Restore snapshot while profile delete is still Pending -> replay wipes fields
        // but MUST keep GlobalProfileState::DeletionPending (never terminal Deleted).
        let (mut ext2, summary) =
            restore_from_snapshot(&mut privacy, &mut authority, &root, "snap-prof", now + 10)
                .unwrap();
        assert_eq!(summary["status"], "RESTORE_LOCKED");
        let replayed = &privacy.global_profiles[&profile.profile_id];
        assert_eq!(replayed.state, GlobalProfileState::DeletionPending);
        assert_eq!(replayed.display_name, None);
        assert_eq!(replayed.bio, None);
        assert!(replayed.context_ids.is_empty());
        assert_eq!(privacy.restore_barrier.required_restore_targets.len(), 1);
        let req_wm = privacy.restore_barrier.required_restore_targets[0]
            .required_watermark_id
            .clone();

        // 4 cleanup lanes are NOT enough for Deleted or reopen.
        let _ =
            quorum::run_four_cleanup_consumers(&mut privacy, &mut ext2, &req_wm, now + 15).unwrap();
        assert_eq!(
            privacy.global_profiles[&profile.profile_id].state,
            GlobalProfileState::DeletionPending
        );
        assert_eq!(
            attempt_restore_reopen(&mut privacy, &ext2, None, now + 16),
            Err(PrivacyError::QuorumIncomplete)
        );

        // 5th RESTORE lane atomically confirms Deleted and unlocks reopen.
        let _ = quorum::run_restore_consumer_ack(&mut privacy, &mut ext2, &req_wm, now + 17)
            .unwrap();
        assert_eq!(
            privacy.global_profiles[&profile.profile_id].state,
            GlobalProfileState::Deleted
        );
        let reopened = attempt_restore_reopen(&mut privacy, &ext2, None, now + 18).unwrap();
        assert_eq!(reopened["status"], "NORMAL");
        assert_eq!(reopened["ready_acknowledged"], true);

        let _ = fs::remove_dir_all(&root);
    }
}

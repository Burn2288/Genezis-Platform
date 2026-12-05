//! DEV-22 Restore Barriers: synthetic PG snapshot capture, fail-closed restore
//! into `RESTORE_LOCKED`, unrolled external privacy/revocation enforcement, and
//! strict post-5-lane-quorum reopen for the current restore generation.
#![cfg_attr(
    not(all(feature = "dev07-isolated-harness", debug_assertions)),
    allow(dead_code)
)]

use super::{
    model::{
        CorrectionActionKind, DownloadReceiptState, ExternalPrivacyControlState,
        GlobalProfileState, PrivacyError, PrivacyState, RestoreBarrierStatus, SubmissionState,
    },
    quorum,
    register::{ConsumerLane, RETENTION_BACKUP_SECS},
    store::{self, ExternalControlStore, SnapshotStore},
};
use crate::authority::model::{AuthorityState, Status};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeSet, path::Path};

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
    let snapshot = SyntheticPgSnapshot {
        snapshot_id: snapshot_id.to_owned(),
        captured_at: now,
        authority: authority.clone(),
        privacy: privacy.clone(),
    };
    let bytes = serde_json::to_vec(&snapshot).map_err(|_| PrivacyError::StorageUnavailable)?;
    let snapshot_sha256 = store::sha256_hex(&bytes);
    SnapshotStore::write_snapshot(storage_root, snapshot_id, &bytes)?;

    let horizon = now.saturating_add(RETENTION_BACKUP_SECS);
    ext.restore_horizon_ts = Some(
        ext.restore_horizon_ts
            .map_or(horizon, |prev| prev.max(horizon)),
    );
    ExternalControlStore::save(storage_root, ext)?;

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

/// Restores `(authority, privacy)` from a prior snapshot and STRICTLY enforces
/// `ExternalControlStore::load_strict`. Always enters `RestoreLocked` with
/// `ready_acknowledged = false`, increments `current_restore_generation` and
/// `fence_token`, replays unrolled external watermarks/tombstones/revocations/epochs,
/// invalidates projections/cache/pending jobs, and preserves `unknown_effect_ids`.
pub(crate) fn restore_from_snapshot(
    privacy: &mut PrivacyState,
    authority: &mut AuthorityState,
    storage_root: &Path,
    snapshot_id: &str,
    now: i64,
) -> Result<(ExternalPrivacyControlState, Value), PrivacyError> {
    store::validate_opaque_id(snapshot_id)?;
    let bytes = SnapshotStore::read_snapshot(storage_root, snapshot_id)?;
    let snap: SyntheticPgSnapshot =
        serde_json::from_slice(&bytes).map_err(|_| PrivacyError::StorageUnavailable)?;
    if snap.snapshot_id != snapshot_id {
        return Err(PrivacyError::InvalidState);
    }

    // Genuinely roll back primary PG state to snapshot contents.
    *authority = snap.authority;
    *privacy = snap.privacy;

    // Immediately lock barrier before loading external control (ignore any
    // snapshot ready_acknowledged: true or Normal status).
    privacy.restore_barrier.status = RestoreBarrierStatus::RestoreLocked;
    privacy.restore_barrier.ready_acknowledged = false;
    privacy.restore_barrier.active_snapshot_id = Some(snapshot_id.to_owned());
    privacy.restore_barrier.applied_watermark_ids.clear();
    privacy.restore_barrier.last_transition_at = Some(now);

    // Strictly require external control journal; fail closed if absent/corrupt.
    let mut ext = ExternalControlStore::load_strict(storage_root)?;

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

    // Re-apply all unrolled external watermarks so deleted/purged/corrected
    // records cannot resurrect from the old snapshot.
    for wm in &ext.watermarks {
        privacy.watermarks.insert(wm.id.clone(), wm.clone());
        match wm.action {
            CorrectionActionKind::Delete => {
                if let Some(sub) = privacy.submissions.get_mut(&wm.target_id) {
                    sub.answer_text = None;
                    sub.internal_custody_note = None;
                    sub.state = SubmissionState::Deleted;
                    sub.version = sub.version.max(wm.target_revision);
                    sub.updated_at = now;
                }
            }
            CorrectionActionKind::TenantPurge => {
                if let Some(tenant_id) = wm.scope.tenant_id() {
                    if wm.target_kind == "TENANT_SUBJECT" {
                        privacy
                            .tenant_purged_subjects
                            .insert(format!("{tenant_id}|{}", wm.target_id));
                        for sub in privacy.submissions.values_mut() {
                            if sub.tenant_id == tenant_id && sub.owner_subject_id == wm.target_id {
                                sub.answer_text = None;
                                sub.internal_custody_note = None;
                                sub.state = SubmissionState::Deleted;
                                sub.version = sub.version.max(wm.target_revision);
                                sub.updated_at = now;
                            }
                        }
                    } else if let Some(sub) = privacy.submissions.get_mut(&wm.target_id) {
                        if sub.tenant_id == tenant_id {
                            sub.answer_text = None;
                            sub.internal_custody_note = None;
                            sub.state = SubmissionState::Deleted;
                            sub.version = sub.version.max(wm.target_revision);
                            sub.updated_at = now;
                        }
                    }
                }
            }
            CorrectionActionKind::GlobalProfileDelete => {
                if let Some(owner_id) = wm.scope.global_owner_id() {
                    for profile in privacy.global_profiles.values_mut() {
                        if profile.owner_subject_id == owner_id
                            && (profile.profile_id == wm.target_id
                                || profile.owner_subject_id == wm.target_id)
                        {
                            profile.display_name = None;
                            profile.bio = None;
                            profile.context_ids.clear();
                            profile.state = GlobalProfileState::Deleted;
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
    }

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

    let summary = json!({
        "restored": true,
        "snapshot_id": snapshot_id,
        "status": "RESTORE_LOCKED",
        "ready_acknowledged": false,
        "restore_generation": next_restore_gen,
        "fence_token": next_fence,
        "store_registry_revision": privacy.store_registry.revision,
        "applied_external_watermarks": ext.watermarks.len(),
        "preserved_tombstones": privacy.tombstones.len(),
        "unknown_effect_ids_preserved": privacy.jobs.unknown_effect_ids.len(),
    });

    Ok((ext, summary))
}

/// Promotes `restore_barrier` from `RestoreLocked` to `Normal` (`ready_acknowledged = true`)
/// strictly ONLY after a complete valid 5-lane quorum for `watermark_id` matching the
/// exact current `ext.current_restore_generation`.
pub(crate) fn attempt_restore_reopen(
    state: &mut PrivacyState,
    ext: &ExternalPrivacyControlState,
    watermark_id: &str,
    now: i64,
) -> Result<Value, PrivacyError> {
    store::validate_opaque_id(watermark_id)?;

    if ext.current_restore_generation == 0
        || state.restore_barrier.restore_generation != ext.current_restore_generation
        || state.store_registry.generations.get(&ConsumerLane::Restore)
            != Some(&ext.current_restore_generation)
    {
        return Err(PrivacyError::StaleGeneration);
    }

    let wm = state
        .watermarks
        .get(watermark_id)
        .or_else(|| ext.watermarks.iter().rev().find(|w| w.id == watermark_id))
        .ok_or(PrivacyError::NotFound)?;

    let restore_member = wm
        .required_consumers
        .iter()
        .find(|m| m.lane == ConsumerLane::Restore)
        .ok_or(PrivacyError::QuorumIncomplete)?;
    if restore_member.store_generation != ext.current_restore_generation {
        return Err(PrivacyError::StaleGeneration);
    }

    let summary = quorum::evaluate_quorum(state, ext, watermark_id, true)?;
    if summary["confirmed"].as_bool() != Some(true) {
        let has_stale_restore_ack = ext
            .external_acks
            .iter()
            .chain(state.acks.iter())
            .any(|ack| {
                ack.watermark_id == watermark_id
                    && ack.lane == ConsumerLane::Restore
                    && ack.store_generation != ext.current_restore_generation
            });
        state.restore_barrier.status = RestoreBarrierStatus::RestoreLocked;
        state.restore_barrier.ready_acknowledged = false;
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
            ack.watermark_id == watermark_id
                && ack.lane == ConsumerLane::Restore
                && ack.store_generation == ext.current_restore_generation
                && ack.manifest_digest == wm.manifest_digest
        });
    if !has_current_restore_ack {
        state.restore_barrier.status = RestoreBarrierStatus::RestoreLocked;
        state.restore_barrier.ready_acknowledged = false;
        return Err(PrivacyError::StaleGeneration);
    }

    state
        .restore_barrier
        .applied_watermark_ids
        .insert(watermark_id.to_owned());
    state.restore_barrier.status = RestoreBarrierStatus::Normal;
    state.restore_barrier.ready_acknowledged = true;
    state.restore_barrier.last_transition_at = Some(now);

    Ok(json!({
        "reopened": true,
        "status": "NORMAL",
        "ready_acknowledged": true,
        "restore_generation": ext.current_restore_generation,
        "fence_token": state.restore_barrier.fence_token,
        "watermark_id": watermark_id,
        "quorum": summary,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::privacy::{correction, model::PrivacyScope};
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
    fn restore_fails_closed_without_external_control_and_reopens_only_on_new_gen_quorum() {
        let root = temp_root("quorum");
        let now = 1_700_000_000_i64;
        let mut privacy = PrivacyState::default();
        let mut authority = AuthorityState::default();
        let mut ext = ExternalControlStore::load_or_init(&root, 1).unwrap();

        let sub = correction::seed_synthetic_submission(
            &mut privacy,
            &mut ext,
            "tenant.a",
            "subj.1",
            "choice.1",
            Some("secret answer".into()),
            Some("custody note".into()),
            now,
            now,
        )
        .unwrap();
        privacy.jobs.unknown_effect_ids.insert("eff.unknown.1".into());

        // Capture snapshot before deletion.
        capture_synthetic_snapshot(&privacy, &authority, &root, "snap-1", &mut ext, now).unwrap();
        assert!(ext.restore_horizon_ts.is_some());

        // Simulate post-snapshot deletion recorded in external control.
        let scope = PrivacyScope::Tenant {
            tenant_id: "tenant.a".into(),
        };
        let wm_old = quorum::seal_watermark_manifest(
            &mut privacy,
            &mut ext,
            &scope,
            "ANSWER_SUBMISSION",
            &sub.id,
            CorrectionActionKind::Delete,
            2,
            now + 10,
        )
        .unwrap();
        let _ = quorum::run_four_cleanup_consumers(&mut privacy, &mut ext, &wm_old.id, now + 11)
            .unwrap();
        let _ = quorum::run_restore_consumer_ack(&mut privacy, &mut ext, &wm_old.id, now + 12)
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
        assert_eq!(privacy.submissions[&sub.id].state, SubmissionState::Deleted);
        assert_eq!(privacy.submissions[&sub.id].answer_text, None);
        assert!(privacy.projections.submissions.is_empty());
        assert!(privacy.cache.entries.is_empty());
        assert!(privacy.jobs.unknown_effect_ids.contains("eff.unknown.1"));

        // Old gen-1 watermark cannot reopen gen-2 restore barrier.
        assert_eq!(
            attempt_restore_reopen(&mut privacy, &ext2, &wm_old.id, now + 35),
            Err(PrivacyError::StaleGeneration)
        );
        assert_eq!(
            privacy.restore_barrier.status,
            RestoreBarrierStatus::RestoreLocked
        );

        // Fresh gen-2 watermark with only 4 lanes cannot reopen.
        let wm_new = quorum::seal_watermark_manifest(
            &mut privacy,
            &mut ext2,
            &scope,
            "ANSWER_SUBMISSION",
            &sub.id,
            CorrectionActionKind::Delete,
            2,
            now + 40,
        )
        .unwrap();
        let _ = quorum::run_four_cleanup_consumers(&mut privacy, &mut ext2, &wm_new.id, now + 41)
            .unwrap();
        assert_eq!(
            attempt_restore_reopen(&mut privacy, &ext2, &wm_new.id, now + 42),
            Err(PrivacyError::QuorumIncomplete)
        );

        // Complete 5th RESTORE lane at gen-2 -> reopen succeeds!
        let _ = quorum::run_restore_consumer_ack(&mut privacy, &mut ext2, &wm_new.id, now + 43)
            .unwrap();
        let reopened = attempt_restore_reopen(&mut privacy, &ext2, &wm_new.id, now + 44).unwrap();
        assert_eq!(reopened["status"], "NORMAL");
        assert_eq!(reopened["ready_acknowledged"], true);
        assert_eq!(privacy.restore_barrier.status, RestoreBarrierStatus::Normal);
        assert!(privacy.restore_barrier.ready_acknowledged);

        let _ = fs::remove_dir_all(&root);
    }
}

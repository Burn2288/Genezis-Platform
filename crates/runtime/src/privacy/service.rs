//! Closed typed JSON dispatch for DEV-22 Privacy, Export & Restore Barrier flows.
//! Never logs or prints raw secrets, credentials, cookies, or tokens.
use super::{
    authority::{
        VerifiedPrivacyActor, authorize_global_profile_owner, enforce_read_gate, resolve_scope,
    },
    correction, export_build, export_delivery,
    model::{
        CorrectionActionKind, ExternalPrivacyControlState, GlobalProfileState, PrivacyError,
        PrivacyScopeInput, PrivacyStoreAck, SyntheticCredentialRecord,
        SyntheticSecurityAuditRecord,
    },
    quorum,
    register::{
        ConsumerLane, DataCategory, DataPurpose, DataRegister, RETENTION_SECURITY_AUDIT_SECS,
        RegisterUsage,
    },
    restore,
    store::{self, ExternalControlStore},
};
use crate::{
    authority::model::Status,
    identity::store::IdentityUnitOfWork,
    mfa::store::LockedMfa,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{path::Path, sync::Mutex};

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum PrivacyRequest {
    Privacy { command: PrivacyCommand },
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum UsageKind {
    Read,
    Export,
    Correct,
    Delete,
    Restore,
}

impl UsageKind {
    fn into_register(self) -> RegisterUsage {
        match self {
            Self::Read => RegisterUsage::Read,
            Self::Export => RegisterUsage::Export,
            Self::Correct => RegisterUsage::Correct,
            Self::Delete => RegisterUsage::Delete,
            Self::Restore => RegisterUsage::Restore,
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum PrivacyCommand {
    RegisterSummary {},
    RegisterCheck {
        category: DataCategory,
        usage: UsageKind,
        scope_kind: String,
        purpose: DataPurpose,
    },
    RegisterRetentionCheck {
        category: DataCategory,
        reference_ts: i64,
        #[serde(default)]
        now_ts: Option<i64>,
        #[serde(default)]
        max_restore_horizon_ts: Option<i64>,
    },
    SeedSubmission {
        tenant_id: String,
        #[serde(default)]
        owner_subject_id: Option<String>,
        choice_id: String,
        #[serde(default)]
        answer_text: Option<String>,
        #[serde(default)]
        internal_custody_note: Option<String>,
        #[serde(default)]
        retention_anchor_at: Option<i64>,
        #[serde(default)]
        clock_override: Option<i64>,
    },
    SeedGlobalProfile {
        #[serde(default)]
        owner_subject_id: Option<String>,
        #[serde(default)]
        display_name: Option<String>,
        #[serde(default)]
        bio: Option<String>,
        #[serde(default)]
        clock_override: Option<i64>,
    },
    SeedCredential {
        #[serde(default)]
        subject_id: Option<String>,
        #[serde(default)]
        tenant_id: Option<String>,
        raw_secret_marker: String,
        #[serde(default)]
        clock_override: Option<i64>,
    },
    SeedSecurityAudit {
        #[serde(default)]
        tenant_id: Option<String>,
        #[serde(default)]
        subject_id: Option<String>,
        action: String,
        #[serde(default)]
        clock_override: Option<i64>,
    },
    SeedUnknownEffect {
        effect_id: String,
    },
    ReadSubmission {
        scope: PrivacyScopeInput,
        submission_id: String,
        #[serde(default)]
        clock_override: Option<i64>,
    },
    ReadGlobalProfile {
        scope: PrivacyScopeInput,
        #[serde(default)]
        clock_override: Option<i64>,
    },
    ReadGlobalProfileDeletionStatus {
        scope: PrivacyScopeInput,
        #[serde(default)]
        correction_id: Option<String>,
    },
    ReadStateSnapshot {},
    CorrectSubmission {
        scope: PrivacyScopeInput,
        submission_id: String,
        new_choice_id: String,
        #[serde(default)]
        new_answer_text: Option<String>,
        expected_version: u64,
        #[serde(default)]
        reason_code: Option<String>,
        idempotency_key: String,
        #[serde(default)]
        clock_override: Option<i64>,
    },
    DeleteSubmission {
        scope: PrivacyScopeInput,
        submission_id: String,
        expected_version: u64,
        #[serde(default)]
        reason_code: Option<String>,
        idempotency_key: String,
        #[serde(default)]
        clock_override: Option<i64>,
    },
    ReadCorrection {
        scope: PrivacyScopeInput,
        correction_id: String,
        #[serde(default)]
        clock_override: Option<i64>,
    },
    GetCorrectionWatermark {
        scope: PrivacyScopeInput,
        correction_id: String,
    },
    PurgeTenantSubject {
        tenant_id: String,
        #[serde(default)]
        target_subject_id: Option<String>,
        #[serde(default)]
        clock_override: Option<i64>,
    },
    DeleteGlobalProfile {
        expected_version: u64,
        idempotency_key: String,
        #[serde(default)]
        clock_override: Option<i64>,
    },
    ExportRequest {
        scope: PrivacyScopeInput,
        from_ts: i64,
        to_ts: i64,
        expected_version: u64,
        idempotency_key: String,
        #[serde(default)]
        clock_override: Option<i64>,
    },
    ExportMaterialize {
        export_id: String,
        #[serde(default)]
        clock_override: Option<i64>,
    },
    ExportRead {
        scope: PrivacyScopeInput,
        export_id: String,
        #[serde(default)]
        clock_override: Option<i64>,
    },
    ExportDownloadIssue {
        scope: PrivacyScopeInput,
        export_id: String,
        expected_version: u64,
        idempotency_key: String,
        #[serde(default)]
        clock_override: Option<i64>,
    },
    ExportDownloadRevoke {
        receipt_id: String,
        #[serde(default)]
        clock_override: Option<i64>,
    },
    ExportDownloadRedeem {
        download_receipt_id: String,
        #[serde(default)]
        clock_override: Option<i64>,
    },
    ExportAuditRead {
        scope: PrivacyScopeInput,
    },
    SealWatermark {
        scope: PrivacyScopeInput,
        target_kind: String,
        target_id: String,
        action: CorrectionActionKind,
        target_revision: u64,
        #[serde(default)]
        clock_override: Option<i64>,
    },
    RunConsumerLane {
        watermark_id: String,
        lane: ConsumerLane,
        #[serde(default)]
        clock_override: Option<i64>,
    },
    RunFourCleanupConsumers {
        watermark_id: String,
        #[serde(default)]
        clock_override: Option<i64>,
    },
    RunRestoreConsumerAck {
        watermark_id: String,
        #[serde(default)]
        clock_override: Option<i64>,
    },
    RecordExternalAck {
        ack: PrivacyStoreAck,
        #[serde(default)]
        clock_override: Option<i64>,
    },
    EvaluateQuorum {
        watermark_id: String,
        #[serde(default = "default_true")]
        require_restore_lane: bool,
    },
    GetWatermark {
        watermark_id: String,
    },
    CaptureSnapshot {
        snapshot_id: String,
        #[serde(default)]
        clock_override: Option<i64>,
    },
    RestoreSnapshot {
        snapshot_id: String,
        #[serde(default)]
        clock_override: Option<i64>,
    },
    AttemptRestoreReopen {
        #[serde(default)]
        watermark_id: Option<String>,
        #[serde(default)]
        clock_override: Option<i64>,
    },
    DeleteExternalControl {},
    RestoreExternalControlBackup {},
    ExternalRevokeGrant {
        grant_id: String,
    },
    ExternalRevokeSession {
        #[serde(default)]
        session_id: Option<String>,
    },
    ExternalRevokeSubject {
        subject_id: String,
    },
    ExternalBumpMinPrivacyEpoch {
        scope: PrivacyScopeInput,
        min_epoch: u64,
    },
}

fn default_true() -> bool {
    true
}

pub(crate) struct PrivacyOutcome {
    pub(crate) detail: Value,
    pub(crate) mutated: bool,
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn execute_command(
    uow: &mut IdentityUnitOfWork,
    locked: &mut LockedMfa,
    storage_root: &Path,
    control_backup: &Mutex<Option<ExternalPrivacyControlState>>,
    actor: &VerifiedPrivacyActor,
    request: PrivacyRequest,
    is_op_context: bool,
) -> Result<PrivacyOutcome, PrivacyError> {
    if !locked.matches_uow(uow) {
        return Err(PrivacyError::Forbidden);
    }
    let db_now = uow
        .db_utc()
        .await
        .map_err(|_| PrivacyError::StorageUnavailable)?
        .value()
        .timestamp();
    let PrivacyRequest::Privacy { command } = request;

    match command {
        PrivacyCommand::RegisterSummary {} => Ok(PrivacyOutcome {
            detail: DataRegister::summary_json(),
            mutated: false,
        }),
        PrivacyCommand::RegisterCheck {
            category,
            usage,
            scope_kind,
            purpose,
        } => {
            let policy = DataRegister::check_usage(
                category,
                usage.into_register(),
                &scope_kind,
                purpose,
            )
            .map_err(|err| match err {
                "scope_not_allowed" => PrivacyError::WrongRealm,
                _ => PrivacyError::PurposeDenied,
            })?;
            Ok(PrivacyOutcome {
                detail: json!({
                    "allowed": true,
                    "category": policy.category,
                    "owner_model": policy.owner_model,
                    "purpose": policy.purpose,
                    "default_visibility": policy.default_visibility,
                    "allowed_recipient": policy.allowed_recipient,
                    "retention_days": policy.retention.days,
                    "exportable": policy.exportable,
                    "correctable": policy.correctable,
                    "deletable": policy.deletable,
                }),
                mutated: false,
            })
        }
        PrivacyCommand::RegisterRetentionCheck {
            category,
            reference_ts,
            now_ts,
            max_restore_horizon_ts,
        } => {
            let effective_now = store::now_secs(now_ts, db_now);
            let expired = DataRegister::is_retention_expired(
                category,
                reference_ts,
                effective_now,
                max_restore_horizon_ts,
            );
            let ledger_valid = DataRegister::ledger_retention_valid(
                reference_ts,
                effective_now,
                max_restore_horizon_ts,
            );
            Ok(PrivacyOutcome {
                detail: json!({
                    "category": category,
                    "expired": expired,
                    "ledger_retention_valid": ledger_valid,
                    "reference_ts": reference_ts,
                    "checked_at": effective_now,
                }),
                mutated: false,
            })
        }
        PrivacyCommand::SeedSubmission {
            tenant_id,
            owner_subject_id,
            choice_id,
            answer_text,
            internal_custody_note,
            retention_anchor_at,
            clock_override,
        } => {
            let now = store::now_secs(clock_override, db_now);
            let mut ext = ExternalControlStore::load_or_init(storage_root, 1)?;
            let owner = owner_subject_id.unwrap_or_else(|| actor.subject_id.clone());
            let anchor = retention_anchor_at.unwrap_or(now);
            let sub = correction::seed_synthetic_submission(
                &mut locked.state.privacy,
                &mut ext,
                &tenant_id,
                &owner,
                &choice_id,
                answer_text,
                internal_custody_note,
                anchor,
                now,
            )?;
            ExternalControlStore::save(storage_root, &ext)?;
            Ok(PrivacyOutcome {
                detail: json!({
                    "submission_id": sub.id,
                    "tenant_id": sub.tenant_id,
                    "owner_subject_id": sub.owner_subject_id,
                    "version": sub.version,
                    "choice_id": sub.choice_id,
                    "state": sub.state,
                }),
                mutated: true,
            })
        }
        PrivacyCommand::SeedGlobalProfile {
            owner_subject_id,
            display_name,
            bio,
            clock_override,
        } => {
            let now = store::now_secs(clock_override, db_now);
            let _ = ExternalControlStore::load_or_init(storage_root, 1)?;
            let owner = owner_subject_id.unwrap_or_else(|| actor.subject_id.clone());
            let profile = correction::seed_global_profile(
                &mut locked.state.privacy,
                &owner,
                display_name,
                bio,
                now,
            )?;
            Ok(PrivacyOutcome {
                detail: json!({
                    "profile_id": profile.profile_id,
                    "owner_subject_id": profile.owner_subject_id,
                    "version": profile.version,
                    "state": profile.state,
                    "privacy_epoch": profile.privacy_epoch,
                }),
                mutated: true,
            })
        }
        PrivacyCommand::SeedCredential {
            subject_id,
            tenant_id,
            raw_secret_marker,
            clock_override,
        } => {
            let now = store::now_secs(clock_override, db_now);
            let subj = subject_id.unwrap_or_else(|| actor.subject_id.clone());
            store::validate_opaque_id(&subj)?;
            if let Some(ref tid) = tenant_id {
                store::validate_opaque_id(tid)?;
            }
            if raw_secret_marker.is_empty() || raw_secret_marker.len() > 256 {
                return Err(PrivacyError::InvalidRequest);
            }
            let id = store::fresh_id("cred")?;
            let rec = SyntheticCredentialRecord {
                id: id.clone(),
                subject_id: subj,
                tenant_id,
                category: DataCategory::Credential,
                raw_secret_marker,
                revoked: false,
                created_at: now,
            };
            locked.state.privacy.credentials.insert(id.clone(), rec);
            Ok(PrivacyOutcome {
                detail: json!({
                    "credential_id": id,
                    "category": "CREDENTIAL",
                    "stored": true,
                }),
                mutated: true,
            })
        }
        PrivacyCommand::SeedSecurityAudit {
            tenant_id,
            subject_id,
            action,
            clock_override,
        } => {
            let now = store::now_secs(clock_override, db_now);
            let subj = subject_id.unwrap_or_else(|| actor.subject_id.clone());
            store::validate_opaque_id(&subj)?;
            if let Some(ref tid) = tenant_id {
                store::validate_opaque_id(tid)?;
            }
            store::validate_opaque_id(&action)?;
            let id = store::fresh_id("secaud")?;
            let retention_until = now.saturating_add(RETENTION_SECURITY_AUDIT_SECS);
            let rec = SyntheticSecurityAuditRecord {
                id: id.clone(),
                tenant_id,
                subject_id: subj,
                action,
                created_at: now,
                retention_until,
            };
            locked.state.privacy.security_audits.push(rec);
            Ok(PrivacyOutcome {
                detail: json!({
                    "audit_id": id,
                    "category": "SECURITY_AUDIT",
                    "retention_until": store::format_rfc3339_utc(retention_until),
                }),
                mutated: true,
            })
        }
        PrivacyCommand::SeedUnknownEffect { effect_id } => {
            store::validate_opaque_id(&effect_id)?;
            locked
                .state
                .privacy
                .jobs
                .unknown_effect_ids
                .insert(effect_id.clone());
            Ok(PrivacyOutcome {
                detail: json!({
                    "effect_id": effect_id,
                    "tracked_unknown": true,
                }),
                mutated: true,
            })
        }
        PrivacyCommand::ReadSubmission {
            scope,
            submission_id,
            clock_override,
        } => {
            let now = store::now_secs(clock_override, db_now);
            let ext = ExternalControlStore::load_strict(storage_root)?;
            let res = correction::read_submission_current(
                &locked.state.privacy,
                &locked.state.authority,
                &ext,
                actor,
                scope,
                &submission_id,
                now,
            )?;
            Ok(PrivacyOutcome {
                detail: res,
                mutated: false,
            })
        }
        PrivacyCommand::ReadGlobalProfile {
            scope,
            clock_override,
        } => {
            let now = store::now_secs(clock_override, db_now);
            let ext = ExternalControlStore::load_strict(storage_root)?;
            let resolved = resolve_scope(scope, actor)?;
            let profile = locked
                .state
                .privacy
                .global_profiles
                .values()
                .find(|p| p.owner_subject_id == actor.subject_id)
                .ok_or(PrivacyError::NotFound)?;
            authorize_global_profile_owner(
                &locked.state.privacy,
                &ext,
                actor,
                &resolved,
                Some(profile),
            )?;
            enforce_read_gate(
                &locked.state.privacy,
                &ext,
                DataCategory::Profile,
                DataPurpose::OptionalProfile,
                actor,
                &resolved,
                &profile.profile_id,
                now,
            )?;
            if matches!(
                profile.state,
                GlobalProfileState::DeletionPending | GlobalProfileState::Deleted
            ) {
                return Err(PrivacyError::NotFound);
            }
            Ok(PrivacyOutcome {
                detail: json!({
                    "profile_id": profile.profile_id,
                    "owner_subject_id": profile.owner_subject_id,
                    "version": profile.version,
                    "display_name": profile.display_name,
                    "bio": profile.bio,
                    "state": profile.state,
                    "privacy_epoch": profile.privacy_epoch,
                }),
                mutated: false,
            })
        }
        PrivacyCommand::ReadGlobalProfileDeletionStatus {
            scope,
            correction_id,
        } => {
            let ext = ExternalControlStore::load_strict(storage_root)?;
            let resolved = resolve_scope(scope, actor)?;
            let profile = locked
                .state
                .privacy
                .global_profiles
                .values()
                .find(|p| p.owner_subject_id == actor.subject_id)
                .ok_or(PrivacyError::NotFound)?;
            authorize_global_profile_owner(
                &locked.state.privacy,
                &ext,
                actor,
                &resolved,
                Some(profile),
            )?;
            let job = if let Some(cid) = correction_id {
                store::validate_opaque_id(&cid)?;
                let found = locked
                    .state
                    .privacy
                    .correction_jobs
                    .get(&cid)
                    .ok_or(PrivacyError::NotFound)?;
                if found.scope != resolved || found.target_id != profile.profile_id {
                    return Err(PrivacyError::Forbidden);
                }
                Some(found)
            } else {
                locked
                    .state
                    .privacy
                    .correction_jobs
                    .values()
                    .filter(|j| {
                        j.scope == resolved
                            && j.target_id == profile.profile_id
                            && j.action == CorrectionActionKind::GlobalProfileDelete
                    })
                    .max_by(|a, b| {
                        a.updated_at
                            .cmp(&b.updated_at)
                            .then_with(|| a.correction_id.cmp(&b.correction_id))
                    })
            };
            let wm = if let Some(j) = job {
                locked
                    .state
                    .privacy
                    .watermarks
                    .get(&j.watermark_id)
                    .or_else(|| {
                        ext.watermarks
                            .iter()
                            .rev()
                            .find(|w| w.id == j.watermark_id)
                    })
            } else {
                ext.watermarks
                    .iter()
                    .rev()
                    .chain(locked.state.privacy.watermarks.values())
                    .find(|w| {
                        w.scope == resolved
                            && w.target_id == profile.profile_id
                            && w.action == CorrectionActionKind::GlobalProfileDelete
                    })
            };
            let remaining_consumers: Value = if let Some(j) = job {
                json!(j.remaining_consumers)
            } else if let Some(w) = wm {
                let summary =
                    quorum::evaluate_quorum(&locked.state.privacy, &ext, &w.id, true)?;
                summary["missing_lanes"].clone()
            } else {
                json!([])
            };
            Ok(PrivacyOutcome {
                detail: json!({
                    "profile_id": profile.profile_id,
                    "version": profile.version,
                    "state": profile.state,
                    "privacy_epoch": profile.privacy_epoch,
                    "correction_id": job.map(|j| j.correction_id.as_str()),
                    "correction_status": job.map(|j| j.status),
                    "watermark_id": wm.map(|w| w.id.as_str()),
                    "watermark_state": wm.map(|w| w.state),
                    "remaining_consumers": remaining_consumers,
                }),
                mutated: false,
            })
        }
        PrivacyCommand::ReadStateSnapshot {} => {
            let ext_present = ExternalControlStore::load_strict(storage_root).ok();
            let active_memberships: Vec<&str> = locked
                .state
                .authority
                .memberships
                .values()
                .filter(|m| m.subject_id == actor.subject_id && m.status == Status::Active)
                .map(|m| m.project_id.as_str())
                .collect();
            let unknown_effects: Vec<&str> = locked
                .state
                .privacy
                .jobs
                .unknown_effect_ids
                .iter()
                .map(String::as_str)
                .collect();
            let purged: Vec<&str> = locked
                .state
                .privacy
                .tenant_purged_subjects
                .iter()
                .map(String::as_str)
                .collect();
            Ok(PrivacyOutcome {
                detail: json!({
                    "restore_barrier": locked.state.privacy.restore_barrier,
                    "store_registry": locked.state.privacy.store_registry,
                    "external_control_present": ext_present.is_some(),
                    "external_restore_generation": ext_present.as_ref().map(|e| e.current_restore_generation),
                    "external_fence_token": ext_present.as_ref().map(|e| e.fence_token),
                    "projections_count": locked.state.privacy.projections.submissions.len(),
                    "cache_count": locked.state.privacy.cache.entries.len(),
                    "pending_jobs_count": locked.state.privacy.jobs.pending_job_ids.len(),
                    "cancelled_jobs_count": locked.state.privacy.jobs.cancelled_job_ids.len(),
                    "unknown_effect_ids": unknown_effects,
                    "tombstone_count": locked.state.privacy.tombstones.len(),
                    "watermark_count": locked.state.privacy.watermarks.len(),
                    "tenant_purged_subjects": purged,
                    "actor_active_membership_projects": active_memberships,
                }),
                mutated: false,
            })
        }
        PrivacyCommand::CorrectSubmission {
            scope,
            submission_id,
            new_choice_id,
            new_answer_text,
            expected_version,
            reason_code,
            idempotency_key,
            clock_override,
        } => {
            let now = store::now_secs(clock_override, db_now);
            let mut ext = ExternalControlStore::load_strict(storage_root)?;
            let res = correction::correct_submission(
                &mut locked.state.privacy,
                &locked.state.authority,
                &mut ext,
                actor,
                scope,
                &submission_id,
                &new_choice_id,
                new_answer_text,
                expected_version,
                reason_code,
                &idempotency_key,
                now,
            )?;
            ExternalControlStore::save(storage_root, &ext)?;
            Ok(PrivacyOutcome {
                detail: res,
                mutated: true,
            })
        }
        PrivacyCommand::DeleteSubmission {
            scope,
            submission_id,
            expected_version,
            reason_code,
            idempotency_key,
            clock_override,
        } => {
            let now = store::now_secs(clock_override, db_now);
            let mut ext = ExternalControlStore::load_strict(storage_root)?;
            let res = correction::delete_submission(
                &mut locked.state.privacy,
                &locked.state.authority,
                &mut ext,
                actor,
                scope,
                &submission_id,
                expected_version,
                reason_code,
                &idempotency_key,
                now,
            )?;
            ExternalControlStore::save(storage_root, &ext)?;
            Ok(PrivacyOutcome {
                detail: res,
                mutated: true,
            })
        }
        PrivacyCommand::ReadCorrection {
            scope,
            correction_id,
            clock_override,
        } => {
            let now = store::now_secs(clock_override, db_now);
            let ext = ExternalControlStore::load_strict(storage_root)?;
            let res = correction::read_correction(
                &locked.state.privacy,
                &locked.state.authority,
                &ext,
                actor,
                scope,
                &correction_id,
                now,
            )?;
            Ok(PrivacyOutcome {
                detail: res,
                mutated: false,
            })
        }
        PrivacyCommand::GetCorrectionWatermark {
            scope,
            correction_id,
        } => {
            let resolved = resolve_scope(scope, actor)?;
            store::validate_opaque_id(&correction_id)?;
            let job = locked
                .state
                .privacy
                .correction_jobs
                .get(&correction_id)
                .ok_or(PrivacyError::NotFound)?;
            if job.scope != resolved {
                return Err(PrivacyError::Forbidden);
            }
            let wm = locked
                .state
                .privacy
                .watermarks
                .get(&job.watermark_id)
                .cloned();
            Ok(PrivacyOutcome {
                detail: json!({
                    "correction_id": job.correction_id,
                    "watermark_id": job.watermark_id,
                    "status": job.status,
                    "remaining_consumers": job.remaining_consumers,
                    "watermark": wm,
                }),
                mutated: false,
            })
        }
        PrivacyCommand::PurgeTenantSubject {
            tenant_id,
            target_subject_id,
            clock_override,
        } => {
            let now = store::now_secs(clock_override, db_now);
            let mut ext = ExternalControlStore::load_strict(storage_root)?;
            let target = target_subject_id.unwrap_or_else(|| actor.subject_id.clone());
            let res = correction::purge_tenant_subject(
                &mut locked.state.privacy,
                &mut ext,
                actor,
                &tenant_id,
                &target,
                now,
            )?;
            ExternalControlStore::save(storage_root, &ext)?;
            Ok(PrivacyOutcome {
                detail: res,
                mutated: true,
            })
        }
        PrivacyCommand::DeleteGlobalProfile {
            expected_version,
            idempotency_key,
            clock_override,
        } => {
            let now = store::now_secs(clock_override, db_now);
            let mut ext = ExternalControlStore::load_strict(storage_root)?;
            let res = correction::delete_global_profile(
                &mut locked.state.privacy,
                &mut ext,
                actor,
                expected_version,
                &idempotency_key,
                now,
            )?;
            ExternalControlStore::save(storage_root, &ext)?;
            Ok(PrivacyOutcome {
                detail: res,
                mutated: true,
            })
        }
        PrivacyCommand::ExportRequest {
            scope,
            from_ts,
            to_ts,
            expected_version,
            idempotency_key,
            clock_override,
        } => {
            let now = store::now_secs(clock_override, db_now);
            let ext = ExternalControlStore::load_strict(storage_root)?;
            let res = export_build::request_export(
                &mut locked.state.privacy,
                &locked.state.authority,
                &ext,
                actor,
                scope,
                from_ts,
                to_ts,
                expected_version,
                &idempotency_key,
                is_op_context,
                now,
            )?;
            Ok(PrivacyOutcome {
                detail: res,
                mutated: true,
            })
        }
        PrivacyCommand::ExportMaterialize {
            export_id,
            clock_override,
        } => {
            let now = store::now_secs(clock_override, db_now);
            let ext = ExternalControlStore::load_strict(storage_root)?;
            let res = export_build::materialize_export_job(
                &mut locked.state.privacy,
                &locked.state.authority,
                &ext,
                storage_root,
                &export_id,
                now,
            )?;
            Ok(PrivacyOutcome {
                detail: res,
                mutated: true,
            })
        }
        PrivacyCommand::ExportRead {
            scope,
            export_id,
            clock_override,
        } => {
            let now = store::now_secs(clock_override, db_now);
            let ext = ExternalControlStore::load_strict(storage_root)?;
            let res = export_delivery::read_export_status(
                &locked.state.privacy,
                &locked.state.authority,
                &ext,
                actor,
                scope,
                &export_id,
                now,
            )?;
            Ok(PrivacyOutcome {
                detail: res,
                mutated: false,
            })
        }
        PrivacyCommand::ExportDownloadIssue {
            scope,
            export_id,
            expected_version,
            idempotency_key,
            clock_override,
        } => {
            let now = store::now_secs(clock_override, db_now);
            let ext = ExternalControlStore::load_strict(storage_root)?;
            let res = export_delivery::issue_download_receipt(
                &mut locked.state.privacy,
                &locked.state.authority,
                &ext,
                actor,
                scope,
                &export_id,
                expected_version,
                &idempotency_key,
                is_op_context,
                now,
            )?;
            Ok(PrivacyOutcome {
                detail: res,
                mutated: true,
            })
        }
        PrivacyCommand::ExportDownloadRevoke {
            receipt_id,
            clock_override,
        } => {
            let now = store::now_secs(clock_override, db_now);
            let res = export_delivery::revoke_download_receipt(
                &mut locked.state.privacy,
                actor,
                &receipt_id,
                now,
            )?;
            Ok(PrivacyOutcome {
                detail: res,
                mutated: true,
            })
        }
        PrivacyCommand::ExportDownloadRedeem {
            download_receipt_id,
            clock_override,
        } => {
            let now = store::now_secs(clock_override, db_now);
            let ext = ExternalControlStore::load_strict(storage_root)?;
            let resp = export_delivery::redeem_download(
                &mut locked.state.privacy,
                &locked.state.authority,
                &ext,
                storage_root,
                actor,
                &download_receipt_id,
                now,
            )?;
            let zip_magic_ok = resp.zip_bytes.starts_with(b"PK\x03\x04");
            let manifest_bytes =
                export_build::extract_stored_zip_entry(&resp.zip_bytes, "manifest.json")?;
            let data_bytes =
                export_build::extract_stored_zip_entry(&resp.zip_bytes, "data.json")?;
            let manifest: Value = serde_json::from_slice(&manifest_bytes)
                .map_err(|_| PrivacyError::StorageUnavailable)?;
            let data: Value = serde_json::from_slice(&data_bytes)
                .map_err(|_| PrivacyError::StorageUnavailable)?;
            Ok(PrivacyOutcome {
                detail: json!({
                    "content_type": resp.content_type,
                    "content_disposition": resp.content_disposition,
                    "cache_control": resp.cache_control,
                    "content_length": resp.content_length,
                    "artifact_sha256": resp.artifact_sha256,
                    "zip_magic_ok": zip_magic_ok,
                    "manifest": manifest,
                    "data": data,
                }),
                mutated: true,
            })
        }
        PrivacyCommand::ExportAuditRead { scope } => {
            let records =
                export_delivery::read_safe_export_audit(&locked.state.privacy, actor, scope)?;
            Ok(PrivacyOutcome {
                detail: json!({ "audits": records }),
                mutated: false,
            })
        }
        PrivacyCommand::SealWatermark {
            scope,
            target_kind,
            target_id,
            action,
            target_revision,
            clock_override,
        } => {
            let now = store::now_secs(clock_override, db_now);
            let mut ext = ExternalControlStore::load_strict(storage_root)?;
            let resolved = resolve_scope(scope, actor)?;
            let wm = quorum::seal_watermark_manifest(
                &mut locked.state.privacy,
                &mut ext,
                &resolved,
                &target_kind,
                &target_id,
                action,
                target_revision,
                now,
            )?;
            ExternalControlStore::save(storage_root, &ext)?;
            Ok(PrivacyOutcome {
                detail: json!({ "watermark": wm }),
                mutated: true,
            })
        }
        PrivacyCommand::RunConsumerLane {
            watermark_id,
            lane,
            clock_override,
        } => {
            let now = store::now_secs(clock_override, db_now);
            let mut ext = ExternalControlStore::load_strict(storage_root)?;
            let ack = quorum::run_consumer_lane(
                &mut locked.state.privacy,
                &mut ext,
                &watermark_id,
                lane,
                now,
            )?;
            ExternalControlStore::save(storage_root, &ext)?;
            Ok(PrivacyOutcome {
                detail: json!({ "ack": ack }),
                mutated: true,
            })
        }
        PrivacyCommand::RunFourCleanupConsumers {
            watermark_id,
            clock_override,
        } => {
            let now = store::now_secs(clock_override, db_now);
            let mut ext = ExternalControlStore::load_strict(storage_root)?;
            let acks = quorum::run_four_cleanup_consumers(
                &mut locked.state.privacy,
                &mut ext,
                &watermark_id,
                now,
            )?;
            ExternalControlStore::save(storage_root, &ext)?;
            Ok(PrivacyOutcome {
                detail: json!({ "acks": acks }),
                mutated: true,
            })
        }
        PrivacyCommand::RunRestoreConsumerAck {
            watermark_id,
            clock_override,
        } => {
            let now = store::now_secs(clock_override, db_now);
            let mut ext = ExternalControlStore::load_strict(storage_root)?;
            let ack = quorum::run_restore_consumer_ack(
                &mut locked.state.privacy,
                &mut ext,
                &watermark_id,
                now,
            )?;
            ExternalControlStore::save(storage_root, &ext)?;
            Ok(PrivacyOutcome {
                detail: json!({ "ack": ack }),
                mutated: true,
            })
        }
        PrivacyCommand::RecordExternalAck {
            ack,
            clock_override,
        } => {
            let now = store::now_secs(clock_override, db_now);
            let mut ext = ExternalControlStore::load_strict(storage_root)?;
            let summary =
                quorum::record_external_ack(&mut locked.state.privacy, &mut ext, ack, now)?;
            ExternalControlStore::save(storage_root, &ext)?;
            Ok(PrivacyOutcome {
                detail: summary,
                mutated: true,
            })
        }
        PrivacyCommand::EvaluateQuorum {
            watermark_id,
            require_restore_lane,
        } => {
            let ext = ExternalControlStore::load_strict(storage_root)?;
            let summary = quorum::evaluate_quorum(
                &locked.state.privacy,
                &ext,
                &watermark_id,
                require_restore_lane,
            )?;
            Ok(PrivacyOutcome {
                detail: summary,
                mutated: false,
            })
        }
        PrivacyCommand::GetWatermark { watermark_id } => {
            store::validate_opaque_id(&watermark_id)?;
            let ext = ExternalControlStore::load_strict(storage_root).ok();
            let wm = locked
                .state
                .privacy
                .watermarks
                .get(&watermark_id)
                .cloned()
                .or_else(|| {
                    ext.as_ref().and_then(|e| {
                        e.watermarks
                            .iter()
                            .rev()
                            .find(|w| w.id == watermark_id)
                            .cloned()
                    })
                })
                .ok_or(PrivacyError::NotFound)?;
            Ok(PrivacyOutcome {
                detail: json!({ "watermark": wm }),
                mutated: false,
            })
        }
        PrivacyCommand::CaptureSnapshot {
            snapshot_id,
            clock_override,
        } => {
            let now = store::now_secs(clock_override, db_now);
            let mut ext = ExternalControlStore::load_strict(storage_root)?;
            let summary = restore::capture_synthetic_snapshot(
                &locked.state.privacy,
                &locked.state.authority,
                storage_root,
                &snapshot_id,
                &mut ext,
                now,
            )?;
            Ok(PrivacyOutcome {
                detail: summary,
                mutated: false,
            })
        }
        PrivacyCommand::RestoreSnapshot {
            snapshot_id,
            clock_override,
        } => {
            let now = store::now_secs(clock_override, db_now);
            let (_ext, summary) = restore::restore_from_snapshot(
                &mut locked.state.privacy,
                &mut locked.state.authority,
                storage_root,
                &snapshot_id,
                now,
            )?;
            Ok(PrivacyOutcome {
                detail: summary,
                mutated: true,
            })
        }
        PrivacyCommand::AttemptRestoreReopen {
            watermark_id,
            clock_override,
        } => {
            let now = store::now_secs(clock_override, db_now);
            let ext = ExternalControlStore::load_strict(storage_root)?;
            let summary = restore::attempt_restore_reopen(
                &mut locked.state.privacy,
                &ext,
                watermark_id.as_deref(),
                now,
            )?;
            Ok(PrivacyOutcome {
                detail: summary,
                mutated: true,
            })
        }
        PrivacyCommand::DeleteExternalControl {} => {
            if let Ok(existing) = ExternalControlStore::load_strict(storage_root) {
                if let Ok(mut guard) = control_backup.lock() {
                    *guard = Some(existing);
                }
            }
            ExternalControlStore::delete_for_negative_test(storage_root)?;
            Ok(PrivacyOutcome {
                detail: json!({ "external_control_deleted": true }),
                mutated: false,
            })
        }
        PrivacyCommand::RestoreExternalControlBackup {} => {
            let restored = control_backup
                .lock()
                .ok()
                .and_then(|mut g| g.take())
                .ok_or(PrivacyError::NotFound)?;
            ExternalControlStore::save(storage_root, &restored)?;
            Ok(PrivacyOutcome {
                detail: json!({
                    "external_control_restored": true,
                    "current_restore_generation": restored.current_restore_generation,
                }),
                mutated: false,
            })
        }
        PrivacyCommand::ExternalRevokeGrant { grant_id } => {
            store::validate_opaque_id(&grant_id)?;
            let mut ext = ExternalControlStore::load_strict(storage_root)?;
            ext.revoked_grant_ids.insert(grant_id.clone());
            ExternalControlStore::save(storage_root, &ext)?;
            Ok(PrivacyOutcome {
                detail: json!({ "revoked_grant_id": grant_id }),
                mutated: false,
            })
        }
        PrivacyCommand::ExternalRevokeSession { session_id } => {
            let sid = session_id.unwrap_or_else(|| actor.session_id.clone());
            store::validate_opaque_id(&sid)?;
            let mut ext = ExternalControlStore::load_strict(storage_root)?;
            ext.revoked_session_ids.insert(sid.clone());
            ExternalControlStore::save(storage_root, &ext)?;
            Ok(PrivacyOutcome {
                detail: json!({ "revoked_session_id": sid }),
                mutated: false,
            })
        }
        PrivacyCommand::ExternalRevokeSubject { subject_id } => {
            store::validate_opaque_id(&subject_id)?;
            let mut ext = ExternalControlStore::load_strict(storage_root)?;
            ext.revoked_subject_ids.insert(subject_id.clone());
            ExternalControlStore::save(storage_root, &ext)?;
            Ok(PrivacyOutcome {
                detail: json!({ "revoked_subject_id": subject_id }),
                mutated: false,
            })
        }
        PrivacyCommand::ExternalBumpMinPrivacyEpoch { scope, min_epoch } => {
            if min_epoch == 0 {
                return Err(PrivacyError::InvalidRequest);
            }
            let resolved = resolve_scope(scope, actor)?;
            let mut ext = ExternalControlStore::load_strict(storage_root)?;
            ext.min_privacy_epoch_by_scope
                .insert(resolved.scope_key(), min_epoch);
            ExternalControlStore::save(storage_root, &ext)?;
            Ok(PrivacyOutcome {
                detail: json!({
                    "scope": resolved,
                    "min_privacy_epoch": min_epoch,
                }),
                mutated: false,
            })
        }
    }
}

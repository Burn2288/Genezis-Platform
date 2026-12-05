//! Export status read (CR-13.export.read.v1), explicit download receipt issuance
//! (CR-13.export.download.issue.v1), receipt revocation, closed ZIP artifact redeem,
//! and scope-authorized safe export audit reads.
#![allow(dead_code)]

use super::{
    authority::{
        VerifiedPrivacyActor, authorize_export_action, ensure_authority_open, resolve_scope,
    },
    model::{
        CorrectionActionKind, DownloadReceiptState, ExportAuditRecord, ExportDownloadReceipt,
        ExportJob, ExportJobState, ExternalPrivacyControlState, PrivacyError, PrivacyScope,
        PrivacyScopeInput, PrivacyState, WatermarkState,
    },
    register::{DOWNLOAD_RECEIPT_TTL_SECS, DataPurpose, MAX_LIVE_RECEIPTS_PER_JOB_SESSION},
    store::{self, ExportArtifactStore},
};
use crate::authority::model::AuthorityState;
use serde::Serialize;
use serde_json::{Value, json};
use std::path::Path;

pub(crate) const EXPORT_DOWNLOAD_CONTENT_TYPE: &str = "application/zip";
pub(crate) const EXPORT_DOWNLOAD_CONTENT_DISPOSITION: &str =
    "attachment; filename=\"genezis-export.zip\"";
pub(crate) const EXPORT_DOWNLOAD_CACHE_CONTROL: &str = "private, no-store";
pub(crate) const EXPORT_DOWNLOAD_REDEEM_PATH: &str = "/v2/exports/download";
const MAX_EXPORT_DOWNLOAD_BYTES: usize = 67_108_864;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ExportDownloadResponse {
    pub(crate) content_type: &'static str,
    pub(crate) content_disposition: &'static str,
    pub(crate) cache_control: &'static str,
    pub(crate) content_length: usize,
    pub(crate) artifact_sha256: String,
    pub(crate) zip_bytes: Vec<u8>,
}

fn effective_job_state(job: &ExportJob, now: i64) -> &'static str {
    match job.state {
        ExportJobState::Queued => "QUEUED",
        ExportJobState::Ready => {
            if job.expires_at.is_some_and(|exp| now >= exp) {
                "EXPIRED"
            } else {
                "READY"
            }
        }
        ExportJobState::Expired => "EXPIRED",
        ExportJobState::Failed => "FAILED",
    }
}

fn is_deletion_or_purge_action(action: CorrectionActionKind) -> bool {
    matches!(
        action,
        CorrectionActionKind::Delete
            | CorrectionActionKind::TenantPurge
            | CorrectionActionKind::GlobalProfileDelete
    )
}

/// Returns true if a privacy epoch bump or post-build deletion/purge watermark
/// or tombstone invalidates this export artifact for its scope.
fn has_post_build_invalidation(
    state: &PrivacyState,
    ext: &ExternalPrivacyControlState,
    job: &ExportJob,
) -> bool {
    if store::scope_epoch(state, &job.scope) != job.privacy_epoch_at_build {
        return true;
    }

    if ext
        .min_privacy_epoch_by_scope
        .get(&job.scope.scope_key())
        .is_some_and(|&min_epoch| job.privacy_epoch_at_build < min_epoch)
    {
        return true;
    }

    let watermark_invalidates = state
        .watermarks
        .values()
        .chain(ext.watermarks.iter())
        .any(|wm| {
            wm.scope == job.scope
                && is_deletion_or_purge_action(wm.action)
                && matches!(wm.state, WatermarkState::Pending | WatermarkState::Confirmed)
                && (wm.created_at > job.created_at || wm.effective_at > job.created_at)
        });
    if watermark_invalidates {
        return true;
    }

    state
        .tombstones
        .values()
        .chain(ext.tombstones.iter())
        .any(|tomb| tomb.scope == job.scope && tomb.erased_at > job.created_at)
}

fn compute_issue_request_digest(
    scope: &PrivacyScope,
    export_id: &str,
    expected_version: u64,
) -> Result<String, PrivacyError> {
    #[derive(Serialize)]
    struct IssueDigestPayload<'a> {
        command: &'static str,
        scope: &'a PrivacyScope,
        export_id: &'a str,
        expected_version: u64,
    }

    let canonical = serde_json_canonicalizer::to_vec(&IssueDigestPayload {
        command: "CR-13.export.download.issue.v1",
        scope,
        export_id,
        expected_version,
    })
    .map_err(|_| PrivacyError::InvalidRequest)?;
    Ok(store::sha256_hex(&canonical))
}

fn issue_idempotency_scope_tag(scope: &PrivacyScope, actor: &VerifiedPrivacyActor) -> String {
    format!(
        "CR-13.export.download.issue.v1|{}|{}|{}",
        scope.scope_key(),
        actor.subject_id,
        actor.session_id
    )
}

/// Immutable status read (`CR-13.export.read.v1`).
/// NEVER mutates state, NEVER creates a download receipt, and NEVER emits file paths.
pub(crate) fn read_export_status(
    state: &PrivacyState,
    authority: &AuthorityState,
    ext: &ExternalPrivacyControlState,
    actor: &VerifiedPrivacyActor,
    scope_input: PrivacyScopeInput,
    export_id: &str,
    now: i64,
) -> Result<Value, PrivacyError> {
    store::validate_opaque_id(export_id)?;
    let scope = resolve_scope(scope_input, actor)?;
    ensure_authority_open(state, ext, actor, &scope)?;
    authorize_export_action(state, authority, ext, actor, &scope, false, now)?;

    let job = state.export_jobs.get(export_id).ok_or(PrivacyError::NotFound)?;
    if job.scope != scope {
        return Err(PrivacyError::Forbidden);
    }

    let state_label = effective_job_state(job, now);
    let download_available = state_label == "READY";

    let download_receipt_id = if download_available {
        state
            .export_receipts
            .values()
            .filter(|r| {
                r.export_job_id == job.id
                    && r.scope == scope
                    && r.subject_id == actor.subject_id
                    && r.session_id == actor.session_id
                    && r.session_epoch == actor.session_epoch
                    && r.identity_epoch == actor.identity_epoch
                    && r.state == DownloadReceiptState::Issued
                    && now < r.expires_at
            })
            .max_by(|a, b| a.created_at.cmp(&b.created_at).then_with(|| a.id.cmp(&b.id)))
            .map(|r| r.id.as_str())
    } else {
        None
    };

    Ok(json!({
        "export_id": job.id,
        "state": state_label,
        "download_receipt_id": download_receipt_id,
        "version": job.version,
        "artifact_expires_at": job.expires_at.map(store::format_rfc3339_utc),
        "failure_code": job.failure_code,
        "download_available": download_available,
    }))
}

/// Explicit download receipt issuance (`CR-13.export.download.issue.v1`).
/// Preserves `ExportJob.version` unchanged and enforces max 5 live receipts per (job, session).
#[allow(clippy::too_many_arguments)]
pub(crate) fn issue_download_receipt(
    state: &mut PrivacyState,
    authority: &AuthorityState,
    ext: &ExternalPrivacyControlState,
    actor: &VerifiedPrivacyActor,
    scope_input: PrivacyScopeInput,
    export_id: &str,
    expected_version: u64,
    idempotency_key: &str,
    is_op_or_jit_context: bool,
    now: i64,
) -> Result<Value, PrivacyError> {
    store::validate_opaque_id(export_id)?;
    store::validate_opaque_id(idempotency_key)?;
    if expected_version == 0 {
        return Err(PrivacyError::InvalidRequest);
    }

    let scope = resolve_scope(scope_input, actor)?;
    ensure_authority_open(state, ext, actor, &scope)?;
    authorize_export_action(
        state,
        authority,
        ext,
        actor,
        &scope,
        is_op_or_jit_context,
        now,
    )?;

    let scope_tag = issue_idempotency_scope_tag(&scope, actor);
    let request_digest = compute_issue_request_digest(&scope, export_id, expected_version)?;
    if let Some(cached_json) =
        store::check_idempotency(state, &scope_tag, idempotency_key, &request_digest)?
    {
        return serde_json::from_str(&cached_json).map_err(|_| PrivacyError::StorageUnavailable);
    }

    let job = state
        .export_jobs
        .get(export_id)
        .cloned()
        .ok_or(PrivacyError::NotFound)?;
    if job.scope != scope {
        return Err(PrivacyError::Forbidden);
    }
    if job.version != expected_version {
        return Err(PrivacyError::VersionConflict);
    }

    match job.state {
        ExportJobState::Ready => {}
        ExportJobState::Expired => return Err(PrivacyError::Expired),
        ExportJobState::Queued | ExportJobState::Failed => {
            return Err(PrivacyError::InvalidState);
        }
    }

    let job_expires_at = job.expires_at.ok_or(PrivacyError::InvalidState)?;
    if now >= job_expires_at {
        return Err(PrivacyError::Expired);
    }

    let artifact_sha256 = job
        .artifact_sha256
        .clone()
        .ok_or(PrivacyError::InvalidState)?;
    if job.artifact_rel_path.is_none() {
        return Err(PrivacyError::InvalidState);
    }

    if has_post_build_invalidation(state, ext, &job) {
        return Err(PrivacyError::InvalidState);
    }
    let current_privacy_epoch = store::scope_epoch(state, &scope);

    let live_count = state
        .export_receipts
        .values()
        .filter(|r| {
            r.export_job_id == job.id
                && r.session_id == actor.session_id
                && r.state == DownloadReceiptState::Issued
                && r.expires_at > now
        })
        .count();
    if live_count >= MAX_LIVE_RECEIPTS_PER_JOB_SESSION {
        return Err(PrivacyError::ReceiptLimitExceeded);
    }

    let receipt_expires_at = now
        .checked_add(DOWNLOAD_RECEIPT_TTL_SECS)
        .ok_or(PrivacyError::InvalidRequest)?
        .min(job_expires_at);
    if now >= receipt_expires_at {
        return Err(PrivacyError::Expired);
    }

    let receipt_id = store::fresh_id("exp_rcpt")?;
    let receipt = ExportDownloadReceipt {
        id: receipt_id.clone(),
        version: 1,
        scope: scope.clone(),
        subject_id: actor.subject_id.clone(),
        session_id: actor.session_id.clone(),
        session_epoch: actor.session_epoch,
        identity_epoch: actor.identity_epoch,
        privacy_epoch: current_privacy_epoch,
        export_job_id: job.id.clone(),
        export_job_version: job.version,
        artifact_sha256,
        expires_at: receipt_expires_at,
        state: DownloadReceiptState::Issued,
        redeemed_at: None,
        created_at: now,
        updated_at: now,
        idempotency_key: idempotency_key.to_owned(),
        request_digest: request_digest.clone(),
    };
    state.export_receipts.insert(receipt_id.clone(), receipt);

    // ExportJob.version MUST remain unchanged when issuing a download receipt.
    let audit_id = store::fresh_id("exp_aud")?;
    state.export_audits.push(ExportAuditRecord {
        id: audit_id,
        event: "EXPORT_DOWNLOAD_ISSUED".to_owned(),
        scope,
        actor_subject_id: actor.subject_id.clone(),
        export_job_id: job.id.clone(),
        receipt_id: Some(receipt_id.clone()),
        purpose: job.purpose,
        recorded_at: now,
    });

    let result = json!({
        "download_receipt_id": receipt_id,
        "export_id": job.id,
        "version": 1,
        "state": "ISSUED",
        "expires_at": store::format_rfc3339_utc(receipt_expires_at),
        "redeem_path": EXPORT_DOWNLOAD_REDEEM_PATH,
    });
    let result_json = serde_json::to_string(&result).map_err(|_| PrivacyError::InvalidRequest)?;
    store::record_idempotency(
        state,
        &scope_tag,
        idempotency_key,
        &request_digest,
        &result_json,
    );

    Ok(result)
}

/// Revokes an issued download receipt (`state = Revoked`, `version += 1`) and appends audit.
pub(crate) fn revoke_download_receipt(
    state: &mut PrivacyState,
    actor: &VerifiedPrivacyActor,
    receipt_id: &str,
    now: i64,
) -> Result<Value, PrivacyError> {
    store::validate_opaque_id(receipt_id)?;
    if actor.subject_id.is_empty() || actor.session_id.is_empty() {
        return Err(PrivacyError::Unauthenticated);
    }

    let (export_job_id, scope, new_version) = {
        let receipt = state
            .export_receipts
            .get_mut(receipt_id)
            .ok_or(PrivacyError::NotFound)?;

        if receipt.subject_id != actor.subject_id {
            return Err(PrivacyError::Forbidden);
        }
        match &receipt.scope {
            PrivacyScope::Tenant { tenant_id } => {
                if actor.session_scope_kind == "TENANT" && actor.session_scope_id != *tenant_id {
                    return Err(PrivacyError::Forbidden);
                }
            }
            PrivacyScope::GlobalOwner { owner_subject_id } => {
                if *owner_subject_id != actor.subject_id {
                    return Err(PrivacyError::Forbidden);
                }
            }
        }

        match receipt.state {
            DownloadReceiptState::Issued => {}
            DownloadReceiptState::Expired => return Err(PrivacyError::Expired),
            DownloadReceiptState::Redeemed | DownloadReceiptState::Revoked => {
                return Err(PrivacyError::InvalidState);
            }
        }

        receipt.state = DownloadReceiptState::Revoked;
        receipt.version = receipt
            .version
            .checked_add(1)
            .ok_or(PrivacyError::VersionConflict)?;
        receipt.updated_at = now;

        (
            receipt.export_job_id.clone(),
            receipt.scope.clone(),
            receipt.version,
        )
    };

    let purpose = state
        .export_jobs
        .get(&export_job_id)
        .map(|j| j.purpose)
        .unwrap_or_else(|| match &scope {
            PrivacyScope::Tenant { .. } => DataPurpose::SubmissionProcessing,
            PrivacyScope::GlobalOwner { .. } => DataPurpose::OptionalProfile,
        });

    let audit_id = store::fresh_id("exp_aud")?;
    state.export_audits.push(ExportAuditRecord {
        id: audit_id,
        event: "EXPORT_DOWNLOAD_REVOKED".to_owned(),
        scope,
        actor_subject_id: actor.subject_id.clone(),
        export_job_id: export_job_id.clone(),
        receipt_id: Some(receipt_id.to_owned()),
        purpose,
        recorded_at: now,
    });

    Ok(json!({
        "download_receipt_id": receipt_id,
        "export_id": export_job_id,
        "version": new_version,
        "state": "REVOKED",
    }))
}

/// Redeems a single-use session/job/epoch-bound download receipt via the closed artifact store.
pub(crate) fn redeem_download(
    state: &mut PrivacyState,
    authority: &AuthorityState,
    ext: &ExternalPrivacyControlState,
    storage_root: &Path,
    actor: &VerifiedPrivacyActor,
    download_receipt_id: &str,
    now: i64,
) -> Result<ExportDownloadResponse, PrivacyError> {
    store::validate_opaque_id(download_receipt_id)?;

    let receipt = state
        .export_receipts
        .get(download_receipt_id)
        .cloned()
        .ok_or(PrivacyError::NotFound)?;

    ensure_authority_open(state, ext, actor, &receipt.scope)?;
    authorize_export_action(state, authority, ext, actor, &receipt.scope, false, now)?;

    if actor.session_id != receipt.session_id
        || actor.subject_id != receipt.subject_id
        || actor.session_epoch != receipt.session_epoch
        || actor.identity_epoch != receipt.identity_epoch
    {
        return Err(PrivacyError::Forbidden);
    }

    if store::scope_epoch(state, &receipt.scope) != receipt.privacy_epoch {
        return Err(PrivacyError::InvalidState);
    }
    if ext
        .min_privacy_epoch_by_scope
        .get(&receipt.scope.scope_key())
        .is_some_and(|&min_epoch| receipt.privacy_epoch < min_epoch)
    {
        return Err(PrivacyError::InvalidState);
    }

    match receipt.state {
        DownloadReceiptState::Issued => {}
        DownloadReceiptState::Expired => return Err(PrivacyError::Expired),
        DownloadReceiptState::Redeemed | DownloadReceiptState::Revoked => {
            return Err(PrivacyError::InvalidState);
        }
    }
    if receipt.redeemed_at.is_some() {
        return Err(PrivacyError::InvalidState);
    }
    if now >= receipt.expires_at {
        return Err(PrivacyError::Expired);
    }

    let job = state
        .export_jobs
        .get(&receipt.export_job_id)
        .cloned()
        .ok_or(PrivacyError::NotFound)?;
    if job.scope != receipt.scope {
        return Err(PrivacyError::Forbidden);
    }
    if job.version != receipt.export_job_version {
        return Err(PrivacyError::VersionConflict);
    }
    match job.state {
        ExportJobState::Ready => {}
        ExportJobState::Expired => return Err(PrivacyError::Expired),
        ExportJobState::Queued | ExportJobState::Failed => {
            return Err(PrivacyError::InvalidState);
        }
    }

    let job_expires_at = job.expires_at.ok_or(PrivacyError::InvalidState)?;
    if now >= job_expires_at {
        return Err(PrivacyError::Expired);
    }

    if job.privacy_epoch_at_build != receipt.privacy_epoch
        || has_post_build_invalidation(state, ext, &job)
    {
        return Err(PrivacyError::InvalidState);
    }

    let rel_path = job
        .artifact_rel_path
        .as_deref()
        .ok_or(PrivacyError::NotFound)?;
    let job_sha256 = job
        .artifact_sha256
        .as_deref()
        .ok_or(PrivacyError::InvalidState)?;
    if job_sha256 != receipt.artifact_sha256 {
        return Err(PrivacyError::InvalidState);
    }

    let zip_bytes =
        ExportArtifactStore::read_artifact(storage_root, rel_path, &receipt.artifact_sha256)?;
    if zip_bytes.is_empty() || zip_bytes.len() > MAX_EXPORT_DOWNLOAD_BYTES {
        return Err(PrivacyError::StorageUnavailable);
    }

    let stored_receipt = state
        .export_receipts
        .get_mut(download_receipt_id)
        .ok_or(PrivacyError::NotFound)?;
    if stored_receipt.state != DownloadReceiptState::Issued
        || stored_receipt.version != receipt.version
    {
        return Err(PrivacyError::VersionConflict);
    }
    stored_receipt.state = DownloadReceiptState::Redeemed;
    stored_receipt.redeemed_at = Some(now);
    stored_receipt.version = stored_receipt
        .version
        .checked_add(1)
        .ok_or(PrivacyError::VersionConflict)?;
    stored_receipt.updated_at = now;

    let audit_id = store::fresh_id("exp_aud")?;
    state.export_audits.push(ExportAuditRecord {
        id: audit_id,
        event: "EXPORT_DOWNLOAD_REDEEMED".to_owned(),
        scope: receipt.scope,
        actor_subject_id: actor.subject_id.clone(),
        export_job_id: job.id,
        receipt_id: Some(receipt.id),
        purpose: job.purpose,
        recorded_at: now,
    });

    let content_length = zip_bytes.len();
    Ok(ExportDownloadResponse {
        content_type: EXPORT_DOWNLOAD_CONTENT_TYPE,
        content_disposition: EXPORT_DOWNLOAD_CONTENT_DISPOSITION,
        cache_control: EXPORT_DOWNLOAD_CACHE_CONTROL,
        content_length,
        artifact_sha256: receipt.artifact_sha256,
        zip_bytes,
    })
}

/// Returns safe (redacted, metadata-only) export audit records for the caller's authorized scope.
pub(crate) fn read_safe_export_audit(
    state: &PrivacyState,
    actor: &VerifiedPrivacyActor,
    scope_input: PrivacyScopeInput,
) -> Result<Vec<ExportAuditRecord>, PrivacyError> {
    if actor.subject_id.is_empty() || actor.session_id.is_empty() {
        return Err(PrivacyError::Unauthenticated);
    }
    let scope = resolve_scope(scope_input, actor)?;
    match &scope {
        PrivacyScope::Tenant { tenant_id } => {
            if actor.session_scope_kind != "TENANT" || actor.session_scope_id != *tenant_id {
                return Err(PrivacyError::Forbidden);
            }
            let purged_key = format!("{tenant_id}|{}", actor.subject_id);
            if state.tenant_purged_subjects.contains(&purged_key) {
                return Err(PrivacyError::Forbidden);
            }
        }
        PrivacyScope::GlobalOwner { owner_subject_id } => {
            if *owner_subject_id != actor.subject_id {
                return Err(PrivacyError::Forbidden);
            }
        }
    }

    let records = state
        .export_audits
        .iter()
        .filter(|rec| {
            rec.scope == scope
                && match &scope {
                    PrivacyScope::GlobalOwner { .. } => rec.actor_subject_id == actor.subject_id,
                    PrivacyScope::Tenant { .. } => true,
                }
        })
        .cloned()
        .collect();
    Ok(records)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::privacy::model::PrivacyWatermark;

    fn sample_job(scope: PrivacyScope, created_at: i64, expires_at: Option<i64>) -> ExportJob {
        ExportJob {
            id: "exp-job-1".to_owned(),
            version: 2,
            scope,
            subject_id: "subj-1".to_owned(),
            from_ts: created_at - 3600,
            to_ts: created_at,
            purpose: DataPurpose::SubmissionProcessing,
            state: ExportJobState::Ready,
            artifact_rel_path: Some("exports/exp-job-1.zip".to_owned()),
            artifact_sha256: Some("a".repeat(64)),
            expires_at,
            failure_code: None,
            privacy_epoch_at_build: 1,
            created_at,
            updated_at: created_at,
            idempotency_key: "idem-req-1".to_owned(),
            request_digest: "b".repeat(64),
        }
    }

    #[test]
    fn effective_job_state_respects_expiry_and_digest_is_deterministic() {
        let scope = PrivacyScope::Tenant {
            tenant_id: "t-1".to_owned(),
        };
        let job = sample_job(scope.clone(), 1_700_000_000, Some(1_700_086_400));
        assert_eq!(effective_job_state(&job, 1_700_086_399), "READY");
        assert_eq!(effective_job_state(&job, 1_700_086_400), "EXPIRED");

        let d1 = compute_issue_request_digest(&scope, "exp-job-1", 2).unwrap();
        let d2 = compute_issue_request_digest(&scope, "exp-job-1", 2).unwrap();
        let d3 = compute_issue_request_digest(&scope, "exp-job-1", 3).unwrap();
        assert_eq!(d1, d2);
        assert_ne!(d1, d3);
        assert_eq!(d1.len(), 64);
    }

    #[test]
    fn post_build_invalidation_detects_epoch_bump_and_new_deletion_watermarks() {
        let scope = PrivacyScope::Tenant {
            tenant_id: "t-1".to_owned(),
        };
        let mut state = PrivacyState::default();
        let mut ext = ExternalPrivacyControlState::default();
        let job = sample_job(scope.clone(), 1_700_000_100, Some(1_700_086_500));

        assert!(!has_post_build_invalidation(&state, &ext, &job));

        // Deletion watermark strictly after job.created_at invalidates the build.
        ext.watermarks.push(PrivacyWatermark {
            id: "wm-1".to_owned(),
            version: 1,
            scope: scope.clone(),
            target_kind: "SUBMISSION".to_owned(),
            target_id: "sub-1".to_owned(),
            action: CorrectionActionKind::Delete,
            target_revision: 2,
            effective_at: 1_700_000_101,
            state: WatermarkState::Pending,
            sealed: true,
            required_consumers: Vec::new(),
            manifest_digest: "c".repeat(64),
            created_at: 1_700_000_101,
            updated_at: 1_700_000_101,
            retention_until: 1_703_200_000,
        });
        assert!(has_post_build_invalidation(&state, &ext, &job));

        ext.watermarks.clear();
        assert!(!has_post_build_invalidation(&state, &ext, &job));

        // Bumping local scope epoch also invalidates the build immediately.
        let _ = store::bump_scope_epoch(&mut state, &scope);
        assert!(has_post_build_invalidation(&state, &ext, &job));
    }

    #[test]
    fn revoke_download_receipt_transitions_state_increments_version_and_audits() {
        let scope = PrivacyScope::Tenant {
            tenant_id: "t-1".to_owned(),
        };
        let mut state = PrivacyState::default();
        let job = sample_job(scope.clone(), 1_700_000_000, Some(1_700_086_400));
        state.export_jobs.insert(job.id.clone(), job);

        let receipt = ExportDownloadReceipt {
            id: "exp_rcpt-1".to_owned(),
            version: 1,
            scope,
            subject_id: "subj-1".to_owned(),
            session_id: "sess-1".to_owned(),
            session_epoch: 1,
            identity_epoch: 1,
            privacy_epoch: 1,
            export_job_id: "exp-job-1".to_owned(),
            export_job_version: 2,
            artifact_sha256: "a".repeat(64),
            expires_at: 1_700_000_300,
            state: DownloadReceiptState::Issued,
            redeemed_at: None,
            created_at: 1_700_000_000,
            updated_at: 1_700_000_000,
            idempotency_key: "idem-1".to_owned(),
            request_digest: "d".repeat(64),
        };
        state.export_receipts.insert(receipt.id.clone(), receipt);

        let other = VerifiedPrivacyActor::from_subject_session(
            "subj-other",
            "sess-other",
            1,
            1,
            1,
            "TENANT",
            "t-1",
        );
        assert_eq!(
            revoke_download_receipt(&mut state, &other, "exp_rcpt-1", 1_700_000_010),
            Err(PrivacyError::Forbidden)
        );

        let owner = VerifiedPrivacyActor::from_subject_session(
            "subj-1",
            "sess-1",
            1,
            1,
            1,
            "TENANT",
            "t-1",
        );
        let res = revoke_download_receipt(&mut state, &owner, "exp_rcpt-1", 1_700_000_010).unwrap();
        assert_eq!(res["state"], "REVOKED");
        assert_eq!(res["version"], 2);
        assert_eq!(
            state.export_receipts["exp_rcpt-1"].state,
            DownloadReceiptState::Revoked
        );
        assert_eq!(state.export_receipts["exp_rcpt-1"].version, 2);
        assert_eq!(state.export_audits.len(), 1);
        assert_eq!(state.export_audits[0].event, "EXPORT_DOWNLOAD_REVOKED");

        // Second revoke fails closed.
        assert_eq!(
            revoke_download_receipt(&mut state, &owner, "exp_rcpt-1", 1_700_000_020),
            Err(PrivacyError::InvalidState)
        );
    }
}

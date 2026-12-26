//! CR-13.export.request.v1 + Scoped Redacted PKZIP Export Builder (DEV-22).
//! Pure-Rust stored PKZIP (method 0 Store, IEEE CRC-32) with zero new crate
//! dependencies. Enforces scope/authority/purpose/watermark/retention/redaction
//! boundaries before writing private export artifacts.
#![allow(dead_code)]

use super::{
    authority::{VerifiedPrivacyActor, authorize_export_action, resolve_scope},
    model::{
        CorrectionActionKind, ExportAuditRecord, ExportJob, ExportJobState,
        ExternalPrivacyControlState, GlobalProfileState, PrivacyError, PrivacyScope,
        PrivacyScopeInput, PrivacyState, RestoreBarrierStatus, SubmissionState,
    },
    register::{DataCategory, DataPurpose, DataRegister, EXPORT_ARTIFACT_TTL_SECS, RegisterUsage},
    store::{self, ExportArtifactStore},
};
use crate::authority::model::AuthorityState;
use serde::Serialize;
use serde_json::{Value, json};
use std::{collections::BTreeSet, path::Path};

const ZIP_LOCAL_FILE_HEADER_SIG: [u8; 4] = *b"PK\x03\x04";
const ZIP_CENTRAL_DIR_HEADER_SIG: [u8; 4] = *b"PK\x01\x02";
const ZIP_EOCD_SIG: [u8; 4] = *b"PK\x05\x06";
const ZIP_VERSION_20: u16 = 20;
const ZIP_FLAG_UTF8: u16 = 0x0800;
const ZIP_METHOD_STORE: u16 = 0;
const ZIP_DOS_TIME_ZERO: u16 = 0;
const ZIP_DOS_DATE_1980_01_01: u16 = 0x0021;

const FORBIDDEN_EXPORT_MARKERS: &[&str] = &[
    "DEV22_CREDENTIAL_SECRET",
    "DEV22_COOKIE_SECRET",
    "DEV22_TOKEN_SECRET",
    "internal_custody_note",
    "raw_secret_marker",
    "postgresql://",
    "postgres://",
    "-----BEGIN",
    "PRIVATE KEY",
    "Authorization:",
    "Cookie:",
];

fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

fn read_u16_le(buf: &[u8], offset: usize) -> Result<u16, PrivacyError> {
    let end = offset.checked_add(2).ok_or(PrivacyError::InvalidRequest)?;
    let slice = buf.get(offset..end).ok_or(PrivacyError::InvalidRequest)?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(buf: &[u8], offset: usize) -> Result<u32, PrivacyError> {
    let end = offset.checked_add(4).ok_or(PrivacyError::InvalidRequest)?;
    let slice = buf.get(offset..end).ok_or(PrivacyError::InvalidRequest)?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn validate_zip_entry_name(name: &str) -> Result<&[u8], PrivacyError> {
    let bytes = name.as_bytes();
    if bytes.is_empty()
        || bytes.len() > usize::from(u16::MAX)
        || name.starts_with('/')
        || name.ends_with('/')
        || name.contains('\\')
        || name.contains('\0')
        || name.split('/').any(|seg| seg.is_empty() || seg == "." || seg == "..")
    {
        return Err(PrivacyError::InvalidRequest);
    }
    Ok(bytes)
}

/// Builds a standards-compliant stored (method 0) PKZIP archive in pure Rust.
pub(crate) fn build_stored_zip(entries: &[(&str, &[u8])]) -> Result<Vec<u8>, PrivacyError> {
    let entry_count = u16::try_from(entries.len()).map_err(|_| PrivacyError::InvalidRequest)?;

    struct CentralEntry<'a> {
        name: &'a [u8],
        crc: u32,
        size: u32,
        local_offset: u32,
    }

    let mut seen_names: BTreeSet<&str> = BTreeSet::new();
    let mut central_entries: Vec<CentralEntry<'_>> = Vec::with_capacity(entries.len());
    let mut out: Vec<u8> = Vec::new();

    for &(name, data) in entries {
        let name_bytes = validate_zip_entry_name(name)?;
        if !seen_names.insert(name) {
            return Err(PrivacyError::InvalidRequest);
        }
        let name_len = u16::try_from(name_bytes.len()).map_err(|_| PrivacyError::InvalidRequest)?;
        let data_size = u32::try_from(data.len()).map_err(|_| PrivacyError::InvalidRequest)?;
        let local_offset = u32::try_from(out.len()).map_err(|_| PrivacyError::InvalidRequest)?;
        let crc = crc32_ieee(data);

        // Local file header (30 bytes + filename + stored payload)
        out.extend_from_slice(&ZIP_LOCAL_FILE_HEADER_SIG);
        out.extend_from_slice(&ZIP_VERSION_20.to_le_bytes());
        out.extend_from_slice(&ZIP_FLAG_UTF8.to_le_bytes());
        out.extend_from_slice(&ZIP_METHOD_STORE.to_le_bytes());
        out.extend_from_slice(&ZIP_DOS_TIME_ZERO.to_le_bytes());
        out.extend_from_slice(&ZIP_DOS_DATE_1980_01_01.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&data_size.to_le_bytes());
        out.extend_from_slice(&data_size.to_le_bytes());
        out.extend_from_slice(&name_len.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra field length
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(data);

        central_entries.push(CentralEntry {
            name: name_bytes,
            crc,
            size: data_size,
            local_offset,
        });
    }

    let cd_offset = u32::try_from(out.len()).map_err(|_| PrivacyError::InvalidRequest)?;

    for entry in &central_entries {
        let name_len =
            u16::try_from(entry.name.len()).map_err(|_| PrivacyError::InvalidRequest)?;

        // Central directory file header (46 bytes + filename)
        out.extend_from_slice(&ZIP_CENTRAL_DIR_HEADER_SIG);
        out.extend_from_slice(&ZIP_VERSION_20.to_le_bytes()); // version made by
        out.extend_from_slice(&ZIP_VERSION_20.to_le_bytes()); // version needed
        out.extend_from_slice(&ZIP_FLAG_UTF8.to_le_bytes());
        out.extend_from_slice(&ZIP_METHOD_STORE.to_le_bytes());
        out.extend_from_slice(&ZIP_DOS_TIME_ZERO.to_le_bytes());
        out.extend_from_slice(&ZIP_DOS_DATE_1980_01_01.to_le_bytes());
        out.extend_from_slice(&entry.crc.to_le_bytes());
        out.extend_from_slice(&entry.size.to_le_bytes());
        out.extend_from_slice(&entry.size.to_le_bytes());
        out.extend_from_slice(&name_len.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra field length
        out.extend_from_slice(&0u16.to_le_bytes()); // file comment length
        out.extend_from_slice(&0u16.to_le_bytes()); // disk number start
        out.extend_from_slice(&0u16.to_le_bytes()); // internal file attributes
        out.extend_from_slice(&0u32.to_le_bytes()); // external file attributes
        out.extend_from_slice(&entry.local_offset.to_le_bytes());
        out.extend_from_slice(entry.name);
    }

    let cd_size = u32::try_from(
        out.len()
            .checked_sub(cd_offset as usize)
            .ok_or(PrivacyError::InvalidRequest)?,
    )
    .map_err(|_| PrivacyError::InvalidRequest)?;

    // End of central directory record (22 bytes)
    out.extend_from_slice(&ZIP_EOCD_SIG);
    out.extend_from_slice(&0u16.to_le_bytes()); // disk number
    out.extend_from_slice(&0u16.to_le_bytes()); // disk with central dir
    out.extend_from_slice(&entry_count.to_le_bytes());
    out.extend_from_slice(&entry_count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // comment length

    Ok(out)
}

/// Extracts and CRC-32-verifies one stored (method 0) entry from a PKZIP buffer.
pub(crate) fn extract_stored_zip_entry(
    zip_bytes: &[u8],
    file_name: &str,
) -> Result<Vec<u8>, PrivacyError> {
    let target_name = validate_zip_entry_name(file_name)?;
    if zip_bytes.len() < 22 {
        return Err(PrivacyError::InvalidRequest);
    }

    let min_eocd_pos = zip_bytes
        .len()
        .saturating_sub(22usize.saturating_add(usize::from(u16::MAX)));
    let mut eocd_pos: Option<usize> = None;
    let mut probe = zip_bytes.len() - 22;
    loop {
        if zip_bytes.get(probe..probe + 4) == Some(&ZIP_EOCD_SIG) {
            let comment_len = usize::from(read_u16_le(zip_bytes, probe + 20)?);
            if probe.checked_add(22).and_then(|v| v.checked_add(comment_len))
                == Some(zip_bytes.len())
            {
                eocd_pos = Some(probe);
                break;
            }
        }
        if probe == min_eocd_pos {
            break;
        }
        probe -= 1;
    }

    let eocd_offset = eocd_pos.ok_or(PrivacyError::InvalidRequest)?;
    let disk_num = read_u16_le(zip_bytes, eocd_offset + 4)?;
    let cd_disk = read_u16_le(zip_bytes, eocd_offset + 6)?;
    if disk_num != 0 || cd_disk != 0 {
        return Err(PrivacyError::InvalidRequest);
    }

    let total_entries = usize::from(read_u16_le(zip_bytes, eocd_offset + 10)?);
    let cd_size = usize::try_from(read_u32_le(zip_bytes, eocd_offset + 12)?)
        .map_err(|_| PrivacyError::InvalidRequest)?;
    let cd_offset = usize::try_from(read_u32_le(zip_bytes, eocd_offset + 16)?)
        .map_err(|_| PrivacyError::InvalidRequest)?;
    let cd_end = cd_offset
        .checked_add(cd_size)
        .ok_or(PrivacyError::InvalidRequest)?;
    if cd_end > eocd_offset {
        return Err(PrivacyError::InvalidRequest);
    }

    let mut cursor = cd_offset;
    for _ in 0..total_entries {
        let header_end = cursor
            .checked_add(46)
            .ok_or(PrivacyError::InvalidRequest)?;
        if header_end > cd_end
            || zip_bytes.get(cursor..cursor + 4) != Some(&ZIP_CENTRAL_DIR_HEADER_SIG)
        {
            return Err(PrivacyError::InvalidRequest);
        }

        let cd_method = read_u16_le(zip_bytes, cursor + 10)?;
        let cd_crc = read_u32_le(zip_bytes, cursor + 16)?;
        let cd_comp_size = usize::try_from(read_u32_le(zip_bytes, cursor + 20)?)
            .map_err(|_| PrivacyError::InvalidRequest)?;
        let cd_uncomp_size = usize::try_from(read_u32_le(zip_bytes, cursor + 24)?)
            .map_err(|_| PrivacyError::InvalidRequest)?;
        let name_len = usize::from(read_u16_le(zip_bytes, cursor + 28)?);
        let extra_len = usize::from(read_u16_le(zip_bytes, cursor + 30)?);
        let comment_len = usize::from(read_u16_le(zip_bytes, cursor + 32)?);
        let local_offset = usize::try_from(read_u32_le(zip_bytes, cursor + 42)?)
            .map_err(|_| PrivacyError::InvalidRequest)?;

        let name_end = header_end
            .checked_add(name_len)
            .ok_or(PrivacyError::InvalidRequest)?;
        let next_cursor = name_end
            .checked_add(extra_len)
            .and_then(|v| v.checked_add(comment_len))
            .ok_or(PrivacyError::InvalidRequest)?;
        if next_cursor > cd_end {
            return Err(PrivacyError::InvalidRequest);
        }

        let entry_name = &zip_bytes[header_end..name_end];
        if entry_name == target_name {
            if cd_method != ZIP_METHOD_STORE || cd_comp_size != cd_uncomp_size {
                return Err(PrivacyError::InvalidRequest);
            }

            let lfh_end = local_offset
                .checked_add(30)
                .ok_or(PrivacyError::InvalidRequest)?;
            if lfh_end > cd_offset
                || zip_bytes.get(local_offset..local_offset + 4)
                    != Some(&ZIP_LOCAL_FILE_HEADER_SIG)
            {
                return Err(PrivacyError::InvalidRequest);
            }

            let lfh_method = read_u16_le(zip_bytes, local_offset + 8)?;
            let lfh_crc = read_u32_le(zip_bytes, local_offset + 14)?;
            let lfh_comp_size = usize::try_from(read_u32_le(zip_bytes, local_offset + 18)?)
                .map_err(|_| PrivacyError::InvalidRequest)?;
            let lfh_uncomp_size = usize::try_from(read_u32_le(zip_bytes, local_offset + 22)?)
                .map_err(|_| PrivacyError::InvalidRequest)?;
            let lfh_name_len = usize::from(read_u16_le(zip_bytes, local_offset + 26)?);
            let lfh_extra_len = usize::from(read_u16_le(zip_bytes, local_offset + 28)?);

            if lfh_method != ZIP_METHOD_STORE
                || lfh_crc != cd_crc
                || lfh_comp_size != cd_comp_size
                || lfh_uncomp_size != cd_uncomp_size
            {
                return Err(PrivacyError::InvalidRequest);
            }

            let lfh_name_end = lfh_end
                .checked_add(lfh_name_len)
                .ok_or(PrivacyError::InvalidRequest)?;
            let data_start = lfh_name_end
                .checked_add(lfh_extra_len)
                .ok_or(PrivacyError::InvalidRequest)?;
            let data_end = data_start
                .checked_add(cd_uncomp_size)
                .ok_or(PrivacyError::InvalidRequest)?;
            if data_end > cd_offset {
                return Err(PrivacyError::InvalidRequest);
            }

            if &zip_bytes[lfh_end..lfh_name_end] != target_name {
                return Err(PrivacyError::InvalidRequest);
            }

            let payload = &zip_bytes[data_start..data_end];
            if crc32_ieee(payload) != cd_crc {
                return Err(PrivacyError::InvalidRequest);
            }
            return Ok(payload.to_vec());
        }

        cursor = next_cursor;
    }

    Err(PrivacyError::NotFound)
}

fn export_category_and_purpose(scope: &PrivacyScope) -> (DataCategory, DataPurpose) {
    match scope {
        PrivacyScope::Tenant { .. } => {
            (DataCategory::AnswerSubmission, DataPurpose::SubmissionProcessing)
        }
        PrivacyScope::GlobalOwner { .. } => (DataCategory::Profile, DataPurpose::OptionalProfile),
    }
}

fn scan_export_redaction(
    manifest_bytes: &[u8],
    data_bytes: &[u8],
    dynamic_forbidden: &[&str],
) -> Result<(), PrivacyError> {
    if manifest_bytes.contains(&0) || data_bytes.contains(&0) {
        return Err(PrivacyError::RedactionViolation);
    }
    let manifest_str =
        std::str::from_utf8(manifest_bytes).map_err(|_| PrivacyError::RedactionViolation)?;
    let data_str =
        std::str::from_utf8(data_bytes).map_err(|_| PrivacyError::RedactionViolation)?;

    for marker in FORBIDDEN_EXPORT_MARKERS {
        if manifest_str.contains(marker) || data_str.contains(marker) {
            return Err(PrivacyError::RedactionViolation);
        }
    }
    for secret in dynamic_forbidden {
        if !secret.is_empty() && (manifest_str.contains(secret) || data_str.contains(secret)) {
            return Err(PrivacyError::RedactionViolation);
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn request_export(
    state: &mut PrivacyState,
    authority: &AuthorityState,
    ext: &ExternalPrivacyControlState,
    actor: &VerifiedPrivacyActor,
    scope_input: PrivacyScopeInput,
    from_ts: i64,
    to_ts: i64,
    expected_version: u64,
    idempotency_key: &str,
    is_op_or_jit_context: bool,
    now: i64,
) -> Result<Value, PrivacyError> {
    request_export_with_admission(
        state, authority, ext, actor, scope_input, from_ts, to_ts, expected_version,
        idempotency_key, is_op_or_jit_context, now, |_, _| Ok(()),
    )
}

// Only fresh, authorized requests consume capacity. The caller holds the
// aggregate lock across the read-only admission check and job insertion.
#[allow(clippy::too_many_arguments)]
pub(crate) fn request_export_with_admission(
    state: &mut PrivacyState,
    authority: &AuthorityState,
    ext: &ExternalPrivacyControlState,
    actor: &VerifiedPrivacyActor,
    scope_input: PrivacyScopeInput,
    from_ts: i64,
    to_ts: i64,
    expected_version: u64,
    idempotency_key: &str,
    is_op_or_jit_context: bool,
    now: i64,
    admit: impl FnOnce(&PrivacyState, &PrivacyScope) -> Result<(), PrivacyError>,
) -> Result<Value, PrivacyError> {
    store::validate_opaque_id(idempotency_key)?;
    if expected_version == 0 {
        return Err(PrivacyError::InvalidRequest);
    }
    if expected_version != 1 {
        return Err(PrivacyError::VersionConflict);
    }
    if from_ts > to_ts {
        return Err(PrivacyError::InvalidRequest);
    }

    let scope = resolve_scope(scope_input, actor)?;
    authorize_export_action(state, authority, ext, actor, &scope, is_op_or_jit_context, now)?;

    let (category, purpose) = export_category_and_purpose(&scope);
    DataRegister::check_usage(category, RegisterUsage::Export, scope.kind_str(), purpose)
        .map_err(|_| PrivacyError::PurposeDenied)?;
    // Defense-in-depth invariant: Credential category is never exportable.
    if DataRegister::check_usage(
        DataCategory::Credential,
        RegisterUsage::Export,
        scope.kind_str(),
        DataPurpose::AuthenticationCustody,
    )
    .is_ok()
    {
        return Err(PrivacyError::PurposeDenied);
    }

    #[derive(Serialize)]
    struct ExportRequestDigestInput<'a> {
        scope: &'a PrivacyScope,
        subject_id: &'a str,
        from_ts: i64,
        to_ts: i64,
        expected_version: u64,
        purpose: DataPurpose,
    }

    let canonical = serde_json_canonicalizer::to_vec(&ExportRequestDigestInput {
        scope: &scope,
        subject_id: &actor.subject_id,
        from_ts,
        to_ts,
        expected_version,
        purpose,
    })
    .map_err(|_| PrivacyError::InvalidRequest)?;
    let request_digest = store::sha256_hex(&canonical);
    let idem_scope_tag = format!(
        "CR-13.export.request.v1:{}:{}",
        scope.scope_key(),
        actor.subject_id
    );

    if let Some(cached_json) =
        store::check_idempotency(state, &idem_scope_tag, idempotency_key, &request_digest)?
    {
        return serde_json::from_str(&cached_json).map_err(|_| PrivacyError::StorageUnavailable);
    }

    admit(state, &scope)?;
    let export_id = store::fresh_id("exp")?;
    let operation_id = store::fresh_id("op")?;
    let audit_id = store::fresh_id("exp_audit")?;
    let _seq = store::next_seq(state);
    let privacy_epoch = store::scope_epoch(state, &scope);

    let job = ExportJob {
        id: export_id.clone(),
        version: 1,
        scope: scope.clone(),
        subject_id: actor.subject_id.clone(),
        from_ts,
        to_ts,
        purpose,
        state: ExportJobState::Queued,
        artifact_rel_path: None,
        artifact_sha256: None,
        expires_at: None,
        failure_code: None,
        privacy_epoch_at_build: privacy_epoch,
        created_at: now,
        updated_at: now,
        idempotency_key: idempotency_key.to_owned(),
        request_digest: request_digest.clone(),
    };
    state.export_jobs.insert(export_id.clone(), job);

    state.export_audits.push(ExportAuditRecord {
        id: audit_id,
        event: "EXPORT_REQUESTED".to_owned(),
        scope,
        actor_subject_id: actor.subject_id.clone(),
        export_job_id: export_id.clone(),
        receipt_id: None,
        purpose,
        recorded_at: now,
    });

    let result = json!({
        "export_id": export_id,
        "state": "QUEUED",
        "operation_id": operation_id,
        "version": 1u64,
    });
    let result_json =
        serde_json::to_string(&result).map_err(|_| PrivacyError::StorageUnavailable)?;
    store::record_idempotency(
        state,
        &idem_scope_tag,
        idempotency_key,
        &request_digest,
        &result_json,
    );

    Ok(result)
}

pub(crate) fn materialize_export_job(
    state: &mut PrivacyState,
    authority: &AuthorityState,
    ext: &ExternalPrivacyControlState,
    storage_root: &Path,
    export_id: &str,
    now: i64,
) -> Result<Value, PrivacyError> {
    materialize_with_onboarding(state, authority, ext, storage_root, export_id, now, None)
}

// The profile caller supplies the onboarding snapshot from the same locked UOW.
// No onboarding answer is copied into the privacy ledger.
pub(crate) fn materialize_with_onboarding(
    state: &mut PrivacyState,
    authority: &AuthorityState,
    ext: &ExternalPrivacyControlState,
    storage_root: &Path,
    export_id: &str,
    now: i64,
    onboarding: Option<&crate::core_ops::onboarding::model::OnboardingState>,
) -> Result<Value, PrivacyError> {
    store::validate_opaque_id(export_id)?;

    if state.restore_barrier.status != RestoreBarrierStatus::Normal {
        return Err(PrivacyError::RestoreLocked);
    }
    if ext.current_restore_generation != state.restore_barrier.restore_generation {
        return Err(PrivacyError::StaleGeneration);
    }

    let job = state
        .export_jobs
        .get(export_id)
        .cloned()
        .ok_or(PrivacyError::NotFound)?;
    if job.state != ExportJobState::Queued {
        return Err(PrivacyError::InvalidState);
    }

    let scope_id = job
        .scope
        .tenant_id()
        .or_else(|| job.scope.global_owner_id())
        .ok_or(PrivacyError::InvalidState)?;
    let privacy_epoch_i64 = i64::try_from(job.privacy_epoch_at_build).unwrap_or(i64::MAX);
    let worker_actor = VerifiedPrivacyActor::from_subject_session(
        &job.subject_id,
        "export-materializer",
        1,
        1,
        privacy_epoch_i64,
        job.scope.kind_str(),
        scope_id,
    );
    authorize_export_action(state, authority, ext, &worker_actor, &job.scope, false, now)?;

    let (category, expected_purpose) = export_category_and_purpose(&job.scope);
    if job.purpose != expected_purpose {
        return Err(PrivacyError::PurposeDenied);
    }
    DataRegister::check_usage(
        category,
        RegisterUsage::Export,
        job.scope.kind_str(),
        job.purpose,
    )
    .map_err(|_| PrivacyError::PurposeDenied)?;

    let mut deleted_target_ids: BTreeSet<String> = BTreeSet::new();
    let mut purged_subjects: BTreeSet<String> = BTreeSet::new();
    for wm in state.watermarks.values().chain(ext.watermarks.iter()) {
        if wm.scope != job.scope {
            continue;
        }
        match wm.action {
            CorrectionActionKind::Delete | CorrectionActionKind::GlobalProfileDelete => {
                deleted_target_ids.insert(wm.target_id.clone());
            }
            CorrectionActionKind::TenantPurge => {
                deleted_target_ids.insert(wm.target_id.clone());
                purged_subjects.insert(wm.target_id.clone());
                if let Some((_t, subj)) = wm.target_id.split_once('|') {
                    purged_subjects.insert(subj.to_owned());
                }
            }
            CorrectionActionKind::Correct => {}
        }
    }

    let tombstoned_hashes: BTreeSet<&str> = state
        .tombstones
        .values()
        .chain(ext.tombstones.iter())
        .filter(|t| t.scope == job.scope)
        .map(|t| t.target_id_hash.as_str())
        .collect();

    let mut data_records: Vec<Value> = Vec::new();
    match &job.scope {
        // D2 ONB-SELF-DATA only. Never turn a profile export into ONB-RESPONSES.
        PrivacyScope::Tenant { tenant_id } if onboarding.is_some() => {
            use crate::core_ops::onboarding::{model as ob, privacy_bridge};
            let source = onboarding.ok_or(PrivacyError::InvalidState)?;
            let owner = &job.subject_id;
            let purged = state.tenant_purged_subjects.contains(&format!("{tenant_id}|{owner}"))
                || purged_subjects.contains(owner);
            for (id, sub) in &source.submissions {
                if purged || sub.tenant_id != *tenant_id || sub.subject_id != *owner
                    || sub.submission_id != *id || sub.state != ob::SubmissionState::Submitted
                    || !sub.accepted_rules || sub.version == 0
                    || !sub.submitted_at_secs.is_some_and(|at| {
                        sub.created_at_secs <= at && at <= sub.last_activity_at_secs
                    })
                    || sub.last_activity_at_secs > now
                    || sub.created_at_secs < job.from_ts || sub.created_at_secs > job.to_ts
                    || privacy_bridge::is_submission_hidden_by_privacy(source, state, id)
                    || deleted_target_ids.contains(id)
                    || tombstoned_hashes.contains(store::sha256_hex(id.as_bytes()).as_str())
                    || DataRegister::is_retention_expired(category, sub.created_at_secs, now, ext.restore_horizon_ts)
                {
                    continue;
                }
                let Some(answer) = &sub.answer else { continue };
                if !source.communities.get(&sub.community_id).is_some_and(|c| {
                    c.tenant_id == *tenant_id && c.community_id == sub.community_id
                }) || !source.get_form_version(&sub.form_id, sub.form_version).is_some_and(|f| {
                    f.tenant_id == *tenant_id && f.community_id == sub.community_id
                        && f.form_id == sub.form_id && f.version == sub.form_version
                        && f.state != ob::FormVersionState::Draft
                        && f.choices.iter().any(|c| c.choice_id == answer.choice_id)
                }) {
                    continue;
                }
                // A correction mirror is a privacy fence, never a second answer.
                let mirror = state.submissions.get(id);
                let revision = mirror.map_or(0, |m| m.version);
                if mirror.is_some_and(|m| {
                    m.id != *id || m.tenant_id != *tenant_id || m.owner_subject_id != *owner
                        || m.choice_id != answer.choice_id
                        || DataRegister::is_retention_expired(category, m.retention_anchor_at, now, ext.restore_horizon_ts)
                }) || state.watermarks.values().chain(ext.watermarks.iter()).any(|w| {
                    w.scope == job.scope && w.target_id == *id && w.action == CorrectionActionKind::Correct
                        && w.target_revision > revision
                }) {
                    continue;
                }
                data_records.push(json!({
                    "record_kind": "ANSWER_SUBMISSION", "submission_id": id,
                    "tenant_id": tenant_id, "owner_subject_id": owner, "version": sub.version,
                    "choice_id": answer.choice_id, "answer_text": null,
                    "state": mirror.map_or(SubmissionState::Current, |m| m.state),
                    "created_at": store::format_rfc3339_utc(sub.created_at_secs),
                    "updated_at": store::format_rfc3339_utc(sub.last_activity_at_secs),
                }));
            }
        }
        PrivacyScope::Tenant { tenant_id } => {
            for sub in state.submissions.values() {
                if sub.tenant_id != *tenant_id {
                    continue;
                }
                if !matches!(sub.state, SubmissionState::Current | SubmissionState::Corrected) {
                    continue;
                }
                if deleted_target_ids.contains(&sub.id) {
                    continue;
                }
                let purge_key = format!("{tenant_id}|{}", sub.owner_subject_id);
                if state.tenant_purged_subjects.contains(&purge_key)
                    || purged_subjects.contains(&sub.owner_subject_id)
                {
                    continue;
                }
                let id_hash = store::sha256_hex(sub.id.as_bytes());
                if tombstoned_hashes.contains(id_hash.as_str()) {
                    continue;
                }
                if sub.created_at < job.from_ts || sub.created_at > job.to_ts {
                    continue;
                }
                if DataRegister::is_retention_expired(
                    DataCategory::AnswerSubmission,
                    sub.retention_anchor_at,
                    now,
                    ext.restore_horizon_ts,
                ) {
                    continue;
                }

                data_records.push(json!({
                    "record_kind": "ANSWER_SUBMISSION",
                    "submission_id": sub.id,
                    "tenant_id": sub.tenant_id,
                    "owner_subject_id": sub.owner_subject_id,
                    "version": sub.version,
                    "choice_id": sub.choice_id,
                    "answer_text": sub.answer_text,
                    "state": sub.state,
                    "created_at": store::format_rfc3339_utc(sub.created_at),
                    "updated_at": store::format_rfc3339_utc(sub.updated_at),
                }));
            }
        }
        PrivacyScope::GlobalOwner { owner_subject_id } => {
            for profile in state.global_profiles.values() {
                if profile.owner_subject_id != *owner_subject_id {
                    continue;
                }
                if !matches!(
                    profile.state,
                    GlobalProfileState::Private | GlobalProfileState::Published
                ) {
                    continue;
                }
                if deleted_target_ids.contains(&profile.profile_id)
                    || deleted_target_ids.contains(&profile.owner_subject_id)
                {
                    continue;
                }
                let id_hash = store::sha256_hex(profile.profile_id.as_bytes());
                if tombstoned_hashes.contains(id_hash.as_str()) {
                    continue;
                }
                if profile.created_at < job.from_ts || profile.created_at > job.to_ts {
                    continue;
                }

                data_records.push(json!({
                    "record_kind": "GLOBAL_PROFILE",
                    "profile_id": profile.profile_id,
                    "owner_subject_id": profile.owner_subject_id,
                    "version": profile.version,
                    "display_name": profile.display_name,
                    "bio": profile.bio,
                    "context_ids": profile.context_ids,
                    "state": profile.state,
                    "created_at": store::format_rfc3339_utc(profile.created_at),
                    "updated_at": store::format_rfc3339_utc(profile.updated_at),
                }));
            }
        }
    }

    let data_payload = json!({
        "schema": "GENEZIS_PRIVACY_EXPORT_DATA_V1",
        "export_id": job.id,
        "scope": job.scope,
        "purpose": job.purpose,
        "from": store::format_rfc3339_utc(job.from_ts),
        "to": store::format_rfc3339_utc(job.to_ts),
        "record_count": data_records.len(),
        "records": data_records,
    });
    let data_bytes = serde_json::to_vec_pretty(&data_payload)
        .map_err(|_| PrivacyError::StorageUnavailable)?;
    let data_sha256 = store::sha256_hex(&data_bytes);

    let current_privacy_epoch = store::scope_epoch(state, &job.scope);
    let manifest_payload = json!({
        "schema": "GENEZIS_PRIVACY_EXPORT_MANIFEST_V1",
        "export_id": job.id,
        "scope": job.scope,
        "scope_kind": job.scope.kind_str(),
        "purpose": job.purpose,
        "category": category,
        "from": store::format_rfc3339_utc(job.from_ts),
        "to": store::format_rfc3339_utc(job.to_ts),
        "generated_at": store::format_rfc3339_utc(now),
        "privacy_epoch": current_privacy_epoch,
        "record_count": data_records.len(),
        "files": [
            {
                "name": "data.json",
                "sha256": data_sha256,
                "size_bytes": data_bytes.len(),
            }
        ],
    });
    let manifest_bytes = serde_json::to_vec_pretty(&manifest_payload)
        .map_err(|_| PrivacyError::StorageUnavailable)?;

    let mut dynamic_forbidden: Vec<&str> = Vec::new();
    for cred in state.credentials.values() {
        if cred.raw_secret_marker.len() >= 4 {
            dynamic_forbidden.push(cred.raw_secret_marker.as_str());
        }
    }
    for sub in state.submissions.values() {
        if let Some(note) = &sub.internal_custody_note {
            if note.len() >= 6 {
                dynamic_forbidden.push(note.as_str());
            }
        }
    }
    scan_export_redaction(&manifest_bytes, &data_bytes, &dynamic_forbidden)?;

    let zip_bytes = build_stored_zip(&[
        ("manifest.json", &manifest_bytes),
        ("data.json", &data_bytes),
    ])?;
    let (rel_path, artifact_sha256) =
        ExportArtifactStore::write_artifact(storage_root, &job.id, &zip_bytes)?;

    let expires_at = now
        .checked_add(EXPORT_ARTIFACT_TTL_SECS)
        .ok_or(PrivacyError::InvalidRequest)?;
    let next_version = job
        .version
        .checked_add(1)
        .ok_or(PrivacyError::InvalidState)?;
    let audit_id = store::fresh_id("exp_audit")?;

    let stored = state
        .export_jobs
        .get_mut(&job.id)
        .ok_or(PrivacyError::NotFound)?;
    stored.state = ExportJobState::Ready;
    stored.version = next_version;
    stored.artifact_rel_path = Some(rel_path);
    stored.artifact_sha256 = Some(artifact_sha256.clone());
    stored.expires_at = Some(expires_at);
    stored.failure_code = None;
    stored.privacy_epoch_at_build = current_privacy_epoch;
    stored.updated_at = now;

    state.export_audits.push(ExportAuditRecord {
        id: audit_id,
        event: "EXPORT_READY".to_owned(),
        scope: job.scope,
        actor_subject_id: job.subject_id,
        export_job_id: job.id.clone(),
        receipt_id: None,
        purpose: job.purpose,
        recorded_at: now,
    });

    Ok(json!({
        "export_id": job.id,
        "state": "READY",
        "version": next_version,
        "artifact_expires_at": store::format_rfc3339_utc(expires_at),
        "artifact_sha256": artifact_sha256,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_ieee_matches_standard_check_value() {
        assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32_ieee(b""), 0x0000_0000);
    }

    #[test]
    fn stored_zip_roundtrip_and_corruption_detection() {
        let manifest = br#"{"schema":"GENEZIS_PRIVACY_EXPORT_MANIFEST_V1"}"#;
        let data = br#"{"records":[{"submission_id":"sub-1"}]}"#;
        let zip = build_stored_zip(&[("manifest.json", manifest), ("data.json", data)]).unwrap();

        assert!(zip.starts_with(b"PK\x03\x04"));
        assert_eq!(
            extract_stored_zip_entry(&zip, "manifest.json").unwrap(),
            manifest
        );
        assert_eq!(extract_stored_zip_entry(&zip, "data.json").unwrap(), data);
        assert_eq!(
            extract_stored_zip_entry(&zip, "missing.json"),
            Err(PrivacyError::NotFound)
        );
        assert_eq!(
            build_stored_zip(&[("../escape.json", b"x")]),
            Err(PrivacyError::InvalidRequest)
        );
        assert_eq!(
            build_stored_zip(&[("dup.json", b"a"), ("dup.json", b"b")]),
            Err(PrivacyError::InvalidRequest)
        );

        let mut corrupted = zip.clone();
        let data_pos = corrupted
            .windows(data.len())
            .position(|w| w == data)
            .expect("stored payload present");
        corrupted[data_pos] ^= 0xFF;
        assert_eq!(
            extract_stored_zip_entry(&corrupted, "data.json"),
            Err(PrivacyError::InvalidRequest)
        );
    }

    #[test]
    fn redaction_scanner_blocks_secrets_and_allows_clean_json() {
        let clean_manifest = br#"{"schema":"GENEZIS_PRIVACY_EXPORT_MANIFEST_V1"}"#;
        let clean_data = br#"{"records":[{"choice_id":"yes"}]}"#;
        assert!(scan_export_redaction(clean_manifest, clean_data, &["CUSTOM_SECRET_999"]).is_ok());

        let leaked_static = br#"{"note":"DEV22_CREDENTIAL_SECRET_ABC"}"#;
        assert_eq!(
            scan_export_redaction(clean_manifest, leaked_static, &[]),
            Err(PrivacyError::RedactionViolation)
        );

        let leaked_dynamic = br#"{"note":"CUSTOM_SECRET_999"}"#;
        assert_eq!(
            scan_export_redaction(clean_manifest, leaked_dynamic, &["CUSTOM_SECRET_999"]),
            Err(PrivacyError::RedactionViolation)
        );
    }
}

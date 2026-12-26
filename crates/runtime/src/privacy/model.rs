//! Canonical durable data model for DEV-22 Privacy, Export & Recovery Barriers.
//! Persisted inside `MfaState.privacy`; records alone never grant authority.
#![allow(dead_code)]

use super::register::{CANONICAL_LANES, ConsumerLane, DataCategory, DataPurpose};
use crate::mfa::shared::MfaError;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

pub(crate) const MAX_PRIVACY_ID_LEN: usize = 128;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PrivacyError {
    InvalidRequest,
    Unauthenticated,
    Forbidden,
    WrongRealm,
    NotFound,
    VersionConflict,
    IdempotencyConflict,
    InvalidState,
    Expired,
    QuorumIncomplete,
    StaleGeneration,
    RestoreLocked,
    ControlUnavailable,
    RetentionActive,
    PurposeDenied,
    RedactionViolation,
    ExportQuotaExceeded,
    ReceiptLimitExceeded,
    StorageUnavailable,
}

impl PrivacyError {
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::InvalidRequest => "INVALID_REQUEST",
            Self::Unauthenticated => "UNAUTHENTICATED",
            Self::Forbidden => "FORBIDDEN",
            Self::WrongRealm => "WRONG_REALM",
            Self::NotFound => "NOT_FOUND",
            Self::VersionConflict => "VERSION_CONFLICT",
            Self::IdempotencyConflict => "IDEMPOTENCY_CONFLICT",
            Self::InvalidState => "INVALID_STATE",
            Self::Expired => "EXPIRED",
            Self::QuorumIncomplete => "QUORUM_INCOMPLETE",
            Self::StaleGeneration => "STALE_GENERATION",
            Self::RestoreLocked => "RESTORE_LOCKED",
            Self::ControlUnavailable => "CONTROL_UNAVAILABLE",
            Self::RetentionActive => "RETENTION_ACTIVE",
            Self::PurposeDenied => "PURPOSE_DENIED",
            Self::RedactionViolation => "REDACTION_VIOLATION",
            Self::ExportQuotaExceeded => "QUOTA_EXCEEDED",
            Self::ReceiptLimitExceeded => "RECEIPT_LIMIT_EXCEEDED",
            Self::StorageUnavailable => "STORAGE_UNAVAILABLE",
        }
    }

    pub(crate) fn into_mfa(self) -> MfaError {
        match self {
            Self::InvalidRequest => MfaError::InvalidInput,
            Self::Unauthenticated
            | Self::Forbidden
            | Self::WrongRealm
            | Self::ExportQuotaExceeded
            | Self::PurposeDenied
            | Self::RedactionViolation => MfaError::Denied,
            Self::NotFound => MfaError::NotFound,
            Self::VersionConflict
            | Self::IdempotencyConflict
            | Self::InvalidState
            | Self::QuorumIncomplete
            | Self::StaleGeneration
            | Self::RetentionActive
            | Self::ReceiptLimitExceeded => MfaError::Conflict,
            Self::Expired => MfaError::Expired,
            Self::RestoreLocked | Self::ControlUnavailable => MfaError::AuthorityUnavailable,
            Self::StorageUnavailable => MfaError::StorageUnavailable,
        }
    }
}

impl fmt::Display for PrivacyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PRIVACY:{}", self.code())
    }
}

impl std::error::Error for PrivacyError {}

/// Public wire scope selector: GLOBAL_OWNER{} carries NO client UID!
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE", deny_unknown_fields)]
pub(crate) enum PrivacyScopeInput {
    Tenant { tenant_id: String },
    GlobalOwner {},
}

/// Server-resolved authoritative scope stored internally.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE", deny_unknown_fields)]
pub(crate) enum PrivacyScope {
    Tenant { tenant_id: String },
    GlobalOwner { owner_subject_id: String },
}

impl PrivacyScope {
    pub(crate) fn kind_str(&self) -> &'static str {
        match self {
            Self::Tenant { .. } => "TENANT",
            Self::GlobalOwner { .. } => "GLOBAL_OWNER",
        }
    }

    pub(crate) fn tenant_id(&self) -> Option<&str> {
        match self {
            Self::Tenant { tenant_id } => Some(tenant_id.as_str()),
            Self::GlobalOwner { .. } => None,
        }
    }

    pub(crate) fn global_owner_id(&self) -> Option<&str> {
        match self {
            Self::Tenant { .. } => None,
            Self::GlobalOwner { owner_subject_id } => Some(owner_subject_id.as_str()),
        }
    }

    pub(crate) fn scope_key(&self) -> String {
        match self {
            Self::Tenant { tenant_id } => format!("TENANT:{tenant_id}"),
            Self::GlobalOwner { owner_subject_id } => format!("GLOBAL_OWNER:{owner_subject_id}"),
        }
    }

    pub(crate) fn wire_label(&self) -> String {
        match self {
            Self::Tenant { tenant_id } => format!("TENANT{{{tenant_id}}}"),
            Self::GlobalOwner { owner_subject_id } => {
                format!("GLOBAL_OWNER{{{owner_subject_id}}}")
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum SubmissionState {
    Current,
    Corrected,
    DeletionPending,
    Deleted,
}

#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SyntheticSubmission {
    pub(crate) id: String,
    pub(crate) tenant_id: String,
    pub(crate) owner_subject_id: String,
    pub(crate) version: u64,
    pub(crate) choice_id: String,
    pub(crate) answer_text: Option<String>,
    pub(crate) state: SubmissionState,
    pub(crate) created_at: i64,
    pub(crate) updated_at: i64,
    pub(crate) retention_anchor_at: i64,
    pub(crate) internal_custody_note: Option<String>,
}

impl fmt::Debug for SyntheticSubmission {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SyntheticSubmission")
            .field("id", &self.id)
            .field("tenant_id", &self.tenant_id)
            .field("owner_subject_id", &self.owner_subject_id)
            .field("version", &self.version)
            .field("choice_id", &self.choice_id)
            .field("answer_text", &self.answer_text.as_ref().map(|_| "[REDACTED]"))
            .field("state", &self.state)
            .field("created_at", &self.created_at)
            .field("updated_at", &self.updated_at)
            .field("retention_anchor_at", &self.retention_anchor_at)
            .field(
                "internal_custody_note",
                &self.internal_custody_note.as_ref().map(|_| "[REDACTED]"),
            )
            .finish()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum GlobalProfileState {
    Private,
    Published,
    DeletionPending,
    Deleted,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SyntheticGlobalProfile {
    pub(crate) profile_id: String,
    pub(crate) owner_subject_id: String,
    pub(crate) version: u64,
    pub(crate) display_name: Option<String>,
    pub(crate) bio: Option<String>,
    pub(crate) context_ids: Vec<String>,
    pub(crate) state: GlobalProfileState,
    pub(crate) privacy_epoch: u64,
    pub(crate) created_at: i64,
    pub(crate) updated_at: i64,
}

#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SyntheticCredentialRecord {
    pub(crate) id: String,
    pub(crate) subject_id: String,
    pub(crate) tenant_id: Option<String>,
    pub(crate) category: DataCategory,
    pub(crate) raw_secret_marker: String,
    pub(crate) revoked: bool,
    pub(crate) created_at: i64,
}

impl fmt::Debug for SyntheticCredentialRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SyntheticCredentialRecord")
            .field("id", &self.id)
            .field("subject_id", &self.subject_id)
            .field("tenant_id", &self.tenant_id)
            .field("category", &self.category)
            .field("raw_secret_marker", &"[REDACTED]")
            .field("revoked", &self.revoked)
            .field("created_at", &self.created_at)
            .finish()
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SyntheticSecurityAuditRecord {
    pub(crate) id: String,
    pub(crate) tenant_id: Option<String>,
    pub(crate) subject_id: String,
    pub(crate) action: String,
    pub(crate) created_at: i64,
    pub(crate) retention_until: i64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum CorrectionActionKind {
    Correct,
    Delete,
    TenantPurge,
    GlobalProfileDelete,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum CorrectionJobStatus {
    Accepted,
    Applying,
    Confirmed,
    Failed,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CorrectionJob {
    pub(crate) correction_id: String,
    pub(crate) version: u64,
    pub(crate) scope: PrivacyScope,
    pub(crate) owner_subject_id: String,
    pub(crate) target_kind: String,
    pub(crate) target_id: String,
    pub(crate) action: CorrectionActionKind,
    pub(crate) reason_code: Option<String>,
    pub(crate) watermark_id: String,
    pub(crate) status: CorrectionJobStatus,
    pub(crate) source_applied: u64,
    pub(crate) projections_applied: u64,
    pub(crate) jobs_applied: u64,
    pub(crate) cache_applied: u64,
    pub(crate) restore_applied: u64,
    pub(crate) remaining_consumers: Vec<ConsumerLane>,
    pub(crate) created_at: i64,
    pub(crate) updated_at: i64,
    pub(crate) idempotency_key: String,
    pub(crate) request_digest: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum WatermarkState {
    Pending,
    Confirmed,
    Failed,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ConsumerMember {
    pub(crate) lane: ConsumerLane,
    pub(crate) store_id: String,
    pub(crate) store_generation: u64,
    pub(crate) projection_kind: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PrivacyWatermark {
    pub(crate) id: String,
    pub(crate) version: u64,
    pub(crate) scope: PrivacyScope,
    pub(crate) target_kind: String,
    pub(crate) target_id: String,
    pub(crate) action: CorrectionActionKind,
    pub(crate) target_revision: u64,
    pub(crate) effective_at: i64,
    pub(crate) state: WatermarkState,
    pub(crate) sealed: bool,
    pub(crate) required_consumers: Vec<ConsumerMember>,
    pub(crate) manifest_digest: String,
    pub(crate) created_at: i64,
    pub(crate) updated_at: i64,
    pub(crate) retention_until: i64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PrivacyStoreAck {
    pub(crate) id: String,
    pub(crate) version: u64,
    pub(crate) watermark_id: String,
    pub(crate) scope: PrivacyScope,
    pub(crate) target_kind: String,
    pub(crate) target_id: String,
    pub(crate) lane: ConsumerLane,
    pub(crate) store_id: String,
    pub(crate) store_generation: u64,
    pub(crate) projection_kind: Option<String>,
    pub(crate) watermark_revision: u64,
    pub(crate) target_revision: u64,
    pub(crate) applied_revision: u64,
    pub(crate) manifest_digest: String,
    pub(crate) execution_digest: String,
    pub(crate) acknowledged_at: i64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TombstoneMarker {
    pub(crate) id: String,
    pub(crate) scope: PrivacyScope,
    pub(crate) category: DataCategory,
    pub(crate) target_id_hash: String,
    pub(crate) watermark_id: String,
    pub(crate) erased_at: i64,
    pub(crate) retention_until: i64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum ExportJobState {
    Queued,
    Ready,
    Expired,
    Failed,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ExportJob {
    pub(crate) id: String,
    pub(crate) version: u64,
    pub(crate) scope: PrivacyScope,
    pub(crate) subject_id: String,
    pub(crate) from_ts: i64,
    pub(crate) to_ts: i64,
    pub(crate) purpose: DataPurpose,
    pub(crate) state: ExportJobState,
    pub(crate) artifact_rel_path: Option<String>,
    pub(crate) artifact_sha256: Option<String>,
    pub(crate) expires_at: Option<i64>,
    pub(crate) failure_code: Option<String>,
    pub(crate) privacy_epoch_at_build: u64,
    pub(crate) created_at: i64,
    pub(crate) updated_at: i64,
    pub(crate) idempotency_key: String,
    pub(crate) request_digest: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum DownloadReceiptState {
    Issued,
    Redeemed,
    Expired,
    Revoked,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ExportDownloadReceipt {
    pub(crate) id: String,
    pub(crate) version: u64,
    pub(crate) scope: PrivacyScope,
    pub(crate) subject_id: String,
    pub(crate) session_id: String,
    pub(crate) session_epoch: i64,
    pub(crate) identity_epoch: i64,
    pub(crate) privacy_epoch: u64,
    pub(crate) export_job_id: String,
    pub(crate) export_job_version: u64,
    pub(crate) artifact_sha256: String,
    pub(crate) expires_at: i64,
    pub(crate) state: DownloadReceiptState,
    pub(crate) redeemed_at: Option<i64>,
    pub(crate) created_at: i64,
    pub(crate) updated_at: i64,
    pub(crate) idempotency_key: String,
    pub(crate) request_digest: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ExportAuditRecord {
    pub(crate) id: String,
    pub(crate) event: String,
    pub(crate) scope: PrivacyScope,
    pub(crate) actor_subject_id: String,
    pub(crate) export_job_id: String,
    pub(crate) receipt_id: Option<String>,
    pub(crate) purpose: DataPurpose,
    pub(crate) recorded_at: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ProjectionStoreState {
    pub(crate) generation: u64,
    pub(crate) submissions: BTreeMap<String, String>,
    pub(crate) stale_cache_bypassed: BTreeSet<String>,
    pub(crate) invalidated_ids: BTreeSet<String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct CacheStoreState {
    pub(crate) generation: u64,
    pub(crate) entries: BTreeMap<String, String>,
    pub(crate) evicted_ids: BTreeSet<String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct JobsQueueState {
    pub(crate) generation: u64,
    pub(crate) pending_job_ids: BTreeSet<String>,
    pub(crate) cancelled_job_ids: BTreeSet<String>,
    pub(crate) completed_job_ids: BTreeSet<String>,
    pub(crate) unknown_effect_ids: BTreeSet<String>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum RestoreBarrierStatus {
    #[default]
    Normal,
    RestoreLocked,
    ReopenPending,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RestoreTargetRequirement {
    pub(crate) scope: PrivacyScope,
    pub(crate) target_kind: String,
    pub(crate) target_id: String,
    pub(crate) action: CorrectionActionKind,
    pub(crate) required_target_revision: u64,
    pub(crate) required_restore_generation: u64,
    pub(crate) required_watermark_id: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct RestoreBarrierState {
    pub(crate) status: RestoreBarrierStatus,
    pub(crate) restore_generation: u64,
    pub(crate) fence_token: u64,
    pub(crate) active_snapshot_id: Option<String>,
    pub(crate) applied_watermark_ids: BTreeSet<String>,
    #[serde(default)]
    pub(crate) required_restore_targets: Vec<RestoreTargetRequirement>,
    pub(crate) ready_acknowledged: bool,
    pub(crate) last_transition_at: Option<i64>,
}

impl Default for RestoreBarrierState {
    fn default() -> Self {
        Self {
            status: RestoreBarrierStatus::Normal,
            restore_generation: 1,
            fence_token: 0,
            active_snapshot_id: None,
            applied_watermark_ids: BTreeSet::new(),
            required_restore_targets: Vec::new(),
            ready_acknowledged: true,
            last_transition_at: None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct StoreRegistry {
    pub(crate) revision: u64,
    pub(crate) generations: BTreeMap<ConsumerLane, u64>,
    pub(crate) store_ids: BTreeMap<ConsumerLane, String>,
}

impl Default for StoreRegistry {
    fn default() -> Self {
        let mut generations = BTreeMap::new();
        for lane in CANONICAL_LANES {
            generations.insert(lane, 1);
        }

        let mut store_ids = BTreeMap::new();
        store_ids.insert(ConsumerLane::Source, "source-primary-1".to_owned());
        store_ids.insert(ConsumerLane::Projection, "projection-view-1".to_owned());
        store_ids.insert(ConsumerLane::Jobs, "jobs-queue-1".to_owned());
        store_ids.insert(ConsumerLane::Cache, "cache-edge-1".to_owned());
        store_ids.insert(ConsumerLane::Restore, "restore-vault-1".to_owned());

        Self {
            revision: 1,
            generations,
            store_ids,
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct PrivacyState {
    pub(crate) next_seq: u64,
    pub(crate) store_registry: StoreRegistry,
    pub(crate) restore_barrier: RestoreBarrierState,
    pub(crate) tenant_purged_subjects: BTreeSet<String>,
    pub(crate) privacy_epochs_by_scope: BTreeMap<String, u64>,
    pub(crate) submissions: BTreeMap<String, SyntheticSubmission>,
    pub(crate) global_profiles: BTreeMap<String, SyntheticGlobalProfile>,
    pub(crate) credentials: BTreeMap<String, SyntheticCredentialRecord>,
    pub(crate) security_audits: Vec<SyntheticSecurityAuditRecord>,
    pub(crate) correction_jobs: BTreeMap<String, CorrectionJob>,
    pub(crate) watermarks: BTreeMap<String, PrivacyWatermark>,
    pub(crate) acks: Vec<PrivacyStoreAck>,
    pub(crate) tombstones: BTreeMap<String, TombstoneMarker>,
    pub(crate) export_jobs: BTreeMap<String, ExportJob>,
    pub(crate) export_receipts: BTreeMap<String, ExportDownloadReceipt>,
    pub(crate) export_audits: Vec<ExportAuditRecord>,
    pub(crate) projections: ProjectionStoreState,
    pub(crate) cache: CacheStoreState,
    pub(crate) jobs: JobsQueueState,
    pub(crate) idempotency_cache: BTreeMap<String, (String, String)>,
}

/// Independent external control journal that is NOT rolled back when PG snapshot restores.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ExternalPrivacyControlState {
    pub(crate) control_epoch: u64,
    pub(crate) current_restore_generation: u64,
    pub(crate) fence_token: u64,
    pub(crate) restore_horizon_ts: Option<i64>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) snapshot_sha256: BTreeMap<String, String>,
    pub(crate) watermarks: Vec<PrivacyWatermark>,
    pub(crate) tombstones: Vec<TombstoneMarker>,
    pub(crate) revoked_session_ids: BTreeSet<String>,
    pub(crate) revoked_grant_ids: BTreeSet<String>,
    pub(crate) revoked_subject_ids: BTreeSet<String>,
    pub(crate) min_privacy_epoch_by_scope: BTreeMap<String, u64>,
    pub(crate) external_acks: Vec<PrivacyStoreAck>,
}

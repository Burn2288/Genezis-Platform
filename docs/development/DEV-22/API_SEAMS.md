# DEV-22 — Exact Rust API Seams (`crate::privacy`)

All modules live under `crates/runtime/src/privacy/` and are gated `#[cfg(target_os = "linux")]` in `crates/runtime/src/lib.rs`, with `service`, `isolated`, and `demo` gated `#[cfg(all(feature = "dev07-isolated-harness", debug_assertions, target_os = "linux"))]`.
Additive `Action` variants already added on `B22` in `crate::authority::model::Action`:
- `Action::DataExport` (`"data.export"`)
- `Action::SubmissionPrivacy` (`"submission.self_or_privacy_agent"`)
(with `Role::default_actions() == &[]` preserved and explicit root grants updated in `project_team/authority_bridge.rs`).

Zero changes to `DEV-10`/`DEV-11` SQL schemas (`dev11_mfa.state` `id = 'isolated-functional'`) or `Cargo.lock`. All persistent primary state lives in `MfaState.privacy` (`PrivacyState`, `#[serde(default)]`); unrolled external control, PG snapshots, and private ZIP export files live under `DEV22_PRIVATE_STORAGE_DIR` (created by `run_functional.py` or auto-temp per `DemoApp` with `0700`/`0600` POSIX permissions).

---

## 1. `crates/runtime/src/privacy/register.rs` (Owner: `s1`)

```rust
use crate::authority::model::Action;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum DataCategory {
    AnswerSubmission,
    Profile,
    Credential,
    SecurityAudit,
    Draft,
    Attribution,
    Diagnostics,
    TicketRestriction,
    Backup,
    ClosedOperation,
    PrivacyLedger,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum DataPurpose {
    SubmissionProcessing,
    OptionalProfile,
    AuthenticationCustody,
    SecurityAuditability,
    FormDraft,
    AnalyticsAttribution,
    ScopedDiagnostics,
    SupportModeration,
    RecoveryBackup,
    OperationTracking,
    PrivacyGovernance,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum DataVisibility {
    PrivateOwner,
    TenantScoped,
    ExplicitPublishedContext,
    CustodyOnly,
    SecurityAuditOnly,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum AllowedScopeKind {
    TenantOnly,
    GlobalOwnerOnly,
    TenantOrGlobalOwner,
    DeploymentCustody,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum AllowedRecipient {
    SubjectOwner,
    ScopedTenantReader,
    ExplicitPublishedContext,
    SecurityAuditor,
    NeverExported,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum ConsumerLane {
    Source,
    Projection,
    Jobs,
    Cache,
    Restore,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) struct RetentionPolicy {
    pub(crate) days: u32,
    pub(crate) requires_restore_horizon_floor: bool,
    pub(crate) after_appeal_or_exit: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) struct CategoryPolicy {
    pub(crate) category: DataCategory,
    pub(crate) owner_model: &'static str,
    pub(crate) allowed_scope: AllowedScopeKind,
    pub(crate) purpose: DataPurpose,
    pub(crate) default_visibility: DataVisibility,
    pub(crate) allowed_recipient: AllowedRecipient,
    pub(crate) retention: RetentionPolicy,
    pub(crate) exportable: bool,
    pub(crate) correctable: bool,
    pub(crate) deletable: bool,
    pub(crate) required_action: Option<Action>,
    pub(crate) consumer_lanes: &'static [ConsumerLane; 5],
    pub(crate) requires_restore_barrier: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RegisterUsage {
    Read,
    Export,
    Correct,
    Delete,
    Restore,
}

pub(crate) const CANONICAL_LANES: [ConsumerLane; 5] = [
    ConsumerLane::Source,
    ConsumerLane::Projection,
    ConsumerLane::Jobs,
    ConsumerLane::Cache,
    ConsumerLane::Restore,
];

// Normative retention constants (seconds):
pub(crate) const RETENTION_DRAFT_SECS: i64 = 7 * 86_400;
pub(crate) const RETENTION_DIAGNOSTICS_SECS: i64 = 14 * 86_400;
pub(crate) const RETENTION_BACKUP_SECS: i64 = 30 * 86_400;
pub(crate) const RETENTION_CLOSED_OP_SECS: i64 = 30 * 86_400;
pub(crate) const RETENTION_PRIVACY_LEDGER_MIN_SECS: i64 = 37 * 86_400;
pub(crate) const RETENTION_ATTRIBUTION_SECS: i64 = 90 * 86_400;
pub(crate) const RETENTION_TICKET_RESTRICTION_SECS: i64 = 90 * 86_400;
pub(crate) const RETENTION_SECURITY_AUDIT_SECS: i64 = 90 * 86_400;
pub(crate) const EXPORT_ARTIFACT_TTL_SECS: i64 = 24 * 3600;
pub(crate) const DOWNLOAD_RECEIPT_TTL_SECS: i64 = 300;
pub(crate) const MAX_LIVE_RECEIPTS_PER_JOB_SESSION: usize = 5;

pub(crate) struct DataRegister;
impl DataRegister {
    pub(crate) fn policy_for(category: DataCategory) -> &'static CategoryPolicy;
    pub(crate) fn all_policies() -> &'static [CategoryPolicy];
    pub(crate) fn check_usage(
        category: DataCategory,
        usage: RegisterUsage,
        scope_kind: &str, // "TENANT" or "GLOBAL_OWNER"
        purpose: DataPurpose,
    ) -> Result<&'static CategoryPolicy, &'static str>;
    pub(crate) fn is_retention_expired(
        category: DataCategory,
        reference_ts: i64,
        now: i64,
        max_restore_horizon_ts: Option<i64>,
    ) -> bool;
    pub(crate) fn ledger_retention_valid(
        created_at: i64,
        purge_requested_at: i64,
        max_restore_horizon_ts: Option<i64>,
    ) -> bool;
    pub(crate) fn summary_json() -> Value;
}
```

Key enforced policy rules in `DataRegister`:
- `Credential`: `exportable = false`, `correctable = false`, `default_visibility = CustodyOnly`, `allowed_recipient = NeverExported` (`Export` ALWAYS denied!).
- `SecurityAudit`: `retention.days = 90`, `exportable = false`, `deletable = false` (only expires by retention/audit lifecycle).
- `AnswerSubmission`: `allowed_scope = TenantOnly`, `purpose = SubmissionProcessing`, `retention.days = 90`, `exportable = true`, `correctable = true`, `deletable = true`, `required_action = Some(Action::SubmissionPrivacy)`.
- `Profile`: `allowed_scope = GlobalOwnerOnly`, `purpose = OptionalProfile`, `retention.days = 30` (post-withdrawal backup expiry), `exportable = true`, `correctable = true`, `deletable = true`.
- `Draft`: `7d`; `Diagnostics`: `14d`; `Backup`: `30d`; `ClosedOperation`: `30d`; `Attribution` & `TicketRestriction`: `90d`; `PrivacyLedger`: `37d` floor AND respects `max_restore_horizon_ts` (`ledger_retention_valid` denies premature ledger deletion before `max(created_at + 37d, max_restore_horizon_ts)`).

---

## 2. `crates/runtime/src/privacy/model.rs` & `store.rs` (Owner: `s2`)

### `crates/runtime/src/privacy/model.rs`

```rust
use crate::mfa::shared::{MfaError, MfaResult};
use crate::privacy::register::{ConsumerLane, DataCategory, DataPurpose};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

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
    ReceiptLimitExceeded,
    StorageUnavailable,
}

impl PrivacyError {
    pub(crate) fn code(self) -> &'static str;
    pub(crate) fn into_mfa(self) -> MfaError;
}

/// Public wire scope selector: GLOBAL_OWNER{} carries NO client UID!
#[derive(Clone, Debug, Eq, PartialEq, Deserialize)]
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
    pub(crate) fn kind_str(&self) -> &'static str; // "TENANT" or "GLOBAL_OWNER"
    pub(crate) fn tenant_id(&self) -> Option<&str>;
    pub(crate) fn global_owner_id(&self) -> Option<&str>;
    pub(crate) fn scope_key(&self) -> String; // "TENANT:<id>" or "GLOBAL_OWNER:<id>"
    pub(crate) fn wire_label(&self) -> String; // "TENANT{...}" or "GLOBAL_OWNER{...}"
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum SubmissionState {
    Current,
    Corrected,
    DeletionPending,
    Deleted,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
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
    pub(crate) internal_custody_note: Option<String>, // stripped from all exports/reads!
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

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SyntheticCredentialRecord {
    pub(crate) id: String,
    pub(crate) subject_id: String,
    pub(crate) tenant_id: Option<String>,
    pub(crate) category: DataCategory, // Credential
    pub(crate) raw_secret_marker: String, // NEVER exported or printed!
    pub(crate) revoked: bool,
    pub(crate) created_at: i64,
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
    pub(crate) retention_until: i64, // >= created_at + 37d and restore horizon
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
    pub(crate) target_id_hash: String, // opaque digest only; never reconstructs personal text!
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
    pub(crate) artifact_rel_path: Option<String>, // server-internal only; never emitted on status read!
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
#[serde(deny_unknown_fields)]
pub(crate) struct ProjectionStoreState {
    pub(crate) generation: u64,
    pub(crate) submissions: BTreeMap<String, String>, // id -> current visible choice summary
    pub(crate) stale_cache_bypassed: BTreeSet<String>,
    pub(crate) invalidated_ids: BTreeSet<String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CacheStoreState {
    pub(crate) generation: u64,
    pub(crate) entries: BTreeMap<String, String>,
    pub(crate) evicted_ids: BTreeSet<String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct JobsQueueState {
    pub(crate) generation: u64,
    pub(crate) pending_job_ids: BTreeSet<String>,
    pub(crate) cancelled_job_ids: BTreeSet<String>,
    pub(crate) completed_job_ids: BTreeSet<String>,
    pub(crate) unknown_effect_ids: BTreeSet<String>, // NEVER auto-replayed!
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum RestoreBarrierStatus {
    Normal,
    RestoreLocked,
    ReopenPending,
}

impl Default for RestoreBarrierStatus {
    fn default() -> Self {
        Self::Normal
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RestoreBarrierState {
    pub(crate) status: RestoreBarrierStatus,
    pub(crate) restore_generation: u64,
    pub(crate) fence_token: u64,
    pub(crate) active_snapshot_id: Option<String>,
    pub(crate) applied_watermark_ids: BTreeSet<String>,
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
            ready_acknowledged: true,
            last_transition_at: None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StoreRegistry {
    pub(crate) revision: u64,
    pub(crate) generations: BTreeMap<ConsumerLane, u64>,
    pub(crate) store_ids: BTreeMap<ConsumerLane, String>,
}

impl Default for StoreRegistry {
    fn default() -> Self { /* revision=1, all 5 lanes gen=1, ids: "source-primary-1", "projection-view-1", "jobs-queue-1", "cache-edge-1", "restore-vault-1" */ }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PrivacyState {
    pub(crate) next_seq: u64,
    pub(crate) store_registry: StoreRegistry,
    pub(crate) restore_barrier: RestoreBarrierState,
    pub(crate) tenant_purged_subjects: BTreeSet<String>, // "tenant_id|subject_id"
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
    pub(crate) idempotency_cache: BTreeMap<String, (String, String)>, // scope_key -> (digest, result_json)
}

/// Independent external control journal that is NOT rolled back when PG snapshot restores.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ExternalPrivacyControlState {
    pub(crate) control_epoch: u64,
    pub(crate) current_restore_generation: u64,
    pub(crate) fence_token: u64,
    pub(crate) restore_horizon_ts: Option<i64>,
    pub(crate) watermarks: Vec<PrivacyWatermark>,
    pub(crate) tombstones: Vec<TombstoneMarker>,
    pub(crate) revoked_session_ids: BTreeSet<String>,
    pub(crate) revoked_grant_ids: BTreeSet<String>,
    pub(crate) revoked_subject_ids: BTreeSet<String>,
    pub(crate) min_privacy_epoch_by_scope: BTreeMap<String, u64>,
    pub(crate) external_acks: Vec<PrivacyStoreAck>,
}
```

### `crates/runtime/src/privacy/store.rs` (Owner: `s2`)
Provides:
- `validate_opaque_id(v: &str) -> Result<(), PrivacyError>`
- `now_secs(clock_override: Option<i64>, db_now: i64) -> i64`
- `format_rfc3339_utc(ts: i64) -> String` and `parse_rfc3339_utc(s: &str) -> Result<i64, PrivacyError>`
- `sha256_hex(bytes: &[u8]) -> String`
- `fresh_id(prefix: &str) -> Result<String, PrivacyError>` (wraps `crate::mfa::service::fresh`)
- `compute_manifest_digest(scope: &PrivacyScope, target_kind: &str, target_id: &str, watermark_rev: u64, target_rev: u64, members: &[ConsumerMember]) -> Result<String, PrivacyError>`
- `next_seq(state: &mut PrivacyState) -> u64`
- `scope_epoch(state: &PrivacyState, scope: &PrivacyScope) -> u64` and `bump_scope_epoch(state: &mut PrivacyState, scope: &PrivacyScope) -> u64`
- `check_idempotency(state: &PrivacyState, scope_tag: &str, key: &str, digest: &str) -> Result<Option<String>, PrivacyError>` and `record_idempotency(state: &mut PrivacyState, scope_tag: &str, key: &str, digest: &str, json: &str)`
- Safe isolated filesystem storage under `root_dir: PathBuf` (`DEV22_PRIVATE_STORAGE_DIR` fallback `/tmp/dev22-private-<pid>`):
  - Enforces non-symlink directories & files (`rustix`/std metadata), path traversal rejection (`..`, `/`, `\`), `0700` dirs / `0600` files, atomic write temp+rename.
  - `ExternalControlStore::load_or_init(root, default_epoch) -> Result<ExternalPrivacyControlState, PrivacyError>`
  - `ExternalControlStore::load_strict(root) -> Result<ExternalPrivacyControlState, PrivacyError>` (fails `ControlUnavailable` when absent!)
  - `ExternalControlStore::save(root, &state) -> Result<(), PrivacyError>`
  - `ExternalControlStore::delete_for_negative_test(root) -> Result<(), PrivacyError>` (simulates missing control journal!)
  - `ExportArtifactStore::write_artifact(root, export_id, bytes) -> Result<(String, String), PrivacyError>` (returns `(rel_path, sha256)`)
  - `ExportArtifactStore::read_artifact(root, rel_path, expected_sha256) -> Result<Vec<u8>, PrivacyError>`
  - `SnapshotStore::write_snapshot(root, snapshot_id, state_json_bytes) -> Result<(), PrivacyError>`
  - `SnapshotStore::read_snapshot(root, snapshot_id) -> Result<Vec<u8>, PrivacyError>`

---

## 3. `crates/runtime/src/privacy/authority.rs` (Owner: `s3`)

```rust
pub(crate) struct VerifiedPrivacyActor {
    pub(crate) subject_id: String,
    pub(crate) session_id: String,
    pub(crate) session_epoch: i64,
    pub(crate) identity_epoch: i64,
    pub(crate) session_privacy_epoch: i64,
    pub(crate) session_scope_kind: String, // "TENANT" or "GLOBAL_OWNER"
    pub(crate) session_scope_id: String,
}

impl VerifiedPrivacyActor {
    pub(crate) fn from_session_ctx(ctx: &SessionCurrentContext) -> Self;
    pub(crate) fn from_subject_session(subject_id: &str, session_id: &str, session_epoch: i64, identity_epoch: i64, session_privacy_epoch: i64, session_scope_kind: &str, session_scope_id: &str) -> Self;
}

pub(crate) fn resolve_scope(
    input: PrivacyScopeInput,
    actor: &VerifiedPrivacyActor,
) -> Result<PrivacyScope, PrivacyError>;

pub(crate) fn ensure_authority_open(
    state: &PrivacyState,
    ext: &ExternalPrivacyControlState,
    actor: &VerifiedPrivacyActor,
    scope: &PrivacyScope,
) -> Result<(), PrivacyError>;

pub(crate) fn has_explicit_grant(
    authority: &AuthorityState,
    subject_id: &str,
    tenant_id: &str,
    action: Action,
    now: i64,
    ext: &ExternalPrivacyControlState,
) -> bool;

pub(crate) fn authorize_submission_action(
    state: &PrivacyState,
    authority: &AuthorityState,
    ext: &ExternalPrivacyControlState,
    actor: &VerifiedPrivacyActor,
    scope: &PrivacyScope,
    submission: &SyntheticSubmission,
    usage: RegisterUsage,
    now: i64,
) -> Result<(), PrivacyError>;

pub(crate) fn authorize_export_action(
    state: &PrivacyState,
    authority: &AuthorityState,
    ext: &ExternalPrivacyControlState,
    actor: &VerifiedPrivacyActor,
    scope: &PrivacyScope,
    is_op_or_jit_context: bool,
    now: i64,
) -> Result<(), PrivacyError>;

pub(crate) fn authorize_global_profile_owner(
    state: &PrivacyState,
    ext: &ExternalPrivacyControlState,
    actor: &VerifiedPrivacyActor,
    scope: &PrivacyScope,
    profile: Option<&SyntheticGlobalProfile>,
) -> Result<(), PrivacyError>;

pub(crate) fn enforce_read_gate(
    state: &PrivacyState,
    ext: &ExternalPrivacyControlState,
    category: DataCategory,
    purpose: DataPurpose,
    actor: &VerifiedPrivacyActor,
    scope: &PrivacyScope,
    target_id: &str,
    now: i64,
) -> Result<(), PrivacyError>;
```

Key enforced rules in `authority.rs`:
- `PrivacyScopeInput::GlobalOwner {}` derives `owner_subject_id = actor.subject_id.clone()`; `Tenant` forbids fake tenant IDs and requires matching tenant scope / membership.
- `authorize_export_action`:
  - If `is_op_or_jit_context == true` -> `Err(PrivacyError::Forbidden)` (`OP_CASE` and Deployment JIT never grant export).
  - For `TENANT`: checks active non-revoked `Membership` AND explicit active non-expired non-revoked `CapabilityGrant` with `Action::DataExport` (ordinary `Role` alone without explicit `CapabilityGrant` -> `Err(PrivacyError::Forbidden)`!).
  - For `GLOBAL_OWNER`: checks `actor.subject_id == owner_subject_id` and not revoked/fenced.
- `enforce_read_gate`:
  - Checks `state.restore_barrier.status == RestoreBarrierStatus::Normal` (else `Err(PrivacyError::RestoreLocked)`).
  - Checks `ext.current_restore_generation == state.restore_barrier.restore_generation` (else `Err(PrivacyError::StaleGeneration)`).
  - Checks revocations in `ext` + pending deletion/correction watermarks in `state` or `ext` + `DataRegister`.

---

## 4. `crates/runtime/src/privacy/correction.rs` (Owner: `s4`)

```rust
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
) -> Result<SyntheticSubmission, PrivacyError>;

pub(crate) fn seed_global_profile(
    state: &mut PrivacyState,
    owner_subject_id: &str,
    display_name: Option<String>,
    bio: Option<String>,
    now: i64,
) -> Result<SyntheticGlobalProfile, PrivacyError>;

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
) -> Result<Value, PrivacyError>; // exact CR-13.submission.correct.v1 result shape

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
) -> Result<Value, PrivacyError>; // exact CR-13.submission.delete.v1 result shape

pub(crate) fn read_correction(
    state: &PrivacyState,
    authority: &AuthorityState,
    ext: &ExternalPrivacyControlState,
    actor: &VerifiedPrivacyActor,
    scope_input: PrivacyScopeInput,
    correction_id: &str,
    now: i64,
) -> Result<Value, PrivacyError>; // exact CR-13.correction.read.v1 result shape

pub(crate) fn read_submission_current(
    state: &PrivacyState,
    authority: &AuthorityState,
    ext: &ExternalPrivacyControlState,
    actor: &VerifiedPrivacyActor,
    scope_input: PrivacyScopeInput,
    submission_id: &str,
    now: i64,
) -> Result<Value, PrivacyError>;

pub(crate) fn delete_global_profile(
    state: &mut PrivacyState,
    ext: &mut ExternalPrivacyControlState,
    actor: &VerifiedPrivacyActor,
    expected_version: u64,
    idempotency_key: &str,
    now: i64,
) -> Result<Value, PrivacyError>; // NEVER deletes AuthorityState memberships or InternalIdentity!

pub(crate) fn purge_tenant_subject(
    state: &mut PrivacyState,
    ext: &mut ExternalPrivacyControlState,
    actor: &VerifiedPrivacyActor,
    tenant_id: &str,
    target_subject_id: &str,
    now: i64,
) -> Result<Value, PrivacyError>; // marks tenant data DeletionPending & watermark; NEVER touches global_profiles!
```

---

## 5. `crates/runtime/src/privacy/export_build.rs` (Owner: `s5`)

Pure-Rust stored PKZIP builder (zero new dependencies: CRC32 IEEE table + Local File Header + Central Directory + EOCD so output bytes are genuine `PK\x03\x04` ZIP archive verifiable via signature & Python `zipfile` or pure-Rust helper!):
```rust
pub(crate) fn build_stored_zip(entries: &[(&str, &[u8])]) -> Result<Vec<u8>, PrivacyError>;
pub(crate) fn extract_stored_zip_entry(zip_bytes: &[u8], file_name: &str) -> Result<Vec<u8>, PrivacyError>;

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
) -> Result<Value, PrivacyError>; // returns CR-13.export.request.v1 result: {export_id, state:"QUEUED", operation_id, version}

pub(crate) fn materialize_export_job(
    state: &mut PrivacyState,
    authority: &AuthorityState,
    ext: &ExternalPrivacyControlState,
    storage_root: &Path,
    export_id: &str,
    now: i64,
) -> Result<Value, PrivacyError>; // collects only authorized, in-range, non-deleted, retention-valid, redacted JSON into ZIP, writes private artifact, sets READY + 24h expires_at
```

---

## 6. `crates/runtime/src/privacy/export_delivery.rs` (Owner: `s6`)

```rust
pub(crate) struct ExportDownloadResponse {
    pub(crate) content_type: &'static str,        // "application/zip"
    pub(crate) content_disposition: &'static str, // "attachment; filename=\"genezis-export.zip\""
    pub(crate) cache_control: &'static str,       // "private, no-store"
    pub(crate) content_length: usize,
    pub(crate) artifact_sha256: String,
    pub(crate) zip_bytes: Vec<u8>,
}

pub(crate) fn read_export_status(
    state: &PrivacyState,
    authority: &AuthorityState,
    ext: &ExternalPrivacyControlState,
    actor: &VerifiedPrivacyActor,
    scope_input: PrivacyScopeInput,
    export_id: &str,
    now: i64,
) -> Result<Value, PrivacyError>; // CR-13.export.read.v1 — NEVER creates download_receipt!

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
) -> Result<Value, PrivacyError>; // CR-13.export.download.issue.v1; ExportJob.version stays UNCHANGED; enforces max 5 live receipts/job/session

pub(crate) fn revoke_download_receipt(
    state: &mut PrivacyState,
    actor: &VerifiedPrivacyActor,
    receipt_id: &str,
    now: i64,
) -> Result<Value, PrivacyError>;

pub(crate) fn redeem_download(
    state: &mut PrivacyState,
    authority: &AuthorityState,
    ext: &ExternalPrivacyControlState,
    storage_root: &Path,
    actor: &VerifiedPrivacyActor,
    download_receipt_id: &str,
    now: i64,
) -> Result<ExportDownloadResponse, PrivacyError>;

pub(crate) fn read_safe_export_audit(
    state: &PrivacyState,
    actor: &VerifiedPrivacyActor,
    scope_input: PrivacyScopeInput,
) -> Result<Vec<ExportAuditRecord>, PrivacyError>;
```

---

## 7. `crates/runtime/src/privacy/quorum.rs` (Owner: `s7`)

```rust
pub(crate) fn seal_watermark_manifest(
    state: &mut PrivacyState,
    ext: &mut ExternalPrivacyControlState,
    scope: &PrivacyScope,
    target_kind: &str,
    target_id: &str,
    action: CorrectionActionKind,
    target_revision: u64,
    now: i64,
) -> Result<PrivacyWatermark, PrivacyError>;

pub(crate) fn run_consumer_lane(
    state: &mut PrivacyState,
    ext: &mut ExternalPrivacyControlState,
    watermark_id: &str,
    lane: ConsumerLane,
    now: i64,
) -> Result<PrivacyStoreAck, PrivacyError>;

pub(crate) fn run_four_cleanup_consumers(
    state: &mut PrivacyState,
    ext: &mut ExternalPrivacyControlState,
    watermark_id: &str,
    now: i64,
) -> Result<Vec<PrivacyStoreAck>, PrivacyError>; // runs SOURCE, PROJECTION, JOBS, CACHE

pub(crate) fn run_restore_consumer_ack(
    state: &mut PrivacyState,
    ext: &mut ExternalPrivacyControlState,
    watermark_id: &str,
    now: i64,
) -> Result<PrivacyStoreAck, PrivacyError>;

pub(crate) fn record_external_ack(
    state: &mut PrivacyState,
    ext: &mut ExternalPrivacyControlState,
    ack: PrivacyStoreAck,
    now: i64,
) -> Result<Value, PrivacyError>; // rejects wrong scope, target, revision, manifest_digest, or generation

pub(crate) fn evaluate_quorum(
    state: &PrivacyState,
    ext: &ExternalPrivacyControlState,
    watermark_id: &str,
    require_restore_lane: bool,
) -> Result<Value, PrivacyError>; // checks DISTINCT lanes (never count == 5!), exact generation & digest
```

---

## 8. `crates/runtime/src/privacy/restore.rs` + Integration (Owner: `s8`)

`restore.rs`:
- `capture_synthetic_snapshot(state, mfa_bytes, storage_root, snapshot_id, now)` -> writes PG state bytes to `SnapshotStore` and updates `ext.restore_horizon_ts`.
- `restore_from_snapshot(mfa_state, storage_root, snapshot_id, current_authority_revocations, now)` -> replaces PG `MfaState` from old snapshot bytes, then IMMEDIATELY loads `ExternalPrivacyControlState` strictly (`load_strict` — if absent, stays `RESTORE_LOCKED`!), increments `current_restore_generation` and `fence_token`, sets `mfa_state.privacy.restore_barrier.status = RestoreBarrierStatus::RestoreLocked`, `ready_acknowledged = false`, applies current external watermarks/tombstones/revocations/epochs, invalidates restored projections/cache/unprocessed jobs (never deletes/resurrects `TombstoneMarker` data, never replays `unknown_effect_ids`, never accepts stale snapshot ACKs).
- `issue_fresh_restore_quorum_ack(...)` & `attempt_restore_reopen(state, ext, watermark_id, now)` -> transitions `RestoreBarrierStatus::Normal` ONLY when full 5-lane quorum for the NEW `restore_generation` and target `PrivacyScope` passes `evaluate_quorum(..., true)`.

`command_dispatch/privacy.rs` + `command_dispatch/{mod,policy,registry,execution,dispatcher}.rs` + `privacy/{mod,service,isolated,demo}.rs` + `examples/dev22_privacy.rs` + `docs/development/DEV-22/stream-8/INTERFACE.md`:
- Dispatcher command ID: `dev22.fixture.privacy.execute.v1`, lane `DispatchLane::Normal`, realm `PolicyRealm::Product`.
- `DemoApp` methods wrapping `SupportApp`/`OpCaseDemo` (from `crate::op_case::demo::DemoApp`) plus `privacy_call(slot, command)` and `privacy_download(slot, download_receipt_id)` and `privacy_op_export_attempt(op_slot, command)` (proving OP session/JIT cannot invoke product privacy export).
- Detailed JSON contract published in `docs/development/DEV-22/stream-8/INTERFACE.md` at Wave 3a completion.

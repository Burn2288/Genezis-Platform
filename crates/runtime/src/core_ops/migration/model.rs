//! DEV-32 Wave 1 (S1): Authoritative Existing Member Migration (`FC-ENTRY-MIGRATION`)
//! domain model persisted inside `MfaState::migration`.
//!
//! Security & architectural invariants:
//! - Strictly fail-closed: role labels NEVER grant capabilities; every action checks
//!   explicit `MigrationState::capabilities` (and live `AuthorityState`).
//! - Unverified/unknown candidates (`CandidateVerification::UnverifiedUnknown`) MUST NEVER
//!   enter cohort execution jobs; coverage remains honest (`PARTIAL` / `UNKNOWN`).
//! - Uses caller-supplied UTC `now_secs` only; zero ambient `chrono::Utc::now()` / `Local::now()`.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero reserved `gen` identifiers).
#![allow(dead_code)]

use crate::core_ops::entry::model::{RESOURCE_ALPHA_PRIMARY, RESOURCE_BETA_PRIMARY};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
};

pub const DEV32_SEED_TS_SECS: i64 = 1_796_900_000;
pub const MAX_MIGRATION_OPAQUE_ID_LEN: usize = 128;
pub const MAX_MIGRATION_TEXT_LEN: usize = 2048;
pub const MIGRATION_PREVIEW_TTL_SECS: i64 = 600;

pub const SUBJECT_MIG_1: &str = "subj-dev32-mig-1";
pub const SUBJECT_MIG_2: &str = "subj-dev32-mig-2";
pub const SUBJECT_MIG_3: &str = "subj-dev32-mig-3";
pub const SUBJECT_MIG_EXEMPT: &str = "subj-dev32-exempt";
pub const SUBJECT_MIG_UNVERIFIED: &str = "subj-dev32-unverified";
pub const SUBJECT_MIG_BETA_1: &str = "subj-dev32-beta-1";

pub const CAND_ALPHA_MEMBER: &str = "cand-alpha-member";
pub const CAND_ALPHA_MIG_1: &str = "cand-alpha-mig-1";
pub const CAND_ALPHA_MIG_2: &str = "cand-alpha-mig-2";
pub const CAND_ALPHA_MIG_3: &str = "cand-alpha-mig-3";
pub const CAND_ALPHA_EXEMPT: &str = "cand-alpha-exempt";
pub const CAND_ALPHA_UNVERIFIED: &str = "cand-alpha-unverified";
pub const CAND_BETA_1: &str = "cand-beta-1";

// ============================================================================
// Closed Error Model (`common.schema.json#/$defs/Error`)
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MigrationFieldError {
    pub field: String,
    pub reason: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MigrationError {
    pub status: u16,
    pub code: &'static str,
    pub detail_code: &'static str,
    pub retryable: bool,
    pub field_errors: Vec<MigrationFieldError>,
}

impl MigrationError {
    pub fn invalid_request(detail: &'static str) -> Self {
        Self {
            status: 400,
            code: "INVALID_REQUEST",
            detail_code: detail,
            retryable: false,
            field_errors: Vec::new(),
        }
    }

    pub fn invalid_request_field(
        detail: &'static str,
        field: impl Into<String>,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            status: 400,
            code: "INVALID_REQUEST",
            detail_code: detail,
            retryable: false,
            field_errors: vec![MigrationFieldError {
                field: field.into(),
                reason: reason.into(),
            }],
        }
    }

    pub const fn unauthenticated(detail: &'static str) -> Self {
        Self {
            status: 401,
            code: "UNAUTHENTICATED",
            detail_code: detail,
            retryable: false,
            field_errors: Vec::new(),
        }
    }

    pub const fn forbidden(detail: &'static str) -> Self {
        Self {
            status: 403,
            code: "FORBIDDEN",
            detail_code: detail,
            retryable: false,
            field_errors: Vec::new(),
        }
    }

    pub const fn step_up_required(detail: &'static str) -> Self {
        Self {
            status: 403,
            code: "STEP_UP_REQUIRED",
            detail_code: detail,
            retryable: false,
            field_errors: Vec::new(),
        }
    }

    pub const fn step_up_expired(detail: &'static str) -> Self {
        Self {
            status: 403,
            code: "STEP_UP_EXPIRED",
            detail_code: detail,
            retryable: false,
            field_errors: Vec::new(),
        }
    }

    pub const fn not_found(detail: &'static str) -> Self {
        Self {
            status: 404,
            code: "NOT_FOUND",
            detail_code: detail,
            retryable: false,
            field_errors: Vec::new(),
        }
    }

    pub const fn version_conflict(detail: &'static str) -> Self {
        Self {
            status: 409,
            code: "VERSION_CONFLICT",
            detail_code: detail,
            retryable: false,
            field_errors: Vec::new(),
        }
    }

    pub const fn idempotency_conflict(detail: &'static str) -> Self {
        Self {
            status: 409,
            code: "IDEMPOTENCY_CONFLICT",
            detail_code: detail,
            retryable: false,
            field_errors: Vec::new(),
        }
    }

    pub const fn invalid_state(detail: &'static str) -> Self {
        Self {
            status: 409,
            code: "INVALID_STATE",
            detail_code: detail,
            retryable: false,
            field_errors: Vec::new(),
        }
    }

    pub const fn preview_required(detail: &'static str) -> Self {
        Self {
            status: 409,
            code: "PREVIEW_REQUIRED",
            detail_code: detail,
            retryable: false,
            field_errors: Vec::new(),
        }
    }

    pub const fn preview_expired(detail: &'static str) -> Self {
        Self {
            status: 409,
            code: "PREVIEW_EXPIRED",
            detail_code: detail,
            retryable: false,
            field_errors: Vec::new(),
        }
    }

    pub const fn preview_mismatch(detail: &'static str) -> Self {
        Self {
            status: 409,
            code: "PREVIEW_MISMATCH",
            detail_code: detail,
            retryable: false,
            field_errors: Vec::new(),
        }
    }

    pub const fn grace_not_complete(detail: &'static str) -> Self {
        Self {
            status: 409,
            code: "GRACE_NOT_COMPLETE",
            detail_code: detail,
            retryable: false,
            field_errors: Vec::new(),
        }
    }

    pub const fn enforcement_not_authorized(detail: &'static str) -> Self {
        Self {
            status: 409,
            code: "ENFORCEMENT_NOT_AUTHORIZED",
            detail_code: detail,
            retryable: false,
            field_errors: Vec::new(),
        }
    }

    pub const fn challenge_expired(detail: &'static str) -> Self {
        Self {
            status: 422,
            code: "CHALLENGE_EXPIRED",
            detail_code: detail,
            retryable: false,
            field_errors: Vec::new(),
        }
    }

    pub const fn unavailable(detail: &'static str) -> Self {
        Self {
            status: 503,
            code: "TEMPORARILY_UNAVAILABLE",
            detail_code: detail,
            retryable: true,
            field_errors: Vec::new(),
        }
    }

    /// Formats a closed Frozen D2 `common.schema.json#/$defs/Error` envelope.
    pub fn to_error_envelope(&self, correlation_id: &str) -> Value {
        let corr = if is_valid_opaque_id(correlation_id) {
            correlation_id
        } else {
            "corr-migration"
        };
        if self.field_errors.is_empty() {
            json!({
                "code": self.code,
                "correlation_id": corr,
                "retryable": self.retryable,
            })
        } else {
            json!({
                "code": self.code,
                "correlation_id": corr,
                "retryable": self.retryable,
                "field_errors": self.field_errors,
            })
        }
    }
}

impl fmt::Display for MigrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "MIGRATION:{}:{}", self.code, self.detail_code)
    }
}

impl Error for MigrationError {}

// ============================================================================
// Domain Enums & Role-Free Capabilities
// ============================================================================

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
pub enum MigrationCapability {
    MigrationManage,
    MigrationRead,
}

impl MigrationCapability {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MigrationManage => "migration.manage",
            Self::MigrationRead => "migration.read",
        }
    }

    pub const ALL: [MigrationCapability; 2] = [Self::MigrationManage, Self::MigrationRead];
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MigrationPlanState {
    #[default]
    Draft,
    Running,
    Paused,
    Completed,
    Cancelled,
    Expired,
}

impl MigrationPlanState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "DRAFT",
            Self::Running => "RUNNING",
            Self::Paused => "PAUSED",
            Self::Completed => "COMPLETED",
            Self::Cancelled => "CANCELLED",
            Self::Expired => "EXPIRED",
        }
    }

    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Cancelled | Self::Expired)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MigrationPhase {
    #[default]
    Scheduled,
    Grace,
    ReadyForReview,
    Enforcing,
}

impl MigrationPhase {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Scheduled => "SCHEDULED",
            Self::Grace => "GRACE",
            Self::ReadyForReview => "READY_FOR_REVIEW",
            Self::Enforcing => "ENFORCING",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CohortItemState {
    #[default]
    Pending,
    Queued,
    Confirmed,
    Failed,
    Unknown,
    Skipped,
    Cancelled,
}

impl CohortItemState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "PENDING",
            Self::Queued => "QUEUED",
            Self::Confirmed => "CONFIRMED",
            Self::Failed => "FAILED",
            Self::Unknown => "UNKNOWN",
            Self::Skipped => "SKIPPED",
            Self::Cancelled => "CANCELLED",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CandidateVerification {
    #[default]
    VerifiedEligible,
    ExcludedOrExempt,
    UnverifiedUnknown,
}

impl CandidateVerification {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::VerifiedEligible => "VERIFIED_ELIGIBLE",
            Self::ExcludedOrExempt => "EXCLUDED_OR_EXEMPT",
            Self::UnverifiedUnknown => "UNVERIFIED_UNKNOWN",
        }
    }
}

// ============================================================================
// Persisted Entities (`MfaState::migration`)
// ============================================================================

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MigrationCandidateRecord {
    pub candidate_id: String,
    pub tenant_id: String,
    pub community_id: String,
    pub resource_id: String,
    pub subject_id: String,
    pub display_label: String,
    pub source_observation_id: String,
    pub verification: CandidateVerification,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exempt_reason: Option<String>,
    pub observed_at_secs: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MigrationPreviewRecord {
    pub preview_token: String,
    pub purpose: String,
    pub tenant_id: String,
    pub community_id: String,
    pub resource_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub migration_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_version: Option<u64>,
    #[serde(default)]
    pub subject_selectors: Vec<String>,
    #[serde(default)]
    pub eligible_subject_ids: Vec<String>,
    pub eligible_count: u64,
    pub excluded_count: u64,
    pub unverified_count: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unknown_count: Option<u64>,
    pub coverage_state: String,
    pub binding_epoch: u64,
    pub entry_policy_revision: u64,
    pub eligibility_watermark: String,
    pub preview_digest: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notice_at_secs: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deadline_at_secs: Option<i64>,
    pub created_by: String,
    pub created_at_secs: i64,
    pub valid_until_secs: i64,
    pub consumed: bool,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MigrationPlanRecord {
    pub migration_id: String,
    pub version: u64,
    pub tenant_id: String,
    pub community_id: String,
    pub resource_id: String,
    pub entry_policy_id: String,
    pub entry_policy_revision: u64,
    pub binding_epoch: u64,
    pub cohort_snapshot_id: String,
    pub coverage_kind: String,
    pub coverage_state: String,
    pub known_count: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unknown_count: Option<u64>,
    pub notice_at: i64,
    pub grace_until: i64,
    pub deadline_at: i64,
    pub observed_as_of: i64,
    pub completed_count: u64,
    pub pending_count: u64,
    pub failed_count: u64,
    pub last_committed_ordinal: u64,
    pub progress_watermark: String,
    pub state: MigrationPlanState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<MigrationPhase>,
    pub enforcement_authorized: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enforcement_receipt_id: Option<String>,
    pub instruction_ru: String,
    pub instruction_en: String,
    pub preview_digest: String,
    pub created_at_secs: i64,
    pub updated_at_secs: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finish_reason: Option<String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MigrationCohortRecord {
    pub cohort_id: String,
    pub plan_id: String,
    pub tenant_id: String,
    pub subject_id: String,
    pub source_observation_id: String,
    pub snapshot_ordinal: u64,
    pub state: CohortItemState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operation_id: Option<String>,
    pub external_observation: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
    pub updated_at_secs: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MigrationCheckpointRecord {
    pub checkpoint_id: String,
    pub plan_id: String,
    pub tenant_id: String,
    pub version: u64,
    pub last_committed_ordinal: u64,
    pub completed_count: u64,
    pub pending_count: u64,
    pub failed_count: u64,
    pub commit_id: String,
    pub job_kind: String,
    pub created_at_secs: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MigrationIdempotencyRecord {
    pub command_id: String,
    pub subject_id: String,
    pub payload_sha256: String,
    pub response: Value,
    pub recorded_at_secs: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MigrationCommitReceipt {
    pub receipt_id: String,
    pub command_id: String,
    pub subject_id: String,
    pub tenant_id: String,
    pub target_id: String,
    pub version: u64,
    pub correlation_id: String,
    pub recorded_at_secs: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MigrationAuditEvent {
    pub audit_id: String,
    pub command_id: String,
    pub actor_subject_id: String,
    pub tenant_id: String,
    pub target_id: String,
    pub outcome: String,
    pub correlation_id: String,
    pub recorded_at_secs: i64,
}

// ============================================================================
// Authoritative Persisted Aggregate (`MfaState::migration`)
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FtMigrationChoice {
    pub(crate) coordinates: crate::event_inbox::shared::IngressCoordinates,
    pub(crate) subject_id: String,
    pub(crate) event_id: String,
    pub(crate) update_id: i64,
    pub(crate) sent_at: i64,
    pub(crate) opted_in: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FtAcknowledgement {
    pub(crate) update_id: i64,
    pub(crate) sent_at: i64,
    pub(crate) recorded_at: i64,
}

/// Private delivery record for a single explicit request, separate from list membership.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FtNotice {
    pub(crate) coordinates: crate::event_inbox::shared::IngressCoordinates,
    pub(crate) migration_id: String,
    pub(crate) subject_id: String,
    pub(crate) plan_version: u64,
    pub(crate) update_id: i64,
    pub(crate) sent_at: i64,
    pub(crate) reserved_at: i64,
    pub(crate) attempted_at: Option<i64>,
    pub(crate) confirmed_at: Option<i64>,
    pub(crate) message_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) acknowledgement: Option<FtAcknowledgement>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MigrationState {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) ft_notices: BTreeMap<String, FtNotice>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) ft_choices: BTreeMap<String, FtMigrationChoice>,
    /// Keyed by `candidate_id`.
    pub candidates: BTreeMap<String, MigrationCandidateRecord>,
    /// Keyed by `preview_token`.
    pub previews: BTreeMap<String, MigrationPreviewRecord>,
    /// Keyed by `migration_id`.
    pub plans: BTreeMap<String, MigrationPlanRecord>,
    /// Keyed by `cohort_id`.
    pub cohorts: BTreeMap<String, MigrationCohortRecord>,
    /// Keyed by `checkpoint_id`.
    pub checkpoints: BTreeMap<String, MigrationCheckpointRecord>,
    /// Explicit role-free capability grants keyed by `"{tenant_id}|{subject_id}"`.
    pub capabilities: BTreeMap<String, BTreeSet<MigrationCapability>>,
    /// Keyed by `"{command_id}:{subject_id}:{idempotency_key}"`.
    pub idempotency: BTreeMap<String, MigrationIdempotencyRecord>,
    pub commit_receipts: Vec<MigrationCommitReceipt>,
    pub audit_events: Vec<MigrationAuditEvent>,
    pub next_seq: u64,
}

impl MigrationState {
    pub fn alloc_seq(&mut self) -> u64 {
        self.next_seq = self.next_seq.saturating_add(1);
        self.next_seq
    }

    pub fn cap_key(tenant_id: &str, subject_id: &str) -> String {
        format!("{tenant_id}|{subject_id}")
    }

    pub fn idempotency_key(command_id: &str, subject_id: &str, key: &str) -> String {
        format!("{command_id}:{subject_id}:{key}")
    }

    pub fn has_capability(
        &self,
        tenant_id: &str,
        subject_id: &str,
        cap: MigrationCapability,
    ) -> bool {
        if tenant_id.is_empty() || subject_id.is_empty() {
            return false;
        }
        let key = Self::cap_key(tenant_id, subject_id);
        self.capabilities
            .get(&key)
            .is_some_and(|set| set.contains(&cap))
    }

    pub fn grant_capabilities(
        &mut self,
        tenant_id: &str,
        subject_id: &str,
        caps: &[MigrationCapability],
    ) {
        let key = Self::cap_key(tenant_id, subject_id);
        let set = self.capabilities.entry(key).or_default();
        for &cap in caps {
            set.insert(cap);
        }
    }

    pub fn revoke_capability(
        &mut self,
        tenant_id: &str,
        subject_id: &str,
        cap: MigrationCapability,
    ) {
        let key = Self::cap_key(tenant_id, subject_id);
        if let Some(set) = self.capabilities.get_mut(&key) {
            set.remove(&cap);
        }
    }

    pub fn cohorts_for_plan(&self, plan_id: &str) -> Vec<&MigrationCohortRecord> {
        let mut items: Vec<&MigrationCohortRecord> = self
            .cohorts
            .values()
            .filter(|c| c.plan_id == plan_id)
            .collect();
        items.sort_by_key(|c| (c.snapshot_ordinal, c.cohort_id.as_str()));
        items
    }
}

pub fn is_valid_opaque_id(value: &str) -> bool {
    let count = value.chars().count();
    count >= 1
        && count <= MAX_MIGRATION_OPAQUE_ID_LEN
        && !value.chars().any(char::is_control)
        && !value.contains('<')
        && !value.contains('>')
}

// ============================================================================
// Deterministic Synthetic DEV-32 Fixtures (Idempotent, Zero DEV-25..31 Breakage)
// ============================================================================

/// Seeds deterministic DEV-32 migration candidates and explicit role-free capabilities
/// for `proj-alpha` (`comm-alpha`, `res-alpha-1`) and isolated `proj-beta` (`comm-beta`,
/// `res-beta-1`).
///
/// `proj-alpha` candidates:
/// - 4 `VerifiedEligible`: `subj-dev25-member`, `subj-dev32-mig-1`, `subj-dev32-mig-2`, `subj-dev32-mig-3`
/// - 1 `ExcludedOrExempt`: `subj-dev32-exempt`
/// - 1 `UnverifiedUnknown`: `subj-dev32-unverified` (NEVER scheduled into cohort jobs!)
///
/// Returns `true` if `migration` was newly seeded.
pub fn seed_dev32_fixtures(migration: &mut MigrationState, now_secs: i64) -> bool {
    if migration.candidates.contains_key(CAND_ALPHA_MEMBER)
        && migration.candidates.contains_key(CAND_BETA_1)
    {
        return false;
    }

    let ts = if now_secs > 0 {
        now_secs
    } else {
        DEV32_SEED_TS_SECS
    };

    let candidates = [
        MigrationCandidateRecord {
            candidate_id: CAND_ALPHA_MEMBER.to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
            subject_id: "subj-dev25-member".to_owned(),
            display_label: "Verified Member (subj-dev25-member)".to_owned(),
            source_observation_id: "obs-dev32-alpha-01".to_owned(),
            verification: CandidateVerification::VerifiedEligible,
            exempt_reason: None,
            observed_at_secs: ts,
        },
        MigrationCandidateRecord {
            candidate_id: CAND_ALPHA_MIG_1.to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
            subject_id: SUBJECT_MIG_1.to_owned(),
            display_label: "Existing Member #1 (subj-dev32-mig-1)".to_owned(),
            source_observation_id: "obs-dev32-alpha-02".to_owned(),
            verification: CandidateVerification::VerifiedEligible,
            exempt_reason: None,
            observed_at_secs: ts,
        },
        MigrationCandidateRecord {
            candidate_id: CAND_ALPHA_MIG_2.to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
            subject_id: SUBJECT_MIG_2.to_owned(),
            display_label: "Existing Member #2 (subj-dev32-mig-2)".to_owned(),
            source_observation_id: "obs-dev32-alpha-03".to_owned(),
            verification: CandidateVerification::VerifiedEligible,
            exempt_reason: None,
            observed_at_secs: ts,
        },
        MigrationCandidateRecord {
            candidate_id: CAND_ALPHA_MIG_3.to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
            subject_id: SUBJECT_MIG_3.to_owned(),
            display_label: "Existing Member #3 (subj-dev32-mig-3)".to_owned(),
            source_observation_id: "obs-dev32-alpha-04".to_owned(),
            verification: CandidateVerification::VerifiedEligible,
            exempt_reason: None,
            observed_at_secs: ts,
        },
        MigrationCandidateRecord {
            candidate_id: CAND_ALPHA_EXEMPT.to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
            subject_id: SUBJECT_MIG_EXEMPT.to_owned(),
            display_label: "Exempt Staff Member (subj-dev32-exempt)".to_owned(),
            source_observation_id: "obs-dev32-alpha-05".to_owned(),
            verification: CandidateVerification::ExcludedOrExempt,
            exempt_reason: Some("EXISTING_VERIFIED_STAFF_EXEMPT".to_owned()),
            observed_at_secs: ts,
        },
        MigrationCandidateRecord {
            candidate_id: CAND_ALPHA_UNVERIFIED.to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
            subject_id: SUBJECT_MIG_UNVERIFIED.to_owned(),
            display_label: "Unverified Account (subj-dev32-unverified)".to_owned(),
            source_observation_id: "obs-dev32-alpha-unverified".to_owned(),
            verification: CandidateVerification::UnverifiedUnknown,
            exempt_reason: None,
            observed_at_secs: ts,
        },
        MigrationCandidateRecord {
            candidate_id: CAND_BETA_1.to_owned(),
            tenant_id: "proj-beta".to_owned(),
            community_id: "comm-beta".to_owned(),
            resource_id: RESOURCE_BETA_PRIMARY.to_owned(),
            subject_id: SUBJECT_MIG_BETA_1.to_owned(),
            display_label: "Beta Member #1 (subj-dev32-beta-1)".to_owned(),
            source_observation_id: "obs-dev32-beta-01".to_owned(),
            verification: CandidateVerification::VerifiedEligible,
            exempt_reason: None,
            observed_at_secs: ts,
        },
    ];
    for cand in candidates {
        migration
            .candidates
            .entry(cand.candidate_id.clone())
            .or_insert(cand);
    }

    // Explicit role-free capabilities:
    // - owner / owner_diag / admin: [MigrationManage, MigrationRead]
    // - mod: [MigrationRead] ONLY (403 on mutations!)
    // - member / applicant: NONE (403 even on read!)
    // - foreign_owner: [MigrationManage, MigrationRead] on proj-beta ONLY (404 on proj-alpha!)
    let manage_and_read = [
        MigrationCapability::MigrationManage,
        MigrationCapability::MigrationRead,
    ];
    let read_only = [MigrationCapability::MigrationRead];

    migration.grant_capabilities("proj-alpha", "subj-dev25-owner", &manage_and_read);
    migration.grant_capabilities("proj-alpha", "subj-dev25-owner-diag", &manage_and_read);
    migration.grant_capabilities("proj-alpha", "subj-dev25-admin", &manage_and_read);
    migration.grant_capabilities("proj-alpha", "subj-dev25-mod", &read_only);
    migration.grant_capabilities("proj-beta", "subj-dev25-foreign", &manage_and_read);

    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ft_migration_notices_legacy_and_roundtrip() {
        let mut state: MigrationState = serde_json::from_str(r#"{"ft_choices":{}}"#).unwrap();
        assert!(state.ft_notices.is_empty());
        assert!(serde_json::to_value(&state).unwrap().get("ft_notices").is_none());

        let mut notice = FtNotice {
            coordinates: crate::event_inbox::shared::IngressCoordinates {
                bot_id: "101".into(),
                project_id: "ft-project-1".into(),
                binding_id: "binding-1".into(),
                binding_version: 2,
                binding_epoch: 3,
                credential_epoch: 4,
                custody_receipt_id: "receipt-1".into(),
                resource_id: "resource-1".into(),
                resource_version: 5,
                provider_chat_id: "-100123".into(),
            },
            subject_id: "subj-tg-42".into(),
            migration_id: "plan-1".into(),
            plan_version: 2,
            update_id: 18,
            sent_at: 100,
            reserved_at: 101,
            attempted_at: None,
            confirmed_at: None,
            message_id: None,
            acknowledgement: None,
        };
        for (attempt, confirmation, message) in [
            (None, None, None),
            (Some(102), None, None),
            (Some(102), Some(103), Some(19)),
        ] {
            notice.attempted_at = attempt;
            notice.confirmed_at = confirmation;
            notice.message_id = message;
            state.ft_notices.insert("request".into(), notice.clone());
            let saved = serde_json::to_vec(&state).unwrap();
            assert_eq!(serde_json::from_slice::<MigrationState>(&saved).unwrap(), state);
        }
        let mut invalid = serde_json::to_value(&state).unwrap();
        invalid["ft_notices"]["request"]["extra"] = true.into();
        assert!(serde_json::from_value::<MigrationState>(invalid).is_err());
    }

    #[test]
    fn ft_migration_choices_roundtrip() {
        let mut state: MigrationState = serde_json::from_str("{}").unwrap();
        assert!(state.ft_choices.is_empty());
        assert!(serde_json::to_value(&state).unwrap().get("ft_choices").is_none());

        let choice = FtMigrationChoice {
            coordinates: crate::event_inbox::shared::IngressCoordinates {
                bot_id: "101".into(),
                project_id: "ft-project-1".into(),
                binding_id: "binding-1".into(),
                binding_version: 2,
                binding_epoch: 3,
                credential_epoch: 4,
                custody_receipt_id: "receipt-1".into(),
                resource_id: "resource-1".into(),
                resource_version: 5,
                provider_chat_id: "-100123".into(),
            },
            subject_id: "subj-tg-42".into(),
            event_id: "event-1".into(),
            update_id: 17,
            sent_at: 1_700_000_000,
            opted_in: true,
        };
        state.ft_choices.insert("choice".into(), choice);
        for opted_in in [true, false] {
            state.ft_choices.get_mut("choice").unwrap().opted_in = opted_in;
            let bytes = serde_json::to_vec(&state).unwrap();
            assert_eq!(serde_json::from_slice::<MigrationState>(&bytes).unwrap(), state);
        }
        let mut invalid = serde_json::to_value(&state).unwrap();
        invalid["ft_choices"]["choice"]["extra"] = true.into();
        assert!(serde_json::from_value::<MigrationState>(invalid).is_err());
    }

    #[test]
    fn seed_dev32_fixtures_is_idempotent_with_honest_candidates_and_role_free_caps() {
        let mut mig = MigrationState::default();
        assert!(seed_dev32_fixtures(&mut mig, DEV32_SEED_TS_SECS));
        assert!(!seed_dev32_fixtures(&mut mig, DEV32_SEED_TS_SECS));

        let alpha_cands: Vec<&MigrationCandidateRecord> = mig
            .candidates
            .values()
            .filter(|c| c.tenant_id == "proj-alpha")
            .collect();
        assert_eq!(alpha_cands.len(), 6);
        assert_eq!(
            alpha_cands
                .iter()
                .filter(|c| c.verification == CandidateVerification::VerifiedEligible)
                .count(),
            4
        );
        assert_eq!(
            alpha_cands
                .iter()
                .filter(|c| c.verification == CandidateVerification::ExcludedOrExempt)
                .count(),
            1
        );
        assert_eq!(
            alpha_cands
                .iter()
                .filter(|c| c.verification == CandidateVerification::UnverifiedUnknown)
                .count(),
            1
        );
        assert_eq!(
            mig.candidates[CAND_BETA_1].verification,
            CandidateVerification::VerifiedEligible
        );

        // Capability separation & cross-tenant isolation
        assert!(mig.has_capability(
            "proj-alpha",
            "subj-dev25-owner",
            MigrationCapability::MigrationManage
        ));
        assert!(mig.has_capability(
            "proj-alpha",
            "subj-dev25-admin",
            MigrationCapability::MigrationManage
        ));
        assert!(mig.has_capability(
            "proj-alpha",
            "subj-dev25-mod",
            MigrationCapability::MigrationRead
        ));
        assert!(!mig.has_capability(
            "proj-alpha",
            "subj-dev25-mod",
            MigrationCapability::MigrationManage
        ));
        assert!(!mig.has_capability(
            "proj-alpha",
            "subj-dev25-member",
            MigrationCapability::MigrationRead
        ));
        assert!(!mig.has_capability(
            "proj-alpha",
            "subj-dev25-applicant",
            MigrationCapability::MigrationRead
        ));
        assert!(!mig.has_capability(
            "proj-alpha",
            "subj-dev25-foreign",
            MigrationCapability::MigrationRead
        ));
        assert!(mig.has_capability(
            "proj-beta",
            "subj-dev25-foreign",
            MigrationCapability::MigrationManage
        ));
    }
}

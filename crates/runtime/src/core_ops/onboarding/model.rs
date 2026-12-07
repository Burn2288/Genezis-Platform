//! DEV-27 Wave 1 (S1): Authoritative Onboarding & Forms domain model,
//! pure-Rust NFC/text/choice validators, role-free capability evaluation,
//! and synthetic DEV-27 fixtures persisted inside `MfaState::onboarding`.
//!
//! Security & architectural invariants:
//! - Strictly fail-closed: role labels NEVER grant capabilities; every action
//!   evaluates explicit `OnboardingCapability` grants (and `AuthorityState`
//!   `Action::FormPublish` for `CR-04.form.publish.v1`).
//! - Uses caller-supplied UTC timestamps (`now_secs`) only; zero ambient
//!   `chrono::Utc::now()` or `Local::now()` calls.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains).
#![allow(dead_code)]

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
};

pub const SUBJECT_APPLICANT_2: &str = "sub-applicant-2";
pub const SUBJECT_ANALYTICS_ADMIN: &str = "subj-dev28-analyst";
pub const SUBJECT_PRIVACY_AGENT: &str = "subj-dev28-privacy";
pub const DEFAULT_SUBMISSION_TTL_SECS: i64 = 7 * 24 * 60 * 60;
pub const RETENTION_DRAFT_SECS: i64 = 7 * 24 * 60 * 60;
pub const RETENTION_ATTRIBUTION_SECS: i64 = 90 * 24 * 60 * 60;
pub const RETENTION_PRIVACY_LEDGER_MIN_SECS: i64 = 37 * 24 * 60 * 60;
pub const DEFAULT_MIN_GROUP_SIZE: u64 = 3;
pub const MAX_OPAQUE_ID_LEN: usize = 128;
pub const MAX_DESCRIPTION_LEN: usize = 1024;
pub const MAX_HEADING_LEN: usize = 100;
pub const MAX_INTRO_LEN: usize = 500;
pub const MAX_QUESTION_LEN: usize = 200;
pub const MAX_FORM_TEXT_LEN: usize = 2048;
pub const MAX_CHOICE_LABEL_LEN: usize = 100;
pub const MAX_OTHER_TEXT_LEN: usize = 120;
pub const MIN_CHOICES_COUNT: usize = 2;
pub const MAX_CHOICES_COUNT: usize = 12;

/// Deterministic synthetic UTC timestamp (`2026-12-06T12:00:00Z`) for initial fixtures.
pub const DEV27_SEED_TS_SECS: i64 = 1_796_558_400;

// ============================================================================
// Error Model (`common.schema.json#/$defs/Error`)
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OnboardingFieldError {
    pub field: String,
    pub reason: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OnboardingError {
    pub status: u16,
    pub code: &'static str,
    pub detail_code: &'static str,
    pub retryable: bool,
    pub field_errors: Vec<OnboardingFieldError>,
}

impl OnboardingError {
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
            field_errors: vec![OnboardingFieldError {
                field: field.into(),
                reason: reason.into(),
            }],
        }
    }

    pub fn invalid_request_fields(
        detail: &'static str,
        field_errors: Vec<OnboardingFieldError>,
    ) -> Self {
        Self {
            status: 400,
            code: "INVALID_REQUEST",
            detail_code: detail,
            retryable: false,
            field_errors,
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

    pub const fn challenge_expired(detail: &'static str) -> Self {
        Self {
            status: 409,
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

    pub fn to_error_envelope(&self, correlation_id: &str) -> Value {
        if self.field_errors.is_empty() {
            json!({
                "code": self.code,
                "correlation_id": correlation_id,
                "retryable": self.retryable,
            })
        } else {
            json!({
                "code": self.code,
                "correlation_id": correlation_id,
                "retryable": self.retryable,
                "field_errors": self.field_errors,
            })
        }
    }
}

impl fmt::Display for OnboardingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.code, self.detail_code)
    }
}

impl Error for OnboardingError {}

// ============================================================================
// Authoritative Persisted Records (`MfaState::onboarding`)
// ============================================================================

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalizedText {
    pub ru: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub en: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReentryPolicy {
    #[default]
    IfRulesChanged,
    EveryConfirmedReentry,
}

impl ReentryPolicy {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::IfRulesChanged => "IF_RULES_CHANGED",
            Self::EveryConfirmedReentry => "EVERY_CONFIRMED_REENTRY",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommunityConfigRecord {
    pub community_id: String,
    pub tenant_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary_resource_id: Option<String>,
    pub name: String,
    pub description: String,
    pub default_locale: String,
    pub version: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_form_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_form_version: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_rules_version: Option<u64>,
    pub initial_space_policy_id: String,
    pub initial_space_policy_revision: u64,
    #[serde(default)]
    pub mandatory_rules_replacement: bool,
    #[serde(default)]
    pub reentry_policy: ReentryPolicy,
    pub updated_at_secs: i64,
}

impl CommunityConfigRecord {
    pub fn is_published(&self) -> bool {
        self.current_form_id.is_some()
            && self.current_form_version.is_some()
            && self.current_rules_version.is_some()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FormVersionState {
    Draft,
    Published,
    Retired,
}

impl FormVersionState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "DRAFT",
            Self::Published => "PUBLISHED",
            Self::Retired => "RETIRED",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ChoiceKind {
    Known,
    Other,
    Unknown,
}

impl ChoiceKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Known => "KNOWN",
            Self::Other => "OTHER",
            Self::Unknown => "UNKNOWN",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormChoiceRecord {
    pub choice_id: String,
    pub label: String,
    pub kind: ChoiceKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_i18n: Option<LocalizedText>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormVersionRecord {
    pub form_id: String,
    pub community_id: String,
    pub tenant_id: String,
    pub version: u64,
    pub state: FormVersionState,
    pub rules_text: String,
    pub rules_i18n: LocalizedText,
    pub choices: Vec<FormChoiceRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rules_version: Option<u64>,
    pub created_at_secs: i64,
    pub updated_at_secs: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published_at_secs: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retired_at_secs: Option<i64>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RulesVersionRecord {
    pub community_id: String,
    pub tenant_id: String,
    pub rules_version: u64,
    pub form_id: String,
    pub form_version: u64,
    pub rules_text: String,
    pub rules_i18n: LocalizedText,
    pub rules_body_ru: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rules_body_en: Option<String>,
    pub published_at_secs: i64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SubmissionState {
    InProgress,
    Submitted,
    Expired,
}

impl SubmissionState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InProgress => "IN_PROGRESS",
            Self::Submitted => "SUBMITTED",
            Self::Expired => "EXPIRED",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceAnswer {
    pub choice_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other_text: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OnboardingSubmissionRecord {
    pub submission_id: String,
    pub tenant_id: String,
    pub community_id: String,
    pub subject_id: String,
    pub form_id: String,
    pub form_version: u64,
    pub rules_version: u64,
    pub entry_generation: u64,
    pub state: SubmissionState,
    pub version: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<SourceAnswer>,
    #[serde(default)]
    pub accepted_rules: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rules_accepted_at_secs: Option<i64>,
    pub initial_space_policy_id: String,
    pub initial_space_policy_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expiry_reason: Option<String>,
    pub created_at_secs: i64,
    pub last_activity_at_secs: i64,
    pub expires_at_secs: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submitted_at_secs: Option<i64>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttributionTouchRecord {
    pub touch_id: String,
    pub submission_id: String,
    pub tenant_id: String,
    pub community_id: String,
    pub subject_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_invite: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub campaign_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub campaign_revision: Option<u64>,
    #[serde(default)]
    pub observed_synthetic: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_at_secs: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub self_report: Option<SourceAnswer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub self_reported_at_secs: Option<i64>,
    pub created_at_secs: i64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SyntheticObservedRoute {
    pub community_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_invite: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub campaign_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub campaign_revision: Option<u64>,
    #[serde(default)]
    pub observed_synthetic: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TenantPresentationState {
    pub tenant_id: String,
    pub locale: String,
    pub timezone: String,
    pub version: u64,
    pub updated_at_secs: i64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OnboardingCapability {
    HomeRead,
    SettingsConfigure,
    FormDraft,
    FormPreview,
    FormPublish,
    FormConfigure,
    OnboardingSelf,
    SubmissionSelf,
    SourceAnswerRead,
    SourceAggregateRead,
    SubmissionPrivacyAgent,
}

impl OnboardingCapability {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::HomeRead => "home.read",
            Self::SettingsConfigure => "settings.configure",
            Self::FormDraft => "form.draft",
            Self::FormPreview => "form.preview",
            Self::FormPublish => "form.publish",
            Self::FormConfigure => "form.configure",
            Self::OnboardingSelf => "onboarding.self",
            Self::SubmissionSelf => "submission.self",
            Self::SourceAnswerRead => "source.answer.read",
            Self::SourceAggregateRead => "source.aggregate.read",
            Self::SubmissionPrivacyAgent => "submission.self_or_privacy_agent",
        }
    }

    pub const fn all() -> [Self; 11] {
        [
            Self::HomeRead,
            Self::SettingsConfigure,
            Self::FormDraft,
            Self::FormPreview,
            Self::FormPublish,
            Self::FormConfigure,
            Self::OnboardingSelf,
            Self::SubmissionSelf,
            Self::SourceAnswerRead,
            Self::SourceAggregateRead,
            Self::SubmissionPrivacyAgent,
        ]
    }
}

// ============================================================================
// DEV-28 Traffic Attribution, Campaign Mapping, Reentry, Privacy & Analytics
// ============================================================================

/// Privacy deletion lifecycle overlay for `OnboardingSubmissionRecord` stored in
/// `OnboardingState::submission_ext` (preserves DEV-27 `SubmissionState` source compatibility).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SubmissionPrivacyStatus {
    #[default]
    Active,
    DeletionPending,
    Deleted,
}

impl SubmissionPrivacyStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Active => "ACTIVE",
            Self::DeletionPending => "DELETION_PENDING",
            Self::Deleted => "DELETED",
        }
    }

    pub const fn is_deleted(self) -> bool {
        matches!(self, Self::DeletionPending | Self::Deleted)
    }
}

/// Per-submission DEV-28 metadata extension keyed by `submission_id` in
/// `OnboardingState::submission_ext`.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SubmissionExtRecord {
    pub attempt_seq: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reused_from_submission_id: Option<String>,
    pub correction_count: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_corrected_at_secs: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_correction_id: Option<String>,
    pub deletion_status: SubmissionPrivacyStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deleted_at_secs: Option<i64>,
    pub is_suppressed_excluded: bool,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AttributionTouchHistoryRecord {
    pub evidence_id: String,
    pub tenant_id: String,
    pub community_id: String,
    pub subject_id: String,
    pub entry_generation: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submission_id: Option<String>,
    pub dedup_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_invite: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub campaign_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub campaign_revision: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_category_tag: Option<String>,
    pub observed_synthetic: bool,
    pub provenance: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_at_secs: Option<i64>,
    pub accepted_at_secs: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub self_report: Option<SourceAnswer>,
    pub is_reused_form: bool,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CampaignRouteRule {
    pub route_fingerprint: String,
    pub observed_invite: String,
    pub campaign_id: String,
    pub category_tag: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CampaignMappingRevisionRecord {
    pub mapping_id: String,
    pub tenant_id: String,
    pub community_id: String,
    pub revision: u64,
    pub bundle_sha256: String,
    pub effective_at_secs: i64,
    pub config_version: u64,
    pub active: bool,
    pub routes: Vec<CampaignRouteRule>,
    pub created_at_secs: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ActiveCampaignMappingRef {
    pub mapping_id: String,
    pub revision: u64,
    pub bundle_sha256: String,
    pub activated_at_secs: i64,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EntryGenerationEventKind {
    #[default]
    InitialPending,
    InitialPresent,
    LeftAbsent,
    ReenterPresent,
    AppOpenIgnored,
    DuplicateIgnored,
}

impl EntryGenerationEventKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InitialPending => "INITIAL_PENDING",
            Self::InitialPresent => "INITIAL_PRESENT",
            Self::LeftAbsent => "LEFT_ABSENT",
            Self::ReenterPresent => "REENTER_PRESENT",
            Self::AppOpenIgnored => "APP_OPEN_IGNORED",
            Self::DuplicateIgnored => "DUPLICATE_IGNORED",
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EntryGenerationRecord {
    pub generation_id: String,
    pub tenant_id: String,
    pub community_id: String,
    pub subject_id: String,
    pub entry_generation: u64,
    pub status: String,
    pub confirmed_present: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_at_secs: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entered_at_secs: Option<i64>,
    pub created_at_secs: i64,
    pub synthetic_adapter: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dedup_key: Option<String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CorrectionHistoryRecord {
    pub correction_id: String,
    pub submission_id: String,
    pub tenant_id: String,
    pub community_id: String,
    pub subject_id: String,
    pub action_kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prev_answer: Option<SourceAnswer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_answer: Option<SourceAnswer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason_code: Option<String>,
    pub actor_subject_id: String,
    pub recorded_at_secs: i64,
    pub privacy_watermark_id: String,
    pub version: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SuppressionPolicyConfig {
    pub enabled: bool,
    pub min_group_size: u64,
    pub synthetic_policy: bool,
}

impl Default for SuppressionPolicyConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            min_group_size: DEFAULT_MIN_GROUP_SIZE,
            synthetic_policy: true,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapabilityGrantRecord {
    pub tenant_id: String,
    pub community_id: String,
    pub subject_id: String,
    pub capabilities: BTreeSet<OnboardingCapability>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IdempotencyRecord {
    pub command_id: String,
    pub subject_id: String,
    pub payload_sha256: String,
    pub response: Value,
    pub recorded_at_secs: i64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommitReceipt {
    pub receipt_id: String,
    pub command_id: String,
    pub subject_id: String,
    pub tenant_id: String,
    pub target_id: String,
    pub version: u64,
    pub correlation_id: String,
    pub recorded_at_secs: i64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventRecord {
    pub event_id: String,
    pub event_type: String,
    pub tenant_id: String,
    pub community_id: String,
    pub target_id: String,
    pub subject_id: String,
    pub correlation_id: String,
    pub payload: Value,
    pub recorded_at_secs: i64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuditEvent {
    pub audit_id: String,
    pub command_id: String,
    pub actor_subject_id: String,
    pub tenant_id: String,
    pub target_id: String,
    pub outcome: String,
    pub correlation_id: String,
    pub recorded_at_secs: i64,
}

/// Authoritative DEV-27/DEV-28 Onboarding, Forms, Attribution & Analytics aggregate
/// persisted inside `MfaState::onboarding`.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OnboardingState {
    pub counter: u64,
    /// Keyed by `community_id`.
    pub communities: BTreeMap<String, CommunityConfigRecord>,
    /// Keyed by `"{form_id}:v{version}"`.
    pub forms: BTreeMap<String, FormVersionRecord>,
    /// Keyed by `"{community_id}:r{rules_version}"`.
    pub rules_versions: BTreeMap<String, RulesVersionRecord>,
    /// Keyed by `submission_id`.
    pub submissions: BTreeMap<String, OnboardingSubmissionRecord>,
    /// DEV-28 per-submission metadata & privacy deletion status keyed by `submission_id`.
    #[serde(default)]
    pub submission_ext: BTreeMap<String, SubmissionExtRecord>,
    /// Keyed by `submission_id` (1:1 per onboarding attempt).
    pub attribution_touches: BTreeMap<String, AttributionTouchRecord>,
    /// DEV-28 durable observed/self-reported attribution timeline.
    #[serde(default)]
    pub touch_history: Vec<AttributionTouchHistoryRecord>,
    /// DEV-28 provider event deduplication ledger (`(provider, binding_id, update_key)`).
    #[serde(default)]
    pub event_dedup_keys: BTreeSet<String>,
    /// DEV-28 immutable campaign mapping revisions keyed by `"{mapping_id}:r{revision}"`.
    #[serde(default)]
    pub campaign_mappings: BTreeMap<String, CampaignMappingRevisionRecord>,
    /// DEV-28 active campaign mapping pointers keyed by `community_id`.
    #[serde(default)]
    pub active_campaign_mapping_refs: BTreeMap<String, ActiveCampaignMappingRef>,
    /// DEV-28 confirmed entry generations keyed by `"{tenant_id}:{community_id}:{subject_id}"`.
    #[serde(default)]
    pub entry_generations: BTreeMap<String, Vec<EntryGenerationRecord>>,
    /// DEV-28 correction & deletion history keyed by `correction_id`.
    #[serde(default)]
    pub correction_records: BTreeMap<String, CorrectionHistoryRecord>,
    /// DEV-28 synthetic small-group & complement suppression policy (`min_group_size = 3`).
    #[serde(default)]
    pub suppression_policy: SuppressionPolicyConfig,
    /// Monotonic analytics snapshot watermark epoch bumped on correction/delete/mapping changes.
    #[serde(default)]
    pub analytics_watermark_epoch: u64,
    #[serde(default)]
    pub analytics_watermark_at_secs: i64,
    #[serde(default)]
    pub last_recalc_reason: String,
    /// Keyed by `"{community_id}:{subject_id}"` or `"{community_id}:*"`.
    pub observed_routes: BTreeMap<String, SyntheticObservedRoute>,
    /// Keyed by `tenant_id`.
    pub tenant_presentation: BTreeMap<String, TenantPresentationState>,
    /// Explicit role-free capability grants keyed by `"{tenant_id}:{community_id}:{subject_id}"`.
    pub grants: BTreeMap<String, CapabilityGrantRecord>,
    /// Keyed by `"{command_id}:{subject_id}:{idempotency_key}"`.
    pub idempotency: BTreeMap<String, IdempotencyRecord>,
    pub commit_receipts: Vec<CommitReceipt>,
    pub events: Vec<EventRecord>,
    pub audit_events: Vec<AuditEvent>,
}

impl OnboardingState {
    pub fn next_seq(&mut self) -> u64 {
        self.counter = self.counter.saturating_add(1);
        self.counter
    }

    pub fn form_version_key(form_id: &str, version: u64) -> String {
        format!("{form_id}:v{version}")
    }

    pub fn rules_version_key(community_id: &str, rules_version: u64) -> String {
        format!("{community_id}:r{rules_version}")
    }

    pub fn grant_key(tenant_id: &str, community_id: &str, subject_id: &str) -> String {
        format!("{tenant_id}:{community_id}:{subject_id}")
    }

    pub fn observed_route_key(community_id: &str, subject_id: Option<&str>) -> String {
        match subject_id {
            Some(sid) => format!("{community_id}:{sid}"),
            None => format!("{community_id}:*"),
        }
    }

    pub fn idempotency_key(command_id: &str, subject_id: &str, key: &str) -> String {
        format!("{command_id}:{subject_id}:{key}")
    }

    pub fn campaign_mapping_key(mapping_id: &str, revision: u64) -> String {
        format!("{mapping_id}:r{revision}")
    }

    pub fn entry_generation_key(tenant_id: &str, community_id: &str, subject_id: &str) -> String {
        format!("{tenant_id}:{community_id}:{subject_id}")
    }

    pub fn sub_ext(&self, submission_id: &str) -> Option<&SubmissionExtRecord> {
        self.submission_ext.get(submission_id)
    }

    pub fn ensure_sub_ext_mut(&mut self, submission_id: &str) -> &mut SubmissionExtRecord {
        self.submission_ext
            .entry(submission_id.to_owned())
            .or_default()
    }

    pub fn is_submission_deleted(&self, submission_id: &str) -> bool {
        self.submission_ext
            .get(submission_id)
            .is_some_and(|ext| ext.deletion_status.is_deleted())
    }

    pub fn effective_submission_state_str(
        &self,
        sub: &OnboardingSubmissionRecord,
        now_secs: i64,
    ) -> &'static str {
        if let Some(ext) = self.submission_ext.get(&sub.submission_id) {
            if ext.deletion_status.is_deleted() {
                return ext.deletion_status.as_str();
            }
        }
        if sub.state == SubmissionState::InProgress && now_secs >= sub.expires_at_secs {
            return SubmissionState::Expired.as_str();
        }
        sub.state.as_str()
    }

    pub fn bump_analytics_watermark(&mut self, now_secs: i64, reason: &str) -> u64 {
        self.analytics_watermark_epoch = self.analytics_watermark_epoch.saturating_add(1).max(1);
        self.analytics_watermark_at_secs = now_secs;
        self.last_recalc_reason = reason.to_owned();
        self.analytics_watermark_epoch
    }

    pub fn get_form_version(&self, form_id: &str, version: u64) -> Option<&FormVersionRecord> {
        self.forms.get(&Self::form_version_key(form_id, version))
    }

    pub fn get_form_version_mut(
        &mut self,
        form_id: &str,
        version: u64,
    ) -> Option<&mut FormVersionRecord> {
        self.forms.get_mut(&Self::form_version_key(form_id, version))
    }

    pub fn get_rules_version(
        &self,
        community_id: &str,
        rules_version: u64,
    ) -> Option<&RulesVersionRecord> {
        self.rules_versions
            .get(&Self::rules_version_key(community_id, rules_version))
    }

    pub fn active_draft_for_community(&self, community_id: &str) -> Option<&FormVersionRecord> {
        self.forms
            .values()
            .filter(|f| f.community_id == community_id && f.state == FormVersionState::Draft)
            .max_by_key(|f| f.version)
    }

    pub fn published_form_for_community(&self, community_id: &str) -> Option<&FormVersionRecord> {
        let comm = self.communities.get(community_id)?;
        let form_id = comm.current_form_id.as_deref()?;
        let form_ver = comm.current_form_version?;
        self.get_form_version(form_id, form_ver)
    }

    pub fn latest_submission_for_subject(
        &self,
        community_id: &str,
        subject_id: &str,
    ) -> Option<&OnboardingSubmissionRecord> {
        self.submissions
            .values()
            .filter(|s| s.community_id == community_id && s.subject_id == subject_id)
            .max_by_key(|s| (s.entry_generation, s.created_at_secs))
    }

    pub fn lookup_observed_route(
        &self,
        community_id: &str,
        subject_id: &str,
    ) -> Option<&SyntheticObservedRoute> {
        self.observed_routes
            .get(&Self::observed_route_key(community_id, Some(subject_id)))
            .or_else(|| {
                self.observed_routes
                    .get(&Self::observed_route_key(community_id, None))
            })
    }
}

// ============================================================================
// Role-Free Explicit Capability Helpers
// ============================================================================

/// Returns `true` strictly if `subject_id` holds an explicit `OnboardingCapability`
/// grant on `(tenant_id, community_id)`. Role labels are NEVER consulted.
pub fn has_capability(
    state: &OnboardingState,
    subject_id: &str,
    tenant_id: &str,
    community_id: &str,
    cap: OnboardingCapability,
) -> bool {
    if subject_id.is_empty() || tenant_id.is_empty() || community_id.is_empty() {
        return false;
    }
    let key = OnboardingState::grant_key(tenant_id, community_id, subject_id);
    match state.grants.get(&key) {
        Some(record) => record.capabilities.contains(&cap),
        None => false,
    }
}

/// Returns `true` if `subject_id` holds `cap` on ANY community belonging to `tenant_id`.
pub fn has_tenant_capability(
    state: &OnboardingState,
    subject_id: &str,
    tenant_id: &str,
    cap: OnboardingCapability,
) -> bool {
    if subject_id.is_empty() || tenant_id.is_empty() {
        return false;
    }
    state.grants.values().any(|g| {
        g.tenant_id == tenant_id
            && g.subject_id == subject_id
            && g.capabilities.contains(&cap)
    })
}

/// Grants explicit capabilities to `subject_id` for `(tenant_id, community_id)`.
pub fn grant_capabilities(
    state: &mut OnboardingState,
    tenant_id: &str,
    community_id: &str,
    subject_id: &str,
    caps: &[OnboardingCapability],
) {
    let key = OnboardingState::grant_key(tenant_id, community_id, subject_id);
    let entry = state
        .grants
        .entry(key)
        .or_insert_with(|| CapabilityGrantRecord {
            tenant_id: tenant_id.to_owned(),
            community_id: community_id.to_owned(),
            subject_id: subject_id.to_owned(),
            capabilities: BTreeSet::new(),
        });
    for &c in caps {
        entry.capabilities.insert(c);
    }
}

/// Revokes a single capability from `subject_id` on `(tenant_id, community_id)`.
pub fn revoke_capability(
    state: &mut OnboardingState,
    tenant_id: &str,
    community_id: &str,
    subject_id: &str,
    cap: OnboardingCapability,
) {
    let key = OnboardingState::grant_key(tenant_id, community_id, subject_id);
    if let Some(entry) = state.grants.get_mut(&key) {
        entry.capabilities.remove(&cap);
    }
}

// ============================================================================
// Pure-Rust NFC Normalization, Security Sanitization & 4-Paragraph Validation
// ============================================================================

pub fn is_valid_opaque_id(value: &str) -> bool {
    let count = value.chars().count();
    count >= 1
        && count <= MAX_OPAQUE_ID_LEN
        && !value.chars().any(char::is_control)
        && !value.contains('<')
        && !value.contains('>')
}

pub fn scalar_len(value: &str) -> usize {
    value.chars().count()
}

/// Returns `true` if `value` contains raw HTML angle brackets (`<` or `>`) or
/// forbidden control characters (any `char::is_control()` other than `\n`, with
/// `\r\n` normalized to `\n` before checking so bare `\r` is still rejected).
pub fn contains_html_or_forbidden_control(value: &str) -> bool {
    let normalized = value.replace("\r\n", "\n");
    normalized
        .chars()
        .any(|c| c == '<' || c == '>' || (c.is_control() && c != '\n'))
}

fn compose_nfc_pair(base: char, comb: char) -> Option<char> {
    match (base, comb) {
        // Cyrillic canonical NFC compositions (breve U+0306, diaeresis U+0308)
        ('и', '\u{0306}') => Some('й'),
        ('И', '\u{0306}') => Some('Й'),
        ('е', '\u{0308}') => Some('ё'),
        ('Е', '\u{0308}') => Some('Ё'),
        ('і', '\u{0308}') => Some('ї'),
        ('І', '\u{0308}') => Some('Ї'),
        ('г', '\u{0301}') => Some('\u{0453}'),
        ('Г', '\u{0301}') => Some('\u{0403}'),
        ('к', '\u{0301}') => Some('\u{045C}'),
        ('К', '\u{0301}') => Some('\u{040C}'),
        ('у', '\u{0306}') => Some('\u{045E}'),
        ('У', '\u{0306}') => Some('\u{040E}'),
        // Latin acute U+0301
        ('a', '\u{0301}') => Some('\u{00E1}'),
        ('A', '\u{0301}') => Some('\u{00C1}'),
        ('e', '\u{0301}') => Some('\u{00E9}'),
        ('E', '\u{0301}') => Some('\u{00C9}'),
        ('i', '\u{0301}') => Some('\u{00ED}'),
        ('I', '\u{0301}') => Some('\u{00CD}'),
        ('o', '\u{0301}') => Some('\u{00F3}'),
        ('O', '\u{0301}') => Some('\u{00D3}'),
        ('u', '\u{0301}') => Some('\u{00FA}'),
        ('U', '\u{0301}') => Some('\u{00DA}'),
        ('y', '\u{0301}') => Some('\u{00FD}'),
        ('Y', '\u{0301}') => Some('\u{00DD}'),
        // Latin grave U+0300
        ('a', '\u{0300}') => Some('\u{00E0}'),
        ('A', '\u{0300}') => Some('\u{00C0}'),
        ('e', '\u{0300}') => Some('\u{00E8}'),
        ('E', '\u{0300}') => Some('\u{00C8}'),
        ('i', '\u{0300}') => Some('\u{00EC}'),
        ('I', '\u{0300}') => Some('\u{00CC}'),
        ('o', '\u{0300}') => Some('\u{00F2}'),
        ('O', '\u{0300}') => Some('\u{00D2}'),
        ('u', '\u{0300}') => Some('\u{00F9}'),
        ('U', '\u{0300}') => Some('\u{00D9}'),
        // Latin circumflex U+0302
        ('a', '\u{0302}') => Some('\u{00E2}'),
        ('A', '\u{0302}') => Some('\u{00C2}'),
        ('e', '\u{0302}') => Some('\u{00EA}'),
        ('E', '\u{0302}') => Some('\u{00CA}'),
        ('i', '\u{0302}') => Some('\u{00EE}'),
        ('I', '\u{0302}') => Some('\u{00CE}'),
        ('o', '\u{0302}') => Some('\u{00F4}'),
        ('O', '\u{0302}') => Some('\u{00D4}'),
        ('u', '\u{0302}') => Some('\u{00FB}'),
        ('U', '\u{0302}') => Some('\u{00DB}'),
        // Latin tilde U+0303
        ('a', '\u{0303}') => Some('\u{00E3}'),
        ('A', '\u{0303}') => Some('\u{00C3}'),
        ('n', '\u{0303}') => Some('\u{00F1}'),
        ('N', '\u{0303}') => Some('\u{00D1}'),
        ('o', '\u{0303}') => Some('\u{00F5}'),
        ('O', '\u{0303}') => Some('\u{00D5}'),
        // Latin diaeresis U+0308
        ('a', '\u{0308}') => Some('\u{00E4}'),
        ('A', '\u{0308}') => Some('\u{00C4}'),
        ('e', '\u{0308}') => Some('\u{00EB}'),
        ('E', '\u{0308}') => Some('\u{00CB}'),
        ('i', '\u{0308}') => Some('\u{00EF}'),
        ('I', '\u{0308}') => Some('\u{00CF}'),
        ('o', '\u{0308}') => Some('\u{00F6}'),
        ('O', '\u{0308}') => Some('\u{00D6}'),
        ('u', '\u{0308}') => Some('\u{00FC}'),
        ('U', '\u{0308}') => Some('\u{00DC}'),
        ('y', '\u{0308}') => Some('\u{00FF}'),
        // Latin breve U+0306
        ('a', '\u{0306}') => Some('\u{0103}'),
        ('A', '\u{0306}') => Some('\u{0102}'),
        ('g', '\u{0306}') => Some('\u{011F}'),
        ('G', '\u{0306}') => Some('\u{011E}'),
        // Latin cedilla U+0327
        ('c', '\u{0327}') => Some('\u{00E7}'),
        ('C', '\u{0327}') => Some('\u{00C7}'),
        _ => None,
    }
}

/// Pure-Rust canonical NFC composition for combining acute/grave/circumflex/tilde/
/// breve/diaeresis/cedilla sequences (including Cyrillic `и\u{0306}` -> `й`,
/// `е\u{0308}` -> `ё`) followed by leading/trailing whitespace trimming.
/// Normalizes `\r\n` to `\n` before trimming edge whitespace.
pub fn normalize_nfc_trim(input: &str) -> String {
    let normalized_newlines = input.replace("\r\n", "\n");
    let mut out = String::with_capacity(normalized_newlines.len());
    let mut pending: Option<char> = None;

    for ch in normalized_newlines.chars() {
        if let Some(prev) = pending {
            if let Some(composed) = compose_nfc_pair(prev, ch) {
                pending = Some(composed);
                continue;
            }
            out.push(prev);
        }
        pending = Some(ch);
    }
    if let Some(last) = pending {
        out.push(last);
    }

    out.trim().to_owned()
}

/// Normalized 4-paragraph structured form text per locale:
/// `<Heading>\n\n<Intro>\n\n<Question>\n\n<Rules>`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ParsedFormText {
    pub heading: String,
    pub intro: String,
    pub question: String,
    pub rules_body: String,
}

impl ParsedFormText {
    /// Re-serializes the 4 validated segments into canonical `\n\n`-delimited plain text.
    pub fn to_wire_text(&self) -> String {
        format!(
            "{}\n\n{}\n\n{}\n\n{}",
            self.heading, self.intro, self.question, self.rules_body
        )
    }
}

/// Builds canonical 4-paragraph wire text from explicit segments.
pub fn serialize_form_text(heading: &str, intro: &str, question: &str, rules_body: &str) -> String {
    format!(
        "{}\n\n{}\n\n{}\n\n{}",
        normalize_nfc_trim(heading),
        normalize_nfc_trim(intro),
        normalize_nfc_trim(question),
        normalize_nfc_trim(rules_body),
    )
}

/// Parses and validates a single locale's 4-paragraph structured form text.
/// Enforces:
/// - No raw HTML (`<`, `>`) or forbidden control chars
/// - Total normalized length `<= 2048` Unicode scalars
/// - Exactly 4 `\n\n`-delimited non-empty segments (4th segment may contain further `\n\n` paragraphs):
///   1. `Heading`: `1..=100` scalars
///   2. `Intro`: `1..=500` scalars
///   3. `Question`: `1..=200` scalars
///   4. `Rules`: `>= 1` scalar
pub fn parse_single_locale_form_text(
    raw: &str,
    field_prefix: &str,
) -> Result<ParsedFormText, OnboardingError> {
    if contains_html_or_forbidden_control(raw) {
        return Err(OnboardingError::invalid_request_field(
            "FORM_TEXT_FORBIDDEN_CHARS",
            field_prefix,
            "HTML_OR_CONTROL_CHAR_FORBIDDEN",
        ));
    }
    let normalized = normalize_nfc_trim(raw);
    if normalized.is_empty() {
        return Err(OnboardingError::invalid_request_field(
            "FORM_TEXT_EMPTY",
            field_prefix,
            "REQUIRED",
        ));
    }
    if scalar_len(&normalized) > MAX_FORM_TEXT_LEN {
        return Err(OnboardingError::invalid_request_field(
            "FORM_TEXT_TOO_LONG",
            field_prefix,
            "MAX_LENGTH_2048",
        ));
    }

    let parts: Vec<&str> = normalized.splitn(4, "\n\n").collect();
    if parts.len() < 4 {
        return Err(OnboardingError::invalid_request_field(
            "FORM_TEXT_STRUCTURE_INVALID",
            field_prefix,
            "FOUR_PARAGRAPHS_REQUIRED",
        ));
    }

    let heading = normalize_nfc_trim(parts[0]);
    let intro = normalize_nfc_trim(parts[1]);
    let question = normalize_nfc_trim(parts[2]);
    let rules_body = normalize_nfc_trim(parts[3]);

    let mut errors = Vec::new();
    let h_len = scalar_len(&heading);
    if h_len == 0 || h_len > MAX_HEADING_LEN {
        errors.push(OnboardingFieldError {
            field: format!("{field_prefix}.heading"),
            reason: "LENGTH_1_TO_100".to_owned(),
        });
    }
    let i_len = scalar_len(&intro);
    if i_len == 0 || i_len > MAX_INTRO_LEN {
        errors.push(OnboardingFieldError {
            field: format!("{field_prefix}.intro"),
            reason: "LENGTH_1_TO_500".to_owned(),
        });
    }
    let q_len = scalar_len(&question);
    if q_len == 0 || q_len > MAX_QUESTION_LEN {
        errors.push(OnboardingFieldError {
            field: format!("{field_prefix}.question"),
            reason: "LENGTH_1_TO_200".to_owned(),
        });
    }
    if scalar_len(&rules_body) == 0 {
        errors.push(OnboardingFieldError {
            field: format!("{field_prefix}.rules"),
            reason: "REQUIRED".to_owned(),
        });
    }

    if !errors.is_empty() {
        return Err(OnboardingError::invalid_request_fields(
            "FORM_TEXT_BOUNDS_INVALID",
            errors,
        ));
    }

    let parsed = ParsedFormText {
        heading,
        intro,
        question,
        rules_body,
    };
    if scalar_len(&parsed.to_wire_text()) > MAX_FORM_TEXT_LEN {
        return Err(OnboardingError::invalid_request_field(
            "FORM_TEXT_TOO_LONG",
            field_prefix,
            "MAX_LENGTH_2048",
        ));
    }

    Ok(parsed)
}

/// Validates RU (required) and optional EN 4-paragraph form text payloads.
pub fn parse_and_validate_form_text(
    ru: &str,
    en: Option<&str>,
) -> Result<(ParsedFormText, Option<ParsedFormText>), OnboardingError> {
    let parsed_ru = parse_single_locale_form_text(ru, "input.rules_i18n.ru")?;
    let parsed_en = match en {
        Some(en_raw) if !normalize_nfc_trim(en_raw).is_empty() => {
            Some(parse_single_locale_form_text(en_raw, "input.rules_i18n.en")?)
        }
        Some(en_raw) => {
            if contains_html_or_forbidden_control(en_raw) {
                return Err(OnboardingError::invalid_request_field(
                    "FORM_TEXT_FORBIDDEN_CHARS",
                    "input.rules_i18n.en",
                    "HTML_OR_CONTROL_CHAR_FORBIDDEN",
                ));
            }
            None
        }
        None => None,
    };
    Ok((parsed_ru, parsed_en))
}

/// Validates and normalizes form source choices:
/// - `2..=12` items
/// - Exact 1 `ChoiceKind::Unknown`, exact 1 `ChoiceKind::Other`
/// - Unique valid `choice_id`
/// - Each label (RU and optional EN) `1..=100` Unicode scalars, no HTML/control chars
/// - Unique normalized labels (case-folded) per locale
pub fn validate_choices(
    choices: &[FormChoiceRecord],
) -> Result<Vec<FormChoiceRecord>, OnboardingError> {
    if choices.len() < MIN_CHOICES_COUNT || choices.len() > MAX_CHOICES_COUNT {
        return Err(OnboardingError::invalid_request_field(
            "CHOICES_COUNT_INVALID",
            "input.choices",
            "COUNT_2_TO_12",
        ));
    }

    let mut unknown_count = 0usize;
    let mut other_count = 0usize;
    let mut seen_ids: BTreeSet<String> = BTreeSet::new();
    let mut seen_ru_labels: BTreeSet<String> = BTreeSet::new();
    let mut seen_en_labels: BTreeSet<String> = BTreeSet::new();
    let mut normalized_choices = Vec::with_capacity(choices.len());

    for (idx, choice) in choices.iter().enumerate() {
        let field_base = format!("input.choices[{idx}]");
        if !is_valid_opaque_id(&choice.choice_id) {
            return Err(OnboardingError::invalid_request_field(
                "CHOICE_ID_INVALID",
                format!("{field_base}.choice_id"),
                "FORMAT",
            ));
        }
        if !seen_ids.insert(choice.choice_id.clone()) {
            return Err(OnboardingError::invalid_request_field(
                "CHOICE_ID_DUPLICATE",
                format!("{field_base}.choice_id"),
                "DUPLICATE",
            ));
        }

        match choice.kind {
            ChoiceKind::Unknown => unknown_count += 1,
            ChoiceKind::Other => other_count += 1,
            ChoiceKind::Known => {}
        }

        if contains_html_or_forbidden_control(&choice.label) {
            return Err(OnboardingError::invalid_request_field(
                "CHOICE_LABEL_FORBIDDEN_CHARS",
                format!("{field_base}.label"),
                "HTML_OR_CONTROL_CHAR_FORBIDDEN",
            ));
        }

        let ru_raw = choice
            .label_i18n
            .as_ref()
            .map(|l| l.ru.as_str())
            .unwrap_or(choice.label.as_str());
        if contains_html_or_forbidden_control(ru_raw) {
            return Err(OnboardingError::invalid_request_field(
                "CHOICE_LABEL_FORBIDDEN_CHARS",
                format!("{field_base}.label_i18n.ru"),
                "HTML_OR_CONTROL_CHAR_FORBIDDEN",
            ));
        }
        let ru_norm = normalize_nfc_trim(ru_raw);
        let ru_len = scalar_len(&ru_norm);
        if ru_len == 0 || ru_len > MAX_CHOICE_LABEL_LEN {
            return Err(OnboardingError::invalid_request_field(
                "CHOICE_LABEL_LENGTH_INVALID",
                format!("{field_base}.label_i18n.ru"),
                "LENGTH_1_TO_100",
            ));
        }
        if !seen_ru_labels.insert(ru_norm.to_lowercase()) {
            return Err(OnboardingError::invalid_request_field(
                "CHOICE_LABEL_DUPLICATE",
                format!("{field_base}.label_i18n.ru"),
                "DUPLICATE",
            ));
        }

        let en_norm = match choice.label_i18n.as_ref().and_then(|l| l.en.as_deref()) {
            Some(en_raw) => {
                if contains_html_or_forbidden_control(en_raw) {
                    return Err(OnboardingError::invalid_request_field(
                        "CHOICE_LABEL_FORBIDDEN_CHARS",
                        format!("{field_base}.label_i18n.en"),
                        "HTML_OR_CONTROL_CHAR_FORBIDDEN",
                    ));
                }
                let trimmed = normalize_nfc_trim(en_raw);
                if trimmed.is_empty() {
                    None
                } else {
                    if scalar_len(&trimmed) > MAX_CHOICE_LABEL_LEN {
                        return Err(OnboardingError::invalid_request_field(
                            "CHOICE_LABEL_LENGTH_INVALID",
                            format!("{field_base}.label_i18n.en"),
                            "LENGTH_1_TO_100",
                        ));
                    }
                    if !seen_en_labels.insert(trimmed.to_lowercase()) {
                        return Err(OnboardingError::invalid_request_field(
                            "CHOICE_LABEL_DUPLICATE",
                            format!("{field_base}.label_i18n.en"),
                            "DUPLICATE",
                        ));
                    }
                    Some(trimmed)
                }
            }
            None => None,
        };

        let label_norm = normalize_nfc_trim(&choice.label);
        let canonical_label = if label_norm.is_empty() {
            ru_norm.clone()
        } else if scalar_len(&label_norm) > MAX_CHOICE_LABEL_LEN {
            return Err(OnboardingError::invalid_request_field(
                "CHOICE_LABEL_LENGTH_INVALID",
                format!("{field_base}.label"),
                "LENGTH_1_TO_100",
            ));
        } else {
            label_norm
        };

        normalized_choices.push(FormChoiceRecord {
            choice_id: choice.choice_id.clone(),
            label: canonical_label,
            kind: choice.kind,
            label_i18n: Some(LocalizedText {
                ru: ru_norm,
                en: en_norm,
            }),
        });
    }

    if unknown_count != 1 {
        return Err(OnboardingError::invalid_request_field(
            "CHOICES_UNKNOWN_COUNT_INVALID",
            "input.choices",
            "EXACT_ONE_UNKNOWN_REQUIRED",
        ));
    }
    if other_count != 1 {
        return Err(OnboardingError::invalid_request_field(
            "CHOICES_OTHER_COUNT_INVALID",
            "input.choices",
            "EXACT_ONE_OTHER_REQUIRED",
        ));
    }

    Ok(normalized_choices)
}

/// Validates a typed `SourceAnswer` against a frozen `FormVersionRecord`'s choices.
/// Enforces:
/// - `choice_id` exists in `choices`
/// - `other_text` is NFC+trimmed, empty -> `None`, `1..=120` scalars on `OTHER` only,
///   no HTML/control chars, and STRICTLY FORBIDDEN when selected choice is `KNOWN` or `UNKNOWN`.
pub fn validate_source_answer(
    answer: &SourceAnswer,
    choices: &[FormChoiceRecord],
) -> Result<SourceAnswer, OnboardingError> {
    if !is_valid_opaque_id(&answer.choice_id) {
        return Err(OnboardingError::invalid_request_field(
            "ANSWER_CHOICE_ID_INVALID",
            "input.answer.choice_id",
            "FORMAT",
        ));
    }
    let Some(choice) = choices.iter().find(|c| c.choice_id == answer.choice_id) else {
        return Err(OnboardingError::invalid_request_field(
            "ANSWER_CHOICE_NOT_FOUND",
            "input.answer.choice_id",
            "UNKNOWN_CHOICE_ID",
        ));
    };

    let normalized_other = match answer.other_text.as_deref() {
        Some(raw) => {
            if contains_html_or_forbidden_control(raw) {
                return Err(OnboardingError::invalid_request_field(
                    "OTHER_TEXT_FORBIDDEN_CHARS",
                    "input.answer.other_text",
                    "HTML_OR_CONTROL_CHAR_FORBIDDEN",
                ));
            }
            let norm = normalize_nfc_trim(raw);
            if norm.is_empty() {
                None
            } else {
                if choice.kind != ChoiceKind::Other {
                    return Err(OnboardingError::invalid_request_field(
                        "OTHER_TEXT_FORBIDDEN_FOR_KIND",
                        "input.answer.other_text",
                        "FORBIDDEN_UNLESS_OTHER",
                    ));
                }
                if scalar_len(&norm) > MAX_OTHER_TEXT_LEN {
                    return Err(OnboardingError::invalid_request_field(
                        "OTHER_TEXT_TOO_LONG",
                        "input.answer.other_text",
                        "MAX_LENGTH_120",
                    ));
                }
                Some(norm)
            }
        }
        None => None,
    };

    Ok(SourceAnswer {
        choice_id: choice.choice_id.clone(),
        other_text: normalized_other,
    })
}

/// Resolves localized text `(resolved_text, resolved_locale, locale_fallback)`.
pub fn resolve_localized_text(
    i18n: &LocalizedText,
    requested_locale: &str,
) -> (String, &'static str, bool) {
    if requested_locale.eq_ignore_ascii_case("en") {
        if let Some(en) = i18n.en.as_deref() {
            let trimmed = en.trim();
            if !trimmed.is_empty() {
                return (trimmed.to_owned(), "en", false);
            }
        }
        return (i18n.ru.clone(), "ru", true);
    }
    (i18n.ru.clone(), "ru", false)
}

/// Resolves a choice's localized display label according to `locale`.
pub fn resolve_choice_label(choice: &FormChoiceRecord, locale: &str) -> String {
    if let Some(ref i18n) = choice.label_i18n {
        if locale.eq_ignore_ascii_case("en") {
            if let Some(ref en) = i18n.en {
                let trimmed = en.trim();
                if !trimmed.is_empty() {
                    return trimmed.to_owned();
                }
            }
        }
        if !i18n.ru.trim().is_empty() {
            return i18n.ru.clone();
        }
    }
    choice.label.clone()
}

// ============================================================================
// Deterministic Synthetic DEV-27 Fixtures
// ============================================================================

fn default_alpha_choices() -> Vec<FormChoiceRecord> {
    vec![
        FormChoiceRecord {
            choice_id: "ch-telegram-channel".to_owned(),
            label: "Telegram-канал".to_owned(),
            kind: ChoiceKind::Known,
            label_i18n: Some(LocalizedText {
                ru: "Telegram-канал".to_owned(),
                en: Some("Telegram Channel".to_owned()),
            }),
        },
        FormChoiceRecord {
            choice_id: "ch-friend-referral".to_owned(),
            label: "Рекомендация участника".to_owned(),
            kind: ChoiceKind::Known,
            label_i18n: Some(LocalizedText {
                ru: "Рекомендация участника".to_owned(),
                en: Some("Member Referral".to_owned()),
            }),
        },
        FormChoiceRecord {
            choice_id: "ch-other".to_owned(),
            label: "Другой источник".to_owned(),
            kind: ChoiceKind::Other,
            label_i18n: Some(LocalizedText {
                ru: "Другой источник".to_owned(),
                en: Some("Other Source".to_owned()),
            }),
        },
        FormChoiceRecord {
            choice_id: "ch-unknown".to_owned(),
            label: "Затрудняюсь ответить".to_owned(),
            kind: ChoiceKind::Unknown,
            label_i18n: Some(LocalizedText {
                ru: "Затрудняюсь ответить".to_owned(),
                en: Some("Not sure / Prefer not to say".to_owned()),
            }),
        },
    ]
}

fn default_beta_choices() -> Vec<FormChoiceRecord> {
    vec![
        FormChoiceRecord {
            choice_id: "ch-beta-direct".to_owned(),
            label: "Прямое приглашение".to_owned(),
            kind: ChoiceKind::Known,
            label_i18n: Some(LocalizedText {
                ru: "Прямое приглашение".to_owned(),
                en: Some("Direct Invitation".to_owned()),
            }),
        },
        FormChoiceRecord {
            choice_id: "ch-beta-other".to_owned(),
            label: "Другое".to_owned(),
            kind: ChoiceKind::Other,
            label_i18n: Some(LocalizedText {
                ru: "Другое".to_owned(),
                en: Some("Other".to_owned()),
            }),
        },
        FormChoiceRecord {
            choice_id: "ch-beta-unknown".to_owned(),
            label: "Неизвестно".to_owned(),
            kind: ChoiceKind::Unknown,
            label_i18n: Some(LocalizedText {
                ru: "Неизвестно".to_owned(),
                en: Some("Unknown".to_owned()),
            }),
        },
    ]
}

/// Seeds deterministic DEV-27/DEV-28 communities, published v1 forms (`comm-alpha`,
/// `comm-beta`, `comm-analytics`, `comm-small`, `comm-empty`), unconfigured `comm-gamma`
/// under `proj-alpha`, tenant presentation records, explicit role-free capability grants
/// (with strict `SourceAggregateRead` vs `SourceAnswerRead` / `SubmissionPrivacyAgent`
/// separation), initial campaign mapping revisions, DEV-22 `PrivacyState::store_registry`
/// 5-lane initialization, and synthetic observed attribution route fixtures.
///
/// Returns `true` if `state.onboarding` was newly seeded or upgraded with DEV-28 fixtures.
pub(crate) fn ensure_synthetic_dev27_fixtures(state: &mut crate::mfa::MfaState) -> bool {
    if state.onboarding.communities.contains_key("comm-alpha")
        && state.onboarding.communities.contains_key("comm-analytics")
        && state.onboarding.communities.contains_key("comm-small")
        && state.onboarding.communities.contains_key("comm-empty")
    {
        return false;
    }

    crate::privacy::correction::ensure_store_registry_initialized(
        &mut state.privacy,
        DEV27_SEED_TS_SECS,
    );

    let ob = &mut state.onboarding;
    if ob.analytics_watermark_epoch == 0 {
        ob.analytics_watermark_epoch = 1;
        ob.analytics_watermark_at_secs = DEV27_SEED_TS_SECS;
        ob.last_recalc_reason = "INITIAL_SEED".to_owned();
    }
    if ob.suppression_policy.min_group_size == 0 {
        ob.suppression_policy = SuppressionPolicyConfig::default();
    }

    // 1. Tenant presentation defaults
    ob.tenant_presentation
        .entry("proj-alpha".to_owned())
        .or_insert_with(|| TenantPresentationState {
            tenant_id: "proj-alpha".to_owned(),
            locale: "ru".to_owned(),
            timezone: "UTC".to_owned(),
            version: 1,
            updated_at_secs: DEV27_SEED_TS_SECS,
        });
    ob.tenant_presentation
        .entry("proj-beta".to_owned())
        .or_insert_with(|| TenantPresentationState {
            tenant_id: "proj-beta".to_owned(),
            locale: "en".to_owned(),
            timezone: "UTC".to_owned(),
            version: 1,
            updated_at_secs: DEV27_SEED_TS_SECS,
        });

    // 2. comm-alpha (proj-alpha): PUBLISHED v1 form & rules (DEV-25/DEV-26 compatible)
    let alpha_ru = serialize_form_text(
        "Добро пожаловать в GENEZIS Alpha",
        "Заполните короткую анкету участника перед вступлением в сообщество.",
        "Откуда вы узнали о нашем сообществе?",
        "Соблюдайте правила сообщества и уважительное общение в чатах.",
    );
    let alpha_en = serialize_form_text(
        "Welcome to GENEZIS Alpha",
        "Please complete a short onboarding questionnaire before joining the community.",
        "How did you hear about our community?",
        "Respect community guidelines and server-verified onboarding rules.",
    );
    let alpha_i18n = LocalizedText {
        ru: alpha_ru.clone(),
        en: Some(alpha_en.clone()),
    };

    ob.communities
        .entry("comm-alpha".to_owned())
        .or_insert_with(|| CommunityConfigRecord {
            community_id: "comm-alpha".to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            primary_resource_id: Some("res-alpha-1".to_owned()),
            name: "GENEZIS Alpha Community".to_owned(),
            description: "Telegram community managed through server-enforced GENEZIS contracts."
                .to_owned(),
            default_locale: "ru".to_owned(),
            version: 1,
            current_form_id: Some("form-alpha-v1".to_owned()),
            current_form_version: Some(1),
            current_rules_version: Some(1),
            initial_space_policy_id: "isp-alpha".to_owned(),
            initial_space_policy_revision: 1,
            mandatory_rules_replacement: false,
            reentry_policy: ReentryPolicy::IfRulesChanged,
            updated_at_secs: DEV27_SEED_TS_SECS,
        });
    ob.forms
        .entry(OnboardingState::form_version_key("form-alpha-v1", 1))
        .or_insert_with(|| FormVersionRecord {
            form_id: "form-alpha-v1".to_owned(),
            community_id: "comm-alpha".to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            version: 1,
            state: FormVersionState::Published,
            rules_text: alpha_ru.clone(),
            rules_i18n: alpha_i18n.clone(),
            choices: default_alpha_choices(),
            rules_version: Some(1),
            created_at_secs: DEV27_SEED_TS_SECS,
            updated_at_secs: DEV27_SEED_TS_SECS,
            published_at_secs: Some(DEV27_SEED_TS_SECS),
            retired_at_secs: None,
        });
    ob.rules_versions
        .entry(OnboardingState::rules_version_key("comm-alpha", 1))
        .or_insert_with(|| RulesVersionRecord {
            community_id: "comm-alpha".to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            rules_version: 1,
            form_id: "form-alpha-v1".to_owned(),
            form_version: 1,
            rules_text: alpha_ru.clone(),
            rules_i18n: alpha_i18n.clone(),
            rules_body_ru: "Соблюдайте правила сообщества и уважительное общение в чатах."
                .to_owned(),
            rules_body_en: Some(
                "Respect community guidelines and server-verified onboarding rules.".to_owned(),
            ),
            published_at_secs: DEV27_SEED_TS_SECS,
        });

    // 3. comm-gamma (proj-alpha): UNCONFIGURED (no draft, no published form)
    ob.communities
        .entry("comm-gamma".to_owned())
        .or_insert_with(|| CommunityConfigRecord {
            community_id: "comm-gamma".to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            primary_resource_id: Some("res-alpha-1".to_owned()),
            name: "GENEZIS Staging Hub".to_owned(),
            description: "Community awaiting published onboarding rules.".to_owned(),
            default_locale: "ru".to_owned(),
            version: 1,
            current_form_id: None,
            current_form_version: None,
            current_rules_version: None,
            initial_space_policy_id: "isp-gamma".to_owned(),
            initial_space_policy_revision: 1,
            mandatory_rules_replacement: false,
            reentry_policy: ReentryPolicy::IfRulesChanged,
            updated_at_secs: DEV27_SEED_TS_SECS,
        });

    // 4. DEV-28 analytics & edge-cohort communities in proj-alpha:
    //    comm-analytics (10/7/4 + 1/3 control cohort), comm-small (suppression < 3),
    //    comm-empty (zero-denominator cohort).
    let dev28_comms = [
        (
            "comm-analytics",
            "GENEZIS Traffic Analytics Hub",
            "Community for live traffic attribution and cohort analytics verification.",
            "form-analytics-v1",
            "isp-analytics",
        ),
        (
            "comm-small",
            "GENEZIS Small Cohort Community",
            "Community validating small-group and complement suppression policy.",
            "form-small-v1",
            "isp-small",
        ),
        (
            "comm-empty",
            "GENEZIS Empty Cohort Community",
            "Community validating honest zero-denominator empty analytics display.",
            "form-empty-v1",
            "isp-empty",
        ),
    ];
    for (cid, name, desc, fid, isp_id) in dev28_comms {
        ob.communities
            .entry(cid.to_owned())
            .or_insert_with(|| CommunityConfigRecord {
                community_id: cid.to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                primary_resource_id: Some("res-alpha-1".to_owned()),
                name: name.to_owned(),
                description: desc.to_owned(),
                default_locale: "ru".to_owned(),
                version: 1,
                current_form_id: Some(fid.to_owned()),
                current_form_version: Some(1),
                current_rules_version: Some(1),
                initial_space_policy_id: isp_id.to_owned(),
                initial_space_policy_revision: 1,
                mandatory_rules_replacement: false,
                reentry_policy: ReentryPolicy::IfRulesChanged,
                updated_at_secs: DEV27_SEED_TS_SECS,
            });
        ob.forms
            .entry(OnboardingState::form_version_key(fid, 1))
            .or_insert_with(|| FormVersionRecord {
                form_id: fid.to_owned(),
                community_id: cid.to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                version: 1,
                state: FormVersionState::Published,
                rules_text: alpha_ru.clone(),
                rules_i18n: alpha_i18n.clone(),
                choices: default_alpha_choices(),
                rules_version: Some(1),
                created_at_secs: DEV27_SEED_TS_SECS,
                updated_at_secs: DEV27_SEED_TS_SECS,
                published_at_secs: Some(DEV27_SEED_TS_SECS),
                retired_at_secs: None,
            });
        ob.rules_versions
            .entry(OnboardingState::rules_version_key(cid, 1))
            .or_insert_with(|| RulesVersionRecord {
                community_id: cid.to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                rules_version: 1,
                form_id: fid.to_owned(),
                form_version: 1,
                rules_text: alpha_ru.clone(),
                rules_i18n: alpha_i18n.clone(),
                rules_body_ru: "Соблюдайте правила сообщества и уважительное общение в чатах."
                    .to_owned(),
                rules_body_en: Some(
                    "Respect community guidelines and server-verified onboarding rules.".to_owned(),
                ),
                published_at_secs: DEV27_SEED_TS_SECS,
            });
    }

    // 5. comm-beta (proj-beta): PUBLISHED v1 for cross-tenant isolation
    let beta_ru = serialize_form_text(
        "Вход в Foreign Tenant Beta",
        "Анкета изолированного внешнего проекта.",
        "Как вы получили доступ к Beta?",
        "Правила изолированного внешнего сообщества Beta.",
    );
    let beta_en = serialize_form_text(
        "Foreign Tenant Beta Onboarding",
        "Onboarding questionnaire for isolated foreign tenant Beta.",
        "How did you find Beta?",
        "Foreign tenant community rules.",
    );
    let beta_i18n = LocalizedText {
        ru: beta_ru.clone(),
        en: Some(beta_en),
    };

    ob.communities
        .entry("comm-beta".to_owned())
        .or_insert_with(|| CommunityConfigRecord {
            community_id: "comm-beta".to_owned(),
            tenant_id: "proj-beta".to_owned(),
            primary_resource_id: Some("res-beta-1".to_owned()),
            name: "Foreign Tenant Beta".to_owned(),
            description: "Isolated foreign tenant community.".to_owned(),
            default_locale: "en".to_owned(),
            version: 1,
            current_form_id: Some("form-beta-v1".to_owned()),
            current_form_version: Some(1),
            current_rules_version: Some(1),
            initial_space_policy_id: "isp-beta".to_owned(),
            initial_space_policy_revision: 1,
            mandatory_rules_replacement: false,
            reentry_policy: ReentryPolicy::IfRulesChanged,
            updated_at_secs: DEV27_SEED_TS_SECS,
        });
    ob.forms
        .entry(OnboardingState::form_version_key("form-beta-v1", 1))
        .or_insert_with(|| FormVersionRecord {
            form_id: "form-beta-v1".to_owned(),
            community_id: "comm-beta".to_owned(),
            tenant_id: "proj-beta".to_owned(),
            version: 1,
            state: FormVersionState::Published,
            rules_text: beta_ru.clone(),
            rules_i18n: beta_i18n.clone(),
            choices: default_beta_choices(),
            rules_version: Some(1),
            created_at_secs: DEV27_SEED_TS_SECS,
            updated_at_secs: DEV27_SEED_TS_SECS,
            published_at_secs: Some(DEV27_SEED_TS_SECS),
            retired_at_secs: None,
        });
    ob.rules_versions
        .entry(OnboardingState::rules_version_key("comm-beta", 1))
        .or_insert_with(|| RulesVersionRecord {
            community_id: "comm-beta".to_owned(),
            tenant_id: "proj-beta".to_owned(),
            rules_version: 1,
            form_id: "form-beta-v1".to_owned(),
            form_version: 1,
            rules_text: beta_ru,
            rules_i18n: beta_i18n,
            rules_body_ru: "Правила изолированного внешнего сообщества Beta.".to_owned(),
            rules_body_en: Some("Foreign tenant community rules.".to_owned()),
            published_at_secs: DEV27_SEED_TS_SECS,
        });

    // 6. Explicit role-free capability grants (role labels NEVER grant capabilities)
    //    Strict DEV-28 capability separation:
    //    - owner / owner_with_diag: aggregate analytics (`SourceAggregateRead`), NO personal `SourceAnswerRead`
    //    - analytics_only_admin: strictly `[HomeRead, SourceAggregateRead]`
    //    - privacy_agent: strictly `[HomeRead, SourceAnswerRead, SubmissionPrivacyAgent]`
    //    - applicant / applicant_2: `[HomeRead, OnboardingSelf, SubmissionSelf, SourceAnswerRead]` (own only)
    let owner_caps = [
        OnboardingCapability::HomeRead,
        OnboardingCapability::SettingsConfigure,
        OnboardingCapability::FormDraft,
        OnboardingCapability::FormPreview,
        OnboardingCapability::FormPublish,
        OnboardingCapability::FormConfigure,
        OnboardingCapability::OnboardingSelf,
        OnboardingCapability::SubmissionSelf,
        OnboardingCapability::SourceAggregateRead,
    ];
    let admin_caps = [
        OnboardingCapability::HomeRead,
        OnboardingCapability::FormDraft,
        OnboardingCapability::FormPreview,
        OnboardingCapability::FormConfigure,
    ];
    let analyst_caps = [
        OnboardingCapability::HomeRead,
        OnboardingCapability::SourceAggregateRead,
    ];
    let privacy_agent_caps = [
        OnboardingCapability::HomeRead,
        OnboardingCapability::SourceAnswerRead,
        OnboardingCapability::SubmissionPrivacyAgent,
    ];
    let applicant_caps = [
        OnboardingCapability::HomeRead,
        OnboardingCapability::OnboardingSelf,
        OnboardingCapability::SubmissionSelf,
        OnboardingCapability::SourceAnswerRead,
    ];
    let member_caps = [OnboardingCapability::HomeRead];

    for comm in [
        "comm-alpha",
        "comm-gamma",
        "comm-analytics",
        "comm-small",
        "comm-empty",
    ] {
        grant_capabilities(ob, "proj-alpha", comm, "subj-dev25-owner", &owner_caps);
        grant_capabilities(ob, "proj-alpha", comm, "subj-dev25-owner-diag", &owner_caps);
        grant_capabilities(ob, "proj-alpha", comm, "subj-dev25-admin", &admin_caps);
        grant_capabilities(
            ob,
            "proj-alpha",
            comm,
            SUBJECT_ANALYTICS_ADMIN,
            &analyst_caps,
        );
        grant_capabilities(
            ob,
            "proj-alpha",
            comm,
            SUBJECT_PRIVACY_AGENT,
            &privacy_agent_caps,
        );
        grant_capabilities(
            ob,
            "proj-alpha",
            comm,
            "subj-dev25-applicant",
            &applicant_caps,
        );
        grant_capabilities(ob, "proj-alpha", comm, SUBJECT_APPLICANT_2, &applicant_caps);
        grant_capabilities(ob, "proj-alpha", comm, "subj-dev25-member", &member_caps);
    }

    // Foreign owner isolated strictly to (proj-beta, comm-beta)
    grant_capabilities(ob, "proj-beta", "comm-beta", "subj-dev25-foreign", &owner_caps);

    // 7. Initial synthetic campaign mapping revisions (DEV-28)
    let gamma_map_key = OnboardingState::campaign_mapping_key("map-gamma", 1);
    ob.campaign_mappings
        .entry(gamma_map_key)
        .or_insert_with(|| CampaignMappingRevisionRecord {
            mapping_id: "map-gamma".to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-gamma".to_owned(),
            revision: 1,
            bundle_sha256: "dev28-seed-map-gamma-r1".to_owned(),
            effective_at_secs: DEV27_SEED_TS_SECS,
            config_version: 1,
            active: true,
            routes: vec![CampaignRouteRule {
                route_fingerprint: "fp-invite-gamma-synth-01".to_owned(),
                observed_invite: "invite-gamma-synth-01".to_owned(),
                campaign_id: "camp-gamma-synth-01".to_owned(),
                category_tag: "telegram_channel".to_owned(),
            }],
            created_at_secs: DEV27_SEED_TS_SECS,
        });
    ob.active_campaign_mapping_refs
        .entry("comm-gamma".to_owned())
        .or_insert_with(|| ActiveCampaignMappingRef {
            mapping_id: "map-gamma".to_owned(),
            revision: 1,
            bundle_sha256: "dev28-seed-map-gamma-r1".to_owned(),
            activated_at_secs: DEV27_SEED_TS_SECS,
        });

    let analytics_map_key = OnboardingState::campaign_mapping_key("map-analytics", 1);
    ob.campaign_mappings
        .entry(analytics_map_key)
        .or_insert_with(|| CampaignMappingRevisionRecord {
            mapping_id: "map-analytics".to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-analytics".to_owned(),
            revision: 1,
            bundle_sha256: "dev28-seed-map-analytics-r1".to_owned(),
            effective_at_secs: DEV27_SEED_TS_SECS,
            config_version: 1,
            active: true,
            routes: vec![
                CampaignRouteRule {
                    route_fingerprint: "fp-invite-analytics-tg".to_owned(),
                    observed_invite: "invite-analytics-tg".to_owned(),
                    campaign_id: "camp-analytics-tg".to_owned(),
                    category_tag: "telegram_channel".to_owned(),
                },
                CampaignRouteRule {
                    route_fingerprint: "fp-invite-analytics-ref".to_owned(),
                    observed_invite: "invite-analytics-ref".to_owned(),
                    campaign_id: "camp-analytics-ref".to_owned(),
                    category_tag: "member_referral".to_owned(),
                },
            ],
            created_at_secs: DEV27_SEED_TS_SECS,
        });
    ob.active_campaign_mapping_refs
        .entry("comm-analytics".to_owned())
        .or_insert_with(|| ActiveCampaignMappingRef {
            mapping_id: "map-analytics".to_owned(),
            revision: 1,
            bundle_sha256: "dev28-seed-map-analytics-r1".to_owned(),
            activated_at_secs: DEV27_SEED_TS_SECS,
        });

    // 8. Synthetic observed attribution route fixtures
    // comm-gamma (applicant): deterministic observed invite & campaign
    // comm-alpha: deliberately absent (no entry -> observed fields remain None / UNKNOWN)
    ob.observed_routes
        .entry(OnboardingState::observed_route_key(
            "comm-gamma",
            Some("subj-dev25-applicant"),
        ))
        .or_insert_with(|| SyntheticObservedRoute {
            community_id: "comm-gamma".to_owned(),
            subject_id: Some("subj-dev25-applicant".to_owned()),
            observed_invite: Some("invite-gamma-synth-01".to_owned()),
            campaign_id: Some("camp-gamma-synth-01".to_owned()),
            campaign_revision: Some(1),
            observed_synthetic: true,
        });

    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nfc_normalization_composes_cyrillic_and_latin_and_trims() {
        // Cyrillic й (и + U+0306) and ё (е + U+0308)
        let raw = "  Приве\u{0308}т и\u{0306} Е\u{0308}лка И\u{0306}  ";
        assert_eq!(normalize_nfc_trim(raw), "Привёт й Ёлка Й");

        // Latin café (e + U+0301) and CRLF normalization
        let latin = "\t cafe\u{0301}\r\nline2  ";
        assert_eq!(normalize_nfc_trim(latin), "café\nline2");
    }

    #[test]
    fn html_and_control_chars_rejected_while_newline_allowed() {
        assert!(!contains_html_or_forbidden_control("Line 1\nLine 2"));
        assert!(contains_html_or_forbidden_control("<b>bold</b>"));
        assert!(contains_html_or_forbidden_control("bad <tag"));
        assert!(contains_html_or_forbidden_control("bad >tag"));
        assert!(contains_html_or_forbidden_control("bad\u{0007}bell"));
        assert!(contains_html_or_forbidden_control("bad\u{0000}nul"));
    }

    #[test]
    fn form_text_four_paragraph_validation_enforces_structure_and_bounds() {
        let valid_ru = serialize_form_text("Заголовок", "Вступление", "Вопрос?", "Правила.");
        let valid_en = serialize_form_text("Heading", "Intro text", "Question?", "Rules body.");
        let (ru, en) = parse_and_validate_form_text(&valid_ru, Some(&valid_en))
            .expect("valid 4-paragraph form text");
        assert_eq!(ru.heading, "Заголовок");
        assert_eq!(ru.rules_body, "Правила.");
        assert_eq!(en.as_ref().map(|e| e.question.as_str()), Some("Question?"));

        // Missing 4th paragraph rejected
        let missing = "Heading\n\nIntro\n\nQuestion";
        let err = parse_single_locale_form_text(missing, "input.rules_i18n.ru")
            .expect_err("3 paragraphs must fail");
        assert_eq!(err.status, 400);
        assert_eq!(err.code, "INVALID_REQUEST");

        // Heading > 100 scalars rejected
        let long_h = "я".repeat(101);
        let over_h = serialize_form_text(&long_h, "Intro", "Question", "Rules");
        let err_h = parse_single_locale_form_text(&over_h, "input.rules_i18n.ru")
            .expect_err("heading > 100 must fail");
        assert_eq!(err_h.status, 400);
        assert_eq!(err_h.field_errors[0].field, "input.rules_i18n.ru.heading");

        // Total > 2048 scalars rejected
        let long_rules = "r".repeat(2050);
        let over_total = serialize_form_text("H", "I", "Q", &long_rules);
        assert!(parse_single_locale_form_text(&over_total, "input.rules_i18n.ru").is_err());
    }

    #[test]
    fn choice_validation_enforces_exact_one_unknown_one_other_and_unique_nfc_labels() {
        let valid = default_alpha_choices();
        let validated = validate_choices(&valid).expect("default alpha choices valid");
        assert_eq!(validated.len(), 4);

        // Missing OTHER must fail
        let mut no_other = default_alpha_choices();
        no_other.retain(|c| c.kind != ChoiceKind::Other);
        assert!(validate_choices(&no_other).is_err());

        // Duplicate normalized NFC label must fail (и + U+0306 == й)
        let dup_nfc = vec![
            FormChoiceRecord {
                choice_id: "c1".to_owned(),
                label: "Свой".to_owned(),
                kind: ChoiceKind::Other,
                label_i18n: Some(LocalizedText {
                    ru: "Свой".to_owned(),
                    en: Some("Other".to_owned()),
                }),
            },
            FormChoiceRecord {
                choice_id: "c2".to_owned(),
                label: "Свои\u{0306}".to_owned(),
                kind: ChoiceKind::Unknown,
                label_i18n: Some(LocalizedText {
                    ru: "Свои\u{0306}".to_owned(),
                    en: Some("Unknown".to_owned()),
                }),
            },
        ];
        let dup_err = validate_choices(&dup_nfc).expect_err("NFC duplicate label must fail");
        assert_eq!(dup_err.detail_code, "CHOICE_LABEL_DUPLICATE");
    }

    #[test]
    fn source_answer_validation_forbids_other_text_on_known_or_unknown() {
        let choices = default_alpha_choices();

        // OTHER with valid other_text succeeds
        let ok = validate_source_answer(
            &SourceAnswer {
                choice_id: "ch-other".to_owned(),
                other_text: Some("  Блог и\u{0306}з поиска  ".to_owned()),
            },
            &choices,
        )
        .expect("OTHER with text allowed");
        assert_eq!(ok.other_text.as_deref(), Some("Блог йз поиска"));

        // KNOWN with non-empty other_text MUST fail
        let bad_known = validate_source_answer(
            &SourceAnswer {
                choice_id: "ch-telegram-channel".to_owned(),
                other_text: Some("extra".to_owned()),
            },
            &choices,
        )
        .expect_err("other_text forbidden on KNOWN");
        assert_eq!(bad_known.detail_code, "OTHER_TEXT_FORBIDDEN_FOR_KIND");

        // KNOWN with whitespace-only other_text normalizes to None
        let ok_empty = validate_source_answer(
            &SourceAnswer {
                choice_id: "ch-telegram-channel".to_owned(),
                other_text: Some("   ".to_owned()),
            },
            &choices,
        )
        .expect("empty other_text normalizes to None");
        assert!(ok_empty.other_text.is_none());

        // OTHER with > 120 scalars fails
        let too_long = validate_source_answer(
            &SourceAnswer {
                choice_id: "ch-other".to_owned(),
                other_text: Some("a".repeat(121)),
            },
            &choices,
        )
        .expect_err("> 120 scalars must fail");
        assert_eq!(too_long.detail_code, "OTHER_TEXT_TOO_LONG");
    }

    #[test]
    fn synthetic_fixtures_seed_idempotently_with_role_free_grants_and_isolation() {
        let mut mfa = crate::mfa::MfaState::default();
        assert!(ensure_synthetic_dev27_fixtures(&mut mfa));
        assert!(!ensure_synthetic_dev27_fixtures(&mut mfa));

        let ob = &mfa.onboarding;
        assert!(ob.communities["comm-alpha"].is_published());
        assert!(!ob.communities["comm-gamma"].is_published());
        assert_eq!(ob.communities["comm-gamma"].tenant_id, "proj-alpha");
        assert!(ob.communities["comm-beta"].is_published());

        // Owner has FormPublish & SettingsConfigure on comm-gamma
        assert!(has_capability(
            ob,
            "subj-dev25-owner",
            "proj-alpha",
            "comm-gamma",
            OnboardingCapability::FormPublish,
        ));
        assert!(has_capability(
            ob,
            "subj-dev25-owner",
            "proj-alpha",
            "comm-gamma",
            OnboardingCapability::SettingsConfigure,
        ));

        // Admin has FormDraft/FormPreview/FormConfigure but NOT FormPublish or SettingsConfigure
        assert!(has_capability(
            ob,
            "subj-dev25-admin",
            "proj-alpha",
            "comm-gamma",
            OnboardingCapability::FormDraft,
        ));
        assert!(!has_capability(
            ob,
            "subj-dev25-admin",
            "proj-alpha",
            "comm-gamma",
            OnboardingCapability::FormPublish,
        ));
        assert!(!has_capability(
            ob,
            "subj-dev25-admin",
            "proj-alpha",
            "comm-gamma",
            OnboardingCapability::SettingsConfigure,
        ));

        // Foreign owner has ZERO capabilities on proj-alpha
        assert!(!has_capability(
            ob,
            "subj-dev25-foreign",
            "proj-alpha",
            "comm-alpha",
            OnboardingCapability::HomeRead,
        ));
        assert!(has_capability(
            ob,
            "subj-dev25-foreign",
            "proj-beta",
            "comm-beta",
            OnboardingCapability::FormPublish,
        ));

        // Synthetic observed route exists for applicant on comm-gamma, absent on comm-alpha
        let route = ob
            .lookup_observed_route("comm-gamma", "subj-dev25-applicant")
            .expect("comm-gamma route");
        assert_eq!(route.observed_invite.as_deref(), Some("invite-gamma-synth-01"));
        assert!(route.observed_synthetic);
        assert!(ob
            .lookup_observed_route("comm-alpha", "subj-dev25-applicant")
            .is_none());
    }

    #[test]
    fn dev28_fixtures_seed_analytics_communities_privacy_registry_and_capability_separation() {
        let mut mfa = crate::mfa::MfaState::default();
        assert!(ensure_synthetic_dev27_fixtures(&mut mfa));
        assert!(!ensure_synthetic_dev27_fixtures(&mut mfa));

        assert_eq!(mfa.privacy.store_registry.generations.len(), 5);
        let ob = &mfa.onboarding;
        assert!(ob.communities["comm-analytics"].is_published());
        assert!(ob.communities["comm-small"].is_published());
        assert!(ob.communities["comm-empty"].is_published());
        assert_eq!(ob.suppression_policy.min_group_size, DEFAULT_MIN_GROUP_SIZE);
        assert!(ob.active_campaign_mapping_refs.contains_key("comm-analytics"));

        // analytics_only_admin has SourceAggregateRead ONLY (NO SourceAnswerRead, NO SubmissionPrivacyAgent)
        assert!(has_capability(
            ob,
            SUBJECT_ANALYTICS_ADMIN,
            "proj-alpha",
            "comm-analytics",
            OnboardingCapability::SourceAggregateRead,
        ));
        assert!(!has_capability(
            ob,
            SUBJECT_ANALYTICS_ADMIN,
            "proj-alpha",
            "comm-analytics",
            OnboardingCapability::SourceAnswerRead,
        ));
        assert!(!has_capability(
            ob,
            SUBJECT_ANALYTICS_ADMIN,
            "proj-alpha",
            "comm-analytics",
            OnboardingCapability::SubmissionPrivacyAgent,
        ));

        // privacy_agent has SourceAnswerRead + SubmissionPrivacyAgent (NO SourceAggregateRead)
        assert!(has_capability(
            ob,
            SUBJECT_PRIVACY_AGENT,
            "proj-alpha",
            "comm-gamma",
            OnboardingCapability::SourceAnswerRead,
        ));
        assert!(has_capability(
            ob,
            SUBJECT_PRIVACY_AGENT,
            "proj-alpha",
            "comm-gamma",
            OnboardingCapability::SubmissionPrivacyAgent,
        ));
        assert!(!has_capability(
            ob,
            SUBJECT_PRIVACY_AGENT,
            "proj-alpha",
            "comm-gamma",
            OnboardingCapability::SourceAggregateRead,
        ));

        // owner has SourceAggregateRead and NOT personal SourceAnswerRead
        assert!(has_capability(
            ob,
            "subj-dev25-owner",
            "proj-alpha",
            "comm-analytics",
            OnboardingCapability::SourceAggregateRead,
        ));
        assert!(!has_capability(
            ob,
            "subj-dev25-owner",
            "proj-alpha",
            "comm-analytics",
            OnboardingCapability::SourceAnswerRead,
        ));
    }
}

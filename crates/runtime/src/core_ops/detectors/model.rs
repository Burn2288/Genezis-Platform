//! DEV-35 Wave 1 (S1): Authoritative Automated Moderation Detectors & Newcomer/Raid
//! Protection domain model persisted inside `MfaState::detectors`.
//!
//! Security & architectural invariants:
//! - Strictly fail-closed: role labels NEVER grant capabilities; every action checks
//!   explicit `DetectorsState::capabilities` (and live `AuthorityState` revocation).
//! - `MessageDedupRecord` and `FloodWindowRecord` NEVER store raw message text (only
//!   SHA-256 hex digest `message_text_hash`).
//! - Localized `ANTI_PROFANITY` policies (`RU` and `EN`) keep raw prohibited tokens
//!   isolated per policy locale and NEVER auto-translate when UI locale changes.
//! - Uses caller-supplied UTC `now_secs` / `now_ms` only; zero ambient `Utc::now()` / `Local::now()`.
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

pub const DEV35_SEED_TS_SECS: i64 = 1_797_200_000;
pub const MAX_DETECTOR_OPAQUE_ID_LEN: usize = 128;
pub const MAX_DETECTOR_TEXT_LEN: usize = 2048;

pub const DEFAULT_FLOOD_WINDOW_MS: i64 = 10_000;
pub const DEFAULT_FLOOD_THRESHOLD: u64 = 5;
pub const DEFAULT_FLOOD_MAX_ITEMS: usize = 128;
pub const DEFAULT_NOTICE_COOLDOWN_SECS: i64 = 86_400;
pub const DEFAULT_NOTICE_COOLDOWN_MS: i64 = 86_400_000;

pub const DEFAULT_PROTECTION_DURATION_SECS: i64 = 900;
pub const MIN_PROTECTION_DURATION_SECS: i64 = 60;
pub const MAX_PROTECTION_DURATION_SECS: i64 = 3_600;
pub const DEFAULT_PROTECTION_MAX_PER_MIN: u64 = 100;
pub const DEFAULT_PROTECTION_MAX_TOTAL: u64 = 1_000;

pub const POLICY_ALPHA_SPAM_ID: &str = "pol-alpha-spam";
pub const POLICY_ALPHA_PROFANITY_RU_ID: &str = "pol-alpha-profanity-ru";
pub const POLICY_ALPHA_PROFANITY_EN_ID: &str = "pol-alpha-profanity-en";
pub const POLICY_ALPHA_FLOOD_ID: &str = "pol-alpha-flood";
pub const POLICY_ALPHA_PROTECTION_ID: &str = "pol-alpha-protection";

pub const POLICY_BETA_SPAM_ID: &str = "pol-beta-spam";
pub const POLICY_BETA_PROFANITY_RU_ID: &str = "pol-beta-profanity-ru";
pub const POLICY_BETA_PROFANITY_EN_ID: &str = "pol-beta-profanity-en";
pub const POLICY_BETA_FLOOD_ID: &str = "pol-beta-flood";
pub const POLICY_BETA_PROTECTION_ID: &str = "pol-beta-protection";

pub const NON_CLAIM_NOTICE_EN: &str =
    "Bounded observed-only protection: does not detect all inflated/bought bots or perform general URL classification.";

// ============================================================================
// Closed Error Model (`common.schema.json#/$defs/Error`)
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DetectorsFieldError {
    pub field: String,
    pub reason: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DetectorsError {
    pub status: u16,
    pub code: &'static str,
    pub detail_code: &'static str,
    pub retryable: bool,
    pub field_errors: Vec<DetectorsFieldError>,
}

impl DetectorsError {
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
            field_errors: vec![DetectorsFieldError {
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

    pub const fn clock_unsafe(detail: &'static str) -> Self {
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
            "corr-detectors"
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

impl fmt::Display for DetectorsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DETECTORS:{}:{}", self.code, self.detail_code)
    }
}

impl Error for DetectorsError {}

// ============================================================================
// Domain Enums & Role-Free Capabilities
// ============================================================================

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
pub enum DetectorCapability {
    DetectorsRead,
    DetectorsEvaluate,
    DetectorsReview,
    DetectorsPolicyManage,
    DetectorsProtectionManage,
}

impl DetectorCapability {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::DetectorsRead => "detectors.read",
            Self::DetectorsEvaluate => "detectors.evaluate",
            Self::DetectorsReview => "detectors.review",
            Self::DetectorsPolicyManage => "detectors.policy.manage",
            Self::DetectorsProtectionManage => "detectors.protection.manage",
        }
    }

    pub const ALL: [DetectorCapability; 5] = [
        Self::DetectorsRead,
        Self::DetectorsEvaluate,
        Self::DetectorsReview,
        Self::DetectorsPolicyManage,
        Self::DetectorsProtectionManage,
    ];
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DetectorPolicyKind {
    #[default]
    AntiSpam,
    AntiProfanity,
}

impl DetectorPolicyKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AntiSpam => "ANTI_SPAM",
            Self::AntiProfanity => "ANTI_PROFANITY",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PolicyLocale {
    #[default]
    Ru,
    En,
}

impl PolicyLocale {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ru => "RU",
            Self::En => "EN",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EvaluationOutcomeState {
    #[default]
    NoMatch,
    Match,
    Stopped,
}

impl EvaluationOutcomeState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NoMatch => "NO_MATCH",
            Self::Match => "MATCH",
            Self::Stopped => "STOPPED",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProtectionModeState {
    #[default]
    Inactive,
    Active,
    Stopped,
    Expired,
}

impl ProtectionModeState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Inactive => "INACTIVE",
            Self::Active => "ACTIVE",
            Self::Stopped => "STOPPED",
            Self::Expired => "EXPIRED",
        }
    }

    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Stopped | Self::Expired)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProtectionReasonCode {
    #[default]
    ManualRaid,
    NewcomerReview,
}

impl ProtectionReasonCode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ManualRaid => "MANUAL_RAID",
            Self::NewcomerReview => "NEWCOMER_REVIEW",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProtectionCoverage {
    #[default]
    ObservedOnly,
    Limited,
}

impl ProtectionCoverage {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ObservedOnly => "OBSERVED_ONLY",
            Self::Limited => "LIMITED",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReviewItemDecision {
    #[default]
    Pending,
    Confirmed,
    FalsePositive,
}

impl ReviewItemDecision {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "PENDING",
            Self::Confirmed => "CONFIRMED",
            Self::FalsePositive => "FALSE_POSITIVE",
        }
    }
}

// ============================================================================
// Persisted Policies & Runtime Records (`MfaState::detectors`)
// ============================================================================

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AntiSpamPolicyRecord {
    pub policy_id: String,
    pub version: u64,
    pub tenant_id: String,
    pub community_id: String,
    pub resource_id: String,
    pub denied_links: Vec<String>,
    pub text_exceptions: Vec<String>,
    pub subject_allowlist: Vec<String>,
    pub action_intent: String,
    pub updated_at_secs: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AntiProfanityPolicyRecord {
    pub policy_id: String,
    pub version: u64,
    pub tenant_id: String,
    pub community_id: String,
    pub resource_id: String,
    pub policy_locale: PolicyLocale,
    pub prohibited_tokens: Vec<String>,
    pub quoted_context_exempt: bool,
    pub action_intent: String,
    pub updated_at_secs: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AntiFloodPolicyRecord {
    pub policy_id: String,
    pub version: u64,
    pub tenant_id: String,
    pub community_id: String,
    pub resource_id: String,
    pub window_ms: i64,
    pub threshold: u64,
    pub max_items: usize,
    pub notice_cooldown_seconds: i64,
    pub updated_at_secs: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProtectionPolicyRecord {
    pub policy_id: String,
    pub version: u64,
    pub tenant_id: String,
    pub community_id: String,
    pub resource_id: String,
    pub default_duration_seconds: i64,
    pub min_duration_seconds: i64,
    pub max_duration_seconds: i64,
    pub max_facts_per_minute: u64,
    pub max_facts_total: u64,
    pub updated_at_secs: i64,
}

/// Sliding-window observation item — strictly stores ONLY `provider_message_key` and
/// SHA-256 `message_text_hash` (NEVER raw `message_text`).
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FloodWindowItem {
    pub provider_message_key: String,
    pub message_text_hash: String,
    pub first_received_at_ms: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FloodWindowRecord {
    pub window_key: String,
    pub tenant_id: String,
    pub community_id: String,
    pub resource_id: String,
    pub subject_id: String,
    pub binding_epoch: u64,
    pub watermark_at_ms: i64,
    pub threshold_active: bool,
    pub episode_version: u64,
    #[serde(default)]
    pub items: Vec<FloodWindowItem>,
}

/// Message deduplication record — strictly stores SHA-256 `message_text_hash`, NEVER raw text.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MessageDedupRecord {
    pub dedup_key: String,
    pub tenant_id: String,
    pub resource_id: String,
    pub subject_id: String,
    pub binding_epoch: u64,
    pub provider_message_key: String,
    pub message_text_hash: String,
    pub first_received_at_ms: i64,
    pub cached_fact_id: String,
    pub cached_fact_kind: String,
    pub cached_count: u64,
    pub cached_episode_version: u64,
    pub cached_notification_eligible: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cached_next_eligible_at_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cached_review_item_id: Option<String>,
}

/// Rolling 86_400s UTC suppression state (`notice_kind`: `"FLOOD"` or `"PROTECTION"`).
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SuppressionStateRecord {
    pub suppression_key: String,
    pub tenant_id: String,
    pub community_id: String,
    pub subject_id: String,
    pub notice_kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_accepted_at_ms: Option<i64>,
    pub next_eligible_at_ms: i64,
    pub suppressed_count: u64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProtectionModeRecord {
    pub mode_id: String,
    pub version: u64,
    pub generation: u64,
    pub tenant_id: String,
    pub community_id: String,
    pub resource_id: String,
    pub state: ProtectionModeState,
    pub reason_code: ProtectionReasonCode,
    pub coverage: ProtectionCoverage,
    pub activated_at_ms: i64,
    pub expires_at_ms: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stopped_at_ms: Option<i64>,
    pub facts_emitted_total: u64,
    pub minute_bucket: i64,
    pub facts_emitted_in_minute: u64,
    pub activated_by: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stopped_by: Option<String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NewcomerEpisodeRecord {
    pub episode_key: String,
    pub tenant_id: String,
    pub community_id: String,
    pub resource_id: String,
    pub subject_id: String,
    pub history_known: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_provider_join_event_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_join_at_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub newcomer_until_ms: Option<i64>,
    #[serde(default)]
    pub seen_join_event_keys: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_review_mode_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_review_item_id: Option<String>,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DetectorReviewItemRecord {
    pub review_item_id: String,
    pub version: u64,
    pub tenant_id: String,
    pub community_id: String,
    pub resource_id: String,
    pub subject_id: String,
    pub source_kind: String,
    pub policy_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy_locale: Option<PolicyLocale>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matched_token_or_domain: Option<String>,
    pub action_intent: String,
    pub decision: ReviewItemDecision,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decided_by: Option<String>,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RuleEvaluationRecord {
    pub evaluation_id: String,
    pub tenant_id: String,
    pub resource_id: String,
    pub subject_id: String,
    pub event_id: String,
    pub policy_kind: DetectorPolicyKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy_locale: Option<PolicyLocale>,
    pub state: EvaluationOutcomeState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exemption_reason: Option<String>,
    pub matched_rule_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matched_token_or_domain: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_intent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_item_id: Option<String>,
    pub evaluated_at_ms: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DetectorAuditEntry {
    pub id: String,
    pub at_secs: i64,
    pub tenant_id: String,
    pub resource_id: String,
    pub actor_id: String,
    pub command_id: String,
    pub target_id: String,
    pub outcome_state: String,
    pub summary: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DetectorCommitReceipt {
    pub receipt_id: String,
    pub command_id: String,
    pub subject_id: String,
    pub tenant_id: String,
    pub target_id: String,
    pub version: u64,
    pub correlation_id: String,
    pub recorded_at_secs: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DetectorIdempotencyRecord {
    pub command_id: String,
    pub subject_id: String,
    pub payload_sha256: String,
    pub response: Value,
    pub recorded_at_secs: i64,
}

// ============================================================================
// Authoritative Persisted Aggregate (`MfaState::detectors`)
// ============================================================================

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DetectorsState {
    #[serde(default, skip_serializing_if="BTreeMap::is_empty")]
    pub(crate) shields: BTreeMap<String, super::shields::Group>,
    /// Aggregate CAS version (1 after initial seed; incremented on every durable mutation).
    pub version: u64,
    /// Keyed by `resource_id`.
    pub anti_spam_policies: BTreeMap<String, AntiSpamPolicyRecord>,
    /// Keyed by `"{resource_id}|{RU|EN}"`.
    pub anti_profanity_policies: BTreeMap<String, AntiProfanityPolicyRecord>,
    /// Keyed by `resource_id`.
    pub flood_policy: BTreeMap<String, AntiFloodPolicyRecord>,
    /// Keyed by `resource_id`.
    pub protection_policy: BTreeMap<String, ProtectionPolicyRecord>,
    /// Keyed by `"{tenant_id}|{resource_id}|{subject_id}"` (NEVER stores raw message text).
    pub flood_windows: BTreeMap<String, FloodWindowRecord>,
    /// Keyed by `"{tenant_id}|{resource_id}|{binding_epoch}|{provider_message_key}"` (NEVER stores raw message text).
    pub message_dedup: BTreeMap<String, MessageDedupRecord>,
    /// Keyed by `"{tenant_id}|{community_id}|{subject_id}|{notice_kind}"`.
    pub suppression_states: BTreeMap<String, SuppressionStateRecord>,
    /// Current/latest protection mode keyed by `resource_id`.
    pub protection_modes: BTreeMap<String, ProtectionModeRecord>,
    /// Append-only history of protection mode activations/transitions.
    pub protection_history: Vec<ProtectionModeRecord>,
    /// Keyed by `"{tenant_id}|{resource_id}|{subject_id}"`.
    pub newcomer_episodes: BTreeMap<String, NewcomerEpisodeRecord>,
    /// Keyed by `review_item_id`.
    pub review_items: BTreeMap<String, DetectorReviewItemRecord>,
    /// Keyed by `evaluation_id`.
    pub rule_evaluations: BTreeMap<String, RuleEvaluationRecord>,
    /// Explicit role-free capability grants keyed by `"{tenant_id}|{subject_id}"`.
    pub capabilities: BTreeMap<String, BTreeSet<DetectorCapability>>,
    /// Keyed by `"{command_id}:{subject_id}:{idempotency_key}"`.
    pub idempotency: BTreeMap<String, DetectorIdempotencyRecord>,
    pub commit_receipts: Vec<DetectorCommitReceipt>,
    pub audit_log: Vec<DetectorAuditEntry>,
    pub next_seq: u64,
}

impl DetectorsState {
    pub fn alloc_seq(&mut self) -> u64 {
        self.next_seq = self.next_seq.saturating_add(1);
        self.next_seq
    }

    pub fn cap_key(tenant_id: &str, subject_id: &str) -> String {
        format!("{tenant_id}|{subject_id}")
    }

    pub fn profanity_key(resource_id: &str, locale: PolicyLocale) -> String {
        format!("{resource_id}|{}", locale.as_str())
    }

    pub fn flood_window_key(tenant_id: &str, resource_id: &str, subject_id: &str) -> String {
        format!("{tenant_id}|{resource_id}|{subject_id}")
    }

    pub fn message_dedup_key(
        tenant_id: &str,
        resource_id: &str,
        binding_epoch: u64,
        provider_message_key: &str,
    ) -> String {
        format!("{tenant_id}|{resource_id}|{binding_epoch}|{provider_message_key}")
    }

    pub fn suppression_key(
        tenant_id: &str,
        community_id: &str,
        subject_id: &str,
        notice_kind: &str,
    ) -> String {
        format!("{tenant_id}|{community_id}|{subject_id}|{notice_kind}")
    }

    pub fn newcomer_key(tenant_id: &str, resource_id: &str, subject_id: &str) -> String {
        format!("{tenant_id}|{resource_id}|{subject_id}")
    }

    pub fn idempotency_key(command_id: &str, subject_id: &str, key: &str) -> String {
        format!("{command_id}:{subject_id}:{key}")
    }

    pub fn has_capability(
        &self,
        tenant_id: &str,
        subject_id: &str,
        cap: DetectorCapability,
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
        caps: &[DetectorCapability],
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
        cap: DetectorCapability,
    ) {
        let key = Self::cap_key(tenant_id, subject_id);
        if let Some(set) = self.capabilities.get_mut(&key) {
            set.remove(&cap);
        }
    }

    /// Idempotently seeds deterministic DEV-35 policies and role-free capabilities
    /// for `proj-alpha` (`res-alpha-1`) and isolated `proj-beta` (`res-beta-1`).
    /// Returns `true` if `self` was newly seeded.
    pub fn seed_synthetic_dev35(&mut self, now_secs: i64) -> bool {
        if self.anti_spam_policies.contains_key(RESOURCE_ALPHA_PRIMARY)
            && self.anti_spam_policies.contains_key(RESOURCE_BETA_PRIMARY)
        {
            return false;
        }

        let ts = if now_secs > 0 {
            now_secs
        } else {
            DEV35_SEED_TS_SECS
        };
        if self.version == 0 {
            self.version = 1;
        }

        // 1. Role-free capabilities:
        // - proj-alpha: owner, owner_diag, admin -> ALL 5 capabilities
        // - proj-alpha: mod -> [DetectorsRead, DetectorsEvaluate, DetectorsReview] ONLY
        // - proj-alpha: member, applicant, applicant_2 -> NONE
        // - proj-beta: foreign_owner -> ALL 5 on proj-beta ONLY (404 on proj-alpha)
        let all_caps = DetectorCapability::ALL;
        let mod_caps = [
            DetectorCapability::DetectorsRead,
            DetectorCapability::DetectorsEvaluate,
            DetectorCapability::DetectorsReview,
        ];
        self.grant_capabilities("proj-alpha", "subj-dev25-owner", &all_caps);
        self.grant_capabilities("proj-alpha", "subj-dev25-owner-diag", &all_caps);
        self.grant_capabilities("proj-alpha", "subj-dev25-admin", &all_caps);
        self.grant_capabilities("proj-alpha", "subj-dev25-mod", &mod_caps);
        self.grant_capabilities("proj-beta", "subj-dev25-foreign", &all_caps);

        // 2. Seed `proj-alpha` / `res-alpha-1` policies
        self.anti_spam_policies
            .entry(RESOURCE_ALPHA_PRIMARY.to_owned())
            .or_insert_with(|| AntiSpamPolicyRecord {
                policy_id: POLICY_ALPHA_SPAM_ID.to_owned(),
                version: 1,
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                denied_links: vec!["promo-spam.invalid".to_owned()],
                text_exceptions: vec!["docs.genezis.example".to_owned()],
                subject_allowlist: vec!["subj-alpha-trusted".to_owned()],
                action_intent: "REVIEW".to_owned(),
                updated_at_secs: ts,
            });
        self.anti_profanity_policies
            .entry(Self::profanity_key(RESOURCE_ALPHA_PRIMARY, PolicyLocale::Ru))
            .or_insert_with(|| AntiProfanityPolicyRecord {
                policy_id: POLICY_ALPHA_PROFANITY_RU_ID.to_owned(),
                version: 1,
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                policy_locale: PolicyLocale::Ru,
                prohibited_tokens: vec!["плохослово_синтетик".to_owned()],
                quoted_context_exempt: true,
                action_intent: "REVIEW".to_owned(),
                updated_at_secs: ts,
            });
        self.anti_profanity_policies
            .entry(Self::profanity_key(RESOURCE_ALPHA_PRIMARY, PolicyLocale::En))
            .or_insert_with(|| AntiProfanityPolicyRecord {
                policy_id: POLICY_ALPHA_PROFANITY_EN_ID.to_owned(),
                version: 1,
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                policy_locale: PolicyLocale::En,
                prohibited_tokens: vec!["badword_synth".to_owned()],
                quoted_context_exempt: true,
                action_intent: "REVIEW".to_owned(),
                updated_at_secs: ts,
            });
        self.flood_policy
            .entry(RESOURCE_ALPHA_PRIMARY.to_owned())
            .or_insert_with(|| AntiFloodPolicyRecord {
                policy_id: POLICY_ALPHA_FLOOD_ID.to_owned(),
                version: 1,
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                window_ms: DEFAULT_FLOOD_WINDOW_MS,
                threshold: DEFAULT_FLOOD_THRESHOLD,
                max_items: DEFAULT_FLOOD_MAX_ITEMS,
                notice_cooldown_seconds: DEFAULT_NOTICE_COOLDOWN_SECS,
                updated_at_secs: ts,
            });
        self.protection_policy
            .entry(RESOURCE_ALPHA_PRIMARY.to_owned())
            .or_insert_with(|| ProtectionPolicyRecord {
                policy_id: POLICY_ALPHA_PROTECTION_ID.to_owned(),
                version: 1,
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                default_duration_seconds: DEFAULT_PROTECTION_DURATION_SECS,
                min_duration_seconds: MIN_PROTECTION_DURATION_SECS,
                max_duration_seconds: MAX_PROTECTION_DURATION_SECS,
                max_facts_per_minute: DEFAULT_PROTECTION_MAX_PER_MIN,
                max_facts_total: DEFAULT_PROTECTION_MAX_TOTAL,
                updated_at_secs: ts,
            });

        // 3. Seed isolated `proj-beta` / `res-beta-1` policies
        self.anti_spam_policies
            .entry(RESOURCE_BETA_PRIMARY.to_owned())
            .or_insert_with(|| AntiSpamPolicyRecord {
                policy_id: POLICY_BETA_SPAM_ID.to_owned(),
                version: 1,
                tenant_id: "proj-beta".to_owned(),
                community_id: "comm-beta".to_owned(),
                resource_id: RESOURCE_BETA_PRIMARY.to_owned(),
                denied_links: vec!["beta-spam.invalid".to_owned()],
                text_exceptions: vec!["docs.beta.example".to_owned()],
                subject_allowlist: Vec::new(),
                action_intent: "REVIEW".to_owned(),
                updated_at_secs: ts,
            });
        self.anti_profanity_policies
            .entry(Self::profanity_key(RESOURCE_BETA_PRIMARY, PolicyLocale::Ru))
            .or_insert_with(|| AntiProfanityPolicyRecord {
                policy_id: POLICY_BETA_PROFANITY_RU_ID.to_owned(),
                version: 1,
                tenant_id: "proj-beta".to_owned(),
                community_id: "comm-beta".to_owned(),
                resource_id: RESOURCE_BETA_PRIMARY.to_owned(),
                policy_locale: PolicyLocale::Ru,
                prohibited_tokens: vec!["плохослово_бета".to_owned()],
                quoted_context_exempt: true,
                action_intent: "REVIEW".to_owned(),
                updated_at_secs: ts,
            });
        self.anti_profanity_policies
            .entry(Self::profanity_key(RESOURCE_BETA_PRIMARY, PolicyLocale::En))
            .or_insert_with(|| AntiProfanityPolicyRecord {
                policy_id: POLICY_BETA_PROFANITY_EN_ID.to_owned(),
                version: 1,
                tenant_id: "proj-beta".to_owned(),
                community_id: "comm-beta".to_owned(),
                resource_id: RESOURCE_BETA_PRIMARY.to_owned(),
                policy_locale: PolicyLocale::En,
                prohibited_tokens: vec!["beta_badword".to_owned()],
                quoted_context_exempt: true,
                action_intent: "REVIEW".to_owned(),
                updated_at_secs: ts,
            });
        self.flood_policy
            .entry(RESOURCE_BETA_PRIMARY.to_owned())
            .or_insert_with(|| AntiFloodPolicyRecord {
                policy_id: POLICY_BETA_FLOOD_ID.to_owned(),
                version: 1,
                tenant_id: "proj-beta".to_owned(),
                community_id: "comm-beta".to_owned(),
                resource_id: RESOURCE_BETA_PRIMARY.to_owned(),
                window_ms: DEFAULT_FLOOD_WINDOW_MS,
                threshold: DEFAULT_FLOOD_THRESHOLD,
                max_items: DEFAULT_FLOOD_MAX_ITEMS,
                notice_cooldown_seconds: DEFAULT_NOTICE_COOLDOWN_SECS,
                updated_at_secs: ts,
            });
        self.protection_policy
            .entry(RESOURCE_BETA_PRIMARY.to_owned())
            .or_insert_with(|| ProtectionPolicyRecord {
                policy_id: POLICY_BETA_PROTECTION_ID.to_owned(),
                version: 1,
                tenant_id: "proj-beta".to_owned(),
                community_id: "comm-beta".to_owned(),
                resource_id: RESOURCE_BETA_PRIMARY.to_owned(),
                default_duration_seconds: DEFAULT_PROTECTION_DURATION_SECS,
                min_duration_seconds: MIN_PROTECTION_DURATION_SECS,
                max_duration_seconds: MAX_PROTECTION_DURATION_SECS,
                max_facts_per_minute: DEFAULT_PROTECTION_MAX_PER_MIN,
                max_facts_total: DEFAULT_PROTECTION_MAX_TOTAL,
                updated_at_secs: ts,
            });

        true
    }
}

pub fn seed_dev35_fixtures(detectors: &mut DetectorsState, now_secs: i64) -> bool {
    detectors.seed_synthetic_dev35(now_secs)
}

pub fn is_valid_opaque_id(value: &str) -> bool {
    let count = value.chars().count();
    count >= 1
        && count <= MAX_DETECTOR_OPAQUE_ID_LEN
        && !value.chars().any(char::is_control)
        && !value.contains('<')
        && !value.contains('>')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_synthetic_dev35_is_idempotent_locale_isolated_and_serde_roundtrips() {
        let mut state = DetectorsState::default();
        assert!(state.seed_synthetic_dev35(DEV35_SEED_TS_SECS));
        assert!(!state.seed_synthetic_dev35(DEV35_SEED_TS_SECS));

        assert_eq!(state.version, 1);
        let spam = &state.anti_spam_policies[RESOURCE_ALPHA_PRIMARY];
        assert_eq!(spam.policy_id, POLICY_ALPHA_SPAM_ID);
        assert_eq!(spam.denied_links, vec!["promo-spam.invalid"]);
        assert_eq!(spam.text_exceptions, vec!["docs.genezis.example"]);
        assert_eq!(spam.subject_allowlist, vec!["subj-alpha-trusted"]);

        let prof_ru = &state.anti_profanity_policies
            [&DetectorsState::profanity_key(RESOURCE_ALPHA_PRIMARY, PolicyLocale::Ru)];
        let prof_en = &state.anti_profanity_policies
            [&DetectorsState::profanity_key(RESOURCE_ALPHA_PRIMARY, PolicyLocale::En)];
        assert_eq!(prof_ru.policy_locale, PolicyLocale::Ru);
        assert_eq!(prof_en.policy_locale, PolicyLocale::En);
        assert_eq!(prof_en.prohibited_tokens, vec!["badword_synth"]);
        assert_ne!(prof_ru.prohibited_tokens, prof_en.prohibited_tokens);

        let flood = &state.flood_policy[RESOURCE_ALPHA_PRIMARY];
        assert_eq!(flood.window_ms, 10_000);
        assert_eq!(flood.threshold, 5);
        assert_eq!(flood.max_items, 128);
        assert_eq!(flood.notice_cooldown_seconds, 86_400);

        let prot = &state.protection_policy[RESOURCE_ALPHA_PRIMARY];
        assert_eq!(prot.default_duration_seconds, 900);
        assert_eq!(prot.min_duration_seconds, 60);
        assert_eq!(prot.max_duration_seconds, 3_600);
        assert_eq!(prot.max_facts_per_minute, 100);
        assert_eq!(prot.max_facts_total, 1_000);

        // Capability separation & tenant isolation
        assert!(state.has_capability(
            "proj-alpha",
            "subj-dev25-owner",
            DetectorCapability::DetectorsProtectionManage
        ));
        assert!(state.has_capability(
            "proj-alpha",
            "subj-dev25-admin",
            DetectorCapability::DetectorsPolicyManage
        ));
        assert!(state.has_capability(
            "proj-alpha",
            "subj-dev25-mod",
            DetectorCapability::DetectorsReview
        ));
        assert!(!state.has_capability(
            "proj-alpha",
            "subj-dev25-mod",
            DetectorCapability::DetectorsPolicyManage
        ));
        assert!(!state.has_capability(
            "proj-alpha",
            "subj-dev25-mod",
            DetectorCapability::DetectorsProtectionManage
        ));
        assert!(!state.has_capability(
            "proj-alpha",
            "subj-dev25-member",
            DetectorCapability::DetectorsRead
        ));
        assert!(!state.has_capability(
            "proj-alpha",
            "subj-dev25-foreign",
            DetectorCapability::DetectorsRead
        ));
        assert!(state.has_capability(
            "proj-beta",
            "subj-dev25-foreign",
            DetectorCapability::DetectorsProtectionManage
        ));

        // JSON serde roundtrip
        let encoded = serde_json::to_string(&state).expect("serialize detectors state");
        let decoded: DetectorsState =
            serde_json::from_str(&encoded).expect("deserialize detectors state");
        assert_eq!(decoded, state);
    }
}

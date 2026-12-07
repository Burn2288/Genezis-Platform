//! DEV-29 Wave 1 (S1): Authoritative Entry Control, Guard, Fallback, Reminder,
//! ModerationRestriction & Unified Operation domain model persisted inside `MfaState::entry`.
//!
//! Security & architectural invariants:
//! - Strictly fail-closed: role strings NEVER grant capabilities; every action checks
//!   explicit `EntryControlState::subject_capabilities` (and live `AuthorityState` where required).
//! - Uses caller-supplied UTC `now_secs` only; zero ambient `chrono::Utc::now()` / `Local::now()`.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains).
#![allow(dead_code)]

use crate::core_ops::{
    management_ops::{ManagedResourceRecord, ManagementOpsState},
    onboarding::model::{OnboardingState, SUBJECT_APPLICANT_2},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
};

pub const DEV29_SEED_TS_SECS: i64 = 1_796_600_000;
pub const GUARD_WEBAPP_WINDOW_SECS: i64 = 10;
pub const GUARD_QUERY_TTL_SECS: i64 = 300;
pub const REMINDER_INITIAL_DUE_DELAY_SECS: i64 = 3_600;
pub const REMINDER_SUPPRESSION_WINDOW_SECS: i64 = 86_400;
pub const REMINDER_RESOURCE_MINUTE_CAP: u64 = 100;
pub const MAX_ENTRY_OPAQUE_ID_LEN: usize = 128;

pub const RESOURCE_ALPHA_PRIMARY: &str = "res-alpha-1";
pub const RESOURCE_ALPHA_BASIC: &str = "res-alpha-basic";
pub const RESOURCE_ALPHA_CHANNEL: &str = "res-alpha-channel";
pub const RESOURCE_ALPHA_DISCUSSION: &str = "res-alpha-discussion";
pub const RESOURCE_BETA_PRIMARY: &str = "res-beta-1";

// ============================================================================
// Closed Error Model (`common.schema.json#/$defs/Error`)
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntryFieldError {
    pub field: String,
    pub reason: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EntryError {
    pub status: u16,
    pub code: &'static str,
    pub detail_code: &'static str,
    pub retryable: bool,
    pub field_errors: Vec<EntryFieldError>,
}

impl EntryError {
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
            field_errors: vec![EntryFieldError {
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

impl fmt::Display for EntryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.code, self.detail_code)
    }
}

impl Error for EntryError {}

// ============================================================================
// Role-Free Entry Capabilities
// ============================================================================

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EntryCapability {
    EntryRead,
    EntryManage,
    ModerationRestrict,
    OperationRead,
    OperationSelf,
    OperationManage,
}

impl EntryCapability {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::EntryRead => "entry.read",
            Self::EntryManage => "entry.manage",
            Self::ModerationRestrict => "moderation.restrict",
            Self::OperationRead => "operation.read",
            Self::OperationSelf => "operation.self",
            Self::OperationManage => "operation.manage",
        }
    }

    pub const fn all() -> [Self; 6] {
        [
            Self::EntryRead,
            Self::EntryManage,
            Self::ModerationRestrict,
            Self::OperationRead,
            Self::OperationSelf,
            Self::OperationManage,
        ]
    }
}

// ============================================================================
// Entry Control Domain Enums & Persisted Records
// ============================================================================

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EntryMode {
    #[default]
    Strict,
    Flexible,
}

impl EntryMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Strict => "STRICT",
            Self::Flexible => "FLEXIBLE",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EntryPolicyState {
    Draft,
    #[default]
    Published,
    Retired,
}

impl EntryPolicyState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "DRAFT",
            Self::Published => "PUBLISHED",
            Self::Retired => "RETIRED",
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EntryPolicyRecord {
    pub id: String,
    pub version: u64,
    pub created_at_secs: i64,
    pub updated_at_secs: i64,
    pub tenant_id: String,
    pub community_id: String,
    pub resource_id: String,
    pub mode: EntryMode,
    pub rules_version: u64,
    pub policy_revision: u64,
    pub initial_space_ids: Vec<String>,
    pub state: EntryPolicyState,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ResourceKind {
    #[default]
    Supergroup,
    BasicGroup,
    Channel,
    DiscussionGroup,
}

impl ResourceKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Supergroup => "SUPERGROUP",
            Self::BasicGroup => "BASIC_GROUP",
            Self::Channel => "CHANNEL",
            Self::DiscussionGroup => "DISCUSSION_GROUP",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TriState {
    True,
    False,
    #[default]
    Unknown,
}

impl TriState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::True => "TRUE",
            Self::False => "FALSE",
            Self::Unknown => "UNKNOWN",
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ResourceEntryMeta {
    pub resource_id: String,
    pub tenant_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub community_id: Option<String>,
    pub resource_kind: ResourceKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linked_discussion_resource_id: Option<String>,
    pub can_invite_users: bool,
    pub can_restrict_members: bool,
    pub bot_is_admin: bool,
    pub guard_capable: TriState,
    pub guard_assigned: TriState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guard_bot_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guard_last_verified_at: Option<i64>,
    pub degraded: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub degraded_reason: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GuardQueryState {
    #[default]
    Active,
    Approved,
    Declined,
    Queued,
    Expired,
}

impl GuardQueryState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Active => "ACTIVE",
            Self::Approved => "APPROVED",
            Self::Declined => "DECLINED",
            Self::Queued => "QUEUED",
            Self::Expired => "EXPIRED",
        }
    }

    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Approved | Self::Declined | Self::Expired)
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GuardQueryRecord {
    pub query_id: String,
    pub tenant_id: String,
    pub resource_id: String,
    pub community_id: String,
    pub subject_id: String,
    pub episode_id: String,
    pub entry_generation: u64,
    pub state: GuardQueryState,
    pub created_at_secs: i64,
    pub webapp_deadline_secs: i64,
    pub query_expires_at_secs: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answered_at_secs: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer_action: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operation_id: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EntryLocalDecision {
    #[default]
    Pending,
    Approved,
    Declined,
    FallbackRequired,
    EntryUnavailable,
}

impl EntryLocalDecision {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "PENDING",
            Self::Approved => "APPROVED",
            Self::Declined => "DECLINED",
            Self::FallbackRequired => "FALLBACK_REQUIRED",
            Self::EntryUnavailable => "ENTRY_UNAVAILABLE",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RouteClassification {
    #[default]
    ManagedStrict,
    FlexibleDirect,
    DirectAdd,
    OldInviteLink,
    AnotherAdmin,
    MissingGuard,
    RightsLost,
    GuardQueryExpired,
    ChannelReadOnly,
}

impl RouteClassification {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ManagedStrict => "MANAGED_STRICT",
            Self::FlexibleDirect => "FLEXIBLE_DIRECT",
            Self::DirectAdd => "DIRECT_ADD",
            Self::OldInviteLink => "OLD_INVITE_LINK",
            Self::AnotherAdmin => "ANOTHER_ADMIN",
            Self::MissingGuard => "MISSING_GUARD",
            Self::RightsLost => "RIGHTS_LOST",
            Self::GuardQueryExpired => "GUARD_QUERY_EXPIRED",
            Self::ChannelReadOnly => "CHANNEL_READ_ONLY",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RecoveryAction {
    Complete,
    Reenter,
    Support,
    Unavailable,
}

impl RecoveryAction {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Complete => "COMPLETE",
            Self::Reenter => "REENTER",
            Self::Support => "SUPPORT",
            Self::Unavailable => "UNAVAILABLE",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ObservationPresence {
    Present,
    Absent,
    #[default]
    Unknown,
}

impl ObservationPresence {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Present => "PRESENT",
            Self::Absent => "ABSENT",
            Self::Unknown => "UNKNOWN",
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EntryEpisodeRecord {
    pub episode_id: String,
    pub tenant_id: String,
    pub community_id: String,
    pub resource_id: String,
    pub subject_id: String,
    pub entry_generation: u64,
    pub frozen_policy_id: String,
    pub frozen_policy_revision: u64,
    pub frozen_entry_mode: EntryMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submission_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submission_state: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submission_ttl_expires_at_secs: Option<i64>,
    pub local_decision: EntryLocalDecision,
    pub route_classification: RouteClassification,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery_action: Option<RecoveryAction>,
    pub telegram_observation: ObservationPresence,
    pub channel_read_observed: bool,
    pub discussion_member_observed: ObservationPresence,
    pub created_at_secs: i64,
    pub updated_at_secs: i64,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RestrictionCause {
    #[default]
    Onboarding,
    Spam,
    Abuse,
    Manual,
}

impl RestrictionCause {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Onboarding => "ONBOARDING",
            Self::Spam => "SPAM",
            Self::Abuse => "ABUSE",
            Self::Manual => "MANUAL",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RestrictionState {
    #[default]
    InForce,
    Lifted,
}

impl RestrictionState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InForce => "IN_FORCE",
            Self::Lifted => "LIFTED",
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RestrictionDimensions {
    pub send_messages: bool,
    pub send_media: bool,
    pub join: bool,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ModerationRestrictionRecord {
    pub id: String,
    pub version: u64,
    pub created_at_secs: i64,
    pub updated_at_secs: i64,
    pub tenant_id: String,
    pub subject_id: String,
    pub resource_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_version_id: Option<String>,
    pub cause: RestrictionCause,
    pub reason_class: String,
    pub reason: String,
    pub dimensions: RestrictionDimensions,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at_secs: Option<i64>,
    pub state: RestrictionState,
    pub apply_operation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lift_operation_id: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReminderDeliveryChannel {
    #[default]
    Dm,
    FallbackInstruction,
}

impl ReminderDeliveryChannel {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Dm => "DM",
            Self::FallbackInstruction => "FALLBACK_INSTRUCTION",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReminderState {
    #[default]
    Scheduled,
    Admitted,
    Cancelled,
    Expired,
}

impl ReminderState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Scheduled => "SCHEDULED",
            Self::Admitted => "ADMITTED",
            Self::Cancelled => "CANCELLED",
            Self::Expired => "EXPIRED",
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OnboardingReminderRecord {
    pub id: String,
    pub version: u64,
    pub created_at_secs: i64,
    pub updated_at_secs: i64,
    pub tenant_id: String,
    pub community_id: String,
    pub resource_id: String,
    pub subject_id: String,
    pub membership_id: String,
    pub episode_id: String,
    pub entry_generation: u64,
    pub policy_revision: u64,
    pub notice_kind: String,
    pub first_received_at_secs: i64,
    pub next_due_at_secs: i64,
    pub deadline_secs: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_admitted_at_secs: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operation_id: Option<String>,
    pub delivery_channel: ReminderDeliveryChannel,
    pub dm_available: bool,
    pub state: ReminderState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cancel_reason: Option<String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ReminderSuppressionRecord {
    pub id: String,
    pub version: u64,
    pub created_at_secs: i64,
    pub updated_at_secs: i64,
    pub tenant_id: String,
    pub community_id: String,
    pub subject_id: String,
    pub notice_kind: String,
    pub last_accepted_at_secs: i64,
    pub next_eligible_at_secs: i64,
    pub operation_id: String,
    pub preserved_on_unknown: bool,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EntryOperationState {
    #[default]
    Queued,
    Running,
    Confirmed,
    Failed,
    Unknown,
    Expired,
    Cancelled,
    Superseded,
}

impl EntryOperationState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "QUEUED",
            Self::Running => "RUNNING",
            Self::Confirmed => "CONFIRMED",
            Self::Failed => "FAILED",
            Self::Unknown => "UNKNOWN",
            Self::Expired => "EXPIRED",
            Self::Cancelled => "CANCELLED",
            Self::Superseded => "SUPERSEDED",
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EntryOperationRecord {
    pub id: String,
    pub version: u64,
    pub created_at_secs: i64,
    pub updated_at_secs: i64,
    pub tenant_id: String,
    pub resource_id: String,
    pub actor_id: String,
    pub intent_id: String,
    pub command_id: String,
    pub decision_version: u64,
    pub binding_epoch: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proof_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause_root_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deadline_secs: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason_code: Option<String>,
    pub state: EntryOperationState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dispatched_at_secs: Option<i64>,
    pub observed_at_secs: i64,
    pub telegram_observation: ObservationPresence,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_decision_ref: Option<String>,
    pub summary: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EntryIdempotencyRecord {
    pub command_id: String,
    pub subject_id: String,
    pub payload_sha256: String,
    pub response: Value,
    pub recorded_at_secs: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EntryEventRecord {
    pub event_id: String,
    pub event_type: String,
    pub tenant_id: String,
    pub resource_id: String,
    pub target_id: String,
    pub subject_id: String,
    pub correlation_id: String,
    pub payload: Value,
    pub recorded_at_secs: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EntryAuditEvent {
    pub audit_id: String,
    pub command_id: String,
    pub actor_subject_id: String,
    pub tenant_id: String,
    pub target_id: String,
    pub outcome: String,
    pub correlation_id: String,
    pub recorded_at_secs: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EntryCommitReceipt {
    pub receipt_id: String,
    pub command_id: String,
    pub subject_id: String,
    pub tenant_id: String,
    pub target_id: String,
    pub version: u64,
    pub correlation_id: String,
    pub recorded_at_secs: i64,
}

// ============================================================================
// Authoritative Persisted Aggregate (`MfaState::entry`)
// ============================================================================

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EntryControlState {
    /// Keyed by `resource_id`.
    pub policies: BTreeMap<String, EntryPolicyRecord>,
    /// Keyed by `resource_id`.
    pub resource_meta: BTreeMap<String, ResourceEntryMeta>,
    /// Keyed by `query_id`.
    pub guard_queries: BTreeMap<String, GuardQueryRecord>,
    /// Keyed by `episode_id`.
    pub episodes: BTreeMap<String, EntryEpisodeRecord>,
    /// Keyed by `restriction.id`.
    pub restrictions: BTreeMap<String, ModerationRestrictionRecord>,
    /// Keyed by `reminder.id`.
    pub reminders: BTreeMap<String, OnboardingReminderRecord>,
    /// Keyed by `"{tenant_id}:{community_id}:{subject_id}:{notice_kind}"`.
    pub suppressions: BTreeMap<String, ReminderSuppressionRecord>,
    /// Keyed by `operation.id`.
    pub operations: BTreeMap<String, EntryOperationRecord>,
    /// Keyed by `"{resource_id}:{utc_minute_bucket}"` for 100/resource/min reminder cap.
    pub minute_dispatch_counts: BTreeMap<String, u64>,
    /// Explicit role-free capability grants keyed by `"{tenant_id}:{subject_id}"`.
    pub subject_capabilities: BTreeMap<String, BTreeSet<String>>,
    /// Keyed by `"{command_id}:{subject_id}:{idempotency_key}"`.
    pub idempotency: BTreeMap<String, EntryIdempotencyRecord>,
    pub events: Vec<EntryEventRecord>,
    pub audit_events: Vec<EntryAuditEvent>,
    pub commit_receipts: Vec<EntryCommitReceipt>,
    pub seq: u64,
}

impl EntryControlState {
    pub fn next_seq(&mut self) -> u64 {
        self.seq = self.seq.saturating_add(1);
        self.seq
    }

    pub fn subject_cap_key(tenant_id: &str, subject_id: &str) -> String {
        format!("{tenant_id}:{subject_id}")
    }

    pub fn suppression_key(
        tenant_id: &str,
        community_id: &str,
        subject_id: &str,
        notice_kind: &str,
    ) -> String {
        format!("{tenant_id}:{community_id}:{subject_id}:{notice_kind}")
    }

    pub fn minute_bucket_key(resource_id: &str, utc_secs: i64) -> String {
        let minute_bucket = utc_secs.div_euclid(60);
        format!("{resource_id}:{minute_bucket}")
    }

    pub fn idempotency_key(command_id: &str, subject_id: &str, key: &str) -> String {
        format!("{command_id}:{subject_id}:{key}")
    }

    pub fn has_capability(&self, tenant_id: &str, subject_id: &str, cap: &str) -> bool {
        if tenant_id.is_empty() || subject_id.is_empty() || cap.is_empty() {
            return false;
        }
        let key = Self::subject_cap_key(tenant_id, subject_id);
        self.subject_capabilities
            .get(&key)
            .is_some_and(|set| set.contains(cap))
    }

    pub fn has_entry_capability(
        &self,
        tenant_id: &str,
        subject_id: &str,
        cap: EntryCapability,
    ) -> bool {
        self.has_capability(tenant_id, subject_id, cap.as_str())
    }

    pub fn grant_capabilities(&mut self, tenant_id: &str, subject_id: &str, caps: &[&str]) {
        let key = Self::subject_cap_key(tenant_id, subject_id);
        let entry = self.subject_capabilities.entry(key).or_default();
        for &cap in caps {
            entry.insert(cap.to_owned());
        }
    }

    pub fn revoke_capability(&mut self, tenant_id: &str, subject_id: &str, cap: &str) {
        let key = Self::subject_cap_key(tenant_id, subject_id);
        if let Some(set) = self.subject_capabilities.get_mut(&key) {
            set.remove(cap);
        }
    }

    pub fn latest_episode_for_subject(
        &self,
        tenant_id: &str,
        resource_id: &str,
        subject_id: &str,
    ) -> Option<&EntryEpisodeRecord> {
        self.episodes
            .values()
            .filter(|e| {
                e.tenant_id == tenant_id
                    && e.resource_id == resource_id
                    && e.subject_id == subject_id
            })
            .max_by_key(|e| (e.entry_generation, e.updated_at_secs, e.episode_id.as_str()))
    }

    pub fn active_guard_query_for_episode(&self, episode_id: &str) -> Option<&GuardQueryRecord> {
        self.guard_queries
            .values()
            .filter(|q| q.episode_id == episode_id)
            .max_by_key(|q| (q.created_at_secs, q.query_id.as_str()))
    }
}

pub fn is_valid_opaque_id(value: &str) -> bool {
    let count = value.chars().count();
    count >= 1
        && count <= MAX_ENTRY_OPAQUE_ID_LEN
        && !value.chars().any(char::is_control)
        && !value.contains('<')
        && !value.contains('>')
}

// ============================================================================
// Deterministic Synthetic DEV-29 Fixtures (Idempotent, Zero DEV-25..28 Breakage)
// ============================================================================

/// Seeds deterministic DEV-29 entry policies, resource metadata (`res-alpha-1`,
/// `res-alpha-basic`, `res-alpha-channel`, `res-alpha-discussion`, `res-beta-1`),
/// and explicit role-free entry capabilities.
///
/// Strictly preserves existing `res-alpha-1` / `res-gamma-1` / `res-beta-1` records
/// in `ManagementOpsState::resources` without altering their versions or states.
/// Returns `true` if `entry` was newly seeded.
pub fn seed_dev29_fixtures(
    entry: &mut EntryControlState,
    mgmt: &mut ManagementOpsState,
    onboarding: &mut OnboardingState,
    now_secs: i64,
) -> bool {
    if entry.resource_meta.contains_key(RESOURCE_ALPHA_PRIMARY)
        && entry.resource_meta.contains_key(RESOURCE_ALPHA_BASIC)
        && entry.resource_meta.contains_key(RESOURCE_ALPHA_CHANNEL)
        && entry.resource_meta.contains_key(RESOURCE_ALPHA_DISCUSSION)
    {
        return false;
    }

    let ts = if now_secs > 0 {
        now_secs
    } else {
        DEV29_SEED_TS_SECS
    };
    let alpha_rules_ver = onboarding
        .communities
        .get("comm-alpha")
        .and_then(|c| c.current_rules_version)
        .unwrap_or(1);
    let beta_rules_ver = onboarding
        .communities
        .get("comm-beta")
        .and_then(|c| c.current_rules_version)
        .unwrap_or(1);

    // 1. Authoritative ResourceEntryMeta records
    entry
        .resource_meta
        .entry(RESOURCE_ALPHA_PRIMARY.to_owned())
        .or_insert_with(|| ResourceEntryMeta {
            resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            community_id: Some("comm-alpha".to_owned()),
            resource_kind: ResourceKind::Supergroup,
            linked_discussion_resource_id: None,
            can_invite_users: true,
            can_restrict_members: true,
            bot_is_admin: true,
            guard_capable: TriState::True,
            guard_assigned: TriState::True,
            guard_bot_id: Some("bot-dev25-alpha".to_owned()),
            guard_last_verified_at: Some(ts),
            degraded: false,
            degraded_reason: None,
        });

    entry
        .resource_meta
        .entry(RESOURCE_ALPHA_BASIC.to_owned())
        .or_insert_with(|| ResourceEntryMeta {
            resource_id: RESOURCE_ALPHA_BASIC.to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            community_id: Some("comm-alpha".to_owned()),
            resource_kind: ResourceKind::BasicGroup,
            linked_discussion_resource_id: None,
            can_invite_users: true,
            can_restrict_members: false,
            bot_is_admin: true,
            guard_capable: TriState::False,
            guard_assigned: TriState::False,
            guard_bot_id: None,
            guard_last_verified_at: Some(ts),
            degraded: false,
            degraded_reason: None,
        });

    entry
        .resource_meta
        .entry(RESOURCE_ALPHA_CHANNEL.to_owned())
        .or_insert_with(|| ResourceEntryMeta {
            resource_id: RESOURCE_ALPHA_CHANNEL.to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            community_id: Some("comm-alpha".to_owned()),
            resource_kind: ResourceKind::Channel,
            linked_discussion_resource_id: Some(RESOURCE_ALPHA_DISCUSSION.to_owned()),
            can_invite_users: true,
            can_restrict_members: false,
            bot_is_admin: true,
            guard_capable: TriState::False,
            guard_assigned: TriState::False,
            guard_bot_id: None,
            guard_last_verified_at: Some(ts),
            degraded: false,
            degraded_reason: None,
        });

    entry
        .resource_meta
        .entry(RESOURCE_ALPHA_DISCUSSION.to_owned())
        .or_insert_with(|| ResourceEntryMeta {
            resource_id: RESOURCE_ALPHA_DISCUSSION.to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            community_id: Some("comm-alpha".to_owned()),
            resource_kind: ResourceKind::DiscussionGroup,
            linked_discussion_resource_id: None,
            can_invite_users: true,
            can_restrict_members: true,
            bot_is_admin: true,
            guard_capable: TriState::Unknown,
            guard_assigned: TriState::Unknown,
            guard_bot_id: None,
            guard_last_verified_at: None,
            degraded: false,
            degraded_reason: None,
        });

    entry
        .resource_meta
        .entry(RESOURCE_BETA_PRIMARY.to_owned())
        .or_insert_with(|| ResourceEntryMeta {
            resource_id: RESOURCE_BETA_PRIMARY.to_owned(),
            tenant_id: "proj-beta".to_owned(),
            community_id: Some("comm-beta".to_owned()),
            resource_kind: ResourceKind::Supergroup,
            linked_discussion_resource_id: None,
            can_invite_users: true,
            can_restrict_members: true,
            bot_is_admin: true,
            guard_capable: TriState::True,
            guard_assigned: TriState::True,
            guard_bot_id: Some("bot-dev25-beta".to_owned()),
            guard_last_verified_at: Some(ts),
            degraded: false,
            degraded_reason: None,
        });

    // 2. EntryPolicyRecord defaults
    entry
        .policies
        .entry(RESOURCE_ALPHA_PRIMARY.to_owned())
        .or_insert_with(|| EntryPolicyRecord {
            id: "pol-alpha-1".to_owned(),
            version: 1,
            created_at_secs: ts,
            updated_at_secs: ts,
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
            mode: EntryMode::Strict,
            rules_version: alpha_rules_ver,
            policy_revision: 1,
            initial_space_ids: vec![RESOURCE_ALPHA_PRIMARY.to_owned()],
            state: EntryPolicyState::Published,
        });

    entry
        .policies
        .entry(RESOURCE_ALPHA_BASIC.to_owned())
        .or_insert_with(|| EntryPolicyRecord {
            id: "pol-alpha-basic".to_owned(),
            version: 1,
            created_at_secs: ts,
            updated_at_secs: ts,
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            resource_id: RESOURCE_ALPHA_BASIC.to_owned(),
            mode: EntryMode::Flexible,
            rules_version: alpha_rules_ver,
            policy_revision: 1,
            initial_space_ids: vec![RESOURCE_ALPHA_BASIC.to_owned()],
            state: EntryPolicyState::Published,
        });

    entry
        .policies
        .entry(RESOURCE_ALPHA_CHANNEL.to_owned())
        .or_insert_with(|| EntryPolicyRecord {
            id: "pol-alpha-channel".to_owned(),
            version: 1,
            created_at_secs: ts,
            updated_at_secs: ts,
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            resource_id: RESOURCE_ALPHA_CHANNEL.to_owned(),
            mode: EntryMode::Flexible,
            rules_version: alpha_rules_ver,
            policy_revision: 1,
            initial_space_ids: vec![RESOURCE_ALPHA_CHANNEL.to_owned()],
            state: EntryPolicyState::Published,
        });

    entry
        .policies
        .entry(RESOURCE_ALPHA_DISCUSSION.to_owned())
        .or_insert_with(|| EntryPolicyRecord {
            id: "pol-alpha-discussion".to_owned(),
            version: 1,
            created_at_secs: ts,
            updated_at_secs: ts,
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            resource_id: RESOURCE_ALPHA_DISCUSSION.to_owned(),
            mode: EntryMode::Flexible,
            rules_version: alpha_rules_ver,
            policy_revision: 1,
            initial_space_ids: vec![RESOURCE_ALPHA_DISCUSSION.to_owned()],
            state: EntryPolicyState::Published,
        });

    entry
        .policies
        .entry(RESOURCE_BETA_PRIMARY.to_owned())
        .or_insert_with(|| EntryPolicyRecord {
            id: "pol-beta-1".to_owned(),
            version: 1,
            created_at_secs: ts,
            updated_at_secs: ts,
            tenant_id: "proj-beta".to_owned(),
            community_id: "comm-beta".to_owned(),
            resource_id: RESOURCE_BETA_PRIMARY.to_owned(),
            mode: EntryMode::Strict,
            rules_version: beta_rules_ver,
            policy_revision: 1,
            initial_space_ids: vec![RESOURCE_BETA_PRIMARY.to_owned()],
            state: EntryPolicyState::Published,
        });

    // 3. Register new synthetic DEV-29 resources in `ManagementOpsState::resources` ONLY if absent
    //    (NEVER alters existing DEV-26 `res-alpha-1` / `res-gamma-1` / `res-beta-1`).
    let extra_mgmt_resources = [
        (
            RESOURCE_ALPHA_BASIC,
            "Alpha Basic Group",
            "BASIC_GROUP",
            "SECONDARY",
            false,
        ),
        (
            RESOURCE_ALPHA_CHANNEL,
            "Alpha Broadcast Channel",
            "CHANNEL",
            "CHANNEL",
            false,
        ),
        (
            RESOURCE_ALPHA_DISCUSSION,
            "Alpha Discussion Group",
            "DISCUSSION_GROUP",
            "DISCUSSION",
            true,
        ),
    ];
    for (rid, name, rtype, role, can_invite) in extra_mgmt_resources {
        mgmt.resources
            .entry(rid.to_owned())
            .or_insert_with(|| ManagedResourceRecord {
                resource_id: rid.to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                name: name.to_owned(),
                resource_type: rtype.to_owned(),
                kind: "VERIFIED_TELEGRAM".to_owned(),
                role: role.to_owned(),
                state: "VERIFIED".to_owned(),
                provider_chat_id: Some(format!("-10029{rid}")),
                can_invite_users: Some(can_invite),
                is_administrator: Some(true),
                evidence_id: Some(format!("ev-dev29-{rid}")),
                reason_code: None,
                observed_at: Some("2026-12-07T00:00:00Z".to_owned()),
                guard_capability: "UNKNOWN".to_owned(),
                guard_assignment: "UNASSIGNED".to_owned(),
                version: 1,
                created_at_secs: ts,
                updated_at_secs: ts,
            });
    }

    // 4. Role-free explicit entry capabilities (NEVER derived from role labels)
    let owner_caps = [
        EntryCapability::EntryRead.as_str(),
        EntryCapability::EntryManage.as_str(),
        EntryCapability::ModerationRestrict.as_str(),
        EntryCapability::OperationRead.as_str(),
        EntryCapability::OperationSelf.as_str(),
        EntryCapability::OperationManage.as_str(),
    ];
    let admin_mod_caps = [
        EntryCapability::EntryRead.as_str(),
        EntryCapability::ModerationRestrict.as_str(),
        EntryCapability::OperationRead.as_str(),
        EntryCapability::OperationSelf.as_str(),
    ];
    let self_caps = [
        EntryCapability::EntryRead.as_str(),
        EntryCapability::OperationSelf.as_str(),
    ];

    entry.grant_capabilities("proj-alpha", "subj-dev25-owner", &owner_caps);
    entry.grant_capabilities("proj-alpha", "subj-dev25-owner-diag", &owner_caps);
    entry.grant_capabilities("proj-alpha", "subj-dev25-admin", &admin_mod_caps);
    entry.grant_capabilities("proj-alpha", "subj-dev25-mod", &admin_mod_caps);
    entry.grant_capabilities("proj-alpha", "subj-dev25-applicant", &self_caps);
    entry.grant_capabilities("proj-alpha", SUBJECT_APPLICANT_2, &self_caps);
    entry.grant_capabilities("proj-alpha", "subj-dev25-member", &self_caps);

    // Foreign owner strictly isolated to proj-beta
    entry.grant_capabilities("proj-beta", "subj-dev25-foreign", &owner_caps);

    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_dev29_fixtures_is_idempotent_and_enforces_role_free_capabilities_and_isolation() {
        let mut entry = EntryControlState::default();
        let mut mgmt = ManagementOpsState::default();
        let mut onboarding = OnboardingState::default();

        assert!(seed_dev29_fixtures(
            &mut entry,
            &mut mgmt,
            &mut onboarding,
            DEV29_SEED_TS_SECS
        ));
        assert!(!seed_dev29_fixtures(
            &mut entry,
            &mut mgmt,
            &mut onboarding,
            DEV29_SEED_TS_SECS
        ));

        // Resource metadata invariants
        let primary = &entry.resource_meta[RESOURCE_ALPHA_PRIMARY];
        assert_eq!(primary.resource_kind, ResourceKind::Supergroup);
        assert!(primary.can_invite_users);
        assert!(primary.can_restrict_members);
        assert_eq!(primary.guard_capable, TriState::True);
        assert_eq!(primary.guard_assigned, TriState::True);

        let basic = &entry.resource_meta[RESOURCE_ALPHA_BASIC];
        assert_eq!(basic.resource_kind, ResourceKind::BasicGroup);
        assert!(!basic.can_restrict_members);

        let channel = &entry.resource_meta[RESOURCE_ALPHA_CHANNEL];
        assert_eq!(channel.resource_kind, ResourceKind::Channel);
        assert_eq!(
            channel.linked_discussion_resource_id.as_deref(),
            Some(RESOURCE_ALPHA_DISCUSSION)
        );

        // Capability separation: owner has entry.manage & operation.manage; admin does NOT; foreign isolated
        assert!(entry.has_entry_capability(
            "proj-alpha",
            "subj-dev25-owner",
            EntryCapability::EntryManage
        ));
        assert!(entry.has_entry_capability(
            "proj-alpha",
            "subj-dev25-owner",
            EntryCapability::OperationManage
        ));
        assert!(!entry.has_entry_capability(
            "proj-alpha",
            "subj-dev25-admin",
            EntryCapability::EntryManage
        ));
        assert!(entry.has_entry_capability(
            "proj-alpha",
            "subj-dev25-admin",
            EntryCapability::ModerationRestrict
        ));
        assert!(!entry.has_entry_capability(
            "proj-alpha",
            "subj-dev25-foreign",
            EntryCapability::EntryRead
        ));
        assert!(entry.has_entry_capability(
            "proj-beta",
            "subj-dev25-foreign",
            EntryCapability::EntryManage
        ));
    }
}

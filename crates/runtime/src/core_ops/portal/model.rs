//! DEV-36 Wave 1 (S1): Authoritative Support, Appeals, OP Handoff/JIT,
//! Voluntary Profile, Global Handle Registry & Freemium Plans domain model
//! persisted inside `MfaState::portal`.
//!
//! Security & architectural invariants:
//! - Strictly fail-closed: role labels NEVER grant capabilities; every action checks
//!   explicit `PortalState::capabilities`, live `AuthorityState` revocation, and OP lane
//!   eligibility (`PortalState::op_actors`).
//! - Operational UID (`subj-*`) works independently of voluntary Profile existence/deletion.
//! - Freemium plan entitlements NEVER grant admin/mod authority (`entitlement_grants_admin_rights == false`)
//!   and `FC-PLAN-PAYMENTS` remains unimplemented (`billing_payments_enabled == false`).
//! - Uses caller-supplied UTC `now_secs` only; zero ambient `Utc::now()` / `Local::now()`.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero reserved `gen` identifiers).
#![allow(dead_code)]

use crate::core_ops::{
    entry::model::{RESOURCE_ALPHA_PRIMARY, RESOURCE_BETA_PRIMARY},
    onboarding::model::{SUBJECT_ANALYTICS_ADMIN, SUBJECT_PRIVACY_AGENT},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
};

pub const DEV36_SEED_TS_SECS: i64 = 1_797_300_000;
pub const MAX_PORTAL_OPAQUE_ID_LEN: usize = 128;
pub const MAX_PORTAL_TEXT_LEN: usize = 2048;
pub const MAX_HANDLE_AVAILABILITY_LOOKUPS: u32 = 25;
pub const MIN_OP_JIT_DURATION_SECS: i64 = 60;
pub const MAX_OP_JIT_DURATION_SECS: i64 = 3_600;

pub const SEED_RESTRICTION_APPEAL_ID: &str = "restr-appeal-1";
pub const SEED_RESTRICTION_SIBLING_ID: &str = "restr-sibling-2";
pub const SEED_RESTRICTION_BETA_ID: &str = "restr-beta-1";
pub const SEED_DIAGNOSTIC_REF_ID: &str = "op-diag-alpha-1";
pub const SEED_DIAGNOSTIC_BETA_REF_ID: &str = "op-diag-beta-1";
pub const SEED_PLAN_ALPHA_ID: &str = "pol-alpha-plan";
pub const SEED_PLAN_BETA_ID: &str = "pol-beta-plan";

pub const PORTAL_NON_CLAIM_NOTICE_EN: &str = "OBSERVED_ONLY functional test portal: no live Telegram messaging, no external OP auth claims, and no live billing/payment provider (FC-PLAN-PAYMENTS remains PROPOSED).";

// ============================================================================
// Closed Error Model (`common.schema.json#/$defs/Error`)
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortalFieldError {
    pub field: String,
    pub reason: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PortalError {
    pub status: u16,
    pub code: &'static str,
    pub detail_code: &'static str,
    pub retryable: bool,
    pub field_errors: Vec<PortalFieldError>,
}

impl PortalError {
    pub const fn with_code(
        status: u16,
        code: &'static str,
        detail: &'static str,
        retryable: bool,
    ) -> Self {
        Self {
            status,
            code,
            detail_code: detail,
            retryable,
            field_errors: Vec::new(),
        }
    }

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
            field_errors: vec![PortalFieldError {
                field: field.into(),
                reason: reason.into(),
            }],
        }
    }

    pub const fn unauthenticated(detail: &'static str) -> Self {
        Self::with_code(401, "UNAUTHENTICATED", detail, false)
    }

    pub const fn forbidden(detail: &'static str) -> Self {
        Self::with_code(403, "FORBIDDEN", detail, false)
    }

    pub const fn forbidden_with_code(code: &'static str, detail: &'static str) -> Self {
        Self::with_code(403, code, detail, false)
    }

    pub const fn op_lane_required() -> Self {
        Self::with_code(403, "OP_LANE_REQUIRED", "OP_LANE_REQUIRED", false)
    }

    pub const fn step_up_required(detail: &'static str) -> Self {
        Self::with_code(403, "STEP_UP_REQUIRED", detail, false)
    }

    pub const fn step_up_expired(detail: &'static str) -> Self {
        Self::with_code(403, "STEP_UP_EXPIRED", detail, false)
    }

    pub fn quota_exceeded(remaining: u32, limit: u32, used: u32) -> Self {
        Self {
            status: 403,
            code: "QUOTA_EXCEEDED",
            detail_code: "QUOTA_EXCEEDED",
            retryable: false,
            field_errors: vec![PortalFieldError {
                field: "quota".to_owned(),
                reason: format!("remaining={remaining},limit={limit},used={used}"),
            }],
        }
    }

    pub const fn not_found(detail: &'static str) -> Self {
        Self::with_code(404, "NOT_FOUND", detail, false)
    }

    pub const fn not_found_with_code(code: &'static str, detail: &'static str) -> Self {
        Self::with_code(404, code, detail, false)
    }

    pub const fn version_conflict(detail: &'static str) -> Self {
        Self::with_code(409, "VERSION_CONFLICT", detail, false)
    }

    pub const fn idempotency_conflict(detail: &'static str) -> Self {
        Self::with_code(409, "IDEMPOTENCY_CONFLICT", detail, false)
    }

    pub const fn invalid_state(detail: &'static str) -> Self {
        Self::with_code(409, "INVALID_STATE", detail, false)
    }

    pub const fn conflict_with_code(code: &'static str, detail: &'static str) -> Self {
        Self::with_code(409, code, detail, false)
    }

    pub const fn challenge_expired(detail: &'static str) -> Self {
        Self::with_code(422, "CHALLENGE_EXPIRED", detail, false)
    }

    pub const fn rate_limited(detail: &'static str) -> Self {
        Self::with_code(429, "RATE_LIMITED", detail, true)
    }

    pub const fn unavailable(detail: &'static str) -> Self {
        Self::with_code(503, "TEMPORARILY_UNAVAILABLE", detail, true)
    }

    /// Formats a closed Frozen D2 `common.schema.json#/$defs/Error` envelope.
    pub fn to_error_envelope(&self, correlation_id: &str) -> Value {
        let corr = if is_valid_opaque_id(correlation_id) {
            correlation_id
        } else {
            "corr-portal"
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

impl fmt::Display for PortalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PORTAL:{}:{}", self.code, self.detail_code)
    }
}

impl Error for PortalError {}

// ============================================================================
// Role-Free Portal Capabilities
// ============================================================================

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
pub enum PortalCapability {
    PortalRead,
    PortalSupportRead,
    PortalSupportSelf,
    PortalSupportTeam,
    PortalSupportAppeal,
    PortalOpRead,
    PortalOpCase,
    PortalOpJitAuthorize,
    PortalProfileSelf,
    PortalProfileVisible,
    PortalHandleSelf,
    PortalHandleReissue,
    PortalPlanRead,
    PortalPlanManage,
}

impl PortalCapability {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PortalRead => "portal.read",
            Self::PortalSupportRead => "portal.support.read",
            Self::PortalSupportSelf => "portal.support.self",
            Self::PortalSupportTeam => "portal.support.team",
            Self::PortalSupportAppeal => "portal.support.appeal",
            Self::PortalOpRead => "portal.op.read",
            Self::PortalOpCase => "portal.op.case",
            Self::PortalOpJitAuthorize => "portal.op.jit_authorize",
            Self::PortalProfileSelf => "portal.profile.self",
            Self::PortalProfileVisible => "portal.profile.visible",
            Self::PortalHandleSelf => "portal.handle.self",
            Self::PortalHandleReissue => "portal.handle.reissue",
            Self::PortalPlanRead => "portal.plan.read",
            Self::PortalPlanManage => "portal.plan.manage",
        }
    }

    pub const fn is_op_lane(self) -> bool {
        matches!(
            self,
            Self::PortalOpRead | Self::PortalOpCase | Self::PortalOpJitAuthorize
        )
    }

    pub const ALL: [PortalCapability; 14] = [
        Self::PortalRead,
        Self::PortalSupportRead,
        Self::PortalSupportSelf,
        Self::PortalSupportTeam,
        Self::PortalSupportAppeal,
        Self::PortalOpRead,
        Self::PortalOpCase,
        Self::PortalOpJitAuthorize,
        Self::PortalProfileSelf,
        Self::PortalProfileVisible,
        Self::PortalHandleSelf,
        Self::PortalHandleReissue,
        Self::PortalPlanRead,
        Self::PortalPlanManage,
    ];

    pub const NON_OP_ALL: [PortalCapability; 11] = [
        Self::PortalRead,
        Self::PortalSupportRead,
        Self::PortalSupportSelf,
        Self::PortalSupportTeam,
        Self::PortalSupportAppeal,
        Self::PortalProfileSelf,
        Self::PortalProfileVisible,
        Self::PortalHandleSelf,
        Self::PortalHandleReissue,
        Self::PortalPlanRead,
        Self::PortalPlanManage,
    ];
}

// ============================================================================
// Support, Appeals & Redacted Diagnostic Link Domain Records
// ============================================================================

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TicketKind {
    #[default]
    General,
    Appeal,
}

impl TicketKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::General => "GENERAL",
            Self::Appeal => "APPEAL",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TicketState {
    #[default]
    Open,
    Assigned,
    Escalated,
    Closed,
    Reopened,
}

impl TicketState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Open => "OPEN",
            Self::Assigned => "ASSIGNED",
            Self::Escalated => "ESCALATED",
            Self::Closed => "CLOSED",
            Self::Reopened => "REOPENED",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TicketMessageVisibility {
    #[default]
    Public,
    Internal,
}

impl TicketMessageVisibility {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Public => "PUBLIC",
            Self::Internal => "INTERNAL",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AppealDecision {
    Uphold,
    Overturn,
    Reduce,
}

impl AppealDecision {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Uphold => "UPHOLD",
            Self::Overturn => "OVERTURN",
            Self::Reduce => "REDUCE",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RestrictionStatus {
    #[default]
    Active,
    Upheld,
    Overturned,
    Reduced,
}

impl RestrictionStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Active => "ACTIVE",
            Self::Upheld => "UPHELD",
            Self::Overturned => "OVERTURNED",
            Self::Reduced => "REDUCED",
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SupportHoursRecord {
    pub community_id: String,
    pub tenant_id: String,
    pub timezone: String,
    pub schedule_label: String,
    pub available_now: bool,
    pub response_sla_minutes: u32,
    pub non_urgent_notice: String,
    pub updated_at_secs: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TicketMessageRecord {
    pub message_id: String,
    pub author_subject_id: String,
    pub visibility: TicketMessageVisibility,
    pub body: String,
    pub created_at_secs: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LinkedDiagnosticRef {
    pub diagnostic_ref_id: String,
    pub operation_id: String,
    pub visibility: String,
    pub linked_at_secs: i64,
    pub linked_by: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SupportTicketRecord {
    pub ticket_id: String,
    pub tenant_id: String,
    pub community_id: String,
    pub author_subject_id: String,
    pub kind: TicketKind,
    pub state: TicketState,
    pub subject_title: String,
    pub body: String,
    pub restriction_id: Option<String>,
    pub topic_resource_id: Option<String>,
    pub assignee_id: Option<String>,
    pub escalated_queue_id: Option<String>,
    pub resolution_note: Option<String>,
    pub appeal_decision: Option<AppealDecision>,
    pub appeal_reason_code: Option<String>,
    pub messages: Vec<TicketMessageRecord>,
    pub linked_diagnostics: Vec<LinkedDiagnosticRef>,
    pub version: u64,
    pub created_at_secs: i64,
    pub updated_at_secs: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AppealableRestrictionRecord {
    pub restriction_id: String,
    pub tenant_id: String,
    pub community_id: String,
    pub resource_id: String,
    pub subject_id: String,
    pub kind: String,
    pub status: RestrictionStatus,
    pub reason_code: String,
    pub appeal_ticket_id: Option<String>,
    pub version: u64,
    pub created_at_secs: i64,
    pub updated_at_secs: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RedactedDiagnosticRecord {
    pub diagnostic_ref_id: String,
    pub operation_id: String,
    pub tenant_id: String,
    pub resource_id: String,
    pub visibility: String,
    pub reason_codes: Vec<String>,
    pub summary: String,
    pub tenant_redacted: bool,
    pub secrets_stripped: bool,
    pub created_at_secs: i64,
}

// ============================================================================
// OP Case & JIT Authorization Records
// ============================================================================

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OpCaseStateKind {
    #[default]
    Open,
    Closed,
}

impl OpCaseStateKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Open => "OPEN",
            Self::Closed => "CLOSED",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OpJitStateKind {
    #[default]
    Pending,
    Active,
    Denied,
    Revoked,
    Expired,
}

impl OpJitStateKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "PENDING",
            Self::Active => "ACTIVE",
            Self::Denied => "DENIED",
            Self::Revoked => "REVOKED",
            Self::Expired => "EXPIRED",
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OpCaseRecord {
    pub case_id: String,
    pub tenant_id: String,
    pub ticket_id: String,
    pub target_resource_id: String,
    pub requester_id: String,
    pub reason: String,
    pub duration_seconds: i64,
    pub state: OpCaseStateKind,
    pub version: u64,
    pub created_at_secs: i64,
    pub updated_at_secs: i64,
    pub closed_at_secs: Option<i64>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OpJitGrantRecord {
    pub jit_id: String,
    pub case_id: String,
    pub tenant_id: String,
    pub requester_id: String,
    pub approver_id: Option<String>,
    pub actions: Vec<String>,
    pub duration_seconds: i64,
    pub state: OpJitStateKind,
    pub reason: Option<String>,
    pub version: u64,
    pub created_at_secs: i64,
    pub approved_at_secs: Option<i64>,
    pub expires_at_secs: Option<i64>,
    pub revoked_at_secs: Option<i64>,
}

// ============================================================================
// Voluntary Profile & Global Handle Registry Records
// ============================================================================

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProfileVisibility {
    #[default]
    Private,
    Community,
    Public,
}

impl ProfileVisibility {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Private => "PRIVATE",
            Self::Community => "COMMUNITY",
            Self::Public => "PUBLIC",
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProfileRecord {
    pub profile_id: String,
    pub subject_id: String,
    pub tenant_id: String,
    pub notice_version: String,
    pub opt_in: bool,
    pub display_name: Option<String>,
    pub bio: Option<String>,
    pub preferred_badge: Option<String>,
    pub visibility: ProfileVisibility,
    pub published_fields: Vec<String>,
    pub deleted: bool,
    pub delete_reason_code: Option<String>,
    pub delete_confirmation_ref: Option<String>,
    pub generation: u64,
    pub version: u64,
    pub created_at_secs: i64,
    pub updated_at_secs: i64,
    pub deleted_at_secs: Option<i64>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum HandleState {
    #[default]
    Available,
    Claimed,
    Quarantined,
}

impl HandleState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Available => "AVAILABLE",
            Self::Claimed => "CLAIMED",
            Self::Quarantined => "QUARANTINED",
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HandleRecord {
    pub reservation_id: String,
    pub normalized_handle: String,
    pub owner_subject_id: Option<String>,
    pub tenant_id: Option<String>,
    pub state: HandleState,
    pub generation: u64,
    pub handle_link_token: String,
    pub last_reissue_reason: Option<String>,
    pub version: u64,
    pub updated_at_secs: i64,
}

// ============================================================================
// Freemium Plans, Entitlements & Quotas Records (No Billing/Payments)
// ============================================================================

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PlanTier {
    #[default]
    Free,
    Pro,
    Enterprise,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanQuotaLimits {
    pub max_rules: u32,
    pub max_resources: u32,
    pub max_exports_per_day: u32,
    pub retention_days: u32,
    pub custom_spaces_enabled: bool,
}

impl PlanTier {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Free => "FREE",
            Self::Pro => "PRO",
            Self::Enterprise => "ENTERPRISE",
        }
    }

    pub const fn limits(self) -> PlanQuotaLimits {
        match self {
            Self::Free => PlanQuotaLimits {
                max_rules: 2,
                max_resources: 2,
                max_exports_per_day: 1,
                retention_days: 7,
                custom_spaces_enabled: false,
            },
            Self::Pro => PlanQuotaLimits {
                max_rules: 20,
                max_resources: 10,
                max_exports_per_day: 20,
                retention_days: 90,
                custom_spaces_enabled: true,
            },
            Self::Enterprise => PlanQuotaLimits {
                max_rules: 200,
                max_resources: 100,
                max_exports_per_day: 200,
                retention_days: 365,
                custom_spaces_enabled: true,
            },
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TenantPlanRecord {
    pub plan_id: String,
    pub tenant_id: String,
    pub tier: PlanTier,
    pub rules_used: u32,
    pub resources_used: u32,
    pub exports_used: u32,
    pub entitlement_grants_admin_rights: bool,
    pub billing_payments_enabled: bool,
    pub downgrade_preserved_data: bool,
    pub downgrade_preserved_capabilities: Vec<String>,
    pub last_change_reason: Option<String>,
    pub version: u64,
    pub updated_at_secs: i64,
}

// ============================================================================
// Idempotency, Commit Receipts & Audit Records
// ============================================================================

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PortalIdempotencyRecord {
    pub command_id: String,
    pub subject_id: String,
    pub payload_sha256: String,
    pub response: Value,
    pub recorded_at_secs: i64,
}

impl Default for PortalIdempotencyRecord {
    fn default() -> Self {
        Self {
            command_id: String::new(),
            subject_id: String::new(),
            payload_sha256: String::new(),
            response: Value::Null,
            recorded_at_secs: 0,
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PortalCommitReceipt {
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
pub struct PortalAuditEntry {
    pub id: String,
    pub at_secs: i64,
    pub tenant_id: String,
    pub actor_id: String,
    pub command_id: String,
    pub target_id: String,
    pub outcome_state: String,
    pub is_op_lane: bool,
    pub summary: String,
}

// ============================================================================
// Persisted Aggregate: `PortalState` (`MfaState::portal`)
// ============================================================================

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PortalState {
    pub version: u64,
    pub support_hours: BTreeMap<String, SupportHoursRecord>,
    pub tickets: BTreeMap<String, SupportTicketRecord>,
    pub appealable_restrictions: BTreeMap<String, AppealableRestrictionRecord>,
    pub redacted_diagnostics: BTreeMap<String, RedactedDiagnosticRecord>,
    pub op_cases: BTreeMap<String, OpCaseRecord>,
    pub jit_grants: BTreeMap<String, OpJitGrantRecord>,
    pub profiles: BTreeMap<String, ProfileRecord>,
    pub profile_delete_watermark: u64,
    pub profile_cache_ack_generation: u64,
    pub handles: BTreeMap<String, HandleRecord>,
    pub handle_lookup_counts: BTreeMap<String, u32>,
    pub plans: BTreeMap<String, TenantPlanRecord>,
    /// Keyed by `"{tenant_id}:{subject_id}"`.
    pub capabilities: BTreeMap<String, BTreeSet<PortalCapability>>,
    /// Dedicated OP-lane eligible subjects (strictly separated from tenant-only actors).
    pub op_actors: BTreeSet<String>,
    /// Keyed by `"{command_id}:{subject_id}:{idempotency_key}"`.
    pub idempotency: BTreeMap<String, PortalIdempotencyRecord>,
    pub commit_receipts: Vec<PortalCommitReceipt>,
    pub audit_log: Vec<PortalAuditEntry>,
    pub next_seq: u64,
}

impl PortalState {
    pub fn alloc_seq(&mut self) -> u64 {
        self.next_seq = self.next_seq.saturating_add(1).max(1);
        self.next_seq
    }

    pub fn bump_version(&mut self) -> u64 {
        self.version = self.version.saturating_add(1).max(1);
        self.version
    }

    pub fn cap_key(tenant_id: &str, subject_id: &str) -> String {
        format!("{tenant_id}:{subject_id}")
    }

    pub fn idempotency_key(command_id: &str, subject_id: &str, key: &str) -> String {
        format!("{command_id}:{subject_id}:{key}")
    }

    pub fn has_capability(
        &self,
        tenant_id: &str,
        subject_id: &str,
        cap: PortalCapability,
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
        caps: &[PortalCapability],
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
        cap: PortalCapability,
    ) {
        let key = Self::cap_key(tenant_id, subject_id);
        if let Some(set) = self.capabilities.get_mut(&key) {
            set.remove(&cap);
        }
    }

    pub fn is_op_actor(&self, subject_id: &str) -> bool {
        !subject_id.is_empty() && self.op_actors.contains(subject_id)
    }

    pub fn profile_by_id(&self, profile_id: &str) -> Option<&ProfileRecord> {
        self.profiles.values().find(|p| p.profile_id == profile_id)
    }

    pub fn handle_by_reservation_id(&self, reservation_id: &str) -> Option<&HandleRecord> {
        self.handles
            .values()
            .find(|h| h.reservation_id == reservation_id)
    }

    pub fn handle_by_reservation_id_mut(
        &mut self,
        reservation_id: &str,
    ) -> Option<&mut HandleRecord> {
        self.handles
            .values_mut()
            .find(|h| h.reservation_id == reservation_id)
    }

    /// Idempotently seeds deterministic DEV-36 support hours, appealable restrictions,
    /// redacted diagnostic refs, default FREE plan records, and role-free capabilities
    /// for `proj-alpha` (`comm-alpha`, `res-alpha-1`) and isolated `proj-beta`
    /// (`comm-beta`, `res-beta-1`).
    ///
    /// Returns `true` if `self` was newly seeded.
    pub fn seed_synthetic_dev36(&mut self, now_secs: i64) -> bool {
        if self.plans.contains_key("proj-alpha") && self.plans.contains_key("proj-beta") {
            return false;
        }

        let ts = if now_secs > 0 {
            now_secs
        } else {
            DEV36_SEED_TS_SECS
        };
        if self.version == 0 {
            self.version = 1;
        }

        // 1. Dedicated OP-lane actors (strictly separated from tenant-only owner/admin/mod/member).
        // Includes both canonical runtime constants (`subj-dev28-privacy`, `subj-dev28-analyst`)
        // and specification aliases (`subj-dev25-privacy`, `subj-dev25-analytics`).
        let op_actor_ids = [
            "subj-dev25-owner-diag",
            SUBJECT_PRIVACY_AGENT,
            SUBJECT_ANALYTICS_ADMIN,
            "subj-dev25-privacy",
            "subj-dev25-analytics",
        ];
        for actor in op_actor_ids {
            self.op_actors.insert(actor.to_owned());
        }

        // 2. Role-free capabilities (`API_SEAMS.md` section 6):
        // - proj-alpha owner, admin: all 11 non-OP capabilities (NO OP lane!)
        // - proj-alpha OP actors: all 14 capabilities (including OP read/case/jit_authorize)
        // - proj-alpha mod: read, support.{read,self,team,appeal}, profile.{self,visible}, handle.self, plan.read
        // - proj-alpha member: read, support.{read,self}, profile.{self,visible}, handle.self, plan.read
        // - proj-alpha applicant / applicant_2: NONE
        // - proj-beta foreign_owner: NON_OP_ALL on proj-beta ONLY (404 on proj-alpha)
        let mod_caps = [
            PortalCapability::PortalRead,
            PortalCapability::PortalSupportRead,
            PortalCapability::PortalSupportSelf,
            PortalCapability::PortalSupportTeam,
            PortalCapability::PortalSupportAppeal,
            PortalCapability::PortalProfileSelf,
            PortalCapability::PortalProfileVisible,
            PortalCapability::PortalHandleSelf,
            PortalCapability::PortalPlanRead,
        ];
        let member_caps = [
            PortalCapability::PortalRead,
            PortalCapability::PortalSupportRead,
            PortalCapability::PortalSupportSelf,
            PortalCapability::PortalProfileSelf,
            PortalCapability::PortalProfileVisible,
            PortalCapability::PortalHandleSelf,
            PortalCapability::PortalPlanRead,
        ];

        self.grant_capabilities("proj-alpha", "subj-dev25-owner", &PortalCapability::NON_OP_ALL);
        self.grant_capabilities("proj-alpha", "subj-dev25-admin", &PortalCapability::NON_OP_ALL);
        for actor in op_actor_ids {
            self.grant_capabilities("proj-alpha", actor, &PortalCapability::ALL);
        }
        self.grant_capabilities("proj-alpha", "subj-dev25-mod", &mod_caps);
        self.grant_capabilities("proj-alpha", "subj-dev25-member", &member_caps);
        self.grant_capabilities("proj-beta", "subj-dev25-foreign", &PortalCapability::NON_OP_ALL);

        // 3. Support availability hours (`comm-alpha`, `comm-beta`)
        self.support_hours
            .entry("comm-alpha".to_owned())
            .or_insert_with(|| SupportHoursRecord {
                community_id: "comm-alpha".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                timezone: "UTC".to_owned(),
                schedule_label: "Mon-Fri 09:00-18:00 UTC".to_owned(),
                available_now: true,
                response_sla_minutes: 60,
                non_urgent_notice:
                    "Standard support queue; urgent safety incidents use dedicated escalation."
                        .to_owned(),
                updated_at_secs: ts,
            });
        self.support_hours
            .entry("comm-beta".to_owned())
            .or_insert_with(|| SupportHoursRecord {
                community_id: "comm-beta".to_owned(),
                tenant_id: "proj-beta".to_owned(),
                timezone: "UTC".to_owned(),
                schedule_label: "Mon-Fri 10:00-17:00 UTC".to_owned(),
                available_now: true,
                response_sla_minutes: 120,
                non_urgent_notice: "Foreign tenant beta support queue.".to_owned(),
                updated_at_secs: ts,
            });

        // 4. Appealable restrictions (`restr-appeal-1` + isolated sibling `restr-sibling-2` on member)
        self.appealable_restrictions
            .entry(SEED_RESTRICTION_APPEAL_ID.to_owned())
            .or_insert_with(|| AppealableRestrictionRecord {
                restriction_id: SEED_RESTRICTION_APPEAL_ID.to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                subject_id: "subj-dev25-member".to_owned(),
                kind: "MUTE".to_owned(),
                status: RestrictionStatus::Active,
                reason_code: "FLOOD_TEMPORARY_MUTE".to_owned(),
                appeal_ticket_id: None,
                version: 1,
                created_at_secs: ts,
                updated_at_secs: ts,
            });
        self.appealable_restrictions
            .entry(SEED_RESTRICTION_SIBLING_ID.to_owned())
            .or_insert_with(|| AppealableRestrictionRecord {
                restriction_id: SEED_RESTRICTION_SIBLING_ID.to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                subject_id: "subj-dev25-member".to_owned(),
                kind: "TOPIC_RESTRICT".to_owned(),
                status: RestrictionStatus::Active,
                reason_code: "TOPIC_POSTING_COOLDOWN".to_owned(),
                appeal_ticket_id: None,
                version: 1,
                created_at_secs: ts,
                updated_at_secs: ts,
            });
        self.appealable_restrictions
            .entry(SEED_RESTRICTION_BETA_ID.to_owned())
            .or_insert_with(|| AppealableRestrictionRecord {
                restriction_id: SEED_RESTRICTION_BETA_ID.to_owned(),
                tenant_id: "proj-beta".to_owned(),
                community_id: "comm-beta".to_owned(),
                resource_id: RESOURCE_BETA_PRIMARY.to_owned(),
                subject_id: "subj-dev25-foreign".to_owned(),
                kind: "MUTE".to_owned(),
                status: RestrictionStatus::Active,
                reason_code: "BETA_SYNTHETIC_MUTE".to_owned(),
                appeal_ticket_id: None,
                version: 1,
                created_at_secs: ts,
                updated_at_secs: ts,
            });

        // 5. Redacted diagnostic references (`op-diag-alpha-1`, isolated `op-diag-beta-1`)
        self.redacted_diagnostics
            .entry(SEED_DIAGNOSTIC_REF_ID.to_owned())
            .or_insert_with(|| RedactedDiagnosticRecord {
                diagnostic_ref_id: SEED_DIAGNOSTIC_REF_ID.to_owned(),
                operation_id: SEED_DIAGNOSTIC_REF_ID.to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                visibility: "OP_REDACTED".to_owned(),
                reason_codes: vec![
                    "SYNTHETIC_DELIVERY_DEGRADED".to_owned(),
                    "OUTBOX_RETRY_BOUNDED".to_owned(),
                ],
                summary:
                    "Redacted OP diagnostic snapshot: bounded synthetic worker retry; zero tenant secrets."
                        .to_owned(),
                tenant_redacted: true,
                secrets_stripped: true,
                created_at_secs: ts,
            });
        self.redacted_diagnostics
            .entry(SEED_DIAGNOSTIC_BETA_REF_ID.to_owned())
            .or_insert_with(|| RedactedDiagnosticRecord {
                diagnostic_ref_id: SEED_DIAGNOSTIC_BETA_REF_ID.to_owned(),
                operation_id: SEED_DIAGNOSTIC_BETA_REF_ID.to_owned(),
                tenant_id: "proj-beta".to_owned(),
                resource_id: RESOURCE_BETA_PRIMARY.to_owned(),
                visibility: "OP_REDACTED".to_owned(),
                reason_codes: vec!["BETA_DIAG_REDACT".to_owned()],
                summary: "Foreign tenant beta redacted diagnostic reference.".to_owned(),
                tenant_redacted: true,
                secrets_stripped: true,
                created_at_secs: ts,
            });

        // 6. Default `FREE` plan records (`pol-alpha-plan`, `pol-beta-plan`)
        let preserved = vec![
            "read".to_owned(),
            "support".to_owned(),
            "export".to_owned(),
            "correction".to_owned(),
        ];
        self.plans
            .entry("proj-alpha".to_owned())
            .or_insert_with(|| TenantPlanRecord {
                plan_id: SEED_PLAN_ALPHA_ID.to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                tier: PlanTier::Free,
                rules_used: 0,
                resources_used: 1,
                exports_used: 0,
                entitlement_grants_admin_rights: false,
                billing_payments_enabled: false,
                downgrade_preserved_data: true,
                downgrade_preserved_capabilities: preserved.clone(),
                last_change_reason: None,
                version: 1,
                updated_at_secs: ts,
            });
        self.plans
            .entry("proj-beta".to_owned())
            .or_insert_with(|| TenantPlanRecord {
                plan_id: SEED_PLAN_BETA_ID.to_owned(),
                tenant_id: "proj-beta".to_owned(),
                tier: PlanTier::Free,
                rules_used: 0,
                resources_used: 1,
                exports_used: 0,
                entitlement_grants_admin_rights: false,
                billing_payments_enabled: false,
                downgrade_preserved_data: true,
                downgrade_preserved_capabilities: preserved,
                last_change_reason: None,
                version: 1,
                updated_at_secs: ts,
            });

        true
    }
}

pub fn seed_dev36_fixtures(portal: &mut PortalState, now_secs: i64) -> bool {
    portal.seed_synthetic_dev36(now_secs)
}

pub fn is_valid_opaque_id(value: &str) -> bool {
    let count = value.chars().count();
    count >= 1
        && count <= MAX_PORTAL_OPAQUE_ID_LEN
        && !value.chars().any(char::is_control)
        && !value.contains('<')
        && !value.contains('>')
}

/// Normalizes a candidate global handle (`trim`, strip leading `@`, ASCII lowercase)
/// and validates `^[a-z0-9_]{3,24}$`.
pub fn normalize_global_handle(raw: &str) -> Result<String, PortalError> {
    let trimmed = raw.trim();
    let without_at = trimmed.strip_prefix('@').unwrap_or(trimmed);
    let lower = without_at.to_ascii_lowercase();
    let len = lower.len();
    if !(3..=24).contains(&len)
        || !lower
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    {
        return Err(PortalError::invalid_request_field(
            "HANDLE_INVALID",
            "input.handle",
            "FORMAT",
        ));
    }
    Ok(lower)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_synthetic_dev36_is_idempotent_isolated_and_serde_roundtrips() {
        let mut state = PortalState::default();
        assert!(state.seed_synthetic_dev36(DEV36_SEED_TS_SECS));
        assert!(!state.seed_synthetic_dev36(DEV36_SEED_TS_SECS));

        assert_eq!(state.version, 1);
        assert!(state.support_hours.contains_key("comm-alpha"));
        assert!(state.appealable_restrictions.contains_key(SEED_RESTRICTION_APPEAL_ID));
        assert!(state.appealable_restrictions.contains_key(SEED_RESTRICTION_SIBLING_ID));
        assert!(state.redacted_diagnostics.contains_key(SEED_DIAGNOSTIC_REF_ID));
        assert_eq!(state.plans["proj-alpha"].plan_id, SEED_PLAN_ALPHA_ID);
        assert_eq!(state.plans["proj-alpha"].tier, PlanTier::Free);
        assert!(!state.plans["proj-alpha"].entitlement_grants_admin_rights);
        assert!(!state.plans["proj-alpha"].billing_payments_enabled);
        assert!(state.profiles.is_empty());
        assert!(state.handles.is_empty());

        // Strict OP separation
        assert!(!state.is_op_actor("subj-dev25-owner"));
        assert!(!state.is_op_actor("subj-dev25-admin"));
        assert!(!state.is_op_actor("subj-dev25-mod"));
        assert!(!state.is_op_actor("subj-dev25-member"));
        assert!(state.is_op_actor("subj-dev25-owner-diag"));
        assert!(state.is_op_actor(SUBJECT_PRIVACY_AGENT));
        assert!(state.is_op_actor(SUBJECT_ANALYTICS_ADMIN));

        assert!(!state.has_capability(
            "proj-alpha",
            "subj-dev25-owner",
            PortalCapability::PortalOpCase
        ));
        assert!(state.has_capability(
            "proj-alpha",
            "subj-dev25-owner",
            PortalCapability::PortalPlanManage
        ));
        assert!(state.has_capability(
            "proj-alpha",
            "subj-dev25-owner-diag",
            PortalCapability::PortalOpJitAuthorize
        ));
        assert!(!state.has_capability(
            "proj-alpha",
            "subj-dev25-mod",
            PortalCapability::PortalPlanManage
        ));
        assert!(!state.has_capability(
            "proj-alpha",
            "subj-dev25-member",
            PortalCapability::PortalSupportTeam
        ));
        assert!(!state.has_capability(
            "proj-alpha",
            "subj-dev25-foreign",
            PortalCapability::PortalRead
        ));
        assert!(state.has_capability(
            "proj-beta",
            "subj-dev25-foreign",
            PortalCapability::PortalPlanManage
        ));

        // Handle normalization
        assert_eq!(
            normalize_global_handle("  @Nova_Handle ").expect("valid handle"),
            "nova_handle"
        );
        assert!(normalize_global_handle("ab").is_err());
        assert!(normalize_global_handle("bad-dash").is_err());

        // Plan tier limits
        assert_eq!(PlanTier::Free.limits().max_rules, 2);
        assert_eq!(PlanTier::Pro.limits().max_rules, 20);
        assert_eq!(PlanTier::Enterprise.limits().max_rules, 200);

        // JSON serde roundtrip
        let encoded = serde_json::to_string(&state).expect("serialize portal state");
        let decoded: PortalState =
            serde_json::from_str(&encoded).expect("deserialize portal state");
        assert_eq!(decoded, state);
    }
}

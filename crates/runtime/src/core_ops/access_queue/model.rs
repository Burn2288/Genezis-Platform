//! DEV-30 Wave 1 (S1): Authoritative Decision Queue & Admission Decisions domain model
//! persisted inside `MfaState::access_queue`.
//!
//! Security & architectural invariants:
//! - Strictly fail-closed: role labels NEVER grant capabilities; every action checks
//!   explicit `AccessQueueState::subject_capabilities` (and live `AuthorityState`).
//! - Uses caller-supplied UTC `now_secs` only; zero ambient `chrono::Utc::now()` / `Local::now()`.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero reserved `gen` identifiers).
#![allow(dead_code)]

use crate::core_ops::{
    entry::model::{EntryControlState, RESOURCE_ALPHA_PRIMARY, RESOURCE_BETA_PRIMARY},
    onboarding::model::SUBJECT_APPLICANT_2,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
};

pub const DEV30_SEED_TS_SECS: i64 = 1_796_700_000;
pub const MAX_ACCESS_OPAQUE_ID_LEN: usize = 128;
pub const MAX_DECISION_REASON_LEN: usize = 2048;

pub const SEED_REQUEST_ALPHA_1: &str = "areq-dev30-alpha-1";
pub const SEED_REQUEST_BETA_1: &str = "areq-dev30-beta-1";

// ============================================================================
// Closed Error Model (`common.schema.json#/$defs/Error`)
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccessFieldError {
    pub field: String,
    pub reason: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccessQueueError {
    pub status: u16,
    pub code: &'static str,
    pub detail_code: &'static str,
    pub retryable: bool,
    pub field_errors: Vec<AccessFieldError>,
}

impl AccessQueueError {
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
            field_errors: vec![AccessFieldError {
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
            "corr-access-queue"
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

impl fmt::Display for AccessQueueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ACCESS_QUEUE:{}:{}", self.code, self.detail_code)
    }
}

impl Error for AccessQueueError {}

// ============================================================================
// Domain Enums & Role-Free Capabilities
// ============================================================================

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
pub enum AccessCapability {
    AccessRead,
    RequestDecide,
    RequestOverride,
    AccessSelf,
}

impl AccessCapability {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AccessRead => "access.read",
            Self::RequestDecide => "request.decide",
            Self::RequestOverride => "request.override",
            Self::AccessSelf => "access.self",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AccessRequestKind {
    #[default]
    Join,
    Additional,
}

impl AccessRequestKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Join => "JOIN",
            Self::Additional => "ADDITIONAL",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AccessRequestState {
    #[default]
    Pending,
    Approved,
    Declined,
    Expired,
    Cancelled,
}

impl AccessRequestState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "PENDING",
            Self::Approved => "APPROVED",
            Self::Declined => "DECLINED",
            Self::Expired => "EXPIRED",
            Self::Cancelled => "CANCELLED",
        }
    }

    pub const fn is_decided(self) -> bool {
        matches!(self, Self::Approved | Self::Declined)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AccessDecision {
    #[default]
    Approve,
    Decline,
}

impl AccessDecision {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Approve => "APPROVE",
            Self::Decline => "DECLINE",
        }
    }

    pub const fn to_request_state(self) -> AccessRequestState {
        match self {
            Self::Approve => AccessRequestState::Approved,
            Self::Decline => AccessRequestState::Declined,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DecisionActionKind {
    #[default]
    AutoEnqueue,
    ManualRequest,
    InitialDecide,
    OwnerOverride,
    Cancel,
}

impl DecisionActionKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AutoEnqueue => "AUTO_ENQUEUE",
            Self::ManualRequest => "MANUAL_REQUEST",
            Self::InitialDecide => "INITIAL_DECIDE",
            Self::OwnerOverride => "OWNER_OVERRIDE",
            Self::Cancel => "CANCEL",
        }
    }
}

// ============================================================================
// Persisted Entities & Immutable Decision History
// ============================================================================

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DecisionHistoryEntry {
    pub seq: u64,
    pub version_after: u64,
    pub action: DecisionActionKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_state: Option<AccessRequestState>,
    pub to_state: AccessRequestState,
    pub actor_subject_id: String,
    pub actor_role_label: String,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operation_id: Option<String>,
    pub created_at_secs: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AccessRequestRecord {
    pub id: String,
    pub version: u64,
    pub created_at_secs: i64,
    pub updated_at_secs: i64,
    pub tenant_id: String,
    pub community_id: String,
    pub subject_id: String,
    pub resource_id: String,
    pub kind: AccessRequestKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision_reason: Option<String>,
    pub state: AccessRequestState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submission_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub episode_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guard_query_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_operation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decided_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decided_at_secs: Option<i64>,
    pub overridden: bool,
    pub applicant_label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_summary: Option<String>,
    #[serde(default)]
    pub history: Vec<DecisionHistoryEntry>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AccessIdempotencyRecord {
    pub command_id: String,
    pub subject_id: String,
    pub payload_sha256: String,
    pub response: Value,
    pub recorded_at_secs: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AccessCommitReceipt {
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
pub struct AccessAuditEvent {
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
// Authoritative Persisted Aggregate (`MfaState::access_queue`)
// ============================================================================

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AccessQueueState {
    /// Keyed by `AccessRequestRecord::id`.
    pub requests: BTreeMap<String, AccessRequestRecord>,
    /// Global append-only decision history log (immutable across decide & override).
    pub history: Vec<DecisionHistoryEntry>,
    /// Explicit role-free capability grants keyed by `"{tenant_id}:{subject_id}"`.
    pub subject_capabilities: BTreeMap<String, BTreeSet<String>>,
    /// Keyed by `"{command_id}:{subject_id}:{idempotency_key}"`.
    pub idempotency: BTreeMap<String, AccessIdempotencyRecord>,
    pub commit_receipts: Vec<AccessCommitReceipt>,
    pub audit_events: Vec<AccessAuditEvent>,
    pub seq: u64,
}

impl AccessQueueState {
    pub fn next_seq(&mut self) -> u64 {
        self.seq = self.seq.saturating_add(1);
        self.seq
    }

    pub fn subject_cap_key(tenant_id: &str, subject_id: &str) -> String {
        format!("{tenant_id}:{subject_id}")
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

    pub fn has_access_capability(
        &self,
        tenant_id: &str,
        subject_id: &str,
        cap: AccessCapability,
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

    pub fn latest_request_for_subject(
        &self,
        tenant_id: &str,
        subject_id: &str,
        resource_id: Option<&str>,
    ) -> Option<&AccessRequestRecord> {
        self.requests
            .values()
            .filter(|r| {
                r.tenant_id == tenant_id
                    && r.subject_id == subject_id
                    && resource_id.is_none_or(|rid| r.resource_id == rid)
            })
            .max_by_key(|r| (r.updated_at_secs, r.version, r.id.as_str()))
    }

    pub fn active_pending_for_subject(
        &self,
        tenant_id: &str,
        resource_id: &str,
        subject_id: &str,
    ) -> Option<&AccessRequestRecord> {
        self.requests.values().find(|r| {
            r.tenant_id == tenant_id
                && r.resource_id == resource_id
                && r.subject_id == subject_id
                && r.state == AccessRequestState::Pending
        })
    }
}

pub fn is_valid_opaque_id(value: &str) -> bool {
    let count = value.chars().count();
    count >= 1
        && count <= MAX_ACCESS_OPAQUE_ID_LEN
        && !value.chars().any(char::is_control)
        && !value.contains('<')
        && !value.contains('>')
}

// ============================================================================
// Deterministic Synthetic DEV-30 Fixtures (Idempotent, Zero DEV-25..29 Breakage)
// ============================================================================

/// Seeds deterministic DEV-30 role-free capabilities and 2 initial `PENDING` access
/// requests (`areq-dev30-alpha-1` on `res-alpha-1` for `SUBJECT_APPLICANT_2` and
/// `areq-dev30-beta-1` on `res-beta-1` for `proj-beta`), leaving `res-alpha-basic`,
/// `res-alpha-channel`, and `res-alpha-discussion` with 0 seeded requests so filtering
/// by an empty resource yields a clean empty queue.
///
/// Strictly read-only with respect to `EntryControlState` and never alters DEV-25..29
/// fixtures or counts. Returns `true` if `queue` was newly seeded.
pub fn seed_dev30_fixtures(
    queue: &mut AccessQueueState,
    entry: &EntryControlState,
    now_secs: i64,
) -> bool {
    if queue.requests.contains_key(SEED_REQUEST_ALPHA_1)
        && queue.requests.contains_key(SEED_REQUEST_BETA_1)
    {
        return false;
    }

    let ts = if now_secs > 0 {
        now_secs
    } else {
        DEV30_SEED_TS_SECS
    };

    // 1. Explicit role-free capabilities (NEVER derived from role labels)
    let owner_caps = [
        AccessCapability::AccessRead.as_str(),
        AccessCapability::RequestDecide.as_str(),
        AccessCapability::RequestOverride.as_str(),
    ];
    let reviewer_caps = [
        AccessCapability::AccessRead.as_str(),
        AccessCapability::RequestDecide.as_str(),
    ];
    let self_caps = [AccessCapability::AccessSelf.as_str()];

    queue.grant_capabilities("proj-alpha", "subj-dev25-owner", &owner_caps);
    queue.grant_capabilities("proj-alpha", "subj-dev25-owner-diag", &owner_caps);
    // Admin & Moderator strictly have NO `request.override`!
    queue.grant_capabilities("proj-alpha", "subj-dev25-admin", &reviewer_caps);
    queue.grant_capabilities("proj-alpha", "subj-dev25-mod", &reviewer_caps);
    queue.grant_capabilities("proj-alpha", "subj-dev25-member", &self_caps);
    queue.grant_capabilities("proj-alpha", "subj-dev25-applicant", &self_caps);
    queue.grant_capabilities("proj-alpha", SUBJECT_APPLICANT_2, &self_caps);

    // Foreign owner strictly isolated to proj-beta (ZERO grants on proj-alpha)
    queue.grant_capabilities("proj-beta", "subj-dev25-foreign", &owner_caps);

    // 2. Seed 1 clean PENDING request on `res-alpha-1` for `SUBJECT_APPLICANT_2`
    if !queue.requests.contains_key(SEED_REQUEST_ALPHA_1) {
        let alpha_mode = entry
            .policies
            .get(RESOURCE_ALPHA_PRIMARY)
            .map(|p| p.mode.as_str().to_owned())
            .unwrap_or_else(|| "STRICT".to_owned());
        let hist_seq = queue.next_seq();
        let initial_hist = DecisionHistoryEntry {
            seq: hist_seq,
            version_after: 1,
            action: DecisionActionKind::AutoEnqueue,
            from_state: None,
            to_state: AccessRequestState::Pending,
            actor_subject_id: SUBJECT_APPLICANT_2.to_owned(),
            actor_role_label: "APPLICANT".to_owned(),
            reason: "Enqueued from onboarding application".to_owned(),
            operation_id: None,
            created_at_secs: ts,
        };
        queue.history.push(initial_hist.clone());
        queue.requests.insert(
            SEED_REQUEST_ALPHA_1.to_owned(),
            AccessRequestRecord {
                id: SEED_REQUEST_ALPHA_1.to_owned(),
                version: 1,
                created_at_secs: ts,
                updated_at_secs: ts,
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                subject_id: SUBJECT_APPLICANT_2.to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                kind: AccessRequestKind::Join,
                decision_reason: None,
                state: AccessRequestState::Pending,
                submission_id: Some("sub-dev30-seed-alpha-2".to_owned()),
                episode_id: None,
                entry_mode: Some(alpha_mode),
                guard_query_id: None,
                last_operation_id: None,
                decided_by: None,
                decided_at_secs: None,
                overridden: false,
                applicant_label: "Applicant #2 (sub-applicant-2)".to_owned(),
                source_summary: Some(
                    "Submitted onboarding application awaiting reviewer decision.".to_owned(),
                ),
                history: vec![initial_hist],
            },
        );
    }

    // 3. Seed 1 clean PENDING request on `res-beta-1` (`proj-beta` isolation fixture)
    if !queue.requests.contains_key(SEED_REQUEST_BETA_1) {
        let beta_mode = entry
            .policies
            .get(RESOURCE_BETA_PRIMARY)
            .map(|p| p.mode.as_str().to_owned())
            .unwrap_or_else(|| "STRICT".to_owned());
        let hist_seq = queue.next_seq();
        let initial_hist = DecisionHistoryEntry {
            seq: hist_seq,
            version_after: 1,
            action: DecisionActionKind::AutoEnqueue,
            from_state: None,
            to_state: AccessRequestState::Pending,
            actor_subject_id: "subj-dev30-beta-applicant".to_owned(),
            actor_role_label: "APPLICANT".to_owned(),
            reason: "Enqueued in foreign tenant beta".to_owned(),
            operation_id: None,
            created_at_secs: ts,
        };
        queue.history.push(initial_hist.clone());
        queue.requests.insert(
            SEED_REQUEST_BETA_1.to_owned(),
            AccessRequestRecord {
                id: SEED_REQUEST_BETA_1.to_owned(),
                version: 1,
                created_at_secs: ts,
                updated_at_secs: ts,
                tenant_id: "proj-beta".to_owned(),
                community_id: "comm-beta".to_owned(),
                subject_id: "subj-dev30-beta-applicant".to_owned(),
                resource_id: RESOURCE_BETA_PRIMARY.to_owned(),
                kind: AccessRequestKind::Join,
                decision_reason: None,
                state: AccessRequestState::Pending,
                submission_id: Some("sub-dev30-seed-beta-1".to_owned()),
                episode_id: None,
                entry_mode: Some(beta_mode),
                guard_query_id: None,
                last_operation_id: None,
                decided_by: None,
                decided_at_secs: None,
                overridden: false,
                applicant_label: "Beta Applicant (subj-dev30-beta-applicant)".to_owned(),
                source_summary: Some("Foreign tenant onboarding application.".to_owned()),
                history: vec![initial_hist],
            },
        );
    }

    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_ops::entry::model::{RESOURCE_ALPHA_BASIC, RESOURCE_ALPHA_DISCUSSION};

    #[test]
    fn seed_dev30_fixtures_is_idempotent_and_enforces_override_and_tenant_isolation() {
        let mut queue = AccessQueueState::default();
        let entry = EntryControlState::default();

        assert!(seed_dev30_fixtures(&mut queue, &entry, DEV30_SEED_TS_SECS));
        assert!(!seed_dev30_fixtures(&mut queue, &entry, DEV30_SEED_TS_SECS));

        // Exactly 2 seeded requests (alpha-1 & beta-1); empty resources stay empty.
        assert_eq!(queue.requests.len(), 2);
        assert_eq!(
            queue.requests[SEED_REQUEST_ALPHA_1].state,
            AccessRequestState::Pending
        );
        assert_eq!(
            queue.requests[SEED_REQUEST_ALPHA_1].resource_id,
            RESOURCE_ALPHA_PRIMARY
        );
        assert!(
            !queue
                .requests
                .values()
                .any(|r| r.resource_id == RESOURCE_ALPHA_BASIC
                    || r.resource_id == RESOURCE_ALPHA_DISCUSSION)
        );

        // Capability separation: Owner has request.override; Admin/Mod do NOT; Foreign isolated.
        assert!(queue.has_access_capability(
            "proj-alpha",
            "subj-dev25-owner",
            AccessCapability::RequestOverride
        ));
        assert!(queue.has_access_capability(
            "proj-alpha",
            "subj-dev25-admin",
            AccessCapability::RequestDecide
        ));
        assert!(!queue.has_access_capability(
            "proj-alpha",
            "subj-dev25-admin",
            AccessCapability::RequestOverride
        ));
        assert!(queue.has_access_capability(
            "proj-alpha",
            "subj-dev25-mod",
            AccessCapability::RequestDecide
        ));
        assert!(!queue.has_access_capability(
            "proj-alpha",
            "subj-dev25-mod",
            AccessCapability::RequestOverride
        ));
        assert!(queue.has_access_capability(
            "proj-alpha",
            "subj-dev25-applicant",
            AccessCapability::AccessSelf
        ));
        assert!(!queue.has_access_capability(
            "proj-alpha",
            "subj-dev25-applicant",
            AccessCapability::AccessRead
        ));
        assert!(!queue.has_access_capability(
            "proj-alpha",
            "subj-dev25-foreign",
            AccessCapability::AccessRead
        ));
        assert!(queue.has_access_capability(
            "proj-beta",
            "subj-dev25-foreign",
            AccessCapability::RequestOverride
        ));
    }
}

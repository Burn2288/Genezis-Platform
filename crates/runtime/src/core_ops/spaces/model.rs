//! DEV-31 Wave 1 (S1): Authoritative Spaces, InitialSpacePolicy, MemberInterests &
//! AccessGrant domain model persisted inside `MfaState::spaces`.
//!
//! Security & architectural invariants:
//! - Strictly fail-closed: role labels NEVER grant capabilities; every action checks
//!   explicit `SpacesState::capabilities` (and live `AuthorityState` where applicable).
//! - `FORUM_TOPIC` is strictly navigation-only (`navigation_only = true`) and NEVER
//!   conveys private reading ACL or `GRANTED` access for private resources.
//! - Uses caller-supplied UTC `now_secs` only; zero ambient `chrono::Utc::now()` / `Local::now()`.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero reserved `gen` identifiers).
#![allow(dead_code)]

use crate::core_ops::{
    entry::model::{RESOURCE_ALPHA_BASIC, RESOURCE_ALPHA_PRIMARY, RESOURCE_BETA_PRIMARY},
    onboarding::model::SUBJECT_APPLICANT_2,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
};

pub const DEV31_SEED_TS_SECS: i64 = 1_796_800_000;
pub const MAX_SPACES_OPAQUE_ID_LEN: usize = 128;
pub const MAX_SPACES_REASON_LEN: usize = 2048;
pub const MAX_INTEREST_TAGS: usize = 16;

pub const RESOURCE_ALPHA_APP: &str = "res-alpha-app";
pub const RESOURCE_ALPHA_VIP: &str = "res-alpha-vip";
pub const RESOURCE_ALPHA_NEWS: &str = "res-alpha-news";
pub const RESOURCE_ALPHA_TOPIC: &str = "res-alpha-topic";
pub const RESOURCE_BETA_APP: &str = "res-beta-app";

pub const POLICY_ALPHA_V1: &str = "pol-init-alpha-v1";
pub const POLICY_BETA_V1: &str = "pol-init-beta-v1";

pub const SUBJECT_LEGACY_ENTRANT: &str = "subj-dev31-legacy";
pub const GRANT_ALPHA_LEGACY_1: &str = "grant-alpha-legacy-1";
pub const GRANT_ALPHA_SEED_1: &str = "grant-alpha-seed-1";
pub const GRANT_BETA_SEED_1: &str = "grant-beta-seed-1";

// ============================================================================
// Closed Error Model (`common.schema.json#/$defs/Error`)
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpacesFieldError {
    pub field: String,
    pub reason: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SpacesError {
    pub status: u16,
    pub code: &'static str,
    pub detail_code: &'static str,
    pub retryable: bool,
    pub field_errors: Vec<SpacesFieldError>,
}

impl SpacesError {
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
            field_errors: vec![SpacesFieldError {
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
            status: 422,
            code: "CHALLENGE_EXPIRED",
            detail_code: detail,
            retryable: false,
            field_errors: Vec::new(),
        }
    }

    pub const fn step_up_expired(detail: &'static str) -> Self {
        Self {
            status: 422,
            code: "STEP_UP_EXPIRED",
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
            "corr-spaces"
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

impl fmt::Display for SpacesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SPACES:{}:{}", self.code, self.detail_code)
    }
}

impl Error for SpacesError {}

// ============================================================================
// Domain Enums & Role-Free Capabilities
// ============================================================================

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SpaceKind {
    #[default]
    AppSection,
    ForumTopic,
    PrivateChat,
    Channel,
}

impl SpaceKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AppSection => "APP_SECTION",
            Self::ForumTopic => "FORUM_TOPIC",
            Self::PrivateChat => "PRIVATE_CHAT",
            Self::Channel => "CHANNEL",
        }
    }

    pub const fn is_navigation_only(self) -> bool {
        matches!(self, Self::ForumTopic)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SpaceGrantState {
    #[default]
    Granted,
    Revoked,
    Expired,
}

impl SpaceGrantState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Granted => "GRANTED",
            Self::Revoked => "REVOKED",
            Self::Expired => "EXPIRED",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PolicyRevisionState {
    #[default]
    Published,
    Superseded,
}

impl PolicyRevisionState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Published => "PUBLISHED",
            Self::Superseded => "SUPERSEDED",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
pub enum SpaceCapability {
    CommunityInitialSpacesPublish,
    CommunityInitialSpacesRead,
    SpaceList,
    GrantRead,
    AccessManage,
}

impl SpaceCapability {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CommunityInitialSpacesPublish => "community.initial_spaces.publish",
            Self::CommunityInitialSpacesRead => "community.initial_spaces.read",
            Self::SpaceList => "space.list",
            Self::GrantRead => "grant.read",
            Self::AccessManage => "access.manage",
        }
    }

    pub const ALL: [SpaceCapability; 5] = [
        Self::CommunityInitialSpacesPublish,
        Self::CommunityInitialSpacesRead,
        Self::SpaceList,
        Self::GrantRead,
        Self::AccessManage,
    ];
}

// ============================================================================
// Persisted Entities (`MfaState::spaces`)
// ============================================================================

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct InitialSpacePolicyRecord {
    pub policy_id: String,
    pub tenant_id: String,
    pub community_id: String,
    pub policy_revision: u64,
    pub version: u64,
    pub state: PolicyRevisionState,
    pub initial_space_ids: Vec<String>,
    pub published_by: String,
    pub created_at_secs: i64,
    pub updated_at_secs: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub superseded_at_secs: Option<i64>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SpaceResourceRecord {
    pub resource_id: String,
    pub tenant_id: String,
    pub community_id: String,
    pub name: String,
    pub description: String,
    pub kind: SpaceKind,
    pub acl_scope: String,
    pub navigation_only: bool,
    #[serde(default)]
    pub interest_tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_resource_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topic_thread_id: Option<i64>,
    pub created_at_secs: i64,
    pub updated_at_secs: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MemberInterestRecord {
    pub tenant_id: String,
    pub community_id: String,
    pub subject_id: String,
    #[serde(default)]
    pub interest_tags: Vec<String>,
    pub version: u64,
    pub updated_at_secs: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AccessGrantRecord {
    pub grant_id: String,
    pub version: u64,
    pub tenant_id: String,
    pub community_id: String,
    pub resource_id: String,
    pub subject_id: String,
    pub state: SpaceGrantState,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_policy_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_policy_revision: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_request_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_operation_id: Option<String>,
    pub observation_state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_at_secs: Option<i64>,
    pub granted_by: String,
    pub created_at_secs: i64,
    pub updated_at_secs: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PinnedStarterGrantSummary {
    pub tenant_id: String,
    pub community_id: String,
    pub subject_id: String,
    pub access_request_id: String,
    pub policy_id: String,
    pub policy_revision: u64,
    #[serde(default)]
    pub granted_resource_ids: Vec<String>,
    #[serde(default)]
    pub grant_ids: Vec<String>,
    pub pinned_at_secs: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SpacesIdempotencyRecord {
    pub command_id: String,
    pub subject_id: String,
    pub payload_sha256: String,
    pub response: Value,
    pub recorded_at_secs: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SpacesCommitReceipt {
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
pub struct SpacesAuditEvent {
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
// Authoritative Persisted Aggregate (`MfaState::spaces`)
// ============================================================================

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SpacesState {
    /// Keyed by `policy_id` (immutable history preserved across revisions).
    pub policies: BTreeMap<String, InitialSpacePolicyRecord>,
    /// Keyed by `community_id` -> currently active `policy_id`.
    pub current_policy_by_community: BTreeMap<String, String>,
    /// Keyed by `resource_id`.
    pub resources: BTreeMap<String, SpaceResourceRecord>,
    /// Keyed by `"{tenant_id}|{community_id}|{subject_id}"`.
    pub interests: BTreeMap<String, MemberInterestRecord>,
    /// Keyed by `grant_id`.
    pub grants: BTreeMap<String, AccessGrantRecord>,
    /// Keyed by `"{tenant_id}|{community_id}|{subject_id}"` — immutable approval-time snapshot.
    pub pinned_admissions: BTreeMap<String, PinnedStarterGrantSummary>,
    /// Explicit role-free capability grants keyed by `"{tenant_id}|{subject_id}"`.
    pub capabilities: BTreeMap<String, BTreeSet<SpaceCapability>>,
    /// Keyed by `"{command_id}:{subject_id}:{idempotency_key}"`.
    pub idempotency: BTreeMap<String, SpacesIdempotencyRecord>,
    pub commit_receipts: Vec<SpacesCommitReceipt>,
    pub audit_events: Vec<SpacesAuditEvent>,
    pub next_seq: u64,
}

impl SpacesState {
    pub fn alloc_seq(&mut self) -> u64 {
        self.next_seq = self.next_seq.saturating_add(1);
        self.next_seq
    }

    pub fn cap_key(tenant_id: &str, subject_id: &str) -> String {
        format!("{tenant_id}|{subject_id}")
    }

    pub fn subject_community_key(tenant_id: &str, community_id: &str, subject_id: &str) -> String {
        format!("{tenant_id}|{community_id}|{subject_id}")
    }

    pub fn idempotency_key(command_id: &str, subject_id: &str, key: &str) -> String {
        format!("{command_id}:{subject_id}:{key}")
    }

    pub fn has_capability(&self, tenant_id: &str, subject_id: &str, cap: SpaceCapability) -> bool {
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
        caps: &[SpaceCapability],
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
        cap: SpaceCapability,
    ) {
        let key = Self::cap_key(tenant_id, subject_id);
        if let Some(set) = self.capabilities.get_mut(&key) {
            set.remove(&cap);
        }
    }

    pub fn current_policy(&self, community_id: &str) -> Option<&InitialSpacePolicyRecord> {
        let policy_id = self.current_policy_by_community.get(community_id)?;
        self.policies.get(policy_id)
    }

    pub fn latest_grant_for(
        &self,
        tenant_id: &str,
        resource_id: &str,
        subject_id: &str,
    ) -> Option<&AccessGrantRecord> {
        self.grants
            .values()
            .filter(|g| {
                g.tenant_id == tenant_id
                    && g.resource_id == resource_id
                    && g.subject_id == subject_id
            })
            .max_by_key(|g| (g.updated_at_secs, g.version, g.grant_id.as_str()))
    }
}

pub fn is_valid_opaque_id(value: &str) -> bool {
    let count = value.chars().count();
    count >= 1
        && count <= MAX_SPACES_OPAQUE_ID_LEN
        && !value.chars().any(char::is_control)
        && !value.contains('<')
        && !value.contains('>')
}

// ============================================================================
// Deterministic Synthetic DEV-31 Fixtures (Idempotent, Zero DEV-25..30 Breakage)
// ============================================================================

/// Seeds deterministic DEV-31 spaces catalog, initial-space policies, pre-pinned legacy
/// entrant (`subj-dev31-legacy` on rev 1), standalone seed grant (`grant-alpha-seed-1`),
/// foreign tenant `proj-beta` isolation fixture, and explicit role-free capabilities.
///
/// Strictly preserves all DEV-25..30 fixtures verbatim. Returns `true` if `spaces` was
/// newly seeded.
pub fn seed_dev31_fixtures(spaces: &mut SpacesState, now_secs: i64) -> bool {
    if spaces.policies.contains_key(POLICY_ALPHA_V1) && spaces.policies.contains_key(POLICY_BETA_V1)
    {
        return false;
    }

    let ts = if now_secs > 0 {
        now_secs
    } else {
        DEV31_SEED_TS_SECS
    };

    // 1. Catalog resources for `proj-alpha` / `comm-alpha`
    let alpha_resources = [
        SpaceResourceRecord {
            resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            name: "Alpha Primary Supergroup".to_owned(),
            description: "Primary managed Telegram supergroup for verified community members."
                .to_owned(),
            kind: SpaceKind::PrivateChat,
            acl_scope: "PRIVATE_RESOURCE".to_owned(),
            navigation_only: false,
            interest_tags: vec!["general".to_owned(), "community".to_owned()],
            parent_resource_id: None,
            topic_thread_id: None,
            created_at_secs: ts,
            updated_at_secs: ts,
        },
        SpaceResourceRecord {
            resource_id: RESOURCE_ALPHA_BASIC.to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            name: "Alpha Basic Group".to_owned(),
            description: "Secondary private Telegram group.".to_owned(),
            kind: SpaceKind::PrivateChat,
            acl_scope: "PRIVATE_RESOURCE".to_owned(),
            navigation_only: false,
            interest_tags: vec!["community".to_owned()],
            parent_resource_id: None,
            topic_thread_id: None,
            created_at_secs: ts,
            updated_at_secs: ts,
        },
        SpaceResourceRecord {
            resource_id: RESOURCE_ALPHA_APP.to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            name: "Alpha App Knowledge Hub".to_owned(),
            description: "In-app protected section with server-enforced App ACL.".to_owned(),
            kind: SpaceKind::AppSection,
            acl_scope: "APP_ACL".to_owned(),
            navigation_only: false,
            interest_tags: vec![
                "onboarding".to_owned(),
                "guides".to_owned(),
                "product".to_owned(),
            ],
            parent_resource_id: None,
            topic_thread_id: None,
            created_at_secs: ts,
            updated_at_secs: ts,
        },
        SpaceResourceRecord {
            resource_id: RESOURCE_ALPHA_VIP.to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            name: "Private Advisory Chat".to_owned(),
            description: "Additional private advisory chat requiring an explicit AccessGrant."
                .to_owned(),
            kind: SpaceKind::PrivateChat,
            acl_scope: "PRIVATE_RESOURCE".to_owned(),
            navigation_only: false,
            interest_tags: vec!["advisory".to_owned(), "vip".to_owned()],
            parent_resource_id: None,
            topic_thread_id: None,
            created_at_secs: ts,
            updated_at_secs: ts,
        },
        SpaceResourceRecord {
            resource_id: RESOURCE_ALPHA_NEWS.to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            name: "Alpha Announcements Channel".to_owned(),
            description: "Broadcast announcements channel included in starter spaces.".to_owned(),
            kind: SpaceKind::Channel,
            acl_scope: "BROADCAST_CHANNEL".to_owned(),
            navigation_only: false,
            interest_tags: vec!["news".to_owned(), "updates".to_owned()],
            parent_resource_id: None,
            topic_thread_id: None,
            created_at_secs: ts,
            updated_at_secs: ts,
        },
        SpaceResourceRecord {
            resource_id: RESOURCE_ALPHA_TOPIC.to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            name: "General Forum Topic".to_owned(),
            description:
                "Forum topic inside Alpha Primary Supergroup (navigation-only; no private reading ACL)."
                    .to_owned(),
            kind: SpaceKind::ForumTopic,
            acl_scope: "NAVIGATION_ONLY".to_owned(),
            navigation_only: true,
            interest_tags: vec!["discussion".to_owned(), "general".to_owned()],
            parent_resource_id: Some(RESOURCE_ALPHA_PRIMARY.to_owned()),
            topic_thread_id: Some(101),
            created_at_secs: ts,
            updated_at_secs: ts,
        },
    ];
    for res in alpha_resources {
        spaces
            .resources
            .entry(res.resource_id.clone())
            .or_insert(res);
    }

    // 2. Foreign tenant `proj-beta` / `comm-beta` isolated catalog resources
    let beta_resources = [
        SpaceResourceRecord {
            resource_id: RESOURCE_BETA_PRIMARY.to_owned(),
            tenant_id: "proj-beta".to_owned(),
            community_id: "comm-beta".to_owned(),
            name: "Beta Primary Chat".to_owned(),
            description: "Isolated foreign tenant private chat.".to_owned(),
            kind: SpaceKind::PrivateChat,
            acl_scope: "PRIVATE_RESOURCE".to_owned(),
            navigation_only: false,
            interest_tags: vec!["beta".to_owned()],
            parent_resource_id: None,
            topic_thread_id: None,
            created_at_secs: ts,
            updated_at_secs: ts,
        },
        SpaceResourceRecord {
            resource_id: RESOURCE_BETA_APP.to_owned(),
            tenant_id: "proj-beta".to_owned(),
            community_id: "comm-beta".to_owned(),
            name: "Beta App Section".to_owned(),
            description: "Isolated foreign tenant app section.".to_owned(),
            kind: SpaceKind::AppSection,
            acl_scope: "APP_ACL".to_owned(),
            navigation_only: false,
            interest_tags: vec!["beta".to_owned()],
            parent_resource_id: None,
            topic_thread_id: None,
            created_at_secs: ts,
            updated_at_secs: ts,
        },
    ];
    for res in beta_resources {
        spaces
            .resources
            .entry(res.resource_id.clone())
            .or_insert(res);
    }

    // 3. Published initial-space policies (rev 1)
    spaces
        .policies
        .entry(POLICY_ALPHA_V1.to_owned())
        .or_insert_with(|| InitialSpacePolicyRecord {
            policy_id: POLICY_ALPHA_V1.to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            policy_revision: 1,
            version: 1,
            state: PolicyRevisionState::Published,
            initial_space_ids: vec![
                RESOURCE_ALPHA_APP.to_owned(),
                RESOURCE_ALPHA_NEWS.to_owned(),
            ],
            published_by: "subj-dev25-owner".to_owned(),
            created_at_secs: ts,
            updated_at_secs: ts,
            superseded_at_secs: None,
        });
    spaces
        .current_policy_by_community
        .entry("comm-alpha".to_owned())
        .or_insert_with(|| POLICY_ALPHA_V1.to_owned());

    spaces
        .policies
        .entry(POLICY_BETA_V1.to_owned())
        .or_insert_with(|| InitialSpacePolicyRecord {
            policy_id: POLICY_BETA_V1.to_owned(),
            tenant_id: "proj-beta".to_owned(),
            community_id: "comm-beta".to_owned(),
            policy_revision: 1,
            version: 1,
            state: PolicyRevisionState::Published,
            initial_space_ids: vec![RESOURCE_BETA_APP.to_owned()],
            published_by: "subj-dev25-foreign".to_owned(),
            created_at_secs: ts,
            updated_at_secs: ts,
            superseded_at_secs: None,
        });
    spaces
        .current_policy_by_community
        .entry("comm-beta".to_owned())
        .or_insert_with(|| POLICY_BETA_V1.to_owned());

    // 4. Pre-pinned prior entrant on rev 1 (immutable when rev 2 is later published)
    spaces
        .grants
        .entry(GRANT_ALPHA_LEGACY_1.to_owned())
        .or_insert_with(|| AccessGrantRecord {
            grant_id: GRANT_ALPHA_LEGACY_1.to_owned(),
            version: 1,
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            resource_id: RESOURCE_ALPHA_APP.to_owned(),
            subject_id: SUBJECT_LEGACY_ENTRANT.to_owned(),
            state: SpaceGrantState::Granted,
            reason: "Pinned starter grant from InitialSpacePolicy rev 1".to_owned(),
            source_policy_id: Some(POLICY_ALPHA_V1.to_owned()),
            source_policy_revision: Some(1),
            source_request_id: Some("areq-dev31-legacy-1".to_owned()),
            last_operation_id: None,
            observation_state: "UNKNOWN".to_owned(),
            observed_at_secs: None,
            granted_by: "subj-dev25-owner".to_owned(),
            created_at_secs: ts,
            updated_at_secs: ts,
        });
    let legacy_pin_key =
        SpacesState::subject_community_key("proj-alpha", "comm-alpha", SUBJECT_LEGACY_ENTRANT);
    spaces
        .pinned_admissions
        .entry(legacy_pin_key)
        .or_insert_with(|| PinnedStarterGrantSummary {
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            subject_id: SUBJECT_LEGACY_ENTRANT.to_owned(),
            access_request_id: "areq-dev31-legacy-1".to_owned(),
            policy_id: POLICY_ALPHA_V1.to_owned(),
            policy_revision: 1,
            granted_resource_ids: vec![RESOURCE_ALPHA_APP.to_owned()],
            grant_ids: vec![GRANT_ALPHA_LEGACY_1.to_owned()],
            pinned_at_secs: ts,
        });

    // 5. Standalone seed grants for grant read/list/revoke/expire & foreign isolation
    spaces
        .grants
        .entry(GRANT_ALPHA_SEED_1.to_owned())
        .or_insert_with(|| AccessGrantRecord {
            grant_id: GRANT_ALPHA_SEED_1.to_owned(),
            version: 1,
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            resource_id: RESOURCE_ALPHA_VIP.to_owned(),
            subject_id: "subj-dev25-member".to_owned(),
            state: SpaceGrantState::Granted,
            reason: "Seeded direct grant for VIP advisory chat".to_owned(),
            source_policy_id: None,
            source_policy_revision: None,
            source_request_id: None,
            last_operation_id: None,
            observation_state: "UNKNOWN".to_owned(),
            observed_at_secs: None,
            granted_by: "subj-dev25-owner".to_owned(),
            created_at_secs: ts,
            updated_at_secs: ts,
        });

    spaces
        .grants
        .entry(GRANT_BETA_SEED_1.to_owned())
        .or_insert_with(|| AccessGrantRecord {
            grant_id: GRANT_BETA_SEED_1.to_owned(),
            version: 1,
            tenant_id: "proj-beta".to_owned(),
            community_id: "comm-beta".to_owned(),
            resource_id: RESOURCE_BETA_APP.to_owned(),
            subject_id: "subj-dev25-foreign".to_owned(),
            state: SpaceGrantState::Granted,
            reason: "Foreign tenant seeded grant".to_owned(),
            source_policy_id: Some(POLICY_BETA_V1.to_owned()),
            source_policy_revision: Some(1),
            source_request_id: None,
            last_operation_id: None,
            observation_state: "UNKNOWN".to_owned(),
            observed_at_secs: None,
            granted_by: "subj-dev25-foreign".to_owned(),
            created_at_secs: ts,
            updated_at_secs: ts,
        });

    // 6. Explicit role-free capabilities (NEVER inferred from role labels)
    let full_manage_caps = [
        SpaceCapability::CommunityInitialSpacesPublish,
        SpaceCapability::CommunityInitialSpacesRead,
        SpaceCapability::SpaceList,
        SpaceCapability::GrantRead,
        SpaceCapability::AccessManage,
    ];
    let mod_read_caps = [
        SpaceCapability::CommunityInitialSpacesRead,
        SpaceCapability::SpaceList,
        SpaceCapability::GrantRead,
    ];
    let member_list_caps = [SpaceCapability::SpaceList];

    spaces.grant_capabilities("proj-alpha", "subj-dev25-owner", &full_manage_caps);
    spaces.grant_capabilities("proj-alpha", "subj-dev25-owner-diag", &full_manage_caps);
    spaces.grant_capabilities("proj-alpha", "subj-dev25-admin", &full_manage_caps);
    spaces.grant_capabilities("proj-alpha", "subj-dev25-mod", &mod_read_caps);
    spaces.grant_capabilities("proj-alpha", "subj-dev25-member", &member_list_caps);
    spaces.grant_capabilities("proj-alpha", "subj-dev25-applicant", &member_list_caps);
    spaces.grant_capabilities("proj-alpha", SUBJECT_APPLICANT_2, &member_list_caps);

    // Foreign owner strictly isolated to proj-beta
    spaces.grant_capabilities("proj-beta", "subj-dev25-foreign", &full_manage_caps);

    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_dev31_fixtures_is_idempotent_with_topic_nav_only_and_tenant_isolation() {
        let mut spaces = SpacesState::default();
        assert!(seed_dev31_fixtures(&mut spaces, DEV31_SEED_TS_SECS));
        assert!(!seed_dev31_fixtures(&mut spaces, DEV31_SEED_TS_SECS));

        // Resource kinds & ForumTopic navigation-only invariant
        assert_eq!(spaces.resources[RESOURCE_ALPHA_APP].kind, SpaceKind::AppSection);
        assert_eq!(spaces.resources[RESOURCE_ALPHA_VIP].kind, SpaceKind::PrivateChat);
        assert_eq!(spaces.resources[RESOURCE_ALPHA_NEWS].kind, SpaceKind::Channel);
        let topic = &spaces.resources[RESOURCE_ALPHA_TOPIC];
        assert_eq!(topic.kind, SpaceKind::ForumTopic);
        assert!(topic.navigation_only);
        assert_eq!(topic.acl_scope, "NAVIGATION_ONLY");

        // Starter policy rev 1 & pinned legacy entrant
        let pol = spaces.current_policy("comm-alpha").expect("alpha policy");
        assert_eq!(pol.policy_id, POLICY_ALPHA_V1);
        assert_eq!(pol.policy_revision, 1);
        assert_eq!(pol.state, PolicyRevisionState::Published);
        assert_eq!(pol.initial_space_ids, vec![RESOURCE_ALPHA_APP, RESOURCE_ALPHA_NEWS]);

        let legacy_key =
            SpacesState::subject_community_key("proj-alpha", "comm-alpha", SUBJECT_LEGACY_ENTRANT);
        assert_eq!(spaces.pinned_admissions[&legacy_key].policy_revision, 1);
        assert_eq!(
            spaces.grants[GRANT_ALPHA_LEGACY_1].state,
            SpaceGrantState::Granted
        );
        assert_eq!(
            spaces.grants[GRANT_ALPHA_SEED_1].observation_state,
            "UNKNOWN"
        );

        // Role-free capability separation & cross-tenant isolation
        assert!(spaces.has_capability(
            "proj-alpha",
            "subj-dev25-owner",
            SpaceCapability::CommunityInitialSpacesPublish
        ));
        assert!(spaces.has_capability(
            "proj-alpha",
            "subj-dev25-admin",
            SpaceCapability::AccessManage
        ));
        assert!(!spaces.has_capability(
            "proj-alpha",
            "subj-dev25-mod",
            SpaceCapability::CommunityInitialSpacesPublish
        ));
        assert!(!spaces.has_capability(
            "proj-alpha",
            "subj-dev25-mod",
            SpaceCapability::AccessManage
        ));
        assert!(spaces.has_capability(
            "proj-alpha",
            "subj-dev25-mod",
            SpaceCapability::GrantRead
        ));
        assert!(spaces.has_capability(
            "proj-alpha",
            "subj-dev25-member",
            SpaceCapability::SpaceList
        ));
        assert!(!spaces.has_capability(
            "proj-alpha",
            "subj-dev25-member",
            SpaceCapability::GrantRead
        ));
        assert!(!spaces.has_capability(
            "proj-alpha",
            "subj-dev25-foreign",
            SpaceCapability::SpaceList
        ));
        assert!(spaces.has_capability(
            "proj-beta",
            "subj-dev25-foreign",
            SpaceCapability::CommunityInitialSpacesPublish
        ));
    }
}

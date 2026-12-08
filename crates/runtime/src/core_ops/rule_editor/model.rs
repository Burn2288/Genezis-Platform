//! DEV-34 Wave 1 (S1): Authoritative Rule Editor & Version Lifecycle domain model
//! persisted inside `MfaState::rule_editor`.
//!
//! Security & architectural invariants:
//! - Strictly fail-closed: role labels NEVER grant capabilities; every action checks
//!   explicit `RuleEditorState::capabilities` (and live `AuthorityState` revocation).
//! - Immutable version history: every draft save, publish, rollback, and disable appends
//!   a new monotonic `RuleVersionRecord` without overwriting prior snapshots.
//! - Zero ambient `chrono::Utc::now()` / `Local::now()`; strictly caller-supplied `now_secs`.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero reserved `gen` identifiers).
#![allow(dead_code)]

use crate::core_ops::entry::model::RESOURCE_ALPHA_PRIMARY;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
};

pub const DEV34_SEED_TS_SECS: i64 = 1_797_100_000;
pub const MAX_RULE_OPAQUE_ID_LEN: usize = 128;
pub const MAX_RULE_TEXT_LEN: usize = 2048;

pub const SEED_RULE_LINKS_ID: &str = "rule-alpha-links-v1";
pub const SEED_RULE_SPAM_DISABLE_ID: &str = "rule-alpha-spam-disable";

pub const SAMPLE_MSG_PROMO_LINK: &str = "sample-msg-promo-link";
pub const SAMPLE_MSG_CLEAN_CHAT: &str = "sample-msg-clean-chat";
pub const SAMPLE_JOIN_BOT: &str = "sample-join-bot";
pub const SAMPLE_FACT_SPAM: &str = "sample-fact-spam";

// ============================================================================
// Closed Error Model (`common.schema.json#/$defs/Error`)
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleEditorFieldError {
    pub field: String,
    pub reason: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RuleEditorError {
    pub status: u16,
    pub code: &'static str,
    pub detail_code: &'static str,
    pub retryable: bool,
    pub field_errors: Vec<RuleEditorFieldError>,
}

impl RuleEditorError {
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
            field_errors: vec![RuleEditorFieldError {
                field: field.into(),
                reason: reason.into(),
            }],
        }
    }

    pub fn rule_invalid(detail: &'static str) -> Self {
        Self {
            status: 400,
            code: "RULE_INVALID",
            detail_code: detail,
            retryable: false,
            field_errors: Vec::new(),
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
            "corr-rule-editor"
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

impl fmt::Display for RuleEditorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "RULE_EDITOR:{}:{}", self.code, self.detail_code)
    }
}

impl Error for RuleEditorError {}

// ============================================================================
// Domain Enums & Role-Free Capabilities
// ============================================================================

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
pub enum RuleEditorCapability {
    RuleRead,
    RuleDraft,
    RulePreview,
    RulePublish,
    RuleRollback,
    RuleDisable,
}

impl RuleEditorCapability {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::RuleRead => "rule.read",
            Self::RuleDraft => "rule.draft",
            Self::RulePreview => "rule.preview",
            Self::RulePublish => "rule.publish",
            Self::RuleRollback => "rule.rollback",
            Self::RuleDisable => "rule.disable",
        }
    }

    pub const ALL: [RuleEditorCapability; 6] = [
        Self::RuleRead,
        Self::RuleDraft,
        Self::RulePreview,
        Self::RulePublish,
        Self::RuleRollback,
        Self::RuleDisable,
    ];
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RuleLifecycleState {
    #[default]
    Draft,
    Published,
    Disabled,
}

impl RuleLifecycleState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "DRAFT",
            Self::Published => "PUBLISHED",
            Self::Disabled => "DISABLED",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PreviewEvaluationState {
    #[default]
    NotEvaluated,
    Match,
    NoMatch,
    Stopped,
}

impl PreviewEvaluationState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NotEvaluated => "NOT_EVALUATED",
            Self::Match => "MATCH",
            Self::NoMatch => "NO_MATCH",
            Self::Stopped => "STOPPED",
        }
    }
}

// ============================================================================
// Persisted Entities (`MfaState::rule_editor`)
// ============================================================================

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RuleVersionRecord {
    pub rule_id: String,
    pub version: u64,
    pub tenant_id: String,
    pub community_id: String,
    pub resource_id: String,
    pub state: RuleLifecycleState,
    pub spec_json: Value,
    pub saved_at_secs: i64,
    pub updated_by: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rolled_back_from_version: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RuleRecord {
    pub rule_id: String,
    pub tenant_id: String,
    pub community_id: String,
    pub resource_id: String,
    pub current_version: u64,
    pub latest_state: RuleLifecycleState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published_version: Option<u64>,
    #[serde(default)]
    pub versions: BTreeMap<u64, RuleVersionRecord>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RuleSampleEvent {
    pub id: String,
    pub tenant_id: String,
    pub resource_id: String,
    pub trigger: String,
    pub event_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fact_kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fact_count: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notification_eligible: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_newcomer: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_bot: Option<bool>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RuleAuditEntry {
    pub id: String,
    pub at_secs: i64,
    pub tenant_id: String,
    pub resource_id: String,
    pub actor_id: String,
    pub command_id: String,
    pub rule_id: String,
    pub version: u64,
    pub outcome_state: String,
    pub summary: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RuleCommitReceipt {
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
pub struct RuleIdempotencyRecord {
    pub command_id: String,
    pub subject_id: String,
    pub payload_sha256: String,
    pub response: Value,
    pub recorded_at_secs: i64,
}

// ============================================================================
// Authoritative Persisted Aggregate (`MfaState::rule_editor`)
// ============================================================================

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RuleEditorState {
    /// Keyed by `rule_id`.
    pub rules: BTreeMap<String, RuleRecord>,
    /// Keyed by `sample_event.id`.
    pub sample_events: BTreeMap<String, RuleSampleEvent>,
    /// Counter proving preview dry-runs NEVER consume durable quota.
    pub durable_quota_used: u64,
    /// Counter proving preview dry-runs NEVER emit external effects.
    pub effects_emitted_count: u64,
    /// Append-only audit log for rule lifecycle commands.
    pub audit_log: Vec<RuleAuditEntry>,
    /// Explicit role-free capability grants keyed by `"{tenant_id}|{subject_id}"`.
    pub capabilities: BTreeMap<String, BTreeSet<RuleEditorCapability>>,
    /// Keyed by `"{command_id}:{subject_id}:{idempotency_key}"`.
    pub idempotency: BTreeMap<String, RuleIdempotencyRecord>,
    pub commit_receipts: Vec<RuleCommitReceipt>,
    pub next_seq: u64,
}

impl RuleEditorState {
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
        cap: RuleEditorCapability,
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
        caps: &[RuleEditorCapability],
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
        cap: RuleEditorCapability,
    ) {
        let key = Self::cap_key(tenant_id, subject_id);
        if let Some(set) = self.capabilities.get_mut(&key) {
            set.remove(&cap);
        }
    }
}

pub fn is_valid_opaque_id(value: &str) -> bool {
    let count = value.chars().count();
    count >= 1
        && count <= MAX_RULE_OPAQUE_ID_LEN
        && !value.chars().any(char::is_control)
        && !value.contains('<')
        && !value.contains('>')
}

// ============================================================================
// Deterministic Synthetic DEV-34 Fixtures (Idempotent, Strictly ASCII English)
// ============================================================================

/// Seeds deterministic DEV-34 role-free capabilities, 2 valid Rules (`v1 DRAFT` + `v2 PUBLISHED`)
/// on `res-alpha-1`, and 4 sample events on `res-alpha-1` (strictly ASCII English).
///
/// Every seeded `spec_json` strictly conforms to `crate::rules::syntax::parse_rule` (`limitsVersion: 2`).
/// Returns `true` if `rule_editor` was newly seeded.
pub fn seed_dev34_fixtures(rule_editor: &mut RuleEditorState, now_secs: i64) -> bool {
    if rule_editor.rules.contains_key(SEED_RULE_LINKS_ID)
        && rule_editor.sample_events.contains_key(SAMPLE_MSG_PROMO_LINK)
    {
        return false;
    }

    let ts = if now_secs > 0 {
        now_secs
    } else {
        DEV34_SEED_TS_SECS
    };

    // 1. Role-free capabilities:
    // - proj-alpha: owner, owner_diag, admin -> all 6 capabilities
    // - proj-alpha: mod -> [RuleRead, RulePreview] ONLY (403 on draft/publish/rollback/disable)
    // - proj-alpha: member, applicant, applicant_2 -> NONE
    // - proj-beta: foreign_owner -> all 6 on proj-beta ONLY (404 on proj-alpha)
    let all_caps = RuleEditorCapability::ALL;
    let mod_caps = [
        RuleEditorCapability::RuleRead,
        RuleEditorCapability::RulePreview,
    ];
    rule_editor.grant_capabilities("proj-alpha", "subj-dev25-owner", &all_caps);
    rule_editor.grant_capabilities("proj-alpha", "subj-dev25-owner-diag", &all_caps);
    rule_editor.grant_capabilities("proj-alpha", "subj-dev25-admin", &all_caps);
    rule_editor.grant_capabilities("proj-alpha", "subj-dev25-mod", &mod_caps);
    rule_editor.grant_capabilities("proj-beta", "subj-dev25-foreign", &all_caps);

    // 2. Two seeded valid rules on `res-alpha-1` (v1 DRAFT + v2 PUBLISHED)
    let links_spec_v1 = json!({
        "ruleId": SEED_RULE_LINKS_ID,
        "tenantId": "proj-alpha",
        "resourceId": RESOURCE_ALPHA_PRIMARY,
        "version": 1,
        "enabled": true,
        "trigger": "MESSAGE",
        "predicate": {
            "op": "contains",
            "field": "event.text",
            "value": "http://"
        },
        "actions": [{ "type": "warn" }],
        "limitsVersion": 2,
        "priority": 50
    });
    let links_spec_v2 = json!({
        "ruleId": SEED_RULE_LINKS_ID,
        "tenantId": "proj-alpha",
        "resourceId": RESOURCE_ALPHA_PRIMARY,
        "version": 2,
        "enabled": true,
        "trigger": "MESSAGE",
        "predicate": {
            "op": "contains",
            "field": "event.text",
            "value": "http://"
        },
        "actions": [{ "type": "warn" }],
        "limitsVersion": 2,
        "priority": 50
    });
    let mut links_versions = BTreeMap::new();
    links_versions.insert(
        1,
        RuleVersionRecord {
            rule_id: SEED_RULE_LINKS_ID.to_owned(),
            version: 1,
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
            state: RuleLifecycleState::Draft,
            spec_json: links_spec_v1,
            saved_at_secs: ts - 60,
            updated_by: "subj-dev25-owner".to_owned(),
            rolled_back_from_version: None,
        },
    );
    links_versions.insert(
        2,
        RuleVersionRecord {
            rule_id: SEED_RULE_LINKS_ID.to_owned(),
            version: 2,
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
            state: RuleLifecycleState::Published,
            spec_json: links_spec_v2,
            saved_at_secs: ts,
            updated_by: "subj-dev25-owner".to_owned(),
            rolled_back_from_version: None,
        },
    );
    rule_editor
        .rules
        .entry(SEED_RULE_LINKS_ID.to_owned())
        .or_insert(RuleRecord {
            rule_id: SEED_RULE_LINKS_ID.to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
            current_version: 2,
            latest_state: RuleLifecycleState::Published,
            published_version: Some(2),
            versions: links_versions,
        });

    let spam_spec_v1 = json!({
        "ruleId": SEED_RULE_SPAM_DISABLE_ID,
        "tenantId": "proj-alpha",
        "resourceId": RESOURCE_ALPHA_PRIMARY,
        "version": 1,
        "enabled": true,
        "trigger": "MODERATION_FACT",
        "predicate": {
            "op": "eq",
            "field": "fact.kind",
            "value": "SPAM_BURST"
        },
        "actions": [{ "type": "review" }],
        "limitsVersion": 2,
        "priority": 40
    });
    let spam_spec_v2 = json!({
        "ruleId": SEED_RULE_SPAM_DISABLE_ID,
        "tenantId": "proj-alpha",
        "resourceId": RESOURCE_ALPHA_PRIMARY,
        "version": 2,
        "enabled": true,
        "trigger": "MODERATION_FACT",
        "predicate": {
            "op": "eq",
            "field": "fact.kind",
            "value": "SPAM_BURST"
        },
        "actions": [{ "type": "review" }],
        "limitsVersion": 2,
        "priority": 40
    });
    let mut spam_versions = BTreeMap::new();
    spam_versions.insert(
        1,
        RuleVersionRecord {
            rule_id: SEED_RULE_SPAM_DISABLE_ID.to_owned(),
            version: 1,
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
            state: RuleLifecycleState::Draft,
            spec_json: spam_spec_v1,
            saved_at_secs: ts - 60,
            updated_by: "subj-dev25-owner".to_owned(),
            rolled_back_from_version: None,
        },
    );
    spam_versions.insert(
        2,
        RuleVersionRecord {
            rule_id: SEED_RULE_SPAM_DISABLE_ID.to_owned(),
            version: 2,
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
            state: RuleLifecycleState::Published,
            spec_json: spam_spec_v2,
            saved_at_secs: ts,
            updated_by: "subj-dev25-owner".to_owned(),
            rolled_back_from_version: None,
        },
    );
    rule_editor
        .rules
        .entry(SEED_RULE_SPAM_DISABLE_ID.to_owned())
        .or_insert(RuleRecord {
            rule_id: SEED_RULE_SPAM_DISABLE_ID.to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
            current_version: 2,
            latest_state: RuleLifecycleState::Published,
            published_version: Some(2),
            versions: spam_versions,
        });

    // 3. Four seeded sample events on `res-alpha-1`
    let samples = [
        RuleSampleEvent {
            id: SAMPLE_MSG_PROMO_LINK.to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
            trigger: "MESSAGE".to_owned(),
            event_type: "MESSAGE".to_owned(),
            event_text: Some("Check out http://spam.invalid promo now".to_owned()),
            content_type: None,
            fact_kind: None,
            fact_count: None,
            notification_eligible: None,
            is_newcomer: Some(true),
            is_bot: Some(false),
        },
        RuleSampleEvent {
            id: SAMPLE_MSG_CLEAN_CHAT.to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
            trigger: "MESSAGE".to_owned(),
            event_type: "MESSAGE".to_owned(),
            event_text: Some("Hello community welcome to the discussion".to_owned()),
            content_type: None,
            fact_kind: None,
            fact_count: None,
            notification_eligible: None,
            is_newcomer: Some(false),
            is_bot: Some(false),
        },
        RuleSampleEvent {
            id: SAMPLE_JOIN_BOT.to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
            trigger: "JOIN_OBSERVED".to_owned(),
            event_type: "JOIN_OBSERVED".to_owned(),
            event_text: None,
            content_type: None,
            fact_kind: None,
            fact_count: None,
            notification_eligible: None,
            is_newcomer: Some(true),
            is_bot: Some(true),
        },
        RuleSampleEvent {
            id: SAMPLE_FACT_SPAM.to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
            trigger: "MODERATION_FACT".to_owned(),
            event_type: "MODERATION_FACT".to_owned(),
            event_text: None,
            content_type: None,
            fact_kind: Some("SPAM_BURST".to_owned()),
            fact_count: Some(6),
            notification_eligible: Some(true),
            is_newcomer: None,
            is_bot: None,
        },
    ];
    for sample in samples {
        rule_editor
            .sample_events
            .entry(sample.id.clone())
            .or_insert(sample);
    }

    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_dev34_fixtures_is_idempotent_parses_with_rules_syntax_and_roundtrips() {
        let mut state = RuleEditorState::default();
        assert!(seed_dev34_fixtures(&mut state, DEV34_SEED_TS_SECS));
        assert!(!seed_dev34_fixtures(&mut state, DEV34_SEED_TS_SECS));

        assert_eq!(state.rules.len(), 2);
        assert_eq!(state.sample_events.len(), 4);
        assert_eq!(state.durable_quota_used, 0);
        assert_eq!(state.effects_emitted_count, 0);

        // Verify every seeded rule version strictly passes `crate::rules::syntax::parse_rule`.
        for rule in state.rules.values() {
            assert_eq!(rule.current_version, 2);
            assert_eq!(rule.latest_state, RuleLifecycleState::Published);
            assert_eq!(rule.published_version, Some(2));
            for ver in rule.versions.values() {
                let bytes = serde_json::to_vec(&ver.spec_json).expect("encode spec_json");
                let validated = crate::rules::syntax::parse_rule(&bytes)
                    .expect("seeded spec_json must pass crate::rules::syntax::parse_rule");
                assert_eq!(validated.spec().limits_version, 2);
            }
        }

        // Verify role-free capability separation & cross-tenant isolation
        for sid in ["subj-dev25-owner", "subj-dev25-owner-diag", "subj-dev25-admin"] {
            for cap in RuleEditorCapability::ALL {
                assert!(state.has_capability("proj-alpha", sid, cap));
            }
        }
        assert!(state.has_capability(
            "proj-alpha",
            "subj-dev25-mod",
            RuleEditorCapability::RuleRead
        ));
        assert!(state.has_capability(
            "proj-alpha",
            "subj-dev25-mod",
            RuleEditorCapability::RulePreview
        ));
        assert!(!state.has_capability(
            "proj-alpha",
            "subj-dev25-mod",
            RuleEditorCapability::RuleDraft
        ));
        assert!(!state.has_capability(
            "proj-alpha",
            "subj-dev25-mod",
            RuleEditorCapability::RulePublish
        ));
        assert!(!state.has_capability(
            "proj-alpha",
            "subj-dev25-member",
            RuleEditorCapability::RuleRead
        ));
        assert!(!state.has_capability(
            "proj-alpha",
            "subj-dev25-foreign",
            RuleEditorCapability::RuleRead
        ));
        assert!(state.has_capability(
            "proj-beta",
            "subj-dev25-foreign",
            RuleEditorCapability::RulePublish
        ));

        // JSON serialization roundtrip with deny_unknown_fields
        let encoded = serde_json::to_string(&state).expect("serialize rule_editor state");
        let decoded: RuleEditorState =
            serde_json::from_str(&encoded).expect("deserialize rule_editor state");
        assert_eq!(decoded, state);
    }
}

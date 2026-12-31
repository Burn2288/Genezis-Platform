//! DEV-33 Wave 1 (S1): Authoritative Manual Moderation, Effective Combined Measures &
//! Observable Signals domain model persisted inside `MfaState::moderation`.
//!
//! Security & architectural invariants:
//! - Strictly fail-closed: role labels NEVER grant capabilities; every action checks
//!   explicit `ModerationState::capabilities` (and live `AuthorityState` revocation).
//! - Separates `TELEGRAM_BOT_FLAG`, `CONFIRMED_VIOLATION`, `SUSPICION`, and
//!   `UNKNOWN_OBSERVATION` strictly: name script, language, silence, or missing rows
//!   NEVER prove a bot or violation.
//! - Uses caller-supplied UTC `now_secs` only; zero ambient `chrono::Utc::now()` / `Local::now()`.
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

pub const DEV33_SEED_TS_SECS: i64 = 1_797_000_000;
pub const MAX_MODERATION_OPAQUE_ID_LEN: usize = 128;
pub const MAX_MODERATION_TEXT_LEN: usize = 2048;

pub const SEED_SIGNAL_BOT_1: &str = "sig-dev33-bot-1";
pub const SEED_SIGNAL_VIOL_1: &str = "sig-dev33-viol-1";
pub const SEED_SIGNAL_SUSP_1: &str = "sig-dev33-susp-1";
pub const SEED_SIGNAL_UNK_1: &str = "sig-dev33-unk-1";
pub const SEED_EXT_DENY_1: &str = "ext-dev33-deny-1";

pub const SUBJECT_BOT_HELPER: &str = "subj-dev33-bot-helper";
pub const SUBJECT_SPAMMER: &str = "subj-dev33-spammer";
pub const SUBJECT_SUSPECT: &str = "subj-dev33-suspect";
pub const SUBJECT_QUIET: &str = "subj-dev33-quiet";
pub const SUBJECT_EXTDENY: &str = "subj-dev33-extdeny";

// ============================================================================
// Closed Error Model (`common.schema.json#/$defs/Error`)
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModerationFieldError {
    pub field: String,
    pub reason: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModerationError {
    pub status: u16,
    pub code: &'static str,
    pub detail_code: &'static str,
    pub retryable: bool,
    pub field_errors: Vec<ModerationFieldError>,
}

impl ModerationError {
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
            field_errors: vec![ModerationFieldError {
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
            "corr-moderation"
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

impl fmt::Display for ModerationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "MODERATION:{}:{}", self.code, self.detail_code)
    }
}

impl Error for ModerationError {}

// ============================================================================
// Domain Enums & Role-Free Capabilities
// ============================================================================

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
pub enum ModerationCapability {
    ModerationRead,
    ModerationSignalsRead,
    ModerationRestrict,
}

impl ModerationCapability {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ModerationRead => "moderation.read",
            Self::ModerationSignalsRead => "moderation.signals.read",
            Self::ModerationRestrict => "moderation.restrict",
        }
    }

    pub const ALL: [ModerationCapability; 3] = [
        Self::ModerationRead,
        Self::ModerationSignalsRead,
        Self::ModerationRestrict,
    ];
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ModerationSignalKind {
    TelegramBotFlag,
    ConfirmedViolation,
    #[default]
    Suspicion,
    UnknownObservation,
}

impl ModerationSignalKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TelegramBotFlag => "TELEGRAM_BOT_FLAG",
            Self::ConfirmedViolation => "CONFIRMED_VIOLATION",
            Self::Suspicion => "SUSPICION",
            Self::UnknownObservation => "UNKNOWN_OBSERVATION",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SignalEvidenceBasis {
    TelegramIsBotTrue,
    ConfirmedSpamEvent,
    ConfirmedAbuseEvent,
    #[default]
    HeuristicPattern,
    IncompleteEventLog,
    NameScriptOnly,
    LanguageOnly,
    SilenceOnly,
    MissingMembershipRow,
}

impl SignalEvidenceBasis {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TelegramIsBotTrue => "TELEGRAM_IS_BOT_TRUE",
            Self::ConfirmedSpamEvent => "CONFIRMED_SPAM_EVENT",
            Self::ConfirmedAbuseEvent => "CONFIRMED_ABUSE_EVENT",
            Self::HeuristicPattern => "HEURISTIC_PATTERN",
            Self::IncompleteEventLog => "INCOMPLETE_EVENT_LOG",
            Self::NameScriptOnly => "NAME_SCRIPT_ONLY",
            Self::LanguageOnly => "LANGUAGE_ONLY",
            Self::SilenceOnly => "SILENCE_ONLY",
            Self::MissingMembershipRow => "MISSING_MEMBERSHIP_ROW",
        }
    }

    /// Returns `true` for weak/non-evidentiary bases that MUST NEVER prove a bot or violation.
    pub const fn is_prohibited_proof_basis(self) -> bool {
        matches!(
            self,
            Self::NameScriptOnly
                | Self::LanguageOnly
                | Self::SilenceOnly
                | Self::MissingMembershipRow
        )
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ExternalReadbackState {
    #[default]
    None,
    Confirmed,
    Absent,
    Unknown,
}

impl ExternalReadbackState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "NONE",
            Self::Confirmed => "CONFIRMED",
            Self::Absent => "ABSENT",
            Self::Unknown => "UNKNOWN",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EffectiveState {
    #[default]
    Unrestricted,
    Restricted,
    UnknownExternal,
}

impl EffectiveState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unrestricted => "UNRESTRICTED",
            Self::Restricted => "RESTRICTED",
            Self::UnknownExternal => "UNKNOWN_EXTERNAL",
        }
    }
}

// ============================================================================
// Persisted Entities (`MfaState::moderation`)
// ============================================================================

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ModerationSignalRecord {
    pub id: String,
    pub version: u64,
    pub created_at_secs: i64,
    pub updated_at_secs: i64,
    pub tenant_id: String,
    pub community_id: String,
    pub resource_id: String,
    pub subject_id: String,
    pub kind: ModerationSignalKind,
    pub provenance: String,
    pub evidence_basis: SignalEvidenceBasis,
    pub source_event_id: String,
    pub observed_at_secs: i64,
    pub watermark_at_secs: i64,
    pub telegram_is_bot: bool,
    pub violation_proved: bool,
    pub bot_proved: bool,
    pub summary: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ExternalRestrictionFact {
    pub id: String,
    pub version: u64,
    pub tenant_id: String,
    pub resource_id: String,
    pub subject_id: String,
    pub readback_state: ExternalReadbackState,
    pub reason: String,
    pub updated_at_secs: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ModerationAuditEntry {
    pub id: String,
    pub at_secs: i64,
    pub tenant_id: String,
    pub resource_id: String,
    pub actor_id: String,
    pub subject_id: String,
    pub command_id: String,
    pub target_id: String,
    pub outcome_state: String,
    pub summary: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ModerationCommitReceipt {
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
pub struct ModerationIdempotencyRecord {
    pub command_id: String,
    pub subject_id: String,
    pub payload_sha256: String,
    pub response: Value,
    pub recorded_at_secs: i64,
}

/// Shared computed result for `CR-08.moderation.effective.read.v1` and `CR-08.moderation.projection.v1`.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EffectiveSubjectEvaluation {
    pub subject_id: String,
    pub resource_id: String,
    pub evaluated_at_secs: i64,
    pub effective_state: EffectiveState,
    pub send_messages: bool,
    pub send_media: bool,
    pub join: bool,
    pub active_causes: Vec<String>,
    pub blocking_causes: Vec<String>,
    pub expired_causes: Vec<String>,
    pub lifted_causes: Vec<String>,
    pub active_restriction_ids: Vec<String>,
    pub external_readback_state: ExternalReadbackState,
    pub external_denies: Vec<String>,
    pub raise_rights_deferred: bool,
    pub explanation: String,
}

// ============================================================================
// Authoritative Persisted Aggregate (`MfaState::moderation`)
// ============================================================================

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ModerationState {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) ranks: BTreeMap<String, super::ranks::Policy>,
    /// Aggregate CAS version (1 after initial seed; bumped on signal/external mutations).
    pub version: u64,
    /// Keyed by `ModerationSignalRecord::id`.
    pub signals: BTreeMap<String, ModerationSignalRecord>,
    /// Keyed by `ExternalRestrictionFact::id`.
    pub external_facts: BTreeMap<String, ExternalRestrictionFact>,
    /// Append-only moderation audit log (includes `CR-08.restriction.{apply,lift}.v1` hook).
    pub audit_log: Vec<ModerationAuditEntry>,
    /// Explicit role-free capability grants keyed by `"{tenant_id}|{subject_id}"`.
    pub capabilities: BTreeMap<String, BTreeSet<ModerationCapability>>,
    /// Keyed by `"{command_id}:{subject_id}:{idempotency_key}"`.
    pub idempotency: BTreeMap<String, ModerationIdempotencyRecord>,
    pub commit_receipts: Vec<ModerationCommitReceipt>,
    pub next_seq: u64,
}

impl ModerationState {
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
        cap: ModerationCapability,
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
        caps: &[ModerationCapability],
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
        cap: ModerationCapability,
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
        && count <= MAX_MODERATION_OPAQUE_ID_LEN
        && !value.chars().any(char::is_control)
        && !value.contains('<')
        && !value.contains('>')
}

// ============================================================================
// Deterministic Synthetic DEV-33 Fixtures (Idempotent, Strictly ASCII English)
// ============================================================================

/// Seeds deterministic DEV-33 role-free capabilities, 4 observable signals on
/// `res-alpha-1`, and 1 external deny fact `ext-dev33-deny-1` on `res-alpha-1`
/// (all strings strictly ASCII English so EN locale renders 0 Cyrillic).
///
/// Sets `moderation.version = 1` on initial seed and preserves all DEV-25..32 fixtures.
/// Returns `true` if `moderation` was newly seeded.
pub fn seed_dev33_fixtures(moderation: &mut ModerationState, now_secs: i64) -> bool {
    if moderation.signals.contains_key(SEED_SIGNAL_BOT_1)
        && moderation.external_facts.contains_key(SEED_EXT_DENY_1)
    {
        return false;
    }

    let ts = if now_secs > 0 {
        now_secs
    } else {
        DEV33_SEED_TS_SECS
    };
    if moderation.version == 0 {
        moderation.version = 1;
    }

    // 1. Role-free capabilities:
    // - proj-alpha: owner, owner_diag, admin, mod -> all 3 capabilities
    // - proj-alpha: member, applicant, applicant_2 -> NONE (403 FORBIDDEN)
    // - proj-beta: foreign_owner -> all 3 on proj-beta ONLY (404 on proj-alpha)
    let all_caps = ModerationCapability::ALL;
    moderation.grant_capabilities("proj-alpha", "subj-dev25-owner", &all_caps);
    moderation.grant_capabilities("proj-alpha", "subj-dev25-owner-diag", &all_caps);
    moderation.grant_capabilities("proj-alpha", "subj-dev25-admin", &all_caps);
    moderation.grant_capabilities("proj-alpha", "subj-dev25-mod", &all_caps);
    moderation.grant_capabilities("proj-beta", "subj-dev25-foreign", &all_caps);

    // 2. Four seeded observable signals on `res-alpha-1` (strictly ASCII English)
    let seeded_signals = [
        ModerationSignalRecord {
            id: SEED_SIGNAL_BOT_1.to_owned(),
            version: 1,
            created_at_secs: ts,
            updated_at_secs: ts,
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
            subject_id: SUBJECT_BOT_HELPER.to_owned(),
            kind: ModerationSignalKind::TelegramBotFlag,
            provenance: "telegram.getChatMember.user.is_bot".to_owned(),
            evidence_basis: SignalEvidenceBasis::TelegramIsBotTrue,
            source_event_id: "evt-dev33-bot-1".to_owned(),
            observed_at_secs: ts,
            watermark_at_secs: ts,
            telegram_is_bot: true,
            violation_proved: false,
            bot_proved: true,
            summary: "Telegram user.is_bot=true flag verified from chat member payload".to_owned(),
        },
        ModerationSignalRecord {
            id: SEED_SIGNAL_VIOL_1.to_owned(),
            version: 1,
            created_at_secs: ts,
            updated_at_secs: ts,
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
            subject_id: SUBJECT_SPAMMER.to_owned(),
            kind: ModerationSignalKind::ConfirmedViolation,
            provenance: "detector.spam.v1".to_owned(),
            evidence_basis: SignalEvidenceBasis::ConfirmedSpamEvent,
            source_event_id: "evt-dev33-viol-1".to_owned(),
            observed_at_secs: ts,
            watermark_at_secs: ts,
            telegram_is_bot: false,
            violation_proved: true,
            bot_proved: false,
            summary: "Confirmed spam flood threshold exceeded across verified events".to_owned(),
        },
        ModerationSignalRecord {
            id: SEED_SIGNAL_SUSP_1.to_owned(),
            version: 1,
            created_at_secs: ts,
            updated_at_secs: ts,
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
            subject_id: SUBJECT_SUSPECT.to_owned(),
            kind: ModerationSignalKind::Suspicion,
            provenance: "detector.heuristic.v1".to_owned(),
            evidence_basis: SignalEvidenceBasis::HeuristicPattern,
            source_event_id: "evt-dev33-susp-1".to_owned(),
            observed_at_secs: ts,
            watermark_at_secs: ts,
            telegram_is_bot: false,
            violation_proved: false,
            bot_proved: false,
            summary: "Unconfirmed burst pattern requires moderator review (not proved)".to_owned(),
        },
        ModerationSignalRecord {
            id: SEED_SIGNAL_UNK_1.to_owned(),
            version: 1,
            created_at_secs: ts,
            updated_at_secs: ts,
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
            subject_id: SUBJECT_QUIET.to_owned(),
            kind: ModerationSignalKind::UnknownObservation,
            provenance: "telegram.event_stream.gap".to_owned(),
            evidence_basis: SignalEvidenceBasis::IncompleteEventLog,
            source_event_id: "evt-dev33-unk-1".to_owned(),
            observed_at_secs: ts,
            watermark_at_secs: ts,
            telegram_is_bot: false,
            violation_proved: false,
            bot_proved: false,
            summary: "Observation gap present; silence or missing event is NOT a violation"
                .to_owned(),
        },
    ];
    for sig in seeded_signals {
        moderation.signals.entry(sig.id.clone()).or_insert(sig);
    }

    // 3. Seeded external restriction deny fact on `res-alpha-1`
    moderation
        .external_facts
        .entry(SEED_EXT_DENY_1.to_owned())
        .or_insert_with(|| ExternalRestrictionFact {
            id: SEED_EXT_DENY_1.to_owned(),
            version: 1,
            tenant_id: "proj-alpha".to_owned(),
            resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
            subject_id: SUBJECT_EXTDENY.to_owned(),
            readback_state: ExternalReadbackState::Confirmed,
            reason: "Pre-existing Telegram manual restriction observed".to_owned(),
            updated_at_secs: ts,
        });

    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_dev33_fixtures_is_idempotent_ascii_and_serde_roundtrips() {
        let mut state = ModerationState::default();
        assert!(seed_dev33_fixtures(&mut state, DEV33_SEED_TS_SECS));
        assert!(!seed_dev33_fixtures(&mut state, DEV33_SEED_TS_SECS));

        assert_eq!(state.version, 1);
        assert_eq!(state.signals.len(), 4);
        assert_eq!(state.external_facts.len(), 1);

        // Verify strict ASCII English across all seeded summaries/reasons
        for sig in state.signals.values() {
            assert!(sig.summary.is_ascii());
            assert!(sig.provenance.is_ascii());
        }
        for fact in state.external_facts.values() {
            assert!(fact.reason.is_ascii());
        }

        // Verify signal separation invariants
        let bot = &state.signals[SEED_SIGNAL_BOT_1];
        assert!(bot.telegram_is_bot && bot.bot_proved && !bot.violation_proved);
        let viol = &state.signals[SEED_SIGNAL_VIOL_1];
        assert!(!viol.telegram_is_bot && !viol.bot_proved && viol.violation_proved);
        let susp = &state.signals[SEED_SIGNAL_SUSP_1];
        assert!(!susp.telegram_is_bot && !susp.bot_proved && !susp.violation_proved);
        let unk = &state.signals[SEED_SIGNAL_UNK_1];
        assert!(!unk.telegram_is_bot && !unk.bot_proved && !unk.violation_proved);

        // Verify role-free capability separation & cross-tenant isolation
        for sid in [
            "subj-dev25-owner",
            "subj-dev25-owner-diag",
            "subj-dev25-admin",
            "subj-dev25-mod",
        ] {
            for cap in ModerationCapability::ALL {
                assert!(state.has_capability("proj-alpha", sid, cap));
            }
        }
        for sid in ["subj-dev25-member", "subj-dev25-applicant", "sub-applicant-2", "subj-dev25-foreign"] {
            for cap in ModerationCapability::ALL {
                assert!(!state.has_capability("proj-alpha", sid, cap));
            }
        }
        assert!(state.has_capability(
            "proj-beta",
            "subj-dev25-foreign",
            ModerationCapability::ModerationRestrict
        ));

        // JSON serialization roundtrip with deny_unknown_fields
        let encoded = serde_json::to_string(&state).expect("serialize moderation state");
        let decoded: ModerationState =
            serde_json::from_str(&encoded).expect("deserialize moderation state");
        assert_eq!(decoded, state);
    }
}

//! DEV17 data only: persisted snapshots never authorize a send. No token material.
use crate::{authority::model::CapabilityGrant, event_inbox::shared::IngressCoordinates};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AutomationCorrelation {
    pub(crate) root_id: String,
    pub(crate) evaluation_id: String,
    pub(crate) plan_id: String,
    pub(crate) item_id: String,
    pub(crate) rule_id: String,
    /// Exact canonical RuleVersion string; never a float/physical cast.
    pub(crate) rule_version: String,
    pub(crate) input_id: String,
    pub(crate) kill_epoch: u64,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum LiveAction {
    ApproveJoinRequest,
    DeclineJoinRequest,
    RestrictChatMember { duration_seconds: u32 },
    // Server-only CR-08 correlation. Lift observes, never grants rights.
    EntryMute { plan_id: String, until: i64 },
    EntryLiftRead { plan_id: String },
    DeleteMessage { message_id: i64 },
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum EffectIntent {
    Live {
        provider_user_id: String,
        action: LiveAction,
    },
    SyntheticModeration {
        provider_user_id: String,
    },
    AutomaticRule {
        provider_user_id: String,
        action: crate::rules::model::RuleAction,
        attribution: AutomationCorrelation,
    },
}
impl<'de> Deserialize<'de> for EffectIntent {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        // Persisted effect actions are canonical bounded integer DATA, not a
        // RuleSpec/version parser. This wire uses NO RawValue underneath an
        // internally-tagged caller (the accepted manual Outbox route uses one).
        #[derive(Deserialize)]
        #[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
        enum ActionWire {
            Warn,
            Review,
            Restrict {
                #[serde(rename = "durationSeconds")]
                duration_seconds: u32,
                dimension: crate::rules::model::RestrictionDimension,
            },
        }
        #[derive(Deserialize)]
        #[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE", deny_unknown_fields)]
        enum Wire {
            Live {
                provider_user_id: String,
                action: LiveAction,
            },
            SyntheticModeration {
                provider_user_id: String,
            },
            AutomaticRule {
                provider_user_id: String,
                action: ActionWire,
                attribution: AutomationCorrelation,
            },
        }
        use crate::rules::model::RuleAction;
        Ok(match Wire::deserialize(d)? {
            Wire::Live {
                provider_user_id,
                action,
            } => Self::Live {
                provider_user_id,
                action,
            },
            Wire::SyntheticModeration { provider_user_id } => {
                Self::SyntheticModeration { provider_user_id }
            }
            Wire::AutomaticRule {
                provider_user_id,
                action,
                attribution,
            } => Self::AutomaticRule {
                provider_user_id,
                attribution,
                action: match action {
                    ActionWire::Warn => RuleAction::Warn,
                    ActionWire::Review => RuleAction::Review,
                    ActionWire::Restrict {
                        duration_seconds,
                        dimension,
                    } => RuleAction::Restrict {
                        duration_seconds,
                        dimension,
                    },
                },
            },
        })
    }
}
impl EffectIntent {
    pub(crate) fn provider_user_id(&self) -> &str {
        match self {
            Self::Live {
                provider_user_id, ..
            }
            | Self::SyntheticModeration { provider_user_id }
            | Self::AutomaticRule {
                provider_user_id, ..
            } => provider_user_id,
        }
    }
    pub(crate) fn automation(&self) -> Option<&AutomationCorrelation> {
        match self {
            Self::AutomaticRule { attribution, .. } => Some(attribution),
            _ => None,
        }
    }
    pub(crate) fn semantic_kind(&self) -> &'static str {
        use crate::rules::model::RuleAction;
        match self {
            Self::Live {
                action: LiveAction::ApproveJoinRequest,
                ..
            } => "telegram.approve_join_request",
            Self::Live {
                action: LiveAction::DeclineJoinRequest,
                ..
            } => "telegram.decline_join_request",
            Self::Live {
                action: LiveAction::RestrictChatMember { .. },
                ..
            } => "telegram.restrict_chat_member",
            Self::Live { action: LiveAction::EntryMute { .. }, .. } => "entry.mute",
            Self::Live { action: LiveAction::EntryLiftRead { .. }, .. } => "entry.lift_read",
            Self::Live {
                action: LiveAction::DeleteMessage { .. },
                ..
            } => "telegram.delete_message",
            Self::SyntheticModeration { .. } => "moderation.restrict",
            Self::AutomaticRule {
                action: RuleAction::Warn,
                ..
            } => "automation.warn",
            Self::AutomaticRule {
                action: RuleAction::Review,
                ..
            } => "automation.review",
            Self::AutomaticRule {
                action: RuleAction::Restrict { .. },
                ..
            } => "automation.restrict",
        }
    }
    pub(crate) fn validate(&self) -> bool {
        let id = self.provider_user_id();
        if id.is_empty() || id.len() > 32 || !id.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
        if let Self::Live { action, .. } = self {
            if id.parse::<u64>().ok().filter(|v| *v > 0).is_none() {
                return false;
            }
            match action {
                LiveAction::RestrictChatMember { duration_seconds }
                    if !(30..=2592000).contains(duration_seconds) =>
                {
                    return false;
                }
                LiveAction::DeleteMessage { message_id } if *message_id <= 0 => return false,
                _ => {}
            }
        }
        if let Self::AutomaticRule {
            action,
            attribution,
            ..
        } = self
        {
            use crate::rules::model::RuleAction;
            if attribution.kill_epoch == 0 {
                return false;
            }
            if let RuleAction::Restrict {
                duration_seconds, ..
            } = action
            {
                if !(1..=2592000).contains(duration_seconds) {
                    return false;
                }
            }
        }
        true
    }
}
/// Exact initiating session/grant and pinned server coordinates, DATA not permit.
/// S3 alone creates a sealed current-UOW CreationPermit and rechecks this source.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AuthoritySnapshot {
    pub(crate) subject_id: String,
    pub(crate) session_id: String,
    pub(crate) audience: String,
    pub(crate) session_epoch: u64,
    pub(crate) identity_epoch: u64,
    pub(crate) session_binding_epoch: Option<u64>,
    pub(crate) privacy_epoch: u64,
    pub(crate) grant: CapabilityGrant,
    pub(crate) coordinates: IngressCoordinates,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Causation {
    pub(crate) event_id: String,
    pub(crate) normalized_digest: String,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum OperationStatus {
    Queued,
    Running,
    Confirmed,
    Failed,
    Unknown,
    Expired,
    Cancelled,
    Superseded,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum AttemptStatus {
    Prepared,
    SendStarted,
    AckSuccess,
    DefinitiveRefusal,
    Ambiguous,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Attempt {
    pub(crate) id: String,
    pub(crate) operation_id: String,
    pub(crate) fence: u64,
    pub(crate) status: AttemptStatus,
    pub(crate) prepared_at: i64,
    pub(crate) send_started_at: Option<i64>,
    pub(crate) completed_at: Option<i64>,
    /// A closed adapter result class, not raw provider content/error.
    pub(crate) result: Option<AttemptResult>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum AttemptResult {
    SyntheticConfirmed,
    TemporaryNonApplication,
    PermanentNonApplication,
    PossibleApplication,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Operation {
    pub(crate) id: String,
    pub(crate) action_id: String,
    pub(crate) effect_id: String,
    pub(crate) status: OperationStatus,
    pub(crate) version: u64,
    pub(crate) created_at: i64,
    pub(crate) updated_at: i64,
}
/// Immutable envelope except runner state/fencing. Intent/digest/authority/source
/// action and cause stay unchanged across every attempt and UNKNOWN outcome.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Effect {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) warning: Option<WarningDelivery>,
    pub(crate) id: String,
    pub(crate) operation_id: String,
    pub(crate) action_id: String,
    pub(crate) intent: EffectIntent,
    pub(crate) normalized_digest: String,
    pub(crate) authority: AuthoritySnapshot,
    pub(crate) causation: Option<Causation>,
    #[serde(default)]
    pub(crate) automation: Option<AutomationCorrelation>,
    pub(crate) fence: u64,
    pub(crate) lease_until: Option<i64>,
    pub(crate) next_attempt_at: i64,
    pub(crate) attempt_ids: Vec<String>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum LocalActionKind {
    SyntheticModerationRequested,
}
/// Explicit LOCAL request/decision only. This never claims external enforcement
/// or rewrites Inbox sanction/external-observation facts.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LocalAction {
    pub(crate) kind: LocalActionKind,
    pub(crate) id: String,
    pub(crate) operation_id: String,
    pub(crate) effect_id: String,
    pub(crate) normalized_digest: String,
    pub(crate) created_at: i64,
}
/// Genuine live adapter acknowledgment, separate from historical synthetic
/// AttemptResult and preserved atomically in the same Outbox aggregate/UOW.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
pub(crate) enum LiveEvidence {
    LiveConfirmed {
        receipt_id: String,
        operation_id: String,
        effect_id: String,
        intent_digest: String,
        fence: u64,
    },
}
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct OutboxState {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) warning_next: BTreeMap<String, i64>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) warning_opt_ins: BTreeMap<String, WarningOptIn>,
    pub(crate) live_evidence: BTreeMap<String, LiveEvidence>,
    pub(crate) actions: BTreeMap<String, LocalAction>,
    pub(crate) operations: BTreeMap<String, Operation>,
    pub(crate) effects: BTreeMap<String, Effect>,
    pub(crate) attempts: BTreeMap<String, Attempt>,
    /// Canonical bounded scope+actor+operation+target+request key -> operation.
    pub(crate) creation_keys: BTreeMap<String, String>,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct CreationResult {
    pub(crate) action_id: String,
    pub(crate) operation_id: String,
    pub(crate) effect_id: String,
    pub(crate) replayed: bool,
}

#[cfg(test)]
mod live_tests {
    use super::*;
    #[test]
    fn canonical_live_intents_roundtrip_and_evidence_preserves_legacy_state() {
        for action in [
            LiveAction::ApproveJoinRequest,
            LiveAction::DeclineJoinRequest,
            LiveAction::RestrictChatMember {
                duration_seconds: 300,
            },
            LiveAction::DeleteMessage { message_id: 12 },
        ] {
            let intent = EffectIntent::Live {
                provider_user_id: "987654321".into(),
                action,
            };
            assert!(intent.validate());
            let decoded: EffectIntent =
                serde_json::from_slice(&serde_json::to_vec(&intent).unwrap()).unwrap();
            assert_eq!(decoded, intent);
        }
        let bad = EffectIntent::Live {
            provider_user_id: "987654321".into(),
            action: LiveAction::RestrictChatMember {
                duration_seconds: 1,
            },
        };
        assert!(!bad.validate());
        let mut old: OutboxState = serde_json::from_str("{}").unwrap();
        assert!(old.live_evidence.is_empty());
        old.live_evidence.insert(
            "attempt".into(),
            LiveEvidence::LiveConfirmed {
                receipt_id: "receipt".into(),
                operation_id: "op".into(),
                effect_id: "effect".into(),
                intent_digest: "digest".into(),
                fence: 1,
            },
        );
        let wire = serde_json::to_string(&old).unwrap();
        assert!(wire.contains("LiveConfirmed"));
        assert!(!wire.contains("SyntheticConfirmed"));
        assert_eq!(serde_json::from_str::<OutboxState>(&wire).unwrap(), old);
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WarningOptIn {
    pub(crate) coordinates: crate::event_inbox::shared::IngressCoordinates,
    pub(crate) chat: i64,
    pub(crate) update_id: i64,
    pub(crate) sent_at: i64,
    pub(crate) consumed: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WarningDelivery {
    pub(super) digest: String,
    pub(super) chat: i64,
    pub(super) text: String,
    pub(super) admitted: i64,
    pub(super) expires: i64,
}

impl WarningDelivery {
    pub(super) fn valid(&self, effect: &Effect, now: i64) -> bool {
        matches!(&effect.intent, EffectIntent::AutomaticRule {
            action: crate::rules::model::RuleAction::Warn, attribution, ..
        } if effect.automation.as_ref() == Some(attribution))
            && self.digest == effect.normalized_digest
            && self.chat > 0 && self.chat.to_string() == effect.intent.provider_user_id()
            && self.admitted <= now && now < self.expires
            && self.expires.saturating_sub(self.admitted) <= 300
            && !self.text.trim().is_empty() && self.text.chars().count() <= 4096
            && !self.text.contains('\0')
    }
}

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
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum EffectIntent {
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
        let raw = Box::<serde_json::value::RawValue>::deserialize(d)?;
        Self::decode(raw.get()).map_err(serde::de::Error::custom)
    }
}
impl EffectIntent {
    fn decode(raw: &str) -> Result<Self, serde_json::Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
        enum Kind {
            SyntheticModeration,
            AutomaticRule,
        }
        #[derive(Deserialize)]
        struct Probe {
            kind: Kind,
        }
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Manual {
            kind: Kind,
            provider_user_id: String,
        }
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Automatic {
            kind: Kind,
            provider_user_id: String,
            action: crate::rules::model::RuleAction,
            attribution: AutomationCorrelation,
        }
        Ok(match serde_json::from_str::<Probe>(raw)?.kind {
            Kind::SyntheticModeration => {
                let Manual {
                    kind: _,
                    provider_user_id,
                } = serde_json::from_str(raw)?;
                Self::SyntheticModeration { provider_user_id }
            }
            Kind::AutomaticRule => {
                let Automatic {
                    kind: _,
                    provider_user_id,
                    action,
                    attribution,
                } = serde_json::from_str(raw)?;
                Self::AutomaticRule {
                    provider_user_id,
                    action,
                    attribution,
                }
            }
        })
    }
    pub(crate) fn provider_user_id(&self) -> &str {
        match self {
            Self::SyntheticModeration { provider_user_id }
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
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct OutboxState {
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

//! DEV17 data only: persisted snapshots never authorize a send. No token material.
use crate::{authority::model::CapabilityGrant, event_inbox::shared::IngressCoordinates};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE", deny_unknown_fields)]
pub(crate) enum EffectIntent {
    SyntheticModeration { provider_user_id: String },
}
impl EffectIntent {
    pub(crate) fn validate(&self) -> bool {
        match self {
            Self::SyntheticModeration { provider_user_id } => {
                !provider_user_id.is_empty()
                    && provider_user_id.len() <= 32
                    && provider_user_id.bytes().all(|b| b.is_ascii_digit())
            }
        }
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

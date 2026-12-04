//! DEV16 observed facts ONLY. No Identity, membership/grant, admission, sanction
//! enforcement, Telegram send or effect queue is created by these projections.
//! S2 commits each fact/application result with its consumer marker in the SAME
//! existing UOW; S4 rechecks current ingress context before every NEW effect and
//! current authority before reads. These stored records are never permission.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum ObservedMembership {
    #[default]
    Unknown,
    Present,
    Absent,
    Restricted,
}
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum LocalDecision {
    #[default]
    Unknown,
    ReviewRequired,
}
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum SanctionState {
    #[default]
    NotRequested,
    Unknown,
}
/// Observed provider snapshot, NEVER proof that a local request caused an effect.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE", deny_unknown_fields)]
pub(crate) enum ExternalObservation {
    #[default]
    Unknown,
    MembershipSnapshot {
        membership: ObservedMembership,
        provider_user_id: String,
    },
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum FactConsumer {
    Observations,
    LocalReview,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FactProvenance {
    pub(crate) event_id: String,
    pub(crate) normalized_digest: String,
    pub(crate) project_id: String,
    pub(crate) bot_id: String,
    pub(crate) binding_id: String,
    pub(crate) resource_id: String,
    pub(crate) received_at: i64,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FactApplication {
    pub(crate) result_id: String,
    pub(crate) event_id: String,
    pub(crate) normalized_digest: String,
    pub(crate) consumer: FactConsumer,
    pub(crate) applied_at: i64,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EventFacts {
    pub(crate) provenance: FactProvenance,
    pub(crate) membership_observation: ObservedMembership,
    pub(crate) local_decision: LocalDecision,
    pub(crate) sanction_state: SanctionState,
    pub(crate) external_observation: ExternalObservation,
    pub(crate) applications: BTreeMap<FactConsumer, FactApplication>,
}
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct FactState {
    pub(crate) events: BTreeMap<String, EventFacts>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FactError {
    InvalidInput,
    Conflict,
}

/// Returns the saved immutable event projection. None means no knowledge, not
/// observed absence, local admission or successful provider enforcement.
pub(crate) fn read(state: &FactState, event_id: &str) -> Option<EventFacts> {
    state.events.get(event_id).cloned()
}
pub(crate) fn list(state: &FactState, project_id: &str) -> Vec<EventFacts> {
    state
        .events
        .values()
        .filter(|facts| facts.provenance.project_id == project_id)
        .cloned()
        .collect()
}
// S1 embeds #[serde(default)] FactState in the shared Inbox aggregate. S2 calls
// apply(state, &S1_current_stored_event, FactConsumer, applied_at); the normalized
// event adapter is attached as soon as S1 publishes its actual event type.

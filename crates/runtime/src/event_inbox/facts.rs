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
    pub(crate) binding_version: u64,
    pub(crate) binding_epoch: u64,
    pub(crate) credential_epoch: u64,
    pub(crate) resource_id: String,
    pub(crate) resource_version: u64,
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
    pub(crate) fact_ids: Vec<String>,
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

use sha2::{Digest, Sha256};

fn stable_id(
    domain: &str,
    provenance: &FactProvenance,
    consumer: FactConsumer,
) -> Result<String, FactError> {
    let input = serde_json::to_vec(&(
        domain,
        &provenance.event_id,
        &provenance.normalized_digest,
        consumer,
    ))
    .map_err(|_| FactError::InvalidInput)?;
    Ok(format!("fact-{:x}", Sha256::digest(input)))
}
/// Pure domain projection. The only caller is the adapter from S1's immutable
/// normalized Inbox record. No public raw membership/decision write endpoint.
fn apply_projection(
    state: &mut FactState,
    provenance: FactProvenance,
    membership: ObservedMembership,
    provider_user_id: Option<String>,
    consumer: FactConsumer,
    applied_at: i64,
) -> Result<Vec<String>, FactError> {
    for id in [
        &provenance.event_id,
        &provenance.project_id,
        &provenance.bot_id,
        &provenance.binding_id,
        &provenance.resource_id,
    ] {
        crate::authority::model::validate_id(id).map_err(|_| FactError::InvalidInput)?;
    }
    if provenance.normalized_digest.is_empty()
        || provenance.normalized_digest.len() > 128
        || applied_at < provenance.received_at
        || (membership != ObservedMembership::Unknown
            && provider_user_id.as_ref().is_none_or(|id| id.is_empty()))
    {
        return Err(FactError::InvalidInput);
    }
    if let Some(saved) = state.events.get(&provenance.event_id) {
        if saved.provenance != provenance {
            return Err(FactError::Conflict);
        }
        if let Some(application) = saved.applications.get(&consumer) {
            return Ok(application.fact_ids.clone());
        }
    }
    let result_id = stable_id("application", &provenance, consumer)?;
    let domains: &[&str] = match consumer {
        FactConsumer::Observations => &["membership-observation", "external-observation"],
        FactConsumer::LocalReview => &["local-decision", "sanction-not-requested"],
    };
    let fact_ids = domains
        .iter()
        .map(|domain| stable_id(domain, &provenance, consumer))
        .collect::<Result<Vec<_>, _>>()?;
    let mut facts = state
        .events
        .get(&provenance.event_id)
        .cloned()
        .unwrap_or(EventFacts {
            provenance: provenance.clone(),
            membership_observation: ObservedMembership::Unknown,
            local_decision: LocalDecision::Unknown,
            sanction_state: SanctionState::NotRequested,
            external_observation: ExternalObservation::Unknown,
            applications: BTreeMap::new(),
        });
    match consumer {
        FactConsumer::Observations => {
            facts.membership_observation = membership;
            facts.external_observation = match provider_user_id {
                Some(provider_user_id) if membership != ObservedMembership::Unknown => {
                    ExternalObservation::MembershipSnapshot {
                        membership,
                        provider_user_id,
                    }
                }
                _ => ExternalObservation::Unknown,
            };
        }
        FactConsumer::LocalReview => {
            facts.local_decision = LocalDecision::ReviewRequired;
            // Deliberately no sanction intent, provider call or APPLIED state.
            // A review-required local decision does not imply enforcement.
        }
    }
    facts.applications.insert(
        consumer,
        FactApplication {
            result_id,
            event_id: provenance.event_id.clone(),
            normalized_digest: provenance.normalized_digest.clone(),
            consumer,
            applied_at,
            fact_ids: fact_ids.clone(),
        },
    );
    state.events.insert(provenance.event_id, facts);
    Ok(fact_ids)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn source() -> FactProvenance {
        FactProvenance {
            event_id: "event".into(),
            normalized_digest: "digest".into(),
            project_id: "project".into(),
            bot_id: "bot".into(),
            binding_id: "binding".into(),
            binding_version: 1,
            binding_epoch: 1,
            credential_epoch: 1,
            resource_id: "resource".into(),
            resource_version: 1,
            received_at: 100,
        }
    }
    #[test]
    fn membership_review_sanction_and_external_knowledge_remain_separate() {
        let mut state = FactState::default();
        assert_eq!(read(&state, "event"), None);
        let first = apply_projection(
            &mut state,
            source(),
            ObservedMembership::Present,
            Some("synthetic-provider-user".into()),
            FactConsumer::Observations,
            101,
        )
        .unwrap();
        let observed = read(&state, "event").unwrap();
        assert_eq!(observed.membership_observation, ObservedMembership::Present);
        assert_eq!(observed.local_decision, LocalDecision::Unknown);
        assert_eq!(observed.sanction_state, SanctionState::NotRequested);
        assert!(matches!(
            observed.external_observation,
            ExternalObservation::MembershipSnapshot { .. }
        ));
        let second = apply_projection(
            &mut state,
            source(),
            ObservedMembership::Present,
            Some("synthetic-provider-user".into()),
            FactConsumer::LocalReview,
            102,
        )
        .unwrap();
        let reviewed = read(&state, "event").unwrap();
        assert_eq!(reviewed.local_decision, LocalDecision::ReviewRequired);
        assert_eq!(
            reviewed.membership_observation,
            observed.membership_observation
        );
        assert_eq!(reviewed.external_observation, observed.external_observation);
        assert_eq!(reviewed.sanction_state, SanctionState::NotRequested);
        assert!(first.iter().all(|id| !second.contains(id)));
    }
    #[test]
    fn saved_replay_preserves_ids_timestamps_unknowns_and_conflicting_original() {
        let mut state = FactState::default();
        let first = apply_projection(
            &mut state,
            source(),
            ObservedMembership::Unknown,
            None,
            FactConsumer::LocalReview,
            101,
        )
        .unwrap();
        let mut restored: FactState =
            serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap();
        assert_eq!(
            apply_projection(
                &mut restored,
                source(),
                ObservedMembership::Unknown,
                None,
                FactConsumer::LocalReview,
                999
            )
            .unwrap(),
            first
        );
        assert_eq!(restored, state);
        let before = restored.clone();
        let mut changed = source();
        changed.normalized_digest = "different".into();
        assert_eq!(
            apply_projection(
                &mut restored,
                changed,
                ObservedMembership::Absent,
                Some("provider-user".into()),
                FactConsumer::Observations,
                103
            ),
            Err(FactError::Conflict)
        );
        assert_eq!(restored, before);
        let view = read(&restored, "event").unwrap();
        assert_eq!(view.membership_observation, ObservedMembership::Unknown);
        assert_eq!(view.external_observation, ExternalObservation::Unknown);
        assert_eq!(view.local_decision, LocalDecision::ReviewRequired);
        assert_eq!(view.sanction_state, SanctionState::NotRequested);
    }
}

/// Exact S2 seam over S1's immutable, server-resolved Inbox record. S2 checks
/// current ResolvedIngress before each NEW call; this adapter grants no authority.
pub(crate) fn apply(
    state: &mut FactState,
    record: &super::model::InboxRecord,
    consumer: FactConsumer,
    applied_at: i64,
) -> Result<Vec<String>, FactError> {
    use super::model::{MembershipStatus, SyntheticUpdate};
    if record.quarantined {
        return Err(FactError::Conflict);
    }
    if !record.update.validate()
        || record.update.provider_chat_id() != record.coordinates.provider_chat_id
    {
        return Err(FactError::InvalidInput);
    }
    let (membership, provider_user_id) = match &record.update {
        SyntheticUpdate::MembershipSnapshot {
            membership,
            provider_user_id,
            ..
        } => (
            match membership {
                MembershipStatus::Unknown => ObservedMembership::Unknown,
                MembershipStatus::Present => ObservedMembership::Present,
                MembershipStatus::Absent => ObservedMembership::Absent,
                MembershipStatus::Restricted => ObservedMembership::Restricted,
            },
            Some(provider_user_id.clone()),
        ),
    };
    let coordinate = &record.coordinates;
    let provenance = FactProvenance {
        event_id: record.event_id.clone(),
        normalized_digest: record.normalized_digest.clone(),
        project_id: coordinate.project_id.clone(),
        bot_id: coordinate.bot_id.clone(),
        binding_id: coordinate.binding_id.clone(),
        binding_version: coordinate.binding_version,
        binding_epoch: coordinate.binding_epoch,
        credential_epoch: coordinate.credential_epoch,
        resource_id: coordinate.resource_id.clone(),
        resource_version: coordinate.resource_version,
        received_at: record.received_at,
    };
    apply_projection(
        state,
        provenance,
        membership,
        provider_user_id,
        consumer,
        applied_at,
    )
}

//! DEV16 S2 finite consumers; not an external effect queue/worker/lease system.
//! S1 embeds serde(default) ConsumerState in InboxState under the existing GLOBAL
//! MFA lock. S3 owns facts; S4 re-resolves current binding/resource before EACH
//! NEW result and persists marker+facts+result+audit/receipt in the SAME UOW.
//! Stored ingestion is NOT perpetual authority; stale/disabled binding must deny
//! new work even for a previously received event. Completed results stay stable.
//! API: process(&mut InboxState,&ResolvedIngress,event_id,budget,uow,&DbUtc).
//! read_progress(&ConsumerState,event_id,digest) is a saved projection, requiring
//! S4 current owner visibility before release. S3 adapter consumed by process:
//! facts::apply(&mut FactState,&InboxRecord,FactConsumer,applied_at)->Vec<String>;
//! its persisted FactApplication provides the actual stable result ID/timestamp.
//! Two consumers ObservationProjection and LocalReviewProjection;
//! budget=1 commits a bounded partial fan-out, retry processes only missing work.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum ConsumerId {
    ObservationProjection,
    LocalReviewProjection,
}
impl ConsumerId {
    pub(crate) const ALL: [Self; 2] = [Self::ObservationProjection, Self::LocalReviewProjection];
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ConsumerProgress {
    pub(crate) event_id: String,
    pub(crate) digest: String,
    pub(crate) consumer: ConsumerId,
    pub(crate) result_id: String,
    pub(crate) applied_at: i64,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApplicationResult {
    pub(crate) id: String,
    pub(crate) event_id: String,
    pub(crate) digest: String,
    pub(crate) consumer: ConsumerId,
    pub(crate) fact_ids: Vec<String>,
    pub(crate) applied_at: i64,
}
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ConsumerState {
    /// Event ID -> intended consumer -> completed exact result. No pending allow.
    pub(crate) progress: BTreeMap<String, BTreeMap<ConsumerId, ConsumerProgress>>,
    pub(crate) results: BTreeMap<String, ApplicationResult>,
    pub(crate) applied_counts: BTreeMap<ConsumerId, u64>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ConsumerError {
    Denied,
    Conflict,
    InvalidInput,
}
impl std::fmt::Display for ConsumerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "CONSUMER:{self:?}")
    }
}
impl std::error::Error for ConsumerError {}
type Result<T> = std::result::Result<T, ConsumerError>;
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct ProcessResult {
    pub(crate) event_id: String,
    pub(crate) applied: Vec<ApplicationResult>,
    pub(crate) completed: Vec<ApplicationResult>,
    pub(crate) remaining: Vec<ConsumerId>,
}

impl ConsumerState {
    fn completed_result(
        &self,
        event_id: &str,
        digest: &str,
        consumer: ConsumerId,
    ) -> Result<Option<&ApplicationResult>> {
        let Some(marker) = self
            .progress
            .get(event_id)
            .and_then(|markers| markers.get(&consumer))
        else {
            return Ok(None);
        };
        let result = self
            .results
            .get(&marker.result_id)
            .ok_or(ConsumerError::Conflict)?;
        if marker.event_id != event_id
            || marker.digest != digest
            || marker.consumer != consumer
            || result.id != marker.result_id
            || result.event_id != event_id
            || result.digest != digest
            || result.consumer != consumer
            || result.applied_at != marker.applied_at
        {
            return Err(ConsumerError::Conflict);
        }
        Ok(Some(result))
    }
    /// Called only on the same candidate as the actual fact changes. A marker
    /// cannot be saved independently of its result or count by the processor.
    fn record_result(&mut self, result: ApplicationResult) -> Result<()> {
        if self
            .completed_result(&result.event_id, &result.digest, result.consumer)?
            .is_some()
            || self.results.contains_key(&result.id)
        {
            return Err(ConsumerError::Conflict);
        }
        let count = self
            .applied_counts
            .get(&result.consumer)
            .copied()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or(ConsumerError::Conflict)?;
        let marker = ConsumerProgress {
            event_id: result.event_id.clone(),
            digest: result.digest.clone(),
            consumer: result.consumer,
            result_id: result.id.clone(),
            applied_at: result.applied_at,
        };
        self.progress
            .entry(result.event_id.clone())
            .or_default()
            .insert(result.consumer, marker);
        self.applied_counts.insert(result.consumer, count);
        self.results.insert(result.id.clone(), result);
        Ok(())
    }
    fn result_view(
        &self,
        event_id: &str,
        digest: &str,
        applied: Vec<ApplicationResult>,
    ) -> Result<ProcessResult> {
        let mut completed = Vec::new();
        let mut remaining = Vec::new();
        for consumer in ConsumerId::ALL {
            match self.completed_result(event_id, digest, consumer)? {
                Some(result) => completed.push(result.clone()),
                None => remaining.push(consumer),
            }
        }
        Ok(ProcessResult {
            event_id: event_id.into(),
            applied,
            completed,
            remaining,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_progress_survives_reload_with_original_result_and_count() {
        let mut state = ConsumerState::default();
        let result = ApplicationResult {
            id: "result.observed".into(),
            event_id: "event".into(),
            digest: "digest".into(),
            consumer: ConsumerId::ObservationProjection,
            fact_ids: vec!["event".into()],
            applied_at: 100,
        };
        state.record_result(result.clone()).unwrap();
        let mut restored: ConsumerState =
            serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap();
        let view = restored.result_view("event", "digest", Vec::new()).unwrap();
        assert_eq!(view.completed, vec![result.clone()]);
        assert_eq!(view.remaining, vec![ConsumerId::LocalReviewProjection]);
        assert!(restored.record_result(result).is_err());
        assert_eq!(
            restored.applied_counts[&ConsumerId::ObservationProjection],
            1
        );
        assert_eq!(restored.results.len(), 1);
        assert_eq!(
            restored.result_view("event", "changed", Vec::new()),
            Err(ConsumerError::Conflict)
        );
    }
}

/// Saved read projection only. S4 first authorizes the ORIGINAL event's project
/// under current owner policy; an event ID/digest is not a visibility capability.
pub(crate) fn read_progress(
    state: &ConsumerState,
    event_id: &str,
    digest: &str,
) -> Result<ProcessResult> {
    state.result_view(event_id, digest, Vec::new())
}

use super::{
    facts::{self, FactConsumer, FactError},
    ingress,
    model::{InboxRecord, InboxState},
    shared::ResolvedIngress,
};
use crate::identity::store::{DbUtc, IdentityUnitOfWork};
fn fact_consumer(consumer: ConsumerId) -> FactConsumer {
    match consumer {
        ConsumerId::ObservationProjection => FactConsumer::Observations,
        ConsumerId::LocalReviewProjection => FactConsumer::LocalReview,
    }
}
fn fact_error(error: FactError) -> ConsumerError {
    match error {
        FactError::Conflict => ConsumerError::Conflict,
        FactError::InvalidInput => ConsumerError::InvalidInput,
    }
}
fn check_saved(state: &InboxState, record: &InboxRecord, consumer: ConsumerId) -> Result<()> {
    let completed =
        state
            .consumers
            .completed_result(&record.event_id, &record.normalized_digest, consumer)?;
    let fact_application = state
        .facts
        .events
        .get(&record.event_id)
        .and_then(|event| event.applications.get(&fact_consumer(consumer)));
    match (completed, fact_application) {
        (None, None) => Ok(()),
        (Some(result), Some(application))
            if result.id == application.result_id
                && result.event_id == application.event_id
                && result.digest == application.normalized_digest
                && result.applied_at == application.applied_at
                && result.fact_ids == application.fact_ids =>
        {
            Ok(())
        }
        _ => Err(ConsumerError::Conflict),
    }
}
// Only a complete, internally consistent projection can feed live rule execution.
// Rebuild two bounded projections in memory using the same writer. A progress
// marker alone cannot substitute for the stored observation and its provenance.
pub(crate) fn require_facts(state: &InboxState, record: &InboxRecord) -> Result<()> {
    let event = &record.event_id;
    if record.quarantined || state.dedup.get(&record.coordinates.bot_id)
        .and_then(|ids| ids.get(&record.update.update_id())) != Some(event)
    {
        return Err(ConsumerError::Conflict);
    }
    let mut expected = facts::FactState::default();
    for consumer in ConsumerId::ALL {
        check_saved(state, record, consumer)?;
        let result = state.consumers.completed_result(event, &record.normalized_digest, consumer)?
            .ok_or(ConsumerError::Conflict)?;
        facts::apply(&mut expected, record, fact_consumer(consumer), result.applied_at)
            .map_err(fact_error)?;
    }
    if state.facts.events.get(event) != expected.events.get(event) {
        return Err(ConsumerError::Conflict);
    }
    Ok(())
}

/// S4 calls on the actual locked InboxState AFTER durable receive. At most two
/// finite domain projections; budget=1 deliberately commits one result+marker.
/// The same candidate contains BOTH actual S3 facts and progress/results. S4
/// persists it with mandatory audit/receipt in the existing UOW before response.
/// No new source credential, actor, external operation or success is minted.
pub(crate) fn process(
    state: &mut InboxState,
    context: &ResolvedIngress<'_>,
    event_id: &str,
    budget: usize,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
) -> Result<ProcessResult> {
    if !(1..=ConsumerId::ALL.len()).contains(&budget) {
        return Err(ConsumerError::InvalidInput);
    }
    let record = state
        .records
        .get(event_id)
        .ok_or(ConsumerError::Denied)?
        .clone();
    if record.event_id != event_id
        || &record.coordinates != context.coordinates()
        || ingress::normalized_digest(&record.update).map_err(|_| ConsumerError::InvalidInput)?
            != record.normalized_digest
    {
        return Err(ConsumerError::Conflict);
    }
    for consumer in ConsumerId::ALL {
        check_saved(state, &record, consumer)?;
    }
    let mut candidate = state.clone();
    let mut applied = Vec::new();
    for consumer in ConsumerId::ALL {
        if candidate
            .consumers
            .completed_result(event_id, &record.normalized_digest, consumer)?
            .is_some()
        {
            continue;
        }
        if applied.len() == budget {
            break;
        }
        if record.quarantined {
            return Err(ConsumerError::Denied);
        }
        // This is the ACTUAL current-UOW seal, never an old ingestion receipt.
        // Each new consumer separately rechecks current active custody/binding,
        // epochs and saved resource mapping against immutable original scope.
        context
            .ensure_current(uow, clock)
            .map_err(|_| ConsumerError::Denied)?;
        if &record.coordinates != context.coordinates() {
            return Err(ConsumerError::Denied);
        }
        let result = project(&mut candidate, &record, consumer, clock.value().timestamp())?;
        applied.push(result);
    }
    let view = candidate
        .consumers
        .result_view(event_id, &record.normalized_digest, applied)?;
    *state = candidate;
    Ok(view)
}

// The authenticated processor owns admission and commits the candidate as a unit.
fn project(candidate: &mut InboxState, record: &InboxRecord, consumer: ConsumerId,
           applied_at: i64) -> Result<ApplicationResult> {
    let event_id = record.event_id.as_str();
    let kind = fact_consumer(consumer);
    let fact_ids = facts::apply(
        &mut candidate.facts,
        record,
        kind,
        applied_at,
    )
    .map_err(fact_error)?;
    let application = candidate
        .facts
        .events
        .get(event_id)
        .and_then(|event| event.applications.get(&kind))
        .ok_or(ConsumerError::Conflict)?;
    let result = ApplicationResult {
        id: application.result_id.clone(),
        event_id: event_id.into(),
        digest: record.normalized_digest.clone(),
        consumer,
        fact_ids,
        applied_at: application.applied_at,
    };
    candidate.consumers.record_result(result.clone())?;
    check_saved(candidate, record, consumer)?;
    Ok(result)
}

#[cfg(test)]
pub(super) fn project_fixture(state: &mut InboxState, record: &InboxRecord, consumer: ConsumerId) {
    project(state, record, consumer, record.received_at + 1).unwrap();
}

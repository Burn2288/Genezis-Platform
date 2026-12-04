//! DEV16 S2 finite consumers; not an external effect queue/worker/lease system.
//! S1 embeds serde(default) ConsumerState in InboxState under the existing GLOBAL
//! MFA lock. S3 owns facts; S4 re-resolves current binding/resource before EACH
//! NEW result and persists marker+facts+result+audit/receipt in the SAME UOW.
//! Stored ingestion is NOT perpetual authority; stale/disabled binding must deny
//! new work even for a previously received event. Completed results stay stable.
//! Early seam: two consumers ObservationProjection and LocalReviewProjection;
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
    EntropyUnavailable,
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
fn fresh_result_id() -> Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes).map_err(|_| ConsumerError::EntropyUnavailable)?;
    Ok(format!(
        "dev16.result.{}",
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ))
}

// Concrete peer seam needed (no local actor/binding policy copy):
// S1 InboxRecord must pin immutable event ID/digest, normalized update and resolved
// project/binding/credential epochs/reference/resource. S1 embeds ConsumerState.
// S3: apply_observations / apply_local_review on FactState with current typed
// normalized event/context -> actual persisted fact ID(s), no external send.
// S4: nonserializable current context with ensure_for(stored_record,current BYOB,
// current AuthorityState,genuine actor,UOW,now), checking original pinned scope,
// resource and current active credential fences. It is rechecked before EACH
// missing consumer effect. A request/body `verified=true` is never this context.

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

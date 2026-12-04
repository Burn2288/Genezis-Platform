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

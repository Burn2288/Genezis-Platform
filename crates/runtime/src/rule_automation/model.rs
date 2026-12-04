//! DEV19 durable DATA in the existing GLOBAL aggregate/UOW; not authority.
//! S2 owns ALL ledger mutators. S3 resolves actual saved input/rule/current grants;
//! S4 owns separate KillState. No request may mint a root or a budget allowance.
//! UTC times are bounded epoch seconds in this isolated functional projection.
//! Retention fields are MINIMA, never GC permission through unresolved descendants.
use crate::{
    event_inbox::shared::IngressCoordinates,
    rules::{
        model::{RuleAction, RuleVersion},
        shared::SavedInput,
    },
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) const ROOT_MAX_COMPUTE_UNITS: u64 = 100_000;
pub(crate) const ROOT_MAX_INTENTS: u64 = 8;
pub(crate) const ROOT_MAX_EVENTS: u64 = 32;
pub(crate) const ROOT_MAX_DEPTH: u32 = 4;
pub(crate) const ROOT_LIFETIME_SECONDS: i64 = 86_400;
pub(crate) const EVALUATION_COMPUTE_UPPER_BOUND: u64 = 10_000;
pub(crate) const RESERVATION_LEASE_SECONDS: i64 = 30;
pub(crate) const RESOURCE_MINUTE_MAX_INTENTS: u64 = 100;
pub(crate) const RESOURCE_MINUTE_MAX_COMPUTE_UNITS: u64 = 1_000_000;
pub(crate) const TENANT_MINUTE_MAX_INTENTS: u64 = 1_000;
pub(crate) const TENANT_MINUTE_MAX_COMPUTE_UNITS: u64 = 10_000_000;
pub(crate) const CONTROL_RETENTION_SECONDS: i64 = 37 * 86_400;

/// The ONE original Inbox event+tenant is the root key. Never rule/version,
/// synthetic observation/fixture ID, retry ID or current minute. No refresh.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RootKey {
    pub(crate) tenant_id: String,
    pub(crate) source_event_id: String,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SourceProvenance {
    pub(crate) source_event_id: String,
    pub(crate) source_digest: String,
    pub(crate) coordinates: IngressCoordinates,
    pub(crate) subject_id: String,
    pub(crate) received_at: i64,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RuleIdentity {
    pub(crate) rule_id: String,
    pub(crate) version: RuleVersion,
    pub(crate) normalized_digest: String,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum RootState {
    Open,
    Closed,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum RootProvenance {
    VerifiedExternal,
    Derived,
    ManualReviewed,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Root {
    pub(crate) id: String,
    pub(crate) key: RootKey,
    pub(crate) source: SourceProvenance,
    pub(crate) provenance: RootProvenance,
    pub(crate) first_input_id: String,
    pub(crate) state: RootState,
    pub(crate) version: u64,
    pub(crate) created_at: i64,
    pub(crate) expires_at: i64,
    /// Total liability: pending upper holds PLUS retained settled computation.
    /// Only proven unused computation is refundable; no independent fresh pool.
    pub(crate) compute_debited: u64,
    pub(crate) intents_committed: u64,
    pub(crate) events_committed: u64,
    /// Future ancestry data only; no detector/derived-root producer in DEV19.
    pub(crate) depth: u32,
    pub(crate) ancestor_root_ids: Vec<String>,
    pub(crate) visited_rules: Vec<RuleIdentity>,
    pub(crate) closed_at: Option<i64>,
    pub(crate) retain_until: i64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum EvaluationMode {
    Execute,
}
/// Input ID is the actual saved observation being evaluated; root uniqueness
/// remains the original Inbox source. RuleVersion stays exact, never a float.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EvaluationKey {
    pub(crate) tenant_id: String,
    pub(crate) rule_id: String,
    pub(crate) rule_version: RuleVersion,
    pub(crate) input_id: String,
    pub(crate) mode: EvaluationMode,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum EvaluationState {
    Ready,
    Evaluating,
    Planned,
    Stopped,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Evaluation {
    pub(crate) id: String,
    pub(crate) key: EvaluationKey,
    pub(crate) root_id: String,
    pub(crate) rule: RuleIdentity,
    /// Actual immutable saved fixture observation, not client trusted facts.
    pub(crate) input: SavedInput,
    pub(crate) state: EvaluationState,
    /// Null for pre-admission STOPPED with zero charge and no reservation row.
    pub(crate) reservation_id: Option<String>,
    pub(crate) commit_id: Option<String>,
    pub(crate) kill_epoch: u64,
    pub(crate) created_at: i64,
    pub(crate) retain_until: i64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum ReservationState {
    Reserved,
    Committed,
    Closed,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Reservation {
    pub(crate) id: String,
    pub(crate) evaluation_id: String,
    pub(crate) root_id: String,
    pub(crate) state: ReservationState,
    pub(crate) compute_upper_bound: u64,
    /// E1 sets units=debited=10000, refunded=0, actual=None, proven=false.
    pub(crate) compute_units: u64,
    pub(crate) compute_debited: u64,
    pub(crate) compute_refunded: u64,
    pub(crate) actual_compute_units: Option<u64>,
    pub(crate) completion_proven: bool,
    /// Both ZERO at E1; whole successful E2 alone allocates these dimensions.
    pub(crate) intent_units: u64,
    pub(crate) event_units: u64,
    pub(crate) tenant_window_id: String,
    pub(crate) resource_window_id: String,
    pub(crate) lease_owner: String,
    pub(crate) fence: u64,
    /// DB UTC deadline <= original root expiry; never heartbeat refreshed.
    pub(crate) lease_until: i64,
    pub(crate) kill_epoch: u64,
    pub(crate) created_at: i64,
    pub(crate) settled_at: Option<i64>,
    pub(crate) retain_until: i64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum CommitStatus {
    Match,
    NoMatch,
    Stopped,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum StopReason {
    ComputeCapacity,
    IntentCapacity,
    EventCapacity,
    ResourceCapacity,
    TenantCapacity,
    RootExpired,
    Depth,
    KillSwitch,
    StaleSource,
    Authorization,
    EvaluationLimit,
    LeaseExpired,
    AmbiguousComputation,
    InvalidPlan,
}
/// Stable terminal receipt. Its ID/result survives replay. STOPPED before E1 has
/// no reservation and actual_units=Some(0); uncertain admitted compute has None.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Commit {
    pub(crate) id: String,
    pub(crate) evaluation_id: String,
    pub(crate) root_id: String,
    pub(crate) reservation_id: Option<String>,
    pub(crate) status: CommitStatus,
    pub(crate) reason: Option<StopReason>,
    pub(crate) actual_units: Option<u64>,
    pub(crate) compute_debited: u64,
    pub(crate) committed_intents: u64,
    pub(crate) committed_events: u64,
    pub(crate) plan_id: Option<String>,
    pub(crate) generated_event_ids: Vec<String>,
    pub(crate) committed_at: i64,
    pub(crate) retain_until: i64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum PlanState {
    Ready,
    Disabled,
    Dispatched,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Plan {
    pub(crate) id: String,
    pub(crate) tenant_id: String,
    pub(crate) root_id: String,
    pub(crate) evaluation_id: String,
    pub(crate) commit_id: String,
    pub(crate) rule: RuleIdentity,
    pub(crate) input_id: String,
    pub(crate) state: PlanState,
    pub(crate) kill_epoch: u64,
    pub(crate) item_ids: Vec<String>,
    pub(crate) created_at: i64,
    pub(crate) retain_until: i64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum PlanItemState {
    Ready,
    Admitted,
    Cancelled,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OutboxLink {
    pub(crate) action_id: String,
    pub(crate) operation_id: String,
    pub(crate) effect_id: String,
    pub(crate) normalized_digest: String,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlanItem {
    pub(crate) id: String,
    pub(crate) plan_id: String,
    pub(crate) ordinal: u16,
    /// Preserve warn/review/restrict AND exact duration/dimension, never flatten.
    pub(crate) action: RuleAction,
    pub(crate) resource_id: String,
    pub(crate) subject_id: String,
    pub(crate) intent_fingerprint: String,
    pub(crate) state: PlanItemState,
    pub(crate) outbox: Option<OutboxLink>,
}
/// Storage quota dimension, NOT TENANT/GLOBAL_OWNER authorization scope.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum AutomationWindowKind {
    Tenant,
    Resource,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WindowKey {
    pub(crate) tenant_id: String,
    pub(crate) kind: AutomationWindowKind,
    pub(crate) scope_id: String,
    pub(crate) minute_start: i64,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AutomationWindow {
    pub(crate) id: String,
    pub(crate) key: WindowKey,
    pub(crate) version: u64,
    /// Pending upper holds plus retained settled debits in THIS original minute.
    pub(crate) compute_debited: u64,
    pub(crate) intents_committed: u64,
    pub(crate) retain_until: i64,
}
/// DISTINCT generated event allocation identity. Transport retries do not add
/// entries or charge this dimension again; allocation occurs only in whole E2.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct GeneratedEventAllocation {
    pub(crate) event_id: String,
    pub(crate) root_id: String,
    pub(crate) producer_commit_id: String,
    pub(crate) event_index: u16,
    pub(crate) created_at: i64,
}
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct CausalState {
    pub(crate) roots: BTreeMap<String, Root>,
    pub(crate) root_keys: BTreeMap<String, String>,
    pub(crate) evaluations: BTreeMap<String, Evaluation>,
    pub(crate) evaluation_keys: BTreeMap<String, String>,
    pub(crate) reservations: BTreeMap<String, Reservation>,
    pub(crate) commits: BTreeMap<String, Commit>,
    pub(crate) plans: BTreeMap<String, Plan>,
    pub(crate) items: BTreeMap<String, PlanItem>,
    pub(crate) windows: BTreeMap<String, AutomationWindow>,
    pub(crate) window_keys: BTreeMap<String, String>,
    pub(crate) generated_events: BTreeMap<String, GeneratedEventAllocation>,
}

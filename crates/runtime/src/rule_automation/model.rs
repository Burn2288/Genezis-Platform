//! DEV19 durable DATA in the existing GLOBAL aggregate/UOW; not authority.
//! S2 owns ALL ledger mutators. S3 resolves actual saved input/rule/current grants;
//! S4 owns separate KillState. No request may mint a root or a budget allowance.
//! UTC times are bounded epoch seconds in this isolated functional projection.
//! Retention fields are MINIMA, never GC permission through unresolved descendants.
use crate::{
    effect_outbox::model::AuthoritySnapshot,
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
    /// Exact E1 initiating actor/session/grant snapshot, DATA only. E2 and each
    /// send reauthorize this source; another still-valid root grant cannot replace it.
    pub(crate) initiator: AuthoritySnapshot,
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

// Length-framed UTF-8 keys do not collide on separators inside opaque IDs.
// Exact RuleVersion canonicalizes mathematically equal decimal/exponent input.
fn framed(parts: &[&str]) -> String {
    parts
        .iter()
        .map(|part| format!("{}:{part}", part.len()))
        .collect()
}
impl RootKey {
    pub(crate) fn storage_key(&self) -> String {
        framed(&[&self.tenant_id, &self.source_event_id])
    }
}
impl EvaluationKey {
    pub(crate) fn storage_key(&self) -> String {
        framed(&[
            &self.tenant_id,
            &self.rule_id,
            &self.rule_version.canonical(),
            &self.input_id,
            "EXECUTE",
        ])
    }
}
impl WindowKey {
    pub(crate) fn storage_key(&self) -> String {
        let kind = match self.kind {
            AutomationWindowKind::Tenant => "TENANT",
            AutomationWindowKind::Resource => "RESOURCE",
        };
        framed(&[
            &self.tenant_id,
            kind,
            &self.scope_id,
            &self.minute_start.to_string(),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn identity() -> RuleIdentity {
        serde_json::from_str(
            r#"{"rule_id":"rule","version":1e1000,"normalized_digest":"rule-digest"}"#,
        )
        .unwrap()
    }
    fn coordinates() -> IngressCoordinates {
        IngressCoordinates {
            bot_id: "900001".into(),
            project_id: "tenant".into(),
            binding_id: "binding".into(),
            binding_version: 1,
            binding_epoch: 1,
            credential_epoch: 1,
            custody_receipt_id: "receipt-reference".into(),
            resource_id: "resource".into(),
            resource_version: 1,
            provider_chat_id: "-42".into(),
        }
    }
    fn causal_fixture() -> CausalState {
        use crate::rules::{model::RestrictionDimension, shared::InputFixture};
        let mut state = CausalState::default();
        let rule = identity();
        let key = RootKey {
            tenant_id: "tenant".into(),
            source_event_id: "original-inbox".into(),
        };
        let root = Root {
            id: "root".into(),
            key: key.clone(),
            source: SourceProvenance {
                source_event_id: "original-inbox".into(),
                source_digest: "source-digest".into(),
                coordinates: coordinates(),
                subject_id: "170003".into(),
                received_at: 100,
            },
            provenance: RootProvenance::VerifiedExternal,
            first_input_id: "input".into(),
            state: RootState::Open,
            version: 1,
            created_at: 100,
            expires_at: 100 + ROOT_LIFETIME_SECONDS,
            compute_debited: EVALUATION_COMPUTE_UPPER_BOUND,
            intents_committed: 0,
            events_committed: 0,
            depth: 1,
            ancestor_root_ids: Vec::new(),
            visited_rules: vec![rule.clone()],
            closed_at: None,
            retain_until: 100 + CONTROL_RETENTION_SECONDS,
        };
        state.root_keys.insert(key.storage_key(), root.id.clone());
        state.roots.insert(root.id.clone(), root);
        let evaluation = Evaluation {
            id: "evaluation".into(),
            key: EvaluationKey {
                tenant_id: "tenant".into(),
                rule_id: rule.rule_id.clone(),
                rule_version: rule.version.clone(),
                input_id: "input".into(),
                mode: EvaluationMode::Execute,
            },
            root_id: "root".into(),
            rule: rule.clone(),
            input: SavedInput {
                id: "input".into(),
                source_event_id: "original-inbox".into(),
                source_digest: "source-digest".into(),
                coordinates: coordinates(),
                subject_id: "170003".into(),
                fixture: InputFixture::MessageGreeting,
                observed_at: 100,
            },
            initiator: AuthoritySnapshot {
                subject_id: "actor".into(),
                session_id: "session".into(),
                audience: "fixture".into(),
                session_epoch: 1,
                identity_epoch: 1,
                session_binding_epoch: None,
                privacy_epoch: 1,
                grant: crate::authority::model::CapabilityGrant {
                    id: "exact-grant".into(),
                    subject_id: "actor".into(),
                    scope: crate::authority::model::Scope::Resource {
                        project_id: "tenant".into(),
                        resource_id: "resource".into(),
                    },
                    actions: [crate::authority::model::Action::ModerationRestrict]
                        .into_iter()
                        .collect(),
                    delegable: false,
                    issuer_subject_id: "actor".into(),
                    parent_grant_id: None,
                    issuer_epoch: 1,
                    subject_epoch: 1,
                    ownership_epoch: 1,
                    version: 1,
                    status: crate::authority::model::Status::Active,
                    expires_at: None,
                },
                coordinates: coordinates(),
            },
            state: EvaluationState::Evaluating,
            reservation_id: Some("reservation".into()),
            commit_id: None,
            kill_epoch: 1,
            created_at: 100,
            retain_until: 100 + CONTROL_RETENTION_SECONDS,
        };
        state
            .evaluation_keys
            .insert(evaluation.key.storage_key(), evaluation.id.clone());
        state.evaluations.insert(evaluation.id.clone(), evaluation);
        let reservation = Reservation {
            id: "reservation".into(),
            evaluation_id: "evaluation".into(),
            root_id: "root".into(),
            state: ReservationState::Reserved,
            compute_upper_bound: EVALUATION_COMPUTE_UPPER_BOUND,
            compute_units: EVALUATION_COMPUTE_UPPER_BOUND,
            compute_debited: EVALUATION_COMPUTE_UPPER_BOUND,
            compute_refunded: 0,
            actual_compute_units: None,
            completion_proven: false,
            intent_units: 0,
            event_units: 0,
            tenant_window_id: "tenant-minute-original".into(),
            resource_window_id: "resource-minute-original".into(),
            lease_owner: "server-lease".into(),
            fence: 1,
            lease_until: 130,
            kill_epoch: 1,
            created_at: 100,
            settled_at: None,
            retain_until: 100 + CONTROL_RETENTION_SECONDS,
        };
        state
            .reservations
            .insert(reservation.id.clone(), reservation);
        let plan = Plan {
            id: "plan".into(),
            tenant_id: "tenant".into(),
            root_id: "root".into(),
            evaluation_id: "evaluation".into(),
            commit_id: "commit".into(),
            rule,
            input_id: "input".into(),
            state: PlanState::Ready,
            kill_epoch: 1,
            item_ids: vec!["item".into()],
            created_at: 100,
            retain_until: 100 + CONTROL_RETENTION_SECONDS,
        };
        // Independent data fixture for serializer: this is not a ledger execution
        // or a claim that the RESERVED evaluation already admitted this plan.
        state.plans.insert(plan.id.clone(), plan);
        let item = PlanItem {
            id: "item".into(),
            plan_id: "plan".into(),
            ordinal: 0,
            action: RuleAction::Restrict {
                duration_seconds: 2592000,
                dimension: RestrictionDimension::SendMessages,
            },
            resource_id: "resource".into(),
            subject_id: "170003".into(),
            intent_fingerprint: "intent".into(),
            state: PlanItemState::Ready,
            outbox: None,
        };
        state.items.insert(item.id.clone(), item);
        state
    }

    #[test]
    fn ft28_root_budget_boundaries() {
        use crate::rule_automation::ledger::root_stop_reason;
        let mut root = causal_fixture().roots.remove("root").unwrap();
        root.depth = ROOT_MAX_DEPTH;
        root.compute_debited = ROOT_MAX_COMPUTE_UNITS - EVALUATION_COMPUTE_UPPER_BOUND;
        let now = root.expires_at - 1;
        assert_eq!(root_stop_reason(&root, 1, now), None);
        assert_eq!(root_stop_reason(&root, 0, now), Some(StopReason::KillSwitch));
        assert_eq!(root_stop_reason(&root, 1, root.expires_at), Some(StopReason::RootExpired));
        root.compute_debited += 1;
        assert_eq!(root_stop_reason(&root, 1, now), Some(StopReason::ComputeCapacity));
        root.compute_debited = u64::MAX;
        assert_eq!(root_stop_reason(&root, 1, now), Some(StopReason::ComputeCapacity));
        root.compute_debited = 0;
        root.depth += 1;
        assert_eq!(root_stop_reason(&root, 1, now), Some(StopReason::Depth));
        root.depth = 0;
        root.intents_committed = ROOT_MAX_INTENTS;
        assert_eq!(root_stop_reason(&root, 1, now), Some(StopReason::IntentCapacity));
        root.intents_committed = 0;
        root.events_committed = ROOT_MAX_EVENTS;
        assert_eq!(root_stop_reason(&root, 1, now), Some(StopReason::EventCapacity));
    }

    #[test]
    fn ft28_atomic_plan_links_or_nothing() {
        use crate::rule_automation::ledger::attach_outbox;
        let mut state = causal_fixture();
        let mut second = state.items["item"].clone();
        second.id = "second".into();
        second.ordinal = 1;
        state.plans.get_mut("plan").unwrap().item_ids.push(second.id.clone());
        state.items.insert(second.id.clone(), second);
        let commit = Commit {
            id: "commit".into(), evaluation_id: "evaluation".into(), root_id: "root".into(),
            reservation_id: Some("reservation".into()), status: CommitStatus::Match, reason: None,
            actual_units: Some(1), compute_debited: 1, committed_intents: 2, committed_events: 1,
            plan_id: Some("plan".into()), generated_event_ids: vec!["event".into()],
            committed_at: 100, retain_until: 100 + CONTROL_RETENTION_SECONDS,
        };
        state.commits.insert(commit.id.clone(), commit.clone());
        let links = [1, 2].map(|i| OutboxLink {
            action_id: format!("action-{i}"), operation_id: format!("op-{i}"),
            effect_id: format!("effect-{i}"), normalized_digest: format!("digest-{i}"),
        });
        let before = state.clone();
        assert!(attach_outbox(&mut state, &commit, &links[..1]).is_err());
        let mut duplicate = links.clone();
        duplicate[1].operation_id = links[0].operation_id.clone();
        assert!(attach_outbox(&mut state, &commit, &duplicate).is_err());
        assert_eq!(state, before);
        state.items.get_mut("second").unwrap().ordinal = 0;
        let invalid = state.clone();
        assert!(attach_outbox(&mut state, &commit, &links).is_err());
        assert_eq!(state, invalid);
        state = before;
        attach_outbox(&mut state, &commit, &links).unwrap();
        for (id, link) in state.plans["plan"].item_ids.iter().zip(&links) {
            assert_eq!(state.items[id].state, PlanItemState::Admitted);
            assert_eq!(state.items[id].outbox.as_ref(), Some(link));
        }
        let admitted = state.clone();
        assert!(attach_outbox(&mut state, &commit, &links).is_err());
        assert_eq!(state, admitted);
    }

    #[test]
    fn nested_causal_reload_preserves_exact_version_action_and_phase_truth() {
        let state = causal_fixture();
        let bytes = serde_json::to_vec(&state).unwrap();
        let restored: CausalState = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(state, restored);
        assert_eq!(
            restored.evaluations["evaluation"].rule.version.canonical(),
            "1e1000"
        );
        assert_eq!(
            restored.reservations["reservation"].actual_compute_units,
            None
        );
        assert_eq!(restored.reservations["reservation"].compute_refunded, 0);
        assert_eq!(restored.reservations["reservation"].intent_units, 0);
        assert_eq!(restored.reservations["reservation"].event_units, 0);
        let zero = Commit {
            id: "zero".into(),
            evaluation_id: "rejected".into(),
            root_id: "root".into(),
            reservation_id: None,
            status: CommitStatus::Stopped,
            reason: Some(StopReason::ComputeCapacity),
            actual_units: Some(0),
            compute_debited: 0,
            committed_intents: 0,
            committed_events: 0,
            plan_id: None,
            generated_event_ids: Vec::new(),
            committed_at: 100,
            retain_until: 100 + CONTROL_RETENTION_SECONDS,
        };
        let mut ambiguous = zero.clone();
        ambiguous.id = "uncertain".into();
        ambiguous.reservation_id = Some("reservation".into());
        ambiguous.actual_units = None;
        ambiguous.compute_debited = EVALUATION_COMPUTE_UPPER_BOUND;
        ambiguous.reason = Some(StopReason::AmbiguousComputation);
        let bytes = serde_json::to_vec(&[zero.clone(), ambiguous.clone()]).unwrap();
        let restored: Vec<Commit> = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(restored, vec![zero, ambiguous]);
    }
    #[test]
    fn canonical_indices_frame_opaque_ids_exact_versions_and_window_dimensions() {
        let a = RootKey {
            tenant_id: "a:b".into(),
            source_event_id: "c".into(),
        };
        let b = RootKey {
            tenant_id: "a".into(),
            source_event_id: "b:c".into(),
        };
        assert_ne!(a.storage_key(), b.storage_key());
        let a:EvaluationKey=serde_json::from_str(r#"{"tenant_id":"t","rule_id":"r","rule_version":100,"input_id":"input","mode":"EXECUTE"}"#).unwrap();
        let b:EvaluationKey=serde_json::from_str(r#"{"tenant_id":"t","rule_id":"r","rule_version":1.0e2,"input_id":"input","mode":"EXECUTE"}"#).unwrap();
        assert_eq!(a.storage_key(), b.storage_key());
        let tenant = WindowKey {
            tenant_id: "t".into(),
            kind: AutomationWindowKind::Tenant,
            scope_id: "t".into(),
            minute_start: 60,
        };
        let mut resource = tenant.clone();
        resource.kind = AutomationWindowKind::Resource;
        assert_ne!(tenant.storage_key(), resource.storage_key());
        let mut later = tenant.clone();
        later.minute_start = 120;
        assert_ne!(tenant.storage_key(), later.storage_key());
        assert!(serde_json::from_str::<AutomationWindowKind>("\"GLOBAL_OWNER\"").is_err());
        assert_eq!(
            serde_json::from_str::<CausalState>("{}").unwrap(),
            CausalState::default()
        );
    }
}

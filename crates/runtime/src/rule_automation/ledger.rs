//! DEV19 S2 local causal ledger under the existing GLOBAL aggregate/UOW.
//! No evaluator, SQL, Outbox writer, authority constructor or caller budget flag.
//! S1 owns canonical state/data. S3 resolves actual saved Inbox/input/rule/current
//! authority+kill and orchestrates all candidate mutations plus audit/receipt.
//!
//! EARLY E1 seam: reserve(state,verified original source, exact evaluation tuple,
//! current server kill epoch, DBclock/UOW) -> admitted handle / original active
//! handle / original terminal receipt. Root is unique on (tenant,ORIGINAL Inbox
//! event), never input fixture/new rule/version. Reserve10000 compute BEFORE eval;
//! no action/event hold. Lease30s capped by fixed source-root24h expiry.
//! EARLY E2 seam: settle(state,handle,NON-SERIALIZABLE measured evaluator outcome,
//! current server kill epoch,DBclock/UOW) -> terminal receipt/whole plan admission.
//! S3 stages this AND ALL actual Outbox items in one candidate and commits once.
//! Proven measurement may refund compute only; STOPPED/NO_MATCH/quota refusal
//! produce zero plan/items/action/event allocations. Unknown expired computation
//! burns the entire original hold, STOPPED, no same-key automatic reevaluation.
//! Keep original RESOURCE/TENANT fixed UTC minute references during settlement.
//! S3 bridge must mint a closed measured-completion type only after actual DEV18
//! evaluator + Budget::finish; a request `actual_units` or completed bool is not
//! proof. Both phases recheck current root/fence/lease/kill and genuine context.
use serde::{Deserialize, Serialize};

/// Data locator only; current server records/versions/lease always decide.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReservationHandle {
    pub(crate) root_id: String,
    pub(crate) evaluation_id: String,
    pub(crate) reservation_id: String,
    pub(crate) fence: u64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LedgerError {
    Denied,
    Conflict,
    InvalidInput,
    EntropyUnavailable,
}
impl std::fmt::Display for LedgerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "CAUSAL_LEDGER:{self:?}")
    }
}
impl std::error::Error for LedgerError {}
type Result<T> = std::result::Result<T, LedgerError>;
fn fresh_id(kind: &str) -> Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes).map_err(|_| LedgerError::EntropyUnavailable)?;
    Ok(format!(
        "dev19.{kind}.{}",
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ))
}

use crate::{
    identity::store::{IdentityUnitOfWork, UowBinding},
    postgres::unit_of_work::CommitReceipt,
};
/// Created ONLY for a newly persisted E1 reservation, not active/terminal replay.
/// S3/S4 commits E1, then release requires the matching actual kernel receipt.
pub(crate) struct PendingReservation {
    handle: ReservationHandle,
    binding: UowBinding,
}
impl PendingReservation {
    pub(crate) fn handle(&self) -> &ReservationHandle {
        &self.handle
    }
    pub(crate) fn release(self, commit: &CommitReceipt) -> Result<CommittedReservation> {
        if !self.binding.matches_commit(commit) {
            return Err(LedgerError::Denied);
        }
        Ok(CommittedReservation {
            handle: self.handle,
        })
    }
}
/// Noncloneable/nonserde one-use execution admission. S3 bridge consumes this
/// BY VALUE when it actually computes and mints its MeasuredEvaluation. Duplicate
/// E1 gives no new admission. Crash/loss expires conservatively, never reevaluates.
pub(crate) struct CommittedReservation {
    handle: ReservationHandle,
}
impl CommittedReservation {
    pub(crate) fn handle(&self) -> &ReservationHandle {
        &self.handle
    }
}
// S3 bridge precise proposed seam: compute(work:CommittedReservation,... actual
// ValidatedRule/TrustedInput/current context...) -> MeasuredEvaluation (no Clone/
// serde/request constructor), retaining work.handle(), proven Budget::finish
// stats and complete allowlisted actions. E2 consumes this closed outcome.
// STOPPED without proven completion must keep the entire10000 liability.

use super::{
    kill::{self, KillState},
    model::*,
};
use crate::{
    event_inbox::{ingress, model::InboxRecord},
    identity::store::DbUtc,
    mfa::shared::VerifiedActor,
    rules::{
        shared::{SavedInput, TrustedInput},
        syntax::ValidatedRule,
    },
};
use sha2::{Digest, Sha256};
/// Active/terminal dedup deliberately returns NO new computation admission.
pub(crate) enum ReserveOutcome {
    Admitted(PendingReservation),
    Active(ReservationHandle),
    Terminal(Commit),
}
fn encoded<T: Serialize>(value: &T) -> Result<String> {
    serde_json::to_string(value).map_err(|_| LedgerError::InvalidInput)
}
fn next(value: u64) -> Result<u64> {
    value.checked_add(1).ok_or(LedgerError::Conflict)
}
fn current(actor: &VerifiedActor, uow: &IdentityUnitOfWork, clock: &DbUtc) -> Result<()> {
    if !actor.matches_uow(uow)
        || !uow.matches_binding(clock.binding())
        || actor.ensure_current(clock.value()).is_err()
    {
        return Err(LedgerError::Denied);
    }
    Ok(())
}
fn handle(reservation: &Reservation) -> ReservationHandle {
    ReservationHandle {
        root_id: reservation.root_id.clone(),
        evaluation_id: reservation.evaluation_id.clone(),
        reservation_id: reservation.id.clone(),
        fence: reservation.fence,
    }
}
fn source_data(
    original: &InboxRecord,
    input: &SavedInput,
    trusted: &TrustedInput,
    rule: &ValidatedRule,
    actor: &VerifiedActor,
    now: i64,
) -> Result<SourceProvenance> {
    if original.quarantined
        || original.event_id != input.source_event_id
        || original.coordinates != input.coordinates
        || input.id != trusted.event_id()
        || input.subject_id != trusted.subject_id()
        || input.coordinates.project_id != trusted.tenant_id()
        || input.coordinates.resource_id != trusted.resource_id()
        || rule.spec().tenant_id != trusted.tenant_id()
        || rule.spec().resource_id != trusted.resource_id()
        || actor.tenant_id() != Some(trusted.tenant_id())
        || original.received_at > now
        || ingress::normalized_digest(&original.update).map_err(|_| LedgerError::InvalidInput)?
            != original.normalized_digest
    {
        return Err(LedgerError::Denied);
    }
    Ok(SourceProvenance {
        source_event_id: original.event_id.clone(),
        source_digest: original.normalized_digest.clone(),
        coordinates: original.coordinates.clone(),
        subject_id: input.subject_id.clone(),
        received_at: original.received_at,
    })
}
fn rule_identity(rule: &ValidatedRule) -> Result<RuleIdentity> {
    let bytes = serde_json::to_vec(rule.spec()).map_err(|_| LedgerError::InvalidInput)?;
    Ok(RuleIdentity {
        rule_id: rule.spec().rule_id.clone(),
        version: rule.spec().version.clone(),
        normalized_digest: format!("{:x}", Sha256::digest(bytes)),
    })
}
fn ensure_window(
    state: &mut CausalState,
    tenant: &str,
    resource: Option<&str>,
    now: i64,
) -> Result<String> {
    let minute = now
        .div_euclid(60)
        .checked_mul(60)
        .ok_or(LedgerError::InvalidInput)?;
    let key = WindowKey {
        tenant_id: tenant.into(),
        kind: if resource.is_some() {
            AutomationWindowKind::Resource
        } else {
            AutomationWindowKind::Tenant
        },
        scope_id: resource.unwrap_or(tenant).into(),
        minute_start: minute,
    };
    let canonical = encoded(&key)?;
    if let Some(id) = state.window_keys.get(&canonical) {
        let saved = state.windows.get(id).ok_or(LedgerError::Conflict)?;
        if saved.key != key {
            return Err(LedgerError::Conflict);
        }
        return Ok(id.clone());
    }
    let id = fresh_id("window")?;
    let retain_until = minute
        .checked_add(60 + 7 * 86_400)
        .ok_or(LedgerError::InvalidInput)?;
    state.windows.insert(
        id.clone(),
        AutomationWindow {
            id: id.clone(),
            key,
            version: 1,
            compute_debited: 0,
            intents_committed: 0,
            retain_until,
        },
    );
    state.window_keys.insert(canonical, id.clone());
    Ok(id)
}
fn terminal_without_reservation(
    state: &mut CausalState,
    mut evaluation: Evaluation,
    reason: StopReason,
    now: i64,
) -> Result<Commit> {
    let commit = Commit {
        id: fresh_id("commit")?,
        evaluation_id: evaluation.id.clone(),
        root_id: evaluation.root_id.clone(),
        reservation_id: None,
        status: CommitStatus::Stopped,
        reason: Some(reason),
        actual_units: Some(0),
        compute_debited: 0,
        committed_intents: 0,
        committed_events: 0,
        plan_id: None,
        generated_event_ids: Vec::new(),
        committed_at: now,
        retain_until: evaluation.retain_until,
    };
    evaluation.state = EvaluationState::Stopped;
    evaluation.commit_id = Some(commit.id.clone());
    state.commits.insert(commit.id.clone(), commit.clone());
    state.evaluations.insert(evaluation.id.clone(), evaluation);
    Ok(commit)
}
/// E1 actual API. S3 FIRST resolves current real policy/BYOB/input and passes the
/// actual stored original Inbox, SavedInput and closed TrustedInput. No HTTP root
/// or budget fields. Successful return must commit in existing UOW before eval.
#[allow(clippy::too_many_arguments)]
pub(crate) fn reserve(
    state: &mut CausalState,
    original: &InboxRecord,
    input: &SavedInput,
    trusted: &TrustedInput,
    rule: &ValidatedRule,
    kill_state: &KillState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
) -> Result<ReserveOutcome> {
    current(actor, uow, clock)?;
    let now = clock.value().timestamp();
    let source = source_data(original, input, trusted, rule, actor, now)?;
    let rule_id = rule_identity(rule)?;
    let key = EvaluationKey {
        tenant_id: trusted.tenant_id().into(),
        rule_id: rule_id.rule_id.clone(),
        rule_version: rule_id.version.clone(),
        input_id: input.id.clone(),
        mode: EvaluationMode::Execute,
    };
    let canonical = encoded(&key)?;
    if let Some(id) = state.evaluation_keys.get(&canonical) {
        let evaluation = state.evaluations.get(id).ok_or(LedgerError::Conflict)?;
        let root = state
            .roots
            .get(&evaluation.root_id)
            .ok_or(LedgerError::Conflict)?;
        if evaluation.key != key
            || evaluation.rule != rule_id
            || evaluation.input != *input
            || root.source != source
        {
            return Err(LedgerError::Conflict);
        }
        if let Some(id) = &evaluation.commit_id {
            return Ok(ReserveOutcome::Terminal(
                state.commits.get(id).ok_or(LedgerError::Conflict)?.clone(),
            ));
        }
        let reservation = state
            .reservations
            .get(
                evaluation
                    .reservation_id
                    .as_ref()
                    .ok_or(LedgerError::Conflict)?,
            )
            .ok_or(LedgerError::Conflict)?;
        let selected = handle(reservation);
        if now >= reservation.lease_until {
            return Ok(ReserveOutcome::Terminal(stop_unmeasured(
                state,
                &selected,
                StopReason::LeaseExpired,
                actor,
                uow,
                clock,
            )?));
        }
        return Ok(ReserveOutcome::Active(selected));
    }
    let mut candidate = state.clone();
    let root_key = RootKey {
        tenant_id: key.tenant_id.clone(),
        source_event_id: source.source_event_id.clone(),
    };
    let root_canonical = encoded(&root_key)?;
    let root_id = if let Some(id) = candidate.root_keys.get(&root_canonical) {
        let root = candidate.roots.get(id).ok_or(LedgerError::Conflict)?;
        if root.key != root_key || root.source != source {
            return Err(LedgerError::Conflict);
        }
        id.clone()
    } else {
        let id = fresh_id("root")?;
        let expires_at = source
            .received_at
            .checked_add(ROOT_LIFETIME_SECONDS)
            .ok_or(LedgerError::InvalidInput)?;
        let retain_until = expires_at
            .checked_add(CONTROL_RETENTION_SECONDS)
            .ok_or(LedgerError::InvalidInput)?;
        candidate.roots.insert(
            id.clone(),
            Root {
                id: id.clone(),
                key: root_key,
                source: source.clone(),
                provenance: RootProvenance::VerifiedExternal,
                first_input_id: input.id.clone(),
                state: RootState::Open,
                version: 1,
                created_at: source.received_at,
                expires_at,
                compute_debited: 0,
                intents_committed: 0,
                events_committed: 0,
                depth: 0,
                ancestor_root_ids: Vec::new(),
                visited_rules: Vec::new(),
                closed_at: None,
                retain_until,
            },
        );
        candidate.root_keys.insert(root_canonical, id.clone());
        id
    };
    let switch = kill::current(kill_state, trusted.tenant_id(), trusted.resource_id())
        .map_err(|_| LedgerError::Denied)?;
    let root = candidate.roots.get(&root_id).ok_or(LedgerError::Conflict)?;
    let evaluation_id = fresh_id("evaluation")?;
    let mut evaluation = Evaluation {
        id: evaluation_id.clone(),
        key,
        root_id: root_id.clone(),
        rule: rule_id.clone(),
        input: input.clone(),
        state: EvaluationState::Evaluating,
        reservation_id: None,
        commit_id: None,
        kill_epoch: switch.epoch,
        created_at: now,
        retain_until: root.retain_until,
    };
    candidate
        .evaluation_keys
        .insert(canonical, evaluation_id.clone());
    let reason = if !switch.enabled {
        Some(StopReason::KillSwitch)
    } else if now >= root.expires_at {
        Some(StopReason::RootExpired)
    } else if root.depth > ROOT_MAX_DEPTH {
        Some(StopReason::Depth)
    } else if root.state != RootState::Open
        || root
            .compute_debited
            .checked_add(EVALUATION_COMPUTE_UPPER_BOUND)
            .is_none_or(|n| n > ROOT_MAX_COMPUTE_UNITS)
    {
        Some(StopReason::ComputeCapacity)
    } else {
        None
    };
    if let Some(reason) = reason {
        if reason == StopReason::RootExpired {
            let root = candidate
                .roots
                .get_mut(&root_id)
                .ok_or(LedgerError::Conflict)?;
            root.state = RootState::Closed;
            root.closed_at = Some(now);
            root.version = next(root.version)?;
        }
        let commit = terminal_without_reservation(&mut candidate, evaluation, reason, now)?;
        *state = candidate;
        return Ok(ReserveOutcome::Terminal(commit));
    }
    let tenant_window = ensure_window(&mut candidate, trusted.tenant_id(), None, now)?;
    let resource_window = ensure_window(
        &mut candidate,
        trusted.tenant_id(),
        Some(trusted.resource_id()),
        now,
    )?;
    let tenant = &candidate.windows[&tenant_window];
    let resource = &candidate.windows[&resource_window];
    let reason = if tenant
        .compute_debited
        .checked_add(EVALUATION_COMPUTE_UPPER_BOUND)
        .is_none_or(|n| n > TENANT_MINUTE_MAX_COMPUTE_UNITS)
    {
        Some(StopReason::TenantCapacity)
    } else if resource
        .compute_debited
        .checked_add(EVALUATION_COMPUTE_UPPER_BOUND)
        .is_none_or(|n| n > RESOURCE_MINUTE_MAX_COMPUTE_UNITS)
    {
        Some(StopReason::ResourceCapacity)
    } else {
        None
    };
    if let Some(reason) = reason {
        let commit = terminal_without_reservation(&mut candidate, evaluation, reason, now)?;
        *state = candidate;
        return Ok(ReserveOutcome::Terminal(commit));
    }
    let root = candidate
        .roots
        .get_mut(&root_id)
        .ok_or(LedgerError::Conflict)?;
    root.compute_debited += EVALUATION_COMPUTE_UPPER_BOUND;
    root.version = next(root.version)?;
    if !root.visited_rules.contains(&rule_id) {
        root.visited_rules.push(rule_id);
    }
    let lease_until = now
        .checked_add(RESERVATION_LEASE_SECONDS)
        .ok_or(LedgerError::InvalidInput)?
        .min(root.expires_at);
    let reservation = Reservation {
        id: fresh_id("reservation")?,
        evaluation_id: evaluation_id.clone(),
        root_id,
        state: ReservationState::Reserved,
        compute_upper_bound: EVALUATION_COMPUTE_UPPER_BOUND,
        compute_units: EVALUATION_COMPUTE_UPPER_BOUND,
        compute_debited: EVALUATION_COMPUTE_UPPER_BOUND,
        compute_refunded: 0,
        actual_compute_units: None,
        completion_proven: false,
        intent_units: 0,
        event_units: 0,
        tenant_window_id: tenant_window.clone(),
        resource_window_id: resource_window.clone(),
        lease_owner: actor.session_id().into(),
        fence: 1,
        lease_until,
        kill_epoch: switch.epoch,
        created_at: now,
        settled_at: None,
        retain_until: root.retain_until,
    };
    for id in [&tenant_window, &resource_window] {
        let window = candidate.windows.get_mut(id).ok_or(LedgerError::Conflict)?;
        window.compute_debited += EVALUATION_COMPUTE_UPPER_BOUND;
        window.version = next(window.version)?;
    }
    evaluation.reservation_id = Some(reservation.id.clone());
    let selected = handle(&reservation);
    candidate
        .reservations
        .insert(reservation.id.clone(), reservation);
    candidate.evaluations.insert(evaluation_id, evaluation);
    *state = candidate;
    Ok(ReserveOutcome::Admitted(PendingReservation {
        handle: selected,
        binding: uow.binding(),
    }))
}

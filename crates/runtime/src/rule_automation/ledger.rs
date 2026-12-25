//! ACTUAL shared API for S3:
//! reserve(&mut CausalState,&VerifiedEvaluationSource,uow,clock)->ReserveOutcome;
//! settle(&mut CausalState,&MeasuredEvaluation,&KillState,forced_stop,uow,clock)
//! -> Commit; stop_unmeasured(state,handle,reason,uow,clock)->Commit;
//! attach_outbox(state,&Commit,&[OutboxLink])->(). All operate on S3's candidate.
//! E1 Admitted owns PendingReservation; Active/Terminal own NO new compute work.
//! Only after E1 commit may S4 release/cache/take CommittedReservation for bridge.
//! E2 MATCH is STAGED until S3 creates ALL Outbox items and attaches all links in
//! the SAME global UOW. On item failure discard the staged candidate and settle
//! original E1 state with the same measured proof plus a STOP reason, zero plan.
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
use crate::identity::store::DbUtc;
use sha2::{Digest, Sha256};
/// Active/terminal dedup deliberately returns NO new computation admission.
pub(crate) enum ReserveOutcome {
    Admitted(PendingReservation),
    Active(ReservationHandle),
    /// Already durable. Unlike a fresh Terminal, this needs no write.
    Replay(Commit),
    Terminal(Commit),
}
fn encoded<T: Serialize>(value: &T) -> Result<String> {
    serde_json::to_string(value).map_err(|_| LedgerError::InvalidInput)
}
fn next(value: u64) -> Result<u64> {
    value.checked_add(1).ok_or(LedgerError::Conflict)
}
fn handle(reservation: &Reservation) -> ReservationHandle {
    ReservationHandle {
        root_id: reservation.root_id.clone(),
        evaluation_id: reservation.evaluation_id.clone(),
        reservation_id: reservation.id.clone(),
        fence: reservation.fence,
    }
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
    let canonical = key.storage_key();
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
// F-28.04: E1 checks the whole upper hold against the original causal root.
pub(super) fn root_stop_reason(root: &Root, kill_epoch: u64, now: i64) -> Option<StopReason> {
    if kill_epoch == 0 {
        Some(StopReason::KillSwitch)
    } else if now >= root.expires_at {
        Some(StopReason::RootExpired)
    } else if root.depth > ROOT_MAX_DEPTH {
        Some(StopReason::Depth)
    } else if root.intents_committed >= ROOT_MAX_INTENTS {
        Some(StopReason::IntentCapacity)
    } else if root.events_committed >= ROOT_MAX_EVENTS {
        Some(StopReason::EventCapacity)
    } else if root.state != RootState::Open
        || root
            .compute_debited
            .checked_add(EVALUATION_COMPUTE_UPPER_BOUND)
            .is_none_or(|n| n > ROOT_MAX_COMPUTE_UNITS)
    {
        Some(StopReason::ComputeCapacity)
    } else {
        None
    }
}

/// E1 consumes actual S3 closed current-UOW source. Its getters retain exact
/// original Inbox, input, rule, initiating grant/session and current kill epoch.
/// No HTTP root/budget fields; actual existing UOW commits BEFORE computation.
pub(crate) fn reserve(
    state: &mut CausalState,
    verified: &super::bridge::VerifiedEvaluationSource,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
) -> Result<ReserveOutcome> {
    verified
        .ensure_for(uow, clock)
        .map_err(|_| LedgerError::Denied)?;
    let now = clock.value().timestamp();
    let source = verified.source().clone();
    let rule_id = verified.rule().clone();
    let input = verified.input();
    let tenant = &source.coordinates.project_id;
    let resource_id = &source.coordinates.resource_id;
    if input.source_event_id != source.source_event_id
        || input.source_digest != source.source_digest
        || input.coordinates != source.coordinates
        || input.subject_id != source.subject_id
        || source.received_at > now
        || verified.authority().coordinates != source.coordinates
    {
        return Err(LedgerError::Denied);
    }
    let key = EvaluationKey {
        tenant_id: tenant.as_str().into(),
        rule_id: rule_id.rule_id.clone(),
        rule_version: rule_id.version.clone(),
        input_id: input.id.clone(),
        mode: EvaluationMode::Execute,
    };
    let canonical = key.storage_key();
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
            return Ok(ReserveOutcome::Replay(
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
    let root_canonical = root_key.storage_key();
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
    let kill_epoch = verified.kill_epoch();
    let root = candidate.roots.get(&root_id).ok_or(LedgerError::Conflict)?;
    let evaluation_id = fresh_id("evaluation")?;
    let mut evaluation = Evaluation {
        id: evaluation_id.clone(),
        key,
        root_id: root_id.clone(),
        rule: rule_id.clone(),
        input: input.clone(),
        initiator: verified.authority().clone(),
        state: EvaluationState::Evaluating,
        reservation_id: None,
        commit_id: None,
        kill_epoch,
        created_at: now,
        retain_until: root.retain_until,
    };
    candidate
        .evaluation_keys
        .insert(canonical, evaluation_id.clone());
    let reason = root_stop_reason(root, kill_epoch, now);
    if let Some(reason) = reason {
        if reason == StopReason::RootExpired {
            let root = candidate
                .roots
                .get_mut(&root_id)
                .ok_or(LedgerError::Conflict)?;
            root.state = RootState::Closed;
            if root.closed_at.is_none() {
                root.closed_at = Some(now);
            }
            root.retain_until = root.retain_until.max(
                now.checked_add(CONTROL_RETENTION_SECONDS)
                    .ok_or(LedgerError::InvalidInput)?,
            );
            evaluation.retain_until = root.retain_until;
            root.version = next(root.version)?;
        }
        let commit = terminal_without_reservation(&mut candidate, evaluation, reason, now)?;
        *state = candidate;
        return Ok(ReserveOutcome::Terminal(commit));
    }
    let tenant_window = ensure_window(&mut candidate, tenant.as_str(), None, now)?;
    let resource_window = ensure_window(
        &mut candidate,
        tenant.as_str(),
        Some(resource_id.as_str()),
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
        lease_owner: verified.lease_owner().into(),
        fence: 1,
        lease_until,
        kill_epoch,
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

fn checked_records(
    state: &CausalState,
    selected: &ReservationHandle,
) -> Result<(Evaluation, Reservation, Root)> {
    let evaluation = state
        .evaluations
        .get(&selected.evaluation_id)
        .ok_or(LedgerError::Denied)?;
    let reservation = state
        .reservations
        .get(&selected.reservation_id)
        .ok_or(LedgerError::Conflict)?;
    let root = state
        .roots
        .get(&selected.root_id)
        .ok_or(LedgerError::Conflict)?;
    if evaluation.root_id != root.id
        || evaluation.reservation_id.as_deref() != Some(&reservation.id)
        || reservation.evaluation_id != evaluation.id
        || reservation.root_id != root.id
        || reservation.fence != selected.fence
        || selected.fence == 0
        || reservation.compute_upper_bound != EVALUATION_COMPUTE_UPPER_BOUND
    {
        return Err(LedgerError::Conflict);
    }
    Ok((evaluation.clone(), reservation.clone(), root.clone()))
}
fn terminal_replay(
    state: &CausalState,
    evaluation: &Evaluation,
    reservation: &Reservation,
) -> Result<Option<Commit>> {
    if let Some(id) = &evaluation.commit_id {
        let commit = state.commits.get(id).ok_or(LedgerError::Conflict)?;
        if commit.evaluation_id != evaluation.id
            || commit.root_id != evaluation.root_id
            || commit.reservation_id.as_deref() != Some(&reservation.id)
            || reservation.state == ReservationState::Reserved
        {
            return Err(LedgerError::Conflict);
        }
        return Ok(Some(commit.clone()));
    }
    if reservation.state != ReservationState::Reserved
        || evaluation.state != EvaluationState::Evaluating
    {
        return Err(LedgerError::Conflict);
    }
    Ok(None)
}
fn clock_for(uow: &IdentityUnitOfWork, clock: &DbUtc) -> Result<i64> {
    if !uow.matches_binding(clock.binding()) {
        return Err(LedgerError::Denied);
    }
    Ok(clock.value().timestamp())
}
fn close_if_exhausted(root: &mut Root, now: i64) -> Result<()> {
    if now >= root.expires_at
        || root.compute_debited >= ROOT_MAX_COMPUTE_UNITS
        || root.intents_committed >= ROOT_MAX_INTENTS
        || root.events_committed >= ROOT_MAX_EVENTS
    {
        root.state = RootState::Closed;
        if root.closed_at.is_none() {
            root.closed_at = Some(now)
        }
        root.retain_until = root.retain_until.max(
            now.checked_add(CONTROL_RETENTION_SECONDS)
                .ok_or(LedgerError::InvalidInput)?,
        );
    }
    Ok(())
}
/// R1 / failed-before-proven-completion terminalization. Holds remain charged in
/// ROOT and ORIGINAL windows. No partial plan/action/event is released or made.
/// Expired duplicate calls this, then returns the SAME permanent STOPPED receipt.
pub(crate) fn stop_unmeasured(
    state: &mut CausalState,
    selected: &ReservationHandle,
    reason: StopReason,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
) -> Result<Commit> {
    let now = clock_for(uow, clock)?;
    let (mut evaluation, mut reservation, mut root) = checked_records(state, selected)?;
    if let Some(commit) = terminal_replay(state, &evaluation, &reservation)? {
        return Ok(commit);
    }
    if reason == StopReason::LeaseExpired && now < reservation.lease_until {
        return Err(LedgerError::Conflict);
    }
    if reservation.completion_proven
        || reservation.compute_refunded != 0
        || reservation.compute_debited != reservation.compute_upper_bound
        || reservation.intent_units != 0
        || reservation.event_units != 0
    {
        return Err(LedgerError::Conflict);
    }
    root.version = next(root.version)?;
    close_if_exhausted(&mut root, now)?;
    let commit = Commit {
        id: fresh_id("commit")?,
        evaluation_id: evaluation.id.clone(),
        root_id: root.id.clone(),
        reservation_id: Some(reservation.id.clone()),
        status: CommitStatus::Stopped,
        reason: Some(reason),
        actual_units: None,
        compute_debited: reservation.compute_upper_bound,
        committed_intents: 0,
        committed_events: 0,
        plan_id: None,
        generated_event_ids: Vec::new(),
        committed_at: now,
        retain_until: root.retain_until,
    };
    reservation.state = ReservationState::Committed;
    reservation.settled_at = Some(now);
    reservation.retain_until = root.retain_until;
    evaluation.state = EvaluationState::Stopped;
    evaluation.commit_id = Some(commit.id.clone());
    evaluation.retain_until = root.retain_until;
    let mut candidate = state.clone();
    candidate.roots.insert(root.id.clone(), root);
    candidate
        .reservations
        .insert(reservation.id.clone(), reservation);
    candidate
        .evaluations
        .insert(evaluation.id.clone(), evaluation);
    candidate.commits.insert(commit.id.clone(), commit.clone());
    *state = candidate;
    Ok(commit)
}
fn original_windows(
    state: &CausalState,
    evaluation: &Evaluation,
    reservation: &Reservation,
) -> Result<(AutomationWindow, AutomationWindow)> {
    let tenant = state
        .windows
        .get(&reservation.tenant_window_id)
        .ok_or(LedgerError::Conflict)?;
    let resource = state
        .windows
        .get(&reservation.resource_window_id)
        .ok_or(LedgerError::Conflict)?;
    let expected_minute = reservation.created_at.div_euclid(60) * 60;
    if tenant.key.kind != AutomationWindowKind::Tenant
        || resource.key.kind != AutomationWindowKind::Resource
        || tenant.key.tenant_id != evaluation.key.tenant_id
        || resource.key.tenant_id != evaluation.key.tenant_id
        || tenant.key.scope_id != evaluation.key.tenant_id
        || resource.key.scope_id != evaluation.input.coordinates.resource_id
        || tenant.key.minute_start != expected_minute
        || resource.key.minute_start != expected_minute
    {
        return Err(LedgerError::Conflict);
    }
    Ok((tenant.clone(), resource.clone()))
}
/// E2 stages ledger on S3's candidate only. S3 must stage ALL real Outbox items,
/// attach their exact links, then commit both aggregates once. On any Outbox
/// failure, DISCARD that candidate and call settle on the original E1 state with
/// the SAME measured seal and forced_stop=Authorization/InvalidPlan: compute is
/// retained/refunded truthfully, but zero plan/actions/events/effects survives.
pub(crate) fn settle(
    state: &mut CausalState,
    measured: &super::bridge::MeasuredEvaluation,
    kill_state: &KillState,
    forced_stop: Option<StopReason>,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
) -> Result<Commit> {
    let now = clock_for(uow, clock)?;
    let selected = measured.handle();
    let (mut evaluation, mut reservation, mut root) = checked_records(state, selected)?;
    if let Some(commit) = terminal_replay(state, &evaluation, &reservation)? {
        return Ok(commit);
    }
    if now >= reservation.lease_until {
        return stop_unmeasured(state, selected, StopReason::LeaseExpired, uow, clock);
    }
    let Some(actual) = measured.actual_units() else {
        return stop_unmeasured(
            state,
            selected,
            forced_stop
                .or(measured.stop_reason())
                .unwrap_or(StopReason::AmbiguousComputation),
            uow,
            clock,
        );
    };
    if !measured.completion_proven()
        || actual > reservation.compute_upper_bound
        || reservation.compute_refunded != 0
        || reservation.completion_proven
    {
        return Err(LedgerError::InvalidInput);
    }
    let (mut tenant, mut resource) = original_windows(state, &evaluation, &reservation)?;
    let refund = reservation.compute_upper_bound - actual;
    root.compute_debited = root
        .compute_debited
        .checked_sub(refund)
        .ok_or(LedgerError::Conflict)?;
    tenant.compute_debited = tenant
        .compute_debited
        .checked_sub(refund)
        .ok_or(LedgerError::Conflict)?;
    resource.compute_debited = resource
        .compute_debited
        .checked_sub(refund)
        .ok_or(LedgerError::Conflict)?;
    reservation.compute_debited = actual;
    reservation.compute_refunded = refund;
    reservation.actual_compute_units = Some(actual);
    reservation.completion_proven = true;
    let actions = measured.actions();
    let intents = u64::try_from(actions.len()).map_err(|_| LedgerError::InvalidInput)?;
    let events = measured.generated_event_units();
    let mut reason = forced_stop.or(measured.stop_reason());
    if kill::ensure_rule(
        kill_state,
        &evaluation.key.tenant_id,
        &evaluation.input.coordinates.resource_id,
        reservation.kill_epoch,
        &evaluation.rule.rule_id, &evaluation.rule.version.canonical(),
    )
    .is_err()
    {
        reason = Some(StopReason::KillSwitch)
    }
    if now >= root.expires_at {
        reason = Some(StopReason::RootExpired)
    } else if root.depth > ROOT_MAX_DEPTH {
        reason = Some(StopReason::Depth)
    } else if root.state != RootState::Open && reason.is_none() {
        reason = Some(if root.intents_committed >= ROOT_MAX_INTENTS {
            StopReason::IntentCapacity
        } else if root.events_committed >= ROOT_MAX_EVENTS {
            StopReason::EventCapacity
        } else {
            StopReason::ComputeCapacity
        })
    }
    if measured.matched() && reason.is_none() {
        use crate::rules::model::{RestrictionDimension, RuleAction};
        let invalid=actions.is_empty()||actions.len()>16||events!=1||actions.iter().any(|a|matches!(a,RuleAction::Restrict{duration_seconds,dimension}if *duration_seconds==0||*duration_seconds>2_592_000||*dimension!=RestrictionDimension::SendMessages));
        reason = if invalid {
            Some(StopReason::InvalidPlan)
        } else if root
            .intents_committed
            .checked_add(intents)
            .is_none_or(|n| n > ROOT_MAX_INTENTS)
        {
            Some(StopReason::IntentCapacity)
        } else if root
            .events_committed
            .checked_add(events)
            .is_none_or(|n| n > ROOT_MAX_EVENTS)
        {
            Some(StopReason::EventCapacity)
        } else if resource
            .intents_committed
            .checked_add(intents)
            .is_none_or(|n| n > RESOURCE_MINUTE_MAX_INTENTS)
        {
            Some(StopReason::ResourceCapacity)
        } else if tenant
            .intents_committed
            .checked_add(intents)
            .is_none_or(|n| n > TENANT_MINUTE_MAX_INTENTS)
        {
            Some(StopReason::TenantCapacity)
        } else {
            None
        };
    }
    let status = if reason.is_some() {
        CommitStatus::Stopped
    } else if measured.matched() {
        CommitStatus::Match
    } else {
        CommitStatus::NoMatch
    };
    let mut candidate = state.clone();
    let commit_id = fresh_id("commit")?;
    let mut generated_event_ids = Vec::new();
    let mut plan_id = None;
    if status == CommitStatus::Match {
        let id = fresh_id("plan")?;
        let mut item_ids = Vec::new();
        for (index, action) in actions.iter().enumerate() {
            let item_id = fresh_id("item")?;
            let fingerprint = encoded(&(
                &root.id,
                &evaluation.id,
                &id,
                &item_id,
                &evaluation.rule,
                &evaluation.input.id,
                action,
                &evaluation.input.coordinates.resource_id,
                &evaluation.input.subject_id,
                reservation.kill_epoch,
            ))?;
            let item = PlanItem {
                id: item_id.clone(),
                plan_id: id.clone(),
                ordinal: u16::try_from(index).map_err(|_| LedgerError::InvalidInput)?,
                action: action.clone(),
                resource_id: evaluation.input.coordinates.resource_id.clone(),
                subject_id: evaluation.input.subject_id.clone(),
                intent_fingerprint: format!("{:x}", Sha256::digest(fingerprint.as_bytes())),
                state: PlanItemState::Ready,
                outbox: None,
            };
            if candidate.items.insert(item_id.clone(), item).is_some() {
                return Err(LedgerError::Conflict);
            }
            item_ids.push(item_id);
        }
        let plan = Plan {
            id: id.clone(),
            tenant_id: evaluation.key.tenant_id.clone(),
            root_id: root.id.clone(),
            evaluation_id: evaluation.id.clone(),
            commit_id: commit_id.clone(),
            rule: evaluation.rule.clone(),
            input_id: evaluation.input.id.clone(),
            state: PlanState::Ready,
            kill_epoch: reservation.kill_epoch,
            item_ids,
            created_at: now,
            retain_until: root.retain_until,
        };
        if candidate.plans.insert(id.clone(), plan).is_some() {
            return Err(LedgerError::Conflict);
        }
        plan_id = Some(id);
        // The implemented route generates one DISTINCT EvaluationCompleted event;
        // Outbox effect count is NOT used as a substitute event-budget dimension.
        let event_id = fresh_id("event")?;
        if candidate
            .generated_events
            .insert(
                event_id.clone(),
                GeneratedEventAllocation {
                    event_id: event_id.clone(),
                    root_id: root.id.clone(),
                    producer_commit_id: commit_id.clone(),
                    event_index: 0,
                    created_at: now,
                },
            )
            .is_some()
        {
            return Err(LedgerError::Conflict);
        }
        generated_event_ids.push(event_id);
        root.intents_committed += intents;
        root.events_committed += events;
        tenant.intents_committed += intents;
        resource.intents_committed += intents;
        reservation.intent_units = intents;
        reservation.event_units = events;
    }
    root.version = next(root.version)?;
    close_if_exhausted(&mut root, now)?;
    tenant.version = next(tenant.version)?;
    resource.version = next(resource.version)?;
    let commit = Commit {
        id: commit_id,
        evaluation_id: evaluation.id.clone(),
        root_id: root.id.clone(),
        reservation_id: Some(reservation.id.clone()),
        status,
        reason,
        actual_units: Some(actual),
        compute_debited: actual,
        committed_intents: reservation.intent_units,
        committed_events: reservation.event_units,
        plan_id,
        generated_event_ids,
        committed_at: now,
        retain_until: root.retain_until,
    };
    reservation.state = ReservationState::Committed;
    reservation.settled_at = Some(now);
    reservation.retain_until = root.retain_until;
    evaluation.state = if status == CommitStatus::Match {
        EvaluationState::Planned
    } else {
        EvaluationState::Stopped
    };
    evaluation.commit_id = Some(commit.id.clone());
    evaluation.retain_until = root.retain_until;
    candidate.roots.insert(root.id.clone(), root);
    candidate.windows.insert(tenant.id.clone(), tenant);
    candidate.windows.insert(resource.id.clone(), resource);
    candidate
        .reservations
        .insert(reservation.id.clone(), reservation);
    candidate
        .evaluations
        .insert(evaluation.id.clone(), evaluation);
    candidate.commits.insert(commit.id.clone(), commit.clone());
    *state = candidate;
    Ok(commit)
}
/// The trusted bridge supplies actual creation results only AFTER all Outbox
/// items succeeded in its candidate. Count mismatch/duplicate links rejects all.
pub(crate) fn attach_outbox(
    state: &mut CausalState,
    commit: &Commit,
    links: &[OutboxLink],
) -> Result<()> {
    let saved = state.commits.get(&commit.id).ok_or(LedgerError::Conflict)?;
    if saved != commit || commit.status != CommitStatus::Match {
        return Err(LedgerError::Conflict);
    }
    let plan = state
        .plans
        .get(commit.plan_id.as_ref().ok_or(LedgerError::Conflict)?)
        .ok_or(LedgerError::Conflict)?;
    if plan.state != PlanState::Ready || plan.commit_id != commit.id
        || plan.root_id != commit.root_id || plan.evaluation_id != commit.evaluation_id
        || commit.plan_id.as_ref() != Some(&plan.id)
        || !(1..=ROOT_MAX_INTENTS).contains(&commit.committed_intents)
        || plan.item_ids.len() != links.len() || links.len() as u64 != commit.committed_intents
    {
        return Err(LedgerError::Conflict);
    }
    let mut operations = std::collections::BTreeSet::new();
    let mut effects = std::collections::BTreeSet::new();
    let mut actions = std::collections::BTreeSet::new();
    for link in links {
        if link.operation_id.is_empty() || link.effect_id.is_empty() || link.action_id.is_empty()
            || link.normalized_digest.is_empty()
            || !operations.insert(&link.operation_id)
            || !effects.insert(&link.effect_id)
            || !actions.insert(&link.action_id)
        {
            return Err(LedgerError::Conflict);
        }
    }
    let mut candidate = state.clone();
    for (ordinal, (id, link)) in plan.item_ids.iter().zip(links).enumerate() {
        let item = candidate.items.get_mut(id).ok_or(LedgerError::Conflict)?;
        if item.id != *id || usize::from(item.ordinal) != ordinal || item.plan_id != plan.id
            || item.state != PlanItemState::Ready || item.outbox.is_some()
        {
            return Err(LedgerError::Conflict);
        }
        item.outbox = Some(link.clone());
        item.state = PlanItemState::Admitted;
    }
    *state = candidate;
    Ok(())
}

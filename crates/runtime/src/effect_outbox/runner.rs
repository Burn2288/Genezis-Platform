//! Exact API: pick_pending(state,actor,uow,clock,limit); claim(state_mut,op_id,
//! actor,uow,clock)->PreparedView; start_send(state_mut,&AttemptSelector,&permit,
//! actor,uow,clock)->PendingExecution; complete(state_mut,&ExecutionReceipt,
//! actor,uow,clock)->Operation; expire_lease/cancel_unsent preserve possible sends.
//! S4 releases PendingExecution with matching real commit, then invokes executor
//! outside SQL. Its scenario_for_user maps the immutable synthetic target user.
//! Scope limit: original genuine owner Session runs this finite fixture; no
//! autonomous production worker identity or distributed recovery is introduced.
//! DEV17 S2 finite runner in existing GLOBAL aggregate/UOW; no executor in SQL.
//! S1 owns canonical Operation/Effect/Attempt/OutboxState. Needed attempt data:
//! exact operation_id + intent digest, CSPRNG attempt_id, increasing fence,
//! lease_expires_at, PREPARED -> SEND_STARTED -> classified actual completion.
//! Operation keeps current attempt/fence, attempts count, next_retry_at.
//! S3 current-UOW dispatch permit is REQUIRED immediately before SEND_STARTED.
//! S4 commits PREPARED, separately commits SEND_STARTED, invokes its private
//! adapter OUTSIDE SQL, then supplies a nonserializable exact adapter receipt
//! to fenced completion in a new UOW. Caller-selected status is not evidence.
//! UNKNOWN/possible-send lease expiry NEVER permits automatic retry or success;
//! later revocation/disable cannot relabel a possible send as cancelled.
//! Definitive non-application may queue SAME operation/intent with NEW attempt,
//! first retry delay1s, finite cap below. S1/S3/S4 consume this early seam.
#![allow(dead_code)]
use serde::{Deserialize, Serialize};

pub(crate) const LEASE_SECONDS: i64 = 30;
pub(crate) const RETRY_DELAY_SECONDS: i64 = 1;
pub(crate) const MAX_ATTEMPTS: usize = 2;
/// Safe DATA locator only; runner always loads authoritative current records.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AttemptSelector {
    pub(crate) operation_id: String,
    pub(crate) attempt_id: String,
    pub(crate) fence: u64,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct PreparedView {
    pub(crate) attempt: AttemptSelector,
    pub(crate) lease_expires_at: i64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RunnerError {
    Denied,
    Conflict,
    InvalidInput,
    Expired,
    EntropyUnavailable,
}
impl std::fmt::Display for RunnerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "RUNNER:{self:?}")
    }
}
impl std::error::Error for RunnerError {}
type Result<T> = std::result::Result<T, RunnerError>;
fn fresh_attempt_id() -> Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes).map_err(|_| RunnerError::EntropyUnavailable)?;
    Ok(format!(
        "dev17.attempt.{}",
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ))
}

use super::model::{
    Attempt, AttemptResult, AttemptStatus, Effect, Operation, OperationStatus, OutboxState,
};
use crate::{
    identity::store::{DbUtc, IdentityUnitOfWork},
    mfa::shared::VerifiedActor,
};
fn current_actor(actor: &VerifiedActor, uow: &IdentityUnitOfWork, clock: &DbUtc) -> Result<()> {
    if !actor.matches_uow(uow)
        || !uow.matches_binding(clock.binding())
        || actor.ensure_current(clock.value()).is_err()
    {
        return Err(RunnerError::Denied);
    }
    Ok(())
}
fn next(version: u64) -> Result<u64> {
    version.checked_add(1).ok_or(RunnerError::Conflict)
}
fn original_actor(effect: &Effect, actor: &VerifiedActor) -> Result<()> {
    if effect.authority.subject_id != actor.subject_id()
        || effect.authority.session_id != actor.session_id()
        || effect.authority.audience != actor.audience()
    {
        return Err(RunnerError::Denied);
    }
    Ok(())
}
fn operation_effect<'a>(state: &'a OutboxState, id: &str) -> Result<(&'a Operation, &'a Effect)> {
    let op = state.operations.get(id).ok_or(RunnerError::Denied)?;
    let effect = state
        .effects
        .get(&op.effect_id)
        .ok_or(RunnerError::Conflict)?;
    if op.id != id
        || effect.operation_id != op.id
        || effect.id != op.effect_id
        || effect.action_id != op.action_id
    {
        return Err(RunnerError::Conflict);
    }
    Ok((op, effect))
}
/// TG-M08 requires a permitted destination and approved text. A Warn
/// carries only the observed subject and correlation. Neither that UID nor
/// the resource chat authorizes sending a DM or a public warning.
pub(crate) fn warning_blocker(state: &OutboxState, id: &str) -> Result<Option<&'static str>> {
    let (op, effect) = operation_effect(state, id)?;
    if op.status == OperationStatus::Queued && matches!(&effect.intent,
        super::model::EffectIntent::AutomaticRule {
            action: crate::rules::model::RuleAction::Warn, ..
        }) && !effect.warning.as_ref().is_some_and(|w| w.valid(effect, w.admitted))
    {
        return Ok(Some("WARN_DELIVERY_INTENT_MISSING"));
    }
    Ok(None)
}

/// Run under the worker lock before committing PREPARED. No lease, attempt
/// or synthetic receipt for an unsupported live notification.
pub(crate) fn live_claim_blocker(
    state: &OutboxState, id: &str, actor: &VerifiedActor,
    uow: &IdentityUnitOfWork, clock: &DbUtc,
) -> Result<Option<&'static str>> {
    current_actor(actor, uow, clock)?;
    let (_, effect) = operation_effect(state, id)?;
    original_actor(effect, actor)?;
    if effect.warning.as_ref().is_some_and(|w| !w.valid(effect, clock.value().timestamp())) {
        return Ok(Some("WARN_DELIVERY_INTENT_EXPIRED"));
    }
    warning_blocker(state, id)
}

/// A queued status alone cannot license resend of a possible historical send.
fn safe_to_claim(state: &OutboxState, effect: &Effect) -> Result<bool> {
    if effect.fence != effect.attempt_ids.len() as u64 {
        return Err(RunnerError::Conflict);
    }
    if effect.attempt_ids.len() >= MAX_ATTEMPTS {
        return Ok(false);
    }
    let Some(id) = effect.attempt_ids.last() else {
        return Ok(true);
    };
    let previous = state.attempts.get(id).ok_or(RunnerError::Conflict)?;
    if previous.id != *id
        || previous.operation_id != effect.operation_id
        || previous.fence != effect.fence
    {
        return Err(RunnerError::Conflict);
    }
    Ok(!state.live_evidence.contains_key(id)
        && previous.status == AttemptStatus::DefinitiveRefusal
        && previous.result == Some(AttemptResult::TemporaryNonApplication)
        && previous.completed_at.is_some())
}
/// Bounded data selection for the genuine original initiating Session. S3 still
/// reauthorizes immediately before SEND_STARTED; picking never allows dispatch.
pub(crate) fn pick_pending(
    state: &OutboxState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    limit: usize,
) -> Result<Vec<String>> {
    current_actor(actor, uow, clock)?;
    if !(1..=16).contains(&limit) {
        return Err(RunnerError::InvalidInput);
    }
    let mut ids = Vec::new();
    for id in state.operations.keys() {
        let (op, effect) = operation_effect(state, id)?;
        if op.status == OperationStatus::Queued
            && effect.lease_until.is_none()
            && effect.next_attempt_at <= clock.value().timestamp()
            && safe_to_claim(state, effect)?
            && original_actor(effect, actor).is_ok()
        {
            ids.push(id.clone());
        }
        if ids.len() == limit {
            break;
        }
    }
    Ok(ids)
}
/// S4 commits this PREPARED state before any send-start transaction/executor.
pub(crate) fn claim(
    state: &mut OutboxState,
    operation_id: &str,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
) -> Result<PreparedView> {
    current_actor(actor, uow, clock)?;
    let now = clock.value().timestamp();
    let (op, effect) = operation_effect(state, operation_id)?;
    original_actor(effect, actor)?;
    if op.status != OperationStatus::Queued
        || effect.lease_until.is_some()
        || effect.next_attempt_at > now
        || !safe_to_claim(state, effect)?
    {
        return Err(RunnerError::Conflict);
    }
    let id = fresh_attempt_id()?;
    let fence = next(effect.fence)?;
    let lease = now
        .checked_add(LEASE_SECONDS)
        .ok_or(RunnerError::InvalidInput)?;
    let effect_id = effect.id.clone();
    let version = next(op.version)?;
    if state.attempts.contains_key(&id) {
        return Err(RunnerError::Conflict);
    }
    let mut candidate = state.clone();
    candidate.attempts.insert(
        id.clone(),
        Attempt {
            id: id.clone(),
            operation_id: operation_id.into(),
            fence,
            status: AttemptStatus::Prepared,
            prepared_at: now,
            send_started_at: None,
            completed_at: None,
            result: None,
        },
    );
    let effect = candidate
        .effects
        .get_mut(&effect_id)
        .ok_or(RunnerError::Conflict)?;
    effect.fence = fence;
    effect.lease_until = Some(lease);
    effect.attempt_ids.push(id.clone());
    let op = candidate
        .operations
        .get_mut(operation_id)
        .ok_or(RunnerError::Conflict)?;
    op.status = OperationStatus::Running;
    op.version = version;
    op.updated_at = now;
    *state = candidate;
    Ok(PreparedView {
        attempt: AttemptSelector {
            operation_id: operation_id.into(),
            attempt_id: id,
            fence,
        },
        lease_expires_at: lease,
    })
}
fn selected_attempt<'a>(
    state: &'a OutboxState,
    selected: &AttemptSelector,
) -> Result<(&'a Operation, &'a Effect, &'a Attempt)> {
    let (op, effect) = operation_effect(state, &selected.operation_id)?;
    let attempt = state
        .attempts
        .get(&selected.attempt_id)
        .ok_or(RunnerError::Conflict)?;
    if op.status != OperationStatus::Running
        || effect.fence != selected.fence
        || attempt.fence != selected.fence
        || effect.attempt_ids.last() != Some(&selected.attempt_id)
        || attempt.id != selected.attempt_id
        || attempt.operation_id != op.id
        || attempt.completed_at.is_some()
        || effect.lease_until.is_none()
    {
        return Err(RunnerError::Conflict);
    }
    Ok((op, effect, attempt))
}
fn live_lease(effect: &Effect, now: i64) -> Result<i64> {
    let deadline = effect.lease_until.ok_or(RunnerError::Conflict)?;
    if now >= deadline {
        return Err(RunnerError::Expired);
    }
    Ok(deadline)
}

/// One terminal/retry transition; never changes the original intent/source IDs.
fn finish_attempt(
    state: &mut OutboxState,
    selected: &AttemptSelector,
    status: AttemptStatus,
    result: impl Into<Option<AttemptResult>>,
    operation_status: OperationStatus,
    retry_at: Option<i64>,
    now: i64,
) -> Result<Operation> {
    let (op, effect, _) = selected_attempt(state, selected)?;
    let effect_id = effect.id.clone();
    let version = next(op.version)?;
    let mut candidate = state.clone();
    let attempt = candidate
        .attempts
        .get_mut(&selected.attempt_id)
        .ok_or(RunnerError::Conflict)?;
    attempt.status = status;
    attempt.completed_at = Some(now);
    attempt.result = result.into();
    let effect = candidate
        .effects
        .get_mut(&effect_id)
        .ok_or(RunnerError::Conflict)?;
    effect.lease_until = None;
    if let Some(retry_at) = retry_at {
        effect.next_attempt_at = retry_at;
    }
    let op = candidate
        .operations
        .get_mut(&selected.operation_id)
        .ok_or(RunnerError::Conflict)?;
    op.status = operation_status;
    op.version = version;
    op.updated_at = now;
    let result = op.clone();
    *state = candidate;
    Ok(result)
}
// A lost acknowledgment and an expired SEND_STARTED lease have the same
// irreversible knowledge boundary. Both consume the attempt without a retry.
fn finish_unknown(state: &mut OutboxState, selected: &AttemptSelector, now: i64) -> Result<Operation> {
    let (_, _, attempt) = selected_attempt(state, selected)?;
    if attempt.status != AttemptStatus::SendStarted || attempt.send_started_at.is_none() {
        return Err(RunnerError::Conflict);
    }
    finish_attempt(state, selected, AttemptStatus::Ambiguous, AttemptResult::PossibleApplication,
        OperationStatus::Unknown, None, now)
}

/// Expired PREPARED is definitely unsent. Expired SEND_STARTED is POSSIBLE send
/// and becomes UNKNOWN, never queued or confirmed. No new adapter invocation.
pub(crate) fn expire_lease(
    state: &mut OutboxState,
    selected: &AttemptSelector,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
) -> Result<Operation> {
    current_actor(actor, uow, clock)?;
    let now = clock.value().timestamp();
    let (_, effect, attempt) = selected_attempt(state, selected)?;
    original_actor(effect, actor)?;
    if now < effect.lease_until.ok_or(RunnerError::Conflict)? {
        return Err(RunnerError::Conflict);
    }
    match attempt.status {
        AttemptStatus::Prepared if attempt.send_started_at.is_none() => {
            let retry = effect.attempt_ids.len() < MAX_ATTEMPTS;
            let retry_at = if retry {
                Some(
                    now.checked_add(RETRY_DELAY_SECONDS)
                        .ok_or(RunnerError::InvalidInput)?,
                )
            } else {
                None
            };
            finish_attempt(
                state,
                selected,
                AttemptStatus::DefinitiveRefusal,
                AttemptResult::TemporaryNonApplication,
                if retry {
                    OperationStatus::Queued
                } else {
                    OperationStatus::Failed
                },
                retry_at,
                now,
            )
        }
        AttemptStatus::SendStarted if attempt.send_started_at.is_some() => finish_unknown(state, selected, now),
        _ => Err(RunnerError::Conflict),
    }
}
/// Called after unsent authority failure or explicit current authorized cancel.
/// UNKNOWN and every possible-send state are returned UNCHANGED; later revoke
/// or binding disable is never evidence that a previous effect did not happen.
pub(crate) fn cancel_unsent(
    state: &mut OutboxState,
    operation_id: &str,
    expected_version: u64,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
) -> Result<Operation> {
    current_actor(actor, uow, clock)?;
    let (op, effect) = operation_effect(state, operation_id)?;
    original_actor(effect, actor)?;
    if expected_version == 0 || op.version != expected_version {
        return Err(RunnerError::Conflict);
    }
    if op.status != OperationStatus::Queued && op.status != OperationStatus::Running {
        return Ok(op.clone());
    }
    if let Some(id) = effect.attempt_ids.last() {
        let attempt = state.attempts.get(id).ok_or(RunnerError::Conflict)?;
        if attempt.status == AttemptStatus::SendStarted
            || attempt.status == AttemptStatus::Ambiguous
            || (attempt.send_started_at.is_some()
                && attempt.result != Some(AttemptResult::TemporaryNonApplication)
                && attempt.result != Some(AttemptResult::PermanentNonApplication))
        {
            return Ok(op.clone());
        }
        if op.status == OperationStatus::Running {
            if attempt.status != AttemptStatus::Prepared || attempt.send_started_at.is_some() {
                return Err(RunnerError::Conflict);
            }
            let selected = AttemptSelector {
                operation_id: operation_id.into(),
                attempt_id: id.clone(),
                fence: effect.fence,
            };
            return finish_attempt(
                state,
                &selected,
                AttemptStatus::DefinitiveRefusal,
                AttemptResult::PermanentNonApplication,
                OperationStatus::Cancelled,
                None,
                clock.value().timestamp(),
            );
        }
    } else if op.status == OperationStatus::Running {
        return Err(RunnerError::Conflict);
    }
    let effect_id = effect.id.clone();
    let version = next(op.version)?;
    let mut candidate = state.clone();
    candidate
        .effects
        .get_mut(&effect_id)
        .ok_or(RunnerError::Conflict)?
        .lease_until = None;
    let op = candidate
        .operations
        .get_mut(operation_id)
        .ok_or(RunnerError::Conflict)?;
    op.status = OperationStatus::Cancelled;
    op.version = version;
    op.updated_at = clock.value().timestamp();
    let result = op.clone();
    *state = candidate;
    Ok(result)
}

#[cfg(target_os = "linux")]
fn dispatch_identity(
    effect: &Effect,
    selected: &AttemptSelector,
) -> Result<super::executor::DispatchIdentity> {
    let scenario = super::executor::scenario_for_intent(&effect.intent)
        .ok_or(RunnerError::InvalidInput)?;
    Ok(super::executor::DispatchIdentity {
        effect_id: effect.id.clone(),
        operation_id: effect.operation_id.clone(),
        intent_digest: effect.normalized_digest.clone(),
        attempt_id: selected.attempt_id.clone(),
        fence: selected.fence,
        attempt_number: u32::try_from(effect.attempt_ids.len())
            .map_err(|_| RunnerError::InvalidInput)?,
        scenario,
    })
}
/// S4 must commit SEND_STARTED, then release the returned pending work with the
/// ACTUAL matching kernel CommitReceipt. Only then can its executor run outside
/// SQL. This function never calls the executor or returns a reusable allow bool.
#[cfg(target_os = "linux")]
pub(crate) fn start_send(
    state: &mut OutboxState,
    selected: &AttemptSelector,
    permit: &super::authorization::DispatchPermit<'_>,
    kill: &crate::rule_automation::kill::KillState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
) -> Result<super::executor::PendingExecution> {
    current_actor(actor, uow, clock)?;
    let now = clock.value().timestamp();
    let (op, effect, attempt) = selected_attempt(state, selected)?;
    crate::rule_automation::kill::ensure_effect(kill,effect).map_err(|_|RunnerError::Denied)?;
    original_actor(effect, actor)?;
    live_lease(effect, now)?;
    if attempt.status != AttemptStatus::Prepared || attempt.send_started_at.is_some() {
        return Err(RunnerError::Conflict);
    }
    permit
        .ensure_for(effect, uow, clock)
        .map_err(|_| RunnerError::Denied)?;
    let identity = dispatch_identity(effect, selected)?;
    let version = next(op.version)?;
    let mut candidate = state.clone();
    let attempt = candidate
        .attempts
        .get_mut(&selected.attempt_id)
        .ok_or(RunnerError::Conflict)?;
    attempt.status = AttemptStatus::SendStarted;
    attempt.send_started_at = Some(now);
    let op = candidate
        .operations
        .get_mut(&selected.operation_id)
        .ok_or(RunnerError::Conflict)?;
    op.version = version;
    op.updated_at = now;
    *state = candidate;
    Ok(super::executor::PendingExecution::new(identity, uow))
}
/// Private adapter completion only; no Deserialize/status argument. It checks
/// exact operation/effect/intent/attempt/fence/ordinal/scenario + current lease.
/// No S3 reauthorization here: once a possible send occurred, later authority
/// revocation is NOT evidence to relabel the actual adapter outcome as cancelled.
#[cfg(target_os = "linux")]
pub(crate) fn complete(
    state: &mut OutboxState,
    receipt: &super::executor::ExecutionReceipt,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
) -> Result<Operation> {
    current_actor(actor, uow, clock)?;
    let identity = receipt.identity();
    let selected = AttemptSelector {
        operation_id: identity.operation_id.clone(),
        attempt_id: identity.attempt_id.clone(),
        fence: identity.fence,
    };
    let (_, effect, attempt) = selected_attempt(state, &selected)?;
    original_actor(effect, actor)?;
    let now = clock.value().timestamp();
    live_lease(effect, now)?;
    if attempt.status != AttemptStatus::SendStarted
        || attempt.send_started_at.is_none()
        || dispatch_identity(effect, &selected)? != *identity
        || receipt.receipt_id().is_empty()
    {
        return Err(RunnerError::Conflict);
    }
    use super::executor::AdapterOutcome;
    match receipt.outcome() {
        AdapterOutcome::Confirmed if receipt.is_live() => {
            let op = finish_attempt(
                state,
                &selected,
                AttemptStatus::AckSuccess,
                None::<AttemptResult>,
                OperationStatus::Confirmed,
                None,
                now,
            )?;
            state.live_evidence.insert(
                identity.attempt_id.clone(),
                super::model::LiveEvidence::LiveConfirmed {
                    receipt_id: receipt.receipt_id().into(),
                    operation_id: identity.operation_id.clone(),
                    effect_id: identity.effect_id.clone(),
                    intent_digest: identity.intent_digest.clone(),
                    fence: identity.fence,
                },
            );
            Ok(op)
        }
        AdapterOutcome::Confirmed => finish_attempt(
            state,
            &selected,
            AttemptStatus::AckSuccess,
            AttemptResult::SyntheticConfirmed,
            OperationStatus::Confirmed,
            None,
            now,
        ),
        AdapterOutcome::TemporaryNonApplication => {
            let retry = effect.attempt_ids.len() < MAX_ATTEMPTS;
            let retry_at = if retry {
                Some(
                    now.checked_add(RETRY_DELAY_SECONDS)
                        .ok_or(RunnerError::InvalidInput)?,
                )
            } else {
                None
            };
            finish_attempt(
                state,
                &selected,
                AttemptStatus::DefinitiveRefusal,
                AttemptResult::TemporaryNonApplication,
                if retry {
                    OperationStatus::Queued
                } else {
                    OperationStatus::Failed
                },
                retry_at,
                now,
            )
        }
        AdapterOutcome::AmbiguousPossibleExecution => finish_unknown(state, &selected, now),
    }
}

#[cfg(test)]
mod ft28b_tests {
    use super::*;
    use super::super::{creation::tests::queued_fixture, model::{AutomationCorrelation, EffectIntent}};

    #[test]
    fn ft28b_signed_disable_blocks_only_the_selected_rule_and_old_effects() {
        use crate::rule_automation::kill::{KillState, ensure_effect, record_transition};
        let (state, ids) = queued_fixture();
        let effect = state.effects[&ids.effect_id].clone();
        let mut kill = KillState::default();
        let version = |n: u64| n.to_string().parse::<genezis_contracts::PositiveInteger>().unwrap().to_string();
        let automatic = |rule: &str, v: u64| {
            let mut candidate = effect.clone();
            let attribution = AutomationCorrelation {
                root_id: "root".into(), evaluation_id: "evaluation".into(), plan_id: "plan".into(),
                item_id: "item".into(), rule_id: rule.into(), rule_version: version(v),
                input_id: "input".into(), kill_epoch: 1,
            };
            candidate.automation = Some(attribution.clone());
            candidate.intent = EffectIntent::AutomaticRule {
                provider_user_id: "10".into(), action: crate::rules::model::RuleAction::Review, attribution,
            };
            candidate
        };
        let old = automatic("one", 1);
        ensure_effect(&kill, &old).unwrap();
        record_transition(&mut kill, "project", "resource", "one", None);
        let mut kill: KillState = serde_json::from_slice(&serde_json::to_vec(&kill).unwrap()).unwrap();
        assert!(ensure_effect(&kill, &old).is_err());
        ensure_effect(&kill, &automatic("two", 1)).unwrap();
        ensure_effect(&kill, &effect).unwrap();
        record_transition(&mut kill, "project", "resource", "one", Some(3));
        assert!(ensure_effect(&kill, &old).is_err());
        ensure_effect(&kill, &automatic("one", 3)).unwrap();
    }

    #[test]
    fn ft28b_retry_budget_requires_definitive_nonapplication() {
        let (mut state, ids) = queued_fixture();
        assert!(safe_to_claim(&state, &state.effects[&ids.effect_id]).unwrap());
        for n in 1..=MAX_ATTEMPTS {
            let id = format!("attempt-{n}");
            let effect = state.effects.get_mut(&ids.effect_id).unwrap();
            effect.fence = n as u64;
            effect.attempt_ids.push(id.clone());
            state.attempts.insert(id.clone(), Attempt {
                id, operation_id: ids.operation_id.clone(), fence: n as u64,
                status: AttemptStatus::DefinitiveRefusal, prepared_at: 101,
                send_started_at: None, completed_at: Some(132),
                result: Some(AttemptResult::TemporaryNonApplication),
            });
            assert_eq!(safe_to_claim(&state, &state.effects[&ids.effect_id]).unwrap(), n < MAX_ATTEMPTS);
        }
    }

    #[test]
    fn ft28b_unknown_survives_reload_and_cannot_be_claimed_again() {
        let (mut state, ids) = queued_fixture();
        let selected = AttemptSelector {
            operation_id: ids.operation_id.clone(), attempt_id: "attempt".into(), fence: 1,
        };
        let effect = state.effects.get_mut(&ids.effect_id).unwrap();
        effect.fence = 1;
        effect.lease_until = Some(131);
        effect.attempt_ids.push(selected.attempt_id.clone());
        state.operations.get_mut(&ids.operation_id).unwrap().status = OperationStatus::Running;
        state.attempts.insert(selected.attempt_id.clone(), Attempt {
            id: selected.attempt_id.clone(), operation_id: ids.operation_id.clone(), fence: 1,
            status: AttemptStatus::SendStarted, prepared_at: 101, send_started_at: Some(102),
            completed_at: None, result: None,
        });
        assert_eq!(finish_unknown(&mut state, &selected, 131).unwrap().status, OperationStatus::Unknown);
        let mut state: OutboxState = serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap();
        assert_eq!(state.operations[&ids.operation_id].status, OperationStatus::Unknown);
        assert_eq!(state.attempts["attempt"].result, Some(AttemptResult::PossibleApplication));
        assert!(!safe_to_claim(&state, &state.effects[&ids.effect_id]).unwrap());
        assert!(finish_unknown(&mut state, &selected, 132).is_err());
        state.effects.get_mut(&ids.effect_id).unwrap().attempt_ids.clear();
        assert!(safe_to_claim(&state, &state.effects[&ids.effect_id]).is_err());
    }
}

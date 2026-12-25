//! CR-08 handoff inside the caller's locked MFA transaction. No public wire.
use super::*;
use crate::{
    core_ops::{entry::model::{EntryOperationState as State, ResourceKind, RestrictionState},
        moderation::effective::evaluate_effective_subject},
    effect_outbox::model::{CreationResult, Effect, LiveAction},
    identity::store::DbUtc,
    mfa::MfaState,
};

const DENIED: WorkerBridgeError = WorkerBridgeError::Forbidden("RESTRICTION_PLAN_NOT_CURRENT");
const QUEUED: &str = "RESTRICTION_OUTBOX_QUEUED";

fn action(state: &MfaState, id: &str, now: i64) -> Option<LiveAction> {
    let entry = &state.entry;
    let op = entry.operations.get(id)?;
    let r = entry.restrictions.get(&op.intent_id)?;
    let meta = entry.resource_meta.get(&op.resource_id)?;
    if op.id != id || op.state != State::Queued || op.dispatched_at_secs.is_some()
        || op.intent_id != r.id || op.local_decision_ref.as_ref() != Some(&r.id)
        || op.cause_root_id.as_ref() != Some(&r.id) || op.decision_version != r.version
        || r.tenant_id != op.tenant_id || r.resource_id != op.resource_id
        || meta.tenant_id != op.tenant_id || meta.resource_id != r.resource_id
        || meta.resource_kind != ResourceKind::Supergroup || !meta.bot_is_admin || !meta.can_restrict_members {
        return None;
    }
    let effective = evaluate_effective_subject(entry, &state.moderation, &r.tenant_id,
        &r.resource_id, &r.subject_id, now);
    if effective.raise_rights_deferred || !effective.external_denies.is_empty() { return None; }
    match op.command_id.as_str() {
        "restrictChatMember" if r.apply_operation_id == id && r.state == RestrictionState::InForce
            && op.deadline_secs == r.expires_at_secs && !effective.send_messages && !effective.send_media
            && effective.active_restriction_ids == [r.id.clone()] => {
                let until = op.deadline_secs?;
                (60..=2592000).contains(&until.checked_sub(now)?)
                    .then(|| LiveAction::EntryMute { plan_id: id.into(), until })
            }
        "restrictChatMember.lift" if r.lift_operation_id.as_deref() == Some(id)
            && r.state == RestrictionState::Lifted && effective.active_restriction_ids.is_empty()
            && entry.operations.get(&r.apply_operation_id).is_some_and(|a|
                a.intent_id == r.id && a.state == State::Confirmed && a.dispatched_at_secs.is_some()
                && a.reason_code.as_deref() == Some("TG_M04_MUTE_OBSERVED")) =>
            Some(LiveAction::EntryLiftRead { plan_id: id.into() }),
        _ => None,
    }
}

/// ROOT calls only on a fresh CR-08 mutation before write_op. Supply a server-resolved
/// (subject, provider user) pair for this resource, never the browser selector as a UID.
/// Roll back the UOW on error. The returned operation ID is the durable worker key.
pub(crate) fn enqueue(state: &mut MfaState, actor: &VerifiedActor, uow: &IdentityUnitOfWork,
    clock: &DbUtc, custody: &PrivateCustody, grant: &str, id: &str,
    resolved: (&str, u64)) -> Result<CreationResult, WorkerBridgeError> {
    let op = state.entry.operations.get(id).ok_or(DENIED)?;
    let r = state.entry.restrictions.get(&op.intent_id).ok_or(DENIED)?;
    if op.actor_id != actor.subject_id() || r.subject_id != resolved.0 || resolved.1 == 0
        || !matches!(op.reason_code.as_deref(), Some("RESTRICTION_APPLY_PLANNED" | "RESTRICTION_LIFT_PLANNED")) {
        return Err(DENIED);
    }
    let req = CreateRequest { request_key: format!("cr08-{id}"), causation: None,
        intent: EffectIntent::Live { provider_user_id: resolved.1.to_string(),
            action: action(state,id,clock.value().timestamp()).ok_or(DENIED)? }};
    let digest = creation::normalized_digest(&req).map_err(map_mfa_error)?;
    let permit = authorization::for_creation(&state.authority, &state.byob, &state.event_inbox,
        custody, actor, uow, grant, &op.resource_id, &req.intent, &digest, None, clock).map_err(|_| DENIED)?;
    let coords = &permit.snapshot().coordinates;
    if coords.project_id != op.tenant_id || coords.resource_id != op.resource_id
        || !state.byob.resources.records.get(&op.resource_id).is_some_and(|r|
            crate::effect_outbox::executor::live_rights_allow(&req.intent, &r.rights)) {
        return Err(DENIED);
    }
    let created = creation::create(&mut state.effect_outbox, &state.event_inbox, &req, &permit, uow, clock)
        .map_err(map_mfa_error)?;
    if created.replayed { return Err(DENIED); }
    let plan = state.entry.operations.get_mut(id).ok_or(DENIED)?;
    plan.binding_epoch = coords.binding_epoch;
    plan.reason_code = Some(QUEUED.into());
    Ok(created)
}

fn linked(effect: &Effect) -> Option<(&str, &LiveAction)> {
    match &effect.intent {
        EffectIntent::Live { action: a @ (LiveAction::EntryMute {plan_id,..}
            | LiveAction::EntryLiftRead {plan_id}), .. } => Some((plan_id,a)),
        _ => None,
    }
}

pub(super) fn current(state: &MfaState, effect: &Effect, now: i64, pilot: bool) -> bool {
    let Some((id, expected)) = linked(effect) else { return true };
    let coords = &effect.authority.coordinates;
    pilot && action(state,id,now).as_ref() == Some(expected)
        && state.entry.operations.get(id).is_some_and(|op| op.actor_id == effect.authority.subject_id
            && op.tenant_id == coords.project_id && op.resource_id == coords.resource_id
            && op.binding_epoch == coords.binding_epoch && op.reason_code.as_deref() == Some(QUEUED))
}

// Persist UNKNOWN with start_send so even a crash after commit cannot imply success.
pub(super) fn project(state: &mut MfaState, effect_id: &str, status: OperationStatus, now: i64) {
    let Some((id, kind)) = state.effect_outbox.effects.get(effect_id).and_then(linked) else {return};
    let Some(op) = state.entry.operations.get_mut(id) else {return};
    let (next, reason) = match (op.state, status) {
        (State::Queued, OperationStatus::Cancelled) => (State::Cancelled,"RESTRICTION_CANCELLED_UNSENT"),
        (State::Queued, OperationStatus::Running) => {
            op.dispatched_at_secs = Some(now);
            (State::Unknown,"TG_M04_READBACK_PENDING")
        }
        (State::Unknown, OperationStatus::Confirmed) if op.reason_code.as_deref() == Some("TG_M04_READBACK_PENDING") =>
            (State::Confirmed, if matches!(kind,LiveAction::EntryMute{..}) {"TG_M04_MUTE_OBSERVED"} else {"TG_M04_NO_OVERRIDE_OBSERVED"}),
        (State::Unknown, _) => (State::Unknown,"TG_M04_UNVERIFIED"),
        _ => return,
    };
    op.state = next;
    op.version = op.version.saturating_add(1);
    op.reason_code = Some(reason.into());
    op.updated_at_secs = now;
    op.observed_at_secs = now;
}

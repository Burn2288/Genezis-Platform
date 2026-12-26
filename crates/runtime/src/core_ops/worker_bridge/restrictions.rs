//! CR-08 handoff inside the caller's locked MFA transaction. No public wire.
use super::*;
use crate::{
    core_ops::{entry::model::{EntryOperationState as State, ResourceKind, RestrictionState},
        moderation::effective::evaluate_effective_subject},
    effect_outbox::model::{Effect, LiveAction},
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
                a.id == r.apply_operation_id && a.command_id == "restrictChatMember"
                && a.intent_id == r.id && a.tenant_id == r.tenant_id && a.resource_id == r.resource_id
                && a.local_decision_ref.as_ref() == Some(&r.id) && a.cause_root_id.as_ref() == Some(&r.id)
                && a.decision_version.checked_add(1) == Some(r.version)
                && a.deadline_secs == r.expires_at_secs && a.deadline_secs.is_some_and(|t| t > 0)
                && a.state == State::Confirmed && a.dispatched_at_secs.is_some()
                && a.reason_code.as_deref() == Some("TG_M04_MUTE_OBSERVED")) =>
            Some(LiveAction::EntryLiftRead { plan_id: id.into() }),
        _ => None,
    }
}

use crate::{
    authority::{model::{Action, Scope}, policy},
    event_inbox::{model::InboxRecord, shared::IngressCoordinates},
    identity::store::UowBinding,
    postgres::unit_of_work::CommitReceipt,
    rules::shared::InputFixture,
};

const UNBOUND: WorkerBridgeError =
    WorkerBridgeError::Forbidden("RESTRICTION_MEMBER_BINDING_UNVERIFIED");

// Select by exact server-side subject. Never turn a client selector into a UID.
// A newer absence, quarantine, incomplete projection or timestamp tie must
// suppress an older positive observation, not trigger a fallback to it.
fn latest_member<'a>(state: &'a MfaState, subject: &str, coords: &IngressCoordinates,
    now: i64) -> Option<(&'a InboxRecord, u64)> {
    use sha2::{Digest, Sha256};
    let mut latest: Option<&InboxRecord> = None;
    let mut tied = false;
    for row in state.event_inbox.records.values() {
        let SyntheticUpdate::MembershipSnapshot {provider_user_id, ..} = &row.update;
        if row.coordinates.project_id != coords.project_id
            || row.coordinates.resource_id != coords.resource_id || provider_user_id != subject {
            continue;
        }
        if latest.is_none_or(|prev| row.received_at > prev.received_at) {
            latest = Some(row);
            tied = false;
        } else if latest.is_some_and(|prev| row.received_at == prev.received_at) {
            tied = true;
        }
    }
    let row = latest?;
    let SyntheticUpdate::MembershipSnapshot {provider_chat_id, provider_user_id, membership, ..} = &row.update;
    if tied || row.received_at > now || row.quarantined || row.coordinates != *coords
        || provider_chat_id != &coords.provider_chat_id || *membership != MembershipStatus::Present
        || ingress::normalized_digest(&row.update).ok()? != row.normalized_digest {
        return None;
    }
    // Same content key and provider-only variant as rules::shared::save_live_input.
    let bytes = serde_json::to_vec(&(&row.event_id, &row.normalized_digest, coords)).ok()?;
    let key = format!("provider-input-{:x}", Sha256::digest(bytes));
    let input = state.rules_inputs.records.get(&key)?;
    if input.id != key || input.source_event_id != row.event_id || input.coordinates != *coords
        || input.source_digest != row.normalized_digest || input.observed_at != row.received_at
        || input.fixture != InputFixture::ProviderMembershipPresent || input.subject_id != subject
        || state.event_inbox.records.get(&row.event_id) != Some(row) {
        return None;
    }
    let uid = provider_user_id.parse::<u64>().ok()?;
    (uid > 0 && uid <= 9_007_199_254_740_991 && uid.to_string() == *provider_user_id)
        .then_some((row, uid))
}

fn evidence(state: &MfaState, subject: &str, coords: &IngressCoordinates,
    now: i64) -> Option<(Causation, u64)> {
    let (row, uid) = latest_member(state, subject, coords, now)?;
    consumers::require_facts(&state.event_inbox, row).ok()?;
    Some((Causation {event_id: row.event_id.clone(), normalized_digest: row.normalized_digest.clone()}, uid))
}

// Opaque same-UOW handoff. No serde, client UID, actor provider lookup or caller grant.
pub(crate) struct ResolvedTarget {
    binding: UowBinding,
    coords: IngressCoordinates,
    now: i64,
    plan: String,
    subject: String,
    uid: u64,
    grant: String,
    cause: Causation,
}

pub(crate) fn resolve_target(state: &MfaState, actor: &VerifiedActor, uow: &IdentityUnitOfWork,
    clock: &DbUtc, id: &str) -> Result<ResolvedTarget, WorkerBridgeError> {
    let op = state.entry.operations.get(id).ok_or(DENIED)?;
    let now = clock.value().timestamp();
    if !uow.matches_binding(clock.binding()) || !actor.matches_uow(uow)
        || actor.ensure_current(clock.value()).is_err() || actor.subject_id() != op.actor_id
        || actor.tenant_id() != Some(op.tenant_id.as_str()) || action(state,id,now).is_none() {
        return Err(DENIED);
    }
    let scope = Scope::Resource {project_id: op.tenant_id.clone(), resource_id: op.resource_id.clone()};
    let grant = policy::authorize(&state.authority,actor,uow,Action::ModerationRestrict,
        &scope,clock.value()).map_err(|_| DENIED)?.grant_id;
    let resource = state.byob.resources.records.get(&op.resource_id).ok_or(UNBOUND)?;
    let b = state.byob.bindings.get(&resource.target.binding_id).ok_or(UNBOUND)?;
    if resource.target.project_id != op.tenant_id || b.project_id != op.tenant_id
        || resource.target.binding_version != b.version || resource.target.binding_epoch != b.epoch
        || resource.audience != actor.audience() || now < resource.observed_at
        || now >= resource.control_expires_at { return Err(UNBOUND); }
    let coords = IngressCoordinates {
        project_id: op.tenant_id.clone(), resource_id: op.resource_id.clone(),
        resource_version: resource.version, provider_chat_id: resource.provider_chat_id.clone(),
        bot_id: resource.target.bot_id.clone(), binding_id: b.id.clone(), binding_version: b.version,
        binding_epoch: b.epoch, credential_epoch: b.credential_epoch,
        custody_receipt_id: b.custody_receipt_id.clone(),
    };
    let subject = &state.entry.restrictions.get(&op.intent_id).ok_or(DENIED)?.subject_id;
    let (cause, uid) = evidence(state, subject, &coords, now).ok_or(UNBOUND)?;
    Ok(ResolvedTarget {binding: uow.binding(), coords, now, plan: id.into(), subject: subject.clone(), uid, grant, cause})
}

// Compare the immutable dispatch snapshots, not the event IDs: a fresh
// membership observation for the same bound user may have arrived since.
fn same_member(effect: &Effect, coords: &IngressCoordinates, uid: u64) -> bool {
    effect.authority.coordinates == *coords && effect.intent.provider_user_id() == uid.to_string()
}

pub(crate) fn validate_recheck(
    state: &MfaState, old_id: &str, target: &ResolvedTarget, manual_readback: bool,
) -> Result<(), WorkerBridgeError> {
    use crate::effect_outbox::model::LiveEvidence;
    let ops = &state.entry.operations;
    let new = ops.get(&target.plan).ok_or(DENIED)?;
    let r = state.entry.restrictions.get(&new.intent_id).ok_or(DENIED)?;
    let old = ops.get(old_id).ok_or(DENIED)?;
    let apply = ops.get(&r.apply_operation_id).ok_or(DENIED)?;
    let until = r.expires_at_secs.ok_or(DENIED)?;
    if old_id == target.plan || until <= 0 || (!manual_readback && until > target.now)
        || r.subject_id != target.subject
        || !matches!(action(state, &target.plan, target.now), Some(LiveAction::EntryLiftRead { .. }))
        || old.id != old_id || old.command_id != "restrictChatMember.lift"
        || old.state != State::Unknown || old.reason_code.as_deref() != Some("TG_M04_UNVERIFIED")
        || old.decision_version != r.version || apply.id != r.apply_operation_id
        || apply.command_id != "restrictChatMember" || apply.deadline_secs != Some(until)
        || apply.decision_version.checked_add(1) != Some(r.version)
    {
        return Err(DENIED);
    }
    // action() also requires the original confirmed TG_M04_MUTE_OBSERVED.
    let outbox = &state.effect_outbox;
    for (plan, expected, status) in [
        (old, LiveAction::EntryLiftRead { plan_id: old.id.clone() }, OperationStatus::Unknown),
        (apply, LiveAction::EntryMute { plan_id: apply.id.clone(), until }, OperationStatus::Confirmed),
    ] {
        if plan.intent_id != r.id || plan.tenant_id != r.tenant_id || plan.resource_id != r.resource_id
            || plan.local_decision_ref.as_ref() != Some(&r.id) || plan.cause_root_id.as_ref() != Some(&r.id)
            || plan.dispatched_at_secs.is_none() || plan.binding_epoch != target.coords.binding_epoch {
            return Err(DENIED);
        }
        let mut matches = outbox.effects.iter().filter(|(_, e)|
            linked(e).is_some_and(|(id, _)| id == plan.id));
        let (key, effect) = matches.next().ok_or(UNBOUND)?;
        let op = outbox.operations.get(&effect.operation_id).ok_or(UNBOUND)?;
        if matches.next().is_some() || key != &effect.id || op.id != effect.operation_id
            || op.effect_id != effect.id || op.action_id != effect.action_id || op.status != status
            || effect.authority.subject_id != plan.actor_id || !same_member(effect, &target.coords, target.uid)
            || linked(effect) != Some((plan.id.as_str(), &expected)) {
            return Err(UNBOUND);
        }
        if status == OperationStatus::Confirmed {
            let attempt = effect.attempt_ids.last().ok_or(UNBOUND)?;
            if !matches!(outbox.live_evidence.get(attempt),
                Some(LiveEvidence::LiveConfirmed { operation_id, effect_id, intent_digest, fence, receipt_id })
                if operation_id == &op.id && effect_id == key && intent_digest == &effect.normalized_digest
                    && *fence == effect.fence && !receipt_id.is_empty()) {
                return Err(UNBOUND);
            }
        }
    }
    Ok(())
}

#[test]
fn recheck_rejects_member_chat_bot_and_epoch_substitution() {
    let (_, authority, outbox, link) = creation::tests::warning_fixture();
    let effect = &outbox.effects[&link.effect_id];
    let mut coords = authority.coordinates;
    assert!(same_member(effect, &coords, 10));
    assert!(!same_member(effect, &coords, 11));
    coords.provider_chat_id.push('1');
    assert!(!same_member(effect, &coords, 10));
    coords = effect.authority.coordinates.clone();
    coords.bot_id.push('1');
    assert!(!same_member(effect, &coords, 10));
    coords = effect.authority.coordinates.clone();
    coords.binding_epoch += 1;
    assert!(!same_member(effect, &coords, 10));
}

pub(crate) struct PendingRestriction {
    binding: UowBinding,
    operation_id: String,
}

impl PendingRestriction {
    // Consume only the ID minted by enqueue and its matching successful commit.
    // execute reauthenticates the cookie and enforces pilot ports and external effects.
    pub(crate) async fn run_after_commit(self, worker: &DurableWorkerService,
        commit: &CommitReceipt, cookie: &str) -> Result<DurableWorkerOutcome, WorkerBridgeError> {
        if !self.binding.matches_commit(commit) || !worker.executor.is_pilot() {
            return Err(DENIED);
        }
        worker.execute(cookie, &DurableWorkerRequest {
            op: Some("run_effect".into()), operation_id: Some(self.operation_id),
            actor_slot: None, update_id: None, provider_chat_id: None, provider_user_id: None,
            binding_id: None, custody_receipt_id: None, binding_epoch: None, credential_epoch: None,
            grant_id: None, resource_id: None, request_key: None, create_effect: None,
        }).await
    }
}

/// Call on a fresh CR-08 mutation before write_op. Roll back on error.
pub(crate) fn enqueue(state: &mut MfaState, actor: &VerifiedActor, uow: &IdentityUnitOfWork,
    clock: &DbUtc, custody: &PrivateCustody, resolved: ResolvedTarget)
    -> Result<PendingRestriction, WorkerBridgeError> {
    if !uow.matches_binding(&resolved.binding) { return Err(DENIED); }
    let id = resolved.plan.as_str();
    let op = state.entry.operations.get(id).ok_or(DENIED)?;
    let r = state.entry.restrictions.get(&op.intent_id).ok_or(DENIED)?;
    if op.actor_id != actor.subject_id() || r.subject_id != resolved.subject || resolved.uid == 0
        || !matches!(op.reason_code.as_deref(), Some("RESTRICTION_APPLY_PLANNED" | "RESTRICTION_LIFT_PLANNED")) {
        return Err(DENIED);
    }
    let req = CreateRequest { request_key: format!("cr08-{id}"), causation: Some(resolved.cause),
        intent: EffectIntent::Live { provider_user_id: resolved.uid.to_string(),
            action: action(state,id,clock.value().timestamp()).ok_or(DENIED)? }};
    let digest = creation::normalized_digest(&req).map_err(map_mfa_error)?;
    let permit = authorization::for_creation(&state.authority, &state.byob, &state.event_inbox,
        custody, actor, uow, &resolved.grant, &op.resource_id, &req.intent, &digest, req.causation.as_ref(), clock).map_err(|_| DENIED)?;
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
    Ok(PendingRestriction { binding: resolved.binding, operation_id: created.operation_id })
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
    let Some(op) = state.entry.operations.get(id) else { return false };
    let Some(r) = state.entry.restrictions.get(&op.intent_id) else { return false };
    let Some((cause, uid)) = evidence(state, &r.subject_id, coords, now) else { return false };
    pilot && effect.causation.as_ref() == Some(&cause)
        && effect.intent.provider_user_id() == uid.to_string() && action(state,id,now).as_ref() == Some(expected)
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

#[test]
fn ft1938_only_verified_resource_member_can_supply_target() {
    use crate::event_inbox::{consumers::{ApplicationResult, ConsumerId, ConsumerProgress},
        facts::{self, FactConsumer}};
    use crate::rules::shared::SavedInput;
    use sha2::{Digest, Sha256};
    let mut state = MfaState::default();
    let coords = IngressCoordinates {
        bot_id: "7".into(), project_id: "p".into(), binding_id: "b".into(),
        binding_version: 1, binding_epoch: 1, credential_epoch: 2,
        custody_receipt_id: "receipt".into(), resource_id: "group".into(),
        resource_version: 3, provider_chat_id: "-101".into(),
    };
    let update = SyntheticUpdate::MembershipSnapshot {update_id: 9,
        provider_chat_id: "-101".into(), provider_user_id: "42".into(),
        membership: MembershipStatus::Present};
    let digest = ingress::normalized_digest(&update).unwrap();
    let event = "observed".to_owned();
    let row = InboxRecord {event_id: event.clone(), normalized_digest: digest.clone(),
        coordinates: coords.clone(), update, received_at: 100, quarantined: false};
    state.event_inbox.records.insert(event.clone(),row.clone());
    state.event_inbox.dedup.entry("7".into()).or_default().insert(9,event.clone());
    let bytes = serde_json::to_vec(&(&event,&digest,&coords)).unwrap();
    let key = format!("provider-input-{:x}",Sha256::digest(bytes));
    state.rules_inputs.records.insert(key.clone(), SavedInput {id:key.clone(),
        source_event_id:event.clone(), source_digest:digest.clone(), coordinates:coords.clone(),
        subject_id:"42".into(), fixture:InputFixture::ProviderMembershipPresent, observed_at:100});
    assert!(evidence(&state,"42",&coords,102).is_none());
    let inbox = &mut state.event_inbox;
    for (consumer, kind) in [(ConsumerId::ObservationProjection,FactConsumer::Observations),
        (ConsumerId::LocalReviewProjection,FactConsumer::LocalReview)] {
        let fact_ids = facts::apply(&mut inbox.facts,&row,kind,101).unwrap();
        let id = inbox.facts.events[&event].applications[&kind].result_id.clone();
        inbox.consumers.results.insert(id.clone(),ApplicationResult {id:id.clone(),event_id:event.clone(),
            digest:digest.clone(),consumer,fact_ids,applied_at:101});
        inbox.consumers.progress.entry(event.clone()).or_default().insert(consumer,ConsumerProgress {
            event_id:event.clone(),digest:digest.clone(),consumer,result_id:id,applied_at:101});
    }
    assert_eq!(evidence(&state,"42",&coords,102).unwrap().1,42);
    assert!(evidence(&state,"subj-tg-42",&coords,102).is_none());
    assert!(evidence(&state,"43",&coords,102).is_none());
    let mut rotated = coords.clone();
    rotated.credential_epoch += 1;
    assert!(evidence(&state,"42",&rotated,102).is_none());
    let mut other = coords.clone();
    other.resource_id = "other".into();
    assert!(evidence(&state,"42",&other,102).is_none());
    let mut changed = row;
    changed.received_at = 102;
    changed.event_id = "later".into();
    changed.quarantined = true;
    state.event_inbox.records.insert(changed.event_id.clone(),changed);
    assert!(evidence(&state,"42",&coords,103).is_none());
}

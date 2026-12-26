//! Only the server policy producer may supply a verified, ordinary private
//! chat and approved plain text. No join-request windows or client DTOs.
use super::*;
use crate::rule_automation::model::OutboxLink;
use crate::event_inbox::shared::IngressCoordinates;

const WINDOW: i64 = 300;
const NOTICE: &str = "В группе сработало правило при вступлении. Пожалуйста, ознакомьтесь с правилами группы.";

// One live private /warn_once per account and bot. A retry after a failed
// Telegram ACK must not extend, transfer or rearm a consumed instruction.
pub(crate) fn remember(
    state: &mut OutboxState,
    coordinates: &IngressCoordinates,
    chat: i64,
    update_id: i64,
    sent_at: i64,
    now: i64,
) -> bool {
    if chat <= 0 || update_id <= 0 || sent_at <= 0 || sent_at > now
        || now.saturating_sub(sent_at) >= WINDOW
    {
        return false;
    }
    let key = format!("{}:{chat}", coordinates.bot_id);
    state.warning_opt_ins.retain(|_, v| now.saturating_sub(v.sent_at) < WINDOW);
    if state.warning_opt_ins.get(&key).is_some_and(|v|
        update_id <= v.update_id || sent_at < v.sent_at)
    {
        return false;
    }
    state.warning_opt_ins.insert(key, WarningOptIn {
        coordinates: coordinates.clone(), chat, update_id, sent_at, consumed: false,
    });
    true
}

pub(crate) fn try_membership(
    state: &mut OutboxState,
    request: &CreateRequest,
    authority: &AuthoritySnapshot,
    link: &OutboxLink,
    community: &str,
    clock: &DbUtc,
    joined_at: i64,
    update_id: u64,
) {
    let key = format!("{}:{}", authority.coordinates.bot_id, request.intent.provider_user_id());
    let Some(opt) = state.warning_opt_ins.get(&key) else { return };
    if joined_at < opt.sent_at || joined_at > clock.value().timestamp()
        || update_id <= opt.update_id as u64
    {
        return;
    }
    try_membership_at(state, request, authority, link, community, clock.value().timestamp());
}

pub(super) fn try_membership_at(
    state: &mut OutboxState,
    request: &CreateRequest,
    authority: &AuthoritySnapshot,
    link: &OutboxLink,
    community: &str,
    now: i64,
) {
    let key = format!("{}:{}", authority.coordinates.bot_id, request.intent.provider_user_id());
    let Some(consent) = state.warning_opt_ins.get(&key) else { return };
    if consent.consumed || consent.coordinates != authority.coordinates || consent.sent_at > now
        || consent.sent_at <= 0 || consent.update_id <= 0
    {
        return;
    }
    let Some(valid_until) = consent.sent_at.checked_add(WINDOW) else { return };
    if valid_until <= now { return; }
    let approval = Approval {
        coordinates: consent.coordinates.clone(),
        digest: link.normalized_digest.clone(),
        community: community.to_owned(),
        private_chat: consent.chat,
        text: NOTICE.to_owned(),
        valid_until,
    };
    if admit_at(state, request, authority, link, approval, now).is_ok() {
        if let Some(saved) = state.warning_opt_ins.get_mut(&key) {
            saved.consumed = true;
        }
    }
}

pub(crate) struct Approval {
    pub coordinates: crate::event_inbox::shared::IngressCoordinates,
    pub digest: String,
    pub community: String,
    pub private_chat: i64,
    pub text: String,
    pub valid_until: i64,
}

// Call under the aggregate lock with current policy (including verified
// notificationEligible for flood). Commit admission and suppression together.
pub(crate) fn admit(
    state: &mut OutboxState,
    request: &CreateRequest,
    authority: &AuthoritySnapshot,
    link: &OutboxLink,
    approval: Approval,
    clock: &DbUtc,
) -> MfaResult<()> {
    admit_at(
        state,
        request,
        authority,
        link,
        approval,
        clock.value().timestamp(),
    )
}

pub(in crate::effect_outbox) fn admit_at(
    state: &mut OutboxState,
    request: &CreateRequest,
    authority: &AuthoritySnapshot,
    link: &OutboxLink,
    approval: Approval,
    now: i64,
) -> MfaResult<()> {
    if warning_operation(state, request, authority, link) != Some(OperationStatus::Queued)
        || approval.coordinates != authority.coordinates
        || approval.digest != link.normalized_digest
        || approval.community.trim().is_empty()
        || approval.community.len() > 128
    {
        return Err(MfaError::Denied);
    }
    let effect = &state.effects[&link.effect_id];
    let delivery = WarningDelivery {
        digest: approval.digest,
        chat: approval.private_chat,
        text: approval.text,
        expires: approval.valid_until,
        admitted: now,
    };
    if effect.warning.is_some()
        || effect.fence != 0
        || !effect.attempt_ids.is_empty()
        || !delivery.valid(effect, now)
    {
        return Err(MfaError::Denied);
    }
    // One conservative rolling bucket for all rule warnings, across resources.
    let key = serde_json::to_string(&(
        &approval.coordinates.project_id,
        approval.community,
        request.intent.provider_user_id(),
        "WARN",
    ))
    .map_err(|_| MfaError::Denied)?;
    if state.warning_next.get(&key).is_some_and(|next| now < *next) {
        return Err(MfaError::Denied);
    }
    let next = now.checked_add(86400).ok_or(MfaError::Denied)?;
    state
        .effects
        .get_mut(&link.effect_id)
        .ok_or(MfaError::Denied)?
        .warning = Some(delivery);
    state.warning_next.insert(key, next);
    Ok(())
}

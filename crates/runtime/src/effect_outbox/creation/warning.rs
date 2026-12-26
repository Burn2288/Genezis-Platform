//! Only the server policy producer may supply a verified, ordinary private
//! chat and approved plain text. No join-request windows or client DTOs.
use super::*;
use crate::rule_automation::model::OutboxLink;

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

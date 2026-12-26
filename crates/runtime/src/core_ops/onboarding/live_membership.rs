//! Only reached after both consumers processed a sealed Telegram update.
//! A role change, a saved snapshot alone, or a Mini App open is not a join.
use super::{live_scope, reentry};
use crate::{
    core_ops::telegram_auth::telegram_subject_id,
    event_inbox::{consumers, model::SyntheticUpdate, shared::LiveMembershipBatch},
    mfa::MfaState,
};

pub(crate) fn record(state: &mut MfaState, batch: &LiveMembershipBatch, event_id: &str) {
    let Some(row) = state.event_inbox.records.get(event_id) else { return };
    let Some((entered, at)) = batch.confirmed_transition(row) else { return };
    let pin = &row.coordinates;
    if row.event_id != event_id || consumers::require_facts(&state.event_inbox, row).is_err() {
        return;
    }
    let Some(community) = live_scope::primary(state, pin) else { return };
    let SyntheticUpdate::MembershipSnapshot { provider_user_id, .. } = &row.update;
    let Ok(user) = provider_user_id.parse::<u64>() else { return };
    if user == 0 || user.to_string() != *provider_user_id { return; }
    // Inbox IDs are durable and unique across bot streams. No raw provider
    // payload, link, campaign inference, or admission grant is written here.
    reentry::record_live_transition(
        &mut state.onboarding, &pin.project_id, &community, &telegram_subject_id(user),
        entered, event_id, at,
    );
}

//! DEV-31 Wave 2 (S8 ownership): Admission bridge between DEV-30 Decision Queue
//! (`CR-07.request.decide.v1` / `CR-07.request.override.v1` `APPROVE`) and DEV-31
//! starter-space grants (`PinnedStarterGrantSummary` + `AccessGrantRecord`s), plus
//! `CR-04.onboarding.projection.v1` (`SELF`) Row 3 (`AccessGrant`) enrichment while
//! keeping `TelegramMembershipObservation` strictly independent.
//!
//! Initial Wave 1 seam stub scaffolded by S1; S8 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::model::SpacesState;
use crate::core_ops::{
    access_queue::model::AccessQueueState, entry::model::EntryControlState,
};
use serde_json::Value;

/// Hook invoked atomically inside `browser_session.rs::handle_access_queue_contract`
/// right after `CR-07.request.decide.v1` or `CR-07.request.override.v1` commits `APPROVE`,
/// BEFORE `mfa_store::write_op` + `commit_mfa`.
///
/// Issues starter-space `AccessGrantRecord`s pinned to the active `InitialSpacePolicy`
/// revision (or additional space grant when `kind == ADDITIONAL`) and records an immutable
/// `PinnedStarterGrantSummary` without faking confirmed Telegram membership.
/// Returns the list of newly issued `grant_id`s.
pub fn issue_starter_grants_on_approval(
    spaces: &mut SpacesState,
    entry: &mut EntryControlState,
    access_queue: &AccessQueueState,
    decision_envelope: &Value,
    now_secs: i64,
) -> Vec<String> {
    let _ = (spaces, entry, access_queue, decision_envelope, now_secs);
    Vec::new()
}

/// Hook invoked inside `browser_session.rs::handle_onboarding_contract` right after
/// `CR-04.onboarding.projection.v1` (`SELF`) succeeds (and after DEV-30 decision enrichment)
/// to attach live granted starter/additional spaces alongside `grant_state` for
/// `OnboardingStatusView` Row 3 (`AccessGrant`) without altering `telegram_observation`.
pub fn attach_grants_to_self_projection(
    spaces: &SpacesState,
    entry: &EntryControlState,
    subject_id: &str,
    req_val: &Value,
    projection_envelope: &mut Value,
) {
    let _ = (spaces, entry, subject_id, req_val, projection_envelope);
}

/// Reads the authoritative Telegram membership observation strictly from `EntryControlState`
/// (NEVER inferring `PRESENT` solely from a local `GRANTED` record).
pub fn observe_resource_presence(
    entry: &EntryControlState,
    tenant_id: &str,
    resource_id: &str,
    subject_id: &str,
) -> &'static str {
    entry
        .latest_episode_for_subject(tenant_id, resource_id, subject_id)
        .map(|ep| ep.telegram_observation.as_str())
        .unwrap_or("UNKNOWN")
}

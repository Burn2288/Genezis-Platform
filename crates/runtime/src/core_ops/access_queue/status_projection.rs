//! DEV-30 Wave 2 (S6 ownership): Read-only `CR-06.access.projection.v1` (`QUEUE` | `DETAIL`
//! | `SELF` views) and `CR-04.onboarding.projection.v1` (`SELF`) enrichment attaching real
//! decision status, reason, next step, and operation state without faking Telegram membership.
//!
//! Initial Wave 1 seam stub scaffolded by S1; S6 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    AccessContext, AccessOutcome,
    model::{AccessQueueError, AccessQueueState},
};
use crate::{
    authority::model::AuthorityState,
    core_ops::{entry::model::EntryControlState, onboarding::model::OnboardingState},
};
use serde_json::Value;

/// Handles `CR-06.access.projection.v1` (read-only filtered queue, request detail, or self status).
pub fn handle_access_projection(
    authority: &AuthorityState,
    onboarding: &OnboardingState,
    entry: &EntryControlState,
    queue: &AccessQueueState,
    ctx: &AccessContext<'_>,
    req_val: &Value,
) -> Result<AccessOutcome, AccessQueueError> {
    Err(AccessQueueError::invalid_state("DEV30_WAVE2_S6_STUB"))
}

/// Hook invoked inside `browser_session.rs::handle_onboarding_contract` right after
/// `CR-04.onboarding.projection.v1` succeeds to attach real applicant decision state
/// (`decision_state`, `decision_request_id`, `decision_reason`, `decision_overridden`,
/// `decision_next_step`, `decision_operation_id`, `decision_operation_state`,
/// `decision_updated_at`) without altering `telegram_observation`.
pub fn attach_decision_status_to_self_projection(
    queue: &AccessQueueState,
    entry: &EntryControlState,
    subject_id: &str,
    req_val: &Value,
    projection_envelope: &mut Value,
) {
    let _ = (queue, entry, subject_id, req_val, projection_envelope);
}

//! DEV-30 Wave 2 (S5 ownership): `FC-ACCESS-OVERRIDE` — `CR-07.request.override.v1`
//! (Owner-only `request.override` capability, CAS `expected_version`, idempotency,
//! mandatory override reason, immutable prior decision history preservation, and
//! `entry_bridge` synchronization).
//!
//! Initial Wave 1 seam stub scaffolded by S1; S5 owns full implementation in Wave 2.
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

/// Handles `CR-07.request.override.v1` (`request.override` capability; strictly denied to
/// Admins/Moderators lacking `request.override`).
pub fn handle_request_override(
    authority: &AuthorityState,
    onboarding: &mut OnboardingState,
    entry: &mut EntryControlState,
    queue: &mut AccessQueueState,
    ctx: &AccessContext<'_>,
    req_val: &Value,
) -> Result<AccessOutcome, AccessQueueError> {
    Err(AccessQueueError::invalid_state("DEV30_WAVE2_S5_STUB"))
}

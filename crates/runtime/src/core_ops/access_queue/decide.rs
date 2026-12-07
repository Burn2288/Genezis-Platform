//! DEV-30 Wave 2 (S4 ownership): `FC-ACCESS-DECIDE` — `CR-07.request.decide.v1`
//! (`APPROVE` | `DECLINE` on `PENDING` requests with CAS `expected_version`, idempotency,
//! mandatory decline reason, immutable history append, and `entry_bridge` sync).
//!
//! Initial Wave 1 seam stub scaffolded by S1; S4 owns full implementation in Wave 2.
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

/// Handles `CR-07.request.decide.v1` (`request.decide` capability).
pub fn handle_request_decide(
    authority: &AuthorityState,
    onboarding: &mut OnboardingState,
    entry: &mut EntryControlState,
    queue: &mut AccessQueueState,
    ctx: &AccessContext<'_>,
    req_val: &Value,
) -> Result<AccessOutcome, AccessQueueError> {
    Err(AccessQueueError::invalid_state("DEV30_WAVE2_S4_STUB"))
}

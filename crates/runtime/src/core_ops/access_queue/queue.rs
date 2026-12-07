//! DEV-30 Wave 2 (S2 ownership): `FC-ACCESS-QUEUE` — Auto-enqueue from DEV-27/29
//! onboarding submission (`CR-05.source.submit.v1`) and closed Frozen D2 contracts
//! `CR-06.access.request.v1`, `CR-06.access.cancel.v1`, `CR-06.access.list.v1`.
//!
//! Initial Wave 1 seam stub scaffolded by S1; S2 owns full implementation in Wave 2.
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

/// Handles `CR-06.access.request.v1` (applicant creates `JOIN` or `ADDITIONAL` request).
pub fn handle_access_request(
    authority: &AuthorityState,
    entry: &EntryControlState,
    queue: &mut AccessQueueState,
    ctx: &AccessContext<'_>,
    req_val: &Value,
) -> Result<AccessOutcome, AccessQueueError> {
    Err(AccessQueueError::invalid_state("DEV30_WAVE2_S2_STUB"))
}

/// Handles `CR-06.access.cancel.v1` (applicant cancels own `PENDING` request -> `CANCELLED`).
pub fn handle_access_cancel(
    authority: &AuthorityState,
    queue: &mut AccessQueueState,
    ctx: &AccessContext<'_>,
    req_val: &Value,
) -> Result<AccessOutcome, AccessQueueError> {
    Err(AccessQueueError::invalid_state("DEV30_WAVE2_S2_STUB"))
}

/// Handles `CR-06.access.list.v1` (paged list of permitted access requests + `allowed_actions`).
pub fn handle_access_list(
    authority: &AuthorityState,
    queue: &AccessQueueState,
    ctx: &AccessContext<'_>,
    req_val: &Value,
) -> Result<AccessOutcome, AccessQueueError> {
    Err(AccessQueueError::invalid_state("DEV30_WAVE2_S2_STUB"))
}

/// Hook invoked atomically inside `browser_session.rs::handle_onboarding_contract` right
/// after `CR-05.source.submit.v1` succeeds and BEFORE `mfa_store::write_op` commits.
/// Enqueues a real `PENDING` `AccessRequestRecord` linked to the submitted `submission_id`
/// (and active entry episode/policy when present) so the applicant appears in the real
/// Decision Queue immediately. Returns the created or existing `access_request_id`.
pub fn enqueue_from_onboarding_submission(
    queue: &mut AccessQueueState,
    onboarding: &OnboardingState,
    entry: &EntryControlState,
    subject_id: &str,
    req_val: &Value,
    submit_envelope: &Value,
    now_secs: i64,
) -> Option<String> {
    let _ = (
        queue,
        onboarding,
        entry,
        subject_id,
        req_val,
        submit_envelope,
        now_secs,
    );
    None
}

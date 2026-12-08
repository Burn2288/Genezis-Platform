//! DEV-35 Wave 1 compile-clean stub (Wave 2 owned by S5):
//! Time-Bounded Newcomer / Raid Protection Mode (`Step-Up` protected) & Join Observation.
#![allow(dead_code)]

use super::{
    DetectorsContext, DetectorsOutcome,
    model::{DetectorsError, DetectorsState},
};
use crate::{
    authority::model::AuthorityState,
    core_ops::{entry::model::EntryControlState, management_ops::ManagementOpsState},
    mfa::step_up::StepUpState,
};
use serde_json::Value;

/// `CR-18.protection.start.v1` handler (Wave 2 implemented by S5).
#[allow(clippy::too_many_arguments)]
pub fn handle_protection_start(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    entry: &EntryControlState,
    detectors: &mut DetectorsState,
    ctx: &DetectorsContext<'_>,
    req_val: &Value,
) -> Result<DetectorsOutcome, DetectorsError> {
    let _ = (authority, mgmt, step_up, entry, detectors, ctx, req_val);
    Err(DetectorsError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-18.protection.stop.v1` handler (Wave 2 implemented by S5).
#[allow(clippy::too_many_arguments)]
pub fn handle_protection_stop(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    entry: &EntryControlState,
    detectors: &mut DetectorsState,
    ctx: &DetectorsContext<'_>,
    req_val: &Value,
) -> Result<DetectorsOutcome, DetectorsError> {
    let _ = (authority, mgmt, step_up, entry, detectors, ctx, req_val);
    Err(DetectorsError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-18.protection.observe_join.v1` handler (Wave 2 implemented by S5).
pub fn handle_protection_observe_join(
    authority: &AuthorityState,
    entry: &EntryControlState,
    detectors: &mut DetectorsState,
    ctx: &DetectorsContext<'_>,
    req_val: &Value,
) -> Result<DetectorsOutcome, DetectorsError> {
    let _ = (authority, entry, detectors, ctx, req_val);
    Err(DetectorsError::invalid_state("NOT_IMPLEMENTED_YET"))
}

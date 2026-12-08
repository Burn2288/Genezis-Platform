//! DEV-35 Wave 1 compile-clean stub (Wave 2 owned by S4):
//! Authoritative Detectors & Newcomer/Raid Protection Read Projection (`CR-18.detectors.projection.v1`).
#![allow(dead_code)]

use super::{
    DetectorsContext, DetectorsOutcome,
    model::{DetectorsError, DetectorsState},
};
use crate::{
    authority::model::AuthorityState,
    core_ops::{entry::model::EntryControlState, management_ops::ManagementOpsState},
};
use serde_json::Value;

/// `CR-18.detectors.projection.v1` handler (Wave 2 implemented by S4).
pub fn handle_detectors_projection(
    authority: &AuthorityState,
    mgmt: &ManagementOpsState,
    entry: &EntryControlState,
    detectors: &DetectorsState,
    ctx: &DetectorsContext<'_>,
    req_val: &Value,
) -> Result<DetectorsOutcome, DetectorsError> {
    let _ = (authority, mgmt, entry, detectors, ctx, req_val);
    Err(DetectorsError::invalid_state("NOT_IMPLEMENTED_YET"))
}

//! DEV-36 Wave 1 compile-clean stub (Wave 2 owned by S5):
//! Voluntary Profile Lifecycle (`CR-15.profile.*`) & Global Handle Registry (`CR-16.handle.*`).
#![allow(dead_code)]

use super::{
    PortalContext, PortalOutcome,
    model::{PortalError, PortalState},
};
use crate::{
    authority::model::AuthorityState,
    core_ops::management_ops::ManagementOpsState,
    mfa::step_up::StepUpState,
};
use serde_json::Value;

/// `CR-15.profile.create.v1` handler (Wave 2 implemented by S5).
pub fn handle_profile_create(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let _ = (authority, portal, ctx, req_val);
    Err(PortalError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-15.profile.read.v1` handler (Wave 2 implemented by S5).
pub fn handle_profile_read(
    authority: &AuthorityState,
    portal: &PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let _ = (authority, portal, ctx, req_val);
    Err(PortalError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-15.profile.update.v1` handler (Wave 2 implemented by S5).
pub fn handle_profile_update(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let _ = (authority, portal, ctx, req_val);
    Err(PortalError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-15.profile.publish.v1` handler (Wave 2 implemented by S5).
pub fn handle_profile_publish(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let _ = (authority, portal, ctx, req_val);
    Err(PortalError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-15.profile.lookup.v1` handler (Wave 2 implemented by S5).
pub fn handle_profile_lookup(
    authority: &AuthorityState,
    portal: &PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let _ = (authority, portal, ctx, req_val);
    Err(PortalError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-15.profile.unpublish.v1` handler (Wave 2 implemented by S5).
pub fn handle_profile_unpublish(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let _ = (authority, portal, ctx, req_val);
    Err(PortalError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-15.profile.delete.v1` handler (Wave 2 implemented by S5).
pub fn handle_profile_delete(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let _ = (authority, portal, ctx, req_val);
    Err(PortalError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-16.handle.availability.v1` handler (Wave 2 implemented by S5).
pub fn handle_handle_availability(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let _ = (authority, portal, ctx, req_val);
    Err(PortalError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-16.handle.claim.v1` handler (Wave 2 implemented by S5).
pub fn handle_handle_claim(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let _ = (authority, portal, ctx, req_val);
    Err(PortalError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-16.handle.release.v1` handler (Wave 2 implemented by S5).
pub fn handle_handle_release(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let _ = (authority, portal, ctx, req_val);
    Err(PortalError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-16.handle.reissue.review.v1` handler (Wave 2 implemented by S5, Step-Up required).
pub fn handle_handle_reissue_review(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let _ = (authority, mgmt, step_up, portal, ctx, req_val);
    Err(PortalError::invalid_state("NOT_IMPLEMENTED_YET"))
}

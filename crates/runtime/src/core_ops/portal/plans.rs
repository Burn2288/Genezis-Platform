//! DEV-36 Wave 1 compile-clean stub (Wave 2 owned by S8):
//! Freemium Plans, Entitlements & Quotas (`CR-03.entitlements.read.v1`, `CR-19.plan.*`).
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

/// `CR-03.entitlements.read.v1` handler (Wave 2 implemented by S8).
pub fn handle_entitlements_read(
    authority: &AuthorityState,
    portal: &PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let _ = (authority, portal, ctx, req_val);
    Err(PortalError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-19.plan.quota.check.v1` handler (Wave 2 implemented by S8).
pub fn handle_plan_quota_check(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let _ = (authority, portal, ctx, req_val);
    Err(PortalError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-19.plan.change.v1` handler (Wave 2 implemented by S8, Step-Up required).
pub fn handle_plan_change(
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

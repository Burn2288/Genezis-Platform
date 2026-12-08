//! DEV-36 Wave 1 compile-clean stub (Wave 2 owned by S4):
//! OP Case Opening, Independent JIT Approval/Revocation & Redacted Diagnostics Read
//! (`CR-14.op.*`, `CR-10.op.case.diagnostics.read.v1`).
#![allow(dead_code)]

use super::{
    PortalContext, PortalOutcome,
    model::{PortalError, PortalState},
};
use crate::authority::model::AuthorityState;
use serde_json::Value;

/// `CR-14.op.case.open.v1` handler (Wave 2 implemented by S4).
pub fn handle_op_case_open(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let _ = (authority, portal, ctx, req_val);
    Err(PortalError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-14.op.jit.request.v1` handler (Wave 2 implemented by S4).
pub fn handle_op_jit_request(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let _ = (authority, portal, ctx, req_val);
    Err(PortalError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-14.op.jit.decide.v1` handler (Wave 2 implemented by S4).
pub fn handle_op_jit_decide(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let _ = (authority, portal, ctx, req_val);
    Err(PortalError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-14.op.jit.revoke.v1` handler (Wave 2 implemented by S4).
pub fn handle_op_jit_revoke(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let _ = (authority, portal, ctx, req_val);
    Err(PortalError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-10.op.case.diagnostics.read.v1` handler (Wave 2 implemented by S4).
pub fn handle_op_case_diagnostics_read(
    authority: &AuthorityState,
    portal: &PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let _ = (authority, portal, ctx, req_val);
    Err(PortalError::invalid_state("NOT_IMPLEMENTED_YET"))
}

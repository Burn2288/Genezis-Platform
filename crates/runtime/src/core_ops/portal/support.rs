//! DEV-36 Wave 1 compile-clean stub (Wave 2 owned by S2):
//! Support Tickets Lifecycle, Availability Hours, Appeals & Redacted Diagnostic Linking (`CR-11.*`).
#![allow(dead_code)]

use super::{
    PortalContext, PortalOutcome,
    model::{PortalError, PortalState},
};
use crate::authority::model::AuthorityState;
use serde_json::Value;

/// `CR-11.ticket.get_availability.v1` handler (Wave 2 implemented by S2).
pub fn handle_ticket_get_availability(
    authority: &AuthorityState,
    portal: &PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let _ = (authority, portal, ctx, req_val);
    Err(PortalError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-11.ticket.create.v1` handler (Wave 2 implemented by S2).
pub fn handle_ticket_create(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let _ = (authority, portal, ctx, req_val);
    Err(PortalError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-11.ticket.list.v1` handler (Wave 2 implemented by S2).
pub fn handle_ticket_list(
    authority: &AuthorityState,
    portal: &PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let _ = (authority, portal, ctx, req_val);
    Err(PortalError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-11.ticket.read.v1` handler (Wave 2 implemented by S2).
pub fn handle_ticket_read(
    authority: &AuthorityState,
    portal: &PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let _ = (authority, portal, ctx, req_val);
    Err(PortalError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-11.ticket.assign.v1` handler (Wave 2 implemented by S2).
pub fn handle_ticket_assign(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let _ = (authority, portal, ctx, req_val);
    Err(PortalError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-11.ticket.reply.v1` handler (Wave 2 implemented by S2).
pub fn handle_ticket_reply(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let _ = (authority, portal, ctx, req_val);
    Err(PortalError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-11.ticket.escalate.v1` handler (Wave 2 implemented by S2).
pub fn handle_ticket_escalate(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let _ = (authority, portal, ctx, req_val);
    Err(PortalError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-11.ticket.close.v1` handler (Wave 2 implemented by S2).
pub fn handle_ticket_close(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let _ = (authority, portal, ctx, req_val);
    Err(PortalError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-11.ticket.reopen.v1` handler (Wave 2 implemented by S2).
pub fn handle_ticket_reopen(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let _ = (authority, portal, ctx, req_val);
    Err(PortalError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-11.appeal.review.v1` handler (Wave 2 implemented by S2).
pub fn handle_appeal_review(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let _ = (authority, portal, ctx, req_val);
    Err(PortalError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-11.ticket.link_diagnostic.v1` handler (Wave 2 implemented by S2).
pub fn handle_ticket_link_diagnostic(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let _ = (authority, portal, ctx, req_val);
    Err(PortalError::invalid_state("NOT_IMPLEMENTED_YET"))
}

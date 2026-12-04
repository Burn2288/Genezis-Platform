//! Reply is message append only, NOT a ticket lifecycle transition. S1's sole
//! store handles CAS/idempotency/event/receipt/history atomically; S4 persists
//! the candidate through existing MFA UOW. No content/secret in logs or events.
use super::{
    model::*,
    policy::CurrentContext,
    read::{self, View},
    store,
};
use crate::{
    authority::model::Action,
    identity::store::{DbUtc, IdentityUnitOfWork},
    mfa::shared::{MfaError, MfaResult},
};
use serde::{Deserialize, Serialize};
fn public() -> Visibility {
    Visibility::Public
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReplyRequest {
    pub(crate) ticket_id: String,
    pub(crate) expected_version: u64,
    pub(crate) idempotency_key: String,
    pub(crate) body: PlainText,
    #[serde(default = "public")]
    pub(crate) visibility: Visibility,
}
pub(crate) fn reply(
    state: &mut SupportState,
    context: &CurrentContext<'_>,
    request: &ReplyRequest,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
) -> MfaResult<MutationOutcome> {
    // Current visibility and BOTH current staff-only grants are rechecked even
    // before an exact original receipt replay. IDs/old receipts never grant allow.
    let raw = state
        .tickets
        .get(&request.ticket_id)
        .ok_or(MfaError::NotFound)?;
    let view = if raw.author_id == context.subject_id() && request.visibility == Visibility::Public
    {
        View::Own
    } else {
        View::Queue
    };
    let ticket = read::visible(state, context, &request.ticket_id, view, uow, clock)?;
    let scope = context.ticket_scope(ticket, uow, clock)?;
    if view == View::Own {
        context.author_action(&ticket.author_id, Action::TicketReply, &scope, uow, clock)?;
    } else {
        context.assignee_or_supervisor(
            ticket.assignee_id.as_deref(),
            Action::TicketReply,
            &scope,
            uow,
            clock,
        )?;
    }
    if request.visibility == Visibility::StaffOnly {
        context.staff_only(&scope, uow, clock)?;
    }
    let normalized = store::digest(request)?;
    store::mutate(
        state,
        context.actor(),
        uow,
        clock,
        SupportCommand::Reply,
        &request.idempotency_key,
        &normalized,
        |candidate| {
            let ticket = candidate
                .tickets
                .get_mut(&request.ticket_id)
                .ok_or(MfaError::NotFound)?;
            let version = store::expect_version(ticket, request.expected_version)?;
            if ticket.state == TicketState::Closed {
                return Err(MfaError::Denied);
            }
            let id = store::fresh_id("message")?;
            if candidate.messages.contains_key(&id) {
                return Err(MfaError::Conflict);
            }
            let message = Message {
                id: id.clone(),
                ticket_id: ticket.id.clone(),
                author_id: context.subject_id().into(),
                visibility: request.visibility,
                body: request.body.clone(),
                created_at: clock.value().timestamp(),
                ticket_version: version,
            };
            ticket.version = version;
            ticket.message_ids.push(id.clone());
            candidate.messages.insert(id.clone(), message);
            Ok(store::Change {
                ticket_id: request.ticket_id.clone(),
                message_id: Some(id),
                reason_code: None,
            })
        },
    )
}

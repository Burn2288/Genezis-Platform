//! DEV20 lifecycle requests are DATA only. S1 owns canonical persisted types and
//! shared CAS/idempotency/history helpers; S2 owns ALL current Session/Authority,
//! queue/assignee/supervisor guards. S4 persists the same working aggregate with
//! mandatory audit/receipt in its existing UOW. No SQL or external measure effect.
use super::model::{ResolutionOutcome, ReviewDecision};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Mutation {
    Assign {
        assignee_id: String,
        reason_code: String,
    },
    StartReview,
    Escalate {
        target_queue_id: String,
        reason_code: String,
    },
    AppealReview {
        decision: ReviewDecision,
        reason_code: String,
    },
    Resolve {
        outcome: ResolutionOutcome,
        participant_reason: String,
    },
    Close,
    Reopen {
        body: String,
    },
}
impl Mutation {
    pub(crate) fn command(&self) -> &'static str {
        match self {
            Self::Assign { .. } => "CR-11.ticket.assign.v1",
            Self::StartReview => "CR-11.ticket.start_review.v1",
            Self::Escalate { .. } => "CR-11.ticket.escalate.v1",
            Self::AppealReview { .. } => "CR-11.appeal.review.v1",
            Self::Resolve { .. } => "CR-11.ticket.resolve.v1",
            Self::Close => "CR-11.ticket.close.v1",
            Self::Reopen { .. } => "CR-11.ticket.reopen.v1",
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MutationRequest {
    pub(crate) ticket_id: String,
    pub(crate) expected_version: u64,
    pub(crate) idempotency_key: String,
    pub(crate) mutation: Mutation,
}
use super::{model::*, policy::CurrentContext, store};
use crate::{
    identity::store::{DbUtc, IdentityUnitOfWork},
    mfa::shared::{MfaError, MfaResult, VerifiedActor},
};
/// Private domain write, called ONLY inside S1 store::mutate after S2 current
/// guards/replay checks. All fallible writes remain in S1's atomic candidate.
fn write_transition(
    candidate: &mut SupportState,
    context: &CurrentContext<'_>,
    request: &MutationRequest,
    clock: &DbUtc,
) -> MfaResult<store::Change> {
    let ticket = candidate
        .tickets
        .get_mut(&request.ticket_id)
        .ok_or(MfaError::Denied)?;
    let next = store::expect_version(ticket, request.expected_version)?;
    let now = clock.value().timestamp();
    let mut reason_code = None;
    let mut message_id = None;
    match &request.mutation {
        Mutation::Assign {
            assignee_id,
            reason_code: reason,
        } => {
            store::validate_id(assignee_id)?;
            store::validate_id(reason)?;
            if !matches!(
                ticket.state,
                TicketState::Open | TicketState::Assigned | TicketState::InReview
            ) {
                return Err(MfaError::Denied);
            }
            ticket.assignee_id = Some(assignee_id.clone());
            if ticket.state == TicketState::Open {
                ticket.state = TicketState::Assigned;
            }
            reason_code = Some(reason.clone());
        }
        Mutation::StartReview => {
            if ticket.state != TicketState::Assigned || ticket.assignee_id.is_none() {
                return Err(MfaError::Denied);
            }
            ticket.state = TicketState::InReview;
        }
        Mutation::Escalate {
            target_queue_id,
            reason_code: reason,
        } => {
            store::validate_id(target_queue_id)?;
            store::validate_id(reason)?;
            if !matches!(
                ticket.state,
                TicketState::Open | TicketState::Assigned | TicketState::InReview
            ) {
                return Err(MfaError::Denied);
            }
            ticket.queue_id = target_queue_id.clone();
            ticket.assignee_id = None;
            ticket.state = TicketState::Open;
            reason_code = Some(reason.clone());
        }
        Mutation::AppealReview {
            decision,
            reason_code: reason,
        } => {
            store::validate_id(reason)?;
            if ticket.kind != TicketKind::Appeal
                || ticket.state != TicketState::InReview
                || ticket.basis.is_none()
            {
                return Err(MfaError::Denied);
            }
            ticket.review = Some(Review {
                decision: *decision,
                reviewer_id: context.subject_id().into(),
                reason_code: reason.clone(),
                reviewed_at: now,
            });
            reason_code = Some(reason.clone());
        }
        Mutation::Resolve {
            outcome,
            participant_reason,
        } => {
            if ticket.state != TicketState::InReview {
                return Err(MfaError::Denied);
            }
            let valid = match ticket.kind {
                TicketKind::Help | TicketKind::Complaint => *outcome == ResolutionOutcome::Answered,
                TicketKind::Appeal => match ticket.review.as_ref().map(|review| review.decision) {
                    Some(ReviewDecision::Uphold) => *outcome == ResolutionOutcome::Upheld,
                    Some(ReviewDecision::Change) => *outcome == ResolutionOutcome::Modify,
                    Some(ReviewDecision::Lift) => *outcome == ResolutionOutcome::Revoke,
                    None => false,
                },
            };
            if !valid {
                return Err(MfaError::Denied);
            }
            let text = PlainText::new(participant_reason.clone())?;
            if text.as_str().chars().count() > 500 {
                return Err(MfaError::InvalidInput);
            }
            ticket.resolution = Some(Resolution {
                outcome: *outcome,
                resolver_id: context.subject_id().into(),
                participant_reason: text,
                resolved_at: now,
            });
            ticket.resolved_at = Some(now);
            ticket.state = TicketState::Resolved;
        }
        Mutation::Close => {
            if ticket.state != TicketState::Resolved
                || ticket.resolution.is_none()
                || ticket.resolved_at.is_none()
            {
                return Err(MfaError::Denied);
            }
            ticket.state = TicketState::Closed;
            ticket.closed_at = Some(now);
        }
        Mutation::Reopen { body } => {
            if ticket.state != TicketState::Closed {
                return Err(MfaError::Denied);
            }
            let closed = ticket.closed_at.ok_or(MfaError::Denied)?;
            let deadline = closed.checked_add(REOPEN_SECONDS).ok_or(MfaError::Denied)?;
            if now < closed || now > deadline {
                return Err(MfaError::Denied);
            }
            let text = PlainText::new(body.clone())?;
            let id = store::fresh_id("message")?;
            if candidate.messages.contains_key(&id) {
                return Err(MfaError::Conflict);
            }
            candidate.messages.insert(
                id.clone(),
                Message {
                    id: id.clone(),
                    ticket_id: ticket.id.clone(),
                    author_id: context.subject_id().into(),
                    visibility: Visibility::Public,
                    body: text,
                    created_at: now,
                    ticket_version: next,
                },
            );
            ticket.message_ids.push(id.clone());
            message_id = Some(id);
            // Every previous review/resolution/closure snapshot remains in S1
            // immutable history. A new review cycle cannot reuse a stale result.
            ticket.state = TicketState::Open;
            ticket.assignee_id = None;
            ticket.review = None;
            ticket.resolution = None;
            ticket.resolved_at = None;
            ticket.closed_at = None;
        }
    }
    ticket.version = next;
    Ok(store::Change {
        ticket_id: ticket.id.clone(),
        message_id,
        reason_code,
    })
}

/// The facade passes the genuine actor from the same UOW. Current visibility
/// and grants are checked even for a replay; only S1 decides replay versus write.
pub(crate) fn apply(
    state: &mut SupportState,
    context: &CurrentContext<'_>,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    request: MutationRequest,
    clock: &DbUtc,
) -> MfaResult<MutationOutcome> {
    context.ensure_current(uow, clock)?;
    if actor.subject_id() != context.subject_id()
        || actor.tenant_id() != Some(context.tenant_id())
        || !std::ptr::eq(actor, context.actor())
    {
        return Err(MfaError::Denied);
    }
    store::validate_id(&request.ticket_id)?;
    let ticket = state
        .tickets
        .get(&request.ticket_id)
        .ok_or(MfaError::NotFound)?;
    context.guard_mutation(ticket, &request.mutation, uow, clock)?;
    let command = match &request.mutation {
        Mutation::Assign { .. } => SupportCommand::Assign,
        Mutation::StartReview => SupportCommand::StartReview,
        Mutation::Escalate { .. } => SupportCommand::Escalate,
        Mutation::AppealReview { .. } => SupportCommand::AppealReview,
        Mutation::Resolve { .. } => SupportCommand::Resolve,
        Mutation::Close => SupportCommand::Close,
        Mutation::Reopen { .. } => SupportCommand::Reopen,
    };
    let digest = store::digest(&request)?;
    store::mutate(
        state,
        actor,
        uow,
        clock,
        command,
        &request.idempotency_key,
        &digest,
        |candidate| write_transition(candidate, context, &request, clock),
    )
}

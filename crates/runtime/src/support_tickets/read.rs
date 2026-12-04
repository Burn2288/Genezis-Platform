//! Current-authorized bounded read DTOs, never the whole protected aggregate.
//! OWN is actual author/PUBLIC messages only. QUEUE repeats current staff/PDP;
//! STAFF_ONLY needs reply+resolve even for a guessed ticket/message selector.
//! Cursors are selectors, never permission. Internal staff actor IDs/reasons are
//! omitted from applicant projections; messages are plain text, never raw logs.
use super::{model::*, policy::CurrentContext};
use crate::{
    authority::model::Action,
    identity::store::{DbUtc, IdentityUnitOfWork},
    mfa::shared::{MfaError, MfaResult},
};
use serde::Serialize;
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Deserialize, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum View {
    Own,
    Queue,
}
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Page<T, C> {
    pub(crate) items: Vec<T>,
    pub(crate) next: Option<C>,
}
const MAX_PAGE: usize = 10;
const MAX_PROJECTION_BYTES: usize = 48 * 1024;
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ReviewView {
    pub(crate) decision: ReviewDecision,
    pub(crate) reviewed_at: i64,
}
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ResolutionView {
    pub(crate) outcome: ResolutionOutcome,
    pub(crate) participant_reason: PlainText,
    pub(crate) resolved_at: i64,
}
fn review(value: &Review) -> ReviewView {
    ReviewView {
        decision: value.decision,
        reviewed_at: value.reviewed_at,
    }
}
fn resolution(value: &Resolution) -> ResolutionView {
    ResolutionView {
        outcome: value.outcome,
        participant_reason: value.participant_reason.clone(),
        resolved_at: value.resolved_at,
    }
}
#[derive(Clone, Debug, Serialize)]
pub(crate) struct TicketView {
    pub(crate) id: String,
    pub(crate) kind: TicketKind,
    pub(crate) state: TicketState,
    pub(crate) version: u64,
    pub(crate) queue_id: String,
    pub(crate) author_id: Option<String>,
    pub(crate) assignee_id: Option<String>,
    pub(crate) basis: Option<Basis>,
    pub(crate) review: Option<ReviewView>,
    pub(crate) resolution: Option<ResolutionView>,
    pub(crate) resolved_at: Option<i64>,
    pub(crate) closed_at: Option<i64>,
    pub(crate) created_at: i64,
    pub(crate) updated_at: i64,
}
#[derive(Clone, Debug, Serialize)]
pub(crate) struct TicketSummary {
    pub(crate) id: String,
    pub(crate) kind: TicketKind,
    pub(crate) state: TicketState,
    pub(crate) version: u64,
    pub(crate) queue_id: String,
    pub(crate) author_id: Option<String>,
    pub(crate) assignee_id: Option<String>,
    pub(crate) created_at: i64,
    pub(crate) updated_at: i64,
}
#[derive(Clone, Debug, Serialize)]
pub(crate) struct MessageView {
    pub(crate) id: String,
    pub(crate) ticket_version: u64,
    pub(crate) visibility: Visibility,
    pub(crate) body: PlainText,
    pub(crate) author_is_self: bool,
    pub(crate) created_at: i64,
}
#[derive(Clone, Debug, Serialize)]
pub(crate) struct HistoryView {
    pub(crate) version: u64,
    pub(crate) state: TicketState,
    pub(crate) queue_id: String,
    pub(crate) review: Option<ReviewView>,
    pub(crate) resolution: Option<ResolutionView>,
    pub(crate) closed_at: Option<i64>,
    pub(crate) at: i64,
}
/// ALL unknown/foreign/hidden lookups use the same NotFound path.
pub(crate) fn visible<'a>(
    state: &'a SupportState,
    context: &CurrentContext<'_>,
    ticket_id: &str,
    view: View,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
) -> MfaResult<&'a Ticket> {
    let ticket = state.tickets.get(ticket_id).ok_or(MfaError::NotFound)?;
    match view {
        View::Own => context.own_ticket(ticket, uow, clock)?,
        View::Queue => context.queue_ticket(ticket, uow, clock)?,
    }
    Ok(ticket)
}
fn size<T: Serialize>(value: &T) -> MfaResult<usize> {
    serde_json::to_vec(value)
        .map(|v| v.len())
        .map_err(|_| MfaError::InvalidInput)
}
fn page_limit(limit: usize) -> MfaResult<()> {
    if !(1..=MAX_PAGE).contains(&limit) {
        Err(MfaError::InvalidInput)
    } else {
        Ok(())
    }
}
fn room<T: Serialize>(item: &T, used: usize) -> MfaResult<Option<usize>> {
    let bytes = size(item)?;
    if bytes > MAX_PROJECTION_BYTES {
        return Err(MfaError::InvalidInput);
    }
    Ok(used
        .checked_add(bytes + 1)
        .filter(|n| *n <= MAX_PROJECTION_BYTES))
}
pub(crate) fn read_ticket(
    state: &SupportState,
    context: &CurrentContext<'_>,
    id: &str,
    view: View,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
) -> MfaResult<TicketView> {
    let t = visible(state, context, id, view, uow, clock)?;
    let out = TicketView {
        id: t.id.clone(),
        kind: t.kind,
        state: t.state,
        version: t.version,
        queue_id: t.queue_id.clone(),
        author_id: if view == View::Queue {
            Some(t.author_id.clone())
        } else {
            None
        },
        assignee_id: if view == View::Queue {
            t.assignee_id.clone()
        } else {
            None
        },
        basis: t.basis.clone(),
        review: t.review.as_ref().map(review),
        resolution: t.resolution.as_ref().map(resolution),
        resolved_at: t.resolved_at,
        closed_at: t.closed_at,
        created_at: t.created_at,
        updated_at: t.updated_at,
    };
    if size(&out)? > MAX_PROJECTION_BYTES {
        return Err(MfaError::InvalidInput);
    }
    Ok(out)
}
#[allow(clippy::too_many_arguments)]
pub(crate) fn list_tickets(
    state: &SupportState,
    context: &CurrentContext<'_>,
    view: View,
    queue_id: Option<&str>,
    after_id: Option<&str>,
    limit: usize,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
) -> MfaResult<Page<TicketSummary, String>> {
    page_limit(limit)?;
    context.ensure_current(uow, clock)?;
    match view {
        View::Own => {
            context.require_action(Action::TicketRead, &context.project_scope(), uow, clock)?
        }
        View::Queue => context.require_staff_action(
            Action::TicketRead,
            &context.project_scope(),
            uow,
            clock,
        )?,
    }
    if let Some(queue) = queue_id {
        context.queue(queue, uow, clock)?;
    }
    let mut items = Vec::new();
    let mut used = 256;
    let mut last = None;
    for (id, t) in &state.tickets {
        if after_id.is_some_and(|after| id.as_str() <= after)
            || queue_id.is_some_and(|q| q != t.queue_id)
        {
            continue;
        }
        if visible(state, context, id, view, uow, clock).is_err() {
            continue;
        }
        let out = TicketSummary {
            id: t.id.clone(),
            kind: t.kind,
            state: t.state,
            version: t.version,
            queue_id: t.queue_id.clone(),
            author_id: if view == View::Queue {
                Some(t.author_id.clone())
            } else {
                None
            },
            assignee_id: if view == View::Queue {
                t.assignee_id.clone()
            } else {
                None
            },
            created_at: t.created_at,
            updated_at: t.updated_at,
        };
        let capacity = room(&out, used)?;
        if items.len() == limit || capacity.is_none() {
            return Ok(Page { items, next: last });
        }
        used = capacity.unwrap();
        last = Some(id.clone());
        items.push(out);
    }
    Ok(Page { items, next: None })
}
#[allow(clippy::too_many_arguments)]
pub(crate) fn list_messages(
    state: &SupportState,
    context: &CurrentContext<'_>,
    id: &str,
    view: View,
    after_version: u64,
    limit: usize,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
) -> MfaResult<Page<MessageView, u64>> {
    page_limit(limit)?;
    let ticket = visible(state, context, id, view, uow, clock)?;
    let scope = context.ticket_scope(ticket, uow, clock)?;
    let staff_only = view == View::Queue && context.staff_only(&scope, uow, clock).is_ok();
    let mut items = Vec::new();
    let mut used = 256;
    let mut last = None;
    for message_id in &ticket.message_ids {
        let m = state.messages.get(message_id).ok_or(MfaError::Conflict)?;
        if m.ticket_id != id {
            return Err(MfaError::Conflict);
        }
        if m.ticket_version <= after_version
            || (m.visibility == Visibility::StaffOnly && !staff_only)
        {
            continue;
        }
        let out = MessageView {
            id: m.id.clone(),
            ticket_version: m.ticket_version,
            visibility: m.visibility,
            body: m.body.clone(),
            author_is_self: m.author_id == context.subject_id(),
            created_at: m.created_at,
        };
        let capacity = room(&out, used)?;
        if items.len() == limit || capacity.is_none() {
            return Ok(Page { items, next: last });
        }
        used = capacity.unwrap();
        last = Some(m.ticket_version);
        items.push(out);
    }
    Ok(Page { items, next: None })
}
#[allow(clippy::too_many_arguments)]
pub(crate) fn list_history(
    state: &SupportState,
    context: &CurrentContext<'_>,
    id: &str,
    view: View,
    after_version: u64,
    limit: usize,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
) -> MfaResult<Page<HistoryView, u64>> {
    page_limit(limit)?;
    let ticket = visible(state, context, id, view, uow, clock)?;
    let mut items = Vec::new();
    let mut used = 256;
    let mut last = None;
    for h in &ticket.history {
        if h.version <= after_version {
            continue;
        }
        let out = HistoryView {
            version: h.version,
            state: h.state,
            queue_id: h.queue_id.clone(),
            review: h.review.as_ref().map(review),
            resolution: h.resolution.as_ref().map(resolution),
            closed_at: h.closed_at,
            at: h.at,
        };
        let capacity = room(&out, used)?;
        if items.len() == limit || capacity.is_none() {
            return Ok(Page { items, next: last });
        }
        used = capacity.unwrap();
        last = Some(h.version);
        items.push(out);
    }
    Ok(Page { items, next: None })
}
pub(crate) fn list_assignees(
    state: &SupportState,
    context: &CurrentContext<'_>,
    id: &str,
    after_id: Option<&str>,
    limit: usize,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
) -> MfaResult<Page<String, String>> {
    page_limit(limit)?;
    let ticket = visible(state, context, id, View::Queue, uow, clock)?;
    let scope = context.ticket_scope(ticket, uow, clock)?;
    let mut ids = context.candidate_ids(&ticket.queue_id, &scope, uow, clock)?;
    ids.sort();
    ids.dedup();
    let mut items = Vec::new();
    let mut used = 256;
    let mut last = None;
    for id in ids {
        if after_id.is_some_and(|after| id.as_str() <= after) {
            continue;
        }
        let capacity = room(&id, used)?;
        if items.len() == limit || capacity.is_none() {
            return Ok(Page { items, next: last });
        }
        used = capacity.unwrap();
        last = Some(id.clone());
        items.push(id);
    }
    Ok(Page { items, next: None })
}

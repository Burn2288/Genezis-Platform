//! Shared write/idempotency/version seam. NOT policy: S2 authorization MUST run
//! before EVERY call including replay. S4 commits candidate + audit in same UOW.
use super::model::*;
use crate::{
    identity::store::{DbUtc, IdentityUnitOfWork},
    mfa::shared::{MfaError, MfaResult, VerifiedActor},
};
use serde::Serialize;
use sha2::{Digest, Sha256};
pub(crate) fn validate_id(id: &str) -> MfaResult<()> {
    if !(1..=128).contains(&id.chars().count()) {
        Err(MfaError::InvalidInput)
    } else {
        Ok(())
    }
}
pub(crate) fn next_version(current: u64) -> MfaResult<u64> {
    if current == 0 {
        return Err(MfaError::Conflict);
    }
    current.checked_add(1).ok_or(MfaError::Conflict)
}
pub(crate) fn expect_version(ticket: &Ticket, expected: u64) -> MfaResult<u64> {
    if expected == 0 || ticket.version != expected {
        return Err(MfaError::Conflict);
    }
    next_version(ticket.version)
}
pub(crate) fn fresh_id(kind: &str) -> MfaResult<String> {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes).map_err(|_| MfaError::StorageUnavailable)?;
    Ok(format!(
        "dev20.{kind}.{}",
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ))
}
pub(crate) fn digest<T: Serialize>(intent: &T) -> MfaResult<String> {
    let bytes = serde_json::to_vec(intent).map_err(|_| MfaError::InvalidInput)?;
    Ok(Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}
fn key(tenant: &str, actor: &str, command: SupportCommand, request_key: &str) -> String {
    [tenant, actor, command.as_str(), request_key]
        .iter()
        .map(|s| format!("{}:{s}", s.len()))
        .collect()
}
/// A writer changes one ticket and optionally appends one message. No raw text
/// enters the shared event/receipt/history metadata through this result.
pub(crate) struct Change {
    pub(crate) ticket_id: String,
    pub(crate) message_id: Option<String>,
    pub(crate) reason_code: Option<String>,
}
/// Caller policy is rechecked FIRST. Exact replay returns original revision even
/// after later writes; changed input conflicts. All fallible writes use a clone.
pub(crate) fn mutate<F>(
    state: &mut SupportState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    command: SupportCommand,
    request_key: &str,
    normalized_digest: &str,
    write: F,
) -> MfaResult<MutationOutcome>
where
    F: FnOnce(&mut SupportState) -> MfaResult<Change>,
{
    validate_id(request_key)?;
    if !actor.matches_uow(uow) || !uow.matches_binding(clock.binding()) {
        return Err(MfaError::Denied);
    }
    actor.ensure_current(clock.value())?;
    let tenant = actor.tenant_id().ok_or(MfaError::Denied)?;
    if normalized_digest.len() != 64
        || !normalized_digest
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(MfaError::InvalidInput);
    }
    let index = key(tenant, actor.subject_id(), command, request_key);
    if let Some(id) = state.receipt_keys.get(&index) {
        let receipt = state.receipts.get(id).ok_or(MfaError::Conflict)?;
        if receipt.normalized_digest != normalized_digest
            || receipt.tenant_id != tenant
            || receipt.actor_id != actor.subject_id()
            || receipt.command != command
            || receipt.idempotency_key != request_key
        {
            return Err(MfaError::Conflict);
        }
        return Ok(MutationOutcome {
            receipt: receipt.clone(),
            replayed: true,
        });
    }
    let mut candidate = state.clone();
    let change = write(&mut candidate)?;
    if let Some(reason) = &change.reason_code {
        validate_id(reason)?;
    }
    let event_id = fresh_id("event")?;
    let receipt_id = fresh_id("receipt")?;
    if candidate.events.contains_key(&event_id) || candidate.receipts.contains_key(&receipt_id) {
        return Err(MfaError::Conflict);
    }
    let ticket = candidate
        .tickets
        .get_mut(&change.ticket_id)
        .ok_or(MfaError::Conflict)?;
    if ticket.tenant_id != tenant || ticket.version == 0 {
        return Err(MfaError::Denied);
    }
    match state.tickets.get(&ticket.id) {
        Some(before) => {
            if command == SupportCommand::Create
                || ticket.version != next_version(before.version)?
                || ticket.author_id != before.author_id
                || ticket.tenant_id != before.tenant_id
                || ticket.community_id != before.community_id
                || ticket.topic_resource_id != before.topic_resource_id
                || ticket.kind != before.kind
                || ticket.basis != before.basis
                || ticket.created_at != before.created_at
                || ticket.history != before.history
            {
                return Err(MfaError::Conflict);
            }
        }
        None => {
            if command != SupportCommand::Create
                || ticket.version != 1
                || ticket.author_id != actor.subject_id()
                || !ticket.history.is_empty()
            {
                return Err(MfaError::Conflict);
            }
        }
    }
    if let Some(message_id) = &change.message_id {
        let message = candidate
            .messages
            .get(message_id)
            .ok_or(MfaError::Conflict)?;
        if state.messages.contains_key(message_id)
            || message.ticket_id != ticket.id
            || message.author_id != actor.subject_id()
            || message.ticket_version != ticket.version
            || !ticket.message_ids.contains(message_id)
        {
            return Err(MfaError::Conflict);
        }
    }
    let now = clock.value().timestamp();
    ticket.updated_at = now;
    ticket.history.push(HistoryEntry {
        event_id: event_id.clone(),
        version: ticket.version,
        actor_id: actor.subject_id().into(),
        state: ticket.state,
        queue_id: ticket.queue_id.clone(),
        assignee_id: ticket.assignee_id.clone(),
        review: ticket.review.clone(),
        resolution: ticket.resolution.clone(),
        closed_at: ticket.closed_at,
        reason_code: change.reason_code,
        at: now,
    });
    let event = TicketEvent {
        id: event_id.clone(),
        ticket_id: ticket.id.clone(),
        tenant_id: tenant.into(),
        actor_id: actor.subject_id().into(),
        command,
        ticket_version: ticket.version,
        occurred_at: now,
    };
    let receipt = MutationReceipt {
        id: receipt_id.clone(),
        tenant_id: tenant.into(),
        actor_id: actor.subject_id().into(),
        command,
        idempotency_key: request_key.into(),
        normalized_digest: normalized_digest.into(),
        ticket_id: ticket.id.clone(),
        ticket_version: ticket.version,
        message_id: change.message_id,
        event_id,
        committed_at: now,
    };
    candidate.events.insert(event.id.clone(), event);
    candidate
        .receipts
        .insert(receipt_id.clone(), receipt.clone());
    candidate.receipt_keys.insert(index, receipt_id);
    *state = candidate;
    Ok(MutationOutcome {
        receipt,
        replayed: false,
    })
}

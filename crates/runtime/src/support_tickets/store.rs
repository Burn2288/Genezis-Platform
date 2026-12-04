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
    mutate_data(
        state,
        tenant,
        actor.subject_id(),
        clock.value().timestamp(),
        command,
        request_key,
        normalized_digest,
        write,
    )
}
// Pure private store transition. Never a replacement for S2's current policy or
// the genuine actor/UOW guard in mutate; no public UID-based write entry point.
#[allow(clippy::too_many_arguments)]
fn mutate_data<F>(
    state: &mut SupportState,
    tenant: &str,
    subject: &str,
    now: i64,
    command: SupportCommand,
    request_key: &str,
    normalized_digest: &str,
    write: F,
) -> MfaResult<MutationOutcome>
where
    F: FnOnce(&mut SupportState) -> MfaResult<Change>,
{
    if normalized_digest.len() != 64
        || !normalized_digest
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(MfaError::InvalidInput);
    }
    let index = key(tenant, subject, command, request_key);
    if let Some(id) = state.receipt_keys.get(&index) {
        let receipt = state.receipts.get(id).ok_or(MfaError::Conflict)?;
        if receipt.normalized_digest != normalized_digest
            || receipt.tenant_id != tenant
            || receipt.actor_id != subject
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
    if state
        .messages
        .iter()
        .any(|(id, before)| candidate.messages.get(id) != Some(before))
    {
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
                || !ticket.message_ids.starts_with(&before.message_ids)
                || ticket.message_ids.len()
                    != before.message_ids.len() + usize::from(change.message_id.is_some())
            {
                return Err(MfaError::Conflict);
            }
        }
        None => {
            if command != SupportCommand::Create
                || ticket.version != 1
                || ticket.author_id != subject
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
            || message.author_id != subject
            || message.ticket_version != ticket.version
            || !ticket.message_ids.contains(message_id)
        {
            return Err(MfaError::Conflict);
        }
    }
    ticket.updated_at = now;
    ticket.history.push(HistoryEntry {
        event_id: event_id.clone(),
        version: ticket.version,
        actor_id: subject.into(),
        state: ticket.state,
        queue_id: ticket.queue_id.clone(),
        assignee_id: ticket.assignee_id.clone(),
        review: ticket.review.clone(),
        resolution: ticket.resolution.clone(),
        closed_at: ticket.closed_at,
        reason_code: change.reason_code,
        at: now,
    });
    let kind = match command {
        SupportCommand::Create => TicketEventKind::Created,
        SupportCommand::Reply => TicketEventKind::Replied,
        SupportCommand::Assign => match state.tickets.get(&ticket.id).map(|t| t.state) {
            Some(TicketState::Assigned) => TicketEventKind::Reassigned,
            Some(TicketState::InReview) => TicketEventKind::ReviewReassigned,
            _ => TicketEventKind::Assigned,
        },
        SupportCommand::StartReview => TicketEventKind::ReviewStarted,
        SupportCommand::Escalate => TicketEventKind::Escalated,
        SupportCommand::AppealReview => TicketEventKind::AppealReviewed,
        SupportCommand::Resolve => TicketEventKind::Resolved,
        SupportCommand::Close => TicketEventKind::Closed,
        SupportCommand::Reopen => TicketEventKind::Reopened,
    };
    let event = TicketEvent {
        kind,
        id: event_id.clone(),
        ticket_id: ticket.id.clone(),
        tenant_id: tenant.into(),
        actor_id: subject.into(),
        command,
        ticket_version: ticket.version,
        occurred_at: now,
    };
    let receipt = MutationReceipt {
        id: receipt_id.clone(),
        tenant_id: tenant.into(),
        actor_id: subject.into(),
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

#[cfg(test)]
mod tests {
    use super::*;
    fn insert(candidate: &mut SupportState) -> MfaResult<Change> {
        candidate.messages.insert(
            "m1".into(),
            Message {
                id: "m1".into(),
                ticket_id: "ticket".into(),
                author_id: "actor".into(),
                visibility: Visibility::Public,
                body: PlainText::new("Synthetic plain text <literal>".into())?,
                created_at: 100,
                ticket_version: 1,
            },
        );
        candidate.tickets.insert(
            "ticket".into(),
            Ticket {
                id: "ticket".into(),
                tenant_id: "tenant".into(),
                community_id: "community".into(),
                topic_resource_id: None,
                author_id: "actor".into(),
                kind: TicketKind::Help,
                state: TicketState::Open,
                version: 1,
                queue_id: "GENERAL".into(),
                assignee_id: None,
                basis: None,
                review: None,
                resolution: None,
                resolved_at: None,
                closed_at: None,
                message_ids: vec!["m1".into()],
                history: Vec::new(),
                created_at: 100,
                updated_at: 100,
            },
        );
        Ok(Change {
            ticket_id: "ticket".into(),
            message_id: Some("m1".into()),
            reason_code: None,
        })
    }
    #[test]
    fn atomic_receipt_replay_cas_rollback_and_history_reload() {
        // Tests the actual PRIVATE data transition, not fabricated Session/PDP.
        let mut state = SupportState::default();
        let d = digest(&("create", "original")).unwrap();
        let first = mutate_data(
            &mut state,
            "tenant",
            "actor",
            100,
            SupportCommand::Create,
            "key",
            &d,
            insert,
        )
        .unwrap();
        assert_eq!(first.receipt.ticket_version, 1);
        assert_eq!(
            state.events[&first.receipt.event_id].kind,
            TicketEventKind::Created
        );
        assert_eq!(state.messages.len(), 1);
        let replay = mutate_data(
            &mut state,
            "tenant",
            "actor",
            101,
            SupportCommand::Create,
            "key",
            &d,
            |_| panic!("replay must not write"),
        )
        .unwrap();
        assert!(replay.replayed);
        assert_eq!(first.receipt, replay.receipt);
        let before = state.clone();
        let changed = digest(&"changed").unwrap();
        assert!(
            mutate_data(
                &mut state,
                "tenant",
                "actor",
                102,
                SupportCommand::Create,
                "key",
                &changed,
                |_| panic!("conflict must not write")
            )
            .is_err()
        );
        assert_eq!(state, before);
        let reply = digest(&"reply").unwrap();
        let failed = mutate_data(
            &mut state,
            "tenant",
            "actor",
            103,
            SupportCommand::Reply,
            "reply",
            &reply,
            |c| {
                c.messages.clear();
                Err(MfaError::Conflict)
            },
        );
        assert!(failed.is_err());
        assert_eq!(state, before);
        assert!(
            mutate_data(
                &mut state,
                "tenant",
                "actor",
                104,
                SupportCommand::Reply,
                "stale",
                &reply,
                |c| {
                    expect_version(&c.tickets["ticket"], 2)?;
                    unreachable!()
                }
            )
            .is_err()
        );
        assert_eq!(state, before);
        mutate_data(
            &mut state,
            "tenant",
            "actor",
            105,
            SupportCommand::Reply,
            "reply",
            &reply,
            |c| {
                let t = c.tickets.get_mut("ticket").unwrap();
                t.version = expect_version(t, 1)?;
                t.message_ids.push("m2".into());
                c.messages.insert(
                    "m2".into(),
                    Message {
                        id: "m2".into(),
                        ticket_id: "ticket".into(),
                        author_id: "actor".into(),
                        visibility: Visibility::Public,
                        body: PlainText::new("Second synthetic message".into())?,
                        created_at: 105,
                        ticket_version: 2,
                    },
                );
                Ok(Change {
                    ticket_id: "ticket".into(),
                    message_id: Some("m2".into()),
                    reason_code: None,
                })
            },
        )
        .unwrap();
        let replay = mutate_data(
            &mut state,
            "tenant",
            "actor",
            106,
            SupportCommand::Create,
            "key",
            &d,
            |_| panic!("late replay must not write"),
        )
        .unwrap();
        assert_eq!(replay.receipt.ticket_version, 1);
        assert_eq!(state.tickets["ticket"].version, 2);
        assert_eq!(state.tickets["ticket"].history.len(), 2);
        let restored: SupportState =
            serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap();
        assert_eq!(state, restored);
    }
    #[test]
    fn unicode_plaintext_redaction_checked_versions_and_key_framing() {
        let body = PlainText::new("🙂".repeat(4000)).unwrap();
        assert_eq!(body.as_str().chars().count(), 4000);
        assert!(!format!("{body:?}").contains('🙂'));
        assert!(PlainText::new(String::new()).is_err());
        assert!(PlainText::new("🙂".repeat(4001)).is_err());
        assert!(next_version(0).is_err());
        assert!(next_version(u64::MAX).is_err());
        assert_eq!(next_version(1).unwrap(), 2);
        assert_ne!(
            key("a:b", "c", SupportCommand::Create, "k"),
            key("a", "b:c", SupportCommand::Create, "k")
        );
        assert_ne!(
            key("t", "actor", SupportCommand::Create, "k"),
            key("t", "actor", SupportCommand::Reply, "k")
        );
    }
}

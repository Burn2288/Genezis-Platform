//! Durable support DATA, never staff permission or proof of external enforcement.
use crate::mfa::shared::{MfaError, MfaResult};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;
pub(crate) const MAX_TEXT_SCALARS: usize = 4000;
pub(crate) const REOPEN_SECONDS: i64 = 7 * 86400;
/// Protected plain text. Preserve exact Unicode; never render as markup or log.
#[derive(Clone, Eq, PartialEq, Serialize)]
#[serde(transparent)]
pub(crate) struct PlainText(String);
impl PlainText {
    pub(crate) fn new(text: String) -> MfaResult<Self> {
        if !(1..=MAX_TEXT_SCALARS).contains(&text.chars().count()) {
            Err(MfaError::InvalidInput)
        } else {
            Ok(Self(text))
        }
    }
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}
impl std::fmt::Debug for PlainText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PlainText([redacted])")
    }
}
impl<'de> Deserialize<'de> for PlainText {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Self::new(String::deserialize(d)?).map_err(serde::de::Error::custom)
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum TicketKind {
    Help,
    Complaint,
    Appeal,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum TicketState {
    Open,
    Assigned,
    InReview,
    Resolved,
    Closed,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum Visibility {
    Public,
    StaffOnly,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum QueueKind {
    General,
    Escalated,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Queue {
    pub(crate) id: String,
    pub(crate) tenant_id: String,
    pub(crate) community_id: String,
    pub(crate) kind: QueueKind,
    pub(crate) enabled: bool,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum BasisSource {
    SyntheticOwnMeasure,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum ExternalMeasureState {
    Unknown,
    ObservedActive,
    ObservedAbsent,
}
/// Immutable server-verified OWN basis snapshot. Case decisions NEVER change it.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Basis {
    pub(crate) restriction_id: String,
    pub(crate) version: u64,
    pub(crate) tenant_id: String,
    pub(crate) community_id: String,
    pub(crate) resource_id: Option<String>,
    pub(crate) subject_id: String,
    pub(crate) source: BasisSource,
    pub(crate) external_state: ExternalMeasureState,
    pub(crate) observed_at: i64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum ReviewDecision {
    Uphold,
    Change,
    Lift,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Review {
    pub(crate) decision: ReviewDecision,
    pub(crate) reviewer_id: String,
    pub(crate) reason_code: String,
    pub(crate) reviewed_at: i64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum ResolutionOutcome {
    Answered,
    Upheld,
    Modify,
    Revoke,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Resolution {
    pub(crate) outcome: ResolutionOutcome,
    pub(crate) resolver_id: String,
    pub(crate) participant_reason: PlainText,
    pub(crate) resolved_at: i64,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Message {
    pub(crate) id: String,
    pub(crate) ticket_id: String,
    pub(crate) author_id: String,
    pub(crate) visibility: Visibility,
    pub(crate) body: PlainText,
    pub(crate) created_at: i64,
    pub(crate) ticket_version: u64,
}
/// Final state snapshot of EACH mutation. Reopen never erases old review,
/// resolution or closure. S2 owns authorized OWN/QUEUE history projections.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct HistoryEntry {
    pub(crate) event_id: String,
    pub(crate) version: u64,
    pub(crate) actor_id: String,
    pub(crate) state: TicketState,
    pub(crate) queue_id: String,
    pub(crate) assignee_id: Option<String>,
    pub(crate) review: Option<Review>,
    pub(crate) resolution: Option<Resolution>,
    pub(crate) closed_at: Option<i64>,
    pub(crate) reason_code: Option<String>,
    pub(crate) at: i64,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Ticket {
    pub(crate) id: String,
    pub(crate) tenant_id: String,
    pub(crate) community_id: String,
    pub(crate) topic_resource_id: Option<String>,
    pub(crate) author_id: String,
    pub(crate) kind: TicketKind,
    pub(crate) state: TicketState,
    pub(crate) version: u64,
    pub(crate) queue_id: String,
    pub(crate) assignee_id: Option<String>,
    pub(crate) basis: Option<Basis>,
    pub(crate) review: Option<Review>,
    pub(crate) resolution: Option<Resolution>,
    pub(crate) resolved_at: Option<i64>,
    pub(crate) closed_at: Option<i64>,
    pub(crate) message_ids: Vec<String>,
    pub(crate) history: Vec<HistoryEntry>,
    pub(crate) created_at: i64,
    pub(crate) updated_at: i64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum SupportCommand {
    Create,
    Reply,
    Assign,
    StartReview,
    Escalate,
    AppealReview,
    Resolve,
    Close,
    Reopen,
}
impl SupportCommand {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Create => "CR-11.ticket.create.v1",
            Self::Reply => "CR-11.ticket.reply.v1",
            Self::Assign => "CR-11.ticket.assign.v1",
            Self::StartReview => "CR-11.ticket.start_review.v1",
            Self::Escalate => "CR-11.ticket.escalate.v1",
            Self::AppealReview => "CR-11.appeal.review.v1",
            Self::Resolve => "CR-11.ticket.resolve.v1",
            Self::Close => "CR-11.ticket.close.v1",
            Self::Reopen => "CR-11.ticket.reopen.v1",
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) enum TicketEventKind {
    #[serde(rename = "TicketCreated.v1")]
    Created,
    #[serde(rename = "TicketAssigned.v1")]
    Assigned,
    #[serde(rename = "TicketReassigned.v1")]
    Reassigned,
    #[serde(rename = "TicketReviewReassigned.v1")]
    ReviewReassigned,
    #[serde(rename = "TicketReplied.v1")]
    Replied,
    #[serde(rename = "TicketReviewStarted.v1")]
    ReviewStarted,
    #[serde(rename = "TicketEscalated.v1")]
    Escalated,
    #[serde(rename = "AppealReviewRecorded.v1")]
    AppealReviewed,
    #[serde(rename = "TicketResolved.v1")]
    Resolved,
    #[serde(rename = "TicketClosed.v1")]
    Closed,
    #[serde(rename = "TicketReopened.v1")]
    Reopened,
}
/// Redacted local domain event, committed with domain mutation and receipt.
/// No ticket body/raw evidence, no external notification/Operation/Outbox.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TicketEvent {
    pub(crate) kind: TicketEventKind,
    pub(crate) id: String,
    pub(crate) ticket_id: String,
    pub(crate) tenant_id: String,
    pub(crate) actor_id: String,
    pub(crate) command: SupportCommand,
    pub(crate) ticket_version: u64,
    pub(crate) occurred_at: i64,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MutationReceipt {
    pub(crate) id: String,
    pub(crate) tenant_id: String,
    pub(crate) actor_id: String,
    pub(crate) command: SupportCommand,
    pub(crate) idempotency_key: String,
    pub(crate) normalized_digest: String,
    pub(crate) ticket_id: String,
    pub(crate) ticket_version: u64,
    pub(crate) message_id: Option<String>,
    pub(crate) event_id: String,
    pub(crate) committed_at: i64,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct MutationOutcome {
    pub(crate) receipt: MutationReceipt,
    pub(crate) replayed: bool,
}
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct SupportState {
    pub(crate) tickets: BTreeMap<String, Ticket>,
    pub(crate) messages: BTreeMap<String, Message>,
    pub(crate) events: BTreeMap<String, TicketEvent>,
    pub(crate) receipts: BTreeMap<String, MutationReceipt>,
    pub(crate) receipt_keys: BTreeMap<String, String>,
}

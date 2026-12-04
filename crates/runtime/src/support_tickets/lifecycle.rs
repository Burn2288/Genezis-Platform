//! DEV20 lifecycle requests are DATA only. S1 owns canonical persisted types and
//! shared CAS/idempotency/history helpers; S2 owns ALL current Session/Authority,
//! queue/assignee/supervisor guards. S4 persists the same working aggregate with
//! mandatory audit/receipt in its existing UOW. No SQL or external measure effect.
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
        decision: String,
        reason_code: String,
    },
    Resolve {
        outcome: String,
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
// Actual callable apply(state,actual S2 current context,request,DBclock) returns
// S1 MutationReceipt; no caller staff flag/UID permit. Final exact seam follows
// S1/S2 published canonical API; request names above remain stable for S4.
// APPEAL decisions/resolutions change ticket records ONLY, never restriction,
// external-state observations, Outbox, plan or notification records.

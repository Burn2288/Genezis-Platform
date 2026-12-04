//! DEV19 S2 local causal ledger under the existing GLOBAL aggregate/UOW.
//! No evaluator, SQL, Outbox writer, authority constructor or caller budget flag.
//! S1 owns canonical state/data. S3 resolves actual saved Inbox/input/rule/current
//! authority+kill and orchestrates all candidate mutations plus audit/receipt.
//!
//! EARLY E1 seam: reserve(state,verified original source, exact evaluation tuple,
//! current server kill epoch, DBclock/UOW) -> admitted handle / original active
//! handle / original terminal receipt. Root is unique on (tenant,ORIGINAL Inbox
//! event), never input fixture/new rule/version. Reserve10000 compute BEFORE eval;
//! no action/event hold. Lease30s capped by fixed source-root24h expiry.
//! EARLY E2 seam: settle(state,handle,NON-SERIALIZABLE measured evaluator outcome,
//! current server kill epoch,DBclock/UOW) -> terminal receipt/whole plan admission.
//! S3 stages this AND ALL actual Outbox items in one candidate and commits once.
//! Proven measurement may refund compute only; STOPPED/NO_MATCH/quota refusal
//! produce zero plan/items/action/event allocations. Unknown expired computation
//! burns the entire original hold, STOPPED, no same-key automatic reevaluation.
//! Keep original RESOURCE/TENANT fixed UTC minute references during settlement.
//! S3 bridge must mint a closed measured-completion type only after actual DEV18
//! evaluator + Budget::finish; a request `actual_units` or completed bool is not
//! proof. Both phases recheck current root/fence/lease/kill and genuine context.
use serde::{Deserialize, Serialize};

/// Data locator only; current server records/versions/lease always decide.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReservationHandle {
    pub(crate) root_id: String,
    pub(crate) evaluation_id: String,
    pub(crate) reservation_id: String,
    pub(crate) fence: u64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LedgerError {
    Denied,
    Conflict,
    InvalidInput,
    EntropyUnavailable,
}
impl std::fmt::Display for LedgerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "CAUSAL_LEDGER:{self:?}")
    }
}
impl std::error::Error for LedgerError {}
type Result<T> = std::result::Result<T, LedgerError>;
fn fresh_id(kind: &str) -> Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes).map_err(|_| LedgerError::EntropyUnavailable)?;
    Ok(format!(
        "dev19.{kind}.{}",
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ))
}

use crate::{
    identity::store::{IdentityUnitOfWork, UowBinding},
    postgres::unit_of_work::CommitReceipt,
};
/// Created ONLY for a newly persisted E1 reservation, not active/terminal replay.
/// S3/S4 commits E1, then release requires the matching actual kernel receipt.
pub(crate) struct PendingReservation {
    handle: ReservationHandle,
    binding: UowBinding,
}
impl PendingReservation {
    pub(crate) fn handle(&self) -> &ReservationHandle {
        &self.handle
    }
    pub(crate) fn release(self, commit: &CommitReceipt) -> Result<CommittedReservation> {
        if !self.binding.matches_commit(commit) {
            return Err(LedgerError::Denied);
        }
        Ok(CommittedReservation {
            handle: self.handle,
        })
    }
}
/// Noncloneable/nonserde one-use execution admission. S3 bridge consumes this
/// BY VALUE when it actually computes and mints its MeasuredEvaluation. Duplicate
/// E1 gives no new admission. Crash/loss expires conservatively, never reevaluates.
pub(crate) struct CommittedReservation {
    handle: ReservationHandle,
}
impl CommittedReservation {
    pub(crate) fn handle(&self) -> &ReservationHandle {
        &self.handle
    }
}
// S3 bridge precise proposed seam: compute(work:CommittedReservation,... actual
// ValidatedRule/TrustedInput/current context...) -> MeasuredEvaluation (no Clone/
// serde/request constructor), retaining work.handle(), proven Budget::finish
// stats and complete allowlisted actions. E2 consumes this closed outcome.
// STOPPED without proven completion must keep the entire10000 liability.

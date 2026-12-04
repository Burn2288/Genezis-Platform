//! DEV17 S2 finite runner in existing GLOBAL aggregate/UOW; no executor in SQL.
//! S1 owns canonical Operation/Effect/Attempt/OutboxState. Needed attempt data:
//! exact operation_id + intent digest, CSPRNG attempt_id, increasing fence,
//! lease_expires_at, PREPARED -> SEND_STARTED -> classified actual completion.
//! Operation keeps current attempt/fence, attempts count, next_retry_at.
//! S3 current-UOW dispatch permit is REQUIRED immediately before SEND_STARTED.
//! S4 commits PREPARED, separately commits SEND_STARTED, invokes its private
//! adapter OUTSIDE SQL, then supplies a nonserializable exact adapter receipt
//! to fenced completion in a new UOW. Caller-selected status is not evidence.
//! UNKNOWN/possible-send lease expiry NEVER permits automatic retry or success;
//! later revocation/disable cannot relabel a possible send as cancelled.
//! Definitive non-application may queue SAME operation/intent with NEW attempt,
//! first retry delay1s, finite cap below. S1/S3/S4 consume this early seam.
use serde::{Deserialize, Serialize};

pub(crate) const LEASE_SECONDS: i64 = 30;
pub(crate) const RETRY_DELAY_SECONDS: i64 = 1;
pub(crate) const MAX_ATTEMPTS: u32 = 3;
/// Safe DATA locator only; runner always loads authoritative current records.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AttemptSelector {
    pub(crate) operation_id: String,
    pub(crate) attempt_id: String,
    pub(crate) fence: u64,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct PreparedView {
    pub(crate) attempt: AttemptSelector,
    pub(crate) lease_expires_at: i64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RunnerError {
    Denied,
    Conflict,
    InvalidInput,
    Expired,
    EntropyUnavailable,
}
impl std::fmt::Display for RunnerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "RUNNER:{self:?}")
    }
}
impl std::error::Error for RunnerError {}
type Result<T> = std::result::Result<T, RunnerError>;
fn fresh_attempt_id() -> Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes).map_err(|_| RunnerError::EntropyUnavailable)?;
    Ok(format!(
        "dev17.attempt.{}",
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ))
}

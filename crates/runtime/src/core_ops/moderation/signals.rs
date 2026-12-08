//! DEV-33 Wave 2 (S2 ownership): `FC-MOD-SIGNALS` — `CR-08.moderation.signals.read.v1`
//! and `CR-08.moderation.signal.record.v1` (strictly separating `TELEGRAM_BOT_FLAG`,
//! `CONFIRMED_VIOLATION`, `SUSPICION`, and `UNKNOWN_OBSERVATION`, rejecting prohibited
//! weak bases `NAME_SCRIPT_ONLY | LANGUAGE_ONLY | SILENCE_ONLY | MISSING_MEMBERSHIP_ROW`
//! paired with confirmed/bot proofs).
//!
//! Initial Wave 1 seam stub scaffolded by S1; S2 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    ModerationContext, ModerationError, ModerationOutcome,
    model::ModerationState,
};
use crate::{authority::model::AuthorityState, core_ops::entry::model::EntryControlState};
use serde_json::Value;

/// Handles `CR-08.moderation.signals.read.v1` (`moderation.signals.read`).
pub fn handle_signals_read(
    authority: &AuthorityState,
    entry: &EntryControlState,
    moderation: &ModerationState,
    ctx: &ModerationContext<'_>,
    req_val: &Value,
) -> Result<ModerationOutcome, ModerationError> {
    Err(ModerationError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// Handles `CR-08.moderation.signal.record.v1` (`moderation.restrict`, CAS + idempotency).
pub fn handle_signal_record(
    authority: &AuthorityState,
    entry: &EntryControlState,
    moderation: &mut ModerationState,
    ctx: &ModerationContext<'_>,
    req_val: &Value,
) -> Result<ModerationOutcome, ModerationError> {
    Err(ModerationError::invalid_state("NOT_IMPLEMENTED_YET"))
}

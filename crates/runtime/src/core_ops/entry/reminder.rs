//! DEV-29 Wave 2 (S7 ownership): `FC-ENTRY-REMINDER` — Bounded `OnboardingReminder`,
//! rolling 24h UTC `ReminderSuppression` gate (`23:59 -> 00:01` UTC denied), `UNKNOWN`
//! delivery gate preservation, cancellation on completion/withdrawal/revocation, DM
//! fallback instruction, and 100/resource/minute dispatch cap.
//!
//! Initial Wave 1 seam stub scaffolded by S1; S7 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    EntryContext, EntryOutcome,
    model::{EntryControlState, EntryError},
};
use crate::authority::model::AuthorityState;
use serde_json::Value;

/// Handles `CR-04.entry.action.v1` (`intent: "SCHEDULE_REMINDER"`).
pub fn handle_schedule_reminder(
    authority: &AuthorityState,
    entry: &mut EntryControlState,
    ctx: &EntryContext<'_>,
    req_val: &Value,
) -> Result<EntryOutcome, EntryError> {
    Err(EntryError::invalid_state("DEV29_WAVE2_S7_STUB"))
}

/// Handles `CR-04.entry.action.v1` (`intent: "EVALUATE_REMINDERS"`).
pub fn handle_evaluate_reminders(
    authority: &AuthorityState,
    entry: &mut EntryControlState,
    ctx: &EntryContext<'_>,
    req_val: &Value,
) -> Result<EntryOutcome, EntryError> {
    Err(EntryError::invalid_state("DEV29_WAVE2_S7_STUB"))
}

/// Handles `CR-04.entry.action.v1` (`intent: "CANCEL_REMINDER"`).
pub fn handle_cancel_reminder(
    authority: &AuthorityState,
    entry: &mut EntryControlState,
    ctx: &EntryContext<'_>,
    req_val: &Value,
) -> Result<EntryOutcome, EntryError> {
    Err(EntryError::invalid_state("DEV29_WAVE2_S7_STUB"))
}

/// Handles `POST /v2/testing/entry-event` (`kind: "REMINDER_TICK"`).
pub fn handle_testing_reminder_tick(
    entry: &mut EntryControlState,
    payload: &Value,
    now_secs: i64,
) -> Result<Value, EntryError> {
    Err(EntryError::invalid_state("DEV29_WAVE2_S7_STUB"))
}

/// Shared cancellation helper invoked by `flexible::handle_complete_flexible_onboarding`
/// (and revocation/withdrawal flows) to cancel unsent `SCHEDULED` reminders cleanly.
pub fn cancel_scheduled_reminders_for_subject(
    entry: &mut EntryControlState,
    tenant_id: &str,
    resource_id: &str,
    subject_id: &str,
    reason: &str,
    now_secs: i64,
) -> usize {
    let _ = (entry, tenant_id, resource_id, subject_id, reason, now_secs);
    0
}

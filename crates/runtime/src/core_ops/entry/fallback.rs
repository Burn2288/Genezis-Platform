//! DEV-29 Wave 2 (S6 ownership): `FC-ENTRY-FALLBACK` — Explicit bypass/degraded route
//! classification, single server-derived recovery action (`COMPLETE` | `REENTER` | `SUPPORT` |
//! `UNAVAILABLE`), channel reading vs linked discussion membership separation, and
//! `ENTRY_UNAVAILABLE` without silent access.
//!
//! Initial Wave 1 seam stub scaffolded by S1; S6 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    EntryContext, EntryOutcome,
    model::{EntryControlState, EntryError},
};
use crate::{authority::model::AuthorityState, core_ops::onboarding::model::OnboardingState};
use serde_json::Value;

/// Handles `CR-04.entry.action.v1` (`intent: "REQUEST_FALLBACK_RECOVERY"`).
pub fn handle_request_fallback_recovery(
    authority: &AuthorityState,
    onboarding: &OnboardingState,
    entry: &mut EntryControlState,
    ctx: &EntryContext<'_>,
    req_val: &Value,
) -> Result<EntryOutcome, EntryError> {
    Err(EntryError::invalid_state("DEV29_WAVE2_S6_STUB"))
}

/// Handles `POST /v2/testing/entry-event` (`kind: "CHAT_MEMBER_JOIN_DIRECT"`).
pub fn handle_testing_chat_member_join_direct(
    entry: &mut EntryControlState,
    onboarding: &OnboardingState,
    payload: &Value,
    now_secs: i64,
) -> Result<Value, EntryError> {
    Err(EntryError::invalid_state("DEV29_WAVE2_S6_STUB"))
}

/// Handles `POST /v2/testing/entry-event` (`kind: "CHANNEL_DISCUSSION_EVENT"`).
pub fn handle_testing_channel_discussion_event(
    entry: &mut EntryControlState,
    payload: &Value,
    now_secs: i64,
) -> Result<Value, EntryError> {
    Err(EntryError::invalid_state("DEV29_WAVE2_S6_STUB"))
}

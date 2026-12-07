//! DEV-29 Wave 2 (S3 ownership): `FC-ENTRY-STRICT` — Closed managed-route strict entry,
//! `CHAT_JOIN_REQUEST` generation binding, independent guard query deadline vs 7d form TTL,
//! and strict no-implicit-access admission guardrails.
//!
//! Initial Wave 1 seam stub scaffolded by S1; S3 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::model::{EntryControlState, EntryError};
use crate::core_ops::onboarding::model::OnboardingState;
use serde_json::Value;

/// Handles `POST /v2/testing/entry-event` (`kind: "CHAT_JOIN_REQUEST"`).
pub fn handle_testing_chat_join_request(
    entry: &mut EntryControlState,
    onboarding: &OnboardingState,
    payload: &Value,
    now_secs: i64,
) -> Result<Value, EntryError> {
    Err(EntryError::invalid_state("DEV29_WAVE2_S3_STUB"))
}

//! DEV-29 Wave 2 (S5 ownership): `FC-ENTRY-GUARD` — `guard_capable` vs `guard_assigned`
//! separation, `TG-M01`/`TG-M02` guard query answer (`APPROVE`/`DECLINE`/`QUEUE`), expiry
//! without form loss, non-repurpose across episodes, and `my_chat_member` rights-loss pause.
//!
//! Initial Wave 1 seam stub scaffolded by S1; S5 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    EntryContext, EntryOutcome,
    model::{EntryControlState, EntryError},
};
use crate::{authority::model::AuthorityState, core_ops::management_ops::ManagementOpsState};
use serde_json::Value;

/// Handles `CR-04.entry.action.v1` (`intent: "VERIFY_GUARD_CONFIG"`).
pub fn handle_verify_guard_config(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    entry: &mut EntryControlState,
    ctx: &EntryContext<'_>,
    req_val: &Value,
) -> Result<EntryOutcome, EntryError> {
    Err(EntryError::invalid_state("DEV29_WAVE2_S5_STUB"))
}

/// Handles `CR-04.entry.action.v1` (`intent: "ANSWER_GUARD_QUERY"`).
pub fn handle_answer_guard_query(
    authority: &AuthorityState,
    entry: &mut EntryControlState,
    ctx: &EntryContext<'_>,
    req_val: &Value,
) -> Result<EntryOutcome, EntryError> {
    Err(EntryError::invalid_state("DEV29_WAVE2_S5_STUB"))
}

/// Handles `POST /v2/testing/entry-event` (`kind: "GUARD_CAPABILITY_UPDATE"`).
pub fn handle_testing_guard_capability_update(
    entry: &mut EntryControlState,
    mgmt: &mut ManagementOpsState,
    payload: &Value,
    now_secs: i64,
) -> Result<Value, EntryError> {
    Err(EntryError::invalid_state("DEV29_WAVE2_S5_STUB"))
}

/// Handles `POST /v2/testing/entry-event` (`kind: "GUARD_ASSIGNMENT_UPDATE"`).
pub fn handle_testing_guard_assignment_update(
    entry: &mut EntryControlState,
    mgmt: &mut ManagementOpsState,
    payload: &Value,
    now_secs: i64,
) -> Result<Value, EntryError> {
    Err(EntryError::invalid_state("DEV29_WAVE2_S5_STUB"))
}

/// Handles `POST /v2/testing/entry-event` (`kind: "GUARD_QUERY_EXPIRE"`).
pub fn handle_testing_guard_query_expire(
    entry: &mut EntryControlState,
    payload: &Value,
    now_secs: i64,
) -> Result<Value, EntryError> {
    Err(EntryError::invalid_state("DEV29_WAVE2_S5_STUB"))
}

/// Handles `POST /v2/testing/entry-event` (`kind: "MY_CHAT_MEMBER_RIGHTS_CHANGE"`).
pub fn handle_testing_my_chat_member_rights_change(
    entry: &mut EntryControlState,
    mgmt: &mut ManagementOpsState,
    payload: &Value,
    now_secs: i64,
) -> Result<Value, EntryError> {
    Err(EntryError::invalid_state("DEV29_WAVE2_S5_STUB"))
}

//! DEV-29 Wave 2 (S8 ownership): Unified `CR-10.operation.{list,read,reconcile,cancel}.v1`,
//! `OPERATION_OUTCOME_REPORT`, `UNKNOWN` non-retry & cancel-unsent-only semantics, and
//! `CR-04.entry.projection.v1` read-only snapshot builder separating System Decision,
//! Operation State, and Telegram Observation.
//!
//! Initial Wave 1 seam stub scaffolded by S1 (preserves DEV-26 `CR-10.operation.{list,read}.v1`
//! delegation immediately); S8 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    EntryContext, EntryOutcome, map_management_error,
    model::{EntryControlState, EntryError},
};
use crate::{
    authority::model::AuthorityState,
    core_ops::{
        management_ops::{self, ManagementOpsState},
        onboarding::model::OnboardingState,
    },
};
use serde_json::Value;

/// Unified handler for `CR-10.operation.list.v1` merging `ManagementOpsState::operations`
/// and `EntryControlState::operations`.
pub fn handle_operation_list_unified(
    authority: &AuthorityState,
    mgmt: &ManagementOpsState,
    entry: &EntryControlState,
    ctx: &EntryContext<'_>,
    req_val: &Value,
) -> Result<EntryOutcome, EntryError> {
    let actor = ctx.as_actor_context();
    let out = management_ops::handle_operation_list(authority, mgmt, &actor, req_val)
        .map_err(map_management_error)?;
    Ok(EntryOutcome {
        envelope: out.envelope,
        mutated: out.mutated,
    })
}

/// Unified handler for `CR-10.operation.read.v1` checking both `EntryControlState::operations`
/// and `ManagementOpsState::operations`.
pub fn handle_operation_read_unified(
    authority: &AuthorityState,
    mgmt: &ManagementOpsState,
    entry: &EntryControlState,
    ctx: &EntryContext<'_>,
    req_val: &Value,
) -> Result<EntryOutcome, EntryError> {
    let actor = ctx.as_actor_context();
    let out = management_ops::handle_operation_read(authority, mgmt, &actor, req_val)
        .map_err(map_management_error)?;
    Ok(EntryOutcome {
        envelope: out.envelope,
        mutated: out.mutated,
    })
}

/// Handles `CR-10.operation.reconcile.v1` (reconciles `UNKNOWN`/`RUNNING` against verified
/// observation without blind auto-retry).
pub fn handle_operation_reconcile(
    authority: &AuthorityState,
    entry: &mut EntryControlState,
    ctx: &EntryContext<'_>,
    req_val: &Value,
) -> Result<EntryOutcome, EntryError> {
    Err(EntryError::invalid_state("DEV29_WAVE2_S8_STUB"))
}

/// Handles `CR-10.operation.cancel.v1` (cancels proven-unsent `QUEUED` only; dispatched
/// operations return `state = "UNKNOWN"`).
pub fn handle_operation_cancel(
    authority: &AuthorityState,
    entry: &mut EntryControlState,
    ctx: &EntryContext<'_>,
    req_val: &Value,
) -> Result<EntryOutcome, EntryError> {
    Err(EntryError::invalid_state("DEV29_WAVE2_S8_STUB"))
}

/// Handles `CR-04.entry.projection.v1` (read-only snapshot explicitly separating
/// `local_decision`, `operations`, and `telegram_observation`).
pub fn handle_entry_projection(
    authority: &AuthorityState,
    mgmt: &ManagementOpsState,
    onboarding: &OnboardingState,
    entry: &EntryControlState,
    ctx: &EntryContext<'_>,
    req_val: &Value,
) -> Result<EntryOutcome, EntryError> {
    Err(EntryError::invalid_state("DEV29_WAVE2_S8_STUB"))
}

/// Handles `POST /v2/testing/entry-event` (`kind: "OPERATION_OUTCOME_REPORT"`).
pub fn handle_testing_operation_outcome_report(
    entry: &mut EntryControlState,
    payload: &Value,
    now_secs: i64,
) -> Result<Value, EntryError> {
    Err(EntryError::invalid_state("DEV29_WAVE2_S8_STUB"))
}

//! DEV-32 Wave 2 (S5 ownership): `FC-ENTRY-MIGRATION` lifecycle state machine —
//! `CR-06.migration.{start,pause,resume,cancel,finish}.v1` (Step-Up proof consumption,
//! fresh `preview_token` verification, CAS `expected_version`, idempotency, explicit
//! post-grace `AUTHORIZE_ENFORCEMENT`, and terminal `finish` honesty preserving `UNKNOWN`
//! operations unmasked).
//!
//! Initial Wave 1 seam stub scaffolded by S1; S5 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    MigrationContext, MigrationError, MigrationOutcome,
    model::MigrationState,
};
use crate::{
    authority::model::AuthorityState,
    core_ops::{entry::model::EntryControlState, management_ops::ManagementOpsState},
    mfa::step_up::StepUpState,
};
use serde_json::Value;

/// Handles `CR-06.migration.start.v1` (`ACTIVATE` | `AUTHORIZE_ENFORCEMENT`, Step-Up).
#[allow(clippy::too_many_arguments)]
pub fn handle_migration_start(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    entry: &mut EntryControlState,
    migration: &mut MigrationState,
    ctx: &MigrationContext<'_>,
    req_val: &Value,
) -> Result<MigrationOutcome, MigrationError> {
    Err(MigrationError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// Handles `CR-06.migration.pause.v1` (`RUNNING -> PAUSED`, Step-Up, preserves cursor).
#[allow(clippy::too_many_arguments)]
pub fn handle_migration_pause(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    migration: &mut MigrationState,
    ctx: &MigrationContext<'_>,
    req_val: &Value,
) -> Result<MigrationOutcome, MigrationError> {
    Err(MigrationError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// Handles `CR-06.migration.resume.v1` (`PAUSED -> RUNNING` via fresh `RESUME` preview + Step-Up).
#[allow(clippy::too_many_arguments)]
pub fn handle_migration_resume(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    migration: &mut MigrationState,
    ctx: &MigrationContext<'_>,
    req_val: &Value,
) -> Result<MigrationOutcome, MigrationError> {
    Err(MigrationError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// Handles `CR-06.migration.cancel.v1` (`-> CANCELLED`, Step-Up).
#[allow(clippy::too_many_arguments)]
pub fn handle_migration_cancel(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    migration: &mut MigrationState,
    ctx: &MigrationContext<'_>,
    req_val: &Value,
) -> Result<MigrationOutcome, MigrationError> {
    Err(MigrationError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// Handles `CR-06.migration.finish.v1` (`-> COMPLETED`, Step-Up; NEVER hides `UNKNOWN` operations).
#[allow(clippy::too_many_arguments)]
pub fn handle_migration_finish(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    entry: &EntryControlState,
    migration: &mut MigrationState,
    ctx: &MigrationContext<'_>,
    req_val: &Value,
) -> Result<MigrationOutcome, MigrationError> {
    Err(MigrationError::invalid_state("NOT_IMPLEMENTED_YET"))
}

//! DEV-32 Wave 2 (S2 ownership): `FC-ENTRY-MIGRATION` planner — `CR-06.migration.plan.v1`
//! (`PREVIEW` session-only dry-run + `COMMIT` Step-Up protected cohort snapshot creating a
//! `DRAFT` `MigrationPlanRecord` over verified eligible candidates only, excluding unverified
//! candidates and preserving honest `PARTIAL`/`UNKNOWN` coverage).
//!
//! Initial Wave 1 seam stub scaffolded by S1; S2 owns full implementation in Wave 2.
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

/// Handles `CR-06.migration.plan.v1` (`intent: "PREVIEW"` | `"COMMIT"`, `migration.manage`).
#[allow(clippy::too_many_arguments)]
pub fn handle_migration_plan(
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

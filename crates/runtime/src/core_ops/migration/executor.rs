//! DEV-32 Wave 2 (S8 ownership): `FC-ENTRY-MIGRATION` deterministic batch step executor —
//! `CR-06.migration.step.v1` (monotonic cursor advancement at `last_committed_ordinal`,
//! checkpoint commits, linked `EntryOperationRecord` creation readable via
//! `CR-10.operation.read.v1`, honest `UNKNOWN` outcome preservation, and strict exclusion
//! of unverified candidates).
//!
//! Initial Wave 1 seam stub scaffolded by S1; S8 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    MigrationContext, MigrationError, MigrationOutcome,
    model::MigrationState,
};
use crate::{authority::model::AuthorityState, core_ops::entry::model::EntryControlState};
use serde_json::Value;

/// Handles `CR-06.migration.step.v1` (`migration.manage`, CAS `expected_version`, idempotent).
pub fn handle_migration_step(
    authority: &AuthorityState,
    entry: &mut EntryControlState,
    migration: &mut MigrationState,
    ctx: &MigrationContext<'_>,
    req_val: &Value,
) -> Result<MigrationOutcome, MigrationError> {
    Err(MigrationError::invalid_state("NOT_IMPLEMENTED_YET"))
}

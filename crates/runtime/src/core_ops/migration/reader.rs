//! DEV-32 Wave 2 (S4 ownership): `FC-ENTRY-MIGRATION` reader & workspace projection —
//! `CR-06.migration.read.v1` (exact 23 Frozen D2 keys + optional `preview_for` token
//! generation for `ACTIVATE`/`AUTHORIZE_ENFORCEMENT`/`RESUME`) and
//! `CR-06.migration.projection.v1` (UI workspace read model).
//!
//! Initial Wave 1 seam stub scaffolded by S1; S4 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    MigrationContext, MigrationError, MigrationOutcome,
    model::MigrationState,
};
use crate::{authority::model::AuthorityState, core_ops::entry::model::EntryControlState};
use serde_json::Value;

/// Handles `CR-06.migration.read.v1` (`migration.read`; mutates `migration.previews` only
/// when `input.preview_for` is provided to mint a fresh preview token).
pub fn handle_migration_read(
    authority: &AuthorityState,
    entry: &EntryControlState,
    migration: &mut MigrationState,
    ctx: &MigrationContext<'_>,
    req_val: &Value,
) -> Result<MigrationOutcome, MigrationError> {
    Err(MigrationError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// Handles `CR-06.migration.projection.v1` (`migration.read`, read-only UI workspace snapshot).
pub fn handle_migration_projection(
    authority: &AuthorityState,
    entry: &EntryControlState,
    migration: &MigrationState,
    ctx: &MigrationContext<'_>,
    req_val: &Value,
) -> Result<MigrationOutcome, MigrationError> {
    Err(MigrationError::invalid_state("NOT_IMPLEMENTED_YET"))
}

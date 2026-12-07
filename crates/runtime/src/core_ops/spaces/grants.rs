//! DEV-31 Wave 2 (S5 ownership): `FC-SPACE-GRANT` + `FC-SPACE-RESOURCE-GUARD` —
//! `CR-08.grant.grant.v1`, `CR-08.grant.revoke.v1`, `CR-08.grant.expire.v1`,
//! `CR-08.grant.read.v1`, and `CR-08.grant.list.v1`.
//!
//! Guarantees:
//! - Rejects `FORUM_TOPIC` grant issuance with `409 INVALID_STATE` (`TOPIC_NAVIGATION_ONLY`).
//! - Records linked `EntryOperationRecord` readable via `CR-10.operation.read.v1`.
//! - NEVER fabricates `PRESENT` observation or lifts independent `MANUAL`/`SPAM`/`ABUSE` sanctions.
//!
//! Initial Wave 1 seam stub scaffolded by S1; S5 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    SpaceContext, SpaceOutcome,
    model::{SpacesError, SpacesState},
};
use crate::{authority::model::AuthorityState, core_ops::entry::model::EntryControlState};
use serde_json::Value;

/// Handles `CR-08.grant.grant.v1` (`AccessManage`).
pub fn handle_grant_grant(
    authority: &AuthorityState,
    entry: &mut EntryControlState,
    spaces: &mut SpacesState,
    ctx: &SpaceContext<'_>,
    req_val: &Value,
) -> Result<SpaceOutcome, SpacesError> {
    Err(SpacesError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// Handles `CR-08.grant.revoke.v1` (`AccessManage`, CAS `expected_version`).
pub fn handle_grant_revoke(
    authority: &AuthorityState,
    entry: &mut EntryControlState,
    spaces: &mut SpacesState,
    ctx: &SpaceContext<'_>,
    req_val: &Value,
) -> Result<SpaceOutcome, SpacesError> {
    Err(SpacesError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// Handles `CR-08.grant.expire.v1` (`AccessManage`, CAS `expected_version`).
pub fn handle_grant_expire(
    authority: &AuthorityState,
    entry: &mut EntryControlState,
    spaces: &mut SpacesState,
    ctx: &SpaceContext<'_>,
    req_val: &Value,
) -> Result<SpaceOutcome, SpacesError> {
    Err(SpacesError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// Handles `CR-08.grant.read.v1` (`GrantRead`, `404 NOT_FOUND` on foreign/hidden).
pub fn handle_grant_read(
    authority: &AuthorityState,
    entry: &EntryControlState,
    spaces: &SpacesState,
    ctx: &SpaceContext<'_>,
    req_val: &Value,
) -> Result<SpaceOutcome, SpacesError> {
    Err(SpacesError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// Handles `CR-08.grant.list.v1` (`GrantRead`, paged `grant_ids` + `next_cursor`).
pub fn handle_grant_list(
    authority: &AuthorityState,
    spaces: &SpacesState,
    ctx: &SpaceContext<'_>,
    req_val: &Value,
) -> Result<SpaceOutcome, SpacesError> {
    Err(SpacesError::invalid_state("NOT_IMPLEMENTED_YET"))
}

//! DEV-31 Wave 2 (S4 ownership): `FC-SPACE-INTEREST` + `FC-SPACE-RESOURCE-GUARD` —
//! `CR-03.spaces.list.v1`, `CR-03.spaces.interest.v1`, and `CR-03.spaces.projection.v1`.
//! Enforces `FORUM_TOPIC` navigation-only distinction (never private reading ACL).
//!
//! Initial Wave 1 seam stub scaffolded by S1; S4 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    SpaceContext, SpaceOutcome,
    model::{SpacesError, SpacesState},
};
use crate::{
    authority::model::AuthorityState,
    core_ops::{
        access_queue::model::AccessQueueState, entry::model::EntryControlState,
        onboarding::model::OnboardingState,
    },
};
use serde_json::Value;

/// Handles `CR-03.spaces.list.v1` (`SpaceList`).
pub fn handle_spaces_list(
    authority: &AuthorityState,
    entry: &EntryControlState,
    access_queue: &AccessQueueState,
    spaces: &SpacesState,
    ctx: &SpaceContext<'_>,
    req_val: &Value,
) -> Result<SpaceOutcome, SpacesError> {
    Err(SpacesError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// Handles `CR-03.spaces.interest.v1` (`SpaceList`, saves member interest tags).
pub fn handle_spaces_interest(
    authority: &AuthorityState,
    spaces: &mut SpacesState,
    ctx: &SpaceContext<'_>,
    req_val: &Value,
) -> Result<SpaceOutcome, SpacesError> {
    Err(SpacesError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// Handles `CR-03.spaces.projection.v1` (`SpaceList`, full read-only workspace snapshot).
#[allow(clippy::too_many_arguments)]
pub fn handle_spaces_projection(
    authority: &AuthorityState,
    onboarding: &OnboardingState,
    entry: &EntryControlState,
    access_queue: &AccessQueueState,
    spaces: &SpacesState,
    ctx: &SpaceContext<'_>,
    req_val: &Value,
) -> Result<SpaceOutcome, SpacesError> {
    Err(SpacesError::invalid_state("NOT_IMPLEMENTED_YET"))
}

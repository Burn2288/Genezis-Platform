//! DEV-31 Wave 2 (S2 ownership): `FC-SPACE-STARTER` — `CR-01.initial_spaces.publish.v1`
//! (Step-Up proof consumption, CAS `expected_version` + `expected_policy_revision`, idempotency,
//! superseding prior policy revision WITHOUT rewriting pinned prior admissions/grants) and
//! `CR-01.initial_spaces.read.v1`.
//!
//! Initial Wave 1 seam stub scaffolded by S1; S2 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    SpaceContext, SpaceOutcome,
    model::{SpacesError, SpacesState},
};
use crate::{
    authority::model::AuthorityState,
    core_ops::{
        entry::model::EntryControlState, management_ops::ManagementOpsState,
        onboarding::model::OnboardingState,
    },
    mfa::step_up::StepUpState,
};
use serde_json::Value;

/// Handles `CR-01.initial_spaces.publish.v1` (`CommunityInitialSpacesPublish` + Step-Up proof).
#[allow(clippy::too_many_arguments)]
pub fn handle_initial_spaces_publish(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    onboarding: &mut OnboardingState,
    entry: &mut EntryControlState,
    spaces: &mut SpacesState,
    ctx: &SpaceContext<'_>,
    req_val: &Value,
) -> Result<SpaceOutcome, SpacesError> {
    Err(SpacesError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// Handles `CR-01.initial_spaces.read.v1` (`CommunityInitialSpacesRead`).
#[allow(clippy::too_many_arguments)]
pub fn handle_initial_spaces_read(
    authority: &AuthorityState,
    mgmt: &ManagementOpsState,
    onboarding: &OnboardingState,
    entry: &EntryControlState,
    spaces: &SpacesState,
    ctx: &SpaceContext<'_>,
    req_val: &Value,
) -> Result<SpaceOutcome, SpacesError> {
    Err(SpacesError::invalid_state("NOT_IMPLEMENTED_YET"))
}

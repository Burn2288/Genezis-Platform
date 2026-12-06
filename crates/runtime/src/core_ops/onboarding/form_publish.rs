//! DEV-27 Wave 2 (S4 ownership): Form Publish, Immutable Version History & RulesVersion Mapping
//! (`CR-04.form.publish.v1`, `CR-04.form.versions.list.v1`).
//!
//! Initial Wave 1 compileable stub scaffolded by S1; S4 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    OnboardingContext, OnboardingOutcome,
    model::{OnboardingError, OnboardingState},
};
use crate::{
    authority::model::AuthorityState, core_ops::management_ops::ManagementOpsState,
    mfa::step_up::StepUpState,
};
use serde_json::Value;

/// Handles `CR-04.form.publish.v1` (requires `OnboardingCapability::FormPublish` +
/// `AuthorityState` `Action::FormPublish` + fresh intent-bound Step-Up proof).
pub fn handle_form_publish(
    onboarding: &mut OnboardingState,
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: &StepUpState,
    ctx: &mut OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    Err(OnboardingError::invalid_state("DEV27_WAVE2_S4_STUB"))
}

/// Handles `CR-04.form.versions.list.v1` (requires `form.configure`).
pub fn handle_form_versions_list(
    onboarding: &OnboardingState,
    ctx: &OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    Err(OnboardingError::invalid_state("DEV27_WAVE2_S4_STUB"))
}

//! DEV-27 Wave 2 (S2 ownership): Community Home & Tenant Presentation Settings
//! (`CR-01.settings.read.v1`, `CR-01.settings.update.v1`).
//!
//! Initial Wave 1 compileable stub scaffolded by S1; S2 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    OnboardingContext, OnboardingOutcome,
    model::{OnboardingError, OnboardingState},
};
use crate::{core_ops::management_ops::ManagementOpsState, mfa::step_up::StepUpState};
use serde_json::Value;

/// Handles `CR-01.settings.read.v1` (read-only settings view).
pub fn handle_settings_read(
    onboarding: &OnboardingState,
    ctx: &OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    Err(OnboardingError::invalid_state("DEV27_WAVE2_S2_STUB"))
}

/// Handles `CR-01.settings.update.v1` (requires `settings.configure` + fresh intent-bound Step-Up).
pub fn handle_settings_update(
    onboarding: &mut OnboardingState,
    mgmt: &mut ManagementOpsState,
    step_up: &StepUpState,
    ctx: &mut OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    Err(OnboardingError::invalid_state("DEV27_WAVE2_S2_STUB"))
}

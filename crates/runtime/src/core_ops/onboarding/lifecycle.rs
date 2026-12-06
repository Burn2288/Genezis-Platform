//! DEV-27 Wave 2 (S5 ownership): Onboarding Start, Idempotent Resume & Frozen Form Read
//! (`CR-04.onboarding.start.v1`, `CR-04.onboarding.resume.v1`, `CR-04.form.read.v1`).
//!
//! Initial Wave 1 compileable stub scaffolded by S1; S5 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    OnboardingContext, OnboardingOutcome,
    model::{OnboardingError, OnboardingState},
};
use serde_json::Value;

/// Handles `CR-04.onboarding.start.v1` (creates frozen attempt + atomic `AttributionTouchRecord`).
pub fn handle_onboarding_start(
    onboarding: &mut OnboardingState,
    ctx: &mut OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    Err(OnboardingError::invalid_state("DEV27_WAVE2_S5_STUB"))
}

/// Handles `CR-04.onboarding.resume.v1`.
/// MUST NEVER increment `version`, create a new `entry_generation`, or extend `expires_at`.
pub fn handle_onboarding_resume(
    onboarding: &mut OnboardingState,
    ctx: &mut OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    Err(OnboardingError::invalid_state("DEV27_WAVE2_S5_STUB"))
}

/// Handles `CR-04.form.read.v1` (reads the exact frozen `FormVersion` bound to `submission_id`).
pub fn handle_form_read(
    onboarding: &OnboardingState,
    ctx: &OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    Err(OnboardingError::invalid_state("DEV27_WAVE2_S5_STUB"))
}

//! DEV-27 Wave 2 (S3 ownership): Form Draft Save & Read-Only Preview
//! (`CR-04.form.draft.save.v1`, `CR-04.form.preview.v1`).
//!
//! Initial Wave 1 compileable stub scaffolded by S1; S3 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    OnboardingContext, OnboardingOutcome,
    model::{OnboardingError, OnboardingState},
};
use serde_json::Value;

/// Handles `CR-04.form.draft.save.v1` (`CREATE` / `UPDATE` draft versions with strict validation).
pub fn handle_form_draft_save(
    onboarding: &mut OnboardingState,
    ctx: &mut OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    Err(OnboardingError::invalid_state("DEV27_WAVE2_S3_STUB"))
}

/// Handles `CR-04.form.preview.v1` (strictly read-only preview with zero side effects).
pub fn handle_form_preview(
    onboarding: &OnboardingState,
    ctx: &OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    Err(OnboardingError::invalid_state("DEV27_WAVE2_S3_STUB"))
}

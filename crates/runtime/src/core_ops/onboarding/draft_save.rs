//! DEV-27 Wave 2 (S6 ownership): Onboarding Draft Save & Sliding 7d Expiry
//! (`CR-04.onboarding.draft.save.v1`).
//!
//! Initial Wave 1 compileable stub scaffolded by S1; S6 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    OnboardingContext, OnboardingOutcome,
    model::{OnboardingError, OnboardingState},
};
use serde_json::Value;

/// Handles `CR-04.onboarding.draft.save.v1` (owner-checked CAS draft save + `expires_at = now + 7d`).
pub fn handle_onboarding_draft_save(
    onboarding: &mut OnboardingState,
    ctx: &mut OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    Err(OnboardingError::invalid_state("DEV27_WAVE2_S6_STUB"))
}

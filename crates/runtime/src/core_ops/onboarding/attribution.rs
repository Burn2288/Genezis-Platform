//! DEV-27 Wave 2 (S8 ownership): Declared Read-Only Onboarding & Attribution Projection
//! (`CR-04.onboarding.projection.v1`).
//!
//! Initial Wave 1 compileable stub scaffolded by S1; S8 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    OnboardingContext, OnboardingOutcome,
    model::{OnboardingError, OnboardingState},
};
use crate::authority::model::AuthorityState;
use serde_json::Value;

/// Handles `CR-04.onboarding.projection.v1` (strictly read-only applicant self-projection,
/// sanitized attribution evidence summary, and form editor capability/version projection).
pub fn handle_onboarding_projection(
    onboarding: &OnboardingState,
    authority: &AuthorityState,
    ctx: &OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    Err(OnboardingError::invalid_state("DEV27_WAVE2_S8_STUB"))
}

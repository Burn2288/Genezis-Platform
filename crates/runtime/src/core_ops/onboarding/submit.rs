//! DEV-27 Wave 2 (S7 ownership): Atomic Source Submission (`INT-ONB-SOURCE-SUBMIT-v1` /
//! `CR-05.source.submit.v1`).
//!
//! Initial Wave 1 compileable stub scaffolded by S1; S7 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    OnboardingContext, OnboardingOutcome,
    model::{OnboardingError, OnboardingState},
};
use serde_json::Value;

/// Handles `CR-05.source.submit.v1` (atomic `SUBMITTED` transition + `AttributionTouch.self_report`
/// without mutating `observed_invite` / `campaign_id` / `observed_at`).
pub fn handle_source_submit(
    onboarding: &mut OnboardingState,
    ctx: &mut OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    Err(OnboardingError::invalid_state("DEV27_WAVE2_S7_STUB"))
}

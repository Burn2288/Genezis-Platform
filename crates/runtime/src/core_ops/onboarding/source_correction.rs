//! DEV-28 Wave 2 (S5 ownership): `CR-05.source.read.v1`, `CR-13.submission.correct.v1`,
//! and `CR-13.correction.read.v1` with strict `source.answer.read` vs `source.aggregate.read`
//! isolation, frozen `FormVersion` choice validation, and DEV-22 watermark synchronization.
//!
//! Initial Wave 1 compileable stub scaffolded by S1; S5 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    OnboardingContext, OnboardingOutcome,
    model::{OnboardingError, OnboardingState},
};
use crate::{authority::model::AuthorityState, privacy::model::PrivacyState};
use serde_json::Value;

/// Handles `CR-05.source.read.v1` (strictly requires `source.answer.read`; rejects deleted submissions).
pub(crate) fn handle_source_read(
    onboarding: &OnboardingState,
    privacy: &PrivacyState,
    ctx: &OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    Err(OnboardingError::invalid_state("DEV28_WAVE2_S5_STUB"))
}

/// Handles `CR-13.submission.correct.v1` (strictly requires owner `submission.self` or
/// `submission.self_or_privacy_agent`, CAS `expected_version`, frozen `FormVersion` choices,
/// and DEV-22 sealed 5-lane watermark).
pub(crate) fn handle_submission_correct(
    onboarding: &mut OnboardingState,
    privacy: &mut PrivacyState,
    authority: &AuthorityState,
    ctx: &mut OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    Err(OnboardingError::invalid_state("DEV28_WAVE2_S5_STUB"))
}

/// Handles `CR-13.correction.read.v1` (returns honest `APPLYING` + `remaining_projections`
/// until restore barrier confirms; never leaks removed answer text).
pub(crate) fn handle_correction_read(
    onboarding: &OnboardingState,
    privacy: &PrivacyState,
    ctx: &OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    Err(OnboardingError::invalid_state("DEV28_WAVE2_S5_STUB"))
}

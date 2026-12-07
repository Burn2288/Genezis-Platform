//! DEV-28 Wave 2 (S7 ownership): Live Traffic Attribution & Cohort Analytics engine
//! (`CR-05.analytics.read.v1`, `CR-04.onboarding.projection.v1` `view: "ANALYTICS"`,
//! `FIRST_ADMISSION_ATTEMPT_COHORT`, `FROZEN_FORM_VERSION_NO_INFERRED_MERGE`,
//! small-group + complement suppression `min_group_size=3`, and control cohort seeder).
//!
//! Initial Wave 1 compileable stub scaffolded by S1; S7 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    OnboardingContext, OnboardingOutcome,
    model::{OnboardingError, OnboardingState},
};
use crate::privacy::model::PrivacyState;
use serde_json::Value;

/// Handles `CR-05.analytics.read.v1` (strictly requires `source.aggregate.read`).
pub(crate) fn handle_analytics_read(
    onboarding: &OnboardingState,
    privacy: &PrivacyState,
    ctx: &OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    Err(OnboardingError::invalid_state("DEV28_WAVE2_S7_STUB"))
}

/// Handles `CR-04.onboarding.projection.v1` (`view: "ANALYTICS"`, strictly requires `source.aggregate.read`).
pub(crate) fn handle_analytics_projection(
    onboarding: &OnboardingState,
    privacy: &PrivacyState,
    ctx: &OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    Err(OnboardingError::invalid_state("DEV28_WAVE2_S7_STUB"))
}

/// Handles `POST /v2/testing/attribution-event` (`kind: "SEED_CONTROL_COHORT"`).
pub(crate) fn handle_testing_seed_control_cohort(
    onboarding: &mut OnboardingState,
    privacy: &mut PrivacyState,
    payload: &Value,
    now_secs: i64,
) -> Result<Value, OnboardingError> {
    Err(OnboardingError::invalid_state("DEV28_WAVE2_S7_STUB"))
}

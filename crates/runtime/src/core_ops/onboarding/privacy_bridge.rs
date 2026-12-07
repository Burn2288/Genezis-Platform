//! DEV-28 Wave 2 (S6 ownership): `CR-13.submission.delete.v1`, DEV-22 5-lane sealed
//! watermark (`>=37d`) & tombstone synchronization, immediate privacy read/analytics denial.
//!
//! Initial Wave 1 compileable stub scaffolded by S1; S6 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    OnboardingContext, OnboardingOutcome,
    model::{OnboardingError, OnboardingState},
};
use crate::{authority::model::AuthorityState, privacy::model::PrivacyState};
use serde_json::Value;

/// Handles `CR-13.submission.delete.v1` (`DELETION_PENDING`, sealed 5-lane watermark `>=37d`,
/// non-reidentifying tombstone, immediate hiding from reads and active analytics).
pub(crate) fn handle_submission_delete(
    onboarding: &mut OnboardingState,
    privacy: &mut PrivacyState,
    authority: &AuthorityState,
    ctx: &mut OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    Err(OnboardingError::invalid_state("DEV28_WAVE2_S6_STUB"))
}

/// Hydrates/syncs an existing `OnboardingSubmissionRecord` into `PrivacyState::submissions`.
pub(crate) fn sync_submission_to_privacy(
    onboarding: &OnboardingState,
    privacy: &mut PrivacyState,
    submission_id: &str,
    now_secs: i64,
) -> Result<(), OnboardingError> {
    let Some(sub) = onboarding.submissions.get(submission_id) else {
        return Err(OnboardingError::not_found("SUBMISSION_NOT_FOUND"));
    };
    let choice_id = sub
        .answer
        .as_ref()
        .map(|a| a.choice_id.as_str())
        .unwrap_or("UNSET");
    crate::privacy::correction::upsert_onboarding_submission_privacy(
        privacy,
        &sub.tenant_id,
        &sub.submission_id,
        &sub.subject_id,
        choice_id,
        now_secs,
    )
    .map_err(|_| OnboardingError::invalid_state("PRIVACY_SYNC_FAILED"))
}

/// Returns `true` if `submission_id` is hidden by DEV-28/DEV-22 deletion state.
pub(crate) fn is_submission_hidden_by_privacy(
    onboarding: &OnboardingState,
    privacy: &PrivacyState,
    submission_id: &str,
) -> bool {
    if onboarding.is_submission_deleted(submission_id) {
        return true;
    }
    privacy.submissions.get(submission_id).is_some_and(|s| {
        matches!(
            s.state,
            crate::privacy::model::SubmissionState::DeletionPending
                | crate::privacy::model::SubmissionState::Deleted
        )
    })
}

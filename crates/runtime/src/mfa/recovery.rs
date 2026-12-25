//! DEV-11 recovery domain. No role, session or privilege is granted here.
//!
//! The trusted integration supplies verified subjects/reviewers and database UTC.
//! Mutate a transaction-local working copy: persist it only with the existing UOW.
//! On the second approval, execute `RecoveryRevocationPlan` against ALL old
//! factors, proofs and actual Sessions, then call `issue_after_revocation` in
//! that SAME UOW. Only afterwards may reenrollment consume the authorization.
//! The crate-private seam is not an external identity/reviewer adapter.

use std::collections::BTreeMap;

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecoveryCaseState {
    PendingReview,
    Approved,
    Rejected,
    Closed,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn time(seconds: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(seconds, 0).unwrap()
    }

    #[test]
    fn two_reviewers_then_one_use_reenrollment() {
        let mut state = RecoveryState::default();
        state
            .start(
                "case".into(),
                "subject".into(),
                "aud".into(),
                "trusted-receipt".into(),
            )
            .unwrap();
        let subject = RecoveryReviewer::verified("subject".into(), "aud".into());
        let one = RecoveryReviewer::verified("one".into(), "aud".into());
        let two = RecoveryReviewer::verified("two".into(), "aud".into());
        assert_eq!(
            state.review("case", &subject, true).unwrap_err(),
            RecoveryError::IndependentReviewerRequired
        );
        assert!(state.review("case", &one, true).unwrap().is_none());
        assert_eq!(state.cases["case"].state, RecoveryCaseState::PendingReview);
        assert_eq!(
            state.review("case", &one, true).unwrap_err(),
            RecoveryError::IndependentReviewerRequired
        );
        assert!(state.authorizations.is_empty());
        let plan = state.review("case", &two, true).unwrap().unwrap();
        assert!(state.authorizations.is_empty());
        // S4 applies the plan's actual database revocations before this call.
        state
            .issue_after_revocation(plan, "auth".into(), time(100), time(400))
            .unwrap();
        let enrollment = state
            .consume_for_enrollment("auth", "subject", "aud", "enroll".into(), time(101))
            .unwrap();
        assert_eq!(enrollment.enrollment_id, "enroll");
        assert_eq!(state.cases["case"].state, RecoveryCaseState::Closed);
        assert_eq!(
            state.authorizations["auth"].state,
            RecoveryAuthorizationState::Consumed
        );
        assert_eq!(
            state.consume_for_enrollment("auth", "subject", "aud", "other".into(), time(102)),
            Err(RecoveryError::InvalidState)
        );
    }

    #[test]
    fn expiration_denies_replacement() {
        let mut state = RecoveryState::default();
        state
            .start(
                "case".into(),
                "subject".into(),
                "aud".into(),
                "trusted-receipt".into(),
            )
            .unwrap();
        state
            .review(
                "case",
                &RecoveryReviewer::verified("one".into(), "aud".into()),
                true,
            )
            .unwrap();
        let plan = state
            .review(
                "case",
                &RecoveryReviewer::verified("two".into(), "aud".into()),
                true,
            )
            .unwrap()
            .unwrap();
        state
            .issue_after_revocation(plan, "auth".into(), time(100), time(400))
            .unwrap();
        assert_eq!(
            state.consume_for_enrollment("auth", "subject", "aud", "enroll".into(), time(400)),
            Err(RecoveryError::Expired)
        );
        assert_eq!(state.authorizations["auth"].enrollment_id, None);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecoveryAuthorizationState {
    Issued,
    Consumed,
    Expired,
    Revoked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoveryError {
    NotFound,
    Duplicate,
    InvalidState,
    WrongBinding,
    IndependentReviewerRequired,
    Expired,
}

/// Created only after the integration verifies reviewer authority, current
/// session and required assurance (synthetic only in the isolated test adapter).
pub(crate) struct RecoveryReviewer {
    subject: String,
    audience: String,
}

impl RecoveryReviewer {
    pub(crate) fn verified(subject: String, audience: String) -> Self {
        Self { subject, audience }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RecoveryCase {
    pub(crate) id: String,
    pub(crate) subject: String,
    pub(crate) audience: String,
    pub(crate) provider_proof_ref: String,
    pub(crate) reviewers: Vec<String>,
    pub(crate) state: RecoveryCaseState,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RecoveryAuthorization {
    pub(crate) id: String,
    pub(crate) case_id: String,
    pub(crate) subject: String,
    pub(crate) audience: String,
    pub(crate) expires_at: DateTime<Utc>,
    pub(crate) consumed_at: Option<DateTime<Utc>>,
    pub(crate) enrollment_id: Option<String>,
    pub(crate) state: RecoveryAuthorizationState,
}

/// Non-cloneable plan, returned only by the second independent approval.
/// S4 must revoke all old factors, proofs and Sessions for this subject/audience
/// before issuing the authorization; rollback the whole UOW on any failure.
#[derive(Debug)]
pub(crate) struct RecoveryRevocationPlan {
    pub(crate) case_id: String,
    pub(crate) subject: String,
    pub(crate) audience: String,
}

/// Exact one-use reenrollment binding. Contains no restored privileges.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct RecoveryEnrollmentPlan {
    pub(crate) authorization_id: String,
    pub(crate) case_id: String,
    pub(crate) subject: String,
    pub(crate) audience: String,
    pub(crate) enrollment_id: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RecoveryState {
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    #[serde(default)]
    workflow: workflow::History,
    pub(crate) cases: BTreeMap<String, RecoveryCase>,
    pub(crate) authorizations: BTreeMap<String, RecoveryAuthorization>,
}

impl RecoveryState {
    /// provider_proof_ref must be a trusted adapter receipt for this exact
    /// claimant/case/audience, never raw caller evidence. Starting grants nothing.
    pub(crate) fn start(
        &mut self,
        case_id: String,
        subject: String,
        audience: String,
        provider_proof_ref: String,
    ) -> Result<(), RecoveryError> {
        if case_id.is_empty()
            || subject.is_empty()
            || audience.is_empty()
            || provider_proof_ref.is_empty()
        {
            return Err(RecoveryError::WrongBinding);
        }
        if self.cases.contains_key(&case_id)
            || self.cases.values().any(|case| {
                case.subject == subject
                    && case.audience == audience
                    && matches!(
                        case.state,
                        RecoveryCaseState::PendingReview | RecoveryCaseState::Approved
                    )
            })
        {
            return Err(RecoveryError::Duplicate);
        }
        self.cases.insert(
            case_id.clone(),
            RecoveryCase {
                id: case_id,
                subject,
                audience,
                provider_proof_ref,
                reviewers: Vec::new(),
                state: RecoveryCaseState::PendingReview,
            },
        );
        Ok(())
    }

    /// First approval remains pending. Second distinct approval returns the
    /// mandatory revocation plan, but does not yet issue reenrollment authority.
    pub(crate) fn review(
        &mut self,
        case_id: &str,
        reviewer: &RecoveryReviewer,
        approve: bool,
    ) -> Result<Option<RecoveryRevocationPlan>, RecoveryError> {
        let case = self.cases.get_mut(case_id).ok_or(RecoveryError::NotFound)?;
        if case.state != RecoveryCaseState::PendingReview {
            return Err(RecoveryError::InvalidState);
        }
        if reviewer.audience != case.audience {
            return Err(RecoveryError::WrongBinding);
        }
        if reviewer.subject.is_empty()
            || reviewer.subject == case.subject
            || case.reviewers.contains(&reviewer.subject)
        {
            return Err(RecoveryError::IndependentReviewerRequired);
        }
        case.reviewers.push(reviewer.subject.clone());
        if !approve {
            case.state = RecoveryCaseState::Rejected;
            return Ok(None);
        }
        if case.reviewers.len() == 2 {
            case.state = RecoveryCaseState::Approved;
            return Ok(Some(RecoveryRevocationPlan {
                case_id: case.id.clone(),
                subject: case.subject.clone(),
                audience: case.audience.clone(),
            }));
        }
        Ok(None)
    }

    /// Integration-only completion AFTER actual revocations in the same UOW.
    /// This method itself does not claim that database revocations occurred.
    pub(crate) fn issue_after_revocation(
        &mut self,
        plan: RecoveryRevocationPlan,
        authorization_id: String,
        now: DateTime<Utc>,
        expires_at: DateTime<Utc>,
    ) -> Result<(), RecoveryError> {
        let case = self
            .cases
            .get(&plan.case_id)
            .ok_or(RecoveryError::NotFound)?;
        if case.state != RecoveryCaseState::Approved || case.reviewers.len() != 2 {
            return Err(RecoveryError::InvalidState);
        }
        if case.subject != plan.subject
            || case.audience != plan.audience
            || authorization_id.is_empty()
        {
            return Err(RecoveryError::WrongBinding);
        }
        if expires_at <= now {
            return Err(RecoveryError::Expired);
        }
        let maximum_expiry = now
            .checked_add_signed(Duration::seconds(300))
            .ok_or(RecoveryError::WrongBinding)?;
        if expires_at > maximum_expiry {
            return Err(RecoveryError::WrongBinding);
        }
        if self.authorizations.contains_key(&authorization_id)
            || self
                .authorizations
                .values()
                .any(|auth| auth.case_id == plan.case_id)
        {
            return Err(RecoveryError::Duplicate);
        }
        self.authorizations.insert(
            authorization_id.clone(),
            RecoveryAuthorization {
                id: authorization_id,
                case_id: plan.case_id,
                subject: plan.subject,
                audience: plan.audience,
                expires_at,
                consumed_at: None,
                enrollment_id: None,
                state: RecoveryAuthorizationState::Issued,
            },
        );
        Ok(())
    }

    /// Consume atomically with creation of the replacement enrollment. Caller
    /// persists neither this working copy nor the enrollment on UOW failure.
    pub(crate) fn consume_for_enrollment(
        &mut self,
        authorization_id: &str,
        subject: &str,
        audience: &str,
        enrollment_id: String,
        now: DateTime<Utc>,
    ) -> Result<RecoveryEnrollmentPlan, RecoveryError> {
        let auth = self
            .authorizations
            .get_mut(authorization_id)
            .ok_or(RecoveryError::NotFound)?;
        if auth.subject != subject || auth.audience != audience || enrollment_id.is_empty() {
            return Err(RecoveryError::WrongBinding);
        }
        if auth.state != RecoveryAuthorizationState::Issued {
            return Err(RecoveryError::InvalidState);
        }
        if now >= auth.expires_at {
            auth.state = RecoveryAuthorizationState::Expired;
            return Err(RecoveryError::Expired);
        }
        let case = self
            .cases
            .get_mut(&auth.case_id)
            .ok_or(RecoveryError::NotFound)?;
        if case.state != RecoveryCaseState::Approved {
            return Err(RecoveryError::InvalidState);
        }
        auth.state = RecoveryAuthorizationState::Consumed;
        auth.consumed_at = Some(now);
        auth.enrollment_id = Some(enrollment_id.clone());
        case.state = RecoveryCaseState::Closed;
        Ok(RecoveryEnrollmentPlan {
            authorization_id: auth.id.clone(),
            case_id: auth.case_id.clone(),
            subject: auth.subject.clone(),
            audience: auth.audience.clone(),
            enrollment_id,
        })
    }
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) mod workflow;

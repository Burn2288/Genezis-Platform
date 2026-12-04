//! Trusted orchestration of the actual peer domains, only in the isolated fixture.
use super::{
    MfaState,
    factors::{self, ActorBinding, EnrollmentPurpose, InvitationBinding},
    shared::{MfaError, MfaResult, MfaTime, VerifiedActor},
};
use crate::{command_dispatch::mfa::SyntheticRoster, identity::store::IdentityUnitOfWork};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Default, Serialize, Deserialize)]
pub(crate) struct DemoState {
    seen: BTreeMap<String, ActorBinding>,
    first_admission: Option<String>,
    nomination: Option<(String, i64)>,
    invitation: Option<InvitationBinding>,
    recovery_case: Option<String>,
    recovery_authorization: Option<String>,
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Operation {
    Status,
    Nominate,
    ApproveFirst,
    BeginFirst,
    Complete {
        enrollment: String,
        challenge: String,
        credential: String,
    },
    BeginAdditional {
        factor: String,
        credential: String,
    },
    Invite,
    BeginInvited,
    StartRecovery,
    ReviewRecovery,
    BeginReplacement,
}
fn deny<T, E>(v: Result<T, E>) -> MfaResult<T> {
    v.map_err(|_| MfaError::Denied)
}
pub(crate) fn fresh(prefix: &str) -> MfaResult<String> {
    let mut bytes = [0u8; 24];
    getrandom::getrandom(&mut bytes).map_err(|_| MfaError::StorageUnavailable)?;
    Ok(format!(
        "{prefix}-{}",
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ))
}
fn physical(value: &genezis_contracts::PositiveInteger) -> MfaResult<u64> {
    let v = value.to_string();
    let (digits, exp) = v.split_once('e').ok_or(MfaError::InvalidInput)?;
    let exp: usize = exp.parse().map_err(|_| MfaError::InvalidInput)?;
    if exp > 20 || digits.len() + exp > 20 {
        return Err(MfaError::InvalidInput);
    }
    format!("{digits}{}", "0".repeat(exp))
        .parse()
        .map_err(|_| MfaError::InvalidInput)
}
pub(crate) fn factor_actor(actor: &VerifiedActor) -> MfaResult<ActorBinding> {
    deny(ActorBinding::new(
        actor.subject_id(),
        actor.session_id(),
        actor.audience(),
        physical(&actor.epochs().identity)?,
        EnrollmentPurpose::Standard,
    ))
}
fn start_output(v: factors::EnrollmentStart) -> Value {
    json!({"enrollment":v.enrollment_id,"challenge":v.challenge,"expires_at":v.expires_at})
}
async fn current(
    uow: &mut IdentityUnitOfWork,
    actor: &ActorBinding,
    now: MfaTime,
) -> MfaResult<()> {
    let row = uow
        .lock_session(&actor.session)
        .await
        .map_err(|_| MfaError::StorageUnavailable)?
        .ok_or(MfaError::Denied)?;
    let row = row.row();
    if row.state != "ACTIVE"
        || row.purpose != "STANDARD"
        || row.subject_id != actor.subject
        || row.audience != actor.audience
        || row.identity_epoch != actor.identity_epoch as i64
        || now >= row.expires_at
    {
        return Err(MfaError::Denied);
    }
    Ok(())
}
pub(crate) async fn apply(
    uow: &mut IdentityUnitOfWork,
    actor: &VerifiedActor,
    roster: &SyntheticRoster,
    state: &mut MfaState,
    operation: Operation,
    now: MfaTime,
) -> MfaResult<Value> {
    actor.ensure_current(now)?;
    let binding = factor_actor(actor)?;
    let seconds = now.timestamp();
    if !roster.participant(actor.subject_id()) && !roster.reviewer(actor.subject_id()) {
        return Err(MfaError::Denied);
    }
    state
        .demo
        .seen
        .insert(actor.subject_id().into(), binding.clone());
    match operation {
        Operation::Status => Ok(
            json!({"active_factors":state.factors.active_count(&binding),"counter":state.counter,"first_approved":state.demo.first_admission.is_some(),"invitation":state.demo.invitation.is_some(),"recovery_authorized":state.demo.recovery_authorization.is_some(),"privileges_granted":false}),
        ),
        Operation::Nominate => {
            if actor.subject_id() != roster.target || state.factors.active_count(&binding) != 0 {
                return Err(MfaError::Denied);
            }
            state.demo.nomination = Some((fresh("nomination")?, seconds + 300));
            Ok(json!({"status":"PENDING_INDEPENDENT_REVIEW"}))
        }
        Operation::ApproveFirst => {
            if !roster.reviewer(actor.subject_id()) {
                return Err(MfaError::Denied);
            }
            let target = state
                .demo
                .seen
                .get(&roster.target)
                .ok_or(MfaError::NotFound)?
                .clone();
            current(uow, &target, now).await?;
            let (id, expires) = state.demo.nomination.as_ref().ok_or(MfaError::NotFound)?;
            let permit = deny(
                state
                    .factors
                    .issue_first(&target, &binding, id, *expires, seconds),
            )?;
            state.demo.first_admission = Some(permit);
            Ok(json!({"status":"FIRST_FACTOR_APPROVED"}))
        }
        Operation::BeginFirst => {
            if actor.subject_id() != roster.target {
                return Err(MfaError::Denied);
            }
            let admission = state
                .demo
                .first_admission
                .as_deref()
                .ok_or(MfaError::Denied)?;
            Ok(start_output(deny(
                state.factors.begin(&binding, admission, None, seconds),
            )?))
        }
        Operation::Complete {
            enrollment,
            challenge,
            credential,
        } => {
            let saved = state
                .factors
                .enrollment(&enrollment)
                .ok_or(MfaError::NotFound)?;
            let mut projected = binding.clone();
            if saved.actor.purpose == EnrollmentPurpose::RecoveryRestricted {
                projected.purpose = EnrollmentPurpose::RecoveryRestricted;
            }
            let parent = state.demo.invitation.clone();
            let factor = deny(state.factors.complete(
                &projected,
                &enrollment,
                &challenge,
                &credential,
                parent.as_ref(),
                seconds,
            ))?;
            Ok(json!({"factor":factor,"privileges_granted":false}))
        }
        Operation::BeginAdditional { factor, credential } => {
            if !roster.participant(actor.subject_id()) {
                return Err(MfaError::Denied);
            }
            let proof = deny(state.factors.prove_existing(
                &binding,
                &factor,
                &credential,
                seconds,
            ))?;
            let admission = deny(state.factors.issue_additional(&binding, &proof, seconds))?;
            Ok(start_output(deny(
                state.factors.begin(&binding, &admission, None, seconds),
            )?))
        }
        Operation::Invite => {
            if !roster.reviewer(actor.subject_id()) {
                return Err(MfaError::Denied);
            }
            state.demo.invitation = Some(InvitationBinding {
                parent_id: fresh("invite")?,
                parent_version: 1,
                recipient: roster.invited.clone(),
                audience: actor.audience().into(),
                tenant: "dev10.fixture.tenant.a".into(),
                issuer: actor.subject_id().into(),
                expires_at: seconds + 300,
                active: true,
            });
            Ok(json!({"status":"INVITED_FIRST_FACTOR_ONLY","privileges_granted":false}))
        }
        Operation::BeginInvited => {
            if actor.subject_id() != roster.invited {
                return Err(MfaError::Denied);
            }
            let parent = state.demo.invitation.as_ref().ok_or(MfaError::Denied)?;
            let issuer = state
                .demo
                .seen
                .get(&parent.issuer)
                .ok_or(MfaError::Denied)?;
            current(uow, issuer, now).await?;
            let permit = deny(state.factors.issue_invited(&binding, parent, seconds))?;
            Ok(start_output(deny(state.factors.begin(
                &binding,
                &permit,
                Some(parent),
                seconds,
            ))?))
        }
        Operation::StartRecovery => {
            if actor.subject_id() != roster.target {
                return Err(MfaError::Denied);
            }
            let case = fresh("recovery")?;
            deny(state.recovery.start(
                case.clone(),
                actor.subject_id().into(),
                actor.audience().into(),
                fresh("verified-provider-entry")?,
            ))?;
            state.demo.recovery_case = Some(case);
            Ok(json!({"status":"PENDING_TWO_REVIEWERS"}))
        }
        Operation::ReviewRecovery => {
            if !roster.reviewer(actor.subject_id()) {
                return Err(MfaError::Denied);
            }
            let case = state
                .demo
                .recovery_case
                .as_deref()
                .ok_or(MfaError::NotFound)?;
            let reviewer = super::recovery::RecoveryReviewer::verified(
                actor.subject_id().into(),
                actor.audience().into(),
            );
            let plan = deny(state.recovery.review(case, &reviewer, true))?;
            if let Some(plan) = plan {
                // Lock/current-check the first independent reviewer too.
                let case_data = state.recovery.cases.get(case).ok_or(MfaError::Denied)?;
                for id in &case_data.reviewers {
                    let reviewer = state.demo.seen.get(id).ok_or(MfaError::Denied)?;
                    current(uow, reviewer, now).await?;
                }
                state.factors.revoke_subject(&plan.subject);
                for proof in state
                    .step_up
                    .proofs
                    .values_mut()
                    .filter(|p| p.intent.actor.subject_id == plan.subject)
                {
                    proof.state = super::step_up::ProofStatus::Revoked;
                }
                for approval in state
                    .step_up
                    .approvals
                    .values_mut()
                    .filter(|p| p.intent.actor.subject_id == plan.subject)
                {
                    approval.state = super::step_up::ApprovalStatus::Revoked;
                }
                let revoked =
                    super::store::revoke_sessions(uow, &plan.subject, &plan.audience).await?;
                let auth = fresh("recovery-authority")?;
                deny(state.recovery.issue_after_revocation(
                    plan,
                    auth.clone(),
                    now,
                    now + chrono::Duration::seconds(300),
                ))?;
                state.demo.recovery_authorization = Some(auth);
                Ok(
                    json!({"status":"OLD_AUTHORITY_REVOKED","revoked_sessions":revoked,"next":"LOGIN_AGAIN_THEN_REPLACEMENT"}),
                )
            } else {
                Ok(json!({"status":"ONE_REVIEW_PENDING_SECOND"}))
            }
        }
        Operation::BeginReplacement => {
            if actor.subject_id() != roster.target {
                return Err(MfaError::Denied);
            }
            let auth = state
                .demo
                .recovery_authorization
                .as_deref()
                .ok_or(MfaError::Denied)?;
            let record = state
                .recovery
                .authorizations
                .get(auth)
                .ok_or(MfaError::Denied)?
                .clone();
            let case = state
                .recovery
                .cases
                .get(&record.case_id)
                .ok_or(MfaError::Denied)?;
            let one = state
                .demo
                .seen
                .get(&case.reviewers[0])
                .ok_or(MfaError::Denied)?
                .clone();
            let two = state
                .demo
                .seen
                .get(&case.reviewers[1])
                .ok_or(MfaError::Denied)?
                .clone();
            current(uow, &one, now).await?;
            current(uow, &two, now).await?;
            let marker = fresh("replacement-enrollment")?;
            deny(state.recovery.consume_for_enrollment(
                auth,
                actor.subject_id(),
                actor.audience(),
                marker,
                now,
            ))?;
            let mut recovery_actor = binding;
            recovery_actor.purpose = EnrollmentPurpose::RecoveryRestricted;
            let permit = deny(state.factors.issue_recovery(
                &recovery_actor,
                auth,
                [&one, &two],
                record.expires_at.timestamp(),
                seconds,
            ))?;
            Ok(start_output(deny(state.factors.begin(
                &recovery_actor,
                &permit,
                None,
                seconds,
            ))?))
        }
    }
}

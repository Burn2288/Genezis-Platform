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
    first_admission: BTreeMap<String, String>,
    nomination: Option<(String, String, i64)>,
    invitation: Option<InvitationBinding>,
    recovery_case: Option<String>,
    recovery_authorization: Option<String>,
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Operation {
    Authority { command: crate::authority::service::Operation },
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
    PrepareAction,
    CompleteStep {
        challenge: String,
        factor: String,
        credential: String,
    },
    ApproveAction {
        approval: String,
        factor: String,
        credential: String,
    },
    Mutate {
        proof: Option<String>,
        approval: Option<String>,
    },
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
/// Stored approval metadata is only a snapshot. Recheck locked primary rows
/// against its epochs and the authenticated caller's current same-audience source.
async fn current_approver(
    uow: &mut IdentityUnitOfWork,
    approved: &super::step_up::ActorBinding,
    caller: &VerifiedActor,
) -> MfaResult<MfaTime> {
    use super::step_up::IntentScope;
    use crate::identity::principal::positive_to_pg_i64;
    if !caller.matches_uow(uow)
        || approved.audience != caller.audience()
        || approved.subject_id == caller.subject_id()
        || approved.epochs.membership.is_some()
        || approved.epochs.binding != caller.epochs().binding
    {
        return Err(MfaError::Denied);
    }
    let subject = approved.subject_id.clone();
    let identity = uow.mfa_kernel().run(move |conn| Box::pin(async move {
        sqlx::query_as::<_, (String, i64)>(
            "SELECT state,identity_epoch FROM dev10_identity.internal_identity WHERE id=$1 FOR UPDATE"
        ).bind(subject).fetch_optional(conn).await
    })).await.map_err(|_| MfaError::StorageUnavailable)?.ok_or(MfaError::Denied)?;
    let locked = uow
        .lock_session(&approved.session_id)
        .await
        .map_err(|_| MfaError::StorageUnavailable)?
        .ok_or(MfaError::Denied)?;
    let row = locked.row();
    let now = uow
        .db_utc()
        .await
        .map_err(|_| MfaError::StorageUnavailable)?
        .value();
    let identity_epoch = deny(positive_to_pg_i64(&approved.epochs.identity))?;
    let session_epoch = deny(positive_to_pg_i64(&approved.epochs.session))?;
    let binding_epoch = approved
        .epochs
        .binding
        .as_ref()
        .map(positive_to_pg_i64)
        .transpose()
        .map_err(|_| MfaError::Denied)?;
    let scope_matches = match &approved.scope {
        IntentScope::Tenant { tenant_id } => {
            row.scope_kind == "TENANT" && row.tenant_id.as_deref() == Some(tenant_id.as_str())
        }
        IntentScope::GlobalOwner { owner_subject_id } => {
            row.scope_kind == "GLOBAL_OWNER"
                && row.global_owner_id.as_deref() == Some(owner_subject_id.as_str())
        }
    };
    if identity.0 != "ESTABLISHED"
        || identity.1 != identity_epoch
        || row.state != "ACTIVE"
        || row.purpose != "STANDARD"
        || row.subject_id != approved.subject_id
        || row.audience != approved.audience
        || row.identity_epoch != identity_epoch
        || row.privacy_epoch != identity_epoch
        || row.session_epoch != session_epoch
        || row.binding_epoch != binding_epoch
        || !scope_matches
        || now >= row.expires_at
        || now >= row.hard_expires_at
        || now
            .signed_duration_since(row.last_activity_at)
            .num_seconds()
            >= row.inactivity_seconds
    {
        return Err(MfaError::Denied);
    }
    Ok(now)
}
pub(crate) async fn apply(
    uow: &mut IdentityUnitOfWork,
    actor: &VerifiedActor,
    roster: &SyntheticRoster,
    step_actor: &super::step_up::ActorBinding,
    peer: Option<&VerifiedActor>,
    state: &mut MfaState,
    operation: Operation,
    now: MfaTime,
    receipt_id: &str,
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
        Operation::Authority {command} => crate::authority::service::apply(uow,actor,roster,step_actor,peer,state,command,now,receipt_id).await,
        Operation::Status => Ok(
            json!({"active_factors":state.factors.active_count(&binding),"counter":state.counter,"first_approved":state.demo.first_admission.contains_key(actor.subject_id()),"invitation":state.demo.invitation.is_some(),"recovery_authorized":state.demo.recovery_authorization.is_some(),"privileges_granted":false}),
        ),
        Operation::Nominate => {
            if actor.subject_id() == roster.invited || state.factors.active_count(&binding) != 0 {
                return Err(MfaError::Denied);
            }
            state.demo.nomination = Some((
                actor.subject_id().into(),
                fresh("nomination")?,
                seconds + 300,
            ));
            Ok(json!({"status":"PENDING_INDEPENDENT_REVIEW"}))
        }
        Operation::ApproveFirst => {
            if !roster.reviewer(actor.subject_id()) {
                return Err(MfaError::Denied);
            }
            let (target_id, id, expires) =
                state.demo.nomination.as_ref().ok_or(MfaError::NotFound)?;
            let target = state
                .demo
                .seen
                .get(target_id)
                .ok_or(MfaError::NotFound)?
                .clone();
            current(uow, &target, now).await?;
            let permit = deny(
                state
                    .factors
                    .issue_first(&target, &binding, id, *expires, seconds),
            )?;
            state
                .demo
                .first_admission
                .insert(target.subject.clone(), permit);
            Ok(json!({"status":"FIRST_FACTOR_APPROVED"}))
        }
        Operation::BeginFirst => {
            let admission = state
                .demo
                .first_admission
                .get(actor.subject_id())
                .map(String::as_str)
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
        Operation::PrepareAction => {
            if actor.subject_id() != roster.target {
                return Err(MfaError::Denied);
            }
            let reviewer = peer.ok_or(MfaError::Denied)?;
            if !roster.reviewer(reviewer.subject_id()) || !reviewer.matches_uow(uow) {
                return Err(MfaError::Denied);
            }
            reviewer.ensure_current(now)?;
            let intent = counter_intent(step_actor, state.counter)?;
            let until = actor.not_after().min(reviewer.not_after());
            let confirmation = state
                .step_up
                .confirm_action(actor, intent.clone(), until, now)?;
            let challenge = state
                .step_up
                .begin(actor, &confirmation.id, &intent, until, now)?;
            let approval = state
                .step_up
                .request_approval(actor, reviewer, &intent, until, now)?;
            Ok(
                json!({"challenge":challenge.id,"approval":approval.id,"expected_version":state.counter+1}),
            )
        }
        Operation::CompleteStep {
            challenge,
            factor,
            credential,
        } => {
            let intent = counter_intent(step_actor, state.counter)?;
            let proof = state.step_up.issue_proof(
                actor,
                &intent,
                &state.factors,
                &challenge,
                &factor,
                &credential,
                actor.not_after(),
                now,
            )?;
            Ok(json!({"proof":proof.id}))
        }
        Operation::ApproveAction {
            approval,
            factor,
            credential,
        } => {
            if !roster.reviewer(actor.subject_id()) {
                return Err(MfaError::Denied);
            }
            let approval = state.step_up.decide_approval(
                actor,
                step_actor,
                &state.factors,
                &approval,
                &factor,
                &credential,
                true,
                actor.not_after(),
                now,
            )?;
            Ok(json!({"approval":approval.id,"status":"APPROVED"}))
        }
        Operation::Mutate { proof, approval } => {
            if actor.subject_id() != roster.target {
                return Err(MfaError::Denied);
            }
            let approved = state
                .step_up
                .approvals
                .get(approval.as_deref().ok_or(MfaError::Denied)?)
                .and_then(|record| record.approved_by.as_ref())
                .ok_or(MfaError::Denied)?;
            if !roster.reviewer(&approved.subject_id) {
                return Err(MfaError::Denied);
            }
            let now = current_approver(uow, approved, actor).await?;
            let intent = counter_intent(step_actor, state.counter)?;
            let consumed = state.step_up.consume_for_mutation(
                actor,
                &intent,
                &state.factors,
                proof.as_deref(),
                approval.as_deref(),
                receipt_id,
                now,
            )?;
            if consumed.mutation_receipt_id != receipt_id || consumed.intent != intent {
                return Err(MfaError::Denied);
            }
            state.counter = state.counter.checked_add(1).ok_or(MfaError::Conflict)?;
            Ok(json!({"status":"MUTATED","counter":state.counter,"proof_consumed":true}))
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
            let mut recovery_actor = binding;
            recovery_actor.purpose = EnrollmentPurpose::RecoveryRestricted;
            let permit = deny(state.factors.issue_recovery(
                &recovery_actor,
                auth,
                [&one, &two],
                record.expires_at.timestamp(),
                seconds,
            ))?;
            let start = deny(state.factors.begin(&recovery_actor, &permit, None, seconds))?;
            deny(state.recovery.consume_for_enrollment(
                auth,
                actor.subject_id(),
                actor.audience(),
                start.enrollment_id.clone(),
                now,
            ))?;
            Ok(start_output(start))
        }
    }
}

fn counter_intent(
    actor: &super::step_up::ActorBinding,
    counter: u64,
) -> MfaResult<super::step_up::IntentBinding> {
    let version = counter
        .checked_add(1)
        .ok_or(MfaError::Conflict)?
        .to_string()
        .parse()
        .map_err(|_| MfaError::InvalidInput)?;
    super::step_up::IntentBinding::new(
        actor.clone(),
        "dev11.counter.increment",
        "isolated-protected-counter",
        version,
        b"increment:1",
    )
}

//! FT only. The caller holds the MFA lock and rolls back on any error.
//! Existing FT possession credentials are not WebAuthn attestations.
use super::*;
use crate::{
    core_ops::{ft_connection, ft_projects, management_ops::ManagementError},
    identity::{
        session::SessionPurpose,
        store::{DbUtc, IdentityUnitOfWork},
    },
    mfa::{
        MfaState,
        shared::VerifiedActor,
        step_up::{ActorBinding as StepActor, ApprovalStatus, IntentBinding, ProofStatus},
    },
};
use serde_json::{Value, json};

pub(crate) const BEGIN: &str = "CR-14.assurance.factor.enrollment.begin.v1";
pub(crate) const REVOKE: &str = "CR-14.assurance.factor.revoke.v1";
use FactorError::{Conflict, Denied, InvalidInput};

// Only self-owned factor selectors. This is not an enrollment or revocation
// capability and never returns credential material.
pub(crate) fn transfer_factors(
    state: &MfaState,
    a: &VerifiedActor,
    u: &IdentityUnitOfWork,
    c: &DbUtc,
    project: &str,
) -> Result<Value> {
    if !a.matches_uow(u) || !u.matches_binding(c.binding())
        || a.purpose() != SessionPurpose::Standard || a.tenant_id() != Some(project)
        || a.bootstrap_nomination_id().is_some()
        || !ft_projects::is_personal_project(state, project)
        || !state.authority.membership(project, a.subject_id())
            .is_some_and(|m| m.status == crate::authority::model::Status::Active)
    { return Err(Denied); }
    a.ensure_current(c.value()).map_err(|_| Denied)?;
    let epoch = crate::identity::principal::positive_to_pg_i64(&a.epochs().identity).map_err(|_| Denied)?;
    let who = ActorBinding::new(a.subject_id(), a.session_id(), a.audience(), epoch as u64,
        EnrollmentPurpose::Standard)?;
    let factors = state.factors.factors.values()
        .filter(|f| state.factors.owned(&who, &f.id).is_ok())
        .map(|f| json!({"factor_id":f.id,"version":1})).collect::<Vec<_>>();
    Ok(json!({"project_id":project,"factors":factors}))
}

fn owner(
    state: &MfaState,
    a: &VerifiedActor,
    u: &IdentityUnitOfWork,
    c: &DbUtc,
    project: &str,
) -> Result<ActorBinding> {
    if !a.matches_uow(u)
        || !u.matches_binding(c.binding())
        || a.purpose() != SessionPurpose::Standard
        || a.tenant_id() != Some(project)
        || a.bootstrap_nomination_id().is_some()
    {
        return Err(Denied);
    }
    a.ensure_current(c.value()).map_err(|_| Denied)?;
    ft_projects::verify_personal(
        state,
        a.subject_id(),
        project,
        a.audience(),
        c.value().timestamp(),
    )
    .map_err(|_| Denied)?;
    let epoch =
        crate::identity::principal::positive_to_pg_i64(&a.epochs().identity).map_err(|_| Denied)?;
    ActorBinding::new(
        a.subject_id(),
        a.session_id(),
        a.audience(),
        epoch as u64,
        EnrollmentPurpose::Standard,
    )
}

impl FactorState {
    fn owned(&self, a: &ActorBinding, target: &str) -> Result<()> {
        let f = self.factor(target).ok_or(Denied)?;
        if a.purpose != EnrollmentPurpose::Standard
            || f.subject != a.subject
            || f.audience != a.audience
            || f.status != FactorStatus::Active
        {
            return Err(Denied);
        }
        Ok(())
    }
    pub(super) fn revoke_one(
        &mut self,
        a: &ActorBinding,
        target: &str,
        other: &str,
        version: u64,
        credential: &str,
    ) -> Result<()> {
        self.owned(a, target)?;
        if version != 1 {
            return Err(Conflict);
        }
        if self.active_count(a) < 2 || other == target {
            return Err(Denied);
        }
        self.verify_credential(a, other, credential)?;
        self.factors.get_mut(target).ok_or(Denied)?.status = FactorStatus::Revoked;
        self.proofs.retain(|_, p| p.factor_id != target);
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    project_id: String,
    request_id: String,
    expected_version: u64,
    confirming_factor: String,
    input: Value,
}
fn prepare(
    state: &MfaState,
    a: &VerifiedActor,
    u: &IdentityUnitOfWork,
    c: &DbUtc,
    cmd: &str,
    raw: &Value,
) -> Result<(IntentBinding, Request, ActorBinding)> {
    let r: Request = serde_json::from_value(raw.clone()).map_err(|_| InvalidInput)?;
    let who = owner(state, a, u, c, &r.project_id)?;
    id(&r.request_id)?;
    state.factors.owned(&who, &r.confirming_factor)?;
    // Active factors are immutable v1. Their only transition is REVOKED v2.
    if r.expected_version != 1 {
        return Err(Conflict);
    }
    let target = match cmd {
        BEGIN
            if r.input == json!({"admission":{"kind":"ADDITIONAL"},"factor_kind":"STRONG_MFA"}) =>
        {
            &r.confirming_factor
        }
        REVOKE => {
            let target = r.input["factor_id"].as_str().ok_or(InvalidInput)?;
            if r.input.as_object().map(|v| v.len()) != Some(2)
                || !matches!(
                    r.input["reason"].as_str(),
                    Some("LOST" | "COMPROMISED" | "REPLACED")
                )
            {
                return Err(InvalidInput);
            }
            state.factors.owned(&who, target)?;
            if target == r.confirming_factor {
                return Err(Denied);
            }
            target
        }
        _ => return Err(InvalidInput),
    };
    let intent = IntentBinding::new(
        StepActor::from_actor(a).map_err(|_| Denied)?,
        cmd,
        target,
        "1".parse().map_err(|_| InvalidInput)?,
        &serde_json::to_vec(raw).map_err(|_| InvalidInput)?,
    )
    .map_err(|_| Denied)?;
    Ok((intent, r, who))
}

// FT.connection must reject first-time device pinning for both commands.
pub(crate) fn intent(
    state: &MfaState,
    a: &VerifiedActor,
    u: &IdentityUnitOfWork,
    c: &DbUtc,
    cmd: &str,
    raw: &Value,
) -> std::result::Result<(IntentBinding, String), ManagementError> {
    prepare(state, a, u, c, cmd, raw)
        .map(|(i, r, _)| (i, r.project_id))
        .map_err(|_| ManagementError::forbidden("FACTOR_DENIED"))
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Command {
    FactorList {
        project_id: String,
    },
    FactorApply {
        command_id: String,
        request: Value,
        proof_id: String,
        credential: String,
    },
    FactorComplete {
        project_id: String,
        enrollment_id: String,
        challenge_response: String,
        credential: String,
    },
}

pub(crate) fn execute(
    state: &mut MfaState,
    a: &VerifiedActor,
    u: &IdentityUnitOfWork,
    c: &DbUtc,
    raw: &[u8],
) -> Result<Value> {
    let now = c.value().timestamp();
    match serde_json::from_slice(raw).map_err(|_| InvalidInput)? {
        Command::FactorList { project_id } => {
            let who = owner(state, a, u, c, &project_id)?;
            let factors = state
                .factors
                .factors
                .values()
                .filter(|f| state.factors.owned(&who, &f.id).is_ok())
                .map(|f| json!({"factor_id":f.id,"version":1}))
                .collect::<Vec<_>>();
            Ok(json!({"project_id":project_id,"factors":factors}))
        }
        Command::FactorApply {
            command_id,
            request,
            proof_id,
            credential,
        } => {
            let (intent, r, who) = prepare(state, a, u, c, &command_id, &request)?;
            ft_connection::consume(state, a, &intent, &proof_id, now).map_err(|_| Denied)?;
            if command_id == BEGIN {
                let proof =
                    state
                        .factors
                        .prove_existing(&who, &r.confirming_factor, &credential, now)?;
                let permit = state.factors.issue_additional(&who, &proof, now)?;
                let start = state.factors.begin(&who, &permit, None, now)?;
                state
                    .factors
                    .enrollments
                    .get_mut(&start.enrollment_id)
                    .ok_or(Denied)?
                    .ft_project = Some(r.project_id);
                return Ok(
                    json!({"request_id":r.request_id,"state":"PENDING","version":1,"enrollment_id":start.enrollment_id,"challenge":start.challenge,"expires_at":start.expires_at}),
                );
            }
            let target = &intent.target_id;
            state.factors.revoke_one(
                &who,
                target,
                &r.confirming_factor,
                r.expected_version,
                &credential,
            )?;
            for p in state
                .step_up
                .proofs
                .values_mut()
                .filter(|p| p.factor_id == *target && p.state == ProofStatus::Active)
            {
                p.state = ProofStatus::Revoked;
            }
            for row in state.step_up.approvals.values_mut().filter(|v| {
                v.approver_factor_id.as_ref() == Some(target) && v.state == ApprovalStatus::Approved
            }) {
                row.state = ApprovalStatus::Revoked;
            }
            Ok(
                json!({"request_id":r.request_id,"reference_id":target,"state":"REVOKED","version":2}),
            )
        }
        Command::FactorComplete {
            project_id,
            enrollment_id,
            challenge_response,
            credential,
        } => {
            let who = owner(state, a, u, c, &project_id)?;
            let enrollment = state.factors.enrollment(&enrollment_id).ok_or(Denied)?;
            let admission = state
                .factors
                .admission(&enrollment.admission_id)
                .ok_or(Denied)?;
            if enrollment.ft_project.as_ref() != Some(&project_id)
                || enrollment.actor != who
                || admission.kind != AdmissionKind::Additional
                || state.factors.factors.values().any(|f| {
                    f.subject == who.subject
                        && f.audience == who.audience
                        && equal(&f.credential_digest, &digest(&f.id, &credential))
                })
            {
                return Err(Denied);
            }
            let factor = state.factors.complete(
                &who,
                &enrollment_id,
                &challenge_response,
                &credential,
                None,
                now,
            )?;
            Ok(
                json!({"enrollment_id":enrollment_id,"reference_id":factor,"state":"ACTIVE","version":1,"enrollment_version":2}),
            )
        }
    }
}

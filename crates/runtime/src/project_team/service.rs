//! Trusted current workflow orchestration. No pre-created project/team or role flag.
use super::{
    authority_bridge,
    model::*,
    project,
    shared::{ProjectSessionAdmission, VerifiedNomination},
    team::{self, TeamMutation, TeamPlan},
};
use crate::{
    authority::{
        grants::{GrantMutation, GrantPlan},
        model::{Action, Scope},
    },
    command_dispatch::{mfa::SyntheticRoster, project_team::Nominations},
    identity::{
        session::SessionPurpose,
        store::{IdentityUnitOfWork, LockedSessionRows},
    },
    mfa::{
        factors::{ActorBinding as FactorActor, EnrollmentPurpose, InvitationBinding},
        shared::{MfaError, MfaResult, MfaTime, VerifiedActor},
        step_up::{ActorBinding, IntentBinding, ProofStatus},
        store::LockedMfa,
    },
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Request {
    ProjectTeam { command: Operation },
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(tag = "domain", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Mutation {
    Team { mutation: TeamMutation },
    Individual { mutation: GrantMutation },
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Operation {
    ControlEnroll {
        credential: String,
    },
    Create {
        name: String,
    },
    ReviewFirst {
        project_id: String,
    },
    BeginFirst {
        project_id: String,
    },
    CompleteFactor {
        enrollment: String,
        challenge: String,
        credential: String,
    },
    PrepareOwner {
        project_id: String,
        enrollment: String,
    },
    ProveOwner {
        project_id: String,
        enrollment: String,
        challenge: String,
        factor: String,
        credential: String,
    },
    Approve {
        approval: String,
        factor: String,
        credential: String,
    },
    ActivateOwner {
        project_id: String,
        enrollment: String,
        proof: Option<String>,
        approval: Option<String>,
    },
    BeginInvited {
        invitation_id: String,
        expected_version: u64,
    },
    Prepare {
        mutation: Mutation,
    },
    Prove {
        challenge: String,
        factor: String,
        credential: String,
    },
    Mutate {
        mutation: Mutation,
        proof: Option<String>,
        approval: Option<String>,
    },
    Team {
        project_id: String,
    },
    Act {
        action: Action,
        scope: Scope,
    },
    Status,
}
#[derive(Clone, Serialize, Deserialize)]
struct Pending {
    mutation: Mutation,
    intent: IntentBinding,
    scope: Scope,
    team_version: u64,
    authority_version: u64,
    reviewer: String,
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub(crate) struct DemoState {
    first_admissions: BTreeMap<String, String>,
    enrollment_invites: BTreeMap<String, (String, u64)>,
    invitation_approvals: BTreeMap<String, String>,
    pending: BTreeMap<String, Pending>,
}
pub(crate) struct Outcome {
    pub(crate) detail: Value,
    pub(crate) transition: Option<ProjectSessionAdmission>,
}
fn deny<T, E>(v: Result<T, E>) -> MfaResult<T> {
    v.map_err(|_| MfaError::Denied)
}
fn factor_actor(actor: &VerifiedActor) -> MfaResult<FactorActor> {
    let epoch = deny(crate::identity::principal::positive_to_pg_i64(
        &actor.epochs().identity,
    ))?;
    deny(FactorActor::new(
        actor.subject_id(),
        actor.session_id(),
        actor.audience(),
        epoch as u64,
        if actor.purpose() == SessionPurpose::BootstrapRestricted {
            EnrollmentPurpose::BootstrapRestricted
        } else {
            EnrollmentPurpose::Standard
        },
    ))
}
fn projection(actor: &VerifiedActor) -> MfaResult<ActorBinding> {
    if actor.purpose() == SessionPurpose::BootstrapRestricted {
        ActorBinding::project_restricted(actor)
    } else {
        ActorBinding::from_actor(actor)
    }
}
fn nomination(
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    nominations: &Nominations,
    now: MfaTime,
) -> MfaResult<VerifiedNomination> {
    VerifiedNomination::from_current(
        actor,
        uow,
        nominations
            .get(actor.subject_id())
            .ok_or(MfaError::Denied)?
            .clone(),
        now,
    )
}
fn current_reviewer(
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    roster: &SyntheticRoster,
    nominations: &Nominations,
    state: &crate::mfa::MfaState,
    scope: &Scope,
    now: MfaTime,
) -> MfaResult<()> {
    if actor.purpose() == SessionPurpose::BootstrapRestricted {
        // Explicit synthetic independent-control profile, no tenant membership/grant.
        if actor.subject_id() != roster.invited {
            return Err(MfaError::Denied);
        }
        nomination(actor, uow, nominations, now)?;
        Ok(())
    } else {
        deny(authority_bridge::authorize_action(
            &state.authority,
            actor,
            uow,
            Action::CapabilityDelegate,
            scope,
            now,
        ))
        .map(|_| ())
    }
}
fn match_approved(
    state: &crate::mfa::MfaState,
    approval: Option<&str>,
    reviewer: &VerifiedActor,
) -> MfaResult<()> {
    let row = state
        .step_up
        .approvals
        .get(approval.ok_or(MfaError::Denied)?)
        .ok_or(MfaError::Denied)?;
    if row.approved_by.as_ref() != Some(&projection(reviewer)?) {
        return Err(MfaError::Denied);
    }
    Ok(())
}
async fn parent<'a>(
    state: &'a crate::mfa::MfaState,
    actor: &VerifiedActor,
    uow: &mut IdentityUnitOfWork,
    nominations: &Nominations,
    roster: &SyntheticRoster,
    id: &str,
    version: u64,
    now: MfaTime,
) -> MfaResult<InvitationBinding> {
    let invitation = deny(team::invitation_for_enrollment(
        &state.project_team,
        &state.authority,
        actor,
        uow,
        id,
        version,
        now,
    ))?;
    let approval_id = state
        .project_team_demo
        .invitation_approvals
        .get(id)
        .ok_or(MfaError::Denied)?;
    let approval = state
        .step_up
        .approvals
        .get(approval_id)
        .ok_or(MfaError::Denied)?;
    if approval.state != crate::mfa::step_up::ApprovalStatus::Approved || now >= approval.expires_at
    {
        return Err(MfaError::Denied);
    }
    if approval.intent.actor.subject_id != invitation.issuer_subject_id {
        return Err(MfaError::Denied);
    }
    let by = approval.approved_by.as_ref().ok_or(MfaError::Denied)?;
    let factor = state
        .factors
        .factor(
            approval
                .approver_factor_id
                .as_deref()
                .ok_or(MfaError::Denied)?,
        )
        .ok_or(MfaError::Denied)?;
    if factor.status != crate::mfa::factors::FactorStatus::Active
        || factor.subject != by.subject_id
        || factor.audience != by.audience
    {
        return Err(MfaError::Denied);
    }
    let subject = by.subject_id.clone();
    let identity=uow.mfa_kernel().run(move|conn|Box::pin(async move{
        sqlx::query_as::<_,(String,i64)>("SELECT state,identity_epoch FROM dev10_identity.internal_identity WHERE id=$1 FOR UPDATE").bind(subject).fetch_optional(conn).await
    })).await.map_err(|_|MfaError::StorageUnavailable)?.ok_or(MfaError::Denied)?;
    let session = uow
        .lock_session(&by.session_id)
        .await
        .map_err(|_| MfaError::StorageUnavailable)?
        .ok_or(MfaError::Denied)?;
    let row = session.row();
    let fresh = uow
        .db_utc()
        .await
        .map_err(|_| MfaError::StorageUnavailable)?
        .value();
    let epoch = deny(crate::identity::principal::positive_to_pg_i64(
        &by.epochs.identity,
    ))?;
    let session_epoch = deny(crate::identity::principal::positive_to_pg_i64(
        &by.epochs.session,
    ))?;
    let binding_epoch = by
        .epochs
        .binding
        .as_ref()
        .map(crate::identity::principal::positive_to_pg_i64)
        .transpose()
        .map_err(|_| MfaError::Denied)?;
    if identity.0 != "ESTABLISHED"
        || identity.1 != epoch
        || row.subject_id != by.subject_id
        || row.audience != by.audience
        || row.identity_epoch != epoch
        || row.privacy_epoch != epoch
        || row.session_epoch != session_epoch
        || row.binding_epoch != binding_epoch
        || fresh >= row.expires_at
        || fresh >= row.hard_expires_at
        || fresh >= approval.expires_at
        || fresh.timestamp() >= invitation.expires_at
    {
        return Err(MfaError::Denied);
    }
    if row.state == "BOOTSTRAP" && row.purpose == "BOOTSTRAP_RESTRICTED" {
        let source = nominations.get(&by.subject_id).ok_or(MfaError::Denied)?;
        if by.subject_id != roster.invited
            || source.ensure_current(fresh).is_err()
            || row.bootstrap_nomination_id.as_deref() != Some(source.nomination_id())
            || approval.intent.project_control_nomination_id.as_deref()
                != Some(source.nomination_id())
        {
            return Err(MfaError::Denied);
        }
    } else if row.state == "ACTIVE" && row.purpose == "STANDARD" {
        let member = state
            .authority
            .membership(&invitation.project_id, &by.subject_id)
            .ok_or(MfaError::Denied)?;
        deny(crate::authority::policy::authorize_member(
            &state.authority,
            &by.subject_id,
            member.role,
            Action::CapabilityDelegate,
            &invitation.scope,
            fresh.timestamp(),
        ))?;
    } else {
        return Err(MfaError::Denied);
    }
    Ok(InvitationBinding {
        parent_id: invitation.id.clone(),
        parent_version: invitation.version,
        recipient: invitation.recipient_subject_id.clone(),
        audience: invitation.audience.clone(),
        tenant: invitation.project_id.clone(),
        issuer: invitation.issuer_subject_id.clone(),
        expires_at: invitation.expires_at.min(approval.expires_at.timestamp()),
        active: true,
    })
}
enum Plan {
    Team(TeamPlan),
    Individual(GrantPlan),
}
impl Plan {
    fn scope(&self) -> &Scope {
        match self {
            Self::Team(p) => p.scope(),
            Self::Individual(p) => p.scope(),
        }
    }
    fn action(&self) -> &str {
        match self {
            Self::Team(p) => p.action(),
            Self::Individual(p) => p.action().as_str(),
        }
    }
    fn target(&self) -> &str {
        match self {
            Self::Team(p) => p.target_id(),
            Self::Individual(p) => p.target_id(),
        }
    }
    fn version(&self) -> u64 {
        match self {
            Self::Team(p) => p.target_version(),
            Self::Individual(p) => p.target_version(),
        }
    }
    fn payload(&self) -> MfaResult<Vec<u8>> {
        match self {
            Self::Team(p) => deny(p.intent_payload()),
            Self::Individual(p) => deny(p.intent_payload()),
        }
    }
}
fn plan(
    state: &crate::mfa::MfaState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    request: &Mutation,
    now: MfaTime,
) -> MfaResult<Plan> {
    match request {
        Mutation::Team { mutation } => deny(team::plan_mutation(
            &state.project_team,
            &state.authority,
            actor,
            uow,
            mutation.clone(),
            now,
        ))
        .map(Plan::Team),
        Mutation::Individual { mutation } => deny(authority_bridge::plan_individual(
            &state.authority,
            actor,
            uow,
            mutation.clone(),
            now,
        ))
        .map(Plan::Individual),
    }
}
fn intent(
    state: &crate::mfa::MfaState,
    actor: &VerifiedActor,
    p: &Plan,
    control: Option<String>,
    now: MfaTime,
) -> MfaResult<IntentBinding> {
    let version = p
        .version()
        .to_string()
        .parse()
        .map_err(|_| MfaError::InvalidInput)?;
    let payload = p.payload()?;
    let mut intent = if p.action() == "invitation.accept" {
        let invitation = state
            .project_team
            .invitations
            .get(p.target())
            .ok_or(MfaError::Denied)?;
        IntentBinding::invitation_accept(actor, invitation, version, &payload, now)?
    } else {
        IntentBinding::new(
            ActorBinding::from_actor(actor)?,
            p.action(),
            p.target(),
            version,
            &payload,
        )?
    };
    intent.project_control_nomination_id = control;
    Ok(intent)
}
fn started(v: crate::mfa::factors::EnrollmentStart) -> Value {
    json!({"enrollment":v.enrollment_id,"challenge":v.challenge,"expires_at":v.expires_at})
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn apply(
    uow: &mut IdentityUnitOfWork,
    actor: &VerifiedActor,
    roster: &SyntheticRoster,
    nominations: &Nominations,
    step_actor: &ActorBinding,
    peer: Option<&VerifiedActor>,
    session: &LockedSessionRows,
    locked: &mut LockedMfa,
    request: Request,
    receipt: &str,
) -> MfaResult<Outcome> {
    let clock = uow
        .db_utc()
        .await
        .map_err(|_| MfaError::StorageUnavailable)?;
    let now = clock.value();
    actor.ensure_current(now)?;
    if !actor.matches_uow(uow) || !locked.matches_uow(uow) {
        return Err(MfaError::Denied);
    }
    let Request::ProjectTeam { command } = request;
    let state = &mut locked.state;
    let mut transition: Option<(String, String, String)> = None;
    let detail = match command {
        Operation::ControlEnroll { credential } => {
            if actor.subject_id() != roster.invited {
                return Err(MfaError::Denied);
            }
            let witness = peer.ok_or(MfaError::Denied)?;
            if witness.subject_id() == actor.subject_id() {
                return Err(MfaError::Denied);
            }
            let source = nomination(actor, uow, nominations, now)?;
            nomination(witness, uow, nominations, now)?;
            let binding = factor_actor(actor)?;
            let reviewer = factor_actor(witness)?;
            let admission = deny(state.factors.issue_first(
                &binding,
                &reviewer,
                source.nomination_id(),
                source.expires_at().timestamp(),
                now.timestamp(),
            ))?;
            let start = deny(
                state
                    .factors
                    .begin(&binding, &admission, None, now.timestamp()),
            )?;
            let factor = deny(state.factors.complete(
                &binding,
                &start.enrollment_id,
                &start.challenge,
                &credential,
                None,
                now.timestamp(),
            ))?;
            json!({"factor":factor,"profile":"SYNTHETIC_INDEPENDENT_CONTROL_ONLY","tenant_authority":false})
        }
        Operation::Create { name } => {
            let source = nominations
                .get(actor.subject_id())
                .ok_or(MfaError::Denied)?;
            let project = deny(project::create_staged(
                &mut state.project_team,
                uow,
                session,
                actor,
                source,
                &name,
                &clock,
            ))?;
            json!({"project_id":project.id,"version":project.version,"state":"STAGED","tenant_authority":false})
        }
        Operation::ReviewFirst { project_id } => {
            let owner = peer.ok_or(MfaError::Denied)?;
            let source = nomination(owner, uow, nominations, now)?;
            let project = state
                .project_team
                .projects
                .get(&project_id)
                .ok_or(MfaError::Denied)?;
            if project.status != ProjectStatus::Staged
                || project.id != source.project_id()
                || project.candidate_owner_subject_id != owner.subject_id()
            {
                return Err(MfaError::Denied);
            }
            current_reviewer(
                actor,
                uow,
                roster,
                nominations,
                state,
                &Scope::Project {
                    project_id: project_id.clone(),
                },
                now,
            )?;
            if state.factors.active_count(&factor_actor(actor)?) == 0 {
                return Err(MfaError::Denied);
            }
            let admission = deny(state.factors.issue_first(
                &factor_actor(owner)?,
                &factor_actor(actor)?,
                source.nomination_id(),
                source.expires_at().timestamp(),
                now.timestamp(),
            ))?;
            state
                .project_team_demo
                .first_admissions
                .insert(project_id, admission);
            json!({"status":"FIRST_FACTOR_REVIEWED","tenant_authority":false})
        }
        Operation::BeginFirst { project_id } => {
            let source = nomination(actor, uow, nominations, now)?;
            if source.project_id() != project_id {
                return Err(MfaError::Denied);
            }
            let admission = state
                .project_team_demo
                .first_admissions
                .get(&project_id)
                .ok_or(MfaError::Denied)?;
            started(deny(state.factors.begin(
                &factor_actor(actor)?,
                admission,
                None,
                now.timestamp(),
            ))?)
        }
        Operation::CompleteFactor {
            enrollment,
            challenge,
            credential,
        } => {
            let current_parent = if let Some((id, v)) =
                state.project_team_demo.enrollment_invites.get(&enrollment)
            {
                Some(parent(state, actor, uow, nominations, roster, id, *v, now).await?)
            } else {
                None
            };
            let factor = deny(state.factors.complete(
                &factor_actor(actor)?,
                &enrollment,
                &challenge,
                &credential,
                current_parent.as_ref(),
                now.timestamp(),
            ))?;
            json!({"factor":factor,"enrollment":enrollment,"tenant_authority":false})
        }
        Operation::PrepareOwner {
            project_id,
            enrollment,
        } => {
            let reviewer = peer.ok_or(MfaError::Denied)?;
            let source = nominations
                .get(actor.subject_id())
                .ok_or(MfaError::Denied)?;
            current_reviewer(
                reviewer,
                uow,
                roster,
                nominations,
                state,
                &Scope::Project {
                    project_id: project_id.clone(),
                },
                now,
            )?;
            let intent = deny(project::activation_intent(
                &state.project_team,
                actor,
                source,
                &state.factors,
                &project_id,
                &enrollment,
                now,
            ))?;
            let admitted = state
                .factors
                .enrollment(&enrollment)
                .and_then(|e| state.factors.admission(&e.admission_id))
                .ok_or(MfaError::Denied)?;
            let until = actor
                .not_after()
                .min(reviewer.not_after())
                .min(source.subject().expires_at())
                .min(
                    chrono::DateTime::from_timestamp(admitted.expires_at, 0)
                        .ok_or(MfaError::Denied)?,
                );
            let confirm = state
                .step_up
                .confirm_action(actor, intent.clone(), until, now)?;
            let challenge = state
                .step_up
                .begin(actor, &confirm.id, &intent, until, now)?;
            let approval = state
                .step_up
                .request_approval(actor, reviewer, &intent, until, now)?;
            json!({"challenge":challenge.id,"approval":approval.id})
        }
        Operation::ProveOwner {
            project_id,
            enrollment,
            challenge,
            factor,
            credential,
        } => {
            let source = nominations
                .get(actor.subject_id())
                .ok_or(MfaError::Denied)?;
            let intent = deny(project::activation_intent(
                &state.project_team,
                actor,
                source,
                &state.factors,
                &project_id,
                &enrollment,
                now,
            ))?;
            let proof = state.step_up.issue_proof(
                actor,
                &intent,
                &state.factors,
                &challenge,
                &factor,
                &credential,
                source.subject().expires_at().min(actor.not_after()),
                now,
            )?;
            json!({"proof":proof.id})
        }
        Operation::Approve {
            approval,
            factor,
            credential,
        } => {
            let stored = state
                .step_up
                .approvals
                .get(&approval)
                .ok_or(MfaError::Denied)?;
            let scope = if stored.intent.action == crate::mfa::step_up::FIRST_OWNER_ACTION {
                Scope::Project {
                    project_id: stored.intent.target_id.clone(),
                }
            } else {
                state
                    .project_team_demo
                    .pending
                    .values()
                    .find(|p| p.intent == stored.intent)
                    .ok_or(MfaError::Denied)?
                    .scope
                    .clone()
            };
            current_reviewer(actor, uow, roster, nominations, state, &scope, now)?;
            let result = state.step_up.decide_approval(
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
            json!({"approval":result.id,"status":"APPROVED"})
        }
        Operation::ActivateOwner {
            project_id,
            enrollment,
            proof,
            approval,
        } => {
            let reviewer = peer.ok_or(MfaError::Denied)?;
            current_reviewer(
                reviewer,
                uow,
                roster,
                nominations,
                state,
                &Scope::Project {
                    project_id: project_id.clone(),
                },
                now,
            )?;
            match_approved(state, approval.as_deref(), reviewer)?;
            let source = nominations
                .get(actor.subject_id())
                .ok_or(MfaError::Denied)?;
            let activation = deny(project::plan_activation(
                &state.project_team,
                uow,
                session,
                actor,
                source,
                &state.factors,
                &mut state.step_up,
                &project_id,
                &enrollment,
                proof.as_deref(),
                approval.as_deref(),
                receipt,
                &clock,
            ))?;
            let authority = deny(authority_bridge::activate_first_owner(
                &mut state.authority,
                &state.project_team,
                actor,
                uow,
                &activation,
                now,
            ))?;
            deny(project::apply_activation(
                &mut state.project_team,
                uow,
                &activation,
                &clock,
            ))?;
            transition = Some((
                project_id.clone(),
                proof.ok_or(MfaError::Denied)?,
                approval.ok_or(MfaError::Denied)?,
            ));
            json!({"project_id":project_id,"status":"ACTIVE","membership_id":authority.membership_id,"root_grant_id":authority.grant_id,"session_transition":"ROTATED_SAME_ID"})
        }
        Operation::BeginInvited {
            invitation_id,
            expected_version,
        } => {
            let parent = parent(
                state,
                actor,
                uow,
                nominations,
                roster,
                &invitation_id,
                expected_version,
                now,
            )
            .await?;
            let binding = factor_actor(actor)?;
            let admission = deny(
                state
                    .factors
                    .issue_invited(&binding, &parent, now.timestamp()),
            )?;
            let start = deny(state.factors.begin(
                &binding,
                &admission,
                Some(&parent),
                now.timestamp(),
            ))?;
            state.project_team_demo.enrollment_invites.insert(
                start.enrollment_id.clone(),
                (invitation_id, expected_version),
            );
            started(start)
        }
        Operation::Prepare { mutation } => {
            let p = plan(state, actor, uow, &mutation, now)?;
            let reviewer = peer.ok_or(MfaError::Denied)?;
            current_reviewer(reviewer, uow, roster, nominations, state, p.scope(), now)?;
            let control = if reviewer.purpose() == SessionPurpose::BootstrapRestricted {
                Some(
                    nomination(reviewer, uow, nominations, now)?
                        .nomination_id()
                        .to_owned(),
                )
            } else {
                None
            };
            let intent = intent(state, actor, &p, control, now)?;
            let mut until = actor.not_after().min(reviewer.not_after());
            if let Some(source) = nominations.get(reviewer.subject_id()) {
                until = until.min(source.subject().expires_at());
            }
            if p.action() == "invitation.accept" {
                until = until.min(
                    chrono::DateTime::from_timestamp(
                        state.project_team.invitations[p.target()].expires_at,
                        0,
                    )
                    .ok_or(MfaError::Denied)?,
                );
            }
            let confirm = state
                .step_up
                .confirm_action(actor, intent.clone(), until, now)?;
            let challenge = state
                .step_up
                .begin(actor, &confirm.id, &intent, until, now)?;
            let approval = state
                .step_up
                .request_approval(actor, reviewer, &intent, until, now)?;
            state.project_team_demo.pending.insert(
                challenge.id.clone(),
                Pending {
                    mutation,
                    intent,
                    scope: p.scope().clone(),
                    team_version: state.project_team.version,
                    authority_version: state.authority.version,
                    reviewer: reviewer.subject_id().into(),
                },
            );
            json!({"challenge":challenge.id,"approval":approval.id})
        }
        Operation::Prove {
            challenge,
            factor,
            credential,
        } => {
            let pending = state
                .project_team_demo
                .pending
                .get(&challenge)
                .ok_or(MfaError::Denied)?;
            if pending.team_version != state.project_team.version
                || pending.authority_version != state.authority.version
            {
                return Err(MfaError::Conflict);
            }
            let p = plan(state, actor, uow, &pending.mutation, now)?;
            let intent = intent(
                state,
                actor,
                &p,
                pending.intent.project_control_nomination_id.clone(),
                now,
            )?;
            if intent != pending.intent {
                return Err(MfaError::Conflict);
            }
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
            json!({"proof":proof.id})
        }
        Operation::Mutate {
            mutation,
            proof,
            approval,
        } => {
            let reviewer = peer.ok_or(MfaError::Denied)?;
            let stored = state
                .step_up
                .approvals
                .get(approval.as_deref().ok_or(MfaError::Denied)?)
                .ok_or(MfaError::Denied)?;
            let pending = state
                .project_team_demo
                .pending
                .values()
                .find(|p| p.intent == stored.intent)
                .ok_or(MfaError::Denied)?;
            if pending.team_version != state.project_team.version
                || pending.authority_version != state.authority.version
                || pending.reviewer != reviewer.subject_id()
            {
                return Err(MfaError::Conflict);
            }
            let p = plan(state, actor, uow, &mutation, now)?;
            current_reviewer(reviewer, uow, roster, nominations, state, p.scope(), now)?;
            match_approved(state, approval.as_deref(), reviewer)?;
            let control = if reviewer.purpose() == SessionPurpose::BootstrapRestricted {
                Some(
                    nomination(reviewer, uow, nominations, now)?
                        .nomination_id()
                        .to_owned(),
                )
            } else {
                None
            };
            let intent = intent(state, actor, &p, control, now)?;
            if intent != pending.intent {
                return Err(MfaError::Conflict);
            }
            let consumed = state.step_up.consume_for_mutation(
                actor,
                &intent,
                &state.factors,
                proof.as_deref(),
                approval.as_deref(),
                receipt,
                now,
            )?;
            if consumed.mutation_receipt_id != receipt {
                return Err(MfaError::Denied);
            }
            match p {
                Plan::Individual(p) => {
                    let change = deny(authority_bridge::apply_individual(
                        &mut state.authority,
                        actor,
                        uow,
                        p,
                        now,
                    ))?;
                    json!({"status":"MUTATED","change":change})
                }
                Plan::Team(p) => {
                    let accepting = intent.action == "invitation.accept";
                    let project_id = p.scope().project_id().to_owned();
                    let change = deny(team::apply_plan(
                        &mut state.project_team,
                        &mut state.authority,
                        actor,
                        uow,
                        p,
                        now,
                    ))?;
                    if let Some(id) = &change.invitation_id {
                        if !accepting {
                            state
                                .project_team_demo
                                .invitation_approvals
                                .insert(id.clone(), approval.clone().ok_or(MfaError::Denied)?);
                        }
                    }
                    if accepting {
                        transition = Some((
                            project_id,
                            proof.ok_or(MfaError::Denied)?,
                            approval.ok_or(MfaError::Denied)?,
                        ));
                    }
                    json!({"status":"MUTATED","change":change})
                }
            }
        }
        Operation::Team { project_id } => {
            json!({"members":deny(team::list_team(&state.project_team,&state.authority,actor,uow,&project_id,now))?})
        }
        Operation::Act { action, scope } => {
            let allowed = deny(authority_bridge::authorize_action(
                &state.authority,
                actor,
                uow,
                action,
                &scope,
                now,
            ))?;
            if action.requires_step_up() {
                return Err(MfaError::Denied);
            }
            json!({"status":"AUTHORIZED","action":action,"scope":scope,"role":allowed.role})
        }
        Operation::Status => {
            let projects = state
                .project_team
                .projects
                .values()
                .filter(|p| {
                    p.candidate_owner_subject_id == actor.subject_id()
                        || state
                            .project_team
                            .member(&p.id, actor.subject_id())
                            .is_some()
                })
                .map(|p| json!({"project_id":p.id,"status":p.status,"version":p.version}))
                .collect::<Vec<_>>();
            let invitations=state.project_team.invitations.values().filter(|i|i.recipient_subject_id==actor.subject_id()||i.issuer_subject_id==actor.subject_id()).map(|i|json!({"invitation_id":i.id,"project_id":i.project_id,"status":i.status,"version":i.version})).collect::<Vec<_>>();
            json!({"projects":projects,"invitations":invitations,"session_purpose":if actor.purpose()==SessionPurpose::Standard{"STANDARD"}else{"BOOTSTRAP_RESTRICTED"},"tenant_id":actor.tenant_id(),"factor_count":state.factors.active_count(&factor_actor(actor)?)})
        }
    };
    let transition = if let Some((project, proof, approval)) = transition {
        Some(ProjectSessionAdmission::from_candidate(
            locked, actor, uow, &project, &proof, &approval, receipt, now,
        )?)
    } else {
        None
    };
    Ok(Outcome { detail, transition })
}

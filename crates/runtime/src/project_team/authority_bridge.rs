//! DEV13 bridge to the accepted DEV12 policy/grants. No second permission engine.
//! S4 authenticates current Session and loads this state in the existing UOW;
//! it consumes exact DEV11 proof/approval and persists mutation/audit/receipt
//! atomically. Plans and these working-copy changes are not durable by themselves.
use crate::{
    authority::{
        grants::{self, GrantChange, GrantError, GrantMutation, GrantPlan},
        model::{Action, AuthorityState, Scope},
        policy::{self, AuthorityDecision, PolicyError},
    },
    identity::store::IdentityUnitOfWork,
    mfa::shared::VerifiedActor,
};
use chrono::{DateTime, Utc};

pub(crate) fn authorize_action(
    state: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    action: Action,
    scope: &Scope,
    now: DateTime<Utc>,
) -> Result<AuthorityDecision, PolicyError> {
    policy::authorize(state, actor, uow, action, scope, now)
}

/// Returns the actual DEV12 plan and its version-bound intent_payload. S4 must
/// consume required proof/approval for THAT plan, then call apply_individual.
pub(crate) fn plan_individual(
    state: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    request: GrantMutation,
    now: DateTime<Utc>,
) -> Result<GrantPlan, GrantError> {
    grants::plan_mutation(state, actor, uow, request, now)
}

pub(crate) fn apply_individual(
    state: &mut AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    plan: GrantPlan,
    now: DateTime<Utc>,
) -> Result<GrantChange, GrantError> {
    grants::apply_plan(state, actor, uow, plan, now)
}

use crate::{
    authority::model::{Role, Status},
    identity::store::UowBinding,
};

/// Nonserializable current-UOW plan; target metadata and bytes feed DEV11 intent.
/// No role, approval or trusted identity can be supplied by a caller boolean.
pub(crate) struct MemberRemovalPlan {
    project_id: String,
    subject_id: String,
    membership_id: String,
    membership_version: u64,
    membership_epoch: u64,
    state_version: u64,
    issuer: String,
    session: String,
    binding: UowBinding,
}
impl MemberRemovalPlan {
    pub(crate) fn scope(&self) -> Scope {
        Scope::Project {
            project_id: self.project_id.clone(),
        }
    }
    pub(crate) fn target_id(&self) -> &str {
        &self.membership_id
    }
    pub(crate) fn target_version(&self) -> u64 {
        self.membership_version
    }
    pub(crate) fn intent_payload(&self) -> Result<Vec<u8>, GrantError> {
        serde_json::to_vec(&(
            "member.exclude",
            self.state_version,
            &self.project_id,
            &self.subject_id,
            &self.membership_id,
            self.membership_version,
            self.membership_epoch,
        ))
        .map_err(|_| GrantError::InvalidInput)
    }
}

/// S2/S4 call this before requesting the exact strong proof/approval. Owner
/// transfer is a separate workflow; this path cannot remove the first owner.
pub(crate) fn plan_member_removal(
    state: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    project_id: &str,
    subject_id: &str,
    expected_membership_version: u64,
    now: DateTime<Utc>,
) -> Result<MemberRemovalPlan, GrantError> {
    let scope = Scope::Project {
        project_id: project_id.into(),
    };
    policy::authorize(state, actor, uow, Action::CapabilityDelegate, &scope, now).map_err(
        |error| match error {
            PolicyError::Denied => GrantError::Denied,
            PolicyError::Conflict => GrantError::Conflict,
        },
    )?;
    let member = state
        .membership(project_id, subject_id)
        .ok_or(GrantError::Denied)?;
    if member.status != Status::Active
        || member.role == Role::Owner
        || state.projects[project_id].owner_subject_id == subject_id
        || actor.subject_id() == subject_id
    {
        return Err(GrantError::Denied);
    }
    if expected_membership_version == 0 || member.version != expected_membership_version {
        return Err(GrantError::Conflict);
    }
    Ok(MemberRemovalPlan {
        project_id: project_id.into(),
        subject_id: subject_id.into(),
        membership_id: member.id.clone(),
        membership_version: member.version,
        membership_epoch: member.epoch,
        state_version: state.version,
        issuer: actor.subject_id().into(),
        session: actor.session_id().into(),
        binding: uow.binding(),
    })
}

#[derive(Debug, serde::Serialize)]
pub(crate) struct MemberRemovalChange {
    pub(crate) membership_id: String,
    pub(crate) membership_version: u64,
    pub(crate) membership_epoch: u64,
    pub(crate) state_version: u64,
    pub(crate) revoked_grant_ids: Vec<String>,
}

/// S4 calls AFTER exact proof/independent approval validation, in the same UOW.
/// Every revoke uses DEV12 grants plan/apply (including descendant revocation).
/// Membership epoch also invalidates any retained invitations/issuer lineage.
/// S2 must reject pending invitations whose captured issuer epoch no longer
/// matches this current membership; no old invitation may reinstate these rights.
pub(crate) fn apply_member_removal(
    state: &mut AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    plan: MemberRemovalPlan,
    now: DateTime<Utc>,
) -> Result<MemberRemovalChange, GrantError> {
    if !uow.matches_binding(&plan.binding)
        || plan.issuer != actor.subject_id()
        || plan.session != actor.session_id()
        || plan.state_version != state.version
    {
        return Err(GrantError::Conflict);
    }
    let current = plan_member_removal(
        state,
        actor,
        uow,
        &plan.project_id,
        &plan.subject_id,
        plan.membership_version,
        now,
    )?;
    if current.membership_id != plan.membership_id
        || current.membership_epoch != plan.membership_epoch
    {
        return Err(GrantError::Conflict);
    }
    let mut candidate = state.clone();
    let roots: Vec<String> = candidate
        .grants
        .values()
        .filter(|grant| {
            grant.scope.project_id() == plan.project_id
                && (grant.subject_id == plan.subject_id
                    || grant.issuer_subject_id == plan.subject_id)
                && grant.status == Status::Active
        })
        .map(|grant| grant.id.clone())
        .collect();
    let mut revoked = std::collections::BTreeSet::new();
    for id in roots {
        let grant = &candidate.grants[&id];
        if grant.status == Status::Revoked {
            continue;
        }
        let request = GrantMutation::Revoke {
            grant_id: id,
            expected_version: grant.version,
        };
        let revoke = grants::plan_mutation(&candidate, actor, uow, request, now)?;
        let result = grants::apply_plan(&mut candidate, actor, uow, revoke, now)?;
        revoked.extend(result.revoked_ids);
    }
    let member = candidate
        .memberships
        .get_mut(&plan.membership_id)
        .ok_or(GrantError::Conflict)?;
    member.epoch = member.epoch.checked_add(1).ok_or(GrantError::Conflict)?;
    member.version = member.version.checked_add(1).ok_or(GrantError::Conflict)?;
    member.status = Status::Revoked;
    candidate.version = candidate
        .version
        .checked_add(1)
        .ok_or(GrantError::Conflict)?;
    candidate.validate().map_err(|_| GrantError::InvalidInput)?;
    let result = MemberRemovalChange {
        membership_id: plan.membership_id.clone(),
        membership_version: candidate.memberships[&plan.membership_id].version,
        membership_epoch: candidate.memberships[&plan.membership_id].epoch,
        state_version: candidate.version,
        revoked_grant_ids: revoked.into_iter().collect(),
    };
    *state = candidate;
    Ok(result)
}

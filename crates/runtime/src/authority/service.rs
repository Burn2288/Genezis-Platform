//! Current stored authority under the original authenticated UOW, never body roles.
use super::{fixtures, model::*, policy};
use crate::{
    command_dispatch::mfa::SyntheticRoster,
    identity::store::IdentityUnitOfWork,
    mfa::{
        MfaState,
        shared::{MfaError, MfaResult, MfaTime, VerifiedActor},
    },
};
use serde::Deserialize;
use serde_json::{Value, json};
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Operation {
    Initialize,
    Status { project_id: String },
    Act { action: Action, scope: Scope },
}
fn deny<T, E>(v: Result<T, E>) -> MfaResult<T> {
    v.map_err(|_| MfaError::Denied)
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
    if !actor.matches_uow(uow) {
        return Err(MfaError::Denied);
    }
    match operation {
        Operation::Initialize => {
            if actor.subject_id() != roster.target
                || actor.tenant_id() != Some(fixtures::PROJECT_A)
                || !state.authority.projects.is_empty()
                || !state.authority.grants.is_empty()
            {
                return Err(MfaError::Denied);
            }
            let prepared = fixtures::prepared(roster);
            deny(prepared.validate())?;
            // Provisioning explicit fixture grants; not role-to-authority conversion.
            deny(policy::authorize(
                &prepared,
                actor,
                uow,
                Action::ProjectRead,
                &Scope::Project {
                    project_id: fixtures::PROJECT_A.into(),
                },
                now,
            ))?;
            state.authority = prepared;
            Ok(
                json!({"status":"SYNTHETIC_FIXTURES_INITIALIZED","state_version":state.authority.version}),
            )
        }
        Operation::Status { project_id } => {
            let scope = Scope::Project {
                project_id: project_id.clone(),
            };
            // Moderators may hold a resource-scoped read grant only; they inspect that resource using act.
            let decision = deny(policy::authorize(
                &state.authority,
                actor,
                uow,
                Action::ProjectRead,
                &scope,
                now,
            ))?;
            Ok(
                json!({"state_version":state.authority.version,"role":decision.role,
                "project":state.authority.projects.get(&project_id),
                "memberships":state.authority.memberships.values().filter(|m|m.project_id==project_id).collect::<Vec<_>>(),
                "grants":state.authority.grants.values().filter(|g|g.scope.project_id()==project_id).collect::<Vec<_>>() }),
            )
        }
        Operation::Act { action, scope } => {
            let decision = deny(policy::authorize(
                &state.authority,
                actor,
                uow,
                action,
                &scope,
                now,
            ))?;
            // Protected form publication/delegation uses the separate exact-intent management path.
            if action.requires_step_up() {
                return Err(MfaError::Denied);
            }
            if action == Action::ModerationRestrict {
                let resource = scope.resource_id().ok_or(MfaError::Denied)?;
                let resource = state
                    .authority
                    .resources
                    .get_mut(resource)
                    .ok_or(MfaError::Denied)?;
                resource.version = resource.version.checked_add(1).ok_or(MfaError::Conflict)?;
                state.authority.version = state
                    .authority
                    .version
                    .checked_add(1)
                    .ok_or(MfaError::Conflict)?;
            }
            Ok(
                json!({"status":"AUTHORIZED","action":action,"scope":scope,"role":decision.role,"state_version":state.authority.version}),
            )
        }
    }
}

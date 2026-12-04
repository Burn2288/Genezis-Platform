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

//! DEV15 S2 local disconnect; no provider call, history deletion or new pool.
//! S4: plan_disable -> actual fresh exact DEV11 proof/independent approval ->
//! apply_disable -> existing same-UOW state/audit/receipt commit. No proof bool.
//! S3 may use these same methods on its candidate for source transfer release;
//! source must be DISABLED before any target ACTIVE commit.
use super::{
    binding::{current_active_binding, BindingView},
    model::*,
};
use crate::{
    authority::model::{AuthorityState, Scope},
    identity::store::{IdentityUnitOfWork, UowBinding},
    mfa::shared::VerifiedActor,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DisableRequest {
    pub(crate) binding_id: String,
    pub(crate) expected_version: u64,
    pub(crate) expected_binding_epoch: u64,
    pub(crate) expected_credential_epoch: u64,
}
/// Noncloneable/nonserializable exact current-UOW plan, never an MFA proof.
pub(crate) struct DisablePlan {
    request: DisableRequest,
    actor_subject: String,
    actor_session: String,
    state_version: u64,
    authority_version: u64,
    custody_receipt_id: String,
    scope: Scope,
    binding: UowBinding,
}
impl DisablePlan {
    pub(crate) fn action(&self) -> &'static str {
        "binding.manage"
    }
    pub(crate) fn scope(&self) -> &Scope {
        &self.scope
    }
    pub(crate) fn target_id(&self) -> &str {
        &self.request.binding_id
    }
    pub(crate) fn target_version(&self) -> u64 {
        self.request.expected_version
    }
    pub(crate) fn intent_payload(&self) -> ByobResult<Vec<u8>> {
        serde_json::to_vec(&(
            "binding.disable",
            self.state_version,
            self.authority_version,
            &self.request,
            &self.custody_receipt_id,
            &self.scope,
        ))
        .map_err(|_| ByobError::InvalidInput)
    }
}
fn check_request<'a>(
    state: &'a ByobState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    request: &DisableRequest,
    now: DateTime<Utc>,
) -> ByobResult<&'a BotBinding> {
    let row = current_active_binding(state, authority, actor, uow, &request.binding_id, now)?;
    if request.expected_version == 0
        || request.expected_binding_epoch == 0
        || request.expected_credential_epoch == 0
        || row.version != request.expected_version
        || row.epoch != request.expected_binding_epoch
        || row.credential_epoch != request.expected_credential_epoch
    {
        return Err(ByobError::Conflict);
    }
    Ok(row)
}
pub(crate) fn plan_disable(
    state: &ByobState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    request: DisableRequest,
    now: DateTime<Utc>,
) -> ByobResult<DisablePlan> {
    let row = check_request(state, authority, actor, uow, &request, now)?;
    Ok(DisablePlan {
        scope: Scope::Project {
            project_id: row.project_id.clone(),
        },
        custody_receipt_id: row.custody_receipt_id.clone(),
        request,
        actor_subject: actor.subject_id().into(),
        actor_session: actor.session_id().into(),
        state_version: state.version,
        authority_version: authority.version,
        binding: uow.binding(),
    })
}
/// Apply only after actual same-intent confirmation consumption in the same UOW.
/// Advances local use fences; preserves custody/resource/evidence/history rows.
/// This makes no claim that Telegram invalidated an old token or prior effect.
pub(crate) fn apply_disable(
    state: &mut ByobState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    plan: DisablePlan,
    now: DateTime<Utc>,
) -> ByobResult<BindingView> {
    if !uow.matches_binding(&plan.binding)
        || plan.actor_subject != actor.subject_id()
        || plan.actor_session != actor.session_id()
        || plan.state_version != state.version
        || plan.authority_version != authority.version
    {
        return Err(ByobError::Conflict);
    }
    let row = check_request(state, authority, actor, uow, &plan.request, now)?;
    if row.custody_receipt_id != plan.custody_receipt_id
        || row.project_id != plan.scope.project_id()
    {
        return Err(ByobError::Conflict);
    }
    let mut candidate = state.clone();
    let row = candidate
        .bindings
        .get_mut(&plan.request.binding_id)
        .ok_or(ByobError::Conflict)?;
    row.version = next(row.version)?;
    row.epoch = next(row.epoch)?;
    row.credential_epoch = next(row.credential_epoch)?;
    row.status = BindingStatus::Disabled;
    let view = BindingView::from(&*row);
    candidate.version = next(candidate.version)?;
    candidate.validate_bindings()?;
    *state = candidate;
    Ok(view)
}

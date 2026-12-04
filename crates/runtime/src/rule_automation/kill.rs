//! Local persisted resource-scoped automation switch; no new grant/role engine.
use crate::{
    authority::{
        model::{Action, AuthorityState, Scope},
        policy,
    },
    byob::binding,
    identity::store::{DbUtc, IdentityUnitOfWork},
    mfa::shared::{MfaError, MfaResult, VerifiedActor},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct KillRecord {
    pub(crate) project_id: String,
    pub(crate) resource_id: String,
    pub(crate) epoch: u64,
    pub(crate) enabled: bool,
    pub(crate) changed_at: i64,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct KillState {
    pub(crate) records: BTreeMap<String, KillRecord>,
}
/// DATA only. Absent record is initially enabled epoch1 for this isolated profile.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct KillSnapshot {
    pub(crate) project_id: String,
    pub(crate) resource_id: String,
    pub(crate) epoch: u64,
    pub(crate) enabled: bool,
}
pub(crate) fn current(state: &KillState, project: &str, resource: &str) -> MfaResult<KillSnapshot> {
    match state.records.get(resource) {
        Some(r) if r.project_id == project && r.resource_id == resource && r.epoch > 0 => {
            Ok(KillSnapshot {
                project_id: r.project_id.clone(),
                resource_id: r.resource_id.clone(),
                epoch: r.epoch,
                enabled: r.enabled,
            })
        }
        Some(_) => Err(MfaError::Denied),
        None => Ok(KillSnapshot {
            project_id: project.into(),
            resource_id: resource.into(),
            epoch: 1,
            enabled: true,
        }),
    }
}
/// S3 calls at E1/E2 after current policy. S4 runner calls before SEND_STARTED.
/// Re-enable advances epoch and therefore cannot revive any old queued effect.
pub(crate) fn ensure_epoch(
    state: &KillState,
    project: &str,
    resource: &str,
    epoch: u64,
) -> MfaResult<()> {
    let current = current(state, project, resource)?;
    if !current.enabled || epoch == 0 || current.epoch != epoch {
        return Err(MfaError::Denied);
    }
    Ok(())
}
fn authorize(
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    project: &str,
    resource: &str,
    clock: &DbUtc,
) -> MfaResult<()> {
    if !uow.matches_binding(clock.binding()) || !actor.matches_uow(uow) {
        return Err(MfaError::Denied);
    }
    actor.ensure_current(clock.value())?;
    binding::authorize_owner(authority, actor, uow, project, clock.value())
        .map_err(|_| MfaError::Denied)?;
    policy::authorize(
        authority,
        actor,
        uow,
        Action::BindingManage,
        &Scope::Resource {
            project_id: project.into(),
            resource_id: resource.into(),
        },
        clock.value(),
    )
    .map_err(|_| MfaError::Denied)?;
    Ok(())
}
pub(crate) fn read(
    state: &KillState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    resource: &str,
    clock: &DbUtc,
) -> MfaResult<KillSnapshot> {
    let project = actor.tenant_id().ok_or(MfaError::Denied)?;
    authorize(authority, actor, uow, project, resource, clock)?;
    current(state, project, resource)
}
pub(crate) fn set(
    state: &mut KillState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    resource: &str,
    expected_epoch: u64,
    enabled: bool,
    clock: &DbUtc,
) -> MfaResult<KillSnapshot> {
    let project = actor.tenant_id().ok_or(MfaError::Denied)?;
    authorize(authority, actor, uow, project, resource, clock)?;
    let prior = current(state, project, resource)?;
    if expected_epoch != prior.epoch {
        return Err(MfaError::Conflict);
    }
    let epoch = prior.epoch.checked_add(1).ok_or(MfaError::Conflict)?;
    state.records.insert(
        resource.into(),
        KillRecord {
            project_id: project.into(),
            resource_id: resource.into(),
            epoch,
            enabled,
            changed_at: clock.value().timestamp(),
        },
    );
    current(state, project, resource)
}

/// One common pre-send gate for BOTH new automation and the accepted Outbox.run.
/// Manual effects have no automation correlation and retain their old semantics.
pub(crate) fn ensure_effect(
    state: &KillState,
    effect: &crate::effect_outbox::model::Effect,
) -> MfaResult<()> {
    match (effect.automation.as_ref(), effect.intent.automation()) {
        (None, None) => Ok(()),
        (Some(saved), Some(intent)) if saved == intent => {
            let c = &effect.authority.coordinates;
            ensure_epoch(state, &c.project_id, &c.resource_id, saved.kill_epoch)
        }
        _ => Err(MfaError::Denied),
    }
}

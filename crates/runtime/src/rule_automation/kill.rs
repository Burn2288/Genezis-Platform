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
    // A signed personal disable closes this rule only. Later publication
    // opens exactly the new immutable version, never its old queued effects.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    rule_fences: BTreeMap<String, Option<String>>,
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
fn rule_key(project: &str, resource: &str, rule: &str) -> String {
    format!("{}:{project}{}:{resource}{rule}", project.len(), resource.len())
}

#[cfg(any(test, feature = "ft-provisioning"))]
pub(crate) fn record_transition(
    state: &mut KillState, project: &str, resource: &str, rule: &str, published: Option<u64>,
) {
    let key = rule_key(project, resource, rule);
    if published.is_none() || state.rule_fences.contains_key(&key) {
        let version = published.and_then(|n| n.to_string().parse::<genezis_contracts::PositiveInteger>()
            .ok().map(|value| value.to_string()));
        state.rule_fences.insert(key, version);
    }
}

pub(crate) fn ensure_rule(
    state: &KillState, project: &str, resource: &str, epoch: u64, rule: &str, version: &str,
) -> MfaResult<()> {
    ensure_epoch(state, project, resource, epoch)?;
    if rule.is_empty() || version.is_empty() || state.rule_fences.get(&rule_key(project, resource, rule))
        .is_some_and(|allowed| allowed.as_deref() != Some(version))
    {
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
            ensure_rule(state, &c.project_id, &c.resource_id, saved.kill_epoch,
                &saved.rule_id, &saved.rule_version)
        }
        _ => Err(MfaError::Denied),
    }
}

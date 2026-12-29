//! A device-approved invitation to request app sections is not a section grant.
use super::*;
use crate::authority::model::{Role, Status};
use crate::core_ops::{
    access_queue::model::{AccessQueueState, AccessRequestKind, AccessRequestState},
    spaces::{authz, model::SpaceCapability},
};

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Permit {
    join: String,
    subject: String,
    epoch: u64,
    membership: String,
    ownership: u64,
}

fn key(project: &str, subject: &str) -> String {
    AccessQueueState::subject_cap_key(project, subject)
}

fn current(state: &MfaState, project: &str, subject: &str, audience: &str, now: i64)
    -> Result<(String, Permit)> {
    if is_archived(state,project) || !state.platform_settings.defaults.spaces_enabled ||
        state.platform_restrictions.check_entry(subject).is_err() ||
        authz::has_blocking_entry_sanction_at(&state.entry, project, subject, now) {
        return Err(DENIED);
    }
    let community = applicant::accepted_community(state, subject, audience, project, now)?;
    let member = state.authority.membership(project, subject).ok_or(DENIED)?;
    let tenant = state.authority.projects.get(project).ok_or(DENIED)?;
    if tenant.owner_subject_id == subject || member.subject_id != subject || member.project_id != project
        || member.status != Status::Active || member.role != Role::Member {
        return Err(DENIED);
    }
    let primary = state.ux_home.communities.get(&community).filter(|c| c.tenant_id == project)
        .and_then(|c| c.primary_resource_id.as_deref()).ok_or(DENIED)?;
    let request = state.access_queue.requests.values().filter(|r| r.tenant_id == project
        && r.community_id == community && r.subject_id == subject && r.resource_id == primary
        && r.kind == AccessRequestKind::Join)
        .max_by_key(|r| (r.created_at_secs, r.updated_at_secs, r.id.as_str())).ok_or(DENIED)?;
    if request.state != AccessRequestState::Approved || request.updated_at_secs > now
        || request.decided_at_secs.is_none_or(|t| t < request.created_at_secs || t > now)
        || request.submission_id.is_none() {
        return Err(DENIED);
    }
    Ok((community, Permit { join: request.id.clone(), subject: subject.into(), epoch: member.epoch,
        membership: member.id.clone(), ownership: tenant.ownership_epoch }))
}

pub(super) fn offer(state: &MfaState, project: &str, join: &str, audience: &str, now: i64)
    -> Result<(Permit, bool)> {
    let row = state.access_queue.requests.get(join).filter(|r| r.tenant_id == project
        && r.id == join && r.kind == AccessRequestKind::Join).ok_or(DENIED)?;
    let subject = &row.subject_id;
    if let Some(saved) = state.ft_projects.catalogs.get(&key(project, subject)) {
        if saved.join != join || saved.subject != *subject { return Err(DENIED); }
        return Ok((saved.clone(), true));
    }
    let (_, permit) = current(state, project, subject, audience, now)?;
    if permit.join != join || state.spaces.has_capability(project, subject, SpaceCapability::SpaceList)
        || state.access_queue.has_capability(project, subject, "access.self") {
        return Err(DENIED);
    }
    Ok((permit, false))
}

pub(super) fn set(state: &mut MfaState, project: &str, permit: Permit, enable: bool, owner: &str, now: i64)
    -> Result<()> {
    let subject = &permit.subject;
    let key = key(project, subject);
    let op = fresh("ft-catalog")?;
    let observed_at = chrono::DateTime::<chrono::Utc>::from_timestamp(now, 0).ok_or(INVALID)?.to_rfc3339();
    state.management_ops.operations.insert(op.clone(), crate::core_ops::management_ops::OperationLogRecord {
        operation_id: op.clone(), tenant_id: project.into(), resource_id: None,
        command_id: "FT.projects.catalog.v1".into(), actor_subject_id: owner.into(),
        state: "SUCCEEDED".into(), local_state: if enable {"ACTIVE"} else {"REVOKED"}.into(),
        external_state: "NOT_REQUIRED".into(), last_confirmed_observation: None,
        scoped_reason: "Owner changed catalog access for an application.".into(),
        correlation_id: permit.join.clone(), reason_code: "FT_MEMBER_CATALOG".into(), observed_at, created_at_secs: now,
    });
    if enable {
        state.spaces.grant_capabilities(project, subject, &[SpaceCapability::SpaceList]);
        state.access_queue.grant_capabilities(project, subject, &["access.self"]);
        state.ft_projects.catalogs.insert(key, permit);
    } else {
        state.spaces.revoke_capability(project, subject, SpaceCapability::SpaceList);
        state.access_queue.revoke_capability(project, subject, "access.self");
        state.ft_projects.catalogs.remove(&key);
    }
    Ok(())
}

pub(super) fn access(state: &MfaState, project: &str, subject: &str, audience: &str, now: i64) -> Result<String> {
    let saved = state.ft_projects.catalogs.get(&key(project, subject)).ok_or(DENIED)?;
    let (community, active) = current(state, project, subject, audience, now)?;
    if saved.subject != subject || active.join != saved.join || active.membership != saved.membership
        || active.epoch != saved.epoch || active.ownership != saved.ownership
        || !state.spaces.has_capability(project, subject, SpaceCapability::SpaceList)
        || !state.access_queue.has_capability(project, subject, "access.self") {
        return Err(DENIED);
    }
    Ok(community)
}

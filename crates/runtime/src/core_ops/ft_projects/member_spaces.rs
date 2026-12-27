//! Self projection after the caller verifies admission, sanctions and capabilities.
use super::*;
use crate::core_ops::{
    access_queue::model::{AccessRequestKind, AccessRequestState},
    spaces::model::{SpaceGrantState, SpaceKind},
};

pub(super) fn list(
    state: &MfaState,
    project: &str,
    community: &str,
    subject: &str,
    now: i64,
) -> Result<Value> {
    let mut pending = std::collections::BTreeMap::new();
    for (key, r) in &state.access_queue.requests {
        if r.tenant_id == project
            && r.community_id == community
            && r.subject_id == subject
            && r.kind == AccessRequestKind::Additional
            && r.state == AccessRequestState::Pending
            && r.created_at_secs <= now
        {
            if &r.id != key
                || r.version == 0
                || r.updated_at_secs > now
                || pending.insert(r.resource_id.as_str(), r).is_some()
            {
                return Err(DENIED);
            }
        }
    }

    let mut spaces = Vec::new();
    for (id, resource) in &state.spaces.resources {
        if resource.tenant_id != project
            || resource.community_id != community
            || resource.resource_id != *id
            || resource.kind != SpaceKind::AppSection
            || resource.acl_scope != "APP_ACL"
            || resource.navigation_only
        {
            continue;
        }

        let grant = state.spaces.latest_grant_for(project, id, subject);
        if grant.is_some_and(|g| g.community_id != community || g.updated_at_secs > now) {
            return Err(DENIED);
        }
        // A new request can be pending after a previous grant was revoked.
        let request = pending.get(id.as_str());
        let status = match grant.map(|g| g.state) {
            Some(SpaceGrantState::Granted) => "GRANTED",
            _ if request.is_some() => "PENDING",
            Some(SpaceGrantState::Revoked) => "REVOKED",
            Some(SpaceGrantState::Expired) | None => "AVAILABLE",
        };
        let mut item = json!({"resource_id": id, "name": resource.name, "state": status});
        if status == "PENDING" {
            let row = request.ok_or(DENIED)?;
            item["pending_request_id"] = json!(row.id);
            item["pending_version"] = json!(row.version);
        }
        spaces.push(item);
    }
    Ok(json!({"spaces": spaces}))
}

// Called under the same project-session and catalog checks as request_space.
pub(super) fn cancel(
    state: &mut MfaState,
    ctx: &crate::core_ops::access_queue::AccessContext<'_>,
    project: &str,
    community: &str,
    resource: &str,
    request: &str,
) -> Result<bool> {
    use crate::core_ops::{
        access_queue::queue,
        spaces::{authz, model::SpaceCapability},
    };
    let version = ctx.expected_version.ok_or(INVALID)?;
    let operation = ctx.idempotency_key.ok_or(INVALID)?;
    authz::require_space_capability(
        &state.authority,
        &state.spaces,
        project,
        ctx.subject_id,
        SpaceCapability::SpaceList,
        ctx.now_secs,
    )
    .map_err(|_| DENIED)?;
    let home = state.ux_home.projects.get(project).ok_or(DENIED)?;
    let group = state.onboarding.communities.get(community).ok_or(DENIED)?;
    let section = state.spaces.resources.get(resource).ok_or(DENIED)?;
    let row = state.access_queue.requests.get(request).ok_or(DENIED)?;
    if community.is_empty()
        || home.community_id != community
        || home.project_id != project
        || group.tenant_id != project
        || group.community_id != community
        || group.primary_resource_id.as_deref() == Some(resource)
        || section.tenant_id != project
        || section.community_id != community
        || section.resource_id != resource
        || section.kind != SpaceKind::AppSection
        || section.navigation_only
        || section.acl_scope != "APP_ACL"
        || row.id != request
        || row.subject_id != ctx.subject_id
        || row.tenant_id != project
        || row.community_id != community
        || row.resource_id != resource
        || row.kind != AccessRequestKind::Additional
        || row.created_at_secs > ctx.now_secs
        || row.updated_at_secs > ctx.now_secs
        || state.spaces.grants.values().any(|g| {
            g.tenant_id == project
                && g.resource_id == resource
                && g.subject_id == ctx.subject_id
                && g.state == SpaceGrantState::Granted
        })
    {
        return Err(DENIED);
    }
    // Only an exact replay of a committed cancellation may read a closed row.
    let next = version.checked_add(1).ok_or(CONFLICT)?;
    let replay = row.state == AccessRequestState::Cancelled && row.version == next;
    if !replay && (row.state != AccessRequestState::Pending || row.version != version) {
        return Err(CONFLICT);
    }
    let req = json!({
        "request_id":operation, "idempotency_key":operation, "expected_version":version,
        "scope":{"kind":"TENANT","tenant_id":project,"resource_id":resource},
        "input":{"request_id":request}
    });
    let outcome = queue::handle_access_cancel(&state.authority, &mut state.access_queue, ctx, &req)
        .map_err(|_| DENIED)?;
    if outcome.mutated == replay {
        return Err(CONFLICT);
    }
    Ok(outcome.mutated)
}

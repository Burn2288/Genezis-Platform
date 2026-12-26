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
    let pending: std::collections::BTreeSet<&str> = state
        .access_queue
        .requests
        .values()
        .filter(|r| {
            r.tenant_id == project
                && r.community_id == community
                && r.subject_id == subject
                && r.kind == AccessRequestKind::Additional
                && r.state == AccessRequestState::Pending
                && r.created_at_secs <= now
        })
        .map(|r| r.resource_id.as_str())
        .collect();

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
        let status = match grant.map(|g| g.state) {
            Some(SpaceGrantState::Granted) => "GRANTED",
            _ if pending.contains(id.as_str()) => "PENDING",
            Some(SpaceGrantState::Revoked) => "REVOKED",
            Some(SpaceGrantState::Expired) | None => "AVAILABLE",
        };
        spaces.push(json!({"resource_id": id, "name": resource.name, "state": status}));
    }
    Ok(json!({"spaces": spaces}))
}

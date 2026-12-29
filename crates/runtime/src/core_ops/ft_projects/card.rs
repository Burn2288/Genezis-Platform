//! The personal workspace version serializes edits with selection and activation.
//! A draft must keep its original activation version until it is promoted.
use super::*;

pub(super) fn fields<'a>(name: &'a str, description: &'a str) -> Result<(&'a str, &'a str)> {
    let name = name.trim();
    let description = description.trim();
    if name.is_empty()
        || name.chars().count() > 120
        || name.chars().any(char::is_control)
        || description.chars().count() > 2048
        || description.chars().any(|c| c.is_control() && c != '\n')
    {
        return Err(INVALID);
    }
    Ok((name, description))
}

pub(super) fn project(state: &MfaState, owner: &str, audience: &str, now: i64, result: &mut Value) {
    let Some(items) = result["projects"].as_array_mut() else {
        return;
    };
    for item in items {
        let Some(id) = item["project_id"].as_str() else {
            continue;
        };
        if let Ok(home) = personal::card_home(state, owner, id, audience, now) {
            if home.state == HomeProjectState::Staged && state.ft_projects.owners.get(owner)
                .is_some_and(|ws| ws.selected.as_deref() == Some(id)
                    && discard::eligible(state, owner, audience, id, ws.version, now).is_ok()) {
                item["can_delete_draft"] = json!(true);
            }
            item["description"] = json!(state.ux_home.communities[&home.community_id].description);
            activity(state, home, now, item);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn edit(
    state: &mut MfaState,
    owner: &str,
    audience: &str,
    now: i64,
    id: &str,
    expected_version: u64,
    name: &str,
    description: &str,
) -> Result<()> {
    let home = personal::card_home(state, owner, id, audience, now)?;
    let ws = state.ft_projects.owners.get(owner).ok_or(DENIED)?;
    if ws.selected.as_deref() != Some(id) || ws.version != expected_version {
        return Err(CONFLICT);
    }
    validate_links(state, home, ws.progress.get(id).ok_or(DENIED)?)?;
    let next = ws.version.checked_add(1).ok_or(CONFLICT)?;
    let (name, description) = fields(name, description)?;
    let cid = home.community_id.clone();
    let community = &state.ux_home.communities[&cid];
    if let Some(editor) = state.onboarding.communities.get(&cid) {
        if editor.community_id != cid
            || editor.tenant_id != id
            || home.state != HomeProjectState::Active
        {
            return Err(DENIED);
        }
        if editor.name != community.name || editor.description != community.description {
            return Err(CONFLICT);
        }
    }
    if home.state == HomeProjectState::Active {
        let previous_name = home.name.clone();
        let team = state.project_team.projects.get_mut(id).ok_or(DENIED)?;
        if team.name != previous_name {
            return Err(CONFLICT);
        }
        if team.name != name {
            team.version = team.version.checked_add(1).ok_or(CONFLICT)?;
            state.project_team.version =
                state.project_team.version.checked_add(1).ok_or(CONFLICT)?;
            team.name = name.into();
        }
    }
    if let Some(editor) = state.onboarding.communities.get_mut(&cid) {
        editor.version = editor.version.checked_add(1).ok_or(CONFLICT)?;
        editor.updated_at_secs = now;
        editor.name = name.into();
        editor.description = description.into();
    }
    let community = state.ux_home.communities.get_mut(&cid).ok_or(DENIED)?;
    community.name = name.into();
    community.description = description.into();
    let home = state.ux_home.projects.get_mut(id).ok_or(DENIED)?;
    home.name = name.into();
    state
        .ft_projects
        .personal
        .get_mut(id)
        .ok_or(DENIED)?
        .edited_at = Some(now);
    state
        .ft_projects
        .owners
        .get_mut(owner)
        .ok_or(DENIED)?
        .version = next;
    Ok(())
}

#[cfg(test)]
#[path = "card_tests.rs"]
mod tests;

// Called only after card_home checks ownership, audience and current grants.
// Project only user-facing facts, never raw audit text or provider identifiers.
pub(super) fn activity(state: &MfaState, home: &HomeProjectRecord, now: i64, item: &mut Value) {
    use crate::authority::model::ResourceStatus;
    let id = &home.project_id;
    let origin = &state.ft_projects.personal[id];
    let mut events = vec![(origin.created_at, "created")];
    if let Some(at) = origin
        .edited_at
        .filter(|at| (origin.created_at..=now).contains(at))
    {
        events.push((at, "edited"));
    }
    let mut problems = Vec::new();
    if home.state == HomeProjectState::Active {
        let management = &state.management_ops;
        let scoped = |key: &str| {
            management.resources.get(key).filter(|r| {
                r.resource_id == key
                    && r.tenant_id == *id
                    && r.community_id == home.community_id
                    && state.authority.resources.get(key).is_some_and(|a| {
                        a.id == key && a.project_id == *id && a.status != ResourceStatus::Disabled
                    })
            })
        };
        for (key, op) in &management.operations {
            if op.operation_id != *key
                || op.tenant_id != *id
                || !(origin.created_at..=now).contains(&op.created_at_secs)
                || op
                    .resource_id
                    .as_deref()
                    .is_some_and(|k| scoped(k).is_none())
            {
                continue;
            }
            let kind = match (op.command_id.as_str(), op.state.as_str()) {
                ("FT.projects.archive.v1", "SUCCEEDED") if is_archived(state,id) => "archived",
                ("FT.projects.restore.v1", "SUCCEEDED") if is_archived(state,id) => "restored",
                ("FT.projects.activate.v1", "SUCCEEDED") => "activated",
                ("CR-01.resource.register.v1", "SUCCEEDED") => "registered",
                ("CR-01.resource.control.verify.v1", "SUCCEEDED") => "verified",
                ("CR-01.resource.control.verify.v1", "FAILED") => "unconfirmed",
                ("CR-01.binding.stage.v1", "SUCCEEDED") => "staged",
                ("CR-01.binding.activate.v1", "SUCCEEDED") => "connected",
                ("CR-01.binding.disconnect.v1", "SUCCEEDED") => "disconnected",
                _ => continue,
            };
            events.push((op.created_at_secs, kind));
        }
        let mut pending = 0usize;
        let mut primary_pending = false;
        for r in management.resources.keys().filter_map(|key| scoped(key)) {
            // Count resources once, even when both registration and binding are staged.
            // A verified primary can still be waiting for binding activation.
            let primary = r.role == "PRIMARY" && r.resource_type == "GROUP";
            if r.state == "STAGED" {
                pending += 1;
                primary_pending |= primary;
                continue;
            }
            let reason = if r.is_administrator == Some(false) || r.can_invite_users == Some(false) {
                "rights"
            } else if matches!(r.state.as_str(), "REJECTED" | "UNKNOWN") {
                "unconfirmed"
            } else {
                if primary && r.state == "VERIFIED" && management.bindings.iter().any(|(key, b)| {
                    b.binding_id == *key && b.project_id == *id
                        && b.primary_resource_id == r.resource_id && b.binding_state == "STAGED"
                }) {
                    pending += 1;
                    primary_pending = true;
                }
                continue;
            };
            problems.push(json!({"name":r.name,"reason":reason,"group":r.resource_type=="GROUP"}));
        }
        item["pending_connection_count"] = json!(pending);
        item["primary_connection_pending"] = json!(primary_pending);
    }
    events.sort_by_key(|e| std::cmp::Reverse(e.0));
    item["recent_events"] = Value::Array(
        events
            .into_iter()
            .take(5)
            .map(|(at, kind)| json!({"at":at,"kind":kind}))
            .collect(),
    );
    item["problem_resources"] = Value::Array(problems);
}

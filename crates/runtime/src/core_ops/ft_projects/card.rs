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
            item["description"] = json!(state.ux_home.communities[&home.community_id].description);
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
        .owners
        .get_mut(owner)
        .ok_or(DENIED)?
        .version = next;
    Ok(())
}

#[cfg(test)]
#[path = "card_tests.rs"]
mod tests;

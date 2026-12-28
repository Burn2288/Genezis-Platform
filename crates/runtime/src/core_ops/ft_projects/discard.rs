use super::*;

// Only the three records produced by stage and the personal navigation
// entries are removable. Keep creation receipts to prevent replay resurrection.
pub(super) fn eligible(
    state: &MfaState,
    owner: &str,
    audience: &str,
    id: &str,
    expected: u64,
    now: i64,
) -> Result<String> {
    let home = personal::card_home(state, owner, id, audience, now)?;
    let ws = state.ft_projects.owners.get(owner).ok_or(DENIED)?;
    if home.state != HomeProjectState::Staged
        || ws.selected.as_deref() != Some(id)
        || ws.version != expected
    {
        return Err(CONFLICT);
    }
    let progress = ws.progress.get(id).ok_or(DENIED)?;
    validate_links(state, home, progress)?;
    let cid = home.community_id.clone();
    let community = &state.ux_home.communities[&cid];
    if !matches!(progress.step, Step::Project)
        || progress.resource_id.is_some()
        || progress.binding_id.is_some()
        || home.resource_setup.is_some()
        || community.primary_resource_id.is_some()
        || community.rules.is_some()
        || !matches!(community.publication_state, PublicationState::Unconfigured)
        || state
            .ux_home
            .projects
            .values()
            .any(|p| p.community_id == cid && p.project_id != id)
        || state.onboarding.communities.contains_key(&cid)
        || state.project_team.first_owner_admissions.contains_key(id)
        || state.project_team.activations.contains_key(id)
        || state
            .ft_projects
            .activated
            .values()
            .any(|a| a.project_id == id)
        || state.project_team.projects.contains_key(id)
        || state
            .authority
            .memberships
            .values()
            .any(|m| m.project_id == id)
        || state
            .authority
            .grants
            .values()
            .any(|g| g.scope.project_id() == id)
        || state
            .authority
            .resources
            .values()
            .any(|r| r.project_id == id)
        || state
            .management_ops
            .resources
            .values()
            .any(|r| r.tenant_id == id || r.community_id == cid)
        || state
            .management_ops
            .bindings
            .values()
            .any(|b| b.project_id == id)
        || state.ft_projects.sessions.values().any(|s| s.project == id)
    {
        return Err(CONFLICT);
    }
    Ok(cid)
}

pub(super) fn discard(
    state: &mut MfaState,
    owner: &str,
    audience: &str,
    id: &str,
    expected: u64,
    now: i64,
) -> Result<Value> {
    let cid = eligible(state, owner, audience, id, expected, now)?;
    let next = expected.checked_add(1).ok_or(CONFLICT)?;
    let revision = state.authority.version.checked_add(1).ok_or(CONFLICT)?;
    let ws = state.ft_projects.owners.get_mut(owner).ok_or(DENIED)?;
    ws.progress.remove(id);
    ws.selected = None;
    ws.version = next;
    state.ft_projects.personal.remove(id);
    state.ux_home.communities.remove(&cid);
    state.ux_home.projects.remove(id);
    state.authority.projects.remove(id);
    state.authority.version = revision;
    Ok(view(state, owner, now))
}

#[cfg(test)]
mod tests {
    use super::*;
    const OWNER: &str = "subj-tg-42";

    fn create(s: &mut MfaState, version: u64) -> String {
        let (v, _) = apply(
            s,
            OWNER,
            Command::Create {
                name: "Club".into(),
                description: String::new(),
                expected_version: version,
                idempotency_key: version.to_string(),
            },
            10,
        )
        .unwrap();
        let id = v["created_project_id"].as_str().unwrap().to_owned();
        personal::remember_creation(s, &id, OWNER, "session", "bot-1", 10).unwrap();
        id
    }

    #[test]
    fn reject_promoted_project() {
        let mut s = MfaState::default();
        let id = create(&mut s, 0);
        personal::activate_personal(&mut s, OWNER, &id, 1, 11).unwrap();
        let version = s.ft_projects.owners[OWNER].version;
        assert!(discard(&mut s, OWNER, "bot-1", &id, version, 12).is_err());
        assert_eq!(view(&s, OWNER, 12)["selected_project_id"], id);
    }

    #[test]
    fn discard_selected_only() {
        let mut s = MfaState::default();
        let a = create(&mut s, 0);
        let b = create(&mut s, 1);
        let cid = s.ux_home.projects[&b].community_id.clone();
        assert!(discard(&mut s, OWNER, "bot-1", &a, 2, 11).is_err());
        assert!(discard(&mut s, "subj-tg-43", "bot-1", &b, 2, 11).is_err());
        assert!(discard(&mut s, OWNER, "bot-2", &b, 2, 11).is_err());
        assert!(discard(&mut s, OWNER, "bot-1", &b, 1, 11).is_err());
        let v = discard(&mut s, OWNER, "bot-1", &b, 2, 11).unwrap();
        assert_eq!(v["version"], 3);
        assert!(v["selected_project_id"].is_null());
        assert_eq!(v["projects"].as_array().unwrap().len(), 1);
        assert_eq!(v["projects"][0]["project_id"], a);
        assert!(!s.ux_home.communities.contains_key(&cid));
        assert!(!s.ft_projects.personal.contains_key(&b));
        assert!(discard(&mut s, OWNER, "bot-1", &b, 2, 11).is_err());
        apply(
            &mut s,
            OWNER,
            Command::Switch {
                project_id: a.clone(),
                expected_version: 3,
            },
            12,
        )
        .unwrap();
        let empty = discard(&mut s, OWNER, "bot-1", &a, 4, 13).unwrap();
        assert_eq!(empty["projects"], json!([]));
        assert!(empty["selected_project_id"].is_null());
    }
}

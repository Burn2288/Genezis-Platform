//! Current server policy. S4 loads the current aggregate and authenticates the
//! DEV10 ACCESS actor in the same existing UOW for EVERY action. No cached allow,
//! role shortcut, HTTP identity producer, SQL or external effect lives here.
use super::model::{
    Action, AuthorityState, AuthorityTime, CapabilityGrant, Membership, ProjectStatus,
    ResourceStatus, Role, Scope, Status,
};
use crate::{
    identity::{
        session::{SessionPurpose, SessionScopeKind},
        store::IdentityUnitOfWork,
    },
    mfa::shared::VerifiedActor,
};
use chrono::{DateTime, Utc};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PolicyError {
    Denied,
    Conflict,
}

/// Diagnostic of this check, NOT a reusable credential or commit authorization.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct AuthorityDecision {
    pub(crate) role: Role,
    pub(crate) grant_id: String,
    pub(crate) grant_version: u64,
    pub(crate) state_version: u64,
}

/// Resource scope cannot grow to the project or cross a project boundary.
pub(crate) fn scope_contains(parent: &Scope, child: &Scope) -> bool {
    parent.validate().is_ok() && child.validate().is_ok() && parent.contains(child)
}

pub(crate) fn expiry_contains(parent: Option<AuthorityTime>, child: Option<AuthorityTime>) -> bool {
    match (parent, child) {
        (None, _) => true,
        (Some(parent), Some(child)) => child <= parent,
        (Some(_), None) => false,
    }
}

fn current_member<'a>(
    state: &'a AuthorityState,
    project: &str,
    subject: &str,
) -> Result<&'a Membership, PolicyError> {
    state
        .membership(project, subject)
        .filter(|m| m.status == Status::Active && m.epoch > 0 && m.version > 0)
        .ok_or(PolicyError::Denied)
}

fn current_scope(state: &AuthorityState, scope: &Scope) -> Result<(), PolicyError> {
    scope.validate().map_err(|_| PolicyError::Denied)?;
    let project = state
        .projects
        .get(scope.project_id())
        .ok_or(PolicyError::Denied)?;
    if project.status != ProjectStatus::Active {
        return Err(PolicyError::Denied);
    }
    if let Some(id) = scope.resource_id() {
        let resource = state.resources.get(id).ok_or(PolicyError::Denied)?;
        if resource.project_id != project.id || resource.status != ResourceStatus::Active {
            return Err(PolicyError::Denied);
        }
    }
    Ok(())
}

fn current_actor(
    state: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    scope: &Scope,
    now: DateTime<Utc>,
) -> Result<Role, PolicyError> {
    if !actor.matches_uow(uow)
        || actor.ensure_current(now).is_err()
        || actor.purpose() != SessionPurpose::Standard
        || actor.scope_kind() != SessionScopeKind::Tenant
        || actor.tenant_id() != Some(scope.project_id())
    {
        return Err(PolicyError::Denied);
    }
    state.validate().map_err(|_| PolicyError::Denied)?;
    current_scope(state, scope)?;
    Ok(current_member(state, scope.project_id(), actor.subject_id())?.role)
}

/// Inspect the CURRENT complete chain, including issuer/subject membership epochs
/// and ownership epoch. Root grants are explicit stored owner fixture records;
/// merely storing a role or an unparented nonowner grant never creates rights.
fn current_grant(
    state: &AuthorityState,
    grant: &CapabilityGrant,
    now: AuthorityTime,
) -> Result<(), PolicyError> {
    let mut node = grant;
    let mut visited = BTreeSet::new();
    loop {
        if !visited.insert(node.id.as_str())
            || node.status != Status::Active
            || node.expires_at.is_some_and(|expiry| now >= expiry)
        {
            return Err(PolicyError::Denied);
        }
        current_scope(state, &node.scope)?;
        let project_id = node.scope.project_id();
        let project = state.projects.get(project_id).ok_or(PolicyError::Denied)?;
        let subject = current_member(state, project_id, &node.subject_id)?;
        let issuer = current_member(state, project_id, &node.issuer_subject_id)?;
        if subject.epoch != node.subject_epoch
            || issuer.epoch != node.issuer_epoch
            || project.ownership_epoch != node.ownership_epoch
        {
            return Err(PolicyError::Denied);
        }
        match &node.parent_grant_id {
            None => {
                if node.subject_id != project.owner_subject_id
                    || node.issuer_subject_id != project.owner_subject_id
                    || subject.role != Role::Owner
                {
                    return Err(PolicyError::Denied);
                }
                return Ok(());
            }
            Some(id) => {
                let parent = state.grants.get(id).ok_or(PolicyError::Denied)?;
                if !parent.delegable
                    || node.issuer_subject_id != parent.subject_id
                    || !scope_contains(&parent.scope, &node.scope)
                    || !node.actions.is_subset(&parent.actions)
                    || !expiry_contains(parent.expires_at, node.expires_at)
                {
                    return Err(PolicyError::Denied);
                }
                node = parent;
            }
        }
    }
}

/// The sole current action decision. Each role has no implicit permissions;
/// exact individually granted actions and their current lineage decide access.
/// Sensitive-action assurance is consumed by S4 with the mutation, not bypassed
/// by this capability-only decision.
pub(crate) fn authorize(
    state: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    action: Action,
    scope: &Scope,
    now: DateTime<Utc>,
) -> Result<AuthorityDecision, PolicyError> {
    let role = current_actor(state, actor, uow, scope, now)?;
    authorize_member(
        state,
        actor.subject_id(),
        role,
        action,
        scope,
        now.timestamp(),
    )
}

fn authorize_member(
    state: &AuthorityState,
    subject: &str,
    role: Role,
    action: Action,
    scope: &Scope,
    now: AuthorityTime,
) -> Result<AuthorityDecision, PolicyError> {
    for grant in state.grants.values() {
        if grant.subject_id == subject
            && grant.actions.contains(&action)
            && scope_contains(&grant.scope, scope)
            && current_grant(state, grant, now).is_ok()
        {
            return Ok(AuthorityDecision {
                role,
                grant_id: grant.id.clone(),
                grant_version: grant.version,
                state_version: state.version,
            });
        }
    }
    Err(PolicyError::Denied)
}

/// S2 uses this SAME policy for issue/change. The issuer needs current
/// capability.delegate AND the exact current delegable parent providing every
/// requested action. No self-grant, role label or selector expands that parent.
#[allow(clippy::too_many_arguments)]
pub(crate) fn check_delegation(
    state: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    parent_id: &str,
    expected_parent_version: u64,
    target_subject: &str,
    scope: &Scope,
    actions: &BTreeSet<Action>,
    expires_at: Option<AuthorityTime>,
    now: DateTime<Utc>,
) -> Result<AuthorityDecision, PolicyError> {
    let decision = authorize(state, actor, uow, Action::CapabilityDelegate, scope, now)?;
    current_member(state, scope.project_id(), target_subject)?;
    if actions.is_empty() || expires_at.is_some_and(|expiry| now.timestamp() >= expiry) {
        return Err(PolicyError::Denied);
    }
    let parent = state.grants.get(parent_id).ok_or(PolicyError::Denied)?;
    if parent.version != expected_parent_version {
        return Err(PolicyError::Conflict);
    }
    if parent.subject_id != actor.subject_id()
        || !parent.delegable
        || !scope_contains(&parent.scope, scope)
        || !actions.is_subset(&parent.actions)
        || !expiry_contains(parent.expires_at, expires_at)
    {
        return Err(PolicyError::Denied);
    }
    current_grant(state, parent, now.timestamp())?;
    Ok(decision)
}

#[cfg(test)]
mod tests {
    use super::super::model::{Project, Resource};
    use super::*;

    fn project(id: &str) -> Scope {
        Scope::Project {
            project_id: id.into(),
        }
    }
    fn resource(id: &str) -> Scope {
        Scope::Resource {
            project_id: "p".into(),
            resource_id: id.into(),
        }
    }
    fn fixture() -> AuthorityState {
        let mut state = AuthorityState::default();
        state.projects.insert(
            "p".into(),
            Project {
                id: "p".into(),
                owner_subject_id: "owner".into(),
                ownership_epoch: 1,
                version: 1,
                status: ProjectStatus::Active,
            },
        );
        for id in ["r", "other"] {
            state.resources.insert(
                id.into(),
                Resource {
                    id: id.into(),
                    project_id: "p".into(),
                    version: 1,
                    status: ResourceStatus::Active,
                },
            );
        }
        for (subject, role) in [
            ("owner", Role::Owner),
            ("admin", Role::Admin),
            ("mod", Role::Moderator),
            ("member", Role::Member),
        ] {
            state.memberships.insert(
                subject.into(),
                Membership {
                    id: subject.into(),
                    subject_id: subject.into(),
                    project_id: "p".into(),
                    role,
                    epoch: 1,
                    version: 1,
                    status: Status::Active,
                },
            );
        }
        state.grants.insert(
            "root".into(),
            CapabilityGrant {
                id: "root".into(),
                subject_id: "owner".into(),
                scope: project("p"),
                actions: Action::ALL.into_iter().collect(),
                delegable: true,
                issuer_subject_id: "owner".into(),
                parent_grant_id: None,
                issuer_epoch: 1,
                subject_epoch: 1,
                ownership_epoch: 1,
                version: 1,
                status: Status::Active,
                expires_at: Some(1000),
            },
        );
        for (id, subject, action) in [
            ("admin-grant", "admin", Action::AccessManage),
            ("mod-grant", "mod", Action::ModerationRestrict),
        ] {
            state.grants.insert(
                id.into(),
                CapabilityGrant {
                    id: id.into(),
                    subject_id: subject.into(),
                    scope: resource("r"),
                    actions: [action].into_iter().collect(),
                    delegable: false,
                    issuer_subject_id: "owner".into(),
                    parent_grant_id: Some("root".into()),
                    issuer_epoch: 1,
                    subject_epoch: 1,
                    ownership_epoch: 1,
                    version: 1,
                    status: Status::Active,
                    expires_at: Some(500),
                },
            );
        }
        state
    }
    // Domain checks only. A genuine Session/UOW producer is NOT simulated here;
    // S5 exercises the public integration path with authenticated DEV10 sessions.
    fn decide(
        state: &AuthorityState,
        subject: &str,
        action: Action,
        scope: &Scope,
        now: i64,
    ) -> Result<AuthorityDecision, PolicyError> {
        state.validate().map_err(|_| PolicyError::Denied)?;
        current_scope(state, scope)?;
        let role = current_member(state, scope.project_id(), subject)?.role;
        authorize_member(state, subject, role, action, scope, now)
    }
    #[test]
    fn explicit_rights_and_exact_scope() {
        let mut state = fixture();
        assert_eq!(
            decide(&state, "admin", Action::AccessManage, &resource("r"), 100)
                .unwrap()
                .role,
            Role::Admin
        );
        assert_eq!(
            decide(
                &state,
                "mod",
                Action::ModerationRestrict,
                &resource("r"),
                100
            )
            .unwrap()
            .role,
            Role::Moderator
        );
        for (subject, action, scope) in [
            ("member", Action::AccessManage, resource("r")),
            ("admin", Action::ModerationRestrict, resource("r")),
            ("admin", Action::AccessManage, resource("other")),
            ("admin", Action::AccessManage, project("other")),
            ("unknown", Action::ProjectRead, project("p")),
        ] {
            assert_eq!(
                decide(&state, subject, action, &scope, 100),
                Err(PolicyError::Denied)
            );
        }
        state.grants.clear();
        assert_eq!(
            decide(&state, "owner", Action::ProjectRead, &project("p"), 100),
            Err(PolicyError::Denied)
        );
    }
    #[test]
    fn current_parent_changes_and_expiry_apply_to_next_action() {
        let mut state = fixture();
        assert!(decide(&state, "admin", Action::AccessManage, &resource("r"), 100).is_ok());
        state.grants.get_mut("root").unwrap().status = Status::Revoked;
        assert_eq!(
            decide(&state, "admin", Action::AccessManage, &resource("r"), 101),
            Err(PolicyError::Denied)
        );
        let root = state.grants.get_mut("root").unwrap();
        root.status = Status::Active;
        root.version += 1;
        root.actions.remove(&Action::AccessManage);
        assert_eq!(
            decide(&state, "admin", Action::AccessManage, &resource("r"), 102),
            Err(PolicyError::Denied)
        );
        assert_eq!(
            decide(
                &fixture(),
                "admin",
                Action::AccessManage,
                &resource("r"),
                500
            ),
            Err(PolicyError::Denied)
        );
        state = fixture();
        state.memberships.get_mut("owner").unwrap().epoch += 1;
        assert_eq!(
            decide(&state, "admin", Action::AccessManage, &resource("r"), 100),
            Err(PolicyError::Denied)
        );
    }
    #[test]
    fn delegation_scope_expiry_and_action_cannot_expand_parent() {
        assert!(scope_contains(&project("p"), &resource("r")));
        assert!(!scope_contains(&resource("r"), &project("p")));
        assert!(!scope_contains(&resource("r"), &resource("other")));
        assert!(!scope_contains(&project("other"), &resource("r")));
        assert!(!expiry_contains(Some(100), None));
        assert!(!expiry_contains(Some(100), Some(101)));
        assert!(expiry_contains(Some(100), Some(100)));
        let mut state = fixture();
        state.grants.get_mut("admin-grant").unwrap().expires_at = None;
        assert!(current_grant(&state, &state.grants["admin-grant"], 100).is_err());
        state = fixture();
        state.grants.get_mut("root").unwrap().delegable = false;
        assert!(current_grant(&state, &state.grants["admin-grant"], 100).is_err());
    }
}

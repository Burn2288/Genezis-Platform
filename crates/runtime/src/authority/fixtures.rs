//! Explicit prepared synthetic state. Not project/team creation or production authority.
use super::model::*;
use crate::command_dispatch::mfa::SyntheticRoster;
use std::collections::BTreeSet;
pub const PROJECT_A: &str = "dev10.fixture.tenant.a";
pub const PROJECT_B: &str = "dev12.fixture.project.b";
pub const RESOURCE_A: &str = "dev12.fixture.resource.a";
pub const RESOURCE_B: &str = "dev12.fixture.resource.b";
pub(crate) fn prepared(roster: &SyntheticRoster) -> AuthorityState {
    let mut state = AuthorityState::default();
    for (id, owner) in [
        (PROJECT_A, &roster.target),
        (PROJECT_B, &roster.reviewer_one),
    ] {
        state.projects.insert(
            id.into(),
            Project {
                id: id.into(),
                owner_subject_id: owner.clone(),
                ownership_epoch: 1,
                version: 1,
                status: ProjectStatus::Active,
            },
        );
    }
    for (id, project) in [(RESOURCE_A, PROJECT_A), (RESOURCE_B, PROJECT_B)] {
        state.resources.insert(
            id.into(),
            Resource {
                id: id.into(),
                project_id: project.into(),
                version: 1,
                status: ResourceStatus::Active,
            },
        );
    }
    for (n, (subject, role)) in [
        (&roster.target, Role::Owner),
        (&roster.reviewer_one, Role::Admin),
        (&roster.reviewer_two, Role::Moderator),
        (&roster.invited, Role::Member),
    ]
    .into_iter()
    .enumerate()
    {
        let id = format!("dev12.membership.{n}");
        state.memberships.insert(
            id.clone(),
            Membership {
                id,
                subject_id: subject.clone(),
                project_id: PROJECT_A.into(),
                role,
                epoch: 1,
                version: 1,
                status: Status::Active,
            },
        );
    }
    let owner_b = "dev12.membership.other-owner".to_owned();
    state.memberships.insert(
        owner_b.clone(),
        Membership {
            id: owner_b,
            subject_id: roster.reviewer_one.clone(),
            project_id: PROJECT_B.into(),
            role: Role::Owner,
            epoch: 1,
            version: 1,
            status: Status::Active,
        },
    );
    // Explicit grants, not Role::default_actions or a universal role bypass.
    let root = "dev12.grant.owner".to_owned();
    state.grants.insert(
        root.clone(),
        CapabilityGrant {
            id: root.clone(),
            subject_id: roster.target.clone(),
            scope: Scope::Project {
                project_id: PROJECT_A.into(),
            },
            actions: Action::ALL.into_iter().collect(),
            delegable: true,
            issuer_subject_id: roster.target.clone(),
            parent_grant_id: None,
            issuer_epoch: 1,
            subject_epoch: 1,
            ownership_epoch: 1,
            version: 1,
            status: Status::Active,
            expires_at: None,
        },
    );
    for (id, subject, actions, resource) in [
        (
            "dev12.grant.admin",
            &roster.reviewer_one,
            vec![
                Action::ProjectRead,
                Action::TeamRead,
                Action::CapabilityDelegate,
            ],
            None,
        ),
        (
            "dev12.grant.moderator",
            &roster.reviewer_two,
            vec![Action::ProjectRead, Action::ModerationRestrict],
            Some(RESOURCE_A),
        ),
        (
            "dev12.grant.member",
            &roster.invited,
            vec![Action::ProjectRead],
            None,
        ),
    ] {
        state.grants.insert(
            id.into(),
            CapabilityGrant {
                id: id.into(),
                subject_id: subject.clone(),
                scope: match resource {
                    Some(resource) => Scope::Resource {
                        project_id: PROJECT_A.into(),
                        resource_id: resource.into(),
                    },
                    None => Scope::Project {
                        project_id: PROJECT_A.into(),
                    },
                },
                actions: actions.into_iter().collect::<BTreeSet<_>>(),
                delegable: false,
                issuer_subject_id: roster.target.clone(),
                parent_grant_id: Some(root.clone()),
                issuer_epoch: 1,
                subject_epoch: 1,
                ownership_epoch: 1,
                version: 1,
                status: Status::Active,
                expires_at: None,
            },
        );
    }
    state
}

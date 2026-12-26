//! ST-067/068 actor lookup only. No change to workspace selection or authority.
use super::*;
use crate::{
    authority::model::{Role, Status},
    mfa::shared::VerifiedActor,
    project_team::model::MemberStatus,
};

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TransferSession {
    id: String,
    pub(super) project: String,
    expires: i64,
    subject: String,
}

fn participant(
    state: &MfaState,
    tenant: &str,
    subject: &str,
    audience: &str,
    now: i64,
) -> Result<Role> {
    let project = state.authority.projects.get(tenant).ok_or(DENIED)?;
    if !is_personal_project(state, tenant) || project.status != ProjectStatus::Active {
        return Err(DENIED);
    }
    verify_personal(state, &project.owner_subject_id, tenant, audience, now)?;
    let m = state.authority.membership(tenant, subject).ok_or(DENIED)?;
    let local = state.project_team.members.get(&m.id).ok_or(DENIED)?;
    if m.status != Status::Active
        || m.epoch == 0
        || m.id.is_empty()
        || state.authority.memberships.get(&m.id) != Some(m)
        || local.id != m.id
        || local.subject_id != subject
        || local.project_id != tenant
        || local.status != MemberStatus::Active
        || local.role != m.role
        || local.epoch != m.epoch
        || (m.role == Role::Owner) != (subject == project.owner_subject_id)
        || state
            .project_team
            .members
            .values()
            .filter(|v| v.subject_id == subject && v.project_id == tenant)
            .count()
            != 1
    {
        return Err(DENIED);
    }
    Ok(m.role)
}

fn child_id<'a>(
    state: &'a MfaState,
    tenant: &str,
    session: &str,
    subject: &str,
    audience: &str,
    expires: i64,
    now: i64,
) -> Result<&'a str> {
    let nav = &state.ft_projects;
    let id = if participant(state, tenant, subject, audience, now)? == Role::Owner {
        let link = refresh_link(state, session, subject, audience, expires, now).ok_or(DENIED)?;
        if link.project != tenant || nav.transfer_sessions.values().any(|s| s.id == link.id) {
            return Err(DENIED);
        }
        &link.id
    } else {
        let link = nav.transfer_sessions.get(session).ok_or(DENIED)?;
        if link.project != tenant
            || link.subject != subject
            || link.expires != expires
            || link.expires <= now
            || nav.sessions.values().any(|s| s.id == link.id)
            || nav
                .transfer_sessions
                .iter()
                .any(|(k, s)| k != session && s.id == link.id)
        {
            return Err(DENIED);
        }
        &link.id
    };
    if id.is_empty() || id == session {
        return Err(DENIED);
    }
    Ok(id)
}

async fn checked_actor(
    state: &MfaState,
    uow: &mut IdentityUnitOfWork,
    parent: &CurrentTelegramSession,
    tenant: &str,
    now: i64,
) -> Result<VerifiedActor> {
    let row = parent.record();
    let expires = row.expires_at.timestamp();
    let id = child_id(
        state,
        tenant,
        parent.session_id(),
        parent.subject_id(),
        &row.audience,
        expires,
        now,
    )?;
    let actor = uow
        .ft_project_actor(parent, tenant, id)
        .await
        .map_err(|_| DENIED)?;
    if actor.not_after().timestamp() != expires
        || actor.purpose() != SessionPurpose::Standard
        || actor.tenant_id() != Some(tenant)
        || actor.subject_id() != parent.subject_id()
        || actor.audience() != row.audience
        || actor.session_id() != id
    {
        return Err(DENIED);
    }
    Ok(actor)
}

/// Call only for an explicitly confirmed FT workspace entry, after CSRF and
/// current_telegram_session in this UOW. Never call implicitly on lookup.
pub(crate) async fn enter_transfer(
    mut uow: IdentityUnitOfWork,
    parent: &CurrentTelegramSession,
    tenant: &str,
    root: &Path,
    environment: &str,
) -> Result<()> {
    authorize(parent, root, environment)?;
    let mut locked = store::lock_op(&mut uow).await.map_err(|_| STORAGE)?;
    let clock = uow.db_utc().await.map_err(|_| STORAGE)?;
    parent.ensure_uow(&uow, &clock).map_err(|_| DENIED)?;
    let now = clock.value().timestamp();
    let role = participant(
        &locked.state,
        tenant,
        parent.subject_id(),
        &parent.record().audience,
        now,
    )?;
    let links = &mut locked.state.ft_projects.transfer_sessions;
    if role == Role::Owner
        || links.get(parent.session_id()).is_some_and(|s| {
            s.project == tenant
                && s.expires > now
                && s.expires == parent.record().expires_at.timestamp()
        })
    {
        checked_actor(&locked.state, &mut uow, parent, tenant, now).await?;
        return uow.rollback().await.map_err(|_| STORAGE);
    }
    let id = uow
        .issue_ft_project(parent, tenant)
        .await
        .map_err(|_| STORAGE)?;
    links.retain(|_, s| s.expires > now);
    links.insert(
        parent.session_id().into(),
        TransferSession {
            id,
            project: tenant.into(),
            subject: parent.subject_id().into(),
            expires: parent.record().expires_at.timestamp(),
        },
    );
    checked_actor(&locked.state, &mut uow, parent, tenant, now).await?;
    authorize(parent, root, environment)?;
    let (completion, _) = store::write_op(
        &mut uow,
        locked,
        "ft.projects.transfer.enter.v1",
        fresh("ft-receipt")?,
        parent.session_id(),
    )
    .await
    .map_err(|_| STORAGE)?;
    uow.commit_mfa(completion)
        .await
        .map(|_| ())
        .map_err(|_| "FT_PROJECT_COMMIT_UNCERTAIN")
}

/// Leaves the aggregate locked for the caller's transfer and proof checks.
pub(crate) async fn transfer_actor(
    uow: &mut IdentityUnitOfWork,
    parent: &CurrentTelegramSession,
    tenant: &str,
    root: &Path,
    environment: &str,
) -> Result<VerifiedActor> {
    authorize(parent, root, environment)?;
    let state = locked_snapshot(uow).await?;
    let clock = uow.db_utc().await.map_err(|_| STORAGE)?;
    parent.ensure_uow(uow, &clock).map_err(|_| DENIED)?;
    checked_actor(&state, uow, parent, tenant, clock.value().timestamp()).await
}

#[test]
fn transfer_requires_current_member_and_exact_link() {
    use crate::{authority::model::Membership, project_team::model::MemberRecord};
    let mut state = MfaState::default();
    let owner = "subj-tg-42";
    let subject = "subj-tg-43";
    let (response, _) = apply(
        &mut state,
        owner,
        Command::Create {
            name: "Example".into(),
            description: String::new(),
            expected_version: 0,
            idempotency_key: "create".into(),
        },
        10,
    )
    .unwrap();
    let tenant = response["created_project_id"].as_str().unwrap();
    personal::remember_creation(&mut state, tenant, owner, "owner-parent", "bot", 10).unwrap();
    activate_personal(&mut state, owner, tenant, 1, 11).unwrap();
    let member =
        |s: &MfaState| child_id(s, tenant, "parent", subject, "bot", 900, 100).map(str::to_owned);
    let selected = |s: &MfaState| {
        child_id(s, tenant, "owner-parent", owner, "bot", 900, 100).map(str::to_owned)
    };
    assert!(selected(&state).is_err());
    state.ft_projects.sessions.insert(
        "owner-parent".into(),
        ProjectSession {
            id: "owner-child".into(),
            project: tenant.into(),
            expires: 900,
        },
    );
    assert_eq!(selected(&state).unwrap(), "owner-child");
    state.ft_projects.transfer_sessions.insert(
        "parent".into(),
        TransferSession {
            id: "child".into(),
            subject: subject.into(),
            project: tenant.into(),
            expires: 900,
        },
    );
    assert!(member(&state).is_err());
    state.authority.memberships.insert(
        "member".into(),
        Membership {
            id: "member".into(),
            subject_id: subject.into(),
            project_id: tenant.into(),
            role: Role::Member,
            epoch: 2,
            version: 1,
            status: Status::Active,
        },
    );
    assert!(member(&state).is_err());
    state.project_team.members.insert(
        "member".into(),
        MemberRecord {
            id: "member".into(),
            subject_id: subject.into(),
            project_id: tenant.into(),
            role: Role::Member,
            epoch: 2,
            version: 1,
            status: MemberStatus::Active,
            source_invitation_id: None,
            joined_at: 12,
        },
    );
    let before = serde_json::to_vec(&state).unwrap();
    assert_eq!(member(&state).unwrap(), "child");
    assert_eq!(selected(&state).unwrap(), "owner-child");
    assert!(child_id(&state, tenant, "parent", subject, "other", 900, 100).is_err());
    assert!(child_id(&state, tenant, "parent", subject, "bot", 900, 900).is_err());
    assert!(child_id(&state, tenant, "owner-parent", subject, "bot", 900, 100).is_err());
    assert!(
        child_id(
            &state,
            "ft-project-other",
            "parent",
            subject,
            "bot",
            900,
            100
        )
        .is_err()
    );
    assert_eq!(serde_json::to_vec(&state).unwrap(), before);
    state.ft_projects.owners.get_mut(owner).unwrap().selected = None;
    assert!(selected(&state).is_err());
    state.project_team.members.get_mut("member").unwrap().epoch += 1;
    assert!(member(&state).is_err());
    state.project_team.members.get_mut("member").unwrap().epoch = 2;
    state
        .authority
        .memberships
        .get_mut("member")
        .unwrap()
        .status = Status::Revoked;
    assert!(member(&state).is_err());
}

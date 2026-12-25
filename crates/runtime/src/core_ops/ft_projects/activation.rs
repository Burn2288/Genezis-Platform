//! S3 handoff (operator-v1 only).
//! 1. Keep the selected draft ID, name and workspace version from FT create/list.
//! 2. Use signed independent bootstrap and POST /v2/identity/bootstrap/first-owner
//!    with the exact draft name in command.op=create. Keep the returned native
//!    project_id and community_id. Complete normal review, factor, proof and approval.
//! 3. On command.op=activate only, include a top-level
//!    "ft_draft":{"project_id":"ft-project-...","expected_version":1}.
//!    Only a successful committed response with tenant_authority=true and the
//!    new cookie permits proceeding. Refresh CSRF. Never send a subject ID.
//! 4. POST /v2/ft/projects {"op":"list"} under that cookie. Use the returned
//!    native ID and tenant workspace version for save. Register/verify resources,
//!    intake custody and stage/activate bindings via existing CR-01 with CR-14
//!    assurance. Navigation grants no access. The original draft becomes read-only.
//! ROOT calls attach_admission inside handle_native_first_owner_http immediately
//! after apply_native_first_owner, before taking outcome.admission. Any error
//! aborts that UOW. Keep normal tenant transition, receipt, commit and cookie release.
//! For native cookies call execute_tenant with actor_from_cookie_in_uow in the
//! same browser UOW after CSRF. Telegram platform cookies keep using execute.
use super::*;
use crate::{
    authority::model::{Role, Status},
    identity::{audience::BoundBootstrapSubject, store::DbUtc},
    mfa::shared::VerifiedActor,
    project_team::{
        model::{MemberStatus, ProjectStatus as NativeStatus},
        shared::ProjectSessionAdmission,
    },
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Draft {
    project_id: String,
    expected_version: u64,
}

fn active<'a>(
    state: &'a MfaState,
    owner: &str,
    id: &str,
    nomination: &str,
    audience: &str,
    now: i64,
) -> Result<&'a HomeProjectRecord> {
    let home = owned(state, owner, id, now)?;
    let native = state.project_team.projects.get(id).ok_or(DENIED)?;
    let member = state.project_team.member(id, owner).ok_or(DENIED)?;
    let authority = state.authority.membership(id, owner).ok_or(DENIED)?;
    let activation = state.project_team.activations.get(id).ok_or(DENIED)?;
    if native.id != id
        || native.status != NativeStatus::Active
        || native.nomination_id != nomination
        || native.audience != audience
        || native.owner_subject_id.as_deref() != Some(owner)
        || native.ownership_epoch != state.authority.projects[id].ownership_epoch
        || activation.project_id != id
        || activation.owner_subject_id != owner
        || activation.bootstrap_session_id != native.bootstrap_session_id
        || home.state != HomeProjectState::Active
        || member.status != MemberStatus::Active
        || member.role != Role::Owner
        || authority.status != Status::Active
        || authority.role != Role::Owner
    {
        return Err(DENIED);
    }
    Ok(home)
}

fn check_policy(root: &Path, environment: &str, uid: u64) -> Result<()> {
    super::super::ft_access::load(root, environment)
        .map_err(|e| e.code())?
        .ok_or(DENIED)?
        .authorize(uid)
        .map_err(|e| e.code())
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn attach_admission(
    locked: &mut store::LockedMfa,
    uow: &mut IdentityUnitOfWork,
    clock: &DbUtc,
    owner: &VerifiedActor,
    source: &BoundBootstrapSubject,
    admission: Option<&ProjectSessionAdmission>,
    draft: &Draft,
    root: &Path,
    environment: &str,
) -> Result<()> {
    let admission = admission.ok_or(DENIED)?;
    let id = admission.project_id();
    if !locked.matches_uow(uow)
        || !owner.matches_uow(uow)
        || !uow.matches_binding(clock.binding())
        || !admission.owner()
        || id != source.prospective_project_id()
        || owner.subject_id() != source.reserved_identity_id()
        || owner.purpose() != SessionPurpose::BootstrapRestricted
        || owner.bootstrap_nomination_id() != Some(source.nomination_id())
        || owner.audience() != source.subject().audience().as_str()
    {
        return Err(DENIED);
    }
    owner.ensure_current(clock.value()).map_err(|_| DENIED)?;
    source.ensure_current(clock.value()).map_err(|_| DENIED)?;
    let uid = source
        .subject()
        .provider_subject()
        .parse::<u64>()
        .map_err(|_| DENIED)?;
    check_policy(root, environment, uid)?;
    let now = clock.value().timestamp();
    let state = &mut locked.state;
    let home = active(
        state,
        owner.subject_id(),
        id,
        source.nomination_id(),
        owner.audience(),
        now,
    )?;
    if state.project_team.projects[id].bootstrap_session_id != owner.session_id() {
        return Err(DENIED);
    }
    let name = home.name.clone();
    link(
        state,
        &super::super::telegram_auth::telegram_subject_id(uid),
        draft,
        owner.subject_id(),
        id,
        &name,
        now,
    )
}

fn link(
    state: &mut MfaState,
    subject: &str,
    draft: &Draft,
    owner: &str,
    id: &str,
    name: &str,
    now: i64,
) -> Result<()> {
    let key = &draft.project_id;
    let old = owned(state, subject, key, now)?;
    let ws = state.ft_projects.owners.get(subject).ok_or(DENIED)?;
    let progress = ws.progress.get(key).ok_or(DENIED)?;
    validate_links(state, old, progress)?;
    if !key.starts_with("ft-project-")
        || key == id
        || old.state != HomeProjectState::Staged
        || state.project_team.projects.contains_key(key)
        || old.name != name
        || progress.resource_id.is_some()
        || progress.binding_id.is_some()
        || state
            .authority
            .resources
            .values()
            .any(|r| r.project_id == *key)
        || state.byob.bindings.values().any(|b| b.project_id == *key)
    {
        return Err(DENIED);
    }
    if ws.version != draft.expected_version
        || ws.selected.as_ref() != Some(key)
        || state.ft_projects.activated.contains_key(key)
        || state
            .ft_projects
            .activated
            .values()
            .any(|v| v.project_id == id)
    {
        return Err(CONFLICT);
    }
    let epoch = state
        .authority
        .projects
        .get(id)
        .ok_or(DENIED)?
        .ownership_epoch;
    let step = match progress.step {
        Step::Project => Step::Resource,
        other => other,
    };
    let next = ws.version.checked_add(1).ok_or(CONFLICT)?;
    let target = state
        .ft_projects
        .owners
        .get(owner)
        .map_or(0, |w| w.version)
        .checked_add(1)
        .ok_or(CONFLICT)?;
    state
        .ft_projects
        .owners
        .get_mut(subject)
        .ok_or(DENIED)?
        .version = next;
    state.ft_projects.activated.insert(
        key.clone(),
        Activation {
            project_id: id.into(),
            draft_subject: subject.into(),
            native_subject: owner.into(),
            ownership_epoch: epoch,
        },
    );
    let ws = state.ft_projects.owners.entry(owner.into()).or_default();
    ws.version = target;
    ws.selected = Some(id.into());
    ws.progress.insert(
        id.into(),
        Progress {
            step,
            ownership_epoch: epoch,
            resource_id: None,
            binding_id: None,
        },
    );
    Ok(())
}

pub(crate) async fn execute_tenant(
    mut uow: IdentityUnitOfWork,
    actor: &VerifiedActor,
    root: &Path,
    environment: &str,
    body: &[u8],
) -> Result<Value> {
    if body.len() > 8192 {
        return Err(INVALID);
    }
    let cmd: Command = serde_json::from_slice(body).map_err(|_| INVALID)?;
    let id = actor.tenant_id().ok_or(DENIED)?;
    let nomination = actor.bootstrap_nomination_id().ok_or(DENIED)?;
    if !actor.matches_uow(&uow)
        || actor.scope_kind() != SessionScopeKind::Tenant
        || actor.purpose() != SessionPurpose::Standard
    {
        return Err(DENIED);
    }
    match &cmd {
        Command::List {} => {}
        Command::Save { project_id, .. } | Command::Switch { project_id, .. }
            if project_id == id => {}
        _ => return Err(DENIED),
    }
    let mut locked = store::lock_op(&mut uow).await.map_err(|_| STORAGE)?;
    let clock = uow.db_utc().await.map_err(|_| STORAGE)?;
    actor.ensure_current(clock.value()).map_err(|_| DENIED)?;
    let now = clock.value().timestamp();
    let state = &mut locked.state;
    active(
        state,
        actor.subject_id(),
        id,
        nomination,
        actor.audience(),
        now,
    )?;
    let binding = state
        .ft_projects
        .activated
        .values()
        .find(|a| {
            a.project_id == id
                && a.native_subject == actor.subject_id()
                && a.ownership_epoch == state.authority.projects[id].ownership_epoch
        })
        .ok_or(DENIED)?;
    let scope = crate::authority::model::Scope::Project {
        project_id: id.into(),
    };
    crate::authority::policy::authorize(
        &state.authority,
        actor,
        &uow,
        crate::authority::model::Action::ProjectRead,
        &scope,
        clock.value(),
    )
    .map_err(|_| DENIED)?;
    let uid = binding
        .draft_subject
        .strip_prefix("subj-tg-")
        .and_then(|s| s.parse().ok())
        .ok_or(DENIED)?;
    check_policy(root, environment, uid)?;
    let (mut result, op) = apply(state, actor.subject_id(), cmd, now)?;
    result["projects"]
        .as_array_mut()
        .ok_or(STORAGE)?
        .retain(|p| p["project_id"] == id);
    if result["selected_project_id"] != id {
        result["selected_project_id"] = Value::Null;
    }
    result["tenant_authority"] = json!(true);
    if let Some(operation) = op {
        let terminal = uow.db_utc().await.map_err(|_| STORAGE)?;
        actor.ensure_current(terminal.value()).map_err(|_| DENIED)?;
        check_policy(root, environment, uid)?;
        let (completion, _) = store::write_op(
            &mut uow,
            locked,
            operation,
            fresh("ft-receipt")?,
            actor.session_id(),
        )
        .await
        .map_err(|_| STORAGE)?;
        uow.commit_mfa(completion)
            .await
            .map_err(|_| "FT_PROJECT_COMMIT_UNCERTAIN")?;
    } else {
        uow.rollback().await.map_err(|_| STORAGE)?;
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draft_requires_exact_subject_version_and_name() {
        let mut state = MfaState::default();
        let (created, _) = apply(
            &mut state,
            "subj-tg-1",
            Command::Create {
                name: "Demo".into(),
                description: String::new(),
                expected_version: 0,
                idempotency_key: "k".into(),
            },
            1,
        )
        .unwrap();
        let mut draft = Draft {
            project_id: created["created_project_id"].as_str().unwrap().into(),
            expected_version: 1,
        };
        assert_eq!(
            link(
                &mut state,
                "subj-tg-2",
                &draft,
                "native",
                "project",
                "Demo",
                2
            ),
            Err(DENIED)
        );
        assert_eq!(
            link(
                &mut state,
                "subj-tg-1",
                &draft,
                "native",
                "project",
                "Other",
                2
            ),
            Err(DENIED)
        );
        draft.expected_version = 0;
        assert_eq!(
            link(
                &mut state,
                "subj-tg-1",
                &draft,
                "native",
                "project",
                "Demo",
                2
            ),
            Err(CONFLICT)
        );
        draft.expected_version = 1;
        assert_eq!(
            link(
                &mut state,
                "subj-tg-1",
                &draft,
                "native",
                "project",
                "Demo",
                2
            ),
            Err(DENIED)
        );
        assert!(state.ft_projects.activated.is_empty());
        assert_eq!(view(&state, "subj-tg-1", 2)["version"], 1);
    }

    #[test]
    fn navigation_link_is_single_use_and_never_mints_authority() {
        let mut state = MfaState::default();
        let (created, _) = apply(
            &mut state,
            "subj-tg-1",
            Command::Create {
                name: "Demo".into(),
                description: String::new(),
                expected_version: 0,
                idempotency_key: "k".into(),
            },
            1,
        )
        .unwrap();
        let mut draft = Draft {
            project_id: created["created_project_id"].as_str().unwrap().into(),
            expected_version: 1,
        };
        state.authority.projects.insert(
            "project".into(),
            Project {
                id: "project".into(),
                owner_subject_id: "native".into(),
                ownership_epoch: 1,
                version: 2,
                status: ProjectStatus::Active,
            },
        );
        let before = serde_json::to_value(&state.authority).unwrap();
        link(
            &mut state,
            "subj-tg-1",
            &draft,
            "native",
            "project",
            "Demo",
            2,
        )
        .unwrap();
        draft.expected_version = 2;
        assert_eq!(
            link(
                &mut state,
                "subj-tg-1",
                &draft,
                "native",
                "project",
                "Demo",
                3
            ),
            Err(CONFLICT)
        );
        assert_eq!(serde_json::to_value(&state.authority).unwrap(), before);
        assert_eq!(
            view(&state, "subj-tg-1", 3)["projects"][0]["activated_project_id"],
            "project"
        );
        assert!(active(&state, "native", "project", "nomination", "audience", 3).is_err());
        state
            .authority
            .projects
            .get_mut("project")
            .unwrap()
            .ownership_epoch = 2;
        assert!(view(&state, "subj-tg-1", 4)["projects"][0]["activated_project_id"].is_null());
    }
}

//! Operator-v1 personal project navigation. ROOT registers this module and
//! MfaState.ft_projects (serde default) under the same Linux FT feature gate.
//! Call after browser boundary, CSRF and cookie authentication in this UOW.
//! A selected project is a preference, never a tenant admission or grant.
#![cfg(all(feature = "ft-provisioning", target_os = "linux"))]

mod activation;
mod archive;
pub(crate) fn archived_scope(state:&MfaState, req:&Value)->bool {
    ["/scope/tenant_id","/input/project_id","/input/tenant_id","/scope/project_id"]
        .iter().any(|key|req.pointer(key).and_then(Value::as_str).is_some_and(|id|is_archived(state,id)))
        || req.pointer("/input/community_id").and_then(Value::as_str)
            .and_then(|id|state.ux_home.communities.get(id)).is_some_and(|c|is_archived(state,&c.tenant_id))
}
pub(crate) use archive::{is_archived, external_allowed, renewal_due};
mod card;
mod discard;
mod create_space;
mod catalog;
mod member_spaces;
pub(crate) mod entry;

pub(super) fn member_catalog_community(
    state: &MfaState, project: &str, subject: &str, audience: &str, now: i64,
) -> Option<String> {
    catalog::access(state, project, subject, audience, now).ok()
}

pub(crate) fn is_personal_project(state: &MfaState, tenant: &str) -> bool {
    tenant.starts_with("ft-project-") && state.ft_projects.personal.contains_key(tenant)
}

// Only after the live activation handler has verified and committed its signed
// observation in this UOW. A catalogue entry is not a grant or a Telegram URL.
pub(crate) fn catalog_primary(state: &mut MfaState, binding_id: &str) -> Result<()> {
    use super::spaces::model::{SpaceKind, SpaceResourceRecord};
    let binding = state.byob.bindings.get(binding_id).ok_or(DENIED)?;
    let tenant = &binding.project_id;
    if !is_personal_project(state, tenant) {
        return Ok(());
    }
    let id = &binding.primary_resource_id;
    let managed = state.management_ops.resources.get(id).ok_or(DENIED)?;
    let record = state.byob.resources.records.get(id).ok_or(DENIED)?;
    let home = state.ux_home.projects.get(tenant).ok_or(DENIED)?;
    if binding.id != binding_id || binding.status != crate::byob::model::BindingStatus::Active
        || record.target.binding_id != binding_id || record.target.project_id != *tenant
        || record.target.resource_id != *id || record.target.binding_version != binding.version
        || record.target.binding_epoch != binding.epoch || record.target.bot_id != binding.bot_id
        || managed.tenant_id != *tenant || managed.community_id != home.community_id
        || managed.role != "PRIMARY" || managed.resource_id != *id || managed.resource_type != "GROUP"
        || managed.evidence_id.is_none() || managed.evidence_id != binding.control_evidence_id
        || managed.provider_chat_id.as_ref() != Some(&record.provider_chat_id)
    {
        return Err(DENIED);
    }
    if let Some(existing) = state.spaces.resources.get(id) {
        return (existing.resource_id == *id && existing.tenant_id == *tenant
            && existing.community_id == home.community_id && existing.kind == SpaceKind::PrivateChat
            && existing.acl_scope == "PRIVATE_RESOURCE" && !existing.navigation_only)
            .then_some(()).ok_or(CONFLICT);
    }
    state.spaces.resources.insert(id.clone(), SpaceResourceRecord {
        resource_id: id.clone(), tenant_id: tenant.clone(), community_id: home.community_id.clone(),
        name: managed.name.clone(), description: String::new(), kind: SpaceKind::PrivateChat,
        acl_scope: "PRIVATE_RESOURCE".into(), navigation_only: false, interest_tags: vec![],
        parent_resource_id: None, topic_thread_id: None,
        created_at_secs: managed.created_at_secs, updated_at_secs: managed.updated_at_secs,
    });
    Ok(())
}
mod personal;
mod applicant;
mod transfer_session;
pub(crate) use transfer_session::{enter_transfer, transfer_actor};

pub(crate) fn finish_transfer(
    state: &mut MfaState, id: &str, old: &str, new: &str, operation: &str, now: i64,
) -> Result<()> {
    if is_archived(state,id) { return Err(DENIED); }
    personal::finish_transfer(state, id, old, new, operation, now)?;
    state.ft_projects.transfer_sessions.retain(|_, link| link.project != id);
    Ok(())
}
pub(crate) use personal::{editor_owner, editor_allowed, warning_grant};
pub(crate) use activation::{Draft, attach_admission, execute_tenant};
pub(crate) use personal::activate_personal;
pub(crate) fn verify_personal(state: &MfaState, owner: &str, id: &str, audience: &str, now: i64) -> Result<()> {
    personal::verify_personal(state, owner, id, audience, now)
}

use super::home_projection::{
    CommunityHomeConfig, HomeProjectRecord, HomeProjectState, PublicationState,
};
use crate::{
    authority::model::{Project, ProjectStatus},
    identity::{
        session::{AuthorityClass, SessionPurpose, SessionScopeKind, StoredSessionState},
        store::{CurrentTelegramSession, IdentityUnitOfWork},
    },
    mfa::{MfaState, store},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, path::Path};

type Result<T> = std::result::Result<T, &'static str>;
const DENIED: &str = "FT_PROJECT_DENIED";
const INVALID: &str = "FT_PROJECT_INVALID";
const CONFLICT: &str = "FT_PROJECT_CONFLICT";
const STORAGE: &str = "FT_PROJECT_STORAGE_UNAVAILABLE";

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Navigation {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    archived: BTreeMap<String, i64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    restored: BTreeMap<String, i64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    catalogs: BTreeMap<String, catalog::Permit>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) group_checks: BTreeMap<String, GroupCheck>,
    #[serde(default, skip_serializing_if = "applicant::Admissions::is_empty")]
    applicants: applicant::Admissions,
    #[serde(default, skip_serializing_if = "super::ft_connection::State::is_empty")]
    pub(crate) connection: super::ft_connection::State,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    sessions: BTreeMap<String, ProjectSession>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    transfer_sessions: BTreeMap<String, transfer_session::TransferSession>,
    owners: BTreeMap<String, Workspace>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    personal: BTreeMap<String, personal::Origin>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    activated: BTreeMap<String, Activation>,
}

// Last explicit Telegram read for a single application. Never an admission
// decision, an inbox transition, an episode, or a source of permissions.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct GroupCheck {
    pub project: String,
    pub resource: String,
    pub binding: String,
    pub epoch: u64,
    pub ownership: u64,
    pub credential: u64,
    pub version: u64,
    pub checked_at: i64,
    pub present: bool,
}

impl Navigation {
    pub(crate) fn group_check(&self, state: &MfaState,
        request: &super::access_queue::model::AccessRequestRecord, now: i64) -> Value {
        use super::access_queue::model::{AccessRequestKind, AccessRequestState};
        let Some(check) = request.submission_id.as_ref().and_then(|id| self.group_checks.get(id))
            else { return Value::Null };
        if request.kind != AccessRequestKind::Join || request.state != AccessRequestState::Approved
            || request.tenant_id != check.project || request.resource_id != check.resource
            || request.version != check.version || request.updated_at_secs > check.checked_at
            || !(0..300).contains(&now.saturating_sub(check.checked_at))
            || !state.byob.bindings.get(&check.binding).is_some_and(|b|
                b.id == check.binding && b.project_id == check.project && b.primary_resource_id == check.resource
                && b.status == crate::byob::model::BindingStatus::Active && b.epoch == check.epoch
                && b.credential_epoch == check.credential && b.ownership_epoch == check.ownership)
            || !state.authority.projects.get(&check.project).is_some_and(|p| p.ownership_epoch == check.ownership)
        { return Value::Null; }
        json!({"status": if check.present {"PRESENT"} else {"ABSENT"}, "checked_at":check.checked_at})
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectSession {
    id: String,
    project: String,
    expires: i64,
}

fn refresh_link<'a>(
    state: &'a MfaState,
    session: &str,
    subject: &str,
    audience: &str,
    expires: i64,
    now: i64,
) -> Option<&'a ProjectSession> {
    let nav = &state.ft_projects;
    let link = nav.sessions.get(session)?;
    if link.expires <= now
        || link.expires != expires
        || link.id == session
        || nav.owners.get(subject)?.selected.as_ref() != Some(&link.project)
        || !is_personal_project(state, &link.project)
        || nav
            .sessions
            .iter()
            .any(|(key, other)| key != session && other.id == link.id)
        || verify_personal(state, subject, &link.project, audience, now).is_err()
    {
        return None;
    }
    Some(link)
}

/// Called with the browser's locked aggregate before rotating its authenticated
/// parent. A missing/stale selection does not block ordinary parent refresh.
pub(crate) async fn refresh_personal(
    state: &mut MfaState,
    uow: &mut IdentityUnitOfWork,
    parent: &CurrentTelegramSession,
    activity: &crate::identity::store::DbUtc,
    root: &Path,
    environment: &str,
) -> Result<bool> {
    let row = parent.record();
    let Some(link) = refresh_link(
        state,
        parent.session_id(),
        parent.subject_id(),
        &row.audience,
        row.expires_at.timestamp(),
        activity.value().timestamp(),
    ) else {
        return Ok(false);
    };
    authorize(parent, root, environment)?;
    let Some(expires) = uow
        .refresh_ft_child(parent, &link.project, &link.id, &state.authority, activity)
        .await
        .map_err(|_| STORAGE)?
    else {
        return Ok(false);
    };
    state
        .ft_projects
        .sessions
        .get_mut(parent.session_id())
        .ok_or(DENIED)?
        .expires = expires;
    Ok(true)
}

pub(crate) async fn check_refreshed_personal(
    state: &MfaState,
    uow: &mut IdentityUnitOfWork,
    parent: &CurrentTelegramSession,
) -> Result<()> {
    let link = state
        .ft_projects
        .sessions
        .get(parent.session_id())
        .ok_or(DENIED)?;
    let actor = uow
        .ft_project_actor(parent, &link.project, &link.id)
        .await
        .map_err(|_| DENIED)?;
    let clock = uow.db_utc().await.map_err(|_| STORAGE)?;
    let now = clock.value().timestamp();
    if link.expires != actor.not_after().timestamp() || link.expires <= now {
        return Err(DENIED);
    }
    verify_personal(
        state,
        parent.subject_id(),
        &link.project,
        &parent.record().audience,
        now,
    )?;
    crate::byob::binding::authorize_owner(
        &state.authority,
        &actor,
        uow,
        &link.project,
        clock.value(),
    )
    .map_err(|_| DENIED)
}

async fn locked_snapshot(uow: &mut IdentityUnitOfWork) -> Result<MfaState> {
    // This lookup does not mutate the aggregate. Keep the same row lock until
    // the caller completes its UOW, but leave the write obligation to the
    // actual mutation. An absent aggregate cannot contain a project session.
    let payload = uow.mfa_kernel().run(|conn| Box::pin(async move {
        sqlx::query_scalar::<_, String>(
            "SELECT payload::text FROM dev11_mfa.state WHERE id='isolated-functional' FOR UPDATE"
        ).fetch_one(conn).await
    })).await.map_err(|_| STORAGE)?;
    serde_json::from_str(&payload).map_err(|_| STORAGE)
}

pub(crate) async fn project_actor(
    uow: &mut IdentityUnitOfWork, parent: &CurrentTelegramSession,
    root: &Path, environment: &str,
) -> Result<crate::mfa::shared::VerifiedActor> {
    authorize(parent, root, environment)?;
    let snapshot = locked_snapshot(uow).await?;
    let now = uow.db_utc().await.map_err(|_| STORAGE)?.value().timestamp();
    let nav = &snapshot.ft_projects;
    let link = nav.sessions.get(parent.session_id()).ok_or(DENIED)?;
    if link.expires <= now || nav.owners.get(parent.subject_id()).and_then(|w|w.selected.as_ref()) != Some(&link.project) {
        return Err(DENIED);
    }
    verify_personal(&snapshot, parent.subject_id(), &link.project, &parent.record().audience, now)?;
    uow.ft_project_actor(parent, &link.project, &link.id).await.map_err(|_| DENIED)
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Activation {
    project_id: String,
    draft_subject: String,
    native_subject: String,
    ownership_epoch: u64,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Workspace {
    version: u64,
    selected: Option<String>,
    progress: BTreeMap<String, Progress>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Progress {
    ownership_epoch: u64,
    step: Step,
    resource_id: Option<String>,
    binding_id: Option<String>,
}

// Navigation only. No client-supplied completion, verification or rights.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Step {
    Project,
    Resource,
    Bot,
    Commands,
}

// Operator selects one project on this pilot. The selector grants no rights.
pub(crate) fn support_project_selected(project: &str) -> bool {
    use std::os::unix::fs::MetadataExt;
    let selected = || -> Option<bool> {
        let path = Path::new("/etc/genezis/ft-support-project.sha256");
        let dir = std::fs::symlink_metadata(path.parent()?).ok()?;
        let meta = std::fs::symlink_metadata(path).ok()?;
        if !dir.is_dir() || dir.uid() != 0 || dir.mode() & 0o022 != 0
            || !meta.is_file() || meta.uid() != 0 || meta.gid() != 10001
            || meta.mode() & 0o7777 != 0o640 || meta.nlink() != 1 || meta.len() != 65 {
            return None;
        }
        let expected = format!("{:x}\n", Sha256::digest(project.as_bytes()));
        Some(std::fs::read_to_string(path).ok()? == expected)
    };
    project.starts_with("ft-project-") && selected() == Some(true)
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Command {
    CatalogOffer { project_id: String, join_id: String },
    SetCatalog { project_id: String, join_id: String, enable: bool, expected_version: u64, proof_id: String },
    MemberSpaces { project_id: String },
    RequestSpace { project_id: String, resource_id: String, operation_id: String },
    CancelSpaceRequest {
        project_id: String, resource_id: String, request_id: String,
        expected_version: u64, operation_id: String,
    },
    SafetyOffer { project_id: String },
    SupportOffer { project_id: String },
    UpgradeSupport { project_id: String, expected_version: u64, proof_id: String,
        purpose: super::ft_connection::SupportPurpose },
    AccessOffer { project_id: String },
    UpgradeAccess { project_id: String, expected_version: u64, proof_id: String },
    InviteApplicant { project_id: String, target_telegram_id: String },
    AcceptApplicant { code: String },
    MyApplications {},
    Application { project_id: String, command: String, request: Value },
    MemberTicket { project_id: String, command: String, request: Value },
    CreateSpace {
        project_id: String,
        name: String,
        interest_tags: Vec<String>,
        operation_id: String,
    },
    Activate { project_id: String, expected_version: u64 },
    List {},
    Archive { project_id: String, expected_version: u64 },
    Restore { project_id: String, expected_version: u64 },
    DeleteDraft { project_id: String, expected_version: u64 },
    Edit {
        project_id: String,
        expected_version: u64,
        name: String,
        description: String,
    },
    Create {
        name: String,
        #[serde(default)]
        description: String,
        expected_version: u64,
        idempotency_key: String,
    },
    Switch {
        project_id: String,
        expected_version: u64,
    },
    Save {
        project_id: String,
        expected_version: u64,
        step: Step,
        resource_id: Option<String>,
        binding_id: Option<String>,
    },
}

fn fresh(prefix: &str) -> Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes).map_err(|_| STORAGE)?;
    Ok(format!("{prefix}-{:032x}", u128::from_be_bytes(bytes)))
}

fn authorize(current: &CurrentTelegramSession, root: &Path, environment: &str) -> Result<()> {
    let policy = super::ft_access::load(root, environment)
        .map_err(|e| e.code())?
        .ok_or(DENIED)?;
    let uid = current
        .subject_id()
        .strip_prefix("subj-tg-")
        .and_then(|id| id.parse::<u64>().ok())
        .ok_or(DENIED)?;
    policy.authorize(uid).map_err(|e| e.code())?;
    let row = current.record();
    if current.configured_owner() != policy.owner_id()
        || current.subject_id() != super::telegram_auth::telegram_subject_id(uid)
        || row.state != StoredSessionState::Active
        || row.purpose != SessionPurpose::Standard
        || !matches!(
            row.authority_class,
            AuthorityClass::Member | AuthorityClass::Privileged
        )
        || row.scope_kind != SessionScopeKind::GlobalOwner
        || row.global_owner_id.as_ref().map(|id| id.as_str()) != Some(current.subject_id())
        || row.tenant_id.is_some()
    {
        return Err(DENIED);
    }
    Ok(())
}

fn owned<'a>(
    state: &'a MfaState,
    owner: &str,
    id: &str,
    now: i64,
) -> Result<&'a HomeProjectRecord> {
    let project = state.authority.projects.get(id).ok_or(DENIED)?;
    let home = state.ux_home.projects.get(id).ok_or(DENIED)?;
    let community = state
        .ux_home
        .communities
        .get(&home.community_id)
        .ok_or(DENIED)?;
    if project.id != id
        || project.owner_subject_id != owner
        || project.ownership_epoch == 0
        || home.project_id != id
        || community.tenant_id != id
        || community.community_id != home.community_id
        || !matches!(
            (project.status, home.state),
            (ProjectStatus::Staged, HomeProjectState::Staged)
                | (ProjectStatus::Active, HomeProjectState::Active)
        )
    {
        return Err(DENIED);
    }
    // Same active access condition as home_projection, additionally requiring ownership.
    if project.status == ProjectStatus::Active
        && !state
            .authority
            .membership(id, owner)
            .is_some_and(|m| m.status == crate::authority::model::Status::Active)
        && !state.authority.grants.values().any(|g| {
            g.subject_id == owner
                && g.scope.project_id() == id
                && crate::authority::policy::current_grant(&state.authority, g, now).is_ok()
        })
    {
        return Err(DENIED);
    }
    Ok(home)
}

fn validate_links(state: &MfaState, home: &HomeProjectRecord, p: &Progress) -> Result<()> {
    let tenant = &home.project_id;
    if state
        .authority
        .projects
        .get(tenant)
        .ok_or(DENIED)?
        .ownership_epoch
        != p.ownership_epoch
    {
        return Err(DENIED);
    }
    if let Some(id) = &p.resource_id {
        let resource = state.authority.resources.get(id).ok_or(DENIED)?;
        let managed = state.management_ops.resources.get(id).ok_or(DENIED)?;
        if resource.id != *id
            || resource.project_id != *tenant
            || managed.resource_id != *id
            || managed.tenant_id != *tenant
            || managed.community_id != home.community_id
            || resource.status == crate::authority::model::ResourceStatus::Disabled
        {
            return Err(DENIED);
        }
    }
    if let Some(id) = &p.binding_id {
        let binding = state.byob.bindings.get(id).ok_or(DENIED)?;
        if binding.id != *id
            || binding.project_id != *tenant
            || binding.ownership_epoch != p.ownership_epoch
            || Some(&binding.primary_resource_id) != p.resource_id.as_ref()
            || binding.status == crate::byob::model::BindingStatus::Disabled
        {
            return Err(DENIED);
        }
    }
    Ok(())
}

fn project_quota(state: &MfaState, owner: &str) -> Result<super::portal::plans::FtProjectQuota> {
    super::portal::plans::ft_project_quota(
        &state.authority, owner, state.platform_settings.defaults.max_projects,
        |id| state.ft_projects.activated.contains_key(id),
    ).map(|quota| quota.with_defaults(&state.platform_settings.defaults)).map_err(|_| DENIED)
}

fn view(state: &MfaState, owner: &str, now: i64) -> Value {
    let workspace = state.ft_projects.owners.get(owner);
    let mut selected = None;
    let mut projects = Vec::new();
    for id in state.authority.projects.keys() {
        if is_archived(state,id) { continue; }
        let Ok(home) = owned(state, owner, id, now) else {
            continue;
        };
        let saved = workspace.and_then(|w| w.progress.get(id));
        let progress = saved.filter(|p| validate_links(state, home, p).is_ok());
        if workspace.and_then(|w| w.selected.as_ref()) == Some(id) && progress.is_some() {
            selected = Some(id);
        }
        projects.push(json!({
            "project_id": id, "name": home.name, "state": home.state,
            "version": home.version, "community_id": home.community_id,
            "step": progress.map_or(Step::Project, |p| p.step),
            "resource_id": progress.and_then(|p| p.resource_id.as_ref()),
            "binding_id": progress.and_then(|p| p.binding_id.as_ref()),
            "activated_project_id": state.ft_projects.activated.get(id)
                .filter(|a| a.draft_subject==owner && state.authority.projects.get(&a.project_id)
                .is_some_and(|p| p.owner_subject_id==a.native_subject && p.ownership_epoch==a.ownership_epoch && p.status==ProjectStatus::Active))
                .map(|a|&a.project_id),
            "links_stale": saved.is_some() && progress.is_none()
        }));
    }
    json!({"projects":projects, "selected_project_id":selected,"quota":project_quota(state,owner).ok(),
           "version":workspace.map_or(0, |w| w.version)})
}

fn stage(state: &mut MfaState, owner: &str, name: &str, description: &str) -> Result<String> {
    let (name, description) = card::fields(name, description)?;
    project_quota(state, owner)?.check_create().map_err(|_| CONFLICT)?;
    let id = fresh("ft-project")?;
    let community = fresh("ft-community")?;
    if state.authority.projects.contains_key(&id)
        || state.ux_home.projects.contains_key(&id)
        || state.project_team.projects.contains_key(&id)
        || state.ux_home.communities.contains_key(&community)
    {
        return Err(CONFLICT);
    }
    let locale = state.platform_settings.presentation.default_locale.clone();
    state.authority.version = state.authority.version.checked_add(1).ok_or(CONFLICT)?;
    state.authority.projects.insert(
        id.clone(),
        Project {
            id: id.clone(),
            owner_subject_id: owner.into(),
            ownership_epoch: 1,
            version: 1,
            status: ProjectStatus::Staged,
        },
    );
    state.ux_home.projects.insert(
        id.clone(),
        HomeProjectRecord {
            project_id: id.clone(),
            name: name.into(),
            version: 1,
            state: HomeProjectState::Staged,
            community_id: community.clone(),
            default_locale: locale.clone(),
            resource_setup: None,
        },
    );
    state.ux_home.communities.insert(
        community.clone(),
        CommunityHomeConfig {
            community_id: community,
            tenant_id: id.clone(),
            name: name.into(),
            description: description.into(),
            publication_state: PublicationState::Unconfigured,
            default_locale: locale,
            rules: None,
            primary_resource_id: None,
        },
    );
    Ok(id)
}

fn apply(
    state: &mut MfaState,
    owner: &str,
    cmd: Command,
    now: i64,
) -> Result<(Value, Option<&'static str>)> {
    let ws = state.ft_projects.owners.get(owner);
    let version = ws.map_or(0, |w| w.version);
    let (id, operation, progress) = match cmd {
        Command::CatalogOffer { .. } | Command::SetCatalog { .. }
        | Command::MemberSpaces { .. } | Command::RequestSpace { .. }
        | Command::CancelSpaceRequest { .. } => return Err(DENIED),
        Command::InviteApplicant { .. } | Command::AcceptApplicant { .. }
        | Command::MyApplications {} | Command::Application { .. }
        | Command::MemberTicket { .. } | Command::AccessOffer { .. }
        | Command::UpgradeAccess { .. } | Command::SafetyOffer { .. } | Command::SupportOffer { .. }
        | Command::UpgradeSupport { .. } => return Err(DENIED),
        Command::CreateSpace { .. } | Command::Activate { .. } | Command::Edit { .. } => return Err(DENIED),
        Command::Archive { .. } | Command::Restore { .. } | Command::DeleteDraft { .. } => return Err(DENIED),
        Command::List {} => return Ok((view(state, owner, now), None)),
        Command::Create {
            name,
            description,
            expected_version,
            idempotency_key,
        } => {
            if !(1..=128).contains(&idempotency_key.len())
                || !idempotency_key
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
            {
                return Err(INVALID);
            }
            let key = format!("ft.projects.create:{owner}:{idempotency_key}");
            // Retain the digest of existing name-only requests for replay.
            let payload = if description.trim().is_empty() {
                format!("{expected_version}:{}", name.trim())
            } else {
                json!([expected_version, name.trim(), description.trim()]).to_string()
            };
            let digest = format!("{:x}", Sha256::digest(payload));
            if let Some(old) = state.management_ops.idempotency.get(&key) {
                if old.payload_sha256 != digest {
                    return Err(CONFLICT);
                }
                let id = old.result["project_id"].as_str().ok_or(STORAGE)?;
                if is_archived(state,id) {return Err(DENIED)}
                owned(state, owner, id, now)?;
                let mut result = view(state, owner, now);
                result["created_project_id"] = json!(id);
                return Ok((result, None));
            }
            if version != expected_version {
                return Err(CONFLICT);
            }
            let id = stage(state, owner, &name, &description)?;
            state.management_ops.idempotency.insert(
                key,
                super::management_ops::StoredIdempotencyRecord {
                    payload_sha256: digest,
                    result: json!({"project_id":id}),
                },
            );
            (id, "ft.projects.create.v1", None)
        }
        Command::Switch {
            project_id,
            expected_version,
        } => {
            if is_archived(state,&project_id) { return Err(DENIED); }
            let home = owned(state, owner, &project_id, now)?;
            if version != expected_version {
                return Err(CONFLICT);
            }
            let saved = ws
                .and_then(|w| w.progress.get(&project_id))
                .filter(|p| validate_links(state, home, p).is_ok())
                .cloned();
            (project_id, "ft.projects.switch.v1", saved)
        }
        Command::Save {
            project_id,
            expected_version,
            step,
            resource_id,
            binding_id,
        } => {
            if is_archived(state,&project_id) { return Err(DENIED); }
            let home = owned(state, owner, &project_id, now)?;
            if version != expected_version
                || ws.and_then(|w| w.selected.as_ref()) != Some(&project_id)
            {
                return Err(CONFLICT);
            }
            if state.ft_projects.activated.contains_key(&project_id) {
                return Err(CONFLICT);
            }
            let p = Progress {
                ownership_epoch: state.authority.projects[&project_id].ownership_epoch,
                step,
                resource_id,
                binding_id,
            };
            validate_links(state, home, &p)?;
            (project_id, "ft.projects.save.v1", Some(p))
        }
    };
    let epoch = state.authority.projects[&id].ownership_epoch;
    let workspace = state.ft_projects.owners.entry(owner.into()).or_default();
    workspace.version = version.checked_add(1).ok_or(CONFLICT)?;
    workspace.selected = Some(id.clone());
    workspace.progress.insert(
        id.clone(),
        progress.unwrap_or(Progress {
            ownership_epoch: epoch,
            step: Step::Project,
            resource_id: None,
            binding_id: None,
        }),
    );
    let mut result = view(state, owner, now);
    if operation == "ft.projects.create.v1" {
        result["created_project_id"] = json!(id);
    }
    Ok((result, Some(operation)))
}

/// Consumes the browser's authenticated UOW. No response before confirmed commit.
pub(crate) async fn execute(
    mut uow: IdentityUnitOfWork,
    session_id: &str,
    access_hash: &str,
    secrets_root: &Path,
    environment: &str,
    body: &[u8],
) -> Result<Value> {
    if body.len() > 8192 {
        return Err(INVALID);
    }
    let cmd: Command = serde_json::from_slice(body).map_err(|_| INVALID)?;
    let current = uow
        .current_telegram_session(session_id, access_hash)
        .await
        .map_err(|_| DENIED)?;
    authorize(&current, secrets_root, environment)?;
    let mut locked = store::lock_op(&mut uow).await.map_err(|_| STORAGE)?;
    let clock = uow.db_utc().await.map_err(|_| STORAGE)?;
    current.ensure_uow(&uow, &clock).map_err(|_| DENIED)?;
    let now = clock.value().timestamp();
    if !matches!(&cmd,Command::Restore { .. }) &&
        serde_json::to_value(&cmd).map_err(|_|INVALID)?["project_id"].as_str()
            .is_some_and(|id| is_archived(&locked.state,id)) {return Err(DENIED)}
    let applicant_request = matches!(&cmd, Command::InviteApplicant { .. }
        | Command::AcceptApplicant { .. } | Command::MyApplications {} | Command::Application { .. }
        | Command::MemberTicket { .. });
    if matches!(&cmd, Command::UpgradeSupport { purpose: super::ft_connection::SupportPurpose::MemberCatalog, .. }) {
        return Err(INVALID);
    }
    let (mut result, op) = if let Command::CatalogOffer { project_id, join_id }
        | Command::SetCatalog { project_id, join_id, .. } = &cmd {
        use crate::authority::{model::{Action, Scope}, policy};
        if environment != "pilot" { return Err(DENIED); }
        let actor = project_actor(&mut uow, &current, secrets_root, environment).await?;
        let clock = uow.db_utc().await.map_err(|_| STORAGE)?;
        current.ensure_uow(&uow, &clock).map_err(|_| DENIED)?;
        if actor.tenant_id() != Some(project_id.as_str()) || actor.subject_id() != current.subject_id()
            || actor.audience() != current.record().audience || actor.purpose() != SessionPurpose::Standard {
            return Err(DENIED);
        }
        policy::authorize(&locked.state.authority, &actor, &uow, Action::AccessManage,
            &Scope::Project { project_id: project_id.clone() }, clock.value()).map_err(|_| DENIED)?;
        let now = clock.value().timestamp();
        verify_personal(&locked.state, actor.subject_id(), project_id, actor.audience(), now)?;
        let (permit, enabled) = catalog::offer(&locked.state, project_id, join_id, actor.audience(), now)?;
        let version = locked.state.authority.projects.get(project_id).ok_or(DENIED)?.version;
        if let Command::SetCatalog { enable, expected_version, proof_id, .. } = &cmd {
            if *enable == enabled || *expected_version != version { return Err(CONFLICT); }
            let request = json!({"project_id":project_id, "expected_version":version,
                "purpose":"MEMBER_CATALOG","join_id":join_id,"enable":enable,
                "security_references":{"proof_id":proof_id}});
            let proof = super::ft_connection::Publication::bind_access(
                &locked.state, &actor, &uow, &clock, &request).map_err(|_| DENIED)?;
            proof.consume(&mut locked.state.ft_projects.connection, actor.subject_id(), project_id, &request)
                .map_err(|_| DENIED)?;
            catalog::set(&mut locked.state, project_id, permit, *enable, actor.subject_id(), now)?;
            (json!({"updated":true}), Some("ft.projects.catalog.v1"))
        } else {
            (json!({"available":true,"enabled":enabled,"version":version}), None)
        }
    } else if let Command::MemberSpaces { project_id } | Command::RequestSpace { project_id, .. }
        | Command::CancelSpaceRequest { project_id, .. } = &cmd {
        if environment != "pilot" { return Err(DENIED); }
        let subject = current.subject_id();
        let audience = &current.record().audience;
        let community = catalog::access(&locked.state, project_id, subject, audience, now)?;
        if let Command::RequestSpace { resource_id, operation_id, .. }
            | Command::CancelSpaceRequest { resource_id, operation_id, .. } = &cmd {
            let id = uow.issue_ft_project(&current, project_id).await.map_err(|_| DENIED)?;
            let actor = uow.ft_project_actor(&current, project_id, &id).await.map_err(|_| DENIED)?;
            let clock = uow.db_utc().await.map_err(|_| STORAGE)?;
            current.ensure_uow(&uow, &clock).map_err(|_| DENIED)?;
            if actor.subject_id() != subject || actor.session_id() != id
                || actor.tenant_id() != Some(project_id.as_str()) || actor.audience() != audience
                || actor.scope_kind() != SessionScopeKind::Tenant || actor.purpose() != SessionPurpose::Standard
                || !actor.matches_uow(&uow) || actor.ensure_current(clock.value()).is_err()
                || actor.not_after() > current.record().expires_at || actor.bootstrap_nomination_id().is_some()
            { return Err(DENIED); }
            let now = clock.value().timestamp();
            if catalog::access(&locked.state, project_id, subject, audience, now)? != community ||
                !locked.state.spaces.resources.get(resource_id).is_some_and(|r| r.community_id == community) {
                return Err(DENIED);
            }
            let version = match &cmd {
                Command::CancelSpaceRequest { expected_version, .. } => *expected_version,
                _ => 1,
            };
            let ctx = super::access_queue::AccessContext {
                subject_id: subject, session_id: &id, session_purpose:"STANDARD",
                session_expires_at_secs:actor.not_after().timestamp(), audience_bot_id:audience, locale:"ru",
                correlation_id:operation_id, now_secs:now, idempotency_key:Some(operation_id),
                expected_version:Some(version),security_references:None,
            };
            if let Command::CancelSpaceRequest { request_id, .. } = &cmd {
                let changed = member_spaces::cancel(&mut locked.state, &ctx, project_id,
                    &community, resource_id, request_id)?;
                (json!({"cancelled":true}), changed.then_some("ft.projects.cancel_space_request.v1"))
            } else {
                let req = json!({"request_id":operation_id,"idempotency_key":operation_id,"expected_version":1,
                    "scope":{"kind":"TENANT","tenant_id":project_id},
                    "input":{"resource_id":resource_id,"kind":"ADDITIONAL"}});
                super::access_queue::queue::handle_app_section_request(&mut locked.state, &ctx, &req)
                    .map_err(|_| DENIED)?;
                (json!({"requested":true}), Some("ft.projects.request_space.v1"))
            }
        } else {
            (member_spaces::list(&locked.state, project_id, &community, subject, now)?, None)
        }
    } else if let Command::AccessOffer { ref project_id }
        | Command::UpgradeAccess { ref project_id, .. }
        | Command::SafetyOffer { ref project_id }
        | Command::SupportOffer { ref project_id }
        | Command::UpgradeSupport { ref project_id, .. } = cmd {
        use crate::authority::{model::{Action, Scope}, policy};
        let safety = matches!(&cmd, Command::SafetyOffer { .. } | Command::UpgradeSupport {
            purpose: super::ft_connection::SupportPurpose::CommunitySafety, .. });
        let support = matches!(&cmd, Command::SupportOffer { .. } | Command::UpgradeSupport { .. });
        if environment != "pilot" || (!support && !safety && !locked.state.platform_settings.defaults.spaces_enabled) {
            return Err(DENIED);
        }
        let actor = project_actor(&mut uow, &current, secrets_root, environment).await?;
        let clock = uow.db_utc().await.map_err(|_| STORAGE)?;
        current.ensure_uow(&uow, &clock).map_err(|_| DENIED)?;
        let now = clock.value().timestamp();
        if actor.tenant_id() != Some(project_id.as_str()) || actor.subject_id() != current.subject_id()
            || actor.audience() != current.record().audience || actor.purpose() != SessionPurpose::Standard
        {
            return Err(DENIED);
        }
        policy::authorize(&locked.state.authority, &actor, &uow, Action::AccessManage,
            &Scope::Project { project_id: project_id.clone() }, clock.value()).map_err(|_| DENIED)?;
        let offer = if safety {
            personal::safety_version(&locked.state, project_id, actor.subject_id(), now)
        } else if support {
            policy::authorize(&locked.state.authority, &actor, &uow, Action::TicketRead,
                &Scope::Project { project_id: project_id.clone() }, clock.value()).map_err(|_| DENIED)?;
            if support_project_selected(project_id) {
                personal::legacy_support_version(&locked.state, project_id, actor.subject_id(), now)
            } else { None }
        } else {
            personal::legacy_access_version(&locked.state, project_id, actor.subject_id(), now)
        };
        if let Command::UpgradeAccess { expected_version, ref proof_id, .. }
            | Command::UpgradeSupport { expected_version, ref proof_id, .. } = cmd {
            if offer != Some(expected_version) { return Err(CONFLICT); }
            let mut request = json!({"project_id":project_id, "expected_version":expected_version,
                "security_references":{"proof_id":proof_id}});
            if safety { request["purpose"] = json!("COMMUNITY_SAFETY"); }
            else if support { request["purpose"] = json!("SUPPORT_QUEUE"); }
            let proof = super::ft_connection::Publication::bind_access(
                &locked.state, &actor, &uow, &clock, &request).map_err(|_| DENIED)?;
            proof.consume(&mut locked.state.ft_projects.connection, actor.subject_id(), project_id, &request)
                .map_err(|_| DENIED)?;
            if safety {
                personal::enable_safety(&mut locked.state, project_id, actor.subject_id(), now, expected_version)?;
                (json!({"updated":true}), Some("ft.projects.safety.v1"))
            } else if support {
                personal::upgrade_support(&mut locked.state, project_id, actor.subject_id(), now, expected_version)?;
                (json!({"updated":true}), Some("ft.projects.support.v1"))
            } else {
                personal::upgrade_access(&mut locked.state, project_id, actor.subject_id(), now, expected_version)?;
                (json!({"updated":true}), Some("ft.projects.access.v1"))
            }
        } else {
            (json!({"available":offer.is_some(),"version":offer}), None)
        }
    } else if let Command::MemberTicket { project_id, command, request } = cmd {
        if environment != "pilot" { return Err(DENIED); }
        let subject = current.subject_id();
        let audience = &current.record().audience;
        let community = applicant::ticket_scope(&locked.state, subject, audience, &project_id, now)?;
        // This child is never linked to the owner's workspace or sent to the client.
        let id = uow.issue_ft_project(&current, &project_id).await.map_err(|_| DENIED)?;
        let actor = uow.ft_project_actor(&current, &project_id, &id).await.map_err(|_| DENIED)?;
        let clock = uow.db_utc().await.map_err(|_| STORAGE)?;
        current.ensure_uow(&uow, &clock).map_err(|_| DENIED)?;
        if actor.subject_id() != subject || actor.session_id() != id
            || actor.tenant_id() != Some(project_id.as_str()) || actor.audience() != audience
            || actor.scope_kind() != SessionScopeKind::Tenant || actor.purpose() != SessionPurpose::Standard
            || !actor.matches_uow(&uow) || actor.ensure_current(clock.value()).is_err()
            || actor.not_after() > current.record().expires_at
        {
            return Err(DENIED);
        }
        crate::authority::policy::authorize(&locked.state.authority, &actor, &uow,
            crate::authority::model::Action::TicketSelf,
            &crate::authority::model::Scope::Project { project_id }, clock.value()).map_err(|_| DENIED)?;
        let result = super::portal::support::member_action(
            &mut locked.state, &actor, &uow, &clock, &community, &command, &request,
        ).map_err(|_| DENIED)?;
        (result, Some("ft.projects.member_ticket.v1"))
    } else if applicant_request {
        let audience = &current.record().audience;
        if let Command::InviteApplicant { project_id, .. } = &cmd {
            let link = refresh_link(&locked.state, current.session_id(), current.subject_id(),
                audience, current.record().expires_at.timestamp(), now).ok_or(DENIED)?;
            if &link.project != project_id { return Err(DENIED); }
            let actor = uow.ft_project_actor(&current, project_id, &link.id).await.map_err(|_| DENIED)?;
            if actor.tenant_id() != Some(project_id.as_str()) || actor.subject_id() != current.subject_id()
                || actor.audience() != audience || actor.purpose() != SessionPurpose::Standard
                || actor.not_after().timestamp() != link.expires
            {
                return Err(DENIED);
            }
            crate::byob::binding::authorize_owner(&locked.state.authority, &actor, &uow,
                project_id, clock.value()).map_err(|_| DENIED)?;
        }
        applicant::dispatch(&mut locked.state, current.subject_id(), audience, now, cmd)?
    } else if let Command::Archive {project_id,expected_version}=cmd {
        archive::change(&mut locked.state,current.subject_id(),&current.record().audience,
            &project_id,expected_version,false,now)?
    } else if let Command::Restore {project_id,expected_version}=cmd {
        archive::change(&mut locked.state,current.subject_id(),&current.record().audience,
            &project_id,expected_version,true,now)?
    } else if let Command::DeleteDraft { project_id, expected_version } = cmd {
        let result = discard::discard(&mut locked.state, current.subject_id(),
            &current.record().audience, &project_id, expected_version, now)?;
        (result, Some("ft.projects.delete_draft.v1"))
    } else if let Command::Activate { project_id, expected_version } = cmd {
        let owner = current.subject_id();
        let result = activate_personal(&mut locked.state, owner, &project_id, expected_version, now)?;
        verify_personal(&locked.state, owner, &project_id, &current.record().audience, now)?;
        personal::ensure_editor(&mut locked.state, owner, &project_id, now)?;
        let sessions = &mut locked.state.ft_projects.sessions;
        sessions.retain(|_, s| s.expires > now);
        if !sessions.get(current.session_id()).is_some_and(|s| s.project == project_id) {
            let id = uow.issue_ft_project(&current, &project_id).await.map_err(|_| STORAGE)?;
            sessions.insert(current.session_id().into(), ProjectSession {
                id, project: project_id, expires: current.record().expires_at.timestamp(),
            });
        }
        let link = sessions.get(current.session_id()).ok_or(DENIED)?;
        let actor = uow.ft_project_actor(&current, &link.project, &link.id).await.map_err(|_| DENIED)?;
        crate::byob::binding::authorize_owner(&locked.state.authority, &actor, &uow,
            actor.tenant_id().ok_or(DENIED)?, clock.value()).map_err(|_| DENIED)?;
        (result, Some("ft.projects.activate.v1"))
    } else if let Command::CreateSpace { project_id, name, interest_tags, operation_id } = cmd {
        use crate::authority::{model::{Action, Scope}, policy};
        let actor = project_actor(&mut uow, &current, secrets_root, environment).await?;
        if actor.tenant_id() != Some(project_id.as_str()) || actor.subject_id() != current.subject_id()
            || actor.audience() != current.record().audience || actor.purpose() != SessionPurpose::Standard
        {
            return Err(DENIED);
        }
        policy::authorize(&locked.state.authority, &actor, &uow, Action::AccessManage,
            &Scope::Project { project_id: project_id.clone() }, clock.value()).map_err(|_| DENIED)?;
        let ctx = super::spaces::SpaceContext {
            subject_id: actor.subject_id(), session_id: actor.session_id(), session_purpose: "STANDARD",
            session_expires_at_secs: actor.not_after().timestamp(), audience_bot_id: actor.audience(),
            locale: "ru", correlation_id: &operation_id, now_secs: now,
            idempotency_key: Some(&operation_id), expected_version: None, security_references: None,
        };
        create_space::insert(&mut locked.state, &ctx, &project_id, &name, interest_tags)?
    } else if let Command::Edit { project_id, expected_version, name, description } = cmd {
        let owner = current.subject_id();
        let audience = &current.record().audience;
        let home = personal::card_home(&locked.state, owner, &project_id, audience, now)?;
        if home.state == HomeProjectState::Active {
            let actor = project_actor(&mut uow, &current, secrets_root, environment).await?;
            if actor.tenant_id() != Some(project_id.as_str()) || actor.subject_id() != owner {
                return Err(DENIED);
            }
        }
        card::edit(&mut locked.state, owner, audience, now, &project_id, expected_version, &name, &description)?;
        (view(&locked.state, owner, now), Some("ft.projects.edit.v1"))
    } else {
        let switch = matches!(&cmd, Command::Switch { .. } | Command::Create { .. });
        let applied = apply(&mut locked.state, current.subject_id(), cmd, now)?;
        if switch && applied.1.is_some() {
            locked.state.ft_projects.sessions.remove(current.session_id());
        }
        applied
    };
    if !applicant_request {
        if op == Some("ft.projects.create.v1") {
            personal::remember_creation(
                &mut locked.state,
                result["created_project_id"].as_str().ok_or(STORAGE)?,
                current.subject_id(), current.session_id(), &current.record().audience, now,
            )?;
        }
        if result.get("projects").is_some() {
            archive::project(&locked.state,current.subject_id(),&current.record().audience,now,&mut result);
            card::project(&locked.state, current.subject_id(), &current.record().audience, now, &mut result);
        }
        // Navigation hint only. Selection survives a fresh login, the child session does not.
        let linked_project = match refresh_link(
            &locked.state, current.session_id(), current.subject_id(), &current.record().audience,
            current.record().expires_at.timestamp(), now,
        ) {
            Some(link) => uow.ft_project_actor(&current, &link.project, &link.id).await.ok()
                .filter(|actor| actor.not_after().timestamp() == link.expires)
                .map(|_| link.project.as_str()),
            None => None,
        };
        // Advertise the FT device flow only for this authenticated user's own
        // activated projects. A navigation response never grants a capability.
        if let Some(projects) = result.get_mut("projects").and_then(Value::as_array_mut) {
            for item in projects {
                let Some(id) = item["project_id"].as_str() else { continue };
                if verify_personal(&locked.state, current.subject_id(), id, &current.record().audience, now).is_ok() {
                    let version = locked.state.authority.projects.get(id).ok_or(DENIED)?.version;
                    let linked = linked_project == Some(id);
                    // Match card::activity's scope, only for an authorized active card.
                    if item["problem_resources"].is_array() {
                        let count = locked.state.management_ops.resources.iter().filter(|(key, r)| {
                            r.resource_id == key.as_str() && r.tenant_id == id
                                && Some(r.community_id.as_str()) == item["community_id"].as_str()
                                && locked.state.authority.resources.get(*key).is_some_and(|a| {
                                    a.id == key.as_str() && a.project_id == id
                                        && a.status != crate::authority::model::ResourceStatus::Disabled
                                })
                        }).count();
                        item["resource_count"] = json!(count);
                    }
                    item["project_session_linked"] = json!(linked);
                    item["authority_version"] = json!(version);
                    item["connection_assurance"] = json!("DEVICE_ED25519_V1");
                }
            }
        }
    }
    if let Some(operation) = op {
        authorize(&current, secrets_root, environment)?;
        let (completion, _) = store::write_op(
            &mut uow,
            locked,
            operation,
            fresh("ft-receipt")?,
            current.session_id(),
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

    fn create() -> Command {
        Command::Create {
            name: " Личный ".into(),
            description: String::new(),
            expected_version: 0,
            idempotency_key: "k".into(),
        }
    }

    #[test]
    fn ft_refresh_requires_exact_current_selection_and_active_owner() {
        let mut state = MfaState::default();
        let owner = "subj-tg-42";
        let (created, _) = apply(&mut state, owner, create(), 10).unwrap();
        let id = created["created_project_id"].as_str().unwrap().to_owned();
        assert!(!state.portal.plans.contains_key(&id));
        personal::remember_creation(&mut state, &id, owner, "parent", "bot", 10).unwrap();
        activate_personal(&mut state, owner, &id, 1, 11).unwrap();
        assert_eq!(state.portal.plans[&id].tier, super::super::portal::model::PlanTier::Free);
        let current = |s: &MfaState| refresh_link(s, "parent", owner, "bot", 900, 100).is_some();
        assert!(!current(&state));
        let link = ProjectSession {
            id: "child".into(),
            project: id.clone(),
            expires: 900,
        };
        state
            .ft_projects
            .sessions
            .insert("parent".into(), link.clone());
        assert!(current(&state));
        // The selected project belongs to the workspace, but only this parent has a link.
        let linked_project = |session: &str| {
            refresh_link(&state, session, owner, "bot", 900, 100).map(|link| link.project.as_str())
        };
        assert_eq!(linked_project("parent"), Some(id.as_str()));
        assert_ne!(linked_project("parent"), Some("other-project"));
        assert_eq!(linked_project("foreign"), None);
        assert!(refresh_link(&state, "parent", "other", "bot", 900, 100).is_none());
        assert!(refresh_link(&state, "parent", owner, "other", 900, 100).is_none());
        assert!(refresh_link(&state, "parent", owner, "bot", 900, 900).is_none());
        assert!(refresh_link(&state, "parent", owner, "bot", 901, 100).is_none());
        state.ft_projects.sessions.insert("duplicate".into(), link);
        assert!(!current(&state));
        state.ft_projects.sessions.remove("duplicate");
        state.ft_projects.owners.get_mut(owner).unwrap().selected = None;
        assert!(!current(&state));
        state.ft_projects.owners.get_mut(owner).unwrap().selected = Some(id);
        state.authority.grants.clear();
        assert!(!current(&state));
    }

    #[test]
    fn new_project_preview_tracks_caps_without_changing_project_slots() {
        let mut state = MfaState::default();
        let defaults = &mut state.platform_settings.defaults;
        defaults.max_projects = Some(3);
        defaults.max_resources = Some(1);
        defaults.rules_enabled = false;
        defaults.exports_enabled = false;
        let (page, _) = apply(&mut state, "alice", create(), 1).unwrap();
        let quota = &page["quota"];
        assert_eq!(quota["projects_used"], 1);
        assert_eq!(quota["max_projects"], 3);
        assert_eq!(quota["limits"]["max_resources"], 1);
        assert_eq!(quota["limits"]["max_rules"], 0);
        assert_eq!(quota["limits"]["max_exports_per_day"], 0);
        state.platform_settings.defaults.max_resources = None;
        assert_eq!(view(&state, "alice", 2)["quota"]["limits"]["max_resources"], 2);
    }

    #[test]
    fn replay_and_cross_subject_isolation() {
        let mut state = MfaState::default();
        let (first, _) = apply(&mut state, "alice", create(), 1).unwrap();
        let id = first["created_project_id"].as_str().unwrap();
        assert_eq!(first["projects"][0]["name"], "Личный");
        assert_eq!(
            apply(&mut state, "alice", create(), 2).unwrap(),
            (first.clone(), None)
        );
        assert_eq!(view(&state, "bob", 2)["projects"], json!([]));
        assert_eq!(
            apply(
                &mut state,
                "bob",
                Command::Switch {
                    project_id: id.into(),
                    expected_version: 0
                },
                2
            ),
            Err(DENIED)
        );
        let (second, _) = apply(&mut state, "bob", create(), 2).unwrap();
        assert_ne!(first["created_project_id"], second["created_project_id"]);
        assert!(state.authority.grants.is_empty());
        assert!(state.project_team.projects.is_empty());
    }

    #[test]
    fn progress_roundtrip_and_revocation() {
        let mut state = MfaState::default();
        let (first, _) = apply(&mut state, "alice", create(), 1).unwrap();
        let id = first["created_project_id"].as_str().unwrap();
        let save = |expected_version, resource_id| Command::Save {
            project_id: id.into(),
            expected_version,
            step: Step::Bot,
            resource_id,
            binding_id: None,
        };
        assert_eq!(apply(&mut state, "alice", save(0, None), 2), Err(CONFLICT));
        assert_eq!(
            apply(&mut state, "alice", save(1, Some("foreign".into())), 2),
            Err(DENIED)
        );
        apply(&mut state, "alice", save(1, None), 2).unwrap();
        let mut state: MfaState =
            serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap();
        assert_eq!(view(&state, "alice", 3)["projects"][0]["step"], "bot");
        state
            .authority
            .projects
            .get_mut(id)
            .unwrap()
            .owner_subject_id = "bob".into();
        assert_eq!(view(&state, "alice", 3)["projects"], json!([]));
        assert_eq!(apply(&mut state, "alice", save(2, None), 3), Err(DENIED));
    }

    #[test]
    fn no_client_identity_or_scope() {
        for body in [
            r#"{"op":"list","subject_id":"alice"}"#,
            r#"{"op":"create","name":"a","expected_version":0,"idempotency_key":"x","tenant_id":"t"}"#,
        ] {
            assert!(serde_json::from_str::<Command>(body).is_err());
        }
    }
}


pub(super) fn safety_version(state: &MfaState, project: &str, owner: &str, now: i64) -> Option<u64> {
    personal::safety_version(state, project, owner, now)
}

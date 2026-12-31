//! POST FT.commands.v1. Browser dispatch must authenticate cookie, origin and CSRF.
//! Worker input is trusted provider JSON only. Never expose reserve/finish via HTTP.
#![cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) mod member_group;
mod catalog;
pub(crate) use catalog::moderation_enabled;
mod notice_counts;
mod notice_summary;
mod once_history;
use crate::{
    authority::{
        model::{Action, ProjectStatus, ResourceStatus, Role, Scope, Status},
        policy,
    },
    byob::model::BindingStatus,
    identity::{
        session::{SessionPurpose, SessionScopeKind},
        store::IdentityUnitOfWork,
    },
    mfa::{MfaState, store},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

type Result<T> = std::result::Result<T, &'static str>;
const INVALID: &str = "FT_COMMAND_INVALID";
const CONFLICT: &str = "FT_COMMAND_CONFLICT";
const DENIED: &str = "FT_COMMAND_DENIED";
const STORAGE: &str = "FT_COMMAND_STORAGE_UNAVAILABLE";

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct CommandState {
    revisions: Vec<Revision>,
    deliveries: BTreeMap<String, Delivery>,
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
struct Target {
    project_id: String,
    resource_id: String,
    binding_id: String,
    bot_id: String,
    chat_id: i64,
    ownership_epoch: u64,
    binding_epoch: u64,
    binding_version: u64,
    credential_epoch: u64,
}
#[derive(Clone, Serialize, Deserialize)]
struct Revision {
    target: Target,
    actor: String,
    at: i64,
    operation_id: String,
    op: Op,
    name: String,
    reply: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    buttons: Vec<String>,
    enabled: bool,
    version: u64,
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Op {
    List,
    Save,
    Enable,
    Disable,
    Delete,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[derive(Clone)]
struct Request {
    op: Op,
    project_id: String,
    binding_id: String,
    resource_id: String,
    name: Option<String>,
    reply: Option<String>,
    buttons: Option<Vec<String>>,
    expected_version: Option<u64>,
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum Phase {
    // Local decision before any send ticket exists, never a provider error.
    RefusedDisabled,
    Pending,
    Unknown,
    Success,
}
#[derive(Clone, Serialize, Deserialize)]
struct Delivery {
    #[serde(default, skip_serializing_if="Option::is_none")]
    invocation: Option<catalog::Invocation>,
    operation_id: String,
    revision_id: String,
    update_id: u64,
    started_at: i64,
    finished_at: Option<i64>,
    status: Phase,
    message_id: Option<i64>,
}

fn target(
    state: &MfaState,
    project: &str,
    binding: &str,
    resource: &str,
    now: i64,
) -> Result<(Target, u64)> {
    if super::ft_projects::is_archived(state,project){return Err(DENIED)}
    let p = state.authority.projects.get(project).ok_or(DENIED)?;
    let a = state.authority.resources.get(resource).ok_or(DENIED)?;
    let b = state.byob.bindings.get(binding).ok_or(DENIED)?;
    let r = state.byob.resources.records.get(resource).ok_or(DENIED)?;
    let m = state.management_ops.resources.get(resource).ok_or(DENIED)?;
    let receipt = state
        .management_ops
        .custody_receipts
        .get(&b.custody_receipt_id)
        .ok_or(DENIED)?;
    let native = state
        .byob
        .custody_receipts
        .get(&b.custody_receipt_id)
        .ok_or(DENIED)?;
    if native.view.receipt_id != b.custody_receipt_id
        || native.view.bot_id != b.bot_id
        || native.view.tenant_id != project
        || native.binding_id.as_deref() != Some(binding)
    {
        return Err(DENIED);
    }
    let t = &r.target;
    let chat_id = r.provider_chat_id.parse::<i64>().map_err(|_| DENIED)?;
    state.byob.validate_bindings().map_err(|_| DENIED)?;
    if p.id != project
        || p.status != ProjectStatus::Active
        || a.id != resource
        || a.project_id != project
        || a.status != ResourceStatus::Active
        || b.status != BindingStatus::Active
        || b.project_id != project
        || b.primary_resource_id != resource
        || b.ownership_epoch != p.ownership_epoch
        || t.project_id != project
        || t.resource_id != resource
        || t.binding_id != binding
        || t.bot_id != b.bot_id
        || t.binding_epoch != b.epoch
        || t.binding_version != b.version
        || r.audience != b.audience
        || !r.rights.is_administrator
        || now < r.observed_at
        || now >= r.control_expires_at
        || receipt.bot_identity != "TELEGRAM_GET_ME"
        || receipt.tenant_id != project
        || receipt.bot_id != b.bot_id
        || receipt.custody_receipt_id != b.custody_receipt_id
        || m.tenant_id != project
        || m.resource_id != resource
        || m.resource_type != "GROUP"
        || m.provider_chat_id.as_ref() != Some(&r.provider_chat_id)
        || !matches!(m.state.as_str(), "VERIFIED" | "ACTIVE")
        || chat_id >= 0
        || chat_id.to_string() != r.provider_chat_id
    {
        return Err(DENIED);
    }
    let target = Target {
        project_id: project.into(),
        resource_id: resource.into(),
        binding_id: binding.into(),
        bot_id: b.bot_id.clone(),
        chat_id,
        ownership_epoch: p.ownership_epoch,
        binding_epoch: b.epoch,
        binding_version: b.version,
        credential_epoch: b.credential_epoch,
    };
    let owner = &p.owner_subject_id;
    check_owner(state, &target, owner, now)?;
    let team = state.project_team.projects.get(project).ok_or(DENIED)?;
    let uid = if team.nomination_id.is_empty() {
        if state.project_team.activations.contains_key(project) {
            return Err(DENIED);
        }
        super::ft_projects::verify_personal(state, owner, project, &b.audience, now)
            .map_err(|_| DENIED)?;
        personal_uid(owner)?
    } else {
        native_owner(state, &target, owner)?
    };
    Ok((target, uid))
}

fn personal_uid(owner: &str) -> Result<u64> {
    owner
        .strip_prefix("subj-tg-")
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|&uid| uid > 0 && super::telegram_auth::telegram_subject_id(uid) == owner)
        .ok_or(DENIED)
}

fn tenant_session(
    scope: SessionScopeKind,
    purpose: SessionPurpose,
    nomination: Option<&str>,
    expected: &str,
) -> bool {
    scope == SessionScopeKind::Tenant
        && purpose == SessionPurpose::Standard
        && nomination == (!expected.is_empty()).then_some(expected)
}

// FT-only namespace. A stored keyword can never collide with a slash command.
const KEYWORD: &str = "keyword:";

fn valid_keyword(word: &str) -> bool {
    !word.is_empty()
        && word.len() <= 64 * 4
        && word.chars().count() <= 64
        && word.chars().all(char::is_alphanumeric)
}

const WELCOME: &str = "event:new_chat_members";

fn valid_name(name: &str) -> bool {
    if name == WELCOME {
        return true;
    }
    if let Some(word) = name.strip_prefix(KEYWORD) {
        return valid_keyword(word);
    }
    name.strip_prefix('/').is_some_and(|s| {
        (1..=32).contains(&s.len())
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    })
}
impl CommandState {
    fn latest(&self, t: &Target, name: &str) -> Option<&Revision> {
        self.revisions
            .iter()
            .rev()
            .find(|v| &v.target == t && v.name == name)
    }
    fn change(&mut self, t: Target, actor: &str, q: Request, now: i64) -> Result<()> {
        if q.name.as_deref().is_some_and(|n|n.starts_with("builtin:")) {
            return self.configure(t,actor,q,now);
        }
        if q.name.as_deref().and_then(|n|n.strip_prefix('/')).is_some_and(|n|
            self.latest(&t,&format!("builtin:{n}")).is_some_and(|v|v.enabled)) { return Err(CONFLICT); }
        let name = q.name.filter(|n| valid_name(n)).ok_or(INVALID)?;
        let old = self.latest(&t, &name);
        if old.is_some_and(|r| r.actor != actor) {
            return Err(DENIED);
        }
        let version = old.map_or(0, |r| r.version);
        if q.expected_version.ok_or(INVALID)? != version {
            return Err(CONFLICT);
        }
        let buttons = match (q.op, q.buttons) {
            (Op::Save, buttons) => {
                let names = buttons.unwrap_or_default();
                if names.len() > 4 || names.iter().enumerate().any(|(i, key)| {
                    names[..i].contains(key) || !self.active_button(&t, actor, key)
                }) {
                    return Err(INVALID);
                }
                names
            }
            (Op::Delete, None) => Vec::new(),
            (Op::Enable | Op::Disable, None) => old.ok_or(CONFLICT)?.buttons.clone(),
            _ => return Err(INVALID),
        };
        let (reply, enabled) = match (q.op, q.reply) {
            (Op::Save, Some(text))
                if !text.trim().is_empty()
                    && text.chars().count() <= 1024
                    && !text.contains('\0') =>
            {
                (text, old.is_some_and(|r| r.enabled))
            }
            // Keep the version fence and audit trail when a name is reused.
            (Op::Delete, None) => {
                old.filter(|r| r.op != Op::Delete).ok_or(CONFLICT)?;
                (String::new(), false)
            }
            (Op::Enable | Op::Disable, None) => {
                let r = old.filter(|r| r.op != Op::Delete).ok_or(CONFLICT)?;
                let enable = q.op == Op::Enable;
                if enable == r.enabled {
                    return Err(CONFLICT);
                }
                (r.reply.clone(), enable)
            }
            _ => return Err(INVALID),
        };
        self.revisions.push(Revision {
            target: t,
            actor: actor.into(),
            at: now,
            operation_id: fresh("ft-cmd")?,
            op: q.op,
            name,
            buttons,
            reply,
            enabled,
            version: version.checked_add(1).ok_or(CONFLICT)?,
        });
        Ok(())
    }
    fn active_button(&self, t: &Target, owner: &str, key: &str) -> bool {
        key.starts_with('/') && valid_name(key) && self.latest(t, key)
            .is_some_and(|v| v.actor == owner && v.enabled && v.op != Op::Delete)
    }
    fn view(&self, t: &Target) -> Value {
        let mut commands = BTreeMap::new();
        let mut history = Vec::new();
        let mut log = Vec::new();
        let mut versions = BTreeMap::new();
        for v in self.revisions.iter().filter(|v| &v.target == t && !v.name.starts_with("builtin:")) {
            let row = json!({"name":v.name,"version":v.version,"reply":v.reply,"buttons":v.buttons,"enabled":v.enabled,"actor":v.actor,"at":v.at,"op":v.op,"operation_id":v.operation_id});
            if v.op == Op::Delete {
                commands.remove(&v.name);
            } else {
                commands.insert(&v.name, row.clone());
            }
            history.push(row);
            versions.insert(&v.operation_id, v);
            log.push(json!({"at":v.at,"actor":v.actor,"op":v.op,"name":v.name,"version":v.version,"operation_id":v.operation_id,"status":"SUCCESS"}));
        }
        for d in self.deliveries.values() {
            if let Some(v) = versions.get(&d.revision_id) {
                log.push(json!({"at":d.started_at,"finished_at":d.finished_at,"op":"reply","name":v.name,"version":v.version,"operation_id":d.operation_id,"revision_id":d.revision_id,"status":d.status,"message_id":d.message_id}));
            }
        }
        log.sort_by_key(|v| std::cmp::Reverse(v["at"].as_i64()));
        json!({"catalog":self.catalog(t),"project_id":t.project_id,"binding_id":t.binding_id,"resource_id":t.resource_id,"commands":commands.into_values().collect::<Vec<_>>(),"history":history,"operations":log})
    }
}
fn fresh(prefix: &str) -> Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes).map_err(|_| STORAGE)?;
    Ok(format!("{prefix}-{:032x}", u128::from_be_bytes(bytes)))
}

fn check_owner(state: &MfaState, t: &Target, owner: &str, now: i64) -> Result<()> {
    if state
        .authority
        .projects
        .get(&t.project_id)
        .ok_or(DENIED)?
        .owner_subject_id
        != owner
    {
        return Err(DENIED);
    }
    state.authority.validate().map_err(|_| DENIED)?;
    let member = state
        .authority
        .membership(&t.project_id, owner)
        .ok_or(DENIED)?;
    if member.status != Status::Active
        || member.role != Role::Owner
        || member.epoch == 0
        || member.version == 0
    {
        return Err(DENIED);
    }
    policy::authorize_member(
        &state.authority,
        owner,
        member.role,
        Action::BindingManage,
        &Scope::Project {
            project_id: t.project_id.clone(),
        },
        now,
    )
    .map_err(|_| DENIED)?;
    Ok(())
}
async fn persist(
    mut uow: IdentityUnitOfWork,
    locked: store::LockedMfa,
    op: &'static str,
    actor: &str,
) -> Result<()> {
    let (done, _) = store::write_op(&mut uow, locked, op, fresh("ft-receipt")?, actor)
        .await
        .map_err(|_| STORAGE)?;
    uow.commit_mfa(done)
        .await
        .map_err(|_| "FT_COMMAND_COMMIT_UNCERTAIN")?;
    Ok(())
}

// Navigation's private activation map has no read accessor at this revision.
// Read only its persisted projection, never JSON from a request. This link
// establishes allowlist continuity, not a grant or a replacement for the actor.
#[derive(Deserialize)]
struct Links {
    #[serde(default)]
    activated: BTreeMap<String, Link>,
}
#[derive(Deserialize)]
struct Link {
    project_id: String,
    native_subject: String,
    draft_subject: String,
    ownership_epoch: u64,
}
fn linked_uid(nav: &super::ft_projects::Navigation, t: &Target, owner: &str) -> Result<u64> {
    let links: Links = serde_json::from_value(serde_json::to_value(nav).map_err(|_| STORAGE)?)
        .map_err(|_| DENIED)?;
    let mut rows = links
        .activated
        .values()
        .filter(|a| a.project_id == t.project_id);
    let a = rows.next().ok_or(DENIED)?;
    if rows.next().is_some() || a.native_subject != owner || a.ownership_epoch != t.ownership_epoch
    {
        return Err(DENIED);
    }
    let uid = a
        .draft_subject
        .strip_prefix("subj-tg-")
        .and_then(|s| s.parse::<u64>().ok())
        .ok_or(DENIED)?;
    if uid == 0 || super::telegram_auth::telegram_subject_id(uid) != a.draft_subject {
        return Err(DENIED);
    }
    Ok(uid)
}

fn native_owner(state: &MfaState, t: &Target, owner: &str) -> Result<u64> {
    use crate::project_team::model::{MemberStatus, ProjectStatus as NativeStatus};
    let id = &t.project_id;
    let project = state.project_team.projects.get(id).ok_or(DENIED)?;
    let member = state.project_team.member(id, owner).ok_or(DENIED)?;
    let admission = state.project_team.activations.get(id).ok_or(DENIED)?;
    let home = state.ux_home.projects.get(id).ok_or(DENIED)?;
    let community = state
        .ux_home
        .communities
        .get(&home.community_id)
        .ok_or(DENIED)?;
    let binding = state.byob.bindings.get(&t.binding_id).ok_or(DENIED)?;
    if project.id != *id
        || project.status != NativeStatus::Active
        || project.ownership_epoch != t.ownership_epoch
        || project.owner_subject_id.as_deref() != Some(owner)
        || project.audience != binding.audience
        || admission.project_id != *id
        || admission.owner_subject_id != owner
        || admission.bootstrap_session_id != project.bootstrap_session_id
        || member.role != Role::Owner
        || member.status != MemberStatus::Active
        || home.project_id != *id
        || home.state != super::home_projection::HomeProjectState::Active
        || community.tenant_id != *id
        || community.community_id != home.community_id
    {
        return Err(DENIED);
    }
    linked_uid(&state.ft_projects, t, owner)
}

#[derive(Clone, Copy)]
pub(crate) struct GroupSelector<'a> {
    pub(crate) project: &'a str,
    pub(crate) binding: &'a str,
    pub(crate) resource: &'a str,
}

impl Request {
    fn group(&self) -> GroupSelector<'_> {
        GroupSelector {
            project: &self.project_id,
            binding: &self.binding_id,
            resource: &self.resource_id,
        }
    }
}

fn rule_binding<'a>(state: &'a MfaState, project: &str, resource: &str) -> Result<&'a str> {
    let mut matches = state.byob.bindings.iter().filter(|(_, b)| {
        b.status == BindingStatus::Active
            && b.project_id == project
            && b.primary_resource_id == resource
    });
    let (key, binding) = matches.next().ok_or(DENIED)?;
    if matches.next().is_some() || key != &binding.id {
        return Err(DENIED);
    }
    Ok(key.as_str())
}

pub(crate) async fn rule_target(
    state: &MfaState,
    actor: &crate::mfa::shared::VerifiedActor,
    uow: &mut IdentityUnitOfWork,
    clock: &crate::identity::store::DbUtc,
    project: &str,
    resource: &str,
) -> Result<crate::byob::rotation::ActiveCredentialExpectation> {
    let binding = rule_binding(state, project, resource)?;
    let group = GroupSelector { project, binding, resource };
    group_expectation(state, actor, uow, clock, group).await
}

pub(crate) async fn group_expectation(
    state: &MfaState,
    actor: &crate::mfa::shared::VerifiedActor,
    uow: &mut IdentityUnitOfWork,
    clock: &crate::identity::store::DbUtc,
    group: GroupSelector<'_>,
) -> Result<crate::byob::rotation::ActiveCredentialExpectation> {
    let uid = uow
        .current_telegram_provider_subject(actor, clock)
        .await
        .map_err(|_| DENIED)?
        .telegram_user_id(actor, uow, clock)
        .map_err(|_| DENIED)?;
    let t = tenant_target(state, actor, uow, clock, group, uid)?;
    let binding = state.byob.bindings.get(&t.binding_id).ok_or(DENIED)?;
    if binding.id != t.binding_id {
        return Err(DENIED);
    }
    Ok(crate::byob::rotation::ActiveCredentialExpectation {
        binding_id: t.binding_id,
        custody_receipt_id: binding.custody_receipt_id.clone(),
        binding_epoch: t.binding_epoch,
        credential_epoch: t.credential_epoch,
    })
}

fn tenant_target(
    state: &MfaState,
    actor: &crate::mfa::shared::VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &crate::identity::store::DbUtc,
    group: GroupSelector<'_>,
    uid: u64,
) -> Result<Target> {
    let id = actor.tenant_id().ok_or(DENIED)?;
    if !actor.matches_uow(uow) || !uow.matches_binding(clock.binding()) || id != group.project {
        return Err(DENIED);
    }
    let project = state.project_team.projects.get(id).ok_or(DENIED)?;
    if !tenant_session(
        actor.scope_kind(),
        actor.purpose(),
        actor.bootstrap_nomination_id(),
        &project.nomination_id,
    ) || actor.audience() != project.audience
    {
        return Err(DENIED);
    }
    actor.ensure_current(clock.value()).map_err(|_| DENIED)?;
    crate::byob::binding::authorize_owner(&state.authority, actor, uow, id, clock.value())
        .map_err(|_| DENIED)?;
    let (t, owner_uid) = target(
        state,
        id,
        group.binding,
        group.resource,
        clock.value().timestamp(),
    )?;
    if owner_uid != uid {
        return Err(DENIED);
    }
    Ok(t)
}

// Keep the new read separate from command revisions. Neither request can
// smuggle fields into the other, and the read never calls a worker.
#[derive(Deserialize)]
#[serde(tag = "op", deny_unknown_fields)]
enum NoticeQuery {
    #[serde(rename = "notice_summary")]
    Summary {
        project_id: String,
        resource_id: String,
        binding_id: String,
        migration_id: String,
        expected_version: u64,
    },
}

#[derive(Deserialize)]
#[serde(untagged)]
enum TenantRequest {
    Command(Request),
    Notice(NoticeQuery),
}

/// Personal or FIRST_OWNER tenant cookie. The caller verifies CSRF and obtains the actor
/// in this exact UOW. Never fall back to the global path on a tenant denial.
pub(crate) async fn execute_tenant(
    mut uow: IdentityUnitOfWork,
    actor: &crate::mfa::shared::VerifiedActor,
    root: &Path,
    environment: &str,
    body: &[u8],
) -> Result<Value> {
    if body.len() > 8192 {
        return Err(INVALID);
    }
    let request: TenantRequest = serde_json::from_slice(body).map_err(|_| INVALID)?;
    let mut locked = store::lock_op(&mut uow).await.map_err(|_| STORAGE)?;
    let clock = uow.db_utc().await.map_err(|_| STORAGE)?;
    let source = uow
        .current_telegram_provider_subject(actor, &clock)
        .await
        .map_err(|_| DENIED)?;
    let uid = source
        .telegram_user_id(actor, &uow, &clock)
        .map_err(|_| DENIED)?;
    let check_access = || {
        super::ft_access::load(root, environment)
            .map_err(|e| e.code())?
            .ok_or(DENIED)?
            .authorize(uid)
            .map_err(|_| DENIED)
    };
    check_access()?;
    let q = match request {
        TenantRequest::Command(q) => q,
        TenantRequest::Notice(NoticeQuery::Summary {
            project_id, resource_id, binding_id, migration_id, expected_version,
        }) => {
            let group = GroupSelector { project: &project_id, binding: &binding_id, resource: &resource_id };
            let t = tenant_target(&locked.state, actor, &uow, &clock, group, uid)?;
            let summary = notice_summary::read(&locked.state, &t, actor.subject_id(),
                &migration_id, expected_version, clock.value().timestamp())?;
            uow.rollback().await.map_err(|_| STORAGE)?;
            return Ok(summary);
        }
    };
    let t = tenant_target(&locked.state, actor, &uow, &clock, q.group(), uid)?;
    if locked.state.ft_commands.revisions.iter().any(|r| {
        r.target == t && r.actor != actor.subject_id()
    }) {
        return Err(DENIED);
    }
    if q.op == Op::List {
        if q.name.is_some() || q.reply.is_some() || q.buttons.is_some() || q.expected_version.is_some() {
            return Err(INVALID);
        }
        let result = locked.state.ft_commands.view(&t);
        uow.rollback().await.map_err(|_| STORAGE)?;
        return Ok(result);
    }
    locked.state.ft_commands.change(
        t.clone(),
        actor.subject_id(),
        q.clone(),
        clock.value().timestamp(),
    )?;
    let result = locked.state.ft_commands.view(&t);
    let terminal = uow.db_utc().await.map_err(|_| STORAGE)?;
    let current_uid = uow
        .current_telegram_provider_subject(actor, &terminal)
        .await
        .map_err(|_| DENIED)?
        .telegram_user_id(actor, &uow, &terminal)
        .map_err(|_| DENIED)?;
    if current_uid != uid
        || tenant_target(&locked.state, actor, &uow, &terminal, q.group(), uid)? != t
    {
        return Err(DENIED);
    }
    check_access()?;
    persist(uow, locked, "FT.commands.v1", actor.session_id()).await?;
    Ok(result)
}
/// Legacy global browser dispatch cannot carry a verified tenant actor.
pub(crate) async fn execute(
    _uow: IdentityUnitOfWork,
    _session_id: &str,
    _access_hash: &str,
    _secrets_root: &Path,
    _environment: &str,
    _body: &[u8],
) -> Result<Value> {
    Err(DENIED)
}

/// One committed attempt. No Clone, Debug or wire deserialization. Resolve the
/// current credential for these pins before sending. Never retry a lost ticket.
pub(crate) struct Pending {
    pub(crate) invocation: Option<catalog::Invocation>,
    pub(crate) bot_id: String,
    pub(crate) chat_id: i64,
    pub(crate) reply: String,
    pub(crate) reply_markup: Option<Value>,
    pub(crate) binding_id: String,
    pub(crate) binding_version: u64,
    pub(crate) binding_epoch: u64,
    pub(crate) credential_epoch: u64,
    pub(crate) resource_id: String,
    pub(crate) project_id: String,
    key: String,
    operation_id: String,
}
pub(crate) enum Outcome {
    Applied,
    Unknown,
    Success { message_id: i64 },
}

impl CommandState {
    pub(super) fn sending(&self,id:&str,now:i64)->bool {
        self.deliveries.values().any(|d| d.status==Phase::Pending && now.saturating_sub(d.started_at)<120 &&
            self.revisions.iter().any(|r|r.operation_id==d.revision_id && r.target.project_id==id))
    }
    fn claim(
        &mut self,
        t: &Target,
        owner: &str,
        username: &str,
        update: &Value,
        now: i64,
    ) -> Result<Option<Pending>> {
        let id = update["update_id"].as_u64().ok_or(INVALID)?;
        let key = format!("{}:{id}", t.bot_id);
        if self.deliveries.contains_key(&key) {
            return Ok(None);
        }
        let m = &update["message"];
        if !matches!(m["chat"]["type"].as_str(), Some("group" | "supergroup"))
            || m["chat"]["id"].as_i64() != Some(t.chat_id)
            || m["from"]["is_bot"] != false
            || !m["from"]["id"].as_u64().is_some_and(|v| v > 0)
            || !m["message_id"].as_i64().is_some_and(|v| v > 0)
        {
            return Ok(None);
        }
        // Service messages only. A batch of joins creates one ticket. Never
        // interpret text, chat_member transitions or bot-only joins as greetings.
        let keyword;
        let name = if let Some(members) = m.get("new_chat_members") {
            let Some(users) = members.as_array() else { return Ok(None); };
            if m.get("text").is_some() || m.get("sender_chat").is_some() || m.get("via_bot").is_some()
                || !users.iter().any(|u| u["is_bot"] == false && u["id"].as_u64().is_some_and(|id| id > 0))
            {
                return Ok(None);
            }
            WELCOME
        } else {
            let Some(text) = m["text"].as_str() else { return Ok(None); };
            // Match the original whole text before command argument parsing.
            // Never trim, case-fold, or interpret a keyword as a bot mention.
            if valid_keyword(text) {
                keyword = format!("{KEYWORD}{text}");
                keyword.as_str()
            } else {
                let Some(token) = text.split_whitespace().next().filter(|s| s.starts_with('/')) else {
                    return Ok(None);
                };
                let command = match token.split_once('@') {
                    Some((name, who)) if !username.is_empty() && who.eq_ignore_ascii_case(username) => name,
                    Some(_) => return Ok(None),
                    None => token,
                };
                if !valid_name(command) {
                    return Ok(None);
                }
                command
            }
        };
        let Some(v) = self.latest(t, name).filter(|v| v.op != Op::Delete) else {
            return Ok(None);
        };
        if v.actor != owner {
            return Err(DENIED);
        }
        if !v.enabled {
            // Save only a matched command and its revision. A replay after
            // re-enabling must not turn this update into a send.
            let refusal = Delivery {
            invocation: None,
                operation_id: fresh("ft-refused")?,
                revision_id: v.operation_id.clone(),
                update_id: id,
                started_at: now,
                finished_at: Some(now),
                status: Phase::RefusedDisabled,
                message_id: None,
            };
            self.deliveries.insert(key, refusal);
            return Ok(None);
        }
        let operation_id = fresh("ft-send")?;
        // Recheck command availability on reserve. No arbitrary URLs, callback
        // data or cross-group targets can be placed on the reply keyboard.
        let rows: Vec<_> = v.buttons.iter().take(4)
            .filter(|key| self.active_button(t, owner, key))
            .map(|key| json!([{"text":key}])).collect();
        let ticket = Pending {
            invocation: None,
            reply_markup: (!rows.is_empty()).then(|| json!({
                "keyboard":rows, "resize_keyboard":true, "one_time_keyboard":true
            })),
            bot_id: t.bot_id.clone(),
            chat_id: t.chat_id,
            reply: v.reply.clone(),
            binding_id: t.binding_id.clone(),
            binding_version: t.binding_version,
            binding_epoch: t.binding_epoch,
            credential_epoch: t.credential_epoch,
            resource_id: t.resource_id.clone(),
            project_id: t.project_id.clone(),
            key: key.clone(),
            operation_id: operation_id.clone(),
        };
        let delivery = Delivery {
            invocation: None,
            operation_id,
            revision_id: v.operation_id.clone(),
            update_id: id,
            started_at: now,
            finished_at: None,
            status: Phase::Pending,
            message_id: None,
        };
        self.deliveries.insert(key, delivery);
        Ok(Some(ticket))
    }
    fn settle(&mut self, ticket: &Pending, outcome: Outcome, now: i64) -> Result<()> {
        let d = self.deliveries.get_mut(&ticket.key).ok_or(DENIED)?;
        if d.operation_id != ticket.operation_id {
            return Err(DENIED);
        }
        let (status, message_id) = match outcome {
            Outcome::Success { message_id } if message_id > 0 => (Phase::Success, Some(message_id)),
            Outcome::Applied if ticket.invocation.is_some() => (Phase::Success,None),
            Outcome::Unknown => (Phase::Unknown, None),
            _ => return Err(INVALID),
        };
        if d.status != Phase::Pending {
            return if d.status == status && d.message_id == message_id {
                Ok(())
            } else {
                Err(CONFLICT)
            };
        }
        if now < d.started_at {
            return Err(INVALID);
        }
        d.status = status;
        d.message_id = message_id;
        d.finished_at = Some(now);
        Ok(())
    }
}

/// Called only by the worker after authenticated Telegram polling. bot_id and
/// username come from getMe for the same credential, never from message.from.
/// A successful return is the earliest point at which the worker may send.
// A root-managed, short-lived exception for a single pre-existing FT message.
// No client field can grant this. The normal owner, freshness and delivery
// checks still run; the durable delivery claim consumes the attempt.
#[derive(Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Once {
    target: Target,
    actor: String,
    // Only the sender of this particular test message, never the authority
    // used to select the project, resolve credentials or verify the revision.
    sender_uid: Option<u64>,
    // Optional operator pin for the v2 receipt followed by two old owner
    // probes and the participant's join. These updates never receive an ACK.
    setup_reply_id: Option<i64>,
    revision: String,
    message_id: i64,
    issued: i64,
    expires: i64,
}
impl Once {
    pub(crate) fn load() -> Option<Self> {
        use std::os::unix::fs::MetadataExt;
        let path = Path::new("/etc/genezis/ftcheck-once.json");
        if std::env::var("GENEZIS_FT_PROFILE").as_deref() != Ok("operator-v1") { return None; }
        let dir = std::fs::symlink_metadata(path.parent()?).ok()?;
        let m = std::fs::symlink_metadata(path).ok()?;
        if !dir.is_dir() || dir.uid()!=0 || dir.mode() & 0o022 != 0 ||
            !m.is_file() || m.uid()!=0 || m.gid()!=10001 || m.mode() & 0o7777 != 0o640 ||
            m.nlink()!=1 || m.len()>4096 { return None; }
        let v: Self = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
        let now = i64::try_from(std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH).ok()?.as_secs()).ok()?;
        (v.issued <= now && now < v.expires && v.expires.checked_sub(v.issued)? <= 900
            && v.message_id > 0 && v.target.project_id.starts_with("ft-project-")).then_some(v)
    }
    pub(crate) fn valid(&self) -> bool { Self::load().as_ref() == Some(self) }
    pub(crate) fn check(&self, state: &MfaState, group: GroupSelector<'_>, actor: &str, now: i64) -> Result<()> {
        let (t, _) = target(state,group.project,group.binding,group.resource,now)?;
        let v = state.ft_commands.latest(&t,"/ftcheck").ok_or(DENIED)?;
        if !self.valid() || t != self.target || self.actor != actor || !self.matches_revision(v)? {
            return Err(DENIED);
        }
        Ok(())
    }
    pub(crate) fn is_disabled_probe(&self, state: &MfaState) -> bool {
        state.ft_commands.latest(&self.target, "/ftcheck").is_some_and(|v|
            v.version == 5 && v.op == Op::Disable && self.matches_revision(v) == Ok(true))
    }
    fn matches_revision(&self, v: &Revision) -> Result<bool> {
        let actor = self.actor.as_str();
        let expected = match (self.sender_uid, v.version, v.op) {
            (None, 2, Op::Enable) => "Связь с GENEZIS установлена. Тест 40B6.",
            (Some(uid), 3, Op::Save) if uid > 0 && uid != personal_uid(actor)? =>
                "40B6 · Команда участника получена.",
            (Some(uid), 4, Op::Save) | (Some(uid), 5, Op::Disable) if uid > 0 && uid != personal_uid(actor)? =>
                "40B6 · Обновлённый ответ участнику.",
            _ => return Err(DENIED),
        };
        Ok(v.actor == actor && v.enabled == (v.op != Op::Disable)
            && v.operation_id == self.revision && v.buttons.is_empty() && v.reply == expected)
    }
    // Only the pinned personal project owner, never a platform role.
    pub(crate) fn owner_uid(&self) -> Result<u64> {
        personal_uid(&self.actor)
    }
    pub(crate) fn accepts(&self, row: &Value, owner: u64) -> bool {
        self.matches_call(row, owner, self.message_id)
    }
    fn matches_call(&self, row: &Value, owner: u64, message_id: i64) -> bool {
        let m = &row["message"];
        row.as_object().is_some_and(|o| o.len()==2 && o.contains_key("update_id"))
            && m["message_id"].as_i64()==Some(message_id)
            && m["chat"]["id"].as_i64()==Some(self.target.chat_id)
            && m["chat"]["type"]=="supergroup" && m["text"]=="/ftcheck"
            && m["from"]["id"].as_u64()==Some(self.sender_uid.unwrap_or(owner)) && m["from"]["is_bot"]==false
            && m.get("sender_chat").is_none() && m.get("via_bot").is_none()
            && m.get("forward_origin").is_none()
    }
}

pub(crate) async fn reserve(
    mut uow: IdentityUnitOfWork,
    root: &Path,
    environment: &str,
    binding_id: &str,
    bot_id: &str,
    username: &str,
    update: &Value,
    once: Option<&Once>,
    predecessors: &[&Value],
) -> Result<(Option<Pending>, bool)> {
    let mut locked = store::lock_op(&mut uow).await.map_err(|_| STORAGE)?;
    let now = uow.db_utc().await.map_err(|_| STORAGE)?.value().timestamp();
    let state = &mut locked.state;
    let b = state.byob.bindings.get(binding_id).ok_or(DENIED)?;
    if b.bot_id != bot_id {
        return Err(DENIED);
    }
    let (t, owner_uid) = target(
        state,
        &b.project_id,
        binding_id,
        &b.primary_resource_id,
        now,
    )?;
    super::ft_access::load(root, environment)
        .map_err(|e| e.code())?
        .ok_or(DENIED)?
        .authorize(owner_uid)
        .map_err(|_| DENIED)?;
    let owner = &state
        .authority
        .projects
        .get(&t.project_id)
        .ok_or(DENIED)?
        .owner_subject_id;
    if let Some(grant) = once {
        grant.check(state, GroupSelector { project: &t.project_id, binding: binding_id, resource: &t.resource_id }, owner, now)?;
        grant.check_history(&state.ft_commands, predecessors, update, owner_uid)?;
        if let Some(sender) = grant.sender_uid {
            super::ft_access::load(root, environment).map_err(|e| e.code())?
                .ok_or(DENIED)?.authorize(sender).map_err(|_| DENIED)?;
        }
        if !grant.accepts(update, owner_uid) || state.ft_commands.deliveries.values().any(|d| d.revision_id == grant.revision) {
            return Err(DENIED);
        }
    }
    let disabled_probe = once.filter(|grant| grant.is_disabled_probe(state));
    let previous_count = state.ft_commands.deliveries.len();
    let created=update.pointer("/message/date").and_then(Value::as_i64).unwrap_or(0);
    if !super::ft_projects::external_allowed(state,&t.project_id,&t.resource_id,created,now){
        return Ok((None,false));
    }
    let mut ticket = state.ft_commands.claim(&t, owner, username, update, now)?;
    if ticket.is_none() && once.is_none() && state.ft_commands.deliveries.len()==previous_count {
        ticket=catalog::claim(state,&t,username,update,now)?;
    }
    if let Some(grant) = disabled_probe {
        // A probe may commit only its own new refusal, never a send reservation.
        let id = update["update_id"].as_u64().ok_or(DENIED)?;
        if ticket.is_some() || state.ft_commands.deliveries.len() <= previous_count
            || !state.ft_commands.deliveries.get(&format!("{bot_id}:{id}")).is_some_and(|d|
                d.revision_id == grant.revision && d.update_id == id
                && d.status == Phase::RefusedDisabled && d.message_id.is_none()) {
            return Err(DENIED);
        }
    }
    if ticket.is_some() {
        persist(uow, locked, "FT.commands.pending.v1", "ft-command-worker").await?
    } else if state.ft_commands.deliveries.len() > previous_count {
        persist(uow, locked, "FT.commands.refused.v1", "ft-command-worker").await?
    } else {
        uow.rollback().await.map_err(|_| STORAGE)?;
    }
    Ok((ticket, disabled_probe.is_some()))
}

/// New UOW after sendMessage. Only an acknowledged Message in the target
/// chat is Success. Timeouts and ambiguous responses must be marked Unknown.
pub(crate) async fn still_allowed(mut uow:IdentityUnitOfWork,ticket:&Pending)->Result<()> {
    let locked=store::lock_op(&mut uow).await.map_err(|_|STORAGE)?;
    let now=uow.db_utc().await.map_err(|_|STORAGE)?.value().timestamp();
    let s=&locked.state;
    let (t,_)=target(s,&ticket.project_id,&ticket.binding_id,&ticket.resource_id,now)?;
    let d=s.ft_commands.deliveries.get(&ticket.key).ok_or(DENIED)?;
    let i=ticket.invocation.as_ref().ok_or(DENIED)?;
    if d.operation_id!=ticket.operation_id || d.status!=Phase::Pending
        || !s.ft_commands.latest(&t,&format!("builtin:{}",i.name)).is_some_and(|v|v.operation_id==d.revision_id)
        || !catalog::permits(s,&t,i,now) {return Err(DENIED)}
    uow.rollback().await.map_err(|_|STORAGE)
}

pub(crate) async fn finish(
    mut uow: IdentityUnitOfWork,
    ticket: &Pending,
    outcome: Outcome,
) -> Result<()> {
    let mut locked = store::lock_op(&mut uow).await.map_err(|_| STORAGE)?;
    let now = uow.db_utc().await.map_err(|_| STORAGE)?.value().timestamp();
    let (current, _) = target(
        &locked.state,
        &ticket.project_id,
        &ticket.binding_id,
        &ticket.resource_id,
        now,
    )?;
    let commands = &locked.state.ft_commands;
    let delivery = commands.deliveries.get(&ticket.key).ok_or(DENIED)?;
    let revision = commands
        .revisions
        .iter()
        .find(|r| r.operation_id == delivery.revision_id)
        .ok_or(DENIED)?;
    if revision.target != current
        || revision.actor != locked.state.authority.projects[&current.project_id].owner_subject_id
    {
        return Err(DENIED);
    }
    locked.state.ft_commands.settle(ticket, outcome, now)?;
    persist(uow, locked, "FT.commands.result.v1", "ft-command-worker").await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ft_once_v5_records_only_member_refusal() {
        let mut state = MfaState::default();
        let mut grant = Once { target: target_fixture(), actor: "subj-tg-11".into(),
            sender_uid: Some(22), setup_reply_id: None, revision: "rev5".into(), message_id: 7, issued: 1, expires: 2 };
        state.ft_commands.revisions.push(Revision {
            target: grant.target.clone(), actor: grant.actor.clone(), at: 1,
            operation_id: grant.revision.clone(), op: Op::Disable, name: "/ftcheck".into(),
            reply: "40B6 · Обновлённый ответ участнику.".into(), buttons: vec![], enabled: false, version: 5,
        });
        let row = json!({"update_id":3,"message":{"message_id":7,"text":"/ftcheck",
            "chat":{"id":grant.target.chat_id,"type":"supergroup"},"from":{"id":22,"is_bot":false}}});
        assert!(grant.is_disabled_probe(&state) && grant.accepts(&row, 11));
        for _ in 0..2 {
            assert!(state.ft_commands.claim(&grant.target, &grant.actor, "DemoBot", &row, 2).unwrap().is_none());
        }
        assert_eq!(state.ft_commands.deliveries.len(), 1);
        let d = &state.ft_commands.deliveries["123:3"];
        assert!(d.status == Phase::RefusedDisabled && d.message_id.is_none() && d.revision_id == grant.revision);
        grant.sender_uid = Some(11);
        assert!(!grant.is_disabled_probe(&state));
        grant.sender_uid = Some(22);
        state.ft_commands.revisions[0].enabled = true;
        assert!(!grant.is_disabled_probe(&state));
        state.ft_commands.revisions[0].enabled = false;
        state.ft_commands.revisions[0].reply.push(' ');
        assert!(!grant.is_disabled_probe(&state));
    }
    #[test]
    fn ft_once_sender_is_scoped_to_one_direct_message() {
        let mut grant = Once { target: target_fixture(), actor: "subj-tg-11".into(),
            sender_uid: Some(22), setup_reply_id: None, revision: "rev".into(), message_id: 7, issued: 1, expires: 2 };
        let mut row = json!({"update_id": 3, "message": {"message_id": 7, "text": "/ftcheck",
            "chat": {"id": grant.target.chat_id, "type": "supergroup"},
            "from": {"id": 22, "is_bot": false}}});
        assert!(grant.accepts(&row, 11));
        row["message"]["message_id"] = json!(8);
        assert!(!grant.accepts(&row, 11));
        row["message"]["message_id"] = json!(7);
        row["message"]["from"]["id"] = json!(11);
        assert!(!grant.accepts(&row, 11));
        grant.sender_uid = None;
        assert!(grant.accepts(&row, 11));
    }
    #[test]
    fn notice_read_and_command_fields_cannot_be_mixed() {
        let parse = |v: &Value| serde_json::from_slice::<TenantRequest>(&serde_json::to_vec(v).unwrap());
        let mut body = json!({"op":"list","binding_id":"b","project_id":"p","resource_id":"r"});
        assert!(matches!(parse(&body), Ok(TenantRequest::Command(_))));
        body["migration_id"] = json!("m");
        body["expected_version"] = json!(2);
        assert!(parse(&body).is_err());
        body["op"] = json!("notice_summary");
        assert!(matches!(parse(&body), Ok(TenantRequest::Notice(_))));
        body["reply"] = json!("not a read");
        assert!(parse(&body).is_err());
    }
    #[test]
    fn rule_binding_requires_one_active_project_primary() {
        use crate::byob::model::BotBinding;
        let mut state = MfaState::default();
        let binding = BotBinding {
            id: "a".into(),
            project_id: "p".into(),
            bot_id: "11".into(),
            primary_resource_id: "r".into(),
            version: 1,
            epoch: 1,
            credential_epoch: 1,
            status: BindingStatus::Active,
            custody_receipt_id: "receipt".into(),
            staged_by: "owner".into(),
            audience: "aud".into(),
            ownership_epoch: 1,
            created_at: 1,
            activated_at: Some(2),
            control_evidence_id: None,
        };
        state.byob.bindings.insert(binding.id.clone(), binding.clone());
        assert_eq!(rule_binding(&state, "p", "r"), Ok("a"));
        assert_eq!(rule_binding(&state, "other", "r"), Err(DENIED));
        assert_eq!(rule_binding(&state, "p", "other"), Err(DENIED));
        let mut second = BotBinding { id: "b".into(), ..binding };
        state.byob.bindings.insert(second.id.clone(), second.clone());
        assert_eq!(rule_binding(&state, "p", "r"), Err(DENIED));
        second.status = BindingStatus::Disabled;
        state.byob.bindings.insert(second.id.clone(), second);
        assert_eq!(rule_binding(&state, "p", "r"), Ok("a"));
        state.byob.bindings.get_mut("a").unwrap().id = "wrong".into();
        assert_eq!(rule_binding(&state, "p", "r"), Err(DENIED));
    }

    #[test]
    fn only_standard_tenant_with_matching_origin() {
        let valid = |scope, nomination, expected| {
            tenant_session(scope, SessionPurpose::Standard, nomination, expected)
        };
        use SessionScopeKind::{GlobalOwner, Tenant};
        assert!(valid(Tenant, None, ""));
        assert!(valid(Tenant, Some("n"), "n"));
        assert!(!valid(GlobalOwner, None, ""));
        assert!(!valid(GlobalOwner, Some("n"), "n"));
        assert!(!valid(Tenant, Some(""), ""));
        assert!(!valid(Tenant, Some("n"), ""));
        assert!(!valid(Tenant, None, "n"));
        assert!(!valid(Tenant, Some("x"), "n"));
    }

    #[test]
    fn personal_subject_must_be_canonical() {
        assert_eq!(personal_uid("subj-tg-42"), Ok(42));
        for bad in ["42", "subj-tg-0", "subj-tg-042", "subj-tg-+42", "subj-tg-"] {
            assert_eq!(personal_uid(bad), Err(DENIED));
        }
    }

    pub(super) fn target_fixture() -> Target {
        Target {
            project_id: "p".into(),
            binding_id: "b".into(),
            resource_id: "r".into(),
            bot_id: "123".into(),
            chat_id: -100,
            ownership_epoch: 1,
            binding_epoch: 1,
            binding_version: 2,
            credential_epoch: 1,
        }
    }
    fn edit(s: &mut CommandState, op: Op, version: u64, text: Option<&str>) -> Result<()> {
        let t = target_fixture();
        let q = Request {
            op,
            project_id: t.project_id.clone(),
            binding_id: t.binding_id.clone(),
            resource_id: t.resource_id.clone(),
            name: Some("/hello".into()),
            buttons: None, reply: text.map(str::to_owned),
            expected_version: Some(version),
        };
        s.change(t, "owner", q, 10)
    }
    fn msg(i: u64) -> Value {
        json!({"update_id":i,"message":{"message_id":15,"chat":{"type":"supergroup","id":-100},"from":{"id":28,"is_bot":false},"text":"/hello@DemoBot arg"}})
    }
    fn enabled() -> CommandState {
        let mut s = CommandState::default();
        edit(&mut s, Op::Save, 0, Some("one")).unwrap();
        assert!(
            s.claim(&target_fixture(), "owner", "DemoBot", &msg(1), 11)
                .unwrap()
                .is_none()
        );
        edit(&mut s, Op::Enable, 1, None).unwrap();
        s
    }
    #[test]
    fn ft2712_receipt_is_per_attempt_and_not_a_revision_or_reservation() {
        let mut s = enabled();
        let t = target_fixture();
        let first = s.claim(&t, "owner", "DemoBot", &msg(8), 12).unwrap().unwrap();
        let row = |state: &CommandState| {
            state.view(&t)["operations"].as_array().unwrap().iter()
                .find(|op| op["operation_id"] == first.operation_id)
                .unwrap().clone()
        };
        assert_eq!(row(&s)["status"], "PENDING");
        assert!(row(&s)["message_id"].is_null());
        assert_eq!(s.settle(&first, Outcome::Success { message_id: 7 }, 11), Err(INVALID));
        assert_eq!(s.settle(&first, Outcome::Success { message_id: 0 }, 13), Err(INVALID));
        s.settle(&first, Outcome::Unknown, 14).unwrap();
        let second = s.claim(&t, "owner", "DemoBot", &msg(9), 15).unwrap().unwrap();
        s.settle(&second, Outcome::Success { message_id: 8 }, 16).unwrap();
        let restored: CommandState = serde_json::from_value(serde_json::to_value(&s).unwrap()).unwrap();
        assert_eq!(row(&restored)["status"], "UNKNOWN");
        assert!(row(&restored)["message_id"].is_null());
        let log = restored.view(&t);
        let receipt = &log["operations"][0];
        assert_eq!(receipt["op"], "reply");
        assert_eq!(receipt["operation_id"], second.operation_id);
        assert_eq!(receipt["status"], "SUCCESS");
        assert_eq!(receipt["message_id"], 8);
        assert_eq!(receipt["finished_at"], 16);
    }

    #[test]
    fn welcome_requires_human_join_and_scoped_live_buttons() {
        let mut s = enabled();
        let t = target_fixture();
        let request = |op, version, reply, buttons| Request {
            op, project_id: t.project_id.clone(), binding_id: t.binding_id.clone(),
            resource_id: t.resource_id.clone(), name: Some(WELCOME.into()),
            reply, buttons, expected_version: Some(version),
        };
        for keys in [vec!["/missing"], vec!["/hello", "/hello"], vec!["keyword:hi"]] {
            let q = request(Op::Save, 0, Some("Welcome".into()),
                Some(keys.into_iter().map(String::from).collect()));
            assert_eq!(s.change(t.clone(), "owner", q, 11), Err(INVALID));
        }
        s.change(t.clone(), "owner", request(Op::Save, 0, Some("Welcome".into()),
            Some(vec!["/hello".into()])), 11).unwrap();
        s.change(t.clone(), "owner", request(Op::Enable, 1, None, None), 12).unwrap();
        let mut join = msg(31);
        join["message"].as_object_mut().unwrap().remove("text");
        join["message"]["new_chat_members"] = json!([{"id":7,"is_bot":true}]);
        assert!(s.claim(&t, "owner", "DemoBot", &join, 13).unwrap().is_none());
        join["message"]["new_chat_members"] = json!([{"id":8,"is_bot":false},{"id":9,"is_bot":false}]);
        let ticket = s.claim(&t, "owner", "DemoBot", &join, 14).unwrap().unwrap();
        assert_eq!(ticket.reply, "Welcome");
        assert_eq!(ticket.reply_markup.unwrap()["keyboard"], json!([[{"text":"/hello"}]]));
        assert!(s.claim(&t, "owner", "DemoBot", &join, 15).unwrap().is_none());
        edit(&mut s, Op::Disable, 2, None).unwrap();
        join["update_id"] = json!(32);
        assert!(s.claim(&t, "owner", "DemoBot", &join, 16).unwrap().unwrap().reply_markup.is_none());
    }

    #[test]
    fn foreign_revision_cannot_reserve_delivery() {
        let mut s = enabled();
        assert!(matches!(
            s.claim(&target_fixture(), "foreign", "DemoBot", &msg(8), 11),
            Err(DENIED)
        ));
        assert_eq!(s.deliveries.len(), 1); // Only the disabled invocation from enabled().
    }

    #[test]
    fn disabled_invocation_is_local_durable_and_scoped() {
        let mut s = enabled();
        let mut t = target_fixture();
        edit(&mut s, Op::Disable, 2, None).unwrap();
        assert!(s.claim(&t, "owner", "DemoBot", &msg(77), 20).unwrap().is_none());
        let mut s: CommandState = serde_json::from_value(serde_json::to_value(s).unwrap()).unwrap();
        let view = s.view(&t);
        let refusal = &view["operations"][0];
        assert_eq!(refusal["status"], "REFUSED_DISABLED");
        assert_eq!(refusal["version"], 3);
        assert_eq!(refusal["finished_at"], 20);
        assert!(refusal["message_id"].is_null());
        edit(&mut s, Op::Enable, 3, None).unwrap();
        assert!(s.claim(&t, "owner", "DemoBot", &msg(77), 21).unwrap().is_none());
        assert_eq!(s.deliveries.len(), 2);
        t.resource_id = "other".into();
        assert_eq!(s.view(&t)["operations"], json!([]));
    }

    #[test]
    fn version_change_disable_and_isolation() {
        let mut s = enabled();
        let mut t = target_fixture();
        assert_eq!(edit(&mut s, Op::Save, 1, Some("stale")), Err(CONFLICT));
        edit(&mut s, Op::Save, 2, Some("two")).unwrap();
        assert!(
            s.claim(&t, "owner", "other", &msg(2), 12)
                .unwrap()
                .is_none()
        );
        let mut wrong = msg(2);
        wrong["message"]["chat"]["id"] = json!(-101);
        assert!(
            s.claim(&t, "owner", "demobot", &wrong, 12)
                .unwrap()
                .is_none()
        );
        assert_eq!(
            s.claim(&t, "owner", "demobot", &msg(2), 12)
                .unwrap()
                .unwrap()
                .reply,
            "two"
        );
        edit(&mut s, Op::Disable, 3, None).unwrap();
        assert!(
            s.claim(&t, "owner", "DemoBot", &msg(3), 14)
                .unwrap()
                .is_none()
        );
        assert_eq!(s.view(&t)["history"].as_array().unwrap().len(), 4);
        t.ownership_epoch += 1;
        assert_eq!(s.view(&t)["operations"], json!([]));
    }
    #[test]
    fn deletion_survives_reload_and_fences_old_writes() {
        let t = target_fixture();
        let mut s = enabled();
        let foreign = Request {
            op: Op::Delete, project_id: t.project_id.clone(),
            binding_id: t.binding_id.clone(), resource_id: t.resource_id.clone(),
            name: Some("/hello".into()), buttons: None, reply: None, expected_version: Some(2),
        };
        assert_eq!(s.change(t.clone(), "other", foreign, 11), Err(DENIED));
        edit(&mut s, Op::Delete, 2, None).unwrap();
        let mut s: CommandState = serde_json::from_value(serde_json::to_value(s).unwrap()).unwrap();
        assert_eq!(s.view(&t)["commands"], json!([]));
        assert_eq!(s.view(&t)["history"][2]["op"], "delete");
        assert!(s.claim(&t, "owner", "DemoBot", &msg(99), 12).unwrap().is_none());
        assert_eq!(edit(&mut s, Op::Enable, 3, None), Err(CONFLICT));
        assert_eq!(edit(&mut s, Op::Save, 0, Some("old")), Err(CONFLICT));
        edit(&mut s, Op::Save, 3, Some("new")).unwrap();
        assert_eq!(s.view(&t)["commands"][0]["version"], 4);
        assert_eq!(s.view(&t)["commands"][0]["enabled"], false);
    }

    #[test]
    fn replay_never_sends_twice_after_restart() {
        let mut s = enabled();
        let t = target_fixture();
        let ticket = s
            .claim(&t, "owner", "DemoBot", &msg(9), 11)
            .unwrap()
            .unwrap();
        let mut s: CommandState = serde_json::from_value(serde_json::to_value(s).unwrap()).unwrap();
        assert!(
            s.claim(&t, "owner", "DemoBot", &msg(9), 12)
                .unwrap()
                .is_none()
        );
        s.settle(&ticket, Outcome::Unknown, 13).unwrap();
        assert!(
            s.claim(&t, "owner", "DemoBot", &msg(9), 14)
                .unwrap()
                .is_none()
        );
        assert_eq!(
            s.settle(&ticket, Outcome::Success { message_id: 42 }, 15),
            Err(CONFLICT)
        );
        let next = s
            .claim(&t, "owner", "DemoBot", &msg(10), 16)
            .unwrap()
            .unwrap();
        s.settle(&next, Outcome::Success { message_id: 43 }, 17)
            .unwrap();
        assert!(
            s.claim(&t, "owner", "DemoBot", &msg(10), 18)
                .unwrap()
                .is_none()
        );
        assert_eq!(s.view(&t)["operations"][0]["status"], "SUCCESS");
    }
    #[test]
    fn keyword_exact_scoped_disabled_and_deduplicated() {
        let mut state = CommandState::default();
        let target = target_fixture();
        let request = |op, version, reply| Request {
            op, project_id: target.project_id.clone(), resource_id: target.resource_id.clone(),
            binding_id: target.binding_id.clone(), name: Some("keyword:Привет".into()),
            expected_version: Some(version), buttons: None, reply,
        };
        let update = |id, text: &str| {
            let mut value = msg(id);
            value["message"]["text"] = json!(text);
            value
        };
        state.change(target.clone(), "owner", request(Op::Save, 0, Some("Ответ".into())), 1).unwrap();
        state.change(target.clone(), "owner", request(Op::Enable, 1, None), 2).unwrap();
        for text in ["привет", " Привет", "Привет ", "Привет!", "Привет всем",
                     "Привет@DemoBot", "keyword:Привет", "/Привет", "Привет\n"] {
            assert!(state.claim(&target, "owner", "DemoBot", &update(1, text), 3).unwrap().is_none());
        }
        let mut other = update(1, "Привет");
        other["message"]["chat"]["id"] = json!(-101);
        assert!(state.claim(&target, "owner", "DemoBot", &other, 3).unwrap().is_none());
        assert!(state.deliveries.is_empty());
        let exact = update(2, "Привет");
        let ticket = state.claim(&target, "owner", "DemoBot", &exact, 4).unwrap().unwrap();
        assert_eq!(ticket.reply, "Ответ");
        assert!(state.claim(&target, "owner", "DemoBot", &exact, 5).unwrap().is_none());
        state.change(target.clone(), "owner", request(Op::Disable, 2, None), 6).unwrap();
        assert!(state.claim(&target, "owner", "DemoBot", &update(3, "Привет"), 7).unwrap().is_none());
        assert_eq!(state.view(&target)["operations"][0]["status"], "REFUSED_DISABLED");
    }

    #[test]
    fn rejects_unverified_and_forged_inputs() {
        assert!(target(&MfaState::default(), "p", "b", "r", 1).is_err());
        assert!(serde_json::from_value::<Request>(json!({"op":"list","project_id":"p","binding_id":"b","resource_id":"r","owner":true})).is_err());
        assert!(!valid_name("/hello@other"));
        assert_eq!(
            edit(&mut CommandState::default(), Op::Save, 0, Some(" ")),
            Err(INVALID)
        );
    }

    #[test]
    fn only_current_owner_with_unexpired_project_grant() {
        use crate::authority::model::{CapabilityGrant, Membership, Project};
        let mut s = MfaState::default();
        let t = target_fixture();
        s.authority.projects.insert(
            "p".into(),
            Project {
                id: "p".into(),
                owner_subject_id: "owner".into(),
                ownership_epoch: 1,
                version: 1,
                status: ProjectStatus::Active,
            },
        );
        s.authority.memberships.insert(
            "mem".into(),
            Membership {
                id: "mem".into(),
                subject_id: "owner".into(),
                project_id: "p".into(),
                role: Role::Owner,
                epoch: 1,
                version: 1,
                status: Status::Active,
            },
        );
        assert!(check_owner(&s, &t, "owner", 10).is_err());
        s.authority.grants.insert(
            "grant".into(),
            CapabilityGrant {
                id: "grant".into(),
                subject_id: "owner".into(),
                scope: Scope::Project {
                    project_id: "p".into(),
                },
                actions: [Action::BindingManage].into(),
                delegable: false,
                issuer_subject_id: "owner".into(),
                parent_grant_id: None,
                issuer_epoch: 1,
                subject_epoch: 1,
                ownership_epoch: 1,
                version: 1,
                status: Status::Active,
                expires_at: Some(20),
            },
        );
        assert!(check_owner(&s, &t, "owner", 19).is_ok());
        assert!(check_owner(&s, &t, "owner", 20).is_err());
        assert!(check_owner(&s, &t, "other", 19).is_err());
        s.authority.projects.get_mut("p").unwrap().ownership_epoch += 1;
        assert!(check_owner(&s, &t, "owner", 19).is_err());
    }

    #[test]
    fn native_link_requires_unique_current_project_owner() {
        let t = target_fixture();
        let row = json!({"project_id":"p","draft_subject":"subj-tg-123","native_subject":"native","ownership_epoch":1});
        let nav = |rows: Value| {
            serde_json::from_value::<super::super::ft_projects::Navigation>(
                json!({"owners":{},"activated":rows}),
            )
            .unwrap()
        };
        let one = nav(json!({"ft-project-a":row}));
        assert_eq!(linked_uid(&one, &t, "native"), Ok(123));
        assert_eq!(linked_uid(&one, &t, "other"), Err(DENIED));
        assert_eq!(
            linked_uid(
                &one,
                &Target {
                    ownership_epoch: 2,
                    ..t.clone()
                },
                "native"
            ),
            Err(DENIED)
        );
        assert_eq!(
            linked_uid(
                &one,
                &Target {
                    project_id: "other".into(),
                    ..t.clone()
                },
                "native"
            ),
            Err(DENIED)
        );
        assert_eq!(
            linked_uid(&nav(json!({"a":row,"b":row})), &t, "native"),
            Err(DENIED)
        );
        assert_eq!(linked_uid(&nav(json!({})), &t, "native"), Err(DENIED));
    }
}

pub(crate) fn applicant_presence(row: &Value, uid: u64) -> Option<bool> {
    if row["user"]["id"].as_u64() != Some(uid) || row["user"]["is_bot"] != false {
        return None;
    }
    match row["status"].as_str()? {
        "creator" | "administrator" | "member" => Some(true),
        "restricted" => row["is_member"].as_bool(),
        "left" | "kicked" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
#[test]
fn applicant_read_requires_matching_human_and_definite_status() {
    let mut row = serde_json::json!({"user":{"id":17,"is_bot":false},"status":"member"});
    assert_eq!(applicant_presence(&row, 17), Some(true));
    assert_eq!(applicant_presence(&row, 18), None);
    row["status"] = "restricted".into();
    assert_eq!(applicant_presence(&row, 17), None);
    row["is_member"] = false.into();
    assert_eq!(applicant_presence(&row, 17), Some(false));
}

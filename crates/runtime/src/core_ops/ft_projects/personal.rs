//! Only for operator-v1. Caller verifies the current Telegram session, policy
//! and DB clock in the locked UOW and commits tenant issuance with this state.
use super::*;
use crate::{
    authority::{
        model::{Action, CapabilityGrant, Membership, Role, Scope, Status},
        policy,
    },
    core_ops::management_ops::OperationLogRecord,
    project_team::model::{MemberRecord, MemberStatus, ProjectRecord, ProjectStatus as TeamStatus},
};
use chrono::{DateTime, SecondsFormat, Utc};

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Origin {
    owner: String,
    session: String,
    audience: String,
    pub(super) created_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) edited_at: Option<i64>,
    activation: Option<PersonalActivation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    successor: Option<Successor>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Successor {
    owner: String,
    epoch: u64,
    member: String,
    grant: String,
    operation: String,
}

impl Origin {
    fn current_owner(&self) -> &String {
        self.successor.as_ref().map_or(&self.owner, |s| &s.owner)
    }
    fn epoch(&self) -> u64 {
        self.successor.as_ref().map_or(1, |s| s.epoch)
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PersonalActivation {
    member_id: String,
    grant_id: String,
    operation_id: String,
    activated_at: i64,
    #[serde(default)]
    plan_read_issued: bool,
    #[serde(default)]
    migration_issued: bool,
    #[serde(default)]
    rules_issued: bool,
    #[serde(default)]
    spaces_issued: bool,
    #[serde(default)]
    access_issued: bool,
    #[serde(default)]
    support_issued: bool,
    #[serde(default)]
    safety_issued: bool,
}

fn telegram(owner: &str) -> bool {
    owner
        .strip_prefix("subj-tg-")
        .and_then(|s| s.parse::<u64>().ok())
        .is_some_and(|uid| {
            uid > 0 && super::super::telegram_auth::telegram_subject_id(uid) == owner
        })
}

// Only called when create actually inserted a new draft, never on replay.
pub(super) fn remember_creation(
    state: &mut MfaState,
    id: &str,
    owner: &str,
    session: &str,
    audience: &str,
    now: i64,
) -> Result<()> {
    if !telegram(owner)
        || session.is_empty()
        || audience.is_empty()
        || now <= 0
        || !id.starts_with("ft-project-")
        || state.ft_projects.personal.contains_key(id)
        || owned(state, owner, id, now)?.state != HomeProjectState::Staged
    {
        return Err(DENIED);
    }
    state.ft_projects.personal.insert(
        id.into(),
        Origin {
            owner: owner.into(),
            session: session.into(),
            audience: audience.into(),
            created_at: now,
            edited_at: None,
            activation: None,
            successor: None,
        },
    );
    Ok(())
}

// Finite project capabilities matching project_team::authority_bridge. No
// future catalog additions or diagnostic privileges are inherited.
fn root(member: &Membership, id: String) -> CapabilityGrant {
    use Action::*;
    CapabilityGrant {
        id,
        subject_id: member.subject_id.clone(),
        scope: Scope::Project {
            project_id: member.project_id.clone(),
        },
        actions: [
            BindingManage,
            ProjectRead,
            TeamRead,
            CapabilityDelegate,
            FormPublish,
            AccessManage,
            ModerationRestrict,
            TicketSelf,
            TicketRead,
            TicketAssign,
            TicketReview,
            TicketReply,
            TicketEscalate,
            TicketResolve,
            TicketClose,
            TicketReopen,
            AppealReview,
            SupportAvailability,
            DataExport,
            SubmissionPrivacy,
        ]
        .into_iter()
        .collect(),
        delegable: true,
        issuer_subject_id: member.subject_id.clone(),
        parent_grant_id: None,
        issuer_epoch: member.epoch,
        subject_epoch: member.epoch,
        ownership_epoch: 1,
        version: 1,
        status: Status::Active,
        expires_at: None,
    }
}

pub(super) fn card_home<'a>(
    state: &'a MfaState, owner: &str, id: &str, audience: &str, now: i64,
) -> Result<&'a HomeProjectRecord> {
    let origin = state.ft_projects.personal.get(id).ok_or(DENIED)?;
    if !telegram(owner) || origin.current_owner() != owner || origin.audience != audience
        || origin.created_at <= 0 || origin.created_at > now || origin.session.is_empty()
        || !is_personal_project(state, id) || state.ft_projects.activated.contains_key(id)
        || state.authority.projects.get(id).ok_or(DENIED)?.ownership_epoch != origin.epoch()
    {
        return Err(DENIED);
    }
    let home = owned(state, owner, id, now)?;
    match home.state {
        HomeProjectState::Staged if origin.successor.is_none() && origin.activation.is_none() && home.version == 1 => {}
        HomeProjectState::Active => verify_active(state, id, now)?,
        _ => return Err(DENIED),
    }
    Ok(home)
}

pub(super) fn verify_personal(state: &MfaState, owner: &str, id: &str, audience: &str, now: i64) -> Result<()> {
    let origin = state.ft_projects.personal.get(id).ok_or(DENIED)?;
    if is_archived(state,id) || origin.current_owner() != owner || origin.audience != audience || !telegram(owner) {
        return Err(DENIED);
    }
    verify_active(state, id, now)
}

pub(crate) fn editor_owner(state: &MfaState, owner: &str, id: &str) -> bool {
    !is_archived(state,id) && state.ft_projects.personal.get(id).is_some_and(|origin| origin.current_owner() == owner)
}

pub(crate) fn editor_allowed(state: &MfaState, owner: &str, id: &str, now: i64) -> bool {
    editor_owner(state, owner, id)
        && crate::core_ops::home_projection::subject_has_action(
            &state.authority, owner, &Scope::Project { project_id: id.into() }, Action::FormPublish, now,
        )
}

// Called after verification in the activation UOW, also for pre-existing FT projects.
// Never repair an existing editor or restore a removed capability on reopen.
pub(super) fn ensure_editor(state: &mut MfaState, owner: &str, id: &str, now: i64) -> Result<()> {
    use crate::core_ops::onboarding::model::{CommunityConfigRecord, OnboardingCapability as Cap, grant_capabilities};
    let cid = owned(state, owner, id, now)?.community_id.clone();
    if let Some(existing) = state.onboarding.communities.get(&cid) {
        return if existing.tenant_id == id && existing.community_id == cid { Ok(()) } else { Err(DENIED) };
    }
    let c = &state.ux_home.communities[&cid];
    if !editor_allowed(state, owner, id, now)
        || !matches!(c.publication_state, PublicationState::Unconfigured)
        || c.rules.is_some()
        || state.onboarding.forms.values().any(|f| f.community_id == cid)
        || state.onboarding.grants.values().any(|g| g.community_id == cid)
    {
        return Ok(());
    }
    state.onboarding.communities.insert(cid.clone(), CommunityConfigRecord {
        community_id: cid.clone(), tenant_id: id.into(), primary_resource_id: c.primary_resource_id.clone(),
        name: c.name.clone(), description: c.description.clone(), default_locale: c.default_locale.clone(),
        version: 1, current_form_id: None, current_form_version: None, current_rules_version: None,
        initial_space_policy_id: String::new(), initial_space_policy_revision: 0,
        mandatory_rules_replacement: false, reentry_policy: Default::default(), updated_at_secs: now,
    });
    grant_capabilities(&mut state.onboarding, id, &cid, owner,
        &[Cap::FormDraft, Cap::FormPreview, Cap::FormConfigure, Cap::FormPublish]);
    Ok(())
}

/// Select the existing owner grant only. The worker still authorizes its actor and binding.
pub(crate) fn warning_grant(
    state: &MfaState, owner: &str, project: &str, resource: &str, now: i64,
) -> Result<String> {
    let origin = state.ft_projects.personal.get(project).ok_or(DENIED)?;
    let target = state.authority.resources.get(resource).ok_or(DENIED)?;
    if !is_personal_project(state, project) || state.ft_projects.activated.contains_key(project)
        || !telegram(owner) || origin.current_owner() != owner
        || origin.created_at <= 0 || origin.created_at > now || origin.session.is_empty()
        || resource.is_empty() || target.id != resource || target.project_id != project
        || target.status != crate::authority::model::ResourceStatus::Active
    {
        return Err(DENIED);
    }
    let grant = active_root(state, project, now)?;
    let scope = Scope::Resource { project_id: project.into(), resource_id: resource.into() };
    if !grant.actions.contains(&Action::ModerationRestrict) || !policy::scope_contains(&grant.scope, &scope) {
        return Err(DENIED);
    }
    Ok(grant.id.clone())
}

fn verify_active(state: &MfaState, id: &str, now: i64) -> Result<()> {
    active_root(state, id, now).map(|_| ())
}

fn active_root<'a>(state: &'a MfaState, id: &str, now: i64) -> Result<&'a CapabilityGrant> {
    let origin = state.ft_projects.personal.get(id).ok_or(DENIED)?;
    let owner = origin.current_owner();
    let act = origin.activation.as_ref().ok_or(DENIED)?;
    let (member_id, grant_id) = if let Some(next) = &origin.successor {
        let op = state.management_ops.operations.get(&next.operation).ok_or(DENIED)?;
        if next.epoch <= 1 || op.tenant_id != id || op.actor_subject_id != *owner
            || op.command_id != "CR-12.owner.transfer.accept.v1" || op.state != "SUCCEEDED"
            || op.operation_id != next.operation || op.created_at_secs > now
            || !state.management_ops.owner_transfers.values().any(|t|
                t.completed_for(id, owner, next.epoch, &next.operation))
        {
            return Err(DENIED);
        }
        (&next.member, &next.grant)
    } else {
        (&act.member_id, &act.grant_id)
    };
    let home = owned(state, owner, id, now)?;
    let team = state.project_team.projects.get(id).ok_or(DENIED)?;
    let member = state.authority.membership(id, owner).ok_or(DENIED)?;
    let local = state
        .project_team
        .members
        .get(member_id)
        .ok_or(DENIED)?;
    let grant = state.authority.grants.get(grant_id).ok_or(DENIED)?;
    let audit = state
        .management_ops
        .operations
        .get(&act.operation_id)
        .ok_or(DENIED)?;
    if home.state != HomeProjectState::Active
        || state.authority.projects[id].ownership_epoch != origin.epoch()
        || team.id != id
        || team.status != TeamStatus::Active
        || team.ownership_epoch != origin.epoch()
        || team.owner_subject_id.as_deref() != Some(owner.as_str())
        || team.candidate_owner_subject_id != origin.owner
        || team.audience != origin.audience
        || team.bootstrap_session_id != origin.session
        || !team.nomination_id.is_empty()
        || team.activated_at != Some(act.activated_at)
        || act.activated_at > now
        || act.activated_at < origin.created_at
        || member.id != *member_id
        || member.role != Role::Owner
        || member.status != Status::Active
        || local.id != member.id
        || local.project_id != id
        || local.subject_id != *owner
        || local.role != Role::Owner
        || local.status != MemberStatus::Active
        || local.epoch != member.epoch
        || grant.id != *grant_id
        || grant.subject_id != *owner
        || grant.issuer_subject_id != *owner
        || grant.parent_grant_id.is_some()
        || !matches!(&grant.scope,Scope::Project{project_id} if project_id==id)
        || !grant.actions.contains(&Action::ProjectRead)
        || audit.operation_id != act.operation_id
        || audit.tenant_id != id
        || audit.actor_subject_id != origin.owner
        || audit.command_id != "FT.projects.activate.v1"
        || audit.state != "SUCCEEDED"
    {
        return Err(DENIED);
    }
    state.authority.validate().map_err(|_| DENIED)?;
    policy::current_grant(&state.authority, grant, now).map_err(|_| DENIED)?;
    Ok(grant)
}

// Move only the explicit first-activation privileges that are still present.
// Never copy unrelated member permissions or recreate a revoked capability.
fn owner_capabilities(state: &mut MfaState, id: &str, owner: &str, previous: Option<&str>) {
    macro_rules! move_caps {
        ($area:ident, $caps:expr) => {
            for cap in $caps {
                if let Some(old) = previous {
                    if !state.$area.has_capability(id, old, cap) { continue; }
                    state.$area.revoke_capability(id, old, cap);
                }
                state.$area.grant_capabilities(id, owner, &[cap]);
            }
        };
    }
    // Explicit grants only on first activation. Reopening must preserve revocations.
    use crate::core_ops::migration::model::MigrationCapability;
    use crate::core_ops::portal::model::PortalCapability;
    use crate::core_ops::spaces::model::SpaceCapability;
    // The existing TicketRead grant also requires both project queue capabilities.
    // No global staff role or rights over another project are created here.
    move_caps!(portal, [
        PortalCapability::PortalPlanRead,
        PortalCapability::PortalSupportRead,
        PortalCapability::PortalSupportTeam,
    ]);
    // The queue checks the current owner and active membership again on override.
    // Invitations do not inherit these first-activation capabilities.
    move_caps!(access_queue, ["access.read", "request.decide", "request.override"]);
    move_caps!(spaces, [
        SpaceCapability::SpaceList,
        SpaceCapability::GrantRead,
        SpaceCapability::AccessManage,
        SpaceCapability::CommunityInitialSpacesRead,
        SpaceCapability::CommunityInitialSpacesPublish,
    ]);
    use crate::core_ops::rule_editor::model::RuleEditorCapability as Rule;
    // Safety is issued only by device consent. Transfer only the remaining set.
    if previous.is_some() {
        move_caps!(moderation, MOD_TOOLS);
        move_caps!(detectors, PROTECTION_TOOLS);
    }
    move_caps!(rule_editor, [
        Rule::RuleRead, Rule::RuleDraft, Rule::RulePreview,
        Rule::RulePublish, Rule::RuleRollback, Rule::RuleDisable,
    ]);
    move_caps!(migration, [MigrationCapability::MigrationRead, MigrationCapability::MigrationManage]);
}

// Called on the transaction-local candidate only after domain rotation.
// Keep the creator, bootstrap session and activation audit immutable.
pub(crate) fn finish_transfer(
    state: &mut MfaState, id: &str, old: &str, new: &str, operation: &str, now: i64,
) -> Result<()> {
    use crate::core_ops::onboarding::model::{self, OnboardingCapability as Cap};
    let origin = state.ft_projects.personal.get(id).ok_or(DENIED)?;
    let p = state.authority.projects.get(id).ok_or(DENIED)?;
    let epoch = p.ownership_epoch;
    if origin.current_owner() != old || old == new || !telegram(new)
        || p.owner_subject_id != new || origin.epoch().checked_add(1) != Some(epoch)
        || state.ft_projects.activated.contains_key(id)
    {
        return Err(DENIED);
    }
    let member = state.authority.membership(id, new).ok_or(DENIED)?;
    let mut grants = state.authority.grants.values().filter(|g|
        matches!(&g.scope, Scope::Project { project_id } if project_id == id)
        && g.subject_id == new && g.issuer_subject_id == new && g.parent_grant_id.is_none()
        && g.ownership_epoch == epoch && g.status == Status::Active);
    let successor = Successor {
        owner: new.into(), epoch, operation: operation.into(), member: member.id.clone(),
        grant: grants.next().ok_or(DENIED)?.id.clone(),
    };
    if grants.next().is_some() { return Err(DENIED); }
    let old_ws = state.ft_projects.owners.get_mut(old).ok_or(DENIED)?;
    let mut progress = old_ws.progress.remove(id).ok_or(DENIED)?;
    if progress.ownership_epoch != origin.epoch() { return Err(DENIED); }
    if old_ws.selected.as_deref() == Some(id) { old_ws.selected = None; }
    old_ws.version = old_ws.version.checked_add(1).ok_or(CONFLICT)?;
    progress.ownership_epoch = epoch;
    // A binding at the old epoch never authenticates a successor.
    if progress.binding_id.is_some() {
        progress.binding_id = None;
        progress.step = Step::Bot;
    }
    let home = state.ux_home.projects.get(id).ok_or(DENIED)?;
    validate_links(state, home, &progress)?;
    let cid = home.community_id.clone();
    let new_ws = state.ft_projects.owners.entry(new.into()).or_default();
    if new_ws.progress.insert(id.into(), progress).is_some() { return Err(DENIED); }
    new_ws.version = new_ws.version.checked_add(1).ok_or(CONFLICT)?;
    state.ft_projects.sessions.retain(|_, link| link.project != id);
    state.ft_projects.personal.get_mut(id).ok_or(DENIED)?.successor = Some(successor);
    // Remove the outgoing owner's invitation-bound staff access before
    // moving any surviving owner privileges, including to a former moderator.
    for row in state.management_ops.invitations.values_mut() {
        if row.project_id == id && row.support_grant_id.take().is_some() {
            crate::core_ops::portal::support::staff::remove_queue(
                &mut state.portal, id, &row.recipient_subject_id,
            );
        }
    }
    owner_capabilities(state, id, new, Some(old));
    for cap in [Cap::FormDraft, Cap::FormPreview, Cap::FormConfigure, Cap::FormPublish, Cap::SourceAggregateRead] {
        if model::has_capability(&state.onboarding, old, id, &cid, cap) {
            model::revoke_capability(&mut state.onboarding, id, &cid, old, cap);
            model::grant_capabilities(&mut state.onboarding, id, &cid, new, &[cap]);
        }
    }
    verify_active(state, id, now)
}

fn promote(state: &mut MfaState, id: &str, origin: &Origin, now: i64) -> Result<()> {
    let owner = &origin.owner;
    let home = owned(state, owner, id, now)?;
    let p = &state.authority.projects[id];
    let pt = &state.project_team;
    let progress = state.ft_projects.owners[owner]
        .progress
        .get(id)
        .ok_or(DENIED)?;
    let prefix = format!("{id}:");
    let scoped_prefix = format!("{id}|");
    if origin.activation.is_some()
        || state.migration.capabilities.keys().any(|key| key.starts_with(&scoped_prefix))
        || state.spaces.capabilities.keys().any(|key| key.starts_with(&scoped_prefix))
        || state.rule_editor.capabilities.keys().any(|key| key.starts_with(&scoped_prefix))
        || state.access_queue.subject_capabilities.keys().any(|key| key.starts_with(&prefix))
        || state.portal.capabilities.keys().any(|key| key.starts_with(&prefix))
        || state.portal.plans.contains_key(id)
        || p.version != 1
        || p.ownership_epoch != 1
        || home.state != HomeProjectState::Staged
        || home.version != 1
        || home.resource_setup.is_some()
        || progress.ownership_epoch != 1
        || progress.resource_id.is_some()
        || progress.binding_id.is_some()
        || state.ux_home.communities[&home.community_id]
            .primary_resource_id
            .is_some()
        || pt.projects.contains_key(id)
        || pt.members.values().any(|m| m.project_id == id)
        || pt.invitations.values().any(|m| m.project_id == id)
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
        || state.byob.bindings.values().any(|b| b.project_id == id)
        || state
            .management_ops
            .resources
            .values()
            .any(|r| r.tenant_id == id)
        || state
            .management_ops
            .member_capabilities
            .keys()
            .any(|k| k.starts_with(&prefix))
    {
        return Err(DENIED);
    }
    let name = home.name.clone();
    let member = Membership {
        id: fresh("ft-member")?,
        subject_id: owner.clone(),
        project_id: id.into(),
        role: Role::Owner,
        epoch: 1,
        version: 1,
        status: Status::Active,
    };
    let grant = root(&member, fresh("ft-root")?);
    let op = fresh("ft-activation")?;
    if state.authority.memberships.contains_key(&member.id)
        || pt.members.contains_key(&member.id)
        || state.authority.grants.contains_key(&grant.id)
        || state.management_ops.operations.contains_key(&op)
    {
        return Err(CONFLICT);
    }
    let observed_at = DateTime::<Utc>::from_timestamp(now, 0)
        .ok_or(INVALID)?
        .to_rfc3339_opts(SecondsFormat::Secs, true);
    // Only a clean draft may be promoted. Keep the plan in the same candidate
    // as the first owner membership, never in the draft or the reopen path.
    crate::core_ops::portal::plans::init_new_ft_plan(&mut state.portal, &state.authority, id, now)
        .map_err(|_| CONFLICT)?;
    let a = &mut state.authority;
    a.version = a.version.checked_add(1).ok_or(CONFLICT)?;
    let project = a.projects.get_mut(id).ok_or(DENIED)?;
    project.status = ProjectStatus::Active;
    project.version = 2;
    a.memberships.insert(member.id.clone(), member.clone());
    a.grants.insert(grant.id.clone(), grant.clone());
    let team = &mut state.project_team;
    team.version = team.version.checked_add(1).ok_or(CONFLICT)?;
    team.projects.insert(
        id.into(),
        ProjectRecord {
            id: id.into(),
            name,
            version: 2,
            status: TeamStatus::Active,
            candidate_owner_subject_id: owner.clone(),
            bootstrap_session_id: origin.session.clone(),
            audience: origin.audience.clone(),
            // No nomination or FIRST_OWNER evidence exists on the personal path.
            nomination_id: String::new(),
            nomination_expires_at: 0,
            owner_subject_id: Some(owner.clone()),
            ownership_epoch: 1,
            created_at: origin.created_at,
            activated_at: Some(now),
        },
    );
    team.members.insert(
        member.id.clone(),
        MemberRecord {
            id: member.id.clone(),
            project_id: id.into(),
            subject_id: owner.clone(),
            role: Role::Owner,
            epoch: 1,
            version: 1,
            status: MemberStatus::Active,
            source_invitation_id: None,
            joined_at: now,
        },
    );
    let home = state.ux_home.projects.get_mut(id).ok_or(DENIED)?;
    home.state = HomeProjectState::Active;
    home.version = 2;
    owner_capabilities(state, id, owner, None);
    state.management_ops.operations.insert(
        op.clone(),
        OperationLogRecord {
            operation_id: op.clone(),
            tenant_id: id.into(),
            resource_id: None,
            command_id: "FT.projects.activate.v1".into(),
            actor_subject_id: owner.clone(),
            state: "SUCCEEDED".into(),
            local_state: "ACTIVE".into(),
            external_state: "NOT_REQUIRED".into(),
            last_confirmed_observation: None,
            scoped_reason: "Personal project activated by its authenticated creator.".into(),
            correlation_id: op.clone(),
            reason_code: "FT_PERSONAL_PROJECT_ACTIVATED".into(),
            observed_at,
            created_at_secs: now,
        },
    );
    state
        .ft_projects
        .personal
        .get_mut(id)
        .ok_or(DENIED)?
        .activation = Some(PersonalActivation {
        member_id: member.id,
        grant_id: grant.id,
        operation_id: op,
        activated_at: now,
        plan_read_issued: true,
        migration_issued: true,
        rules_issued: true,
        spaces_issued: true,
        access_issued: true,
        support_issued: true,
        safety_issued: false,
    });
    let ws = state.ft_projects.owners.get_mut(owner).ok_or(DENIED)?;
    ws.version = ws.version.checked_add(1).ok_or(CONFLICT)?;
    ws.progress.get_mut(id).ok_or(DENIED)?.step = Step::Resource;
    // Aggregate visibility is local to this new community. Reopening a personal
    // project must never silently re-grant it, even on legacy workspaces.
    let cid = state.ux_home.projects[id].community_id.clone();
    if !state.onboarding.communities.contains_key(&cid) {
        ensure_editor(state, owner, id, now)?;
        if state.onboarding.communities.contains_key(&cid) {
            use crate::core_ops::onboarding::model::{grant_capabilities, OnboardingCapability};
            grant_capabilities(&mut state.onboarding, id, &cid, owner,
                &[OnboardingCapability::SourceAggregateRead]);
        }
    }
    Ok(())
}

// beee6d03 introduced the two migration grants on first activation.
const MIGRATION_PROVISIONING_START: i64 = 1_798_216_326;

// feb8bdf4 first issued SpaceList. b69b1b06 added starter policies and rules.
// Never top up a project that could already have received a spaces grant.
const SPACES_PROVISIONING_START: i64 = 1_798_216_698;
const RULES_PROVISIONING_START: i64 = 1_798_218_660;

// feb8bdf4 was the first activation writer of access.read. Only the original
// pre-feb8bdf4 cohort can opt in. A later project with revoked rights must
// never qualify by looking like an older project.
pub(super) fn legacy_access_version(state: &MfaState, id: &str, owner: &str, now: i64) -> Option<u64> {
    use crate::core_ops::{access_queue::model::{AccessQueueState, AccessRequestKind},
        spaces::model::{SpacesState, SpaceCapability as Space}};
    let grant = active_root(state, id, now).ok()?;
    let origin = state.ft_projects.personal.get(id)?;
    let act = origin.activation.as_ref()?;
    let member = state.authority.memberships.get(&act.member_id)?;
    let team = state.project_team.members.get(&act.member_id)?;
    let audit = state.management_ops.operations.get(&act.operation_id)?;
    if origin.owner != owner || origin.successor.is_some() || act.access_issued
        || !(1..SPACES_PROVISIONING_START).contains(&act.activated_at)
        || !act.spaces_issued || grant.version != 1 || grant.expires_at.is_some()
        || grant.issuer_epoch != 1 || grant.subject_epoch != 1 || grant.ownership_epoch != 1
        || !grant.actions.contains(&Action::AccessManage)
        || member.version != 1 || member.epoch != 1 || team.version != 1
        || team.source_invitation_id.is_some() || team.joined_at != act.activated_at
        || audit.created_at_secs != act.activated_at || audit.correlation_id != act.operation_id
        || audit.reason_code != "FT_PERSONAL_PROJECT_ACTIVATED" || audit.local_state != "ACTIVE"
        || state.management_ops.operations.values().any(|r| r.tenant_id == id && r.command_id == "FT.projects.access.v1")
    { return None; }
    let spaces = state.spaces.capabilities.get(&SpacesState::cap_key(id, owner))?;
    if spaces.len() != 3 || ![Space::SpaceList, Space::CommunityInitialSpacesRead,
        Space::CommunityInitialSpacesPublish].iter().all(|s| spaces.contains(s)) { return None; }
    // Auto-enqueue of the creator's own form can add access.self. An empty
    // (revoked) row or an unexplained row is not eligible.
    let queue = &state.access_queue;
    use crate::core_ops::access_queue::model::DecisionActionKind;
    let key = AccessQueueState::subject_cap_key(id, owner);
    if let Some(caps) = queue.subject_capabilities.get(&key) {
        if caps.len() != 1 || !caps.contains("access.self") || !queue.requests.values().any(|r|
            r.tenant_id == id && r.subject_id == owner && r.kind == AccessRequestKind::Join
            && r.submission_id.is_some() && r.history.first().is_some_and(|event|
                event.action == DecisionActionKind::AutoEnqueue)
            && r.created_at_secs >= act.activated_at
            && r.created_at_secs <= now) { return None; }
    }
    if queue.requests.values().any(|q| q.tenant_id == id && (q.decided_by.as_deref() == Some(owner)
        || q.history.iter().any(|d| d.actor_subject_id == owner &&
            matches!(d.action, DecisionActionKind::InitialDecide | DecisionActionKind::OwnerOverride)))) {
        return None;
    }
    Some(state.authority.projects.get(id)?.version)
}

// Caller consumes the existing device proof under the same aggregate lock.
pub(super) fn upgrade_access(state: &mut MfaState, id: &str, owner: &str, now: i64, version: u64) -> Result<()> {
    use crate::core_ops::spaces::model::SpaceCapability as Space;
    if legacy_access_version(state, id, owner, now) != Some(version) { return Err(CONFLICT); }
    let op = fresh("ft-access")?;
    let observed_at = DateTime::<Utc>::from_timestamp(now, 0).ok_or(INVALID)?
        .to_rfc3339_opts(SecondsFormat::Secs, true);
    state.ft_projects.personal.get_mut(id).and_then(|p| p.activation.as_mut())
        .ok_or(DENIED)?.access_issued = true;
    state.access_queue.grant_capabilities(id, owner, &["access.read", "request.decide"]);
    state.spaces.grant_capabilities(id, owner, &[Space::GrantRead, Space::AccessManage]);
    state.management_ops.operations.insert(op.clone(), OperationLogRecord {
        operation_id: op.clone(), tenant_id: id.into(), resource_id: None,
        command_id: "FT.projects.access.v1".into(), actor_subject_id: owner.into(),
        state: "SUCCEEDED".into(), local_state: "ACTIVE".into(), external_state: "NOT_REQUIRED".into(),
        last_confirmed_observation: None, scoped_reason: "Owner confirmed legacy queue and space management.".into(),
        correlation_id: op, reason_code: "FT_PROJECT_ACCESS_UPDATED".into(), observed_at, created_at_secs: now,
    });
    Ok(())
}

// c61bc1e5 first issued both support capabilities at activation.
const SUPPORT_PROVISIONING_START: i64 = 1_798_247_109;

pub(super) fn legacy_support_version(state: &MfaState, id: &str, owner: &str, now: i64) -> Option<u64> {
    use crate::core_ops::portal::model::{PortalCapability::PortalPlanRead, PortalState};
    use Action::*;
    let grant = active_root(state, id, now).ok()?;
    let origin = state.ft_projects.personal.get(id)?;
    let act = origin.activation.as_ref()?;
    let member = state.authority.memberships.get(&act.member_id)?;
    let team = state.project_team.members.get(&act.member_id)?;
    let audit = state.management_ops.operations.get(&act.operation_id)?;
    let caps = state.portal.capabilities.get(&PortalState::cap_key(id, owner))?;
    if origin.owner != owner || origin.successor.is_some() || act.support_issued
        || !act.access_issued || !act.plan_read_issued || !act.spaces_issued
        || !(1..SUPPORT_PROVISIONING_START).contains(&origin.created_at)
        || !(origin.created_at..SUPPORT_PROVISIONING_START).contains(&act.activated_at)
        || state.project_team.projects.get(id)?.created_at != origin.created_at
        || grant.version != 1 || grant.expires_at.is_some() || !grant.delegable
        || grant.issuer_epoch != 1 || grant.subject_epoch != 1 || grant.ownership_epoch != 1
        || ![TicketRead, TicketReview, TicketReply, TicketClose, TicketAssign, TicketResolve,
            AccessManage].iter().all(|action| grant.actions.contains(action))
        || member.version != 1 || member.epoch != 1 || team.version != 1
        || team.source_invitation_id.is_some() || team.joined_at != act.activated_at
        || audit.created_at_secs != act.activated_at || audit.correlation_id != act.operation_id
        || audit.reason_code != "FT_PERSONAL_PROJECT_ACTIVATED" || audit.local_state != "ACTIVE"
        || caps.len() != 1 || !caps.contains(&PortalPlanRead) || state.portal.version == u64::MAX
        || !state.access_queue.has_capability(id, owner, "access.read")
        || !state.access_queue.has_capability(id, owner, "request.decide")
    { return None; }
    let mut access = None;
    for (key, row) in &state.management_ops.operations {
        if row.tenant_id != id { continue; }
        match row.command_id.as_str() {
            "FT.projects.support.v1" => return None,
            "FT.projects.access.v1" => {
                if access.is_some() || key != &row.operation_id || row.correlation_id != *key
                    || row.actor_subject_id != owner || row.resource_id.is_some()
                    || row.state != "SUCCEEDED" || row.local_state != "ACTIVE"
                    || row.external_state != "NOT_REQUIRED" || row.reason_code != "FT_PROJECT_ACCESS_UPDATED"
                    || !(act.activated_at..=now).contains(&row.created_at_secs)
                { return None; }
                access = Some(row);
            }
            _ => {}
        }
    }
    access?;
    Some(state.authority.projects.get(id)?.version)
}

pub(super) fn upgrade_support(state: &mut MfaState, id: &str, owner: &str, now: i64, version: u64) -> Result<()> {
    use crate::core_ops::portal::model::PortalCapability::{PortalSupportRead, PortalSupportTeam};
    if legacy_support_version(state, id, owner, now) != Some(version) { return Err(CONFLICT); }
    let op = fresh("ft-support")?;
    let observed_at = DateTime::<Utc>::from_timestamp(now, 0).ok_or(INVALID)?
        .to_rfc3339_opts(SecondsFormat::Secs, true);
    state.ft_projects.personal.get_mut(id).and_then(|p| p.activation.as_mut())
        .ok_or(DENIED)?.support_issued = true;
    state.portal.grant_capabilities(id, owner, &[PortalSupportRead, PortalSupportTeam]);
    state.portal.bump_version();
    state.management_ops.operations.insert(op.clone(), OperationLogRecord {
        operation_id: op.clone(), tenant_id: id.into(), resource_id: None,
        command_id: "FT.projects.support.v1".into(), actor_subject_id: owner.into(),
        state: "SUCCEEDED".into(), local_state: "ACTIVE".into(), external_state: "NOT_REQUIRED".into(),
        last_confirmed_observation: None, scoped_reason: "Owner confirmed legacy support queue access.".into(),
        correlation_id: op, reason_code: "FT_PROJECT_SUPPORT_UPDATED".into(), observed_at, created_at_secs: now,
    });
    Ok(())
}

use crate::core_ops::{moderation::model::{ModerationCapability as ModTool, ModerationState},
    detectors::model::{DetectorCapability as DetectorTool, DetectorsState}};
const MOD_TOOLS: [ModTool; 3] = [ModTool::ModerationRead, ModTool::ModerationSignalsRead, ModTool::ModerationRestrict];
const PROTECTION_TOOLS: [DetectorTool; 5] = [DetectorTool::DetectorsRead, DetectorTool::DetectorsEvaluate,
    DetectorTool::DetectorsReview, DetectorTool::DetectorsPolicyManage, DetectorTool::DetectorsProtectionManage];

// An existing or previously issued grant is never repaired by opening a project.
pub(super) fn safety_version(state: &MfaState, id: &str, owner: &str, now: i64) -> Option<u64> {
    let grant = active_root(state, id, now).ok()?;
    let origin = state.ft_projects.personal.get(id)?;
    let act = origin.activation.as_ref()?;
    if origin.owner != owner || origin.successor.is_some() || act.safety_issued
        || !grant.actions.contains(&Action::ModerationRestrict) || !grant.actions.contains(&Action::AccessManage)
        || state.moderation.capabilities.contains_key(&ModerationState::cap_key(id, owner))
        || state.detectors.capabilities.contains_key(&DetectorsState::cap_key(id, owner))
        || state.management_ops.operations.values().any(|op| op.tenant_id == id && op.command_id == "FT.projects.safety.v1")
    { return None; }
    Some(state.authority.projects.get(id)?.version)
}

pub(super) fn enable_safety(state: &mut MfaState, id: &str, owner: &str, now: i64, version: u64) -> Result<()> {

    if safety_version(state, id, owner, now) != Some(version) { return Err(CONFLICT); }
    let op = fresh("ft-safety")?;
    let observed_at = DateTime::<Utc>::from_timestamp(now, 0).ok_or(INVALID)?
        .to_rfc3339_opts(SecondsFormat::Secs, true);
    state.ft_projects.personal.get_mut(id).and_then(|p| p.activation.as_mut())
        .ok_or(DENIED)?.safety_issued = true;
    state.moderation.grant_capabilities(id, owner, &MOD_TOOLS);
    state.detectors.grant_capabilities(id, owner, &PROTECTION_TOOLS);
    state.management_ops.operations.insert(op.clone(), OperationLogRecord {
        operation_id: op.clone(), tenant_id: id.into(), resource_id: None,
        command_id: "FT.projects.safety.v1".into(), actor_subject_id: owner.into(),
        state: "SUCCEEDED".into(), local_state: "ACTIVE".into(), external_state: "NOT_REQUIRED".into(),
        last_confirmed_observation: None, scoped_reason: "Owner confirmed moderation and protection access.".into(),
        correlation_id: op, reason_code: "FT_PROJECT_SAFETY_ENABLED".into(), observed_at, created_at_secs: now,
    });
    Ok(())
}

// Only after verify_active under the activation lock. A revoked grant leaves
// its key behind, even when the last capability was removed.
fn issue_legacy_owner_capabilities(state: &mut MfaState, id: &str, owner: &str) -> Result<()> {
    use crate::core_ops::migration::model::MigrationCapability::{MigrationManage, MigrationRead};
    let origin = state.ft_projects.personal.get_mut(id).ok_or(DENIED)?;
    let act = origin.activation.as_mut().ok_or(DENIED)?;
    if origin.successor.is_some() || origin.owner != owner
        || !(1..RULES_PROVISIONING_START).contains(&act.activated_at)
        || (act.rules_issued && act.spaces_issued && act.migration_issued)
    {
        return Ok(());
    }
    let audit = &state.management_ops.operations[&act.operation_id];
    let member = &state.project_team.members[&act.member_id];
    let grant = &state.authority.grants[&act.grant_id];
    let Some(original) = state.authority.memberships.get(&act.member_id) else {
        return Ok(());
    };
    if audit.created_at_secs != act.activated_at || audit.correlation_id != act.operation_id
        || audit.reason_code != "FT_PERSONAL_PROJECT_ACTIVATED" || audit.local_state != "ACTIVE"
        || audit.resource_id.is_some() || audit.external_state != "NOT_REQUIRED"
        || member.joined_at != act.activated_at || member.source_invitation_id.is_some()
        || member.version != 1 || member.epoch != 1
        || original.id != act.member_id || original.project_id != id || original.subject_id != owner
        || original.version != 1 || original.epoch != 1 || original.role != Role::Owner
        || original.status != Status::Active || grant.version != 1 || grant.expires_at.is_some()
        || grant.issuer_epoch != 1 || grant.subject_epoch != 1 || grant.ownership_epoch != 1
    {
        return Ok(());
    }
    let prefix = format!("{id}|");
    let rules = &mut state.rule_editor;
    if !act.rules_issued && act.activated_at < RULES_PROVISIONING_START
        && !rules.capabilities.keys().any(|key| key.starts_with(&prefix))
        && !rules.rules.values().any(|r| r.tenant_id == id)
        && !rules.audit_log.iter().any(|r| r.tenant_id == id)
        && !rules.commit_receipts.iter().any(|r| r.tenant_id == id)
    {
        use crate::core_ops::rule_editor::model::RuleEditorCapability as Rule;
        rules.grant_capabilities(id, owner, &[
            Rule::RuleRead, Rule::RuleDraft, Rule::RulePreview,
            Rule::RulePublish, Rule::RuleRollback, Rule::RuleDisable,
        ]);
        act.rules_issued = true;
    }
    let spaces = &mut state.spaces;
    if !act.spaces_issued && act.activated_at < SPACES_PROVISIONING_START
        && !spaces.capabilities.keys().any(|key| key.starts_with(&prefix))
        && !spaces.policies.values().any(|r| r.tenant_id == id)
        && !spaces.grants.values().any(|r| r.tenant_id == id)
        && !spaces.audit_events.iter().any(|r| r.tenant_id == id)
        && !spaces.commit_receipts.iter().any(|r| r.tenant_id == id)
    {
        // Freeze the b69b1b06 set. Later access management grants are excluded.
        use crate::core_ops::spaces::model::SpaceCapability as Space;
        spaces.grant_capabilities(id, owner, &[
            Space::SpaceList, Space::CommunityInitialSpacesRead, Space::CommunityInitialSpacesPublish,
        ]);
        act.spaces_issued = true;
    }
    if act.migration_issued || act.activated_at >= MIGRATION_PROVISIONING_START {
        return Ok(());
    }
    let migration = &mut state.migration;
    if migration.capabilities.keys().any(|key| key.starts_with(&prefix))
        || migration.candidates.values().any(|r| r.tenant_id == id)
        || migration.previews.values().any(|r| r.tenant_id == id)
        || migration.plans.values().any(|r| r.tenant_id == id)
        || migration.cohorts.values().any(|r| r.tenant_id == id)
        || migration.checkpoints.values().any(|r| r.tenant_id == id)
        || migration.commit_receipts.iter().any(|r| r.tenant_id == id)
        || migration.audit_events.iter().any(|r| r.tenant_id == id)
        || migration.ft_choices.values().any(|r| r.coordinates.project_id == id)
        || migration.ft_notices.values().any(|r| r.coordinates.project_id == id)
        // Stored results identify a plan, not a tenant. An orphan cannot
        // be proven to belong to another project.
        || migration.idempotency.values().any(|r| {
            r.response.get("migration_id").and_then(Value::as_str)
                .and_then(|plan| migration.plans.get(plan))
                .is_none_or(|plan| plan.tenant_id == id)
        })
    {
        return Ok(());
    }
    migration.grant_capabilities(id, owner, &[MigrationRead, MigrationManage]);
    act.migration_issued = true;
    Ok(())
}

// Only after verify_active, under the activation lock. Legacy activations
// predate both plan provisioning and portal grants. revoke_capability keeps
// the key even when the last capability is removed, so ANY row vetoes repair.
fn issue_legacy_plan_read(state: &mut MfaState, id: &str, owner: &str) -> Result<()> {
    use crate::core_ops::portal::model::PortalCapability::PortalPlanRead;
    let origin = state.ft_projects.personal.get_mut(id).ok_or(DENIED)?;
    let act = origin.activation.as_mut().ok_or(DENIED)?;
    if act.plan_read_issued || origin.successor.is_some() || origin.owner != owner
        || state.portal.plans.contains_key(id)
        || state.portal.plans.values().any(|plan| plan.tenant_id == id)
        || state.portal.capabilities.keys().any(|key| key.starts_with(&format!("{id}:")))
    {
        return Ok(());
    }
    let audit = &state.management_ops.operations[&act.operation_id];
    let member = &state.project_team.members[&act.member_id];
    let grant = &state.authority.grants[&act.grant_id];
    if audit.created_at_secs != act.activated_at || audit.correlation_id != act.operation_id
        || audit.reason_code != "FT_PERSONAL_PROJECT_ACTIVATED" || audit.local_state != "ACTIVE"
        || member.epoch != 1 || member.joined_at != act.activated_at
        || member.source_invitation_id.is_some() || grant.version != 1
        || grant.expires_at.is_some() || state.portal.version == u64::MAX
    {
        return Ok(());
    }
    state.portal.grant_capabilities(id, owner, &[PortalPlanRead]);
    state.portal.bump_version();
    act.plan_read_issued = true;
    Ok(())
}

/// Use the workspace version from create, list or switch. Reopening keeps
/// the original authority grant and the browser logs the session activation.
pub(crate) fn activate_personal(
    state: &mut MfaState,
    owner: &str,
    project_id: &str,
    expected_version: u64,
    now: i64,
) -> Result<Value> {
    let id = project_id;
    if is_archived(state,id) {return Err(DENIED)}
    let origin = state.ft_projects.personal.get(id).ok_or(DENIED)?;
    if !telegram(owner)
        || origin.current_owner() != owner
        || origin.created_at > now
        || origin.created_at <= 0
        || origin.session.is_empty()
        || origin.audience.is_empty()
        || !id.starts_with("ft-project-")
        || state.ft_projects.activated.contains_key(id)
        || state
            .ft_projects
            .activated
            .values()
            .any(|a| a.project_id == id)
        || state.project_team.first_owner_admissions.contains_key(id)
        || state.project_team.activations.contains_key(id)
    {
        return Err(DENIED);
    }
    let ws = state.ft_projects.owners.get(owner).ok_or(DENIED)?;
    let home = owned(state, owner, id, now)?;
    if ws.version != expected_version || ws.selected.as_deref() != Some(id) {
        return Err(CONFLICT);
    }
    if home.state == HomeProjectState::Staged {
        let mut candidate = state.clone();
        promote(&mut candidate, id, origin, now)?;
        verify_active(&candidate, id, now)?;
        *state = candidate;
    } else {
        verify_active(state, id, now)?;
        issue_legacy_plan_read(state, id, owner)?;
        issue_legacy_owner_capabilities(state, id, owner)?;
    }
    let mut result = view(state, owner, now);
    result["project_id"] = json!(id);
    result["activation_operation_id"] = json!(
        state.ft_projects.personal[id]
            .activation
            .as_ref()
            .ok_or(DENIED)?
            .operation_id
    );
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    const OWNER: &str = "subj-tg-42";
    fn draft() -> (MfaState, String) {
        let mut s = MfaState::default();
        let (v, _) = apply(
            &mut s,
            OWNER,
            Command::Create {
                name: "Test".into(),
                description: String::new(),
                expected_version: 0,
                idempotency_key: "first".into(),
            },
            10,
        )
        .unwrap();
        let id = v["created_project_id"].as_str().unwrap().to_owned();
        remember_creation(&mut s, &id, OWNER, "session-42", "bot-1", 10).unwrap();
        (s, id)
    }
    fn reject(s: &mut MfaState, owner: &str, id: &str, v: u64, code: &str) {
        let before = serde_json::to_vec(s).unwrap();
        assert_eq!(activate_personal(s, owner, id, v, 15), Err(code));
        assert_eq!(serde_json::to_vec(s).unwrap(), before);
    }
    #[test]
    fn safety_is_owner_only_once_and_never_reinstates_revoked_access() {
        let (mut s, id) = draft();
        activate_personal(&mut s, OWNER, &id, 1, 11).unwrap();
        assert!(!s.detectors.has_capability(&id, OWNER, DetectorTool::DetectorsPolicyManage));
        assert!(!s.moderation.has_capability(&id, OWNER, ModTool::ModerationRead));
        let version = safety_version(&s, &id, OWNER, 12).unwrap();
        assert_eq!(safety_version(&s, &id, "foreign", 12), None);
        assert!(enable_safety(&mut s, &id, OWNER, 12, version + 1).is_err());
        enable_safety(&mut s, &id, OWNER, 12, version).unwrap();
        assert!(s.moderation.has_capability(&id, OWNER, ModTool::ModerationRead));
        assert!(s.detectors.has_capability(&id, OWNER, DetectorTool::DetectorsPolicyManage));
        s.moderation.revoke_capability(&id, OWNER, ModTool::ModerationRead);
        s.detectors.revoke_capability(&id, OWNER, DetectorTool::DetectorsPolicyManage);
        activate_personal(&mut s, OWNER, &id, 2, 13).unwrap();
        assert!(!s.detectors.has_capability(&id, OWNER, DetectorTool::DetectorsPolicyManage));
        assert!(enable_safety(&mut s, &id, OWNER, 13, version).is_err());
        assert!(!s.moderation.has_capability(&id, OWNER, ModTool::ModerationRead));
    }

    #[test]
    fn legacy_support_requires_access_history_and_cannot_restore_revocations() {
        use crate::core_ops::portal::{model::PortalCapability::*, support::test_queue_access};
        use crate::core_ops::{access_queue::model::AccessQueueState,
            spaces::model::SpaceCapability as Space};
        let (mut s, id) = draft();
        activate_personal(&mut s, OWNER, &id, 1, 11).unwrap();
        let key = AccessQueueState::subject_cap_key(&id, OWNER);
        s.access_queue.subject_capabilities.remove(&key);
        for cap in [Space::GrantRead, Space::AccessManage] {
            s.spaces.revoke_capability(&id, OWNER, cap);
        }
        let act = s.ft_projects.personal.get_mut(&id).unwrap().activation.as_mut().unwrap();
        act.support_issued = false;
        for cap in [PortalSupportRead, PortalSupportTeam] {
            s.portal.revoke_capability(&id, OWNER, cap);
        }
        assert_eq!(legacy_support_version(&s, &id, OWNER, 12), None);
        s.ft_projects.personal.get_mut(&id).unwrap().activation.as_mut().unwrap().access_issued = false;
        let version = legacy_access_version(&s, &id, OWNER, 12).unwrap();
        upgrade_access(&mut s, &id, OWNER, 12, version).unwrap();
        assert_eq!(legacy_support_version(&s, &id, "foreign", 13), None);
        assert!(upgrade_support(&mut s, &id, OWNER, 13, version + 1).is_err());
        upgrade_support(&mut s, &id, OWNER, 13, version).unwrap();
        assert!(test_queue_access(&s, &id, OWNER, 13));
        for cap in [PortalSupportRead, PortalSupportTeam] {
            s.portal.revoke_capability(&id, OWNER, cap);
        }
        assert!(upgrade_support(&mut s, &id, OWNER, 14, version).is_err());
        s.ft_projects.personal.get_mut(&id).unwrap().activation.as_mut().unwrap().support_issued = false;
        assert_eq!(legacy_support_version(&s, &id, OWNER, 14), None);
    }

    #[test]
    fn legacy_access_is_opt_in_scoped_and_never_reissued() {
        use crate::core_ops::{access_queue::model::AccessQueueState,
            spaces::model::SpaceCapability as Space};
        let (mut s, id) = draft();
        activate_personal(&mut s, OWNER, &id, 1, 11).unwrap();
        let key = AccessQueueState::subject_cap_key(&id, OWNER);
        s.access_queue.subject_capabilities.remove(&key);
        for cap in [Space::GrantRead, Space::AccessManage] {
            s.spaces.revoke_capability(&id, OWNER, cap);
        }
        assert_eq!(legacy_access_version(&s, &id, OWNER, 12), None);
        s.ft_projects.personal.get_mut(&id).unwrap().activation.as_mut().unwrap().access_issued = false;
        let version = legacy_access_version(&s, &id, OWNER, 12).unwrap();
        assert_eq!(legacy_access_version(&s, &id, "subj-tg-43", 12), None);
        let mut veto = s.clone();
        veto.access_queue.subject_capabilities.insert(key, Default::default());
        assert_eq!(legacy_access_version(&veto, &id, OWNER, 12), None);
        use crate::core_ops::access_queue::model::{AccessRequestRecord, DecisionHistoryEntry};
        s.access_queue.grant_capabilities(&id, OWNER, &["access.self"]);
        assert_eq!(legacy_access_version(&s, &id, OWNER, 12), None);
        s.access_queue.requests.insert("own".into(), AccessRequestRecord {
            tenant_id: id.clone(), subject_id: OWNER.into(), created_at_secs: 12,
            submission_id: Some("form".into()), history: vec![DecisionHistoryEntry {
                actor_subject_id: OWNER.into(), ..Default::default()
            }], ..Default::default()
        });
        assert_eq!(legacy_access_version(&s, &id, OWNER, 12), Some(version));
        assert!(upgrade_access(&mut s, &id, OWNER, 12, version + 1).is_err());
        assert!(!s.access_queue.has_capability(&id, OWNER, "access.read"));
        upgrade_access(&mut s, &id, OWNER, 12, version).unwrap();
        assert!(s.access_queue.has_capability(&id, OWNER, "access.self"));
        assert!(s.access_queue.has_capability(&id, OWNER, "request.decide"));
        assert!(!s.access_queue.has_capability(&id, OWNER, "request.override"));
        assert!(s.spaces.has_capability(&id, OWNER, Space::AccessManage));
        s.access_queue.revoke_capability(&id, OWNER, "request.decide");
        assert!(upgrade_access(&mut s, &id, OWNER, 13, version).is_err());
        assert!(!s.access_queue.has_capability(&id, OWNER, "request.decide"));
    }
    #[test]
    fn legacy_rules_and_spaces_respect_separate_cutoffs_and_revocations() {
        use crate::core_ops::{
            rule_editor::model::{RuleEditorCapability as Rule, RuleEditorState},
            spaces::model::{SpaceCapability as Space, SpacesState},
        };
        for at in [SPACES_PROVISIONING_START - 1, SPACES_PROVISIONING_START,
            RULES_PROVISIONING_START - 1, RULES_PROVISIONING_START]
        {
            let (mut s, id) = draft();
            activate_personal(&mut s, OWNER, &id, 1, at).unwrap();
            let reopen = |s: &mut MfaState| {
                activate_personal(s, OWNER, &id, 2, RULES_PROVISIONING_START + 1).unwrap();
            };
            let rk = RuleEditorState::cap_key(&id, OWNER);
            let sk = SpacesState::cap_key(&id, OWNER);
            s.rule_editor.capabilities.remove(&rk);
            s.spaces.capabilities.remove(&sk);
            let act = s.ft_projects.personal.get_mut(&id).unwrap().activation.as_mut().unwrap();
            act.rules_issued = false;
            act.spaces_issued = false;
            let mut blocked = s.clone();
            blocked.rule_editor.grant_capabilities(&id, OWNER, &[Rule::RuleRead]);
            blocked.rule_editor.revoke_capability(&id, OWNER, Rule::RuleRead);
            blocked.spaces.grant_capabilities(&id, "foreign", &[Space::SpaceList]);
            blocked.spaces.revoke_capability(&id, "foreign", Space::SpaceList);
            reopen(&mut blocked);
            assert!(blocked.rule_editor.capabilities[&rk].is_empty());
            assert!(!blocked.spaces.capabilities.contains_key(&sk));

            reopen(&mut s);
            if at < RULES_PROVISIONING_START {
                assert_eq!(s.rule_editor.capabilities[&rk], Rule::ALL.into_iter().collect());
            } else {
                assert!(!s.rule_editor.capabilities.contains_key(&rk));
            }
            if at < SPACES_PROVISIONING_START {
                assert_eq!(s.spaces.capabilities[&sk], [
                    Space::SpaceList, Space::CommunityInitialSpacesRead,
                    Space::CommunityInitialSpacesPublish,
                ].into_iter().collect());
            } else {
                assert!(!s.spaces.capabilities.contains_key(&sk));
            }
            s.rule_editor.capabilities.remove(&rk);
            s.spaces.capabilities.remove(&sk);
            reopen(&mut s);
            assert!(!s.rule_editor.capabilities.contains_key(&rk));
            assert!(!s.spaces.capabilities.contains_key(&sk));
        }
    }

    #[test]
    fn legacy_migration_only_once_for_untouched_first_activation() {
        use crate::core_ops::migration::model::{
            MigrationCapability::{MigrationManage, MigrationRead}, MigrationState,
        };
        let (mut s, id) = draft();
        let at = MIGRATION_PROVISIONING_START - 1;
        activate_personal(&mut s, OWNER, &id, 1, at).unwrap();
        let reopen = |s: &mut MfaState| {
            activate_personal(s, OWNER, &id, 2, at + 2).unwrap();
        };
        let key = MigrationState::cap_key(&id, OWNER);
        s.migration.capabilities.remove(&key);
        reopen(&mut s);
        assert!(!s.migration.capabilities.contains_key(&key));
        let act = s.ft_projects.personal.get_mut(&id).unwrap().activation.as_mut().unwrap();
        let member = act.member_id.clone();
        let op = act.operation_id.clone();
        let mut old = serde_json::to_value(&*act).unwrap();
        old.as_object_mut().unwrap().remove("migration_issued");
        *act = serde_json::from_value(old).unwrap();

        for subject in [OWNER, "subj-tg-43"] {
            let mut blocked = s.clone();
            blocked.migration.grant_capabilities(&id, subject, &[MigrationRead]);
            blocked.migration.revoke_capability(&id, subject, MigrationRead);
            let before = blocked.migration.capabilities.clone();
            reopen(&mut blocked);
            assert_eq!(blocked.migration.capabilities, before);
        }
        let mut changed = s.clone();
        changed.authority.memberships.get_mut(&member).unwrap().version += 1;
        reopen(&mut changed);
        assert!(!changed.migration.capabilities.contains_key(&key));
        let mut changed = s.clone();
        changed.management_ops.operations.get_mut(&op).unwrap().created_at_secs -= 1;
        reopen(&mut changed);
        assert!(!changed.migration.capabilities.contains_key(&key));

        reopen(&mut s);
        assert_eq!(s.migration.capabilities[&key], [MigrationRead, MigrationManage].into_iter().collect());
        s.migration.capabilities.remove(&key);
        reopen(&mut s);
        assert!(!s.migration.capabilities.contains_key(&key));

        let (mut current, project) = draft();
        activate_personal(&mut current, OWNER, &project, 1, at + 1).unwrap();
        current.ft_projects.personal.get_mut(&project).unwrap().activation.as_mut().unwrap()
            .migration_issued = false;
        current.migration.capabilities.remove(&MigrationState::cap_key(&project, OWNER));
        activate_personal(&mut current, OWNER, &project, 2, at + 2).unwrap();
        assert!(!current.migration.has_capability(&project, OWNER, MigrationRead));
    }

    #[test]
    fn legacy_plan_read_once() {
        use crate::core_ops::portal::model::{PortalCapability::PortalPlanRead, PortalState};
        let (mut s, id) = draft();
        activate_personal(&mut s, OWNER, &id, 1, 11).unwrap();
        let key = PortalState::cap_key(&id, OWNER);
        s.portal.plans.remove(&id);
        s.portal.capabilities.remove(&key);
        activate_personal(&mut s, OWNER, &id, 2, 12).unwrap();
        assert!(!s.portal.capabilities.contains_key(&key));
        s.ft_projects.personal.get_mut(&id).unwrap().activation.as_mut().unwrap().plan_read_issued = false;
        let mut revoked = s.clone();
        revoked.portal.grant_capabilities(&id, OWNER, &[PortalPlanRead]);
        revoked.portal.revoke_capability(&id, OWNER, PortalPlanRead);
        activate_personal(&mut revoked, OWNER, &id, 2, 13).unwrap();
        assert!(revoked.portal.capabilities[&key].is_empty());
        reject(&mut s, "subj-tg-43", &id, 2, DENIED);
        reject(&mut s, OWNER, &id, 1, CONFLICT);
        activate_personal(&mut s, OWNER, &id, 2, 16).unwrap();
        assert_eq!(s.portal.capabilities[&key], [PortalPlanRead].into_iter().collect());
        assert!(!s.portal.plans.contains_key(&id));
        s.portal.revoke_capability(&id, OWNER, PortalPlanRead);
        activate_personal(&mut s, OWNER, &id, 2, 17).unwrap();
        assert!(s.portal.capabilities[&key].is_empty());
    }

    #[test]
    fn editor_is_personal_and_reopen_preserves_revocation() {
        use crate::core_ops::onboarding::model::{OnboardingCapability as Cap, has_capability, revoke_capability};
        let (mut s, id) = draft();
        activate_personal(&mut s, OWNER, &id, 1, 11).unwrap();
        assert!(ensure_editor(&mut s, "foreign", &id, 12).is_err());
        ensure_editor(&mut s, OWNER, &id, 12).unwrap();
        let cid = s.ux_home.projects[&id].community_id.clone();
        assert_eq!(s.onboarding.communities[&cid].tenant_id, id);
        assert!(has_capability(&s.onboarding, OWNER, &id, &cid, Cap::FormDraft));
        assert!(!has_capability(&s.onboarding, OWNER, "other", &cid, Cap::FormDraft));
        revoke_capability(&mut s.onboarding, &id, &cid, OWNER, Cap::FormDraft);
        ensure_editor(&mut s, OWNER, &id, 13).unwrap();
        assert!(!has_capability(&s.onboarding, OWNER, &id, &cid, Cap::FormDraft));
        assert_eq!(s.onboarding.communities[&cid].updated_at_secs, 11);
        s.authority.grants.clear();
        assert!(!editor_allowed(&s, OWNER, &id, 14));
    }

    #[test]
    fn first_activation_opens_only_the_owned_queue_and_preserves_revocation() {
        use crate::core_ops::portal::{model::PortalCapability, support::test_queue_access};
        let (mut state, id) = draft();
        assert!(!test_queue_access(&state, &id, OWNER, 10));
        activate_personal(&mut state, OWNER, &id, 1, 11).unwrap();
        assert!(test_queue_access(&state, &id, OWNER, 11));
        assert!(!test_queue_access(&state, &id, "foreign", 11));
        assert!(!test_queue_access(&state, "other", OWNER, 11));
        for cap in [PortalCapability::PortalSupportRead, PortalCapability::PortalSupportTeam] {
            let mut revoked = state.clone();
            revoked.portal.revoke_capability(&id, OWNER, cap);
            activate_personal(&mut revoked, OWNER, &id, 2, 12).unwrap();
            assert!(!revoked.portal.has_capability(&id, OWNER, cap));
            assert!(!test_queue_access(&revoked, &id, OWNER, 12));
        }
    }

    #[test]
    fn onboarding_is_personal_and_reopen_preserves_revocation() {
        use crate::core_ops::rule_editor::model::RuleEditorCapability as Rule;
        use crate::core_ops::spaces::model::SpaceCapability as Space;
        use crate::core_ops::portal::model::PortalCapability::{PortalPlanRead, PortalPlanManage};
        use crate::core_ops::migration::model::MigrationCapability::{MigrationManage, MigrationRead};
        use crate::core_ops::spaces::model::SpaceCapability::SpaceList;
        let (mut state, id) = draft();
        let mut occupied = state.clone();
        occupied.rule_editor.grant_capabilities(&id, "foreign", &[Rule::RuleRead]);
        reject(&mut occupied, OWNER, &id, 1, DENIED);
        let mut conflict = state.clone();
        conflict.migration.grant_capabilities(&id, "foreign", &[MigrationRead]);
        reject(&mut conflict, OWNER, &id, 1, DENIED);
        let mut conflict = state.clone();
        conflict.portal.grant_capabilities(&id, "foreign", &[PortalPlanRead]);
        reject(&mut conflict, OWNER, &id, 1, DENIED);
        assert!(!state.migration.has_capability(&id, OWNER, MigrationRead));
        activate_personal(&mut state, OWNER, &id, 1, 11).unwrap();
        assert!(state.access_queue.has_capability(&id, OWNER, "access.read"));
        assert!(state.portal.has_capability(&id, OWNER, PortalPlanRead));
        assert!(!state.portal.has_capability(&id, OWNER, PortalPlanManage));
        assert!(!state.portal.has_capability(&id, "foreign", PortalPlanRead));
        assert!(!state.portal.has_capability("other", OWNER, PortalPlanRead));
        state.portal.revoke_capability(&id, OWNER, PortalPlanRead);
        assert!(state.access_queue.has_capability(&id, OWNER, "request.override"));
        assert!(!state.access_queue.has_capability(&id, "foreign", "request.override"));
        state.access_queue.revoke_capability(&id, OWNER, "request.override");
        use crate::core_ops::onboarding::model::{has_capability, revoke_capability, OnboardingCapability::SourceAggregateRead};
        let cid = state.ux_home.projects[&id].community_id.clone();
        assert!(has_capability(&state.onboarding, OWNER, &id, &cid, SourceAggregateRead));
        assert!(!has_capability(&state.onboarding, "foreign", &id, &cid, SourceAggregateRead));
        revoke_capability(&mut state.onboarding, &id, &cid, OWNER, SourceAggregateRead);
        assert!(!state.access_queue.has_capability(&id, "foreign", "access.read"));
        assert!(state.spaces.has_capability(&id, OWNER, SpaceList));
        for cap in [Space::CommunityInitialSpacesRead, Space::CommunityInitialSpacesPublish] {
            assert!(state.spaces.has_capability(&id, OWNER, cap));
            assert!(!state.spaces.has_capability(&id, "foreign", cap));
        }
        for cap in [Space::GrantRead, Space::AccessManage] {
            assert!(state.spaces.has_capability(&id, OWNER, cap));
            assert!(!state.spaces.has_capability(&id, "foreign", cap));
            assert!(!state.spaces.has_capability("other", OWNER, cap));
            state.spaces.revoke_capability(&id, OWNER, cap);
        }
        assert!(state.access_queue.has_capability(&id, OWNER, "request.decide"));
        assert!(!state.access_queue.has_capability(&id, "foreign", "request.decide"));
        state.access_queue.revoke_capability(&id, OWNER, "request.decide");
        for cap in Rule::ALL {
            assert!(state.rule_editor.has_capability(&id, OWNER, cap));
            assert!(!state.rule_editor.has_capability(&id, "foreign", cap));
            assert!(!state.rule_editor.has_capability("other", OWNER, cap));
        }
        state.rule_editor.revoke_capability(&id, OWNER, Rule::RuleRollback);
        state.spaces.revoke_capability(&id, OWNER, Space::CommunityInitialSpacesPublish);
        assert!(!state.spaces.has_capability(&id, "foreign", SpaceList));
        state.spaces.revoke_capability(&id, OWNER, SpaceList);
        state.access_queue.revoke_capability(&id, OWNER, "access.read");
        for capability in [MigrationRead, MigrationManage] {
            assert!(state.migration.has_capability(&id, OWNER, capability));
            assert!(!state.migration.has_capability(&id, "foreign", capability));
            assert!(!state.migration.has_capability("other", OWNER, capability));
            state.migration.revoke_capability(&id, OWNER, capability);
        }
        activate_personal(&mut state, OWNER, &id, 2, 12).unwrap();
        assert!(!state.spaces.has_capability(&id, OWNER, SpaceList));
        assert!(!state.spaces.has_capability(&id, OWNER, Space::AccessManage));
        assert!(!state.spaces.has_capability(&id, OWNER, Space::GrantRead));
        assert!(!state.access_queue.has_capability(&id, OWNER, "request.decide"));
        assert!(!state.access_queue.has_capability(&id, OWNER, "request.override"));
        assert!(!has_capability(&state.onboarding, OWNER, &id, &cid, SourceAggregateRead));
        assert!(!state.rule_editor.has_capability(&id, OWNER, Rule::RuleRollback));
        assert!(!state.spaces.has_capability(&id, OWNER, Space::CommunityInitialSpacesPublish));
        assert!(!state.access_queue.has_capability(&id, OWNER, "access.read"));
        assert!(!state.portal.has_capability(&id, OWNER, PortalPlanRead));
        assert!(!state.migration.has_capability(&id, OWNER, MigrationRead));
        assert!(!state.migration.has_capability(&id, OWNER, MigrationManage));
    }
    #[test]
    fn warning_grant_requires_current_owner_resource_and_existing_action() {
        use crate::authority::model::{Resource, ResourceStatus};
        let (mut s, id) = draft();
        activate_personal(&mut s, OWNER, &id, 1, 11).unwrap();
        let root = s.ft_projects.personal[&id].activation.as_ref().unwrap().grant_id.clone();
        let resource = "ft-resource-1";
        s.authority.resources.insert(resource.into(), Resource {
            id: resource.into(), project_id: id.clone(), version: 1, status: ResourceStatus::Active,
        });
        let select = |s: &MfaState| crate::core_ops::ft_projects::warning_grant(s, OWNER, &id, resource, 12);
        assert_eq!(select(&s), Ok(root.clone()));
        assert_eq!(warning_grant(&s, "subj-tg-43", &id, resource, 12), Err(DENIED));
        assert_eq!(warning_grant(&s, OWNER, &id, resource, 10), Err(DENIED));
        s.authority.resources.get_mut(resource).unwrap().status = ResourceStatus::Disabled;
        assert_eq!(select(&s), Err(DENIED));
        s.authority.resources.get_mut(resource).unwrap().status = ResourceStatus::Active;
        s.authority.grants.get_mut(&root).unwrap().actions.remove(&Action::ModerationRestrict);
        assert_eq!(select(&s), Err(DENIED));
    }

    #[test]
    fn project_only_and_reopen_without_regrant() {
        let (mut s, id) = draft();
        let first = activate_personal(&mut s, OWNER, &id, 1, 11).unwrap();
        assert_eq!(first["version"], 2);
        assert_eq!(first["projects"][0]["state"], "ACTIVE");
        assert_eq!(first["projects"][0]["step"], "resource");
        let g = s.authority.grants.values().next().unwrap();
        assert_eq!(g.scope.project_id(), id);
        assert!(!g.actions.contains(&Action::DiagnosticsRead));
        assert!(g.actions.contains(&Action::BindingManage));
        assert!(s.project_team.first_owner_admissions.is_empty());
        assert!(s.project_team.activations.is_empty());
        assert_eq!(s.project_team.member(&id, OWNER).unwrap().role, Role::Owner);
        assert_eq!(s.management_ops.operations.len(), 1);
        reject(&mut s, OWNER, &id, 1, CONFLICT);
        let before = serde_json::to_vec(&s).unwrap();
        let mut restored: MfaState = serde_json::from_slice(&before).unwrap();
        assert_eq!(
            activate_personal(&mut restored, OWNER, &id, 2, 15).unwrap(),
            first
        );
        assert_eq!(serde_json::to_vec(&restored).unwrap(), before);
    }
    #[test]
    fn foreign_stale_legacy_and_partial_write_denied() {
        let (mut s, id) = draft();
        reject(&mut s, "subj-tg-43", &id, 1, DENIED);
        reject(&mut s, OWNER, &id, 0, CONFLICT);
        s.project_team.version = u64::MAX;
        reject(&mut s, OWNER, &id, 1, CONFLICT);
        s.ft_projects.personal.clear();
        reject(&mut s, OWNER, &id, 1, DENIED);
    }
    #[test]
    fn expired_revoked_removed_or_changed_owner_cannot_reopen() {
        let (mut s, id) = draft();
        activate_personal(&mut s, OWNER, &id, 1, 11).unwrap();
        let mut changed = s.clone();
        changed
            .authority
            .grants
            .values_mut()
            .next()
            .unwrap()
            .expires_at = Some(15);
        reject(&mut changed, OWNER, &id, 2, DENIED);
        let mut changed = s.clone();
        changed.authority.grants.values_mut().next().unwrap().status = Status::Revoked;
        reject(&mut changed, OWNER, &id, 2, DENIED);
        let mut changed = s.clone();
        changed
            .project_team
            .members
            .values_mut()
            .next()
            .unwrap()
            .status = MemberStatus::Removed;
        reject(&mut changed, OWNER, &id, 2, DENIED);
        s.authority.projects.get_mut(&id).unwrap().ownership_epoch += 1;
        reject(&mut s, OWNER, &id, 2, DENIED);
    }
}

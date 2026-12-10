//! DEV13 bridge to the accepted DEV12 policy/grants. No second permission engine.
//! S4 authenticates current Session and loads this state in the existing UOW;
//! it consumes exact DEV11 proof/approval and persists mutation/audit/receipt
//! atomically. Plans and these working-copy changes are not durable by themselves.
use crate::{
    authority::{
        grants::{self, GrantChange, GrantError, GrantMutation, GrantPlan},
        model::{Action, AuthorityState, Scope},
        policy::{self, AuthorityDecision, PolicyError},
    },
    identity::store::IdentityUnitOfWork,
    mfa::shared::VerifiedActor,
};
use chrono::{DateTime, Utc};

pub(crate) fn authorize_action(
    state: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    action: Action,
    scope: &Scope,
    now: DateTime<Utc>,
) -> Result<AuthorityDecision, PolicyError> {
    policy::authorize(state, actor, uow, action, scope, now)
}

/// Returns the actual DEV12 plan and its version-bound intent_payload. S4 must
/// consume required proof/approval for THAT plan, then call apply_individual.
pub(crate) fn plan_individual(
    state: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    request: GrantMutation,
    now: DateTime<Utc>,
) -> Result<GrantPlan, GrantError> {
    grants::plan_mutation(state, actor, uow, request, now)
}

pub(crate) fn apply_individual(
    state: &mut AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    plan: GrantPlan,
    now: DateTime<Utc>,
) -> Result<GrantChange, GrantError> {
    grants::apply_plan(state, actor, uow, plan, now)
}

use crate::{
    authority::model::{Role, Status},
    identity::store::UowBinding,
};

/// Nonserializable current-UOW plan; target metadata and bytes feed DEV11 intent.
/// No role, approval or trusted identity can be supplied by a caller boolean.
pub(crate) struct MemberRemovalPlan {
    project_id: String,
    subject_id: String,
    membership_id: String,
    membership_version: u64,
    membership_epoch: u64,
    state_version: u64,
    issuer: String,
    session: String,
    binding: UowBinding,
}
impl MemberRemovalPlan {
    pub(crate) fn scope(&self) -> Scope {
        Scope::Project {
            project_id: self.project_id.clone(),
        }
    }
    pub(crate) fn target_id(&self) -> &str {
        &self.membership_id
    }
    pub(crate) fn target_version(&self) -> u64 {
        self.membership_version
    }
    pub(crate) fn intent_payload(&self) -> Result<Vec<u8>, GrantError> {
        serde_json::to_vec(&(
            "member.exclude",
            self.state_version,
            &self.project_id,
            &self.subject_id,
            &self.membership_id,
            self.membership_version,
            self.membership_epoch,
        ))
        .map_err(|_| GrantError::InvalidInput)
    }
}

/// S2/S4 call this before requesting the exact strong proof/approval. Owner
/// transfer is a separate workflow; this path cannot remove the first owner.
pub(crate) fn plan_member_removal(
    state: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    project_id: &str,
    subject_id: &str,
    expected_membership_version: u64,
    now: DateTime<Utc>,
) -> Result<MemberRemovalPlan, GrantError> {
    let scope = Scope::Project {
        project_id: project_id.into(),
    };
    policy::authorize(state, actor, uow, Action::CapabilityDelegate, &scope, now).map_err(
        |error| match error {
            PolicyError::Denied => GrantError::Denied,
            PolicyError::Conflict => GrantError::Conflict,
        },
    )?;
    let member = state
        .membership(project_id, subject_id)
        .ok_or(GrantError::Denied)?;
    if member.status != Status::Active
        || member.role == Role::Owner
        || state.projects[project_id].owner_subject_id == subject_id
        || actor.subject_id() == subject_id
    {
        return Err(GrantError::Denied);
    }
    if expected_membership_version == 0 || member.version != expected_membership_version {
        return Err(GrantError::Conflict);
    }
    Ok(MemberRemovalPlan {
        project_id: project_id.into(),
        subject_id: subject_id.into(),
        membership_id: member.id.clone(),
        membership_version: member.version,
        membership_epoch: member.epoch,
        state_version: state.version,
        issuer: actor.subject_id().into(),
        session: actor.session_id().into(),
        binding: uow.binding(),
    })
}

#[derive(Debug, serde::Serialize)]
pub(crate) struct MemberRemovalChange {
    pub(crate) membership_id: String,
    pub(crate) membership_version: u64,
    pub(crate) membership_epoch: u64,
    pub(crate) state_version: u64,
    pub(crate) revoked_grant_ids: Vec<String>,
}

/// S4 calls AFTER exact proof/independent approval validation, in the same UOW.
/// Every revoke uses DEV12 grants plan/apply (including descendant revocation).
/// Membership epoch also invalidates any retained invitations/issuer lineage.
/// S2 must reject pending invitations whose captured issuer epoch no longer
/// matches this current membership; no old invitation may reinstate these rights.
pub(crate) fn apply_member_removal(
    state: &mut AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    plan: MemberRemovalPlan,
    now: DateTime<Utc>,
) -> Result<MemberRemovalChange, GrantError> {
    if !uow.matches_binding(&plan.binding)
        || plan.issuer != actor.subject_id()
        || plan.session != actor.session_id()
        || plan.state_version != state.version
    {
        return Err(GrantError::Conflict);
    }
    let current = plan_member_removal(
        state,
        actor,
        uow,
        &plan.project_id,
        &plan.subject_id,
        plan.membership_version,
        now,
    )?;
    if current.membership_id != plan.membership_id
        || current.membership_epoch != plan.membership_epoch
    {
        return Err(GrantError::Conflict);
    }
    let mut candidate = state.clone();
    let roots: Vec<String> = candidate
        .grants
        .values()
        .filter(|grant| {
            grant.scope.project_id() == plan.project_id
                && (grant.subject_id == plan.subject_id
                    || grant.issuer_subject_id == plan.subject_id)
                && grant.status == Status::Active
        })
        .map(|grant| grant.id.clone())
        .collect();
    let mut revoked = std::collections::BTreeSet::new();
    for id in roots {
        let grant = &candidate.grants[&id];
        if grant.status == Status::Revoked {
            continue;
        }
        let request = GrantMutation::Revoke {
            grant_id: id,
            expected_version: grant.version,
        };
        let revoke = grants::plan_mutation(&candidate, actor, uow, request, now)?;
        let result = grants::apply_plan(&mut candidate, actor, uow, revoke, now)?;
        revoked.extend(result.revoked_ids);
    }
    let member = candidate
        .memberships
        .get_mut(&plan.membership_id)
        .ok_or(GrantError::Conflict)?;
    member.epoch = member.epoch.checked_add(1).ok_or(GrantError::Conflict)?;
    member.version = member.version.checked_add(1).ok_or(GrantError::Conflict)?;
    member.status = Status::Revoked;
    candidate.version = candidate
        .version
        .checked_add(1)
        .ok_or(GrantError::Conflict)?;
    candidate.validate().map_err(|_| GrantError::InvalidInput)?;
    let result = MemberRemovalChange {
        membership_id: plan.membership_id.clone(),
        membership_version: candidate.memberships[&plan.membership_id].version,
        membership_epoch: candidate.memberships[&plan.membership_id].epoch,
        state_version: candidate.version,
        revoked_grant_ids: revoked.into_iter().collect(),
    };
    *state = candidate;
    Ok(result)
}

use super::model::{InvitationRecord, InvitationStatus, ProjectTeamState};

// REQUIRED S4 SEAM (existing file is S4-owned, not edited by S3):
// crates/runtime/src/authority/policy.rs at baseline578a60b2:
// -fn current_grant(
// +pub(crate) fn current_grant(
// -fn authorize_member(
// +pub(crate) fn authorize_member(
// These remain crate-private domain checks, not public identity producers.
// This bridge must use the SAME engine, not copy its parent traversal/allow loop.

/// Validates the CURRENT server-stored invitation issuer and parent, including
/// when the addressed recipient is not yet a member. No placeholder membership
/// is created and no VerifiedActor is manufactured from an issuer identifier.
pub(crate) fn check_invitation_authority(
    state: &AuthorityState,
    team: &ProjectTeamState,
    invitation_id: &str,
    now: DateTime<Utc>,
) -> Result<(), GrantError> {
    let invitation = team
        .invitations
        .get(invitation_id)
        .ok_or(GrantError::Denied)?;
    check_invitation_parent(state, invitation, now)
}

/// The argument must be the locked S1/S2 server record, not an HTTP replacement.
/// S2 also uses this for revalidation of the immutable proposed record at issue.
pub(crate) fn check_invitation_parent(
    state: &AuthorityState,
    invitation: &InvitationRecord,
    now: DateTime<Utc>,
) -> Result<(), GrantError> {
    state.validate().map_err(|_| GrantError::InvalidInput)?;
    if invitation.status != InvitationStatus::Invited
        || now.timestamp() >= invitation.expires_at
        || !matches!(invitation.role, Role::Admin | Role::Moderator)
        || invitation.scope.project_id() != invitation.project_id
        || invitation.actions.is_empty()
    {
        return Err(GrantError::Denied);
    }
    let issuer = state
        .membership(&invitation.project_id, &invitation.issuer_subject_id)
        .filter(|member| member.status == Status::Active && member.epoch == invitation.issuer_epoch)
        .ok_or(GrantError::Denied)?;
    let project = state
        .projects
        .get(&invitation.project_id)
        .ok_or(GrantError::Denied)?;
    if project.ownership_epoch != invitation.ownership_epoch {
        return Err(GrantError::Denied);
    }
    policy::authorize_member(
        state,
        &issuer.subject_id,
        issuer.role,
        Action::CapabilityDelegate,
        &invitation.scope,
        now.timestamp(),
    )
    .map_err(|_| GrantError::Denied)?;
    let parent = state
        .grants
        .get(&invitation.parent_grant_id)
        .ok_or(GrantError::Denied)?;
    if parent.subject_id != issuer.subject_id
        || !parent.delegable
        || !policy::scope_contains(&parent.scope, &invitation.scope)
        || !invitation.actions.is_subset(&parent.actions)
        || !policy::expiry_contains(parent.expires_at, Some(invitation.expires_at))
    {
        return Err(GrantError::Denied);
    }
    policy::current_grant(state, parent, now.timestamp()).map_err(|_| GrantError::Denied)?;
    Ok(())
}

#[derive(Debug, serde::Serialize)]
pub(crate) struct AcceptedAuthority {
    pub(crate) membership_id: String,
    pub(crate) membership_epoch: u64,
    pub(crate) membership_version: u64,
    pub(crate) grant_id: String,
    pub(crate) state_version: u64,
}

/// Called by guarded S2 acceptance AFTER actual required DEV11 proof/approval.
/// S4 saves this change with S2 invitation consume/member record, proof consume,
/// audit and receipt in ONE UOW. This is the new invitation-accept transition,
/// not a bypass for individual grant/change/revoke (which use DEV12 plan/apply).
pub(crate) fn accept_invitation_authority(
    state: &mut AuthorityState,
    team: &ProjectTeamState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    invitation_id: &str,
    now: DateTime<Utc>,
) -> Result<AcceptedAuthority, GrantError> {
    check_invitation_authority(state, team, invitation_id, now)?;
    let invitation = &team.invitations[invitation_id];
    if !actor.matches_uow(uow)
        || actor.ensure_current(now).is_err()
        || actor.subject_id() != invitation.recipient_subject_id
        || actor.audience() != invitation.audience
    {
        return Err(GrantError::Denied);
    }
    let mut candidate = state.clone();
    let member = match candidate.membership(&invitation.project_id, actor.subject_id()) {
        Some(old) if old.status == Status::Active => return Err(GrantError::Conflict),
        Some(old) => crate::authority::model::Membership {
            id: old.id.clone(),
            subject_id: old.subject_id.clone(),
            project_id: old.project_id.clone(),
            role: invitation.role,
            epoch: old.epoch.checked_add(1).ok_or(GrantError::Conflict)?,
            version: old.version.checked_add(1).ok_or(GrantError::Conflict)?,
            status: Status::Active,
        },
        None => crate::authority::model::Membership {
            id: fresh_id("membership")?,
            subject_id: actor.subject_id().into(),
            project_id: invitation.project_id.clone(),
            role: invitation.role,
            epoch: 1,
            version: 1,
            status: Status::Active,
        },
    };
    let grant = crate::authority::model::CapabilityGrant {
        id: fresh_id("grant")?,
        subject_id: member.subject_id.clone(),
        scope: invitation.scope.clone(),
        actions: invitation.actions.clone(),
        delegable: invitation.delegable,
        issuer_subject_id: invitation.issuer_subject_id.clone(),
        parent_grant_id: Some(invitation.parent_grant_id.clone()),
        issuer_epoch: invitation.issuer_epoch,
        subject_epoch: member.epoch,
        ownership_epoch: invitation.ownership_epoch,
        version: 1,
        status: Status::Active,
        expires_at: Some(invitation.expires_at),
    };
    candidate
        .memberships
        .insert(member.id.clone(), member.clone());
    if candidate
        .grants
        .insert(grant.id.clone(), grant.clone())
        .is_some()
    {
        return Err(GrantError::Conflict);
    }
    candidate.version = candidate
        .version
        .checked_add(1)
        .ok_or(GrantError::Conflict)?;
    candidate.validate().map_err(|_| GrantError::InvalidInput)?;
    policy::current_grant(&candidate, &grant, now.timestamp()).map_err(|_| GrantError::Denied)?;
    let result = AcceptedAuthority {
        membership_id: member.id,
        membership_epoch: member.epoch,
        membership_version: member.version,
        grant_id: grant.id,
        state_version: candidate.version,
    };
    *state = candidate;
    Ok(result)
}

fn fresh_id(kind: &str) -> Result<String, GrantError> {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes).map_err(|_| GrantError::EntropyUnavailable)?;
    Ok(format!(
        "{kind}-{}",
        bytes
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    ))
}

/// S2 issue seam: authenticates the actual issuer, then uses the SAME current
/// policy and parent validation. Before issue the proposed record is untrusted
/// data; no rights are created by this check or by invitation persistence.
pub(crate) fn check_invitation(
    state: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    invitation: &InvitationRecord,
    now: DateTime<Utc>,
) -> Result<(), GrantError> {
    if invitation.issuer_subject_id != actor.subject_id() {
        return Err(GrantError::Denied);
    }
    policy::authorize(
        state,
        actor,
        uow,
        Action::CapabilityDelegate,
        &invitation.scope,
        now,
    )
    .map_err(|_| GrantError::Denied)?;
    check_invitation_parent(state, invitation, now)
}

/// S2 acceptance seam. S2 provides its locked current record and consumes that
/// invitation in the same working aggregate/UOW as this authority change.
pub(crate) fn accept_invitation(
    state: &mut AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    invitation: &InvitationRecord,
    now: DateTime<Utc>,
) -> Result<GrantChange, GrantError> {
    let mut record_view = ProjectTeamState::default();
    record_view
        .invitations
        .insert(invitation.id.clone(), invitation.clone());
    let accepted =
        accept_invitation_authority(state, &record_view, actor, uow, &invitation.id, now)?;
    Ok(GrantChange {
        grant_version: state.grants[&accepted.grant_id].version,
        grant_id: accepted.grant_id,
        state_version: accepted.state_version,
        revoked_ids: Vec::new(),
    })
}

/// The ONLY first-owner authority constructor. S1's move-only plan can only be
/// produced by the actual restricted-session nomination/enrollment/MFA path.
/// Call before S1 apply_activation, with the real Session transition, in the
/// same S4 UOW; rollback all working copies on any later failure.
pub(crate) fn activate_first_owner(
    state: &mut AuthorityState,
    team: &ProjectTeamState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    plan: &super::project::FirstOwnerActivationPlan,
    now: DateTime<Utc>,
) -> Result<AcceptedAuthority, GrantError> {
    use crate::authority::model::{CapabilityGrant, Membership, Project, ProjectStatus};
    let staged = team
        .projects
        .get(plan.project_id())
        .ok_or(GrantError::Denied)?;
    if !actor.matches_uow(uow)
        || actor.ensure_current(now).is_err()
        || actor.purpose() != crate::identity::session::SessionPurpose::BootstrapRestricted
        || actor.scope_kind() != crate::identity::session::SessionScopeKind::GlobalOwner
        || actor.global_owner_id() != Some(plan.owner_subject_id())
        || actor.subject_id() != plan.owner_subject_id()
        || actor.session_id() != plan.bootstrap_session_id()
        || actor.audience() != plan.audience()
        || staged.status != super::model::ProjectStatus::Staged
        || staged.version != plan.expected_version()
        || staged.candidate_owner_subject_id != plan.owner_subject_id()
        || staged.bootstrap_session_id != plan.bootstrap_session_id()
        || staged.nomination_id != plan.nomination_id()
        || now.timestamp() >= staged.nomination_expires_at
        || staged.owner_subject_id.is_some()
        || state.projects.contains_key(plan.project_id())
        || state.memberships.contains_key(plan.membership_id())
    {
        return Err(GrantError::Denied);
    }
    let mut candidate = state.clone();
    let project = Project {
        id: plan.project_id().into(),
        owner_subject_id: plan.owner_subject_id().into(),
        ownership_epoch: plan.ownership_epoch(),
        version: plan
            .expected_version()
            .checked_add(1)
            .ok_or(GrantError::Conflict)?,
        status: ProjectStatus::Active,
    };
    let member = Membership {
        id: plan.membership_id().into(),
        subject_id: plan.owner_subject_id().into(),
        project_id: plan.project_id().into(),
        role: Role::Owner,
        epoch: 1,
        version: 1,
        status: Status::Active,
    };
    // Explicit finite FUNCTIONAL_TEST root capabilities, not a role=>all shortcut.
    let root = CapabilityGrant {
        id: fresh_id("owner-root")?,
        subject_id: member.subject_id.clone(),
        scope: Scope::Project {
            project_id: project.id.clone(),
        },
        actions: [
            Action::BindingManage,
            Action::ProjectRead,
            Action::TeamRead,
            Action::CapabilityDelegate,
            Action::FormPublish,
            Action::AccessManage,
            Action::ModerationRestrict,
            Action::TicketSelf,
            Action::TicketRead,
            Action::TicketAssign,
            Action::TicketReview,
            Action::TicketReply,
            Action::TicketEscalate,
            Action::TicketResolve,
            Action::TicketClose,
            Action::TicketReopen,
            Action::AppealReview,
            Action::SupportAvailability,
            Action::DataExport,
            Action::SubmissionPrivacy,
        ]
        .into_iter()
        .collect(),
        delegable: true,
        issuer_subject_id: member.subject_id.clone(),
        parent_grant_id: None,
        issuer_epoch: member.epoch,
        subject_epoch: member.epoch,
        ownership_epoch: project.ownership_epoch,
        version: 1,
        status: Status::Active,
        expires_at: None,
    };
    candidate.projects.insert(project.id.clone(), project);
    candidate
        .memberships
        .insert(member.id.clone(), member.clone());
    if candidate
        .grants
        .insert(root.id.clone(), root.clone())
        .is_some()
    {
        return Err(GrantError::Conflict);
    }
    candidate.version = candidate
        .version
        .checked_add(1)
        .ok_or(GrantError::Conflict)?;
    candidate.validate().map_err(|_| GrantError::InvalidInput)?;
    policy::current_grant(&candidate, &root, now.timestamp()).map_err(|_| GrantError::Denied)?;
    let result = AcceptedAuthority {
        membership_id: member.id,
        membership_epoch: member.epoch,
        membership_version: member.version,
        grant_id: root.id,
        state_version: candidate.version,
    };
    *state = candidate;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::model::{CapabilityGrant, Membership, Project, ProjectStatus};
    use std::collections::BTreeMap;
    // Unit-domain fixture only. S5's actual first-project scenario starts EMPTY.
    fn fixture() -> (AuthorityState, InvitationRecord) {
        let scope = Scope::Project {
            project_id: "p".into(),
        };
        let actions = [Action::CapabilityDelegate, Action::ModerationRestrict]
            .into_iter()
            .collect();
        let state = AuthorityState {
            version: 1,
            projects: [(
                "p".into(),
                Project {
                    id: "p".into(),
                    owner_subject_id: "owner".into(),
                    ownership_epoch: 1,
                    version: 1,
                    status: ProjectStatus::Active,
                },
            )]
            .into_iter()
            .collect(),
            resources: BTreeMap::new(),
            memberships: [(
                "owner-member".into(),
                Membership {
                    id: "owner-member".into(),
                    subject_id: "owner".into(),
                    project_id: "p".into(),
                    role: Role::Owner,
                    epoch: 1,
                    version: 1,
                    status: Status::Active,
                },
            )]
            .into_iter()
            .collect(),
            grants: [(
                "root".into(),
                CapabilityGrant {
                    id: "root".into(),
                    subject_id: "owner".into(),
                    scope: scope.clone(),
                    actions,
                    delegable: true,
                    issuer_subject_id: "owner".into(),
                    parent_grant_id: None,
                    issuer_epoch: 1,
                    subject_epoch: 1,
                    ownership_epoch: 1,
                    version: 1,
                    status: Status::Active,
                    expires_at: Some(400),
                },
            )]
            .into_iter()
            .collect(),
        };
        let invitation = InvitationRecord {
            id: "invite".into(),
            project_id: "p".into(),
            issuer_subject_id: "owner".into(),
            recipient_subject_id: "recipient".into(),
            audience: "aud".into(),
            role: Role::Moderator,
            scope,
            actions: [Action::ModerationRestrict].into_iter().collect(),
            delegable: false,
            parent_grant_id: "root".into(),
            issuer_epoch: 1,
            ownership_epoch: 1,
            version: 1,
            expires_at: 300,
            status: InvitationStatus::Invited,
            enrollment_admission_id: None,
            accepted_at: None,
            membership_id: None,
        };
        (state, invitation)
    }
    fn now() -> DateTime<Utc> {
        DateTime::from_timestamp(100, 0).unwrap()
    }
    #[test]
    fn invitation_parent_check_never_creates_recipient_membership() {
        let (mut state, invitation) = fixture();
        let before = state.clone();
        check_invitation_parent(&state, &invitation, now()).unwrap();
        assert_eq!(state, before);
        assert!(state.membership("p", "recipient").is_none());
        state.grants.get_mut("root").unwrap().status = Status::Revoked;
        assert_eq!(
            check_invitation_parent(&state, &invitation, now()),
            Err(GrantError::Denied)
        );
    }
    #[test]
    fn current_issuer_scope_expiry_and_subset_bound_invitation() {
        let (state, mut invitation) = fixture();
        invitation.issuer_epoch = 2;
        assert_eq!(
            check_invitation_parent(&state, &invitation, now()),
            Err(GrantError::Denied)
        );
        invitation.issuer_epoch = 1;
        invitation.scope = Scope::Project {
            project_id: "other".into(),
        };
        assert_eq!(
            check_invitation_parent(&state, &invitation, now()),
            Err(GrantError::Denied)
        );
        invitation.scope = Scope::Project {
            project_id: "p".into(),
        };
        invitation.actions.insert(Action::AccessManage);
        assert_eq!(
            check_invitation_parent(&state, &invitation, now()),
            Err(GrantError::Denied)
        );
        invitation.actions.remove(&Action::AccessManage);
        invitation.expires_at = 100;
        assert_eq!(
            check_invitation_parent(&state, &invitation, now()),
            Err(GrantError::Denied)
        );
    }
}

/// Bounded configured platform-owner registration. Project grants still come
/// ONLY from the existing project/authority lifecycle; this never inserts SQL
/// authority, assigns a tenant role, seeds fixtures or fabricates MFA evidence.
pub(crate) async fn bootstrap_configured_owner(
    uow: &mut IdentityUnitOfWork,
    current: &crate::identity::store::CurrentTelegramSession,
    configured_owner: &str,
    mac_key: &[u8],
) -> Result<crate::identity::session::PendingTelegramSession, GrantError> {
    let clock = uow.db_utc().await.map_err(|_| GrantError::Denied)?;
    let permit = super::project::configured_owner_permit(uow, current, &clock, configured_owner)
        .map_err(|_| GrantError::Denied)?;
    let plan =
        crate::identity::session::plan_telegram_owner_promotion(uow, current, &clock, mac_key)
            .map_err(|_| GrantError::Denied)?;
    uow.stage_telegram_owner(&permit, current, plan)
        .await
        .map_err(|_| GrantError::Denied)
}

/// Native FIRST_OWNER boundary shared with live management orchestration.
/// The bound nomination must come from the current trusted deployment producer;
/// IDs, role strings and membership rows cannot substitute for that proof.
pub(crate) fn activate_first_owner_and_admit(
    locked: &mut crate::mfa::store::LockedMfa,
    owner: &VerifiedActor,
    reviewer: &VerifiedActor,
    owner_bound: &crate::identity::audience::BoundBootstrapSubject,
    locked_session: &crate::identity::store::LockedSessionRows,
    uow: &mut IdentityUnitOfWork,
    project_id: &str,
    enrollment_id: &str,
    proof_id: &str,
    approval_id: &str,
    receipt_id: &str,
    clock: &crate::identity::store::DbUtc,
) -> crate::mfa::shared::MfaResult<super::shared::ProjectSessionAdmission> {
    use crate::mfa::shared::MfaError;
    if !locked.matches_uow(uow)
        || !reviewer.matches_uow(uow)
        || reviewer.ensure_current(clock.value()).is_err()
        || owner_bound.ensure_current(clock.value()).is_err()
        || reviewer.subject_id() == owner.subject_id()
        || reviewer.subject_id() != owner_bound.reviewer_identity_ref()
        || reviewer.audience() != owner.audience()
        || reviewer.purpose() != crate::identity::session::SessionPurpose::Standard
    {
        return Err(MfaError::Denied);
    }
    let approval = locked
        .state
        .step_up
        .approvals
        .get(approval_id)
        .ok_or(MfaError::Denied)?;
    let by = approval.approved_by.as_ref().ok_or(MfaError::Denied)?;
    let epochs = reviewer.epochs();
    if approval.approver_subject_id.as_deref() != Some(reviewer.subject_id())
        || by.subject_id != reviewer.subject_id()
        || by.session_id != reviewer.session_id()
        || by.audience != reviewer.audience()
        || by.epochs.identity != epochs.identity
        || by.epochs.session != epochs.session
        || by.epochs.binding != epochs.binding
    {
        return Err(MfaError::Denied);
    }
    let before = locked.state.clone();
    let result = (|| {
        let plan = super::project::plan_activation(
            &locked.state.project_team,
            uow,
            locked_session,
            owner,
            owner_bound,
            &locked.state.factors,
            &mut locked.state.step_up,
            project_id,
            enrollment_id,
            Some(proof_id),
            Some(approval_id),
            receipt_id,
            clock,
        )
        .map_err(|_| MfaError::Denied)?;
        activate_first_owner(
            &mut locked.state.authority,
            &locked.state.project_team,
            owner,
            uow,
            &plan,
            clock.value(),
        )
        .map_err(|_| MfaError::Denied)?;
        super::project::apply_activation(&mut locked.state.project_team, uow, &plan, clock)
            .map_err(|_| MfaError::Denied)?;
        super::shared::ProjectSessionAdmission::from_candidate(
            locked,
            owner,
            uow,
            project_id,
            proof_id,
            approval_id,
            receipt_id,
            clock.value(),
        )
    })();
    if result.is_err() {
        locked.state = before;
    }
    result
}

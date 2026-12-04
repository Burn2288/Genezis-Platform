//! DEV13 S2: addressed invitation/team workflow in the existing locked UOW.
//! S1 owns the durable aggregate/model; S3 owns actual membership/grant bridge.
//! S4 must bind plan.intent_payload() to real DEV11 proof/independent approval,
//! consume them and persist team/authority/session/audit/receipt in ONE UOW.
//! No request confirmation boolean or invitation possession grants membership.
//! Early seam: IssueInvitation below uses actual DEV12 Scope/Role/Action types;
//! invitation expiry bounds acceptance AND the resulting delegated grant.
//! A zero-factor addressed recipient can obtain enrollment admission only; the
//! current invitation remains PENDING until guarded acceptance creates membership.
//! Integration seam needed from S1: durable invitations in the shared aggregate
//! with addressed recipient/issuer, role, scope/actions/delegable, parent ID +
//! version, invitation expiry, grant expiry, version/status, issuer epoch and
//! ownership epoch. Memberships live in accepted AuthorityState, not a second map.
//! S3: issue/accept must validate current parent lineage even while recipient is
//! NOT a member; do not persist a placeholder membership to pass DEV12 policy.
//! Acceptance requires current delegator authority without manufacturing a
//! VerifiedActor from an issuer ID. Bridge supplies that accepted-policy path.
use crate::authority::model::{Action, Role, Scope};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct IssueInvitation {
    pub(crate) recipient_subject_id: String,
    pub(crate) project_id: String,
    pub(crate) role: Role,
    pub(crate) scope: Scope,
    pub(crate) actions: BTreeSet<Action>,
    pub(crate) delegable: bool,
    pub(crate) parent_grant_id: String,
    pub(crate) expected_parent_version: u64,
    pub(crate) expires_at: i64,
    pub(crate) recipient_audience: String,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum TeamMutation {
    Invite {
        invitation: IssueInvitation,
    },
    Accept {
        invitation_id: String,
        expected_version: u64,
    },
    RevokeInvitation {
        invitation_id: String,
        expected_version: u64,
    },
    Exclude {
        membership_id: String,
        expected_version: u64,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TeamError {
    Denied,
    Conflict,
    InvalidInput,
    EntropyUnavailable,
}
impl std::fmt::Display for TeamError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "TEAM:{self:?}")
    }
}
impl std::error::Error for TeamError {}
type Result<T> = std::result::Result<T, TeamError>;
fn valid_id(id: &str) -> Result<()> {
    crate::authority::model::validate_id(id).map_err(|_| TeamError::InvalidInput)
}
impl IssueInvitation {
    fn validate(&self, now: i64) -> Result<()> {
        valid_id(&self.recipient_subject_id)?;
        valid_id(&self.project_id)?;
        valid_id(&self.parent_grant_id)?;
        self.scope.validate().map_err(|_| TeamError::InvalidInput)?;
        if !matches!(self.role, Role::Admin | Role::Moderator)
            || self.scope.project_id() != self.project_id
            || self.expected_parent_version == 0
            || self.actions.is_empty()
            || self.expires_at <= now
            || valid_id(&self.recipient_audience).is_err()
        {
            return Err(TeamError::InvalidInput);
        }
        Ok(())
    }
}

/// Private same-UOW metadata. It grants no proof/approval and cannot be supplied
/// by a client or reused against another aggregate revision/session/transaction.
pub(crate) struct TeamPlan {
    request: TeamMutation,
    actor_subject: String,
    actor_session: String,
    state_version: u64,
    authority_version: u64,
    scope: Scope,
    target_id: String,
    target_version: u64,
    binding: crate::identity::store::UowBinding,
}
impl TeamPlan {
    pub(crate) fn scope(&self) -> &Scope {
        &self.scope
    }
    pub(crate) fn target_id(&self) -> &str {
        &self.target_id
    }
    pub(crate) fn target_version(&self) -> u64 {
        self.target_version
    }
    pub(crate) fn action(&self) -> &'static str {
        match self.request {
            TeamMutation::Invite { .. } => "capability.delegate",
            TeamMutation::Accept { .. } => "invitation.accept",
            TeamMutation::RevokeInvitation { .. } | TeamMutation::Exclude { .. } => {
                "capability.delegate"
            }
        }
    }
    pub(crate) fn intent_payload(&self) -> Result<Vec<u8>> {
        serde_json::to_vec(&(self.state_version, self.authority_version, &self.request))
            .map_err(|_| TeamError::InvalidInput)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct TeamChange {
    pub(crate) state_version: u64,
    pub(crate) invitation_id: Option<String>,
    pub(crate) invitation_version: Option<u64>,
    pub(crate) membership_id: Option<String>,
    pub(crate) membership_version: Option<u64>,
    pub(crate) grant_id: Option<String>,
}

// Concrete S3 seam request from actual S1 model93031479 (not a local policy):
// check_invitation(authority,&VerifiedActor,&IdentityUnitOfWork,
//                  &InvitationRecord,DateTime<Utc>) -> Result<(),GrantError>
//   authenticates issuer and validates requested bounds/parent before issue;
// check_invitation_parent(authority,&InvitationRecord,DateTime<Utc>)
//                  -> Result<(),GrantError>
//   current captured issuer/ownership epochs + SAME DEV12 parent chain/subset;
// accept_invitation(&mut AuthorityState,&VerifiedActor,&IdentityUnitOfWork,
//                  &InvitationRecord,DateTime<Utc>) -> Result<GrantChange,GrantError>
//   authenticates addressed recipient, creates actual membership + grant in a
//   cloned working copy; parent is invitation issuer, never recipient self grant.
// Invitation expires_at bounds BOTH acceptance and resulting grant expiry in
// this small workflow. No separate unpersisted grant expiry will be accepted.

use super::{
    authority_bridge,
    model::{
        InvitationRecord, InvitationStatus, MemberRecord, MemberStatus, ProjectStatus,
        ProjectTeamState,
    },
};
use crate::{
    authority::model::{AuthorityState, Status},
    identity::store::IdentityUnitOfWork,
    mfa::shared::VerifiedActor,
};
use chrono::{DateTime, Utc};

fn bridge_error(error: crate::authority::grants::GrantError) -> TeamError {
    use crate::authority::grants::GrantError;
    match error {
        GrantError::Denied => TeamError::Denied,
        GrantError::Conflict => TeamError::Conflict,
        GrantError::InvalidInput => TeamError::InvalidInput,
        GrantError::EntropyUnavailable => TeamError::EntropyUnavailable,
    }
}
fn current_actor(
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    now: DateTime<Utc>,
) -> Result<()> {
    if !actor.matches_uow(uow) {
        return Err(TeamError::Denied);
    }
    actor.ensure_current(now).map_err(|_| TeamError::Denied)
}
fn active_project<'a>(
    state: &'a ProjectTeamState,
    project: &str,
) -> Result<&'a super::model::ProjectRecord> {
    let project = state.projects.get(project).ok_or(TeamError::Denied)?;
    if project.status != ProjectStatus::Active {
        return Err(TeamError::Denied);
    }
    Ok(project)
}
fn pending<'a>(
    state: &'a ProjectTeamState,
    id: &str,
    version: u64,
    now: i64,
) -> Result<&'a InvitationRecord> {
    let invitation = state.invitations.get(id).ok_or(TeamError::Denied)?;
    if version == 0 || invitation.version != version {
        return Err(TeamError::Conflict);
    }
    if invitation.status != InvitationStatus::Invited || now >= invitation.expires_at {
        return Err(TeamError::Denied);
    }
    active_project(state, &invitation.project_id)?;
    Ok(invitation)
}
fn addressed(invitation: &InvitationRecord, actor: &VerifiedActor) -> Result<()> {
    if invitation.recipient_subject_id != actor.subject_id()
        || invitation.audience != actor.audience()
        || actor
            .tenant_id()
            .is_some_and(|project| project != invitation.project_id)
    {
        return Err(TeamError::Denied);
    }
    Ok(())
}
/// Admission SELECTOR only: S4 must invoke actual DEV11 invited-first-factor
/// permit/review/enrollment. No role, membership or authority is returned here.
pub(crate) fn invitation_for_enrollment<'a>(
    state: &'a ProjectTeamState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    invitation_id: &str,
    expected_version: u64,
    now: DateTime<Utc>,
) -> Result<&'a InvitationRecord> {
    current_actor(actor, uow, now)?;
    let invitation = pending(state, invitation_id, expected_version, now.timestamp())?;
    addressed(invitation, actor)?;
    authority_bridge::check_invitation_parent(authority, invitation, now).map_err(bridge_error)?;
    Ok(invitation)
}
fn draft_invitation(
    state: &ProjectTeamState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    request: &IssueInvitation,
    now: DateTime<Utc>,
) -> Result<InvitationRecord> {
    request.validate(now.timestamp())?;
    let project = active_project(state, &request.project_id)?;
    if request.recipient_subject_id == actor.subject_id()
        || state
            .member(&request.project_id, &request.recipient_subject_id)
            .is_some()
        || authority
            .membership(&request.project_id, &request.recipient_subject_id)
            .is_some_and(|member| member.status == Status::Active)
    {
        return Err(TeamError::Denied);
    }
    let issuer = authority
        .membership(&request.project_id, actor.subject_id())
        .ok_or(TeamError::Denied)?;
    let parent = authority
        .grants
        .get(&request.parent_grant_id)
        .ok_or(TeamError::Denied)?;
    if parent.version != request.expected_parent_version {
        return Err(TeamError::Conflict);
    }
    Ok(InvitationRecord {
        id: "dev13.pending.invitation".into(),
        project_id: request.project_id.clone(),
        issuer_subject_id: actor.subject_id().into(),
        recipient_subject_id: request.recipient_subject_id.clone(),
        audience: request.recipient_audience.clone(),
        role: request.role,
        scope: request.scope.clone(),
        actions: request.actions.clone(),
        delegable: request.delegable,
        parent_grant_id: request.parent_grant_id.clone(),
        issuer_epoch: issuer.epoch,
        ownership_epoch: project.ownership_epoch,
        version: 1,
        expires_at: request.expires_at,
        status: InvitationStatus::Invited,
        enrollment_admission_id: None,
        accepted_at: None,
        membership_id: None,
    })
}
fn check_request(
    state: &ProjectTeamState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    request: &TeamMutation,
    now: DateTime<Utc>,
) -> Result<(Scope, String, u64)> {
    current_actor(actor, uow, now)?;
    match request {
        TeamMutation::Invite {
            invitation: request,
        } => {
            let invitation = draft_invitation(state, authority, actor, request, now)?;
            authority_bridge::check_invitation(authority, actor, uow, &invitation, now)
                .map_err(bridge_error)?;
            Ok((
                request.scope.clone(),
                request.parent_grant_id.clone(),
                request.expected_parent_version,
            ))
        }
        TeamMutation::Accept {
            invitation_id,
            expected_version,
        } => {
            let invitation = invitation_for_enrollment(
                state,
                authority,
                actor,
                uow,
                invitation_id,
                *expected_version,
                now,
            )?;
            if state
                .member(&invitation.project_id, actor.subject_id())
                .is_some()
                || authority
                    .membership(&invitation.project_id, actor.subject_id())
                    .is_some_and(|member| member.status == Status::Active)
            {
                return Err(TeamError::Denied);
            }
            Ok((
                invitation.scope.clone(),
                invitation.id.clone(),
                invitation.version,
            ))
        }
        TeamMutation::RevokeInvitation {
            invitation_id,
            expected_version,
        } => {
            let invitation = pending(state, invitation_id, *expected_version, now.timestamp())?;
            authority_bridge::authorize_action(
                authority,
                actor,
                uow,
                Action::CapabilityDelegate,
                &invitation.scope,
                now,
            )
            .map_err(|_| TeamError::Denied)?;
            Ok((
                invitation.scope.clone(),
                invitation.id.clone(),
                invitation.version,
            ))
        }
        TeamMutation::Exclude {
            membership_id,
            expected_version,
        } => {
            let member = state.members.get(membership_id).ok_or(TeamError::Denied)?;
            active_project(state, &member.project_id)?;
            if member.status != MemberStatus::Active || member.role == Role::Owner {
                return Err(TeamError::Denied);
            }
            if *expected_version == 0 || member.version != *expected_version {
                return Err(TeamError::Conflict);
            }
            let removal = authority_bridge::plan_member_removal(
                authority,
                actor,
                uow,
                &member.project_id,
                &member.subject_id,
                *expected_version,
                now,
            )
            .map_err(bridge_error)?;
            Ok((removal.scope(), membership_id.clone(), *expected_version))
        }
    }
}
pub(crate) fn plan_mutation(
    state: &ProjectTeamState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    request: TeamMutation,
    now: DateTime<Utc>,
) -> Result<TeamPlan> {
    let (scope, target_id, target_version) =
        check_request(state, authority, actor, uow, &request, now)?;
    Ok(TeamPlan {
        request,
        actor_subject: actor.subject_id().into(),
        actor_session: actor.session_id().into(),
        state_version: state.version,
        authority_version: authority.version,
        scope,
        target_id,
        target_version,
        binding: uow.binding(),
    })
}
fn next(version: u64) -> Result<u64> {
    version.checked_add(1).ok_or(TeamError::Conflict)
}
fn fresh_invitation_id() -> Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes).map_err(|_| TeamError::EntropyUnavailable)?;
    Ok(format!(
        "dev13.invite.{}",
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ))
}
/// Working-copy transition only. S4 consumes exact proof/independent approval
/// BEFORE this call and durably commits both aggregates/session/audit/receipt.
/// Both candidates are assigned together only after every transition succeeds.
pub(crate) fn apply_plan(
    state: &mut ProjectTeamState,
    authority: &mut AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    plan: TeamPlan,
    now: DateTime<Utc>,
) -> Result<TeamChange> {
    if !uow.matches_binding(&plan.binding)
        || plan.actor_subject != actor.subject_id()
        || plan.actor_session != actor.session_id()
        || plan.state_version != state.version
        || plan.authority_version != authority.version
    {
        return Err(TeamError::Conflict);
    }
    let checked = check_request(state, authority, actor, uow, &plan.request, now)?;
    if checked != (plan.scope, plan.target_id, plan.target_version) {
        return Err(TeamError::Conflict);
    }
    let mut team = state.clone();
    let mut auth = authority.clone();
    let mut result = TeamChange {
        state_version: next(team.version)?,
        invitation_id: None,
        invitation_version: None,
        membership_id: None,
        membership_version: None,
        grant_id: None,
    };
    match plan.request {
        TeamMutation::Invite {
            invitation: request,
        } => {
            let mut invitation = draft_invitation(&team, &auth, actor, &request, now)?;
            invitation.id = fresh_invitation_id()?;
            if team.invitations.contains_key(&invitation.id) {
                return Err(TeamError::Conflict);
            }
            result.invitation_id = Some(invitation.id.clone());
            result.invitation_version = Some(invitation.version);
            team.invitations.insert(invitation.id.clone(), invitation);
        }
        TeamMutation::Accept { invitation_id, .. } => {
            let invitation = team
                .invitations
                .get(&invitation_id)
                .ok_or(TeamError::Conflict)?
                .clone();
            let grant =
                authority_bridge::accept_invitation(&mut auth, actor, uow, &invitation, now)
                    .map_err(bridge_error)?;
            let membership = auth
                .membership(&invitation.project_id, actor.subject_id())
                .ok_or(TeamError::Conflict)?;
            team.members.insert(
                membership.id.clone(),
                MemberRecord {
                    id: membership.id.clone(),
                    project_id: membership.project_id.clone(),
                    subject_id: membership.subject_id.clone(),
                    role: membership.role,
                    epoch: membership.epoch,
                    version: membership.version,
                    status: MemberStatus::Active,
                    source_invitation_id: Some(invitation_id.clone()),
                    joined_at: now.timestamp(),
                },
            );
            let row = team
                .invitations
                .get_mut(&invitation_id)
                .ok_or(TeamError::Conflict)?;
            row.version = next(row.version)?;
            row.status = InvitationStatus::Accepted;
            row.accepted_at = Some(now.timestamp());
            row.membership_id = Some(membership.id.clone());
            result.invitation_id = Some(row.id.clone());
            result.invitation_version = Some(row.version);
            result.membership_id = Some(membership.id.clone());
            result.membership_version = Some(membership.version);
            result.grant_id = Some(grant.grant_id);
        }
        TeamMutation::RevokeInvitation { invitation_id, .. } => {
            let row = team
                .invitations
                .get_mut(&invitation_id)
                .ok_or(TeamError::Conflict)?;
            row.version = next(row.version)?;
            row.status = InvitationStatus::Revoked;
            result.invitation_id = Some(row.id.clone());
            result.invitation_version = Some(row.version);
        }
        TeamMutation::Exclude {
            membership_id,
            expected_version,
        } => {
            let member = team
                .members
                .get(&membership_id)
                .ok_or(TeamError::Conflict)?
                .clone();
            let removal = authority_bridge::plan_member_removal(
                &auth,
                actor,
                uow,
                &member.project_id,
                &member.subject_id,
                expected_version,
                now,
            )
            .map_err(bridge_error)?;
            let removed =
                authority_bridge::apply_member_removal(&mut auth, actor, uow, removal, now)
                    .map_err(bridge_error)?;
            let row = team
                .members
                .get_mut(&membership_id)
                .ok_or(TeamError::Conflict)?;
            row.status = MemberStatus::Removed;
            row.version = removed.membership_version;
            row.epoch = removed.membership_epoch;
            result.membership_id = Some(row.id.clone());
            result.membership_version = Some(row.version);
            for invitation in team.invitations.values_mut() {
                if invitation.project_id == member.project_id
                    && invitation.status == InvitationStatus::Invited
                    && (invitation.recipient_subject_id == member.subject_id
                        || invitation.issuer_subject_id == member.subject_id)
                {
                    invitation.version = next(invitation.version)?;
                    invitation.status = InvitationStatus::Revoked;
                }
            }
        }
    }
    team.version = result.state_version;
    auth.validate().map_err(|_| TeamError::InvalidInput)?;
    *state = team;
    *authority = auth;
    Ok(result)
}
/// Current saved rows only, with the same DEV12 team.read policy as other actions.
pub(crate) fn list_team(
    state: &ProjectTeamState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    project_id: &str,
    now: DateTime<Utc>,
) -> Result<Vec<MemberRecord>> {
    active_project(state, project_id)?;
    authority_bridge::authorize_action(
        authority,
        actor,
        uow,
        Action::TeamRead,
        &Scope::Project {
            project_id: project_id.into(),
        },
        now,
    )
    .map_err(|_| TeamError::Denied)?;
    Ok(state
        .members
        .values()
        .filter(|member| member.project_id == project_id && member.status == MemberStatus::Active)
        .cloned()
        .collect())
}

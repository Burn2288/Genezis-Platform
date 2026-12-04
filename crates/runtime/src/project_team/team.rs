//! DEV13 S2: addressed invitation/team workflow in the existing locked UOW.
//! S1 owns the durable aggregate/model; S3 owns actual membership/grant bridge.
//! S4 must bind plan.intent_payload() to real DEV11 proof/independent approval,
//! consume them and persist team/authority/session/audit/receipt in ONE UOW.
//! No request confirmation boolean or invitation possession grants membership.
//! Early seam: IssueInvitation below uses actual DEV12 Scope/Role/Action types;
//! invitation expiry bounds acceptance; grant_expires_at bounds delegated rights.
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
    pub(crate) grant_expires_at: Option<i64>,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum TeamMutation {
    Invite { invitation: IssueInvitation },
    Accept { invitation_id: String, expected_version: u64 },
    RevokeInvitation { invitation_id: String, expected_version: u64 },
    Exclude { membership_id: String, expected_version: u64 },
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
    crate::authority::model::validate_id(id)
        .map_err(|_| TeamError::InvalidInput)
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
            || self.grant_expires_at.is_some_and(|end| end <= now)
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
    pub(crate) fn scope(&self) -> &Scope { &self.scope }
    pub(crate) fn target_id(&self) -> &str { &self.target_id }
    pub(crate) fn target_version(&self) -> u64 { self.target_version }
    pub(crate) fn action(&self) -> &'static str {
        match self.request {
            TeamMutation::Invite { .. } => "capability.delegate",
            TeamMutation::Accept { .. } => "invitation.accept",
            TeamMutation::RevokeInvitation { .. } | TeamMutation::Exclude { .. } => "capability.delegate",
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

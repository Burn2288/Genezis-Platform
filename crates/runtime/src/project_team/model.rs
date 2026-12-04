//! DEV13 shared persistent DATA, never an authenticated actor or allow decision.
//! S4 loads this empty-by-default aggregate in the existing UOW. S2 owns team
//! transitions; S3 reuses DEV12 grants/policy. No prepared ready project/team.
use crate::authority::model::{Action, Role, Scope};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProjectStatus {
    Staged,
    Active,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectRecord {
    pub id: String,
    pub name: String,
    pub version: u64,
    pub status: ProjectStatus,
    pub candidate_owner_subject_id: String,
    pub bootstrap_session_id: String,
    /// Original owner's factor/bootstrap audience; not a role or team privilege.
    pub audience: String,
    pub nomination_id: String,
    pub nomination_expires_at: i64,
    pub owner_subject_id: Option<String>,
    pub ownership_epoch: u64,
    pub created_at: i64,
    pub activated_at: Option<i64>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FirstOwnerStatus {
    Verified,
    Consumed,
}
/// Derived from actual DEV11 verified enrollment; not a body 'factor=true'.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FirstOwnerAdmission {
    pub project_id: String,
    pub subject_id: String,
    pub session_id: String,
    pub audience: String,
    pub nomination_id: String,
    pub admission_id: String,
    pub enrollment_id: String,
    pub factor_id: String,
    pub reviewer_id: String,
    pub expires_at: i64,
    pub status: FirstOwnerStatus,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum InvitationStatus {
    Invited,
    Accepted,
    Revoked,
    Expired,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InvitationRecord {
    pub id: String,
    pub project_id: String,
    pub issuer_subject_id: String,
    pub recipient_subject_id: String,
    /// Recipient's current authentication/factor audience, frozen at issue.
    pub audience: String,
    pub role: Role,
    pub scope: Scope,
    pub actions: BTreeSet<Action>,
    pub delegable: bool,
    pub parent_grant_id: String,
    pub issuer_epoch: u64,
    pub ownership_epoch: u64,
    pub version: u64,
    pub expires_at: i64,
    pub status: InvitationStatus,
    pub enrollment_admission_id: Option<String>,
    pub accepted_at: Option<i64>,
    pub membership_id: Option<String>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MemberStatus {
    Active,
    Removed,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MemberRecord {
    pub id: String,
    pub project_id: String,
    pub subject_id: String,
    pub role: Role,
    pub epoch: u64,
    pub version: u64,
    pub status: MemberStatus,
    pub source_invitation_id: Option<String>,
    pub joined_at: i64,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActivationRecord {
    pub project_id: String,
    pub owner_subject_id: String,
    pub bootstrap_session_id: String,
    pub proof_id: String,
    pub approval_id: String,
    pub mutation_receipt_id: String,
    pub activated_at: i64,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProjectTeamState {
    pub version: u64,
    pub projects: BTreeMap<String, ProjectRecord>,
    /// Key is project ID. Registration alone does NOT activate this record.
    pub first_owner_admissions: BTreeMap<String, FirstOwnerAdmission>,
    pub invitations: BTreeMap<String, InvitationRecord>,
    pub members: BTreeMap<String, MemberRecord>,
    pub activations: BTreeMap<String, ActivationRecord>,
}
impl Default for ProjectTeamState {
    fn default() -> Self {
        Self {
            version: 1,
            projects: BTreeMap::new(),
            first_owner_admissions: BTreeMap::new(),
            invitations: BTreeMap::new(),
            members: BTreeMap::new(),
            activations: BTreeMap::new(),
        }
    }
}
impl ProjectTeamState {
    pub fn member(&self, project_id: &str, subject_id: &str) -> Option<&MemberRecord> {
        self.members.values().find(|m| {
            m.project_id == project_id
                && m.subject_id == subject_id
                && m.status == MemberStatus::Active
        })
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectTeamError {
    Denied,
    NotFound,
    Conflict,
    Expired,
    InvalidInput,
    EntropyUnavailable,
}
pub type ProjectTeamResult<T> = Result<T, ProjectTeamError>;

// S1/S4 seam: create_staged takes actual restricted VerifiedActor + actual final
// BoundBootstrapSubject, using its CSPRNG prospective project ID/nomination. First
// owner activation checks actual FactorState and consumes actual StepUpState in
// the same candidate UOW. S4 must persist a real Session promotion/successor and
// S3 authority changes with the returned plan, not relabel an in-memory actor.
// Concrete existing blocker: mfa::step_up::ActorBinding::from_actor currently
// rejects BootstrapRestricted, including matches_actor. S4 owns the narrow
// FIRST_OWNER-aware MFA extension; do not make a blanket actor/proof bypass.

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_state_has_no_preseeded_project_owner_or_team() {
        let state = ProjectTeamState::default();
        assert!(
            state.projects.is_empty()
                && state.members.is_empty()
                && state.invitations.is_empty()
                && state.activations.is_empty()
                && state.first_owner_admissions.is_empty()
        );
        assert_eq!(
            serde_json::from_str::<ProjectTeamState>("{}").unwrap(),
            state
        );
    }
    #[test]
    fn addressed_invitation_roundtrip_preserves_scope_version_and_recipient() {
        let mut state = ProjectTeamState::default();
        let invitation = InvitationRecord {
            id: "invite".into(),
            project_id: "new-project".into(),
            issuer_subject_id: "owner".into(),
            recipient_subject_id: "recipient".into(),
            audience: "recipient-audience".into(),
            role: Role::Moderator,
            scope: Scope::Resource {
                project_id: "new-project".into(),
                resource_id: "resource".into(),
            },
            actions: [Action::ModerationRestrict].into_iter().collect(),
            delegable: false,
            parent_grant_id: "parent".into(),
            issuer_epoch: 2,
            ownership_epoch: 1,
            version: 3,
            expires_at: 500,
            status: InvitationStatus::Invited,
            enrollment_admission_id: None,
            accepted_at: None,
            membership_id: None,
        };
        state.invitations.insert(invitation.id.clone(), invitation);
        let recovered: ProjectTeamState =
            serde_json::from_str(&serde_json::to_string(&state).unwrap()).unwrap();
        assert_eq!(recovered, state);
        assert!(recovered.members.is_empty());
    }
}

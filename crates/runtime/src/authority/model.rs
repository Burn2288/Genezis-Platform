//! DEV12 FUNCTIONAL_TEST persistent DATA API, not an authority/proof constructor.
//!
//! S2 mutates a transaction-local AuthorityState; S3 is the sole current policy
//! decision. S4 loads current state and genuine DEV10 actor in the existing UOW,
//! and commits grants/MFA consume/audit/receipt together. Never use an HTTP state,
//! subject ID or role label as a current decision. No project/team creation here.
//!
//! D2 §12: capabilities are individually scoped; child scope/actions/expiry are a
//! subset, and current parent revocation wins. CAPABILITY_MATRIX binds the closed
//! actions below to actual command capabilities/assurance. D2 gives NO blanket
//! Owner/Admin/Moderator role-to-all-rights shortcut (also A55 and §06 separately
//! authorized Admin). Therefore every role default is EMPTY. Prepared demo grants
//! must be explicit persisted data, including any synthetic owner root grant.
//!
//! Timestamps are authoritative UTC epoch seconds, counters positive u64 in this
//! private functional aggregate projection. This is not a full canonical entity
//! schema/production installer. STANDARD/HIGH: richer catalog, industrial limits,
//! concurrency/restore/provider hardening and exhaustive authorization testing.
use genezis_contracts::OpaqueId;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub type Version = u64;
pub type Epoch = u64;
pub type AuthorityTime = i64;
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Role {
    Owner,
    Admin,
    Moderator,
    Member,
}
impl Role {
    /// No implicit capability. Role changes cannot mint permission.
    pub const fn default_actions(self) -> &'static [Action] {
        &[]
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub enum Action {
    #[serde(rename = "ticket.self")]
    TicketSelf,
    #[serde(rename = "ticket.read")]
    TicketRead,
    #[serde(rename = "ticket.assign")]
    TicketAssign,
    #[serde(rename = "ticket.review")]
    TicketReview,
    #[serde(rename = "ticket.reply")]
    TicketReply,
    #[serde(rename = "ticket.escalate")]
    TicketEscalate,
    #[serde(rename = "ticket.resolve")]
    TicketResolve,
    #[serde(rename = "ticket.close")]
    TicketClose,
    #[serde(rename = "ticket.reopen")]
    TicketReopen,
    #[serde(rename = "appeal.review")]
    AppealReview,
    #[serde(rename = "support.availability")]
    SupportAvailability,
    #[serde(rename = "binding.manage")]
    BindingManage,
    #[serde(rename = "project.read")]
    ProjectRead,
    #[serde(rename = "team.read")]
    TeamRead,
    #[serde(rename = "capability.delegate")]
    CapabilityDelegate,
    #[serde(rename = "form.publish")]
    FormPublish,
    #[serde(rename = "access.manage")]
    AccessManage,
    #[serde(rename = "moderation.restrict")]
    ModerationRestrict,
    #[serde(rename = "data.export")]
    DataExport,
    #[serde(rename = "submission.self_or_privacy_agent")]
    SubmissionPrivacy,
    #[serde(rename = "diagnostics.read")]
    DiagnosticsRead,
}
impl Action {
    pub const ALL: [Self; 21] = [
        Self::TicketSelf,
        Self::TicketRead,
        Self::TicketAssign,
        Self::TicketReview,
        Self::TicketReply,
        Self::TicketEscalate,
        Self::TicketResolve,
        Self::TicketClose,
        Self::TicketReopen,
        Self::AppealReview,
        Self::SupportAvailability,
        Self::BindingManage,
        Self::ProjectRead,
        Self::TeamRead,
        Self::CapabilityDelegate,
        Self::FormPublish,
        Self::AccessManage,
        Self::ModerationRestrict,
        Self::DataExport,
        Self::SubmissionPrivacy,
        Self::DiagnosticsRead,
    ];
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TicketSelf => "ticket.self",
            Self::TicketRead => "ticket.read",
            Self::TicketAssign => "ticket.assign",
            Self::TicketReview => "ticket.review",
            Self::TicketReply => "ticket.reply",
            Self::TicketEscalate => "ticket.escalate",
            Self::TicketResolve => "ticket.resolve",
            Self::TicketClose => "ticket.close",
            Self::TicketReopen => "ticket.reopen",
            Self::AppealReview => "appeal.review",
            Self::SupportAvailability => "support.availability",
            Self::BindingManage => "binding.manage",
            Self::ProjectRead => "project.read",
            Self::TeamRead => "team.read",
            Self::CapabilityDelegate => "capability.delegate",
            Self::FormPublish => "form.publish",
            Self::AccessManage => "access.manage",
            Self::ModerationRestrict => "moderation.restrict",
            Self::DataExport => "data.export",
            Self::SubmissionPrivacy => "submission.self_or_privacy_agent",
            Self::DiagnosticsRead => "diagnostics.read",
        }
    }
    pub const fn requires_step_up(self) -> bool {
        matches!(
            self,
            Self::CapabilityDelegate | Self::FormPublish | Self::BindingManage
        )
    }
    /// Capability delegation is STEP_UP_AND_APPLICABLE_APPROVAL. The demo uses
    /// independent approval for grant/revoke; this is NOT a stored 'confirmed' flag.
    pub const fn requires_independent_approval(self) -> bool {
        matches!(self, Self::CapabilityDelegate | Self::BindingManage)
    }
}
/// Project is D2 TENANT scope; Resource narrows it, never a new authority realm.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE", deny_unknown_fields)]
pub enum Scope {
    Project {
        project_id: String,
    },
    Resource {
        project_id: String,
        resource_id: String,
    },
}
impl Scope {
    pub fn project_id(&self) -> &str {
        match self {
            Self::Project { project_id } | Self::Resource { project_id, .. } => project_id,
        }
    }
    pub fn resource_id(&self) -> Option<&str> {
        match self {
            Self::Resource { resource_id, .. } => Some(resource_id),
            _ => None,
        }
    }
    pub fn validate(&self) -> Result<(), ModelError> {
        validate_id(self.project_id())?;
        if let Some(id) = self.resource_id() {
            validate_id(id)?;
        }
        Ok(())
    }
    /// Structural set containment only, not a policy authorization decision.
    pub fn contains(&self, child: &Self) -> bool {
        self.project_id() == child.project_id()
            && match (self, child) {
                (Self::Project { .. }, _) => true,
                (Self::Resource { resource_id: a, .. }, Self::Resource { resource_id: b, .. }) => {
                    a == b
                }
                _ => false,
            }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Status {
    Active,
    Revoked,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProjectStatus {
    Staged,
    Active,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ResourceStatus {
    Staged,
    Active,
    Disabled,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub id: String,
    pub owner_subject_id: String,
    pub ownership_epoch: Epoch,
    pub version: Version,
    pub status: ProjectStatus,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resource {
    pub id: String,
    pub project_id: String,
    pub version: Version,
    pub status: ResourceStatus,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Membership {
    pub id: String,
    pub subject_id: String,
    pub project_id: String,
    pub role: Role,
    pub epoch: Epoch,
    pub version: Version,
    pub status: Status,
}
/// All fields are stored facts, not authenticated input or a permission receipt.
/// Parent is the exact current issuer grant providing delegated actions/scope.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapabilityGrant {
    pub id: String,
    pub subject_id: String,
    pub scope: Scope,
    pub actions: BTreeSet<Action>,
    pub delegable: bool,
    pub issuer_subject_id: String,
    pub parent_grant_id: Option<String>,
    pub issuer_epoch: Epoch,
    pub subject_epoch: Epoch,
    pub ownership_epoch: Epoch,
    pub version: Version,
    pub status: Status,
    pub expires_at: Option<AuthorityTime>,
}
impl CapabilityGrant {
    pub fn validate(&self) -> Result<(), ModelError> {
        validate_id(&self.id)?;
        validate_id(&self.subject_id)?;
        validate_id(&self.issuer_subject_id)?;
        self.scope.validate()?;
        if self.actions.is_empty() {
            return Err(ModelError::EmptyActions);
        }
        if [
            self.version,
            self.issuer_epoch,
            self.subject_epoch,
            self.ownership_epoch,
        ]
        .contains(&0)
        {
            return Err(ModelError::InvalidCounter);
        }
        if let Some(parent) = &self.parent_grant_id {
            validate_id(parent)?;
            if parent == &self.id {
                return Err(ModelError::InvalidReference);
            }
        }
        Ok(())
    }
}
/// serde(default) lets S4 add this to the existing isolated MFA aggregate.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AuthorityState {
    pub version: Version,
    pub projects: BTreeMap<String, Project>,
    pub resources: BTreeMap<String, Resource>,
    pub memberships: BTreeMap<String, Membership>,
    pub grants: BTreeMap<String, CapabilityGrant>,
}
impl Default for AuthorityState {
    fn default() -> Self {
        Self {
            version: 1,
            projects: BTreeMap::new(),
            resources: BTreeMap::new(),
            memberships: BTreeMap::new(),
            grants: BTreeMap::new(),
        }
    }
}
impl AuthorityState {
    /// Lookup data only. Call S3 on every action using current loaded state.
    pub fn membership(&self, project_id: &str, subject_id: &str) -> Option<&Membership> {
        let mut matches = self
            .memberships
            .values()
            .filter(|m| m.project_id == project_id && m.subject_id == subject_id);
        let value = matches.next()?;
        if matches.next().is_some() {
            None
        } else {
            Some(value)
        }
    }
    /// Basic storage-shape checks, not current rights/expiry/parent authorization.
    pub fn validate(&self) -> Result<(), ModelError> {
        if self.version == 0 {
            return Err(ModelError::InvalidCounter);
        }
        for (key, p) in &self.projects {
            validate_id(key)?;
            validate_id(&p.owner_subject_id)?;
            if key != &p.id {
                return Err(ModelError::InvalidReference);
            }
            if p.version == 0 || p.ownership_epoch == 0 {
                return Err(ModelError::InvalidCounter);
            }
        }
        for (key, r) in &self.resources {
            validate_id(key)?;
            if key != &r.id || !self.projects.contains_key(&r.project_id) {
                return Err(ModelError::InvalidReference);
            }
            if r.version == 0 {
                return Err(ModelError::InvalidCounter);
            }
        }
        let mut subjects = BTreeSet::new();
        for (key, m) in &self.memberships {
            validate_id(key)?;
            validate_id(&m.subject_id)?;
            if key != &m.id
                || !self.projects.contains_key(&m.project_id)
                || !subjects.insert((&m.project_id, &m.subject_id))
            {
                return Err(ModelError::InvalidReference);
            }
            if m.epoch == 0 || m.version == 0 {
                return Err(ModelError::InvalidCounter);
            }
            if m.role == Role::Owner
                && self.projects[&m.project_id].owner_subject_id != m.subject_id
            {
                return Err(ModelError::InvalidReference);
            }
        }
        for (key, g) in &self.grants {
            g.validate()?;
            if key != &g.id || !self.projects.contains_key(g.scope.project_id()) {
                return Err(ModelError::InvalidReference);
            }
            if let Some(resource) = g.scope.resource_id() {
                if self
                    .resources
                    .get(resource)
                    .is_none_or(|r| r.project_id != g.scope.project_id())
                {
                    return Err(ModelError::InvalidReference);
                }
            }
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ModelError {
    InvalidId,
    InvalidCounter,
    InvalidReference,
    EmptyActions,
}
pub fn validate_id(id: &str) -> Result<(), ModelError> {
    OpaqueId::try_from(id.to_owned())
        .map(|_| ())
        .map_err(|_| ModelError::InvalidId)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn project(id: &str) -> Scope {
        Scope::Project {
            project_id: id.into(),
        }
    }
    fn resource(project_id: &str, id: &str) -> Scope {
        Scope::Resource {
            project_id: project_id.into(),
            resource_id: id.into(),
        }
    }
    #[test]
    fn project_and_resource_containment_never_crosses_project() {
        assert!(project("a").contains(&resource("a", "one")));
        assert!(!project("a").contains(&project("b")));
        assert!(!project("a").contains(&resource("b", "one")));
        assert!(resource("a", "one").contains(&resource("a", "one")));
        assert!(!resource("a", "one").contains(&resource("a", "two")));
        assert!(!resource("a", "one").contains(&project("a")));
    }
    #[test]
    fn roles_have_no_implicit_rights_and_actions_are_closed() {
        for role in [Role::Owner, Role::Admin, Role::Moderator, Role::Member] {
            assert!(role.default_actions().is_empty());
        }
        assert!(Action::CapabilityDelegate.requires_step_up());
        assert!(Action::CapabilityDelegate.requires_independent_approval());
        assert!(Action::FormPublish.requires_step_up());
        assert!(!Action::ModerationRestrict.requires_step_up());
        assert_eq!(
            serde_json::from_str::<Action>("\"access.manage\"").unwrap(),
            Action::AccessManage
        );
        assert_eq!(
            serde_json::from_str::<Action>("\"diagnostics.read\"").unwrap(),
            Action::DiagnosticsRead
        );
        assert_eq!(Action::DiagnosticsRead.as_str(), "diagnostics.read");
        assert!(!Action::DiagnosticsRead.requires_step_up());
        assert!(!Action::DiagnosticsRead.requires_independent_approval());
        assert_eq!(Action::ALL.len(), 21);
        assert!(serde_json::from_str::<Action>("\"admin.all\"").is_err());
    }
    #[test]
    fn state_roundtrip_retains_parent_epochs_version_and_revocation() {
        let mut state = AuthorityState::default();
        state.projects.insert(
            "p".into(),
            Project {
                id: "p".into(),
                owner_subject_id: "owner".into(),
                ownership_epoch: 2,
                version: 1,
                status: ProjectStatus::Active,
            },
        );
        let grant = CapabilityGrant {
            id: "child".into(),
            subject_id: "admin".into(),
            scope: project("p"),
            actions: [Action::AccessManage].into_iter().collect(),
            delegable: false,
            issuer_subject_id: "owner".into(),
            parent_grant_id: Some("parent".into()),
            issuer_epoch: 3,
            subject_epoch: 4,
            ownership_epoch: 2,
            version: 5,
            status: Status::Revoked,
            expires_at: Some(1000),
        };
        state.grants.insert(grant.id.clone(), grant);
        state.validate().unwrap();
        let decoded: AuthorityState =
            serde_json::from_str(&serde_json::to_string(&state).unwrap()).unwrap();
        assert_eq!(decoded, state);
        // Missing parent remains stored historical data, never a current allow.
        assert_eq!(decoded.grants["child"].status, Status::Revoked);
        assert_eq!(
            serde_json::from_str::<AuthorityState>("{}").unwrap(),
            AuthorityState::default()
        );
    }
    #[test]
    fn malformed_shape_rejected_without_minting_authority() {
        let mut state = AuthorityState::default();
        state.version = 0;
        assert_eq!(state.validate(), Err(ModelError::InvalidCounter));
        let empty = CapabilityGrant {
            id: "g".into(),
            subject_id: "s".into(),
            scope: project("p"),
            actions: BTreeSet::new(),
            delegable: true,
            issuer_subject_id: "i".into(),
            parent_grant_id: None,
            issuer_epoch: 1,
            subject_epoch: 1,
            ownership_epoch: 1,
            version: 1,
            status: Status::Active,
            expires_at: None,
        };
        assert_eq!(empty.validate(), Err(ModelError::EmptyActions));
        assert!(validate_id(&"🙂".repeat(128)).is_ok());
        assert!(validate_id(&"🙂".repeat(129)).is_err());
    }
}

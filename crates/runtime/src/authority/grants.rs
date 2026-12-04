//! DEV12 S2 FUNCTIONAL_TEST: actual grant/change/revoke/delegation transitions.
//! S1 model f497bb76 + S3 policy18dc2e6b are consumed, never replaced by local
//! authority checks. Role/ID/request records are data, not issuer authority.
//! S4 uses plan_mutation -> real DEV11 exact proof/independent approval ->
//! apply_plan in the SAME existing locked UOW, then persists state/audit/receipt.
//! No SQL/raw COMMIT, caller confirmed flag or production authority here.
//! Matrix CR12 invite/revoke = capability.delegate + applicable stepup/approval;
//! D2 12_AUTH_PRIVACY:120 requires subset action/scope/expiry and parent revoke.
//! API: GrantProposal uses S1 Scope/BTreeSet<Action>, expiry UTC epoch seconds;
//! plan_mutation(state,actor,uow,GrantMutation,now) -> GrantPlan;
//! apply_plan(state_mut,actor,uow,plan,now) -> GrantChange. Plan has action(),
//! scope(),target_id(),target_version(),state_version(),intent_payload(). S4 MUST
//! use PLAN payload (includes current authority state version), not raw request
//! bytes alone, for DEV11 confirmation. Replan on each request/current locked state.
//! Issue proof targets the selected parent grant/version; change/revoke target
//! the affected current grant/version. Pure records/results are not a commit.
//! Early string-action/project-resource request draft is superseded by S1 types.
//! Reparenting/owner override/first-project creation are outside this small API.
use super::{
    model::{Action, AuthorityState, CapabilityGrant, Scope, Status},
    policy,
};
use crate::{
    identity::store::{IdentityUnitOfWork, UowBinding},
    mfa::shared::VerifiedActor,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct GrantProposal {
    pub(crate) subject_id: String,
    pub(crate) parent_grant_id: String,
    pub(crate) expected_parent_version: u64,
    pub(crate) scope: Scope,
    pub(crate) actions: BTreeSet<Action>,
    pub(crate) delegable: bool,
    pub(crate) expires_at: Option<i64>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum GrantMutation {
    Issue {
        proposal: GrantProposal,
    },
    Change {
        grant_id: String,
        expected_version: u64,
        proposal: GrantProposal,
    },
    Revoke {
        grant_id: String,
        expected_version: u64,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GrantError {
    Denied,
    Conflict,
    InvalidInput,
    EntropyUnavailable,
}
impl std::fmt::Display for GrantError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "AUTHORITY:{self:?}")
    }
}
impl std::error::Error for GrantError {}
type Result<T> = std::result::Result<T, GrantError>;
fn policy_error(error: policy::PolicyError) -> GrantError {
    match error {
        policy::PolicyError::Denied => GrantError::Denied,
        policy::PolicyError::Conflict => GrantError::Conflict,
    }
}
impl GrantProposal {
    fn validate_shape(&self, now: i64) -> Result<()> {
        valid_id(&self.subject_id)?;
        valid_id(&self.parent_grant_id)?;
        self.scope
            .validate()
            .map_err(|_| GrantError::InvalidInput)?;
        if self.expected_parent_version == 0
            || self.actions.is_empty()
            || self.expires_at.is_some_and(|end| now >= end)
        {
            return Err(GrantError::InvalidInput);
        }
        Ok(())
    }
}
impl GrantMutation {
    /// S4 binds THESE bytes to actual DEV11 intent; no serialized confirmation.
    pub(crate) fn intent_payload(&self) -> Result<Vec<u8>> {
        serde_json::to_vec(self).map_err(|_| GrantError::InvalidInput)
    }
}
/// Nonserializable transaction-local plan, NOT a proof/commit or cached allow.
/// apply_plan repeats the SAME current policy and expected-version checks.
pub(crate) struct GrantPlan {
    request: GrantMutation,
    issuer_subject: String,
    issuer_session: String,
    state_version: u64,
    scope: Scope,
    target_id: String,
    target_version: u64,
    uow: UowBinding,
}
impl GrantPlan {
    pub(crate) fn scope(&self) -> &Scope {
        &self.scope
    }
    pub(crate) fn action(&self) -> Action {
        Action::CapabilityDelegate
    }
    pub(crate) fn target_id(&self) -> &str {
        &self.target_id
    }
    pub(crate) fn target_version(&self) -> u64 {
        self.target_version
    }
    pub(crate) fn state_version(&self) -> u64 {
        self.state_version
    }
    pub(crate) fn intent_payload(&self) -> Result<Vec<u8>> {
        mutation_payload(self.state_version, &self.request)
    }
}
#[derive(Clone, Debug, Serialize)]
pub(crate) struct GrantChange {
    pub(crate) grant_id: String,
    pub(crate) grant_version: u64,
    pub(crate) state_version: u64,
    pub(crate) revoked_ids: Vec<String>,
}

/// Returns sensitive-mutation target metadata after current S3 authorization.
fn check_request(
    state: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    request: &GrantMutation,
    now: DateTime<Utc>,
) -> Result<(Scope, String, u64)> {
    match request {
        GrantMutation::Issue { proposal } => {
            check_proposal(state, actor, uow, proposal, now)?;
            Ok((
                proposal.scope.clone(),
                proposal.parent_grant_id.clone(),
                proposal.expected_parent_version,
            ))
        }
        GrantMutation::Change {
            grant_id,
            expected_version,
            proposal,
        } => {
            valid_id(grant_id)?;
            proposal.validate_shape(now.timestamp())?;
            let old = state.grants.get(grant_id).ok_or(GrantError::Denied)?;
            policy::authorize(
                state,
                actor,
                uow,
                Action::CapabilityDelegate,
                &old.scope,
                now,
            )
            .map_err(policy_error)?;
            check_mutable(old, *expected_version)?;
            // No repointing a stable grant ID or manufacturing a new ancestry.
            if old.subject_id != proposal.subject_id
                || old.parent_grant_id.as_deref() != Some(proposal.parent_grant_id.as_str())
                || old.issuer_subject_id != actor.subject_id()
            {
                return Err(GrantError::Denied);
            }
            check_proposal(state, actor, uow, proposal, now)?;
            Ok((old.scope.clone(), grant_id.clone(), *expected_version))
        }
        GrantMutation::Revoke {
            grant_id,
            expected_version,
        } => {
            valid_id(grant_id)?;
            let old = state.grants.get(grant_id).ok_or(GrantError::Denied)?;
            policy::authorize(
                state,
                actor,
                uow,
                Action::CapabilityDelegate,
                &old.scope,
                now,
            )
            .map_err(policy_error)?;
            check_mutable(old, *expected_version)?;
            Ok((old.scope.clone(), grant_id.clone(), *expected_version))
        }
    }
}
fn check_mutable(old: &CapabilityGrant, expected: u64) -> Result<()> {
    if expected == 0 || old.version != expected {
        return Err(GrantError::Conflict);
    }
    if old.status != Status::Active || old.parent_grant_id.is_none() {
        return Err(GrantError::Denied);
    }
    Ok(())
}
fn check_proposal(
    state: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    proposal: &GrantProposal,
    now: DateTime<Utc>,
) -> Result<()> {
    proposal.validate_shape(now.timestamp())?;
    policy::check_delegation(
        state,
        actor,
        uow,
        &proposal.parent_grant_id,
        proposal.expected_parent_version,
        &proposal.subject_id,
        &proposal.scope,
        &proposal.actions,
        proposal.expires_at,
        now,
    )
    .map_err(policy_error)?;
    // S3 requires a current DELEGABLE parent for every child. Thus requested
    // delegable=true can never exceed false; scope/actions/expiry use S3 only.
    Ok(())
}
pub(crate) fn plan_mutation(
    state: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    request: GrantMutation,
    now: DateTime<Utc>,
) -> Result<GrantPlan> {
    let (scope, target_id, target_version) = check_request(state, actor, uow, &request, now)?;
    Ok(GrantPlan {
        request,
        issuer_subject: actor.subject_id().into(),
        issuer_session: actor.session_id().into(),
        state_version: state.version,
        scope,
        target_id,
        target_version,
        uow: uow.binding(),
    })
}
pub(crate) fn apply_plan(
    state: &mut AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    plan: GrantPlan,
    now: DateTime<Utc>,
) -> Result<GrantChange> {
    if !uow.matches_binding(&plan.uow)
        || plan.issuer_subject != actor.subject_id()
        || plan.issuer_session != actor.session_id()
        || state.version != plan.state_version
    {
        return Err(GrantError::Conflict);
    }
    let (scope, target, version) = check_request(state, actor, uow, &plan.request, now)?;
    if scope != plan.scope || target != plan.target_id || version != plan.target_version {
        return Err(GrantError::Conflict);
    }
    // Publish no partial local changes on error. S4 still owns actual durability.
    let mut candidate = state.clone();
    let next = candidate
        .version
        .checked_add(1)
        .ok_or(GrantError::Conflict)?;
    let (id, revoked_ids) = match &plan.request {
        GrantMutation::Issue { proposal } => {
            let id = fresh_grant_id()?;
            let record = record_for(&candidate, actor.subject_id(), id.clone(), 1, proposal)?;
            if candidate.grants.insert(id.clone(), record).is_some() {
                return Err(GrantError::Conflict);
            }
            (id, Vec::new())
        }
        GrantMutation::Change {
            grant_id, proposal, ..
        } => {
            let old = &candidate.grants[grant_id];
            let v = old.version.checked_add(1).ok_or(GrantError::Conflict)?;
            let record = record_for(
                &candidate,
                actor.subject_id(),
                grant_id.clone(),
                v,
                proposal,
            )?;
            candidate.grants.insert(grant_id.clone(), record);
            (grant_id.clone(), Vec::new())
        }
        GrantMutation::Revoke { grant_id, .. } => {
            let ids = revoke_tree(&mut candidate, grant_id)?;
            (grant_id.clone(), ids)
        }
    };
    candidate.version = next;
    candidate.validate().map_err(|_| GrantError::InvalidInput)?;
    let result = GrantChange {
        grant_id: id.clone(),
        grant_version: candidate.grants[&id].version,
        state_version: next,
        revoked_ids,
    };
    *state = candidate;
    Ok(result)
}
fn record_for(
    state: &AuthorityState,
    issuer: &str,
    id: String,
    version: u64,
    p: &GrantProposal,
) -> Result<CapabilityGrant> {
    let subject = state
        .membership(p.scope.project_id(), &p.subject_id)
        .filter(|m| m.status == Status::Active)
        .ok_or(GrantError::Denied)?;
    let issuing = state
        .membership(p.scope.project_id(), issuer)
        .filter(|m| m.status == Status::Active)
        .ok_or(GrantError::Denied)?;
    let ownership_epoch = state
        .projects
        .get(p.scope.project_id())
        .ok_or(GrantError::Denied)?
        .ownership_epoch;
    let grant = CapabilityGrant {
        id,
        subject_id: p.subject_id.clone(),
        scope: p.scope.clone(),
        actions: p.actions.clone(),
        delegable: p.delegable,
        issuer_subject_id: issuer.into(),
        parent_grant_id: Some(p.parent_grant_id.clone()),
        issuer_epoch: issuing.epoch,
        subject_epoch: subject.epoch,
        ownership_epoch,
        version,
        status: Status::Active,
        expires_at: p.expires_at,
    };
    grant.validate().map_err(|_| GrantError::InvalidInput)?;
    Ok(grant)
}
fn revoke_tree(state: &mut AuthorityState, root: &str) -> Result<Vec<String>> {
    let mut pending = vec![root.to_owned()];
    let mut visited = BTreeSet::new();
    let mut result = Vec::new();
    while let Some(id) = pending.pop() {
        if !visited.insert(id.clone()) {
            continue;
        }
        pending.extend(
            state
                .grants
                .values()
                .filter(|g| g.parent_grant_id.as_deref() == Some(id.as_str()))
                .map(|g| g.id.clone()),
        );
        let row = state.grants.get_mut(&id).ok_or(GrantError::Denied)?;
        if row.status != Status::Revoked {
            row.version = row.version.checked_add(1).ok_or(GrantError::Conflict)?;
            row.status = Status::Revoked;
            result.push(id);
        }
    }
    Ok(result)
}
fn mutation_payload(state_version: u64, request: &GrantMutation) -> Result<Vec<u8>> {
    // MFA must fence changed authority/membership decisions, not only the target.
    serde_json::to_vec(&(state_version, request)).map_err(|_| GrantError::InvalidInput)
}
fn valid_id(id: &str) -> Result<()> {
    super::model::validate_id(id).map_err(|_| GrantError::InvalidInput)
}
fn fresh_grant_id() -> Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes).map_err(|_| GrantError::EntropyUnavailable)?;
    Ok(format!(
        "grant-{}",
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ))
}

#[cfg(test)]
mod tests {
    use super::super::model::{Membership, Project, ProjectStatus, Role};
    use super::*;
    fn scope() -> Scope {
        Scope::Project {
            project_id: "p".into(),
        }
    }
    fn state() -> AuthorityState {
        let mut s = AuthorityState::default();
        s.projects.insert(
            "p".into(),
            Project {
                id: "p".into(),
                owner_subject_id: "owner".into(),
                ownership_epoch: 3,
                version: 1,
                status: ProjectStatus::Active,
            },
        );
        for (id, role, epoch) in [
            ("owner", Role::Owner, 2),
            ("admin", Role::Admin, 4),
            ("moderator", Role::Moderator, 5),
        ] {
            s.memberships.insert(
                id.into(),
                Membership {
                    id: id.into(),
                    subject_id: id.into(),
                    project_id: "p".into(),
                    role,
                    epoch,
                    version: 1,
                    status: Status::Active,
                },
            );
        }
        s
    }
    fn proposal() -> GrantProposal {
        GrantProposal {
            subject_id: "admin".into(),
            parent_grant_id: "root".into(),
            expected_parent_version: 1,
            scope: scope(),
            actions: [Action::AccessManage].into_iter().collect(),
            delegable: false,
            expires_at: Some(200),
        }
    }
    #[test]
    fn persisted_record_captures_current_epochs_parent_and_version() {
        let s = state();
        let g = record_for(&s, "owner", "g".into(), 1, &proposal()).unwrap();
        assert_eq!(
            (g.issuer_epoch, g.subject_epoch, g.ownership_epoch),
            (2, 4, 3)
        );
        assert_eq!(g.parent_grant_id.as_deref(), Some("root"));
        assert_eq!(g.issuer_subject_id, "owner");
        assert_eq!(g.version, 1);
        assert!(!g.delegable);
        assert_eq!(
            serde_json::from_str::<CapabilityGrant>(&serde_json::to_string(&g).unwrap()).unwrap(),
            g
        );
    }
    #[test]
    fn revoke_persists_descendants_and_retains_ancestry() {
        let mut s = state();
        let mut parent = record_for(&s, "owner", "g".into(), 1, &proposal()).unwrap();
        parent.delegable = true;
        let mut child = parent.clone();
        child.id = "child".into();
        child.subject_id = "moderator".into();
        child.subject_epoch = 5;
        child.issuer_subject_id = "admin".into();
        child.issuer_epoch = 4;
        child.parent_grant_id = Some("g".into());
        s.grants.insert(parent.id.clone(), parent);
        s.grants.insert(child.id.clone(), child);
        let revoked = revoke_tree(&mut s, "g").unwrap();
        assert_eq!(revoked.len(), 2);
        assert_eq!(s.grants["g"].status, Status::Revoked);
        assert_eq!(s.grants["child"].status, Status::Revoked);
        assert_eq!(s.grants["child"].parent_grant_id.as_deref(), Some("g"));
        assert_eq!(s.grants["child"].version, 2);
        let roundtrip: AuthorityState =
            serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(roundtrip, s);
    }
    #[test]
    fn mutable_versions_and_mfa_payload_are_fenced() {
        let s = state();
        let g = record_for(&s, "owner", "g".into(), 1, &proposal()).unwrap();
        assert_eq!(check_mutable(&g, 2), Err(GrantError::Conflict));
        check_mutable(&g, 1).unwrap();
        let request = GrantMutation::Issue {
            proposal: proposal(),
        };
        assert_ne!(
            mutation_payload(1, &request).unwrap(),
            mutation_payload(2, &request).unwrap()
        );
        let mut invalid = proposal();
        invalid.actions.clear();
        assert_eq!(invalid.validate_shape(100), Err(GrantError::InvalidInput));
        assert!(serde_json::from_str::<Action>("\"role.admin.all\"").is_err());
    }
}

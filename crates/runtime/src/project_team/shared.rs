//! Genuine current nomination evidence, never a deserialized identity/role claim.
use crate::{
    identity::{
        audience::BoundBootstrapSubject,
        session::SessionPurpose,
        store::{IdentityUnitOfWork, UowBinding},
    },
    mfa::shared::{MfaError, MfaResult, MfaTime, VerifiedActor},
};
use std::sync::Arc;
pub(crate) struct VerifiedNomination {
    source: Arc<BoundBootstrapSubject>,
    subject: String,
    session: String,
    audience: String,
    binding: UowBinding,
}
impl VerifiedNomination {
    pub(crate) fn from_current(
        actor: &VerifiedActor,
        uow: &IdentityUnitOfWork,
        source: Arc<BoundBootstrapSubject>,
        now: MfaTime,
    ) -> MfaResult<Self> {
        let value = Self {
            source,
            subject: actor.subject_id().into(),
            session: actor.session_id().into(),
            audience: actor.audience().into(),
            binding: uow.binding(),
        };
        value.ensure_current(actor, uow, now)?;
        Ok(value)
    }
    pub(crate) fn ensure_current(
        &self,
        actor: &VerifiedActor,
        uow: &IdentityUnitOfWork,
        now: MfaTime,
    ) -> MfaResult<()> {
        actor.ensure_current(now)?;
        if !actor.matches_uow(uow)
            || !uow.matches_binding(&self.binding)
            || actor.subject_id() != self.subject
            || actor.session_id() != self.session
            || actor.audience() != self.audience
            || actor.purpose() != SessionPurpose::BootstrapRestricted
            || actor.bootstrap_nomination_id() != Some(self.source.nomination_id())
            || self.source.reserved_identity_id() != actor.subject_id()
            || self.source.subject().audience().as_str() != actor.audience()
            || self.source.ensure_current(now).is_err()
        {
            return Err(MfaError::Denied);
        }
        Ok(())
    }
    pub(crate) fn subject_id(&self) -> &str {
        &self.subject
    }
    pub(crate) fn session_id(&self) -> &str {
        &self.session
    }
    pub(crate) fn audience(&self) -> &str {
        &self.audience
    }
    pub(crate) fn nomination_id(&self) -> &str {
        self.source.nomination_id()
    }
    pub(crate) fn project_id(&self) -> &str {
        self.source.prospective_project_id()
    }
    pub(crate) fn expires_at(&self) -> MfaTime {
        self.source.subject().expires_at()
    }
}

/// Move-only authority for a real Session transition, derived from the actual
/// locked candidate aggregate AFTER proof consumption and workflow transitions.
pub(crate) struct ProjectSessionAdmission {
    project: String,
    subject: String,
    session: String,
    audience: String,
    binding: UowBinding,
    owner: bool,
}
impl ProjectSessionAdmission {
    pub(super) fn from_candidate(
        locked: &crate::mfa::store::LockedMfa,
        actor: &VerifiedActor,
        uow: &mut IdentityUnitOfWork,
        project: &str,
        proof_id: &str,
        approval_id: &str,
        receipt: &str,
        now: MfaTime,
    ) -> MfaResult<Self> {
        use crate::{
            authority::model::Status,
            mfa::step_up::{ApprovalStatus, ProofStatus},
            project_team::model::{InvitationStatus, ProjectStatus},
        };
        if !locked.matches_uow(uow) || !actor.matches_uow(uow) {
            return Err(MfaError::Denied);
        }
        actor.ensure_current(now)?;
        let state = &locked.state;
        let tenant = state
            .project_team
            .projects
            .get(project)
            .ok_or(MfaError::Denied)?;
        let authority = state
            .authority
            .projects
            .get(project)
            .ok_or(MfaError::Denied)?;
        let member = state
            .authority
            .membership(project, actor.subject_id())
            .ok_or(MfaError::Denied)?;
        let proof = state.step_up.proofs.get(proof_id).ok_or(MfaError::Denied)?;
        let approval = state
            .step_up
            .approvals
            .get(approval_id)
            .ok_or(MfaError::Denied)?;
        if tenant.status != ProjectStatus::Active
            || authority.status != crate::authority::model::ProjectStatus::Active
            || member.status != Status::Active
            || proof.state != ProofStatus::Bound
            || proof.mutation_receipt_id.as_deref() != Some(receipt)
            || proof.intent.actor.subject_id != actor.subject_id()
            || proof.intent.actor.session_id != actor.session_id()
            || proof.intent.actor.audience != actor.audience()
            || approval.state != ApprovalStatus::Approved
            || approval.intent != proof.intent
            || approval.approver_subject_id.as_deref() == Some(actor.subject_id())
            || now >= proof.expires_at
            || now >= approval.expires_at
        {
            return Err(MfaError::Denied);
        }
        let owner = tenant.owner_subject_id.as_deref() == Some(actor.subject_id());
        if owner {
            let activation = state
                .project_team
                .activations
                .get(project)
                .ok_or(MfaError::Denied)?;
            if activation.bootstrap_session_id != actor.session_id()
                || activation.proof_id != proof_id
                || activation.approval_id != approval_id
                || activation.mutation_receipt_id != receipt
            {
                return Err(MfaError::Denied);
            }
        } else {
            let invitation = state
                .project_team
                .invitations
                .get(&proof.intent.target_id)
                .ok_or(MfaError::Denied)?;
            if proof.intent.action != "invitation.accept"
                || invitation.project_id != project
                || invitation.status != InvitationStatus::Accepted
                || invitation.recipient_subject_id != actor.subject_id()
                || invitation.membership_id.as_deref() != Some(member.id.as_str())
            {
                return Err(MfaError::Denied);
            }
        }
        Ok(Self {
            project: project.into(),
            subject: actor.subject_id().into(),
            session: actor.session_id().into(),
            audience: actor.audience().into(),
            binding: uow.binding(),
            owner,
        })
    }
    pub(crate) fn check(
        &self,
        uow: &IdentityUnitOfWork,
        session: &crate::identity::session::AuthenticatedSession,
    ) -> MfaResult<()> {
        if !uow.matches_binding(&self.binding)
            || session.subject_id().as_str() != self.subject
            || session.session_id().as_str() != self.session
            || session.audience() != self.audience
        {
            return Err(MfaError::Denied);
        }
        Ok(())
    }
    pub(crate) fn project_id(&self) -> &str {
        &self.project
    }
    pub(crate) fn owner(&self) -> bool {
        self.owner
    }
}

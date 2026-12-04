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

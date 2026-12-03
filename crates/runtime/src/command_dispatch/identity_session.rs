//! Session authentication integration boundary, distinct from action authority.
//! No unavailable production producer can be promoted into a fixture source.
use std::fmt;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SessionGatewayError {
    AuthorityUnavailable,
    InvalidCredential,
    AudienceMismatch,
    ScopeMismatch,
    PurposeDenied,
    StaleSession,
    BindingMismatch,
    StorageUnavailable,
}
/// The ordinary gateway is deliberately not a producer of credentials or grants.
pub(crate) struct SessionGateway {
    _private: (),
}
impl SessionGateway {
    pub(crate) fn unavailable() -> Self {
        Self { _private: () }
    }
    pub(crate) fn require_current_source(&self) -> Result<(), SessionGatewayError> {
        Err(SessionGatewayError::AuthorityUnavailable)
    }
}
impl fmt::Debug for SessionGateway {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SessionGateway([REDACTED])")
    }
}

use crate::identity::{
    audience::TrustedSessionIngress,
    session::{AuthenticatedSession, PrivateCookieFrame, SessionPurpose},
    store::{
        CookieConfiguration, CurrentSources, DbUtc, IdentityUnitOfWork, LockedSessionRows,
        UowBinding,
    },
};
use std::sync::Arc;
/// Actual authenticated Session in one open UOW. This is identity/scope/purpose,
/// not a CapabilityGrant, OP realm, MFA proof or action-policy permission.
pub(crate) struct SessionCurrentContext {
    authenticated: AuthenticatedSession,
    binding: UowBinding,
    ingress: Arc<TrustedSessionIngress>,
    scope_kind: String,
    scope_id: String,
    identity_epoch: i64,
    privacy_epoch: i64,
    session_epoch: i64,
}
#[cfg(target_os = "linux")]
impl SessionGateway {
    pub(crate) fn authenticate_current(
        &self,
        uow: &IdentityUnitOfWork,
        sources: &CurrentSources,
        locked: &LockedSessionRows,
        clock: &DbUtc,
        ingress: Arc<TrustedSessionIngress>,
        frame: &PrivateCookieFrame,
        service: &PreparedSessionMac<'_>,
        config: &CookieConfiguration,
    ) -> Result<SessionCurrentContext, SessionGatewayError> {
        let authenticated = authenticate_access(
            uow, sources, locked, clock, &ingress, frame, service, config,
        )
        .map_err(|_| SessionGatewayError::InvalidCredential)?;
        let row = locked.row();
        let scope_id = match row.scope_kind.as_str() {
            "TENANT" => row.tenant_id.as_ref(),
            "GLOBAL_OWNER" => row.global_owner_id.as_ref(),
            _ => None,
        }
        .ok_or(SessionGatewayError::ScopeMismatch)?
        .clone();
        Ok(SessionCurrentContext {
            authenticated,
            binding: uow.binding(),
            ingress,
            scope_kind: row.scope_kind.clone(),
            scope_id,
            identity_epoch: row.identity_epoch,
            privacy_epoch: row.privacy_epoch,
            session_epoch: row.session_epoch,
        })
    }
}
impl SessionCurrentContext {
    pub(crate) fn actor_id(&self) -> &str {
        self.authenticated.subject_id().as_str()
    }
    pub(crate) fn session_id(&self) -> &str {
        self.authenticated.session_id().as_str()
    }
    pub(crate) fn scope_kind(&self) -> &str {
        &self.scope_kind
    }
    pub(crate) fn scope_id(&self) -> &str {
        &self.scope_id
    }
    pub(crate) fn purpose(&self) -> SessionPurpose {
        self.authenticated.purpose()
    }
    pub(crate) fn current_epochs(&self) -> (i64, i64, i64) {
        (self.identity_epoch, self.privacy_epoch, self.session_epoch)
    }
    pub(crate) fn check_same_uow(
        &self,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
    ) -> Result<(), SessionGatewayError> {
        if !uow.matches_binding(&self.binding) || !uow.matches_binding(clock.binding()) {
            return Err(SessionGatewayError::BindingMismatch);
        }
        self.ingress
            .ensure_current(clock.value())
            .map_err(|_| SessionGatewayError::StaleSession)
    }
    /// DEV10 has no ordinary current CapabilityGrant/tenant action-policy source.
    /// Never convert this real Session actor to DEV09's FixtureActor::ActorA.
    pub(crate) fn require_action_authority(&self) -> Result<(), SessionGatewayError> {
        Err(SessionGatewayError::AuthorityUnavailable)
    }
}
impl fmt::Debug for SessionCurrentContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SessionCurrentContext([REDACTED])")
    }
}

#[cfg(target_os = "linux")]
use crate::identity::session::{PreparedSessionMac, authenticate_access};

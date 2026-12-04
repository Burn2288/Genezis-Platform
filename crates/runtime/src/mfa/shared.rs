//! Shared DEV11 data. Only an authenticated DEV10 ACCESS session mints an actor.
use crate::identity::{
    session::{
        AuthenticatedSession, CookiePurpose, SessionEpochs, SessionPurpose, SessionScopeKind,
    },
    store::{IdentityUnitOfWork, UowBinding},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

pub type MfaTime = DateTime<Utc>;
pub type MfaResult<T> = Result<T, MfaError>;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MfaError {
    Denied,
    Expired,
    Consumed,
    NotFound,
    InvalidInput,
    Conflict,
    StorageUnavailable,
    AuthorityUnavailable,
}
impl std::fmt::Display for MfaError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "MFA:{self:?}")
    }
}
impl std::error::Error for MfaError {}

/// Authenticated identity, not a capability. No public constructor or deserializer.
pub struct VerifiedActor {
    bootstrap_nomination_id:Option<String>,
    subject_id: String,
    session_id: String,
    audience: String,
    binding: UowBinding,
    purpose: SessionPurpose,
    not_after: MfaTime,
    epochs: SessionEpochs,
    tenant_id: Option<String>,
    global_owner_id: Option<String>,
    scope_kind: SessionScopeKind,
}
impl VerifiedActor {
    pub(crate) fn from_session(
        session: &AuthenticatedSession,
        uow: &IdentityUnitOfWork,
    ) -> MfaResult<Self> {
        if session.credential_purpose() != CookiePurpose::Access || !session.matches_mfa_uow(uow) {
            return Err(MfaError::Denied);
        }
        Ok(Self {
            bootstrap_nomination_id:session.bootstrap_nomination_id().map(|id|id.as_str().into()),
            subject_id: session.subject_id().as_str().into(),
            session_id: session.session_id().as_str().into(),
            audience: session.audience().into(),
            binding: uow.binding(),
            purpose: session.purpose(),
            not_after: session.mfa_not_after(),
            epochs: session.epochs(),
            tenant_id: session.tenant_id().map(|x| x.as_str().into()),
            global_owner_id: session.global_owner_id().map(|x| x.as_str().into()),
            scope_kind: session.scope_kind(),
        })
    }
    pub(crate) fn bootstrap_nomination_id(&self)->Option<&str>{self.bootstrap_nomination_id.as_deref()}
    pub fn subject_id(&self) -> &str {
        &self.subject_id
    }
    pub fn session_id(&self) -> &str {
        &self.session_id
    }
    pub fn audience(&self) -> &str {
        &self.audience
    }
    pub(crate) fn not_after(&self) -> MfaTime {
        self.not_after
    }
    pub(crate) fn ensure_current(&self, now: MfaTime) -> MfaResult<()> {
        if now >= self.not_after {
            Err(MfaError::Expired)
        } else {
            Ok(())
        }
    }
    pub fn purpose(&self) -> SessionPurpose {
        self.purpose
    }
    pub fn epochs(&self) -> SessionEpochs {
        self.epochs.clone()
    }
    pub fn tenant_id(&self) -> Option<&str> {
        self.tenant_id.as_deref()
    }
    pub fn global_owner_id(&self) -> Option<&str> {
        self.global_owner_id.as_deref()
    }
    pub fn scope_kind(&self) -> SessionScopeKind {
        self.scope_kind
    }
    pub(crate) fn matches_uow(&self, uow: &IdentityUnitOfWork) -> bool {
        uow.matches_binding(&self.binding)
    }
}
impl std::fmt::Debug for VerifiedActor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("VerifiedActor([REDACTED])")
    }
}

/// Exact persisted mutation identity; request metadata alone grants no permission.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MfaIntent {
    pub action: String,
    pub target_id: String,
    pub expected_version: u64,
    pub nonce: String,
}
impl MfaIntent {
    pub fn validate(&self) -> MfaResult<()> {
        if [&self.action, &self.target_id, &self.nonce]
            .iter()
            .any(|v| {
                v.is_empty()
                    || v.len() > 128
                    || !v
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._:-".contains(&b))
            })
            || self.expected_version == 0
        {
            return Err(MfaError::InvalidInput);
        }
        Ok(())
    }
}

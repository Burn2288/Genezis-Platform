//! Shared DEV11 data. Only an authenticated DEV10 ACCESS session mints an actor.
use crate::identity::{
    session::{AuthenticatedSession, CookiePurpose, SessionPurpose},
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
    subject_id: String,
    session_id: String,
    audience: String,
    binding: UowBinding,
}
impl VerifiedActor {
    pub(crate) fn from_session(
        session: &AuthenticatedSession,
        uow: &IdentityUnitOfWork,
    ) -> MfaResult<Self> {
        if session.credential_purpose() != CookiePurpose::Access
            || session.purpose() != SessionPurpose::Standard
            || !session.matches_mfa_uow(uow)
        {
            return Err(MfaError::Denied);
        }
        Ok(Self {
            subject_id: session.subject_id().as_str().into(),
            session_id: session.session_id().as_str().into(),
            audience: session.audience().into(),
            binding: uow.binding(),
        })
    }
    pub fn subject_id(&self) -> &str {
        &self.subject_id
    }
    pub fn session_id(&self) -> &str {
        &self.session_id
    }
    pub fn audience(&self) -> &str {
        &self.audience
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

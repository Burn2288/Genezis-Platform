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

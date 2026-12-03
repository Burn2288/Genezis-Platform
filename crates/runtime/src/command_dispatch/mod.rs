//! Versioned command Registry and mandatory server dispatch foundation.
//! Descriptors and validated selectors confer no product authority.

pub mod registry;
pub mod dispatcher;
pub(crate) mod policy;
pub(crate) mod execution;
pub(crate) mod identity_session;

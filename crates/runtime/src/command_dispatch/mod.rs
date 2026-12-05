//! Versioned command Registry and mandatory server dispatch foundation.
//! Descriptors and validated selectors confer no product authority.

pub mod registry;
pub mod dispatcher;
pub(crate) mod policy;
pub(crate) mod execution;
pub(crate) mod identity_session;

#[cfg(all(feature="dev07-isolated-harness", debug_assertions, target_os="linux"))]
pub mod mfa;

#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub mod project_team;

#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub mod byob;

#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub mod event_inbox;

#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub mod effect_outbox;

#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub mod rules;

#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub mod automation;

#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub mod support;

#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub mod op_case;

#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub mod privacy;

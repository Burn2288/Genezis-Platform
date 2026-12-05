//! Isolated OP_CASE & Scoped Diagnostics domain (DEV-21).
//! Persisted state alone never grants authority; tenant Sessions never enter OP lanes.
pub(crate) mod diagnostics;
pub(crate) mod identity;
pub(crate) mod jit;
pub(crate) mod model;
pub(crate) mod policy;
pub(crate) mod redact;
pub(crate) mod session;
pub(crate) mod store;

#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
pub(crate) mod shared;

#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
pub(crate) mod service;

#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
pub mod isolated;

#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
pub mod demo;

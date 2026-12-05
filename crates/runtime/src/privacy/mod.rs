//! DEV-22 Privacy, Export & Recovery Barriers domain (`crate::privacy`).
//! Primary state persists in `MfaState.privacy`; unrolled external control,
//! snapshots, and redacted export ZIP artifacts live under private storage.
pub(crate) mod authority;
pub(crate) mod correction;
pub(crate) mod export_build;
pub(crate) mod export_delivery;
pub(crate) mod model;
pub(crate) mod quorum;
pub(crate) mod register;
pub(crate) mod restore;
pub(crate) mod store;

#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
pub mod service;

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

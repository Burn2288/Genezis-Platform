//! Bounded purpose-bound identity and Session foundation.
//! Record selectors and metadata never confer authenticated authority.
//! Production prerequisites remain fail-closed; closed harnesses are separate.

pub mod principal;
pub mod audience;
pub mod session;
pub(crate) mod store;

#[cfg(all(feature = "dev07-isolated-harness", debug_assertions, target_os = "linux"))]
pub use store::isolated;

//! Bounded purpose-bound identity and Session foundation.
//! Record selectors and metadata never confer authenticated authority.
//! Production prerequisites remain fail-closed; closed harnesses are separate.

// B08-R2 source modules: peer-owned files arrive through published integration.
// An absent peer module is a real compile dependency, never a fixture fallback.
pub(crate) mod bootstrap_policy;
pub(crate) mod bootstrap_provider;
pub(crate) mod bootstrap_receipts;
pub(crate) mod bootstrap_storage;
pub(crate) mod bootstrap_service;

pub mod principal;
pub mod audience;
pub mod session;
pub(crate) mod store;

#[cfg(all(feature = "dev07-isolated-harness", debug_assertions, target_os = "linux"))]
pub use store::isolated;

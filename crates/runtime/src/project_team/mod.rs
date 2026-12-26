//! Actual project/team workflow; no ready tenant/team fixture producer.
pub mod model;
pub(crate) mod project;
pub(crate) mod team;
pub(crate) mod authority_bridge;
pub(crate) mod shared;
#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub mod isolated;
#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub(crate) mod service;
#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub mod demo;
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) mod ownership;

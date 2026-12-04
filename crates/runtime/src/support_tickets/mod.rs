//! Durable support projection over the existing authenticated aggregate.
pub(crate) mod model;
pub(crate) mod store;
#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub(crate) mod create;
#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub(crate) mod policy;
#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub(crate) mod read;
#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub(crate) mod messages;
#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub(crate) mod lifecycle;
#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub(crate) mod service;
#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub mod shared;
#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub mod availability;
#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub mod isolated;
#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub mod demo;

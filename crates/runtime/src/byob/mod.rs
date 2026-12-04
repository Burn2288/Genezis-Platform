//! Bounded BYOB test flow; missing production custody/provider remain unavailable.
pub mod custody;
pub(crate) mod model;
pub(crate) mod binding;
pub(crate) mod resources;
#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub mod isolated;
#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub(crate) mod service;

#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub mod demo;

pub(crate) mod disconnect;
pub(crate) mod rotation;
pub(crate) mod transfer;

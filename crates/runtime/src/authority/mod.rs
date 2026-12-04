//! Server authority under construction; fixtures never confer production authority.
pub mod model;
pub mod grants;
pub mod policy;
#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub mod isolated;

#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub mod fixtures;

#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub(crate) mod service;

//! Runtime support under construction. Configuration validation is static only;
//! it does not establish authority or startup readiness.

pub mod config;
pub mod release_authorization;
pub mod release_integrity;
pub mod release_verification;

//! Runtime support under construction. Configuration validation is static only;
//! it does not establish authority or startup readiness.

pub mod config;
pub mod release_authorization;
pub mod release_integrity;
pub mod release_verification;
#[cfg(target_os = "linux")]
pub mod release_filesystem;
#[cfg(target_os = "linux")]
pub mod release_filesystem_verification;
#[cfg(target_os = "linux")]
pub mod installed_release_verifier;

pub mod secret_resolver;

pub mod effective_config;

pub mod config_snapshot;

pub mod postgres;

#[cfg(target_os = "linux")]
pub mod command_dispatch;

#[cfg(target_os = "linux")]
pub mod identity;

#[cfg(target_os = "linux")]
pub mod mfa;

#[cfg(target_os = "linux")]
pub mod authority;

#[cfg(target_os = "linux")]
pub mod project_team;

#[cfg(target_os = "linux")]
pub mod byob;

#[cfg(target_os = "linux")]
pub mod event_inbox;

#[cfg(target_os = "linux")]
pub mod effect_outbox;

#[cfg(target_os = "linux")]
pub mod rules;

#[cfg(target_os = "linux")]
pub mod rule_automation;

#[cfg(target_os = "linux")]
pub mod support_tickets;

#[cfg(target_os = "linux")]
pub mod op_case;

#[cfg(target_os = "linux")]
pub mod privacy;

#[cfg(target_os = "linux")]
pub mod core_ops;

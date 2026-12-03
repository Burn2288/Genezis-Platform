//! PostgreSQL connection observations, never installation/maintenance authority.
mod connection;
pub use connection::{ConnectionParameters, DbError, PostgresConnection, PrimaryTarget, TlsPolicy};

pub mod inspection;
pub mod migration;
#[cfg(target_os = "linux")]
pub mod startup;

#[cfg(target_os = "linux")]
pub mod unit_of_work;

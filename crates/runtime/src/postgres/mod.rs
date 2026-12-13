//! PostgreSQL connection observations, never installation/maintenance authority.
mod connection;
// Vendored SQLx 0.8.3 creates named statements even at capacity zero.
// A bounded cache reuses hot queries and closes evicted plans on the server.
pub(crate) const STATEMENT_CACHE_CAPACITY: usize = 64;
pub use connection::{ConnectionParameters, DbError, PostgresConnection, PrimaryTarget, TlsPolicy};

pub mod inspection;
pub mod migration;
#[cfg(target_os = "linux")]
pub mod startup;

#[cfg(target_os = "linux")]
pub mod unit_of_work;

#[cfg(target_os = "linux")]
pub mod record_version;
#[cfg(target_os = "linux")]
pub(crate) mod cas;
#[cfg(target_os = "linux")]
pub(crate) mod idempotency;
#[cfg(target_os = "linux")]
pub(crate) mod transaction_audit;

//! PostgreSQL connection observations, never installation/maintenance authority.
mod connection;
pub use connection::{ConnectionParameters, DbError, PostgresConnection, PrimaryTarget, TlsPolicy};

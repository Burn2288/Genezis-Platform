#[cfg(all(test, feature = "ft-provisioning", target_os = "linux"))]
#[path = "transfer_pg.rs"]
mod transfer_pg;

use crate::secret_resolver::SecretValue;
use rustls::pki_types::{CertificateDer, pem::PemObject};
use sqlx::{ConnectOptions, Connection, PgConnection, postgres::{PgConnectOptions, PgSslMode}};
use std::{fmt, net::IpAddr, time::Duration};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DbError {
    InvalidParameters, InvalidCredential, InvalidTrust, ConnectionFailed, Timeout, Closed, QueryFailed,
}
impl fmt::Display for DbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "DB_UNAVAILABLE:{self:?}") }
}
impl std::error::Error for DbError {}

/// Independently provisioned connection policy, not a signed DB descriptor.
pub struct PrimaryTarget { host: String, port: u16, database: String }
fn host(value: &str) -> Option<String> {
    if let Ok(ip) = value.parse::<IpAddr>() { return Some(ip.to_string()); }
    if value.is_empty() || value.len() > 253 || !value.split('.').all(|label| {
        !label.is_empty() && label.len() <= 63 && !label.starts_with('-') && !label.ends_with('-')
            && label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    }) { return None; }
    Some(value.to_ascii_lowercase())
}
fn identifier(s: &str) -> bool { !s.is_empty() && !s.chars().any(|c| c.is_control() || c == '/' || c == '\\') }
impl PrimaryTarget {
    pub fn new(hostname: &str, port: u16, database: &str) -> Result<Self, DbError> {
        if port == 0 || !identifier(database) { return Err(DbError::InvalidParameters); }
        Ok(Self { host: host(hostname).ok_or(DbError::InvalidParameters)?, port, database: database.into() })
    }
}
/// Verify-full using only the explicitly provisioned CA set and selected hostname.
/// No plaintext, trust-file path, client-key, or DSN-selected trust alternative.
pub struct TlsPolicy { ca_pem: Vec<u8> }
impl TlsPolicy {
    pub fn verify_full(ca_pem: &[u8]) -> Result<Self, DbError> {
        let mut roots = rustls::RootCertStore::empty();
        for cert in CertificateDer::pem_slice_iter(ca_pem) {
            roots.add(cert.map_err(|_| DbError::InvalidTrust)?).map_err(|_| DbError::InvalidTrust)?;
        }
        if roots.is_empty() { return Err(DbError::InvalidTrust); }
        Ok(Self { ca_pem: ca_pem.to_vec() })
    }
}
/// Parsed credentials and options stay private and are never formatted.
pub struct ConnectionParameters { options: PgConnectOptions }
fn decode(raw: &str) -> Result<String, DbError> {
    let mut bytes = Vec::new(); let input = raw.as_bytes(); let mut i = 0;
    while i < input.len() {
        if input[i] == b'%' {
            if i + 2 >= input.len() { return Err(DbError::InvalidCredential); }
            let digits = std::str::from_utf8(&input[i+1..i+3]).map_err(|_| DbError::InvalidCredential)?;
            bytes.push(u8::from_str_radix(digits, 16).map_err(|_| DbError::InvalidCredential)?); i += 3;
        } else { bytes.push(input[i]); i += 1; }
    }
    let value = String::from_utf8(bytes).map_err(|_| DbError::InvalidCredential)?;
    if value.chars().any(char::is_control) { return Err(DbError::InvalidCredential); }
    Ok(value)
}
impl ConnectionParameters {
    pub fn from_resolved(credential: &SecretValue, target: &PrimaryTarget, tls: &TlsPolicy) -> Result<Self, DbError> {
        credential.expose(|value| Self::parse(value, target, tls))
    }
    /// Synthetic host functional test helper reusing strict `parse` TLS `verify-full` & DSN validation.
    #[cfg(target_os = "linux")]
    pub(crate) fn from_synthetic_secret_dsn(
        raw: &str,
        target: &PrimaryTarget,
        tls: &TlsPolicy,
    ) -> Result<Self, DbError> {
        Self::parse(raw, target, tls)
    }
    fn parse(raw: &str, target: &PrimaryTarget, tls: &TlsPolicy) -> Result<Self, DbError> {
        if raw.chars().any(char::is_control) || raw.contains(['\\', '?', '#'])
            || raw.trim() != raw || !raw.starts_with("postgresql://") && !raw.starts_with("postgres://") {
            return Err(DbError::InvalidCredential);
        }
        let url = url::Url::parse(raw).map_err(|_| DbError::InvalidCredential)?;
        let authority = raw.split_once("://").ok_or(DbError::InvalidCredential)?.1.split('/').next().unwrap_or("");
        let network = authority.rsplit_once('@').ok_or(DbError::InvalidCredential)?.1;
        // Percent-encoded socket/host tricks and multi-host selections are not endpoints.
        if network.contains(['%', ',', '\\']) || network.is_empty() { return Err(DbError::InvalidCredential); }
        let selected_host = match url.host().ok_or(DbError::InvalidCredential)? {
            url::Host::Domain(name) => host(name).ok_or(DbError::InvalidCredential)?,
            url::Host::Ipv4(ip) => ip.to_string(), url::Host::Ipv6(ip) => ip.to_string(),
        };
        let port = url.port().ok_or(DbError::InvalidCredential)?;
        let database = decode(url.path().strip_prefix('/').ok_or(DbError::InvalidCredential)?)?;
        let username = decode(url.username())?;
        let password = decode(url.password().ok_or(DbError::InvalidCredential)?)?;
        if !identifier(&database) || username.is_empty() || password.is_empty()
            || selected_host != target.host || port != target.port || database != target.database {
            return Err(DbError::InvalidCredential);
        }
        // Reviewed SQLx additive constructor never reads process/environment files.
        let options = PgConnectOptions::new_without_environment()
            .host(&target.host).port(target.port).username(&username).password(&password)
            .database(&target.database).ssl_mode(PgSslMode::VerifyFull)
            .ssl_root_cert_from_pem(tls.ca_pem.clone()).application_name("genezis-core")
            .statement_cache_capacity(super::STATEMENT_CACHE_CAPACITY).disable_statement_logging();
        Ok(Self { options })
    }
}
pub struct PostgresConnection { connection: Option<PgConnection> }
impl PostgresConnection {
    pub async fn connect(parameters: ConnectionParameters) -> Result<Self, DbError> {
        let connection = tokio::time::timeout(CONNECT_TIMEOUT, PgConnection::connect_with(&parameters.options))
            .await.map_err(|_| DbError::Timeout)?.map_err(|_| DbError::ConnectionFailed)?;
        Ok(Self { connection: Some(connection) })
    }
    pub async fn close(mut self) -> Result<(), DbError> {
        let connection = self.connection.take().ok_or(DbError::Closed)?;
        tokio::time::timeout(CONNECT_TIMEOUT, connection.close()).await
            .map_err(|_| DbError::Timeout)?.map_err(|_| DbError::ConnectionFailed)
    }
    pub(crate) fn connection_mut(&mut self) -> Result<&mut PgConnection, DbError> {
        self.connection.as_mut().ok_or(DbError::Closed)
    }
}
macro_rules! redacted {
    ($($t:ty),*) => { $(impl fmt::Debug for $t {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(concat!(stringify!($t), "([redacted])")) }
    })* };
}
redacted!(PrimaryTarget, TlsPolicy, ConnectionParameters, PostgresConnection);

#[cfg(test)]
#[path = "connection_tests.rs"]
mod tests;

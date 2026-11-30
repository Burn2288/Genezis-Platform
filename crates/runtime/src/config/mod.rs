//! Static configuration parsing only. No secret resolution, DB, network or readiness.
mod parse;
mod validate;

use genezis_contracts::{OpaqueId, PositiveInteger};
use serde_json::{Map, Value};
use std::{collections::BTreeSet, fmt, io::Read};

pub const MAX_CONFIG_BYTES: usize = 65_536;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConfigErrorCode {
    TooLarge,
    InvalidUtf8,
    InvalidJson,
    DuplicateKey,
    UnknownField,
    MissingField,
    WrongType,
    InvalidValue,
    UnrepresentableInteger,
    StaticConstraint,
    Io,
}

/// Does not retain input values, arbitrary keys, paths, parser messages or IO errors.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ConfigError {
    pub code: ConfigErrorCode,
    pub field: Option<&'static str>,
}
impl ConfigError {
    fn new(code: ConfigErrorCode, field: Option<&'static str>) -> Self {
        Self { code, field }
    }
}
impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CONFIG_INVALID:{:?}", self.code)?;
        if let Some(field) = self.field {
            write!(f, ":{field}")?;
        }
        Ok(())
    }
}
impl std::error::Error for ConfigError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Provenance {
    File,
    Default,
}

/// Construction is private; success attests only the documented static checks.
/// No Serialize implementation or full-document Debug output is provided.
pub struct StaticConfig {
    deployment_id: OpaqueId,
    region_id: OpaqueId,
    config_version: PositiveInteger,
    op_session_hash_key_version: PositiveInteger,
    session_credential_hash_key_version: PositiveInteger,
    values: Map<String, Value>,
    defaulted: BTreeSet<&'static str>,
}
impl fmt::Debug for StaticConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StaticConfig")
            .field("config_version", &self.config_version())
            .finish_non_exhaustive()
    }
}
impl StaticConfig {
    /// Borrow an effective JSON value, including applied defaults.
    /// The three unbounded version fields are available through
    /// `positive_integer` and their existing typed getters, never rounded JSON.
    /// Values may contain private references: callers must not log them.
    pub fn value(&self, field: &str) -> Option<&Value> {
        self.values.get(field)
    }

    /// Exact mathematical integers kept outside serde_json's numeric range.
    pub fn positive_integer(&self, field: &str) -> Option<&PositiveInteger> {
        match field {
            "config_version" => Some(&self.config_version),
            "op_session_hash_key_version" => Some(&self.op_session_hash_key_version),
            "session_credential_hash_key_version" => Some(&self.session_credential_hash_key_version),
            _ => None,
        }
    }

    /// Provenance of an effective field; absent and unknown fields return None.
    pub fn field_provenance(&self, field: &str) -> Option<Provenance> {
        self.provenance(field)
    }

    pub fn deployment_id(&self) -> &OpaqueId {
        &self.deployment_id
    }
    pub fn region_id(&self) -> &OpaqueId {
        &self.region_id
    }
    pub fn config_version(&self) -> &PositiveInteger {
        &self.config_version
    }
    pub fn op_session_hash_key_version(&self) -> &PositiveInteger {
        &self.op_session_hash_key_version
    }
    pub fn session_credential_hash_key_version(&self) -> &PositiveInteger {
        &self.session_credential_hash_key_version
    }
    /// CLI mode is an assertion, never an override or activation permission.
    pub fn assert_process_mode(&self, mode: &str) -> Result<(), ConfigError> {
        if mode == self.process_mode() {
            Ok(())
        } else {
            Err(ConfigError::new(ConfigErrorCode::StaticConstraint, Some("process_mode")))
        }
    }

    pub fn process_mode(&self) -> &str {
        self.values["process_mode"].as_str().unwrap()
    }
    pub fn environment(&self) -> &str {
        self.values["environment"].as_str().unwrap()
    }
    pub fn ingress_bind(&self) -> &str {
        self.values["ingress_bind"].as_str().unwrap()
    }
    pub fn health_bind(&self) -> &str {
        self.values["health_bind"].as_str().unwrap()
    }
    pub fn external_effects_enabled(&self) -> bool {
        self.values["external_effects_enabled"].as_bool().unwrap()
    }
    pub fn audit_required(&self) -> bool {
        self.values["audit_required"].as_bool().unwrap()
    }
    pub fn queue_per_tenant(&self) -> u64 {
        self.values["queue_per_tenant"].as_u64().unwrap()
    }
    pub fn worker_concurrency(&self) -> u64 {
        self.values["worker_concurrency"].as_u64().unwrap()
    }
    pub fn ingress_max_bytes(&self) -> u64 {
        self.values["ingress_max_bytes"].as_u64().unwrap()
    }
    pub fn max_attempts(&self) -> u64 {
        self.values["max_attempts"].as_u64().unwrap()
    }
    pub fn log_level(&self) -> &str {
        self.values["log_level"].as_str().unwrap()
    }
    pub fn operations_profile(&self) -> &str {
        self.values["operations_profile"].as_str().unwrap()
    }
    pub fn retry_profile(&self) -> &str {
        self.values["retry_profile"].as_str().unwrap()
    }
    pub fn retry_seconds(&self) -> [u64; 5] {
        [1, 5, 30, 120, 600]
    }
    /// Known effective field names only; no values or untrusted input keys returned.
    pub fn provenance(&self, field: &str) -> Option<Provenance> {
        if matches!(
            field,
            "config_version"
                | "op_session_hash_key_version"
                | "session_credential_hash_key_version"
        ) {
            return Some(Provenance::File);
        }
        self.values.contains_key(field).then(|| {
            if self.defaulted.contains(field) {
                Provenance::Default
            } else {
                Provenance::File
            }
        })
    }
}

pub fn from_bytes(bytes: &[u8]) -> Result<StaticConfig, ConfigError> {
    if bytes.len() > MAX_CONFIG_BYTES {
        return Err(ConfigError::new(ConfigErrorCode::TooLarge, None));
    }
    let input = std::str::from_utf8(bytes)
        .map_err(|_| ConfigError::new(ConfigErrorCode::InvalidUtf8, None))?;
    validate::validate(parse::document(input)?)
}

/// Bounded read of the configuration input only. The caller supplies the reader;
/// no paths/refs, environment variables or external systems are accessed here.
pub fn from_reader(reader: impl Read) -> Result<StaticConfig, ConfigError> {
    let mut bytes = Vec::new();
    reader
        .take((MAX_CONFIG_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| ConfigError::new(ConfigErrorCode::Io, None))?;
    from_bytes(&bytes)
}

#[cfg(test)]
mod tests;

//! Typed mounted secrets; no logging, serialization, environment or URL decoding.
use genezis_contracts::PositiveInteger;
use std::{fmt, str::FromStr};

#[derive(Clone, PartialEq, Eq)]
pub struct SecretRef {
    key: String,
    version_path: String,
    version: PositiveInteger,
}
impl SecretRef {
    pub fn parse(raw: &str) -> Result<Self, SecretError> {
        let (key, version) = raw
            .strip_prefix("file:///")
            .and_then(|s| s.split_once("?version="))
            .ok_or(SecretError::InvalidReference)?;
        if !(1..=128).contains(&key.len())
            || !key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
            || !matches!(version.as_bytes().first(), Some(b'1'..=b'9'))
            || !version.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(SecretError::InvalidReference);
        }
        Ok(Self {
            key: key.into(),
            version_path: version.into(),
            version: PositiveInteger::from_str(version)
                .map_err(|_| SecretError::InvalidReference)?,
        })
    }
    pub fn version(&self) -> &PositiveInteger {
        &self.version
    }
}
impl fmt::Debug for SecretRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretRef([REDACTED])")
    }
}

/// Recovery schema references have a separate, bounded nested-path grammar.
#[derive(Clone, PartialEq, Eq)]
pub struct RecoveryRef {
    key: String,
    version_path: String,
    version: PositiveInteger,
}
impl RecoveryRef {
    pub fn parse(raw: &str) -> Result<Self, SecretError> {
        let (key, version) = raw
            .strip_prefix("file:///")
            .and_then(|s| s.split_once("?version="))
            .ok_or(SecretError::InvalidReference)?;
        if raw.len() > 256
            || !(1..=16).contains(&version.len())
            || !matches!(version.as_bytes().first(), Some(b'1'..=b'9'))
            || !version.bytes().all(|b| b.is_ascii_digit())
            || !key.split('/').all(|c| {
                !c.is_empty()
                    && c.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
            })
        {
            return Err(SecretError::InvalidReference);
        }
        Ok(Self {
            key: key.into(),
            version_path: version.into(),
            version: PositiveInteger::from_str(version)
                .map_err(|_| SecretError::InvalidReference)?,
        })
    }
    pub fn version(&self) -> &PositiveInteger {
        &self.version
    }
}
impl fmt::Debug for RecoveryRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RecoveryRef([REDACTED])")
    }
}

/// No Serialize/Display/Deref/AsRef. Consumers explicitly opt into a short borrow.
#[derive(Clone)]
pub struct SecretValue(String);
impl SecretValue {
    pub fn expose<R>(&self, consumer: impl FnOnce(&str) -> R) -> R {
        consumer(&self.0)
    }
}
impl fmt::Debug for SecretValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretValue([REDACTED])")
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretError {
    InvalidReference,
    Custody,
    Io,
    Changed,
    InvalidValue,
    Authority,
}
impl fmt::Display for SecretError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SECRET_UNAVAILABLE:{self:?}")
    }
}
impl std::error::Error for SecretError {}

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::SecretResolver;
#[cfg(test)]
mod tests;

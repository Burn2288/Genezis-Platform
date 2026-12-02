//! The common primitives used by the DEV-01 static configuration loader.
//!
//! These types validate representation constraints, not identity or authority.

use std::{error::Error, fmt};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// An opaque string of 1 through 128 Unicode scalar values.
///
/// Source: `docs/d2/v2/schemas/common.schema.json#/$defs/OpaqueId`.
/// The string is preserved exactly: whitespace and normalization are not changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpaqueId(String);

impl OpaqueId {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_string(self) -> String {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpaqueIdError {
    Empty,
    TooLong,
}

impl fmt::Display for OpaqueIdError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => formatter.write_str("opaque ID must not be empty"),
            Self::TooLong => {
                formatter.write_str("opaque ID must not exceed 128 Unicode scalar values")
            }
        }
    }
}

impl Error for OpaqueIdError {}

impl TryFrom<String> for OpaqueId {
    type Error = OpaqueIdError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        match value.chars().take(129).count() {
            0 => Err(OpaqueIdError::Empty),
            129 => Err(OpaqueIdError::TooLong),
            _ => Ok(Self(value)),
        }
    }
}

impl Serialize for OpaqueId {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for OpaqueId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Self::try_from(value).map_err(serde::de::Error::custom)
    }
}

mod positive_integer;

pub use positive_integer::{PositiveInteger, PositiveIntegerError};

pub mod release_manifest;

pub mod installed_release_context;

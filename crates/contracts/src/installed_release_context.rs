//! Provisioned installed-verifier input data, not proof of trusted provisioning.
//! The OS adapter must establish custody and freshness before using these fields.

use std::{collections::BTreeSet, fmt};

use serde::{Deserialize, Deserializer, de::Error};

use crate::{OpaqueId, PositiveInteger};

#[derive(Clone)]
pub struct InstalledReleaseContext {
    pub release_root: String,
    pub release_root_dev: u64,
    pub release_root_ino: u64,
    pub registry_path: String,
    pub registry_sha256: String,
    pub registry_version: PositiveInteger,
    pub deployment_id: String,
    pub release_id: String,
    pub channel: String,
    pub source_commit: String,
    pub source_tree: String,
    pub from_schema: u64,
    pub migrations: Vec<ProvisionedMigration>,
    pub authoritative_utc: String,
    pub authoritative_until_utc: String,
}

#[derive(Clone)]
pub struct ProvisionedMigration {
    pub path: String,
    pub transactional: bool,
}

impl fmt::Debug for InstalledReleaseContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("InstalledReleaseContext([redacted])")
    }
}
impl fmt::Debug for ProvisionedMigration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ProvisionedMigration([redacted])")
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireMigration {
    path: String,
    transactional: bool,
}

impl<'de> Deserialize<'de> for ProvisionedMigration {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = map_only::<D, WireMigration>(deserializer)
            .map_err(|_| D::Error::custom("invalid provisioned migration"))?;
        if !relative_path(&wire.path) {
            return Err(D::Error::custom("invalid provisioned migration"));
        }
        Ok(Self {
            path: wire.path,
            transactional: wire.transactional,
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireContext {
    release_root: String,
    release_root_dev: u64,
    release_root_ino: u64,
    registry_path: String,
    registry_sha256: String,
    #[serde(deserialize_with = "positive_integer")]
    registry_version: PositiveInteger,
    deployment_id: String,
    release_id: String,
    channel: String,
    source_commit: String,
    source_tree: String,
    from_schema: u64,
    migrations: Vec<ProvisionedMigration>,
    authoritative_utc: String,
    authoritative_until_utc: String,
}

impl<'de> Deserialize<'de> for InstalledReleaseContext {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // Redact even serde's type/unknown/duplicate diagnostics: caller input
        // values and paths must not be carried into an installed-verifier error.
        let w = map_only::<D, WireContext>(deserializer)
            .map_err(|_| D::Error::custom("invalid installed release context"))?;
        let valid = absolute_path(&w.release_root)
            && absolute_path(&w.registry_path)
            && hex(&w.registry_sha256, 64)
            && opaque(&w.deployment_id)
            && opaque(&w.release_id)
            && opaque(&w.channel)
            && hex(&w.source_commit, 40)
            && hex(&w.source_tree, 40)
            && w.from_schema <= 9_007_199_254_740_991
            && utc(&w.authoritative_utc)
            && utc(&w.authoritative_until_utc);
        let unique: BTreeSet<_> = w.migrations.iter().map(|m| m.path.as_str()).collect();
        if !valid || unique.len() != w.migrations.len() {
            return Err(D::Error::custom("invalid installed release context"));
        }
        Ok(Self {
            release_root: w.release_root,
            release_root_dev: w.release_root_dev,
            release_root_ino: w.release_root_ino,
            registry_path: w.registry_path,
            registry_sha256: w.registry_sha256,
            registry_version: w.registry_version,
            deployment_id: w.deployment_id,
            release_id: w.release_id,
            channel: w.channel,
            source_commit: w.source_commit,
            source_tree: w.source_tree,
            from_schema: w.from_schema,
            migrations: w.migrations,
            authoritative_utc: w.authoritative_utc,
            authoritative_until_utc: w.authoritative_until_utc,
        })
    }
}

fn opaque(value: &str) -> bool {
    OpaqueId::try_from(value.to_owned()).is_ok()
}
fn hex(value: &str, len: usize) -> bool {
    value.len() == len
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn relative_path(value: &str) -> bool {
    !value.is_empty()
        && !value.contains('\\')
        && !value.chars().any(char::is_control)
        && value
            .split('/')
            .all(|p| !p.is_empty() && p != "." && p != "..")
}
fn absolute_path(value: &str) -> bool {
    value == "/" || value.strip_prefix('/').is_some_and(relative_path)
}
fn utc(value: &str) -> bool {
    value.ends_with('Z') && crate::release_manifest::datetime(value)
}

// Request a map explicitly: derived structs alone also accept positional sequences.
// Forward the original MapAccess, retaining serde's decoded duplicate-key checks.
fn map_only<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct Object<T>(std::marker::PhantomData<T>);
    impl<'de, T: Deserialize<'de>> serde::de::Visitor<'de> for Object<T> {
        type Value = T;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("an object")
        }
        fn visit_map<M: serde::de::MapAccess<'de>>(self, map: M) -> Result<T, M::Error> {
            T::deserialize(serde::de::value::MapAccessDeserializer::new(map))
        }
    }
    deserializer.deserialize_map(Object(std::marker::PhantomData))
}

fn positive_integer<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<PositiveInteger, D::Error> {
    // Capture the JSON token before any binary64 conversion or exponent expansion.
    let raw = Box::<serde_json::value::RawValue>::deserialize(deserializer)?;
    raw.get().parse().map_err(D::Error::custom)
}

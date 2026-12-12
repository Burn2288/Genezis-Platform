//! Detached authorization verification over caller-supplied bytes and trust.
//! No provisioning, files, clock acquisition, network, artifact verification or startup.
mod time;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::{Signature, VerifyingKey};
use genezis_contracts::PositiveInteger;
use serde::Deserialize;
use serde_json::value::RawValue;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};
use time::UtcTime;

const MAX_SIGNED_INTEGER: u64 = 9_007_199_254_740_991;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VerificationError {
    MissingRegistry,
    MissingExpected,
    UncertainTime,
    InvalidTime,
    InvalidDocument,
    InvalidRegistry,
    ContextMismatch,
    RegistryVersionTooOld,
    UnknownIssuer,
    KeyNotCurrent,
    ScopeMismatch,
    AuthorizationNotCurrent,
    InvalidSignature,
}
impl fmt::Display for VerificationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "RELEASE_INVALID:{self:?}")
    }
}
impl std::error::Error for VerificationError {}

/// Trusted facts are supplied separately from the signed, untrusted document.
#[derive(Clone, Copy)]
pub struct ExpectedRelease<'a> {
    pub deployment_id: &'a str,
    pub channel: &'a str,
    pub release_id: &'a str,
    pub source_commit: &'a str,
    pub source_tree: &'a str,
    pub release_manifest_sha256: &'a str,
    pub migration_plan_sha256: &'a str,
    pub phase0_checksum: &'a str,
    pub migration_from: u64,
    pub migration_target: u64,
}
#[derive(Clone, Copy)]
pub enum TrustedTime<'a> {
    KnownUtc(&'a str),
    Uncertain,
}

/// Opaque result only. Cannot be deserialized or constructed by a caller.
/// This is not an artifact/readiness result or a transferable authority bearer.
pub struct VerifiedReleaseAuthorization {
    key_not_before: UtcTime,
    key_expires_at: UtcTime,
    issued_at: UtcTime,
    expires_at: UtcTime,
}
impl fmt::Debug for VerifiedReleaseAuthorization {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VerifiedReleaseAuthorization")
            .field("_private", &())
            .finish()
    }
}
impl VerifiedReleaseAuthorization {
    /// Recheck only intervals proven by successful verification against the pinned
    /// registry. The caller must separately preserve current registry custody;
    /// this does not acquire time or discover subsequent revocation updates.
    pub(crate) fn recheck_at(&self, time: TrustedTime<'_>) -> Result<(), VerificationError> {
        use VerificationError::*;
        let now = match time {
            TrustedTime::KnownUtc(value) => UtcTime::parse(value).ok_or(InvalidTime)?,
            TrustedTime::Uncertain => return Err(UncertainTime),
        };
        if now < self.issued_at || now >= self.expires_at {
            return Err(AuthorizationNotCurrent);
        }
        if now < self.key_not_before || now >= self.key_expires_at {
            return Err(KeyNotCurrent);
        }
        Ok(())
    }
}

pub struct TrustedIssuerRegistry {
    version: PositiveInteger,
    entries: BTreeMap<(String, String), Issuer>,
}
impl fmt::Debug for TrustedIssuerRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TrustedIssuerRegistry([redacted])")
    }
}
struct Issuer {
    key: VerifyingKey,
    scopes: BTreeSet<String>,
    not_before: UtcTime,
    expires_at: UtcTime,
    revoked: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RegistryJson {
    version: Box<RawValue>,
    issuers: Vec<Box<RawValue>>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IssuerJson {
    issuer_id: String,
    key_id: String,
    algorithm: String,
    public_key: String,
    scopes: Vec<String>,
    not_before: String,
    expires_at: String,
    revoked: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AuthorizationJson {
    version: Box<RawValue>,
    issuer_id: String,
    key_id: String,
    trust_registry_version: Box<RawValue>,
    deployment_id: String,
    release_id: String,
    source_tree: String,
    release_manifest_sha256: String,
    migration_from: Box<RawValue>,
    migration_target: Box<RawValue>,
    migration_plan_sha256: String,
    phase0_checksum: String,
    issued_at: String,
    expires_at: String,
    signature: String,
    record_type: String,
    authorization_id: String,
    source_commit: String,
    channel: String,
}
fn json_object(bytes: &[u8]) -> bool {
    bytes.iter().find(|b| !b" \r\n\t".contains(b)) == Some(&b'{')
}
fn opaque(s: &str) -> bool {
    (1..=128).contains(&s.chars().count())
}
fn hex(s: &str, n: usize) -> bool {
    s.len() == n
        && s.bytes()
            .all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f'))
}
fn decode<const N: usize>(s: &str) -> Option<[u8; N]> {
    if s.len() != (N * 8).div_ceil(6)
        || !s
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
    {
        return None;
    }
    let decoded = URL_SAFE_NO_PAD.decode(s).ok()?;
    if URL_SAFE_NO_PAD.encode(&decoded) != s {
        return None;
    }
    decoded.try_into().ok()
}
fn signed_integer(raw: &RawValue, minimum: u64) -> Option<u64> {
    let token = raw.get();
    if token.is_empty()
        || !token.bytes().all(|c| c.is_ascii_digit())
        || (token.len() > 1 && token.starts_with('0'))
    {
        return None;
    }
    let value = token.parse::<u64>().ok()?;
    (value >= minimum && value <= MAX_SIGNED_INTEGER).then_some(value)
}
impl TrustedIssuerRegistry {
    /// Exact current revision, without imposing the signed integer ceiling.
    pub(crate) fn version(&self) -> &PositiveInteger {
        &self.version
    }

    /// Caller must independently provision/approve these bytes. This validates
    /// representation and key metadata; it does NOT authenticate its own root.
    pub fn from_trusted_json(document: &[u8]) -> Result<Self, VerificationError> {
        use VerificationError::InvalidRegistry;
        if !json_object(document) {
            return Err(InvalidRegistry);
        }
        let parsed: RegistryJson = serde_json::from_slice(document).map_err(|_| InvalidRegistry)?;
        let version = parsed
            .version
            .get()
            .parse::<PositiveInteger>()
            .map_err(|_| InvalidRegistry)?;
        if !(1..=1024).contains(&parsed.issuers.len()) {
            return Err(InvalidRegistry);
        }
        let mut entries = BTreeMap::new();
        let mut issuer_ids = BTreeSet::new();
        let mut key_ids = BTreeSet::new();
        for raw_entry in parsed.issuers {
            if !json_object(raw_entry.get().as_bytes()) {
                return Err(InvalidRegistry);
            }
            let entry: IssuerJson =
                serde_json::from_str(raw_entry.get()).map_err(|_| InvalidRegistry)?;
            if !opaque(&entry.issuer_id)
                || !opaque(&entry.key_id)
                || entry.algorithm != "Ed25519"
                || !(1..=64).contains(&entry.scopes.len())
            {
                return Err(InvalidRegistry);
            }
            if !issuer_ids.insert(entry.issuer_id.clone()) || !key_ids.insert(entry.key_id.clone())
            {
                return Err(InvalidRegistry);
            }
            let mut scopes = BTreeSet::new();
            for scope in entry.scopes {
                if !opaque(&scope) || !scopes.insert(scope) {
                    return Err(InvalidRegistry);
                }
            }
            let bytes = decode::<32>(&entry.public_key).ok_or(InvalidRegistry)?;
            let key = VerifyingKey::from_bytes(&bytes).map_err(|_| InvalidRegistry)?;
            if key.is_weak() {
                return Err(InvalidRegistry);
            }
            let not_before = UtcTime::parse(&entry.not_before).ok_or(InvalidRegistry)?;
            let expires_at = UtcTime::parse(&entry.expires_at).ok_or(InvalidRegistry)?;
            if not_before >= expires_at {
                return Err(InvalidRegistry);
            }
            if entries
                .insert(
                    (entry.issuer_id, entry.key_id),
                    Issuer {
                        key,
                        scopes,
                        not_before,
                        expires_at,
                        revoked: entry.revoked,
                    },
                )
                .is_some()
            {
                return Err(InvalidRegistry);
            }
        }
        Ok(Self { version, entries })
    }
}

pub fn verify(
    document: &[u8],
    registry: Option<&TrustedIssuerRegistry>,
    expected: Option<&ExpectedRelease<'_>>,
    now: TrustedTime<'_>,
) -> Result<VerifiedReleaseAuthorization, VerificationError> {
    use VerificationError::*;
    let registry = registry.ok_or(MissingRegistry)?;
    let expected = expected.ok_or(MissingExpected)?;
    let now = match now {
        TrustedTime::Uncertain => return Err(UncertainTime),
        TrustedTime::KnownUtc(value) => UtcTime::parse(value).ok_or(InvalidTime)?,
    };
    if !json_object(document) {
        return Err(InvalidDocument);
    }
    let parsed: AuthorizationJson =
        serde_json::from_slice(document).map_err(|_| InvalidDocument)?;
    if signed_integer(&parsed.version, 1) != Some(1)
        || parsed.record_type != "ReleaseAuthorization"
        || [
            &parsed.issuer_id,
            &parsed.key_id,
            &parsed.deployment_id,
            &parsed.release_id,
            &parsed.authorization_id,
            &parsed.channel,
        ]
        .into_iter()
        .any(|s| !opaque(s))
        || !hex(&parsed.source_commit, 40)
        || !hex(&parsed.source_tree, 40)
        || [
            &parsed.release_manifest_sha256,
            &parsed.migration_plan_sha256,
            &parsed.phase0_checksum,
        ]
        .into_iter()
        .any(|s| !hex(s, 64))
    {
        return Err(InvalidDocument);
    }
    let requirement = signed_integer(&parsed.trust_registry_version, 1).ok_or(InvalidDocument)?;
    let from = signed_integer(&parsed.migration_from, 0).ok_or(InvalidDocument)?;
    let target = signed_integer(&parsed.migration_target, 1).ok_or(InvalidDocument)?;
    let issued = UtcTime::parse(&parsed.issued_at).ok_or(InvalidDocument)?;
    let expires = UtcTime::parse(&parsed.expires_at).ok_or(InvalidDocument)?;
    // A dedicated signed id never falls back to the ordinary short-window path.
    let continuous = parsed.authorization_id == "ft-operator-continuous-v1";
    let days = if continuous {
        if !cfg!(feature = "ft-continuous")
            || parsed.channel != "ft-operator-v1"
            || parsed.issuer_id != "ft-operator-release"
            || std::env::var("GENEZIS_FT_PROFILE").as_deref() != Ok("operator-v1")
        {
            return Err(InvalidDocument);
        }
        30
    } else {
        7
    };
    if expires <= issued || expires > issued.plus_seconds(days * 86400).ok_or(InvalidDocument)? {
        return Err(InvalidDocument);
    }
    if issued > now || now >= expires {
        return Err(AuthorizationNotCurrent);
    }
    if parsed.deployment_id != expected.deployment_id
        || parsed.channel != expected.channel
        || parsed.release_id != expected.release_id
        || parsed.source_commit != expected.source_commit
        || parsed.source_tree != expected.source_tree
        || parsed.release_manifest_sha256 != expected.release_manifest_sha256
        || parsed.migration_plan_sha256 != expected.migration_plan_sha256
        || parsed.phase0_checksum != expected.phase0_checksum
        || from != expected.migration_from
        || target != expected.migration_target
    {
        return Err(ContextMismatch);
    }
    if !registry.version.is_at_least_u64(requirement) {
        return Err(RegistryVersionTooOld);
    }
    let issuer = registry
        .entries
        .get(&(parsed.issuer_id, parsed.key_id))
        .ok_or(UnknownIssuer)?;
    if continuous
        && issuer.expires_at > issuer.not_before.plus_seconds(30 * 86400).ok_or(InvalidRegistry)?
    {
        return Err(InvalidRegistry);
    }
    if issuer.revoked || now < issuer.not_before || now >= issuer.expires_at {
        return Err(KeyNotCurrent);
    }
    let deployment_scope = format!(
        "deployment-sha256:{:x}",
        Sha256::digest(expected.deployment_id.as_bytes())
    );
    let channel_scope = format!(
        "release-channel-sha256:{:x}",
        Sha256::digest(expected.channel.as_bytes())
    );
    if !issuer.scopes.contains("ReleaseSigner")
        || !issuer.scopes.contains(&deployment_scope)
        || !issuer.scopes.contains(&channel_scope)
    {
        return Err(ScopeMismatch);
    }
    let signature =
        Signature::from_bytes(&decode::<64>(&parsed.signature).ok_or(InvalidSignature)?);
    // Typed closed parsing above rejects duplicates/unknowns and validates every
    // raw signed numeric token before conversion to canonical JSON.
    let mut value: serde_json::Value =
        serde_json::from_slice(document).map_err(|_| InvalidDocument)?;
    value
        .as_object_mut()
        .ok_or(InvalidDocument)?
        .remove("signature");
    let message = serde_json_canonicalizer::to_vec(&value).map_err(|_| InvalidDocument)?;
    issuer
        .key
        .verify_strict(&message, &signature)
        .map_err(|_| InvalidSignature)?;
    // Construct evidence only after every authority and cryptographic check.
    Ok(VerifiedReleaseAuthorization {
        key_not_before: issuer.not_before.clone(),
        key_expires_at: issuer.expires_at.clone(),
        issued_at: issued,
        expires_at: expires,
    })
}

#[cfg(test)]
mod tests;

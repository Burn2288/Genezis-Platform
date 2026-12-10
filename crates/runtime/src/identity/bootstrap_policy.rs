//! B08-R2: closed deployment policy, current registries and mounted key custody.
//! Raw JSON never constructs a validated snapshot. Reload before protected use;
//! no membership, client role, WebApp cookie or configured Telegram ID is authority.
use crate::secret_resolver::{SecretRef, SecretResolver, SecretValue};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::DateTime;
use ed25519_dalek::{SigningKey, VerifyingKey};
use genezis_contracts::PositiveInteger;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

pub(crate) const MAX_SAFE_INTEGER: u64 = 9_007_199_254_740_991;
pub(crate) const TELEGRAM_ISSUER: &str = "https://oauth.telegram.org";
pub(crate) const TELEGRAM_JWKS: &str = "https://oauth.telegram.org/.well-known/jwks.json";
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BootstrapInputError {
    Invalid,
    Unavailable,
    Stale,
    Denied,
}
pub(crate) type Result<T> = std::result::Result<T, BootstrapInputError>;

/// Supplied only from the current approved static deployment configuration.
pub(crate) struct BootstrapPolicyRefs {
    pub(crate) policy_ref: String,
    pub(crate) policy_sha256: String,
    pub(crate) issuer_registry_sha256: String,
    pub(crate) reviewer_registry_sha256: String,
    pub(crate) deployment_id: String,
    pub(crate) bootstrap_audience: String,
    pub(crate) origin: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PolicyDocument {
    pub(crate) version: u64,
    pub(crate) deployment_id: String,
    pub(crate) bootstrap_audience: String,
    pub(crate) origin: String,
    pub(crate) client_id: String,
    pub(crate) identity_bot_id: String,
    pub(crate) provider_issuer: String,
    pub(crate) jwks_uri: String,
    pub(crate) jwt_algorithm: String,
    pub(crate) provider_scopes: Vec<String>,
    pub(crate) context_seconds: u64,
    pub(crate) jwt_max_age_seconds: u64,
    pub(crate) jwks_cache_seconds: u64,
    pub(crate) signing_issuer_id: String,
    pub(crate) signing_key_id: String,
    pub(crate) signing_key_version: u64,
    pub(crate) signing_key_ref: String,
    pub(crate) mac_key_ref: String,
    pub(crate) mac_key_version: u64,
    pub(crate) trusted_issuer_registry_ref: String,
    pub(crate) not_before: String,
    pub(crate) expires_at: String,
    pub(crate) nomination_signing_issuer_id: String,
    pub(crate) nomination_signing_key_id: String,
    pub(crate) nomination_signing_key_version: u64,
    pub(crate) nomination_signing_key_ref: String,
    pub(crate) trusted_reviewer_registry_ref: String,
    pub(crate) nomination_authorization: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IssuerRegistry {
    version: u64,
    issuers: Vec<IssuerEntry>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct IssuerEntry {
    pub(crate) issuer_id: String,
    pub(crate) key_id: String,
    pub(crate) algorithm: String,
    pub(crate) public_key: String,
    pub(crate) scopes: Vec<String>,
    pub(crate) not_before: String,
    pub(crate) expires_at: String,
    pub(crate) revoked: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReviewerRegistry {
    version: u64,
    reviewers: Vec<ReviewerEntry>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReviewerEntry {
    pub(crate) reviewer_id: String,
    pub(crate) identity_ref: String,
    pub(crate) scopes: Vec<String>,
    pub(crate) roles: Vec<String>,
    pub(crate) not_before: String,
    pub(crate) expires_at: String,
    pub(crate) revoked: bool,
}
/// Nonserde, no public fields or raw-document constructor. SecretValue redacts
/// its Debug and only lends bytes to the existing crypto implementations.
pub(crate) struct BootstrapPolicy {
    document: PolicyDocument,
    issuers: IssuerRegistry,
    reviewers: ReviewerRegistry,
    policy_sha256: String,
    issuer_sha256: String,
    reviewer_sha256: String,
    fingerprint: String,
    signing_key: SecretValue,
    nomination_key: SecretValue,
    mac_key: SecretValue,
}
impl std::fmt::Debug for BootstrapPolicy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("BootstrapPolicy([validated private snapshot])")
    }
}
impl BootstrapPolicy {
    pub(crate) fn document(&self) -> &PolicyDocument {
        &self.document
    }
    pub(crate) fn policy_sha256(&self) -> &str {
        &self.policy_sha256
    }
    pub(crate) fn issuer_registry_sha256(&self) -> &str {
        &self.issuer_sha256
    }
    pub(crate) fn reviewer_registry_sha256(&self) -> &str {
        &self.reviewer_sha256
    }
    pub(crate) fn fingerprint(&self) -> &str {
        &self.fingerprint
    }
    pub(crate) fn issuer_registry_version(&self) -> u64 {
        self.issuers.version
    }
    pub(crate) fn reviewer_registry_version(&self) -> u64 {
        self.reviewers.version
    }
}

/// Duplicate keys are rejected at EVERY depth before typed closed deserialization.
/// The result is raw data, never a validated policy or verified provider assertion.
pub(crate) fn strict_json<T: serde::de::DeserializeOwned>(bytes: &[u8], max: usize) -> Result<T> {
    if bytes.is_empty() || bytes.len() > max {
        return Err(BootstrapInputError::Invalid);
    }
    struct Unique(serde_json::Value);
    impl<'de> Deserialize<'de> for Unique {
        fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
            struct Visitor;
            impl<'de> serde::de::Visitor<'de> for Visitor {
                type Value = Unique;
                fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                    f.write_str("bounded JSON without duplicate keys")
                }
                fn visit_map<A: serde::de::MapAccess<'de>>(
                    self,
                    mut a: A,
                ) -> std::result::Result<Unique, A::Error> {
                    let mut m = serde_json::Map::new();
                    while let Some(k) = a.next_key::<String>()? {
                        if m.contains_key(&k) {
                            return Err(serde::de::Error::custom("duplicate key"));
                        }
                        m.insert(k, a.next_value::<Unique>()?.0);
                    }
                    Ok(Unique(serde_json::Value::Object(m)))
                }
                fn visit_seq<A: serde::de::SeqAccess<'de>>(
                    self,
                    mut a: A,
                ) -> std::result::Result<Unique, A::Error> {
                    let mut v = Vec::new();
                    while let Some(x) = a.next_element::<Unique>()? {
                        v.push(x.0);
                    }
                    Ok(Unique(serde_json::Value::Array(v)))
                }
                fn visit_bool<E: serde::de::Error>(
                    self,
                    v: bool,
                ) -> std::result::Result<Unique, E> {
                    Ok(Unique(v.into()))
                }
                fn visit_i64<E: serde::de::Error>(self, v: i64) -> std::result::Result<Unique, E> {
                    Ok(Unique(v.into()))
                }
                fn visit_u64<E: serde::de::Error>(self, v: u64) -> std::result::Result<Unique, E> {
                    Ok(Unique(v.into()))
                }
                fn visit_f64<E: serde::de::Error>(self, v: f64) -> std::result::Result<Unique, E> {
                    serde_json::Number::from_f64(v)
                        .map(|n| Unique(n.into()))
                        .ok_or_else(|| E::custom("number"))
                }
                fn visit_str<E: serde::de::Error>(self, v: &str) -> std::result::Result<Unique, E> {
                    Ok(Unique(v.into()))
                }
                fn visit_string<E: serde::de::Error>(
                    self,
                    v: String,
                ) -> std::result::Result<Unique, E> {
                    Ok(Unique(v.into()))
                }
                fn visit_unit<E: serde::de::Error>(self) -> std::result::Result<Unique, E> {
                    Ok(Unique(serde_json::Value::Null))
                }
            }
            d.deserialize_any(Visitor)
        }
    }
    let raw: Unique = serde_json::from_slice(bytes).map_err(|_| BootstrapInputError::Invalid)?;
    serde_json::from_value(raw.0).map_err(|_| BootstrapInputError::Invalid)
}
pub(crate) fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub(crate) fn canonical_digest<T: Serialize>(value: &T) -> Result<String> {
    serde_json_canonicalizer::to_vec(value)
        .map(|v| sha256(&v))
        .map_err(|_| BootstrapInputError::Invalid)
}

pub(crate) fn positive(value: u64) -> Result<()> {
    if value == 0 || value > MAX_SAFE_INTEGER {
        Err(BootstrapInputError::Invalid)
    } else {
        Ok(())
    }
}
fn opaque(value: &str) -> Result<()> {
    if value.is_empty() || value.chars().count() > 128 {
        Err(BootstrapInputError::Invalid)
    } else {
        Ok(())
    }
}
fn decimal(value: &str) -> Result<()> {
    if value.len() > 20
        || !matches!(value.as_bytes().first(), Some(b'1'..=b'9'))
        || !value.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(BootstrapInputError::Invalid);
    }
    Ok(())
}
fn hex_digest(value: &str) -> Result<()> {
    if value.len() != 64
        || !value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(BootstrapInputError::Invalid);
    }
    Ok(())
}
pub(crate) fn utc(value: &str) -> Result<i64> {
    if value.len() > 40 || !value.ends_with('Z') {
        return Err(BootstrapInputError::Invalid);
    }
    let t = DateTime::parse_from_rfc3339(value).map_err(|_| BootstrapInputError::Invalid)?;
    if t.timestamp() < 0 {
        return Err(BootstrapInputError::Invalid);
    }
    Ok(t.timestamp())
}
fn window(start: &str, end: &str, now: i64) -> Result<()> {
    if now < utc(start)? || now >= utc(end)? {
        return Err(BootstrapInputError::Stale);
    }
    Ok(())
}
fn strings(values: &[String], max: usize) -> Result<()> {
    if values.is_empty() || values.len() > max {
        return Err(BootstrapInputError::Invalid);
    }
    let mut seen = BTreeSet::new();
    for value in values {
        opaque(value)?;
        if !seen.insert(value) {
            return Err(BootstrapInputError::Invalid);
        }
    }
    Ok(())
}
fn reference(value: &str) -> Result<SecretRef> {
    if value.len() > 256 {
        return Err(BootstrapInputError::Invalid);
    }
    SecretRef::parse(value).map_err(|_| BootstrapInputError::Invalid)
}
fn read(
    resolver: &mut SecretResolver,
    epoch: &PositiveInteger,
    reference_value: &str,
) -> Result<SecretValue> {
    resolver
        .resolve(&reference(reference_value)?, epoch)
        .map_err(|_| BootstrapInputError::Unavailable)
}
fn pinned<T: serde::de::DeserializeOwned>(secret: &SecretValue, expected: &str) -> Result<T> {
    hex_digest(expected)?;
    secret.expose(|value| {
        if sha256(value.as_bytes()) != expected {
            return Err(BootstrapInputError::Stale);
        }
        strict_json(value.as_bytes(), 262_144)
    })
}
fn decode32(value: &str) -> Result<[u8; 32]> {
    let bytes = URL_SAFE_NO_PAD
        .decode(value)
        .map_err(|_| BootstrapInputError::Invalid)?;
    let key: [u8; 32] = bytes.try_into().map_err(|_| BootstrapInputError::Invalid)?;
    if URL_SAFE_NO_PAD.encode(key) != value {
        return Err(BootstrapInputError::Invalid);
    }
    Ok(key)
}
impl BootstrapPolicy {
    pub(crate) fn load(
        resolver: &mut SecretResolver,
        authority_epoch: &PositiveInteger,
        refs: &BootstrapPolicyRefs,
        now: i64,
    ) -> Result<Self> {
        let raw = read(resolver, authority_epoch, &refs.policy_ref)?;
        let document: PolicyDocument = pinned(&raw, &refs.policy_sha256)?;
        let raw_issuers = read(
            resolver,
            authority_epoch,
            &document.trusted_issuer_registry_ref,
        )?;
        let issuers: IssuerRegistry = pinned(&raw_issuers, &refs.issuer_registry_sha256)?;
        let raw_reviewers = read(
            resolver,
            authority_epoch,
            &document.trusted_reviewer_registry_ref,
        )?;
        let reviewers: ReviewerRegistry = pinned(&raw_reviewers, &refs.reviewer_registry_sha256)?;
        let signing_key = read(resolver, authority_epoch, &document.signing_key_ref)?;
        let nomination_key = read(
            resolver,
            authority_epoch,
            &document.nomination_signing_key_ref,
        )?;
        let mac_key = read(resolver, authority_epoch, &document.mac_key_ref)?;
        let mac_digest = mac_key.expose(|value| sha256(value.as_bytes()));
        let fingerprint = canonical_digest(&(
            &refs.policy_sha256,
            &refs.issuer_registry_sha256,
            &refs.reviewer_registry_sha256,
            &mac_digest,
        ))?;
        let value = Self {
            document,
            issuers,
            reviewers,
            policy_sha256: refs.policy_sha256.clone(),
            issuer_sha256: refs.issuer_registry_sha256.clone(),
            reviewer_sha256: refs.reviewer_registry_sha256.clone(),
            fingerprint,
            signing_key,
            nomination_key,
            mac_key,
        };
        value.validate(refs, now)?;
        Ok(value)
    }
    fn validate(&self, refs: &BootstrapPolicyRefs, now: i64) -> Result<()> {
        let p = &self.document;
        for v in [
            p.version,
            p.signing_key_version,
            p.mac_key_version,
            p.nomination_signing_key_version,
            self.issuers.version,
            self.reviewers.version,
        ] {
            positive(v)?;
        }
        for v in [
            &p.deployment_id,
            &p.bootstrap_audience,
            &p.signing_issuer_id,
            &p.signing_key_id,
            &p.nomination_signing_issuer_id,
            &p.nomination_signing_key_id,
        ] {
            opaque(v)?;
        }
        decimal(&p.client_id)?;
        decimal(&p.identity_bot_id)?;
        let origin = url::Url::parse(&p.origin).map_err(|_| BootstrapInputError::Invalid)?;
        if origin.scheme() != "https"
            || p.origin.len() > 2048
            || origin.origin().ascii_serialization() != p.origin
            || p.deployment_id != refs.deployment_id
            || p.bootstrap_audience != refs.bootstrap_audience
            || p.origin != refs.origin
            || p.provider_issuer != TELEGRAM_ISSUER
            || p.jwks_uri != TELEGRAM_JWKS
            || p.jwt_algorithm != "RS256"
            || p.provider_scopes != ["profile"]
            || p.context_seconds != 300
            || p.jwt_max_age_seconds != 300
            || p.jwks_cache_seconds != 60
            || p.nomination_authorization != "CURRENT_SCOPED_INSTALLED_NOMINATION_ISSUER"
        {
            return Err(BootstrapInputError::Invalid);
        }
        for (r, v) in [
            (&p.signing_key_ref, p.signing_key_version),
            (
                &p.nomination_signing_key_ref,
                p.nomination_signing_key_version,
            ),
            (&p.mac_key_ref, p.mac_key_version),
        ] {
            if reference(r)?.version()
                != &v
                    .to_string()
                    .parse::<PositiveInteger>()
                    .map_err(|_| BootstrapInputError::Invalid)?
            {
                return Err(BootstrapInputError::Invalid);
            }
        }
        window(&p.not_before, &p.expires_at, now)?;
        if self.issuers.issuers.is_empty()
            || self.issuers.issuers.len() > 1024
            || self.reviewers.reviewers.is_empty()
            || self.reviewers.reviewers.len() > 1024
        {
            return Err(BootstrapInputError::Invalid);
        }
        let mut ids = BTreeSet::new();
        for issuer in &self.issuers.issuers {
            opaque(&issuer.issuer_id)?;
            opaque(&issuer.key_id)?;
            strings(&issuer.scopes, 64)?;
            if issuer.algorithm != "Ed25519"
                || !ids.insert((&issuer.issuer_id, &issuer.key_id))
                || utc(&issuer.not_before)? >= utc(&issuer.expires_at)?
            {
                return Err(BootstrapInputError::Invalid);
            }
            VerifyingKey::from_bytes(&decode32(&issuer.public_key)?)
                .map_err(|_| BootstrapInputError::Invalid)?;
        }
        let mut ids = BTreeSet::new();
        let mut identity_refs = BTreeSet::new();
        for reviewer in &self.reviewers.reviewers {
            opaque(&reviewer.reviewer_id)?;
            opaque(&reviewer.identity_ref)?;
            strings(&reviewer.scopes, 64)?;
            strings(&reviewer.roles, 3)?;
            if reviewer.roles.iter().any(|r| {
                !matches!(
                    r.as_str(),
                    "Approver" | "RecoveryReviewer" | "ConfigApprover"
                )
            }) || !ids.insert(&reviewer.reviewer_id)
                || !identity_refs.insert(&reviewer.identity_ref)
                || utc(&reviewer.not_before)? >= utc(&reviewer.expires_at)?
            {
                return Err(BootstrapInputError::Invalid);
            }
        }
        self.with_signing_key(false, now, |_| ())?;
        self.with_signing_key(true, now, |_| ())?;
        self.with_mac_key(|_| ())?;
        Ok(())
    }
    pub(crate) fn ensure_valid_at(&self, now: i64) -> Result<()> {
        window(&self.document.not_before, &self.document.expires_at, now)?;
        self.signing_issuer(false, now)?;
        self.signing_issuer(true, now)?;
        Ok(())
    }
    /// Both snapshots MUST be loaded from current approved refs, not archived DB
    /// JSON. Exact digest/version changes deny previous work instead of resigning.
    pub(crate) fn ensure_current(&self, current: &Self, now: i64) -> Result<()> {
        self.ensure_valid_at(now)?;
        current.ensure_valid_at(now)?;
        if self.fingerprint != current.fingerprint {
            return Err(BootstrapInputError::Stale);
        }
        Ok(())
    }
    fn scoped(&self, scopes: &[String], role: &str) -> bool {
        [
            role.to_owned(),
            format!(
                "deployment-sha256:{}",
                sha256(self.document.deployment_id.as_bytes())
            ),
            format!(
                "audience-sha256:{}",
                sha256(self.document.bootstrap_audience.as_bytes())
            ),
        ]
        .iter()
        .all(|s| scopes.contains(s))
    }
    pub(crate) fn signing_issuer(&self, nomination: bool, now: i64) -> Result<&IssuerEntry> {
        window(&self.document.not_before, &self.document.expires_at, now)?;
        let p = &self.document;
        let (id, key, role) = if nomination {
            (
                &p.nomination_signing_issuer_id,
                &p.nomination_signing_key_id,
                "BootstrapNominationIssuer",
            )
        } else {
            (
                &p.signing_issuer_id,
                &p.signing_key_id,
                "BootstrapAssertionVerifier",
            )
        };
        let issuer = self
            .issuers
            .issuers
            .iter()
            .find(|i| &i.issuer_id == id && &i.key_id == key)
            .ok_or(BootstrapInputError::Denied)?;
        if issuer.revoked || !self.scoped(&issuer.scopes, role) {
            return Err(BootstrapInputError::Denied);
        }
        window(&issuer.not_before, &issuer.expires_at, now)?;
        Ok(issuer)
    }
    pub(crate) fn with_signing_key<T>(
        &self,
        nomination: bool,
        now: i64,
        use_key: impl FnOnce(&SigningKey) -> T,
    ) -> Result<T> {
        let issuer = self.signing_issuer(nomination, now)?;
        let value = if nomination {
            &self.nomination_key
        } else {
            &self.signing_key
        };
        value.expose(|raw| {
            let key = SigningKey::from_bytes(&decode32(raw)?);
            if URL_SAFE_NO_PAD.encode(key.verifying_key().as_bytes()) != issuer.public_key {
                return Err(BootstrapInputError::Denied);
            }
            Ok(use_key(&key))
        })
    }
    pub(crate) fn with_mac_key<T>(&self, use_key: impl FnOnce(&[u8; 32]) -> T) -> Result<T> {
        self.mac_key.expose(|raw| Ok(use_key(&decode32(raw)?)))
    }
    pub(crate) fn eligible_reviewer(
        &self,
        nominee_identity: &str,
        now: i64,
    ) -> Result<&ReviewerEntry> {
        self.ensure_valid_at(now)?;
        self.reviewers
            .reviewers
            .iter()
            .filter(|r| self.reviewer_current(r, nominee_identity, now).is_ok())
            .min_by(|a, b| a.reviewer_id.cmp(&b.reviewer_id))
            .ok_or(BootstrapInputError::Denied)
    }
    pub(crate) fn reviewer(
        &self,
        id: &str,
        identity: &str,
        nominee_identity: &str,
        now: i64,
    ) -> Result<&ReviewerEntry> {
        self.ensure_valid_at(now)?;
        let reviewer = self
            .reviewers
            .reviewers
            .iter()
            .find(|r| r.reviewer_id == id && r.identity_ref == identity)
            .ok_or(BootstrapInputError::Denied)?;
        self.reviewer_current(reviewer, nominee_identity, now)?;
        Ok(reviewer)
    }
    fn reviewer_current(&self, r: &ReviewerEntry, nominee: &str, now: i64) -> Result<()> {
        if r.revoked
            || r.identity_ref == nominee
            || r.identity_ref == self.document.nomination_signing_issuer_id
            || r.reviewer_id == self.document.nomination_signing_issuer_id
            || !r.roles.iter().any(|v| v == "Approver")
            || !self.scoped(&r.scopes, "BootstrapControlReviewer")
        {
            return Err(BootstrapInputError::Denied);
        }
        window(&r.not_before, &r.expires_at, now)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::{os::fd::AsFd, path::PathBuf};
    pub(crate) const NOW: i64 = 1_900_000_000;
    pub(crate) fn fixture_policy(name: &str) -> Result<BootstrapPolicy> {
        let root = PathBuf::from(
            std::env::var("B08_S3_FIXTURES")
                .expect("explicit isolated mounted policy fixture required"),
        )
        .join(if name == "bad_pin" { "valid" } else { name });
        let dir = std::fs::File::open(&root).expect("owned fixture directory");
        let epoch: PositiveInteger = "1".parse().unwrap();
        let mut resolver = SecretResolver::new(dir.as_fd(), epoch.clone())
            .expect("actual strict SecretResolver custody");
        let hash = |key: &str| sha256(&std::fs::read(root.join(key).join("1")).unwrap());
        let refs = BootstrapPolicyRefs {
            policy_ref: "file:///policy?version=1".into(),
            policy_sha256: if name == "bad_pin" {
                "0".repeat(64)
            } else {
                hash("policy")
            },
            issuer_registry_sha256: hash("issuers"),
            reviewer_registry_sha256: hash("reviewers"),
            deployment_id: "isolated-b08".into(),
            bootstrap_audience: "isolated-bootstrap".into(),
            origin: "https://example.invalid".into(),
        };
        BootstrapPolicy::load(&mut resolver, &epoch, &refs, NOW)
    }
    #[test]
    fn current_mounted_policy_key_scopes_and_distinct_reviewer() {
        let policy = fixture_policy("valid").unwrap();
        assert_eq!(
            policy
                .eligible_reviewer("nominee-identity", NOW)
                .unwrap()
                .reviewer_id,
            "reviewer-a"
        );
        assert!(policy.eligible_reviewer("reviewer-identity", NOW).is_err());
        assert!(policy.ensure_valid_at(NOW + 100_000_000).is_err());
        let changed = fixture_policy("version2").unwrap();
        assert_eq!(
            policy.ensure_current(&changed, NOW),
            Err(BootstrapInputError::Stale)
        );
        assert!(fixture_policy("bad_pin").is_err());
        assert!(fixture_policy("revoked").is_err());
        assert!(fixture_policy("wrong_scope").is_err());
        assert!(fixture_policy("wrong_key").is_err());
        assert!(fixture_policy("expired").is_err());
        assert!(fixture_policy("duplicate").is_err());
        assert!(fixture_policy("unknown").is_err());
    }
    #[test]
    fn duplicate_json_at_all_depths_and_unknown_closed_policy_denied() {
        assert!(strict_json::<serde_json::Value>(br#"{"x":{"y":1,"y":2}}"#, 128).is_err());
        assert!(
            strict_json::<IssuerRegistry>(br#"{"version":1,"issuers":[],"unknown":true}"#, 128)
                .is_err()
        );
        assert!(
            strict_json::<ReviewerRegistry>(br#"{"version":1,"version":2,"reviewers":[]}"#, 128)
                .is_err()
        );
        assert!(strict_json::<serde_json::Value>(br#"{"x":1} {}"#, 128).is_err());
    }
}

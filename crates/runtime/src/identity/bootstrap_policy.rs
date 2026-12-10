//! B08-R2: closed deployment policy, current registries and mounted key custody.
//! Raw JSON never constructs a validated snapshot. Reload before protected use;
//! no membership, client role, WebApp cookie or configured Telegram ID is authority.
use std::collections::BTreeSet;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::DateTime;
use ed25519_dalek::{SigningKey, VerifyingKey};
use genezis_contracts::PositiveInteger;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use crate::secret_resolver::{SecretRef, SecretResolver, SecretValue};

pub(crate) const MAX_SAFE_INTEGER: u64 = 9_007_199_254_740_991;
pub(crate) const TELEGRAM_ISSUER: &str = "https://oauth.telegram.org";
pub(crate) const TELEGRAM_JWKS: &str = "https://oauth.telegram.org/.well-known/jwks.json";
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BootstrapInputError { Invalid, Unavailable, Stale, Denied }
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
struct IssuerRegistry { version: u64, issuers: Vec<IssuerEntry> }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct IssuerEntry {
    pub(crate) issuer_id: String, pub(crate) key_id: String,
    pub(crate) algorithm: String, pub(crate) public_key: String,
    pub(crate) scopes: Vec<String>, pub(crate) not_before: String,
    pub(crate) expires_at: String, pub(crate) revoked: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReviewerRegistry { version: u64, reviewers: Vec<ReviewerEntry> }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReviewerEntry {
    pub(crate) reviewer_id: String, pub(crate) identity_ref: String,
    pub(crate) scopes: Vec<String>, pub(crate) roles: Vec<String>,
    pub(crate) not_before: String, pub(crate) expires_at: String,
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
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("BootstrapPolicy([validated private snapshot])") }
}
impl BootstrapPolicy {
    pub(crate) fn document(&self) -> &PolicyDocument { &self.document }
    pub(crate) fn policy_sha256(&self) -> &str { &self.policy_sha256 }
    pub(crate) fn issuer_registry_sha256(&self) -> &str { &self.issuer_sha256 }
    pub(crate) fn reviewer_registry_sha256(&self) -> &str { &self.reviewer_sha256 }
    pub(crate) fn fingerprint(&self) -> &str { &self.fingerprint }
    pub(crate) fn issuer_registry_version(&self) -> u64 { self.issuers.version }
    pub(crate) fn reviewer_registry_version(&self) -> u64 { self.reviewers.version }
}

/// Duplicate keys are rejected at EVERY depth before typed closed deserialization.
/// The result is raw data, never a validated policy or verified provider assertion.
pub(crate) fn strict_json<T: serde::de::DeserializeOwned>(bytes: &[u8], max: usize) -> Result<T> {
    if bytes.is_empty() || bytes.len() > max { return Err(BootstrapInputError::Invalid); }
    struct Unique(serde_json::Value);
    impl<'de> Deserialize<'de> for Unique {
        fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self,D::Error> {
            struct Visitor;
            impl<'de> serde::de::Visitor<'de> for Visitor {
                type Value = Unique;
                fn expecting(&self,f:&mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("bounded JSON without duplicate keys") }
                fn visit_map<A:serde::de::MapAccess<'de>>(self,mut a:A)->std::result::Result<Unique,A::Error>{
                    let mut m=serde_json::Map::new();
                    while let Some(k)=a.next_key::<String>()? {
                        if m.contains_key(&k) { return Err(serde::de::Error::custom("duplicate key")); }
                        m.insert(k,a.next_value::<Unique>()?.0);
                    }
                    Ok(Unique(serde_json::Value::Object(m)))
                }
                fn visit_seq<A:serde::de::SeqAccess<'de>>(self,mut a:A)->std::result::Result<Unique,A::Error>{
                    let mut v=Vec::new(); while let Some(x)=a.next_element::<Unique>()? { v.push(x.0); }
                    Ok(Unique(serde_json::Value::Array(v)))
                }
                fn visit_bool<E:serde::de::Error>(self,v:bool)->std::result::Result<Unique,E>{Ok(Unique(v.into()))}
                fn visit_i64<E:serde::de::Error>(self,v:i64)->std::result::Result<Unique,E>{Ok(Unique(v.into()))}
                fn visit_u64<E:serde::de::Error>(self,v:u64)->std::result::Result<Unique,E>{Ok(Unique(v.into()))}
                fn visit_f64<E:serde::de::Error>(self,v:f64)->std::result::Result<Unique,E>{ serde_json::Number::from_f64(v).map(|n|Unique(n.into())).ok_or_else(||E::custom("number")) }
                fn visit_str<E:serde::de::Error>(self,v:&str)->std::result::Result<Unique,E>{Ok(Unique(v.into()))}
                fn visit_string<E:serde::de::Error>(self,v:String)->std::result::Result<Unique,E>{Ok(Unique(v.into()))}
                fn visit_unit<E:serde::de::Error>(self)->std::result::Result<Unique,E>{Ok(Unique(serde_json::Value::Null))}
            }
            d.deserialize_any(Visitor)
        }
    }
    let raw: Unique=serde_json::from_slice(bytes).map_err(|_|BootstrapInputError::Invalid)?;
    serde_json::from_value(raw.0).map_err(|_|BootstrapInputError::Invalid)
}
pub(crate) fn sha256(bytes: &[u8]) -> String { format!("{:x}",Sha256::digest(bytes)) }
pub(crate) fn canonical_digest<T: Serialize>(value:&T)->Result<String>{
    serde_json_canonicalizer::to_vec(value).map(|v|sha256(&v)).map_err(|_|BootstrapInputError::Invalid)
}

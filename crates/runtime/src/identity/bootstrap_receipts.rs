//! Closed BOOTSTRAP-TELEGRAM-V2 wire data and purpose-separated crypto.
//! Parsing or signature validity alone is NOT current source authority.
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Utc};
use ed25519_dalek::{Signature as EdSignature, VerifyingKey};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReceiptError {
    Shape,
    Signature,
    Expired,
    Binding,
    Trust,
}
impl std::fmt::Display for ReceiptError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("BOOTSTRAP_RECEIPT_REJECTED")
    }
}
impl std::error::Error for ReceiptError {}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Signature {
    pub(crate) issuer_id: String,
    pub(crate) key_id: String,
    pub(crate) key_version: u64,
    pub(crate) algorithm: String,
    pub(crate) value: String,
}
impl Signature {
    pub(crate) fn validate(&self) -> Result<(), ReceiptError> {
        opaque(&self.issuer_id)?;
        opaque(&self.key_id)?;
        if !(1..=9_007_199_254_740_991).contains(&self.key_version) {
            return Err(ReceiptError::Shape);
        }
        if self.algorithm != "Ed25519" {
            return Err(ReceiptError::Shape);
        }
        decode_signature(&self.value)?;
        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct VerifiedTelegramCandidateReceipt {
    pub(crate) receipt_id: String,
    pub(crate) kind: String,
    pub(crate) deployment_id: String,
    pub(crate) context_id: String,
    pub(crate) admission_id: String,
    pub(crate) identity_id: String,
    pub(crate) identity_admission: String,
    pub(crate) identity_link_receipt_id: (),
    pub(crate) identity_epoch: u64,
    pub(crate) provider: String,
    pub(crate) provider_subject: String,
    pub(crate) audience: String,
    pub(crate) identity_bot_id: String,
    pub(crate) client_id: String,
    pub(crate) nonce_hash: String,
    pub(crate) proof_mac: String,
    pub(crate) mac_key_version: u64,
    pub(crate) policy_version: u64,
    pub(crate) policy_sha256: String,
    pub(crate) trust_registry_version: u64,
    pub(crate) verified_at: String,
    pub(crate) expires_at: String,
    pub(crate) signature: Signature,
    pub(crate) auth_generation: u64,
}
impl VerifiedTelegramCandidateReceipt {
    pub(crate) fn validate(&self) -> Result<(), ReceiptError> {
        opaque(&self.receipt_id)?;
        if self.kind != "VERIFIED_TELEGRAM_CANDIDATE" {
            return Err(ReceiptError::Shape);
        }
        opaque(&self.deployment_id)?;
        opaque(&self.context_id)?;
        opaque(&self.admission_id)?;
        opaque(&self.identity_id)?;
        if !["CREATE_RESERVED", "EXISTING_EXACT_BINDING"]
            .contains(&self.identity_admission.as_str())
        {
            return Err(ReceiptError::Shape);
        }
        if !(1..=9_007_199_254_740_991).contains(&self.identity_epoch) {
            return Err(ReceiptError::Shape);
        }
        if self.provider != "TELEGRAM" {
            return Err(ReceiptError::Shape);
        }
        decimal_subject(&self.provider_subject)?;
        opaque(&self.audience)?;
        decimal_subject(&self.identity_bot_id)?;
        decimal_subject(&self.client_id)?;
        digest_bytes(&self.nonce_hash)?;
        digest_bytes(&self.proof_mac)?;
        if !(1..=9_007_199_254_740_991).contains(&self.mac_key_version) {
            return Err(ReceiptError::Shape);
        }
        if !(1..=9_007_199_254_740_991).contains(&self.policy_version) {
            return Err(ReceiptError::Shape);
        }
        digest_bytes(&self.policy_sha256)?;
        if !(1..=9_007_199_254_740_991).contains(&self.trust_registry_version) {
            return Err(ReceiptError::Shape);
        }
        timestamp(&self.verified_at)?;
        timestamp(&self.expires_at)?;
        self.signature.validate()?;
        if !(1..=9_007_199_254_740_991).contains(&self.auth_generation) {
            return Err(ReceiptError::Shape);
        }
        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BootstrapNominationSourceReceipt {
    pub(crate) receipt_id: String,
    pub(crate) kind: String,
    pub(crate) candidate_receipt_id: String,
    pub(crate) context_id: String,
    pub(crate) subject_id: String,
    pub(crate) bootstrap_audience: String,
    pub(crate) prospective_project_id: String,
    pub(crate) nomination_digest: String,
    pub(crate) issued_at: String,
    pub(crate) expires_at: String,
    pub(crate) signature: Signature,
    pub(crate) reviewer_id: String,
    pub(crate) reviewer_identity_ref: String,
    pub(crate) reviewer_registry_version: u64,
}
impl BootstrapNominationSourceReceipt {
    pub(crate) fn validate(&self) -> Result<(), ReceiptError> {
        opaque(&self.receipt_id)?;
        if self.kind != "BOOTSTRAP_NOMINATION" {
            return Err(ReceiptError::Shape);
        }
        opaque(&self.candidate_receipt_id)?;
        opaque(&self.context_id)?;
        opaque(&self.subject_id)?;
        opaque(&self.bootstrap_audience)?;
        opaque(&self.prospective_project_id)?;
        digest_bytes(&self.nomination_digest)?;
        timestamp(&self.issued_at)?;
        timestamp(&self.expires_at)?;
        self.signature.validate()?;
        opaque(&self.reviewer_id)?;
        opaque(&self.reviewer_identity_ref)?;
        if !(1..=9_007_199_254_740_991).contains(&self.reviewer_registry_version) {
            return Err(ReceiptError::Shape);
        }
        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct VerifiedTelegramBootstrapReceipt {
    pub(crate) receipt_id: String,
    pub(crate) kind: String,
    pub(crate) nomination_receipt_id: String,
    pub(crate) nomination_digest: String,
    pub(crate) prospective_project_id: String,
    pub(crate) deployment_id: String,
    pub(crate) context_id: String,
    pub(crate) admission_id: String,
    pub(crate) identity_id: String,
    pub(crate) identity_admission: String,
    pub(crate) identity_link_receipt_id: (),
    pub(crate) identity_epoch: u64,
    pub(crate) provider: String,
    pub(crate) provider_subject: String,
    pub(crate) audience: String,
    pub(crate) identity_bot_id: String,
    pub(crate) client_id: String,
    pub(crate) nonce_hash: String,
    pub(crate) proof_mac: String,
    pub(crate) mac_key_version: u64,
    pub(crate) policy_version: u64,
    pub(crate) policy_sha256: String,
    pub(crate) trust_registry_version: u64,
    pub(crate) verified_at: String,
    pub(crate) expires_at: String,
    pub(crate) signature: Signature,
    pub(crate) auth_generation: u64,
    pub(crate) reviewer_id: String,
    pub(crate) reviewer_identity_ref: String,
    pub(crate) reviewer_registry_version: u64,
}
impl VerifiedTelegramBootstrapReceipt {
    pub(crate) fn validate(&self) -> Result<(), ReceiptError> {
        opaque(&self.receipt_id)?;
        if self.kind != "INDEPENDENT_TELEGRAM_BOOTSTRAP" {
            return Err(ReceiptError::Shape);
        }
        opaque(&self.nomination_receipt_id)?;
        digest_bytes(&self.nomination_digest)?;
        opaque(&self.prospective_project_id)?;
        opaque(&self.deployment_id)?;
        opaque(&self.context_id)?;
        opaque(&self.admission_id)?;
        opaque(&self.identity_id)?;
        if !["CREATE_RESERVED", "EXISTING_EXACT_BINDING"]
            .contains(&self.identity_admission.as_str())
        {
            return Err(ReceiptError::Shape);
        }
        if !(1..=9_007_199_254_740_991).contains(&self.identity_epoch) {
            return Err(ReceiptError::Shape);
        }
        if self.provider != "TELEGRAM" {
            return Err(ReceiptError::Shape);
        }
        decimal_subject(&self.provider_subject)?;
        opaque(&self.audience)?;
        decimal_subject(&self.identity_bot_id)?;
        decimal_subject(&self.client_id)?;
        digest_bytes(&self.nonce_hash)?;
        digest_bytes(&self.proof_mac)?;
        if !(1..=9_007_199_254_740_991).contains(&self.mac_key_version) {
            return Err(ReceiptError::Shape);
        }
        if !(1..=9_007_199_254_740_991).contains(&self.policy_version) {
            return Err(ReceiptError::Shape);
        }
        digest_bytes(&self.policy_sha256)?;
        if !(1..=9_007_199_254_740_991).contains(&self.trust_registry_version) {
            return Err(ReceiptError::Shape);
        }
        timestamp(&self.verified_at)?;
        timestamp(&self.expires_at)?;
        self.signature.validate()?;
        if !(1..=9_007_199_254_740_991).contains(&self.auth_generation) {
            return Err(ReceiptError::Shape);
        }
        opaque(&self.reviewer_id)?;
        opaque(&self.reviewer_identity_ref)?;
        if !(1..=9_007_199_254_740_991).contains(&self.reviewer_registry_version) {
            return Err(ReceiptError::Shape);
        }
        Ok(())
    }
}

fn opaque(s: &str) -> Result<(), ReceiptError> {
    if s.is_empty() || s.chars().count() > 128 {
        Err(ReceiptError::Shape)
    } else {
        Ok(())
    }
}
fn decimal_subject(s: &str) -> Result<(), ReceiptError> {
    if s.is_empty() || s.len() > 20 || s.starts_with('0') || !s.bytes().all(|b| b.is_ascii_digit())
    {
        Err(ReceiptError::Shape)
    } else {
        Ok(())
    }
}
pub(crate) fn timestamp(s: &str) -> Result<DateTime<Utc>, ReceiptError> {
    if !s.ends_with('Z') || s.len() > 40 {
        return Err(ReceiptError::Shape);
    }
    DateTime::parse_from_rfc3339(s)
        .map(|t| t.with_timezone(&Utc))
        .map_err(|_| ReceiptError::Shape)
}
pub(crate) fn digest_bytes(s: &str) -> Result<[u8; 32], ReceiptError> {
    if s.len() != 64
        || !s
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(ReceiptError::Shape);
    }
    let mut out = [0; 32];
    for (i, p) in s.as_bytes().chunks_exact(2).enumerate() {
        let d = |b: u8| if b <= b'9' { b - b'0' } else { b - b'a' + 10 };
        out[i] = (d(p[0]) << 4) | d(p[1]);
    }
    Ok(out)
}
pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn decode_signature(s: &str) -> Result<EdSignature, ReceiptError> {
    let b = URL_SAFE_NO_PAD.decode(s).map_err(|_| ReceiptError::Shape)?;
    if b.len() != 64 || URL_SAFE_NO_PAD.encode(&b) != s {
        return Err(ReceiptError::Shape);
    }
    EdSignature::from_slice(&b).map_err(|_| ReceiptError::Shape)
}

// Deserialize recursively, rejecting duplicate object keys before Value can erase them.
struct Unique(Value);
impl<'de> Deserialize<'de> for Unique {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = Unique;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("unique-key safe JSON")
            }
            fn visit_bool<E: serde::de::Error>(self, v: bool) -> Result<Unique, E> {
                Ok(Unique(Value::Bool(v)))
            }
            fn visit_unit<E: serde::de::Error>(self) -> Result<Unique, E> {
                Ok(Unique(Value::Null))
            }
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Unique, E> {
                Ok(Unique(Value::String(v.into())))
            }
            fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<Unique, E> {
                if v > 9_007_199_254_740_991 {
                    return Err(E::custom("unsafe integer"));
                }
                Ok(Unique(v.into()))
            }
            fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<Unique, E> {
                if v.unsigned_abs() > 9_007_199_254_740_991 {
                    return Err(E::custom("unsafe integer"));
                }
                Ok(Unique(v.into()))
            }
            fn visit_f64<E: serde::de::Error>(self, _: f64) -> Result<Unique, E> {
                Err(E::custom("non-integral JSON number"))
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut a: A) -> Result<Unique, A::Error> {
                let mut v = vec![];
                while let Some(x) = a.next_element::<Unique>()? {
                    v.push(x.0)
                }
                Ok(Unique(Value::Array(v)))
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, mut a: A) -> Result<Unique, A::Error> {
                let mut m = serde_json::Map::new();
                while let Some(k) = a.next_key::<String>()? {
                    if m.contains_key(&k) {
                        return Err(serde::de::Error::custom("duplicate key"));
                    }
                    m.insert(k, a.next_value::<Unique>()?.0);
                }
                Ok(Unique(Value::Object(m)))
            }
        }
        d.deserialize_any(V)
    }
}
fn parse<T: serde::de::DeserializeOwned + Serialize>(bytes: &[u8]) -> Result<T, ReceiptError> {
    if bytes.len() > 16 * 1024 {
        return Err(ReceiptError::Shape);
    }
    let v: Unique = serde_json::from_slice(bytes).map_err(|_| ReceiptError::Shape)?;
    let fields =
        v.0.as_object()
            .ok_or(ReceiptError::Shape)?
            .keys()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>();
    let r: T = serde_json::from_value(v.0).map_err(|_| ReceiptError::Shape)?;
    let roundtrip = serde_json::to_value(&r).map_err(|_| ReceiptError::Shape)?;
    if roundtrip
        .as_object()
        .ok_or(ReceiptError::Shape)?
        .keys()
        .cloned()
        .collect::<std::collections::BTreeSet<_>>()
        != fields
    {
        return Err(ReceiptError::Shape);
    }
    Ok(r)
}
pub(crate) fn parse_candidate(
    bytes: &[u8],
) -> Result<VerifiedTelegramCandidateReceipt, ReceiptError> {
    let r: VerifiedTelegramCandidateReceipt = parse(bytes)?;
    r.validate()?;
    Ok(r)
}
pub(crate) fn parse_nomination(
    bytes: &[u8],
) -> Result<BootstrapNominationSourceReceipt, ReceiptError> {
    let r: BootstrapNominationSourceReceipt = parse(bytes)?;
    r.validate()?;
    Ok(r)
}
pub(crate) fn parse_final(bytes: &[u8]) -> Result<VerifiedTelegramBootstrapReceipt, ReceiptError> {
    let r: VerifiedTelegramBootstrapReceipt = parse(bytes)?;
    r.validate()?;
    Ok(r)
}

fn canonical(v: &Value) -> Result<Vec<u8>, ReceiptError> {
    serde_json_canonicalizer::to_vec(v).map_err(|_| ReceiptError::Shape)
}
pub(crate) fn nomination_digest(
    r: &BootstrapNominationSourceReceipt,
) -> Result<[u8; 32], ReceiptError> {
    let v = serde_json::json!({"version":1,"receipt_id":r.receipt_id,"candidate_receipt_id":r.candidate_receipt_id,
        "context_id":r.context_id,"subject_id":r.subject_id,"bootstrap_audience":r.bootstrap_audience,
        "prospective_project_id":r.prospective_project_id,"reviewer_id":r.reviewer_id,
        "reviewer_identity_ref":r.reviewer_identity_ref,"reviewer_registry_version":r.reviewer_registry_version,
        "issued_at":r.issued_at,"expires_at":r.expires_at});
    Ok(Sha256::digest(canonical(&v)?).into())
}
pub(super) fn signing_message<T: Serialize>(
    receipt: &T,
    domain: &[u8],
) -> Result<Vec<u8>, ReceiptError> {
    let mut body = serde_json::to_value(receipt).map_err(|_| ReceiptError::Shape)?;
    let sig = body
        .as_object_mut()
        .ok_or(ReceiptError::Shape)?
        .remove("signature")
        .ok_or(ReceiptError::Shape)?;
    let mut protected = sig.as_object().ok_or(ReceiptError::Shape)?.clone();
    protected.remove("value").ok_or(ReceiptError::Shape)?;
    let mut msg = domain.to_vec();
    msg.push(0);
    msg.extend(canonical(
        &serde_json::json!({"body":body,"protected":protected}),
    )?);
    Ok(msg)
}
fn verify<T: Serialize>(
    r: &T,
    sig: &Signature,
    key: &VerifyingKey,
    domain: &[u8],
) -> Result<(), ReceiptError> {
    key.verify_strict(&signing_message(r, domain)?, &decode_signature(&sig.value)?)
        .map_err(|_| ReceiptError::Signature)
}
pub(crate) fn verify_candidate_signature(
    r: &VerifiedTelegramCandidateReceipt,
    key: &VerifyingKey,
) -> Result<(), ReceiptError> {
    r.validate()?;
    verify(r, &r.signature, key, b"BOOT_CANDIDATE_V1")
}
pub(crate) fn verify_nomination_signature(
    r: &BootstrapNominationSourceReceipt,
    key: &VerifyingKey,
) -> Result<(), ReceiptError> {
    r.validate()?;
    if digest_bytes(&r.nomination_digest)? != nomination_digest(r)? {
        return Err(ReceiptError::Binding);
    }
    verify(r, &r.signature, key, b"BOOT_NOMINATION_V1")
}
pub(crate) fn verify_final_signature(
    r: &VerifiedTelegramBootstrapReceipt,
    key: &VerifyingKey,
) -> Result<(), ReceiptError> {
    r.validate()?;
    verify(r, &r.signature, key, b"BOOT_TELEGRAM_V1")
}
pub(crate) fn receipt_digest<T: Serialize>(r: &T) -> Result<[u8; 32], ReceiptError> {
    Ok(Sha256::digest(canonical(
        &serde_json::to_value(r).map_err(|_| ReceiptError::Shape)?,
    )?)
    .into())
}

/// Cryptographic chain only. This does not certify key trust, provider verification,
/// reviewer credential, current storage, UOW binding or permission to issue Session.
pub(crate) struct VerifiedReceiptChain {
    candidate: VerifiedTelegramCandidateReceipt,
    nomination: BootstrapNominationSourceReceipt,
    final_receipt: VerifiedTelegramBootstrapReceipt,
    digest: [u8; 32],
}
impl VerifiedReceiptChain {
    pub(crate) fn candidate(&self) -> &VerifiedTelegramCandidateReceipt {
        &self.candidate
    }
    pub(crate) fn nomination(&self) -> &BootstrapNominationSourceReceipt {
        &self.nomination
    }
    pub(crate) fn final_receipt(&self) -> &VerifiedTelegramBootstrapReceipt {
        &self.final_receipt
    }
    pub(crate) fn digest(&self) -> [u8; 32] {
        self.digest
    }
}
/// All three signatures, exact copied fields and nomination digest are checked.
/// Caller must separately resolve the *current* policy/registry keys and storage.
pub(crate) fn verify_chain(
    candidate: VerifiedTelegramCandidateReceipt,
    nomination: BootstrapNominationSourceReceipt,
    final_receipt: VerifiedTelegramBootstrapReceipt,
    verifier_key: &VerifyingKey,
    nomination_key: &VerifyingKey,
    now: DateTime<Utc>,
) -> Result<VerifiedReceiptChain, ReceiptError> {
    verify_candidate_signature(&candidate, verifier_key)?;
    verify_nomination_signature(&nomination, nomination_key)?;
    verify_final_signature(&final_receipt, verifier_key)?;
    let c = &candidate;
    let n = &nomination;
    let f = &final_receipt;
    let mut cb = serde_json::to_value(c).map_err(|_| ReceiptError::Shape)?;
    let mut fb = serde_json::to_value(f).map_err(|_| ReceiptError::Shape)?;
    let cm = cb.as_object_mut().ok_or(ReceiptError::Shape)?;
    let fm = fb.as_object_mut().ok_or(ReceiptError::Shape)?;
    for key in ["receipt_id", "kind", "signature", "expires_at"] {
        cm.remove(key);
        fm.remove(key);
    }
    for key in [
        "nomination_receipt_id",
        "nomination_digest",
        "prospective_project_id",
        "reviewer_id",
        "reviewer_identity_ref",
        "reviewer_registry_version",
    ] {
        fm.remove(key);
    }
    if cm != fm
        || c.signature.issuer_id != f.signature.issuer_id
        || c.signature.key_id != f.signature.key_id
        || c.signature.key_version != f.signature.key_version
        || n.candidate_receipt_id != c.receipt_id
        || n.context_id != c.context_id
        || n.subject_id != c.identity_id
        || n.bootstrap_audience != c.audience
        || f.nomination_receipt_id != n.receipt_id
        || f.nomination_digest != n.nomination_digest
        || f.prospective_project_id != n.prospective_project_id
        || f.reviewer_id != n.reviewer_id
        || f.reviewer_identity_ref != n.reviewer_identity_ref
        || f.reviewer_registry_version != n.reviewer_registry_version
        || n.reviewer_identity_ref == c.identity_id
        || c.receipt_id == n.receipt_id
        || c.receipt_id == f.receipt_id
        || n.receipt_id == f.receipt_id
    {
        return Err(ReceiptError::Binding);
    }
    let verified = timestamp(&c.verified_at)?;
    let issued = timestamp(&n.issued_at)?;
    let ce = timestamp(&c.expires_at)?;
    let ne = timestamp(&n.expires_at)?;
    let fe = timestamp(&f.expires_at)?;
    if verified > now
        || issued < verified
        || issued > now
        || ce <= verified
        || ne <= issued
        || ne > ce
        || fe > ne
        || fe <= issued
        || now >= fe
        || ce.signed_duration_since(verified).num_seconds() > 300
    {
        return Err(ReceiptError::Expired);
    }
    let digest = receipt_digest(f)?;
    Ok(VerifiedReceiptChain {
        candidate,
        nomination,
        final_receipt,
        digest,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    fn candidate() -> VerifiedTelegramCandidateReceipt {
        VerifiedTelegramCandidateReceipt {
            receipt_id: "candidate".into(),
            kind: "VERIFIED_TELEGRAM_CANDIDATE".into(),
            deployment_id: "deployment".into(),
            context_id: "context".into(),
            admission_id: "admission".into(),
            identity_id: "identity".into(),
            identity_admission: "CREATE_RESERVED".into(),
            identity_link_receipt_id: (),
            identity_epoch: 1,
            provider: "TELEGRAM".into(),
            provider_subject: "123".into(),
            audience: "bootstrap".into(),
            identity_bot_id: "456".into(),
            client_id: "456".into(),
            nonce_hash: "00".repeat(32),
            proof_mac: "11".repeat(32),
            mac_key_version: 1,
            policy_version: 1,
            policy_sha256: "22".repeat(32),
            trust_registry_version: 1,
            verified_at: "2026-12-10T00:00:00Z".into(),
            expires_at: "2026-12-10T00:05:00Z".into(),
            auth_generation: 1,
            signature: Signature {
                issuer_id: "verifier".into(),
                key_id: "key".into(),
                key_version: 1,
                algorithm: "Ed25519".into(),
                value: URL_SAFE_NO_PAD.encode([0u8; 64]),
            },
        }
    }
    #[test]
    fn duplicate_missing_null_and_unsafe_numbers_rejected() {
        let c = candidate();
        let bytes = serde_json::to_vec(&c).unwrap();
        assert!(parse_candidate(&bytes).is_ok());
        let mut v = serde_json::to_value(&c).unwrap();
        v.as_object_mut()
            .unwrap()
            .remove("identity_link_receipt_id");
        assert!(parse_candidate(&serde_json::to_vec(&v).unwrap()).is_err());
        let s = String::from_utf8(bytes).unwrap();
        let dup = s.replacen('{', "{\"receipt_id\":\"other\",", 1);
        assert!(parse_candidate(dup.as_bytes()).is_err());
        let unsafe_num = s.replace(
            "\"identity_epoch\":1",
            "\"identity_epoch\":9007199254740992",
        );
        assert!(parse_candidate(unsafe_num.as_bytes()).is_err());
        v = serde_json::to_value(&c).unwrap();
        v["unexpected"] = true.into();
        assert!(parse_candidate(&serde_json::to_vec(&v).unwrap()).is_err());
    }
    #[test]
    fn signature_purpose_key_and_body_are_bound() {
        let mut c = candidate();
        let key = SigningKey::from_bytes(&[7; 32]);
        c.signature.value = URL_SAFE_NO_PAD.encode(
            key.sign(&signing_message(&c, b"BOOT_CANDIDATE_V1").unwrap())
                .to_bytes(),
        );
        assert!(verify_candidate_signature(&c, &key.verifying_key()).is_ok());
        assert!(verify(&c, &c.signature, &key.verifying_key(), b"BOOT_TELEGRAM_V1").is_err());
        assert!(
            verify_candidate_signature(&c, &SigningKey::from_bytes(&[8; 32]).verifying_key())
                .is_err()
        );
        c.identity_id = "other".into();
        assert!(verify_candidate_signature(&c, &key.verifying_key()).is_err());
    }
    #[test]
    fn chain_rejects_rebinding_and_expiry() {
        let vk = SigningKey::from_bytes(&[7; 32]);
        let nk = SigningKey::from_bytes(&[8; 32]);
        let mut c = candidate();
        c.signature.value = URL_SAFE_NO_PAD.encode(
            vk.sign(&signing_message(&c, b"BOOT_CANDIDATE_V1").unwrap())
                .to_bytes(),
        );
        let mut n = BootstrapNominationSourceReceipt {
            receipt_id: "nom".into(),
            kind: "BOOTSTRAP_NOMINATION".into(),
            candidate_receipt_id: c.receipt_id.clone(),
            context_id: c.context_id.clone(),
            subject_id: c.identity_id.clone(),
            bootstrap_audience: c.audience.clone(),
            prospective_project_id: "project".into(),
            nomination_digest: "00".repeat(32),
            issued_at: c.verified_at.clone(),
            expires_at: c.expires_at.clone(),
            reviewer_id: "reviewer".into(),
            reviewer_identity_ref: "distinct".into(),
            reviewer_registry_version: 1,
            signature: Signature {
                issuer_id: "nomination-issuer".into(),
                key_id: "nom-key".into(),
                ..c.signature.clone()
            },
        };
        n.nomination_digest = hex(&nomination_digest(&n).unwrap());
        n.signature.value = URL_SAFE_NO_PAD.encode(
            nk.sign(&signing_message(&n, b"BOOT_NOMINATION_V1").unwrap())
                .to_bytes(),
        );
        let mut v = serde_json::to_value(&c).unwrap();
        let obj = v.as_object_mut().unwrap();
        obj.insert("receipt_id".into(), "final".into());
        obj.insert("kind".into(), "INDEPENDENT_TELEGRAM_BOOTSTRAP".into());
        obj.insert("nomination_receipt_id".into(), n.receipt_id.clone().into());
        for k in [
            "nomination_digest",
            "prospective_project_id",
            "reviewer_id",
            "reviewer_identity_ref",
            "reviewer_registry_version",
        ] {
            obj.insert(k.into(), serde_json::to_value(&n).unwrap()[k].clone());
        }
        let mut f: VerifiedTelegramBootstrapReceipt = serde_json::from_value(v).unwrap();
        f.signature.value = URL_SAFE_NO_PAD.encode(
            vk.sign(&signing_message(&f, b"BOOT_TELEGRAM_V1").unwrap())
                .to_bytes(),
        );
        let now = timestamp("2026-12-10T00:01:00Z").unwrap();
        assert!(
            verify_chain(
                c.clone(),
                n.clone(),
                f.clone(),
                &vk.verifying_key(),
                &nk.verifying_key(),
                now
            )
            .is_ok()
        );
        assert!(
            verify_chain(
                c.clone(),
                n.clone(),
                f.clone(),
                &vk.verifying_key(),
                &nk.verifying_key(),
                timestamp(&f.expires_at).unwrap()
            )
            .is_err()
        );
        f.context_id = "rebound".into();
        f.signature.value = URL_SAFE_NO_PAD.encode(
            vk.sign(&signing_message(&f, b"BOOT_TELEGRAM_V1").unwrap())
                .to_bytes(),
        );
        assert!(verify_chain(c, n, f, &vk.verifying_key(), &nk.verifying_key(), now).is_err());
    }

    #[test]
    fn nomination_digest_binds_reviewer_fields() {
        let mut n = BootstrapNominationSourceReceipt {
            receipt_id: "nom".into(),
            kind: "BOOTSTRAP_NOMINATION".into(),
            candidate_receipt_id: "candidate".into(),
            context_id: "context".into(),
            subject_id: "identity".into(),
            bootstrap_audience: "bootstrap".into(),
            prospective_project_id: "project".into(),
            nomination_digest: "00".repeat(32),
            issued_at: "2026-12-10T00:00:00Z".into(),
            expires_at: "2026-12-10T00:05:00Z".into(),
            reviewer_id: "reviewer".into(),
            reviewer_identity_ref: "distinct".into(),
            reviewer_registry_version: 1,
            signature: candidate().signature,
        };
        let old = nomination_digest(&n).unwrap();
        n.reviewer_registry_version += 1;
        assert_ne!(old, nomination_digest(&n).unwrap());
        let old = nomination_digest(&n).unwrap();
        n.reviewer_identity_ref = "another".into();
        assert_ne!(old, nomination_digest(&n).unwrap());
    }
}

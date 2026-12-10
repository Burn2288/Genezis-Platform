//! BOOTSTRAP-TELEGRAM-V2 integration owner.
//!
//! Coordination checkpoint: context credentials below are untrusted selectors,
//! not verified context/source/identity/session authority. Actual begin/verify/
//! nomination/bind/consume must join policy/provider/receipt/current storage
//! proofs before any restricted Session or commit-bound delivery is possible.
//! No production endpoints or authority constructors are installed here yet.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BootstrapServiceError {
    InvalidContextCredential,
    EntropyUnavailable,
    InvalidRequest,
}
impl BootstrapServiceError {
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::InvalidContextCredential => "BOOTSTRAP_CONTEXT_DENIED",
            Self::EntropyUnavailable => "BOOTSTRAP_ENTROPY_UNAVAILABLE",
            Self::InvalidRequest => "BOOTSTRAP_INVALID_REQUEST",
        }
    }
}

/// Private cookie material, never a trusted ContextHandle or a serde DTO.
/// Parsing only checks canonical encoding; storage must authenticate its digest
/// against current locked context state, expiry, generation and policy.
pub(crate) struct BootstrapContextCredential(String);
impl BootstrapContextCredential {
    pub(crate) fn parse(raw: &str) -> Result<Self, BootstrapServiceError> {
        if raw.len() != 43 {
            return Err(BootstrapServiceError::InvalidContextCredential);
        }
        let mut bytes = URL_SAFE_NO_PAD
            .decode(raw)
            .map_err(|_| BootstrapServiceError::InvalidContextCredential)?;
        let valid = bytes.len() == 32 && URL_SAFE_NO_PAD.encode(&bytes) == raw;
        bytes.fill(0);
        if !valid {
            return Err(BootstrapServiceError::InvalidContextCredential);
        }
        Ok(Self(raw.to_owned()))
    }
    pub(crate) fn digest_hex(&self) -> String {
        digest_hex(self.0.as_bytes())
    }
    // Only the identity integration owner may stage cookie output; browser
    // delivery still requires the actual matching storage/session commit.
    pub(super) fn raw(&self) -> &str {
        &self.0
    }
}
impl Drop for BootstrapContextCredential {
    fn drop(&mut self) {
        let mut bytes = std::mem::take(&mut self.0).into_bytes();
        bytes.fill(0);
    }
}

/// Fresh private begin material. Generating it grants no authority; the context
/// must first be durably created and its matching commit confirmed.
pub(crate) struct BootstrapBeginSecrets {
    cookie: BootstrapContextCredential,
    nonce: String,
    csrf: String,
}
impl BootstrapBeginSecrets {
    pub(crate) fn generate() -> Result<Self, BootstrapServiceError> {
        fn random() -> Result<String, BootstrapServiceError> {
            let mut bytes = [0u8; 32];
            getrandom::getrandom(&mut bytes)
                .map_err(|_| BootstrapServiceError::EntropyUnavailable)?;
            let encoded = URL_SAFE_NO_PAD.encode(bytes);
            bytes.fill(0);
            Ok(encoded)
        }
        Ok(Self {
            cookie: BootstrapContextCredential::parse(&random()?)?,
            nonce: random()?,
            csrf: random()?,
        })
    }
    pub(crate) fn cookie_digest_hex(&self) -> String {
        self.cookie.digest_hex()
    }
    pub(crate) fn nonce_digest_hex(&self) -> String {
        digest_hex(self.nonce.as_bytes())
    }
    pub(crate) fn csrf_digest_hex(&self) -> String {
        digest_hex(self.csrf.as_bytes())
    }
    pub(super) fn cookie(&self) -> &str {
        self.cookie.raw()
    }
    pub(super) fn nonce(&self) -> &str {
        &self.nonce
    }
    pub(super) fn csrf(&self) -> &str {
        &self.csrf
    }
}
impl Drop for BootstrapBeginSecrets {
    fn drop(&mut self) {
        for value in [&mut self.nonce, &mut self.csrf] {
            let mut bytes = std::mem::take(value).into_bytes();
            bytes.fill(0);
        }
    }
}
fn digest_hex(value: &[u8]) -> String {
    Sha256::digest(value)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

// Closed public wire metadata; none of these request types is a trusted source.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BootstrapBeginRequest {
    pub(crate) request_id: String,
    pub(crate) bootstrap_audience: String,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BootstrapVerifyRequest {
    pub(crate) request_id: String,
    pub(crate) pre_session_context_ref: String,
    pub(crate) id_token: String,
}
impl Drop for BootstrapVerifyRequest {
    fn drop(&mut self) {
        let mut bytes = std::mem::take(&mut self.id_token).into_bytes();
        bytes.fill(0);
    }
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BootstrapBindRequest {
    pub(crate) request_id: String,
    pub(crate) pre_session_context_ref: String,
    pub(crate) candidate_receipt_id: String,
    pub(crate) nomination_receipt_id: String,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BootstrapStatusRequest {
    pub(crate) request_id: String,
    pub(crate) pre_session_context_ref: String,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BootstrapNominationIssueRequest {
    pub(crate) candidate_receipt_id: String,
    pub(crate) expected_admission_version: u64,
}
fn wire<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, BootstrapServiceError> {
    if bytes.is_empty() || bytes.len() > 20 * 1024 {
        return Err(BootstrapServiceError::InvalidRequest);
    }
    serde_json::from_slice(bytes).map_err(|_| BootstrapServiceError::InvalidRequest)
}
fn bounded_ids(values: &[&str]) -> Result<(), BootstrapServiceError> {
    if values
        .iter()
        .any(|value| value.is_empty() || value.chars().count() > 128)
    {
        return Err(BootstrapServiceError::InvalidRequest);
    }
    Ok(())
}
pub(crate) fn parse_begin_request(
    bytes: &[u8],
) -> Result<BootstrapBeginRequest, BootstrapServiceError> {
    let value: BootstrapBeginRequest = wire(bytes)?;
    bounded_ids(&[&value.request_id, &value.bootstrap_audience])?;
    Ok(value)
}
pub(crate) fn parse_verify_request(
    bytes: &[u8],
) -> Result<BootstrapVerifyRequest, BootstrapServiceError> {
    let value: BootstrapVerifyRequest = wire(bytes)?;
    bounded_ids(&[&value.request_id, &value.pre_session_context_ref])?;
    let parts: Vec<_> = value.id_token.split('.').collect();
    if value.id_token.len() < 32
        || value.id_token.len() > 16384
        || parts.len() != 3
        || parts.iter().any(|part| {
            part.is_empty()
                || !part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        })
    {
        return Err(BootstrapServiceError::InvalidRequest);
    }
    Ok(value)
}
pub(crate) fn parse_bind_request(
    bytes: &[u8],
) -> Result<BootstrapBindRequest, BootstrapServiceError> {
    let value: BootstrapBindRequest = wire(bytes)?;
    bounded_ids(&[
        &value.request_id,
        &value.pre_session_context_ref,
        &value.candidate_receipt_id,
        &value.nomination_receipt_id,
    ])?;
    Ok(value)
}
pub(crate) fn parse_status_request(
    bytes: &[u8],
) -> Result<BootstrapStatusRequest, BootstrapServiceError> {
    let value: BootstrapStatusRequest = wire(bytes)?;
    bounded_ids(&[&value.request_id, &value.pre_session_context_ref])?;
    Ok(value)
}
pub(crate) fn parse_nomination_issue_request(
    bytes: &[u8],
) -> Result<BootstrapNominationIssueRequest, BootstrapServiceError> {
    let value: BootstrapNominationIssueRequest = wire(bytes)?;
    bounded_ids(&[&value.candidate_receipt_id])?;
    if !(1..=9_007_199_254_740_991).contains(&value.expected_admission_version) {
        return Err(BootstrapServiceError::InvalidRequest);
    }
    Ok(value)
}

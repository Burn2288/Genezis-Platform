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
}
impl BootstrapServiceError {
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::InvalidContextCredential => "BOOTSTRAP_CONTEXT_DENIED",
            Self::EntropyUnavailable => "BOOTSTRAP_ENTROPY_UNAVAILABLE",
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

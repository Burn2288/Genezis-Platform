//! B08-R2 provider source. Network verification happens BEFORE primary SQL locks.
//! A raw JWT/WebApp cookie/client role cannot deserialize this sealed result.
use super::bootstrap_policy::{BootstrapInputError, BootstrapPolicy, Result};

pub(crate) struct VerifiedProviderAssertion {
    provider_subject: String,
    oidc_subject: String,
    nonce_hash: String,
    proof_mac: String,
    policy_fingerprint: String,
    key_id: String,
    key_sha256: String,
    jwks_sha256: String,
    jwks_checked_at: i64,
    issued_at: i64,
    verified_at: i64,
    expires_at: i64,
}
impl std::fmt::Debug for VerifiedProviderAssertion {
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result { f.write_str("VerifiedProviderAssertion([sealed private facts])") }
}
impl VerifiedProviderAssertion {
    pub(crate) fn provider_subject(&self)->&str { &self.provider_subject }
    pub(crate) fn oidc_subject(&self)->&str { &self.oidc_subject }
    pub(crate) fn nonce_hash(&self)->&str { &self.nonce_hash }
    pub(crate) fn proof_mac(&self)->&str { &self.proof_mac }
    pub(crate) fn policy_fingerprint(&self)->&str { &self.policy_fingerprint }
    pub(crate) fn key_id(&self)->&str { &self.key_id }
    pub(crate) fn key_sha256(&self)->&str { &self.key_sha256 }
    pub(crate) fn jwks_sha256(&self)->&str { &self.jwks_sha256 }
    pub(crate) fn jwks_checked_at(&self)->i64 { self.jwks_checked_at }
    pub(crate) fn issued_at(&self)->i64 { self.issued_at }
    pub(crate) fn verified_at(&self)->i64 { self.verified_at }
    pub(crate) fn expires_at(&self)->i64 { self.expires_at }
    pub(crate) fn ensure_policy_current(&self,policy:&BootstrapPolicy,now:i64)->Result<()> {
        if self.policy_fingerprint != policy.fingerprint() || now < self.verified_at || now >= self.expires_at {
            return Err(BootstrapInputError::Stale);
        }
        Ok(())
    }
}

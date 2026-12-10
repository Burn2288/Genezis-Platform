//! Genuine bootstrap source factory, deliberately a child of `audience`.
//! Closed provider/receipt lineage is necessary but never sufficient authority:
//! final construction additionally requires current locked same-primary-UOW rows.
use crate::identity::{
    bootstrap_policy::BootstrapPolicy,
    bootstrap_provider::VerifiedProviderAssertion,
    bootstrap_receipts::{ReceiptError, VerifiedReceiptChain, timestamp},
};
use chrono::{DateTime, Utc};

/// Intermediate checked lineage only, not a BoundBootstrapSubject or Session.
/// Borrows sealed provider/policy and cryptographically verified receipts.
/// Current DB and registry rechecks are still mandatory at bind/consume.
pub(crate) struct ProviderReceiptLineage<'a> {
    chain: &'a VerifiedReceiptChain,
    policy: &'a BootstrapPolicy,
    assertion: &'a VerifiedProviderAssertion,
}
impl<'a> ProviderReceiptLineage<'a> {
    pub(crate) fn chain(&self) -> &VerifiedReceiptChain {
        self.chain
    }
    pub(crate) fn policy(&self) -> &BootstrapPolicy {
        self.policy
    }
    pub(crate) fn assertion(&self) -> &VerifiedProviderAssertion {
        self.assertion
    }
}

/// No raw JWT/JSON/role bool/configured owner is accepted as provider authority.
/// This returns only an intermediate lineage gate; it cannot issue authority.
pub(crate) fn check_provider_lineage<'a>(
    chain: &'a VerifiedReceiptChain,
    policy: &'a BootstrapPolicy,
    assertion: &'a VerifiedProviderAssertion,
    now: DateTime<Utc>,
) -> Result<ProviderReceiptLineage<'a>, ReceiptError> {
    assertion
        .ensure_policy_current(policy, now.timestamp())
        .map_err(|_| ReceiptError::Trust)?;
    let c = chain.candidate();
    let n = chain.nomination();
    let f = chain.final_receipt();
    let p = policy.document();
    if c.deployment_id != p.deployment_id
        || c.audience != p.bootstrap_audience
        || c.client_id != p.client_id
        || c.identity_bot_id != p.identity_bot_id
        || c.policy_version != p.version
        || c.policy_sha256 != policy.policy_sha256()
        || c.trust_registry_version != policy.issuer_registry_version()
        || c.mac_key_version != p.mac_key_version
        || c.provider_subject != assertion.provider_subject()
        || c.nonce_hash != assertion.nonce_hash()
        || c.proof_mac != assertion.proof_mac()
        || timestamp(&c.verified_at)?.timestamp() != assertion.verified_at()
        || timestamp(&c.expires_at)?.timestamp() > assertion.expires_at()
        || c.signature.issuer_id != p.signing_issuer_id
        || c.signature.key_id != p.signing_key_id
        || c.signature.key_version != p.signing_key_version
        || n.signature.issuer_id != p.nomination_signing_issuer_id
        || n.signature.key_id != p.nomination_signing_key_id
        || n.signature.key_version != p.nomination_signing_key_version
        || n.reviewer_registry_version != policy.reviewer_registry_version()
        || p.signing_issuer_id == p.nomination_signing_issuer_id
        || n.reviewer_identity_ref == n.signature.issuer_id
        || now < timestamp(&p.not_before)?
        || now >= timestamp(&p.expires_at)?
        || timestamp(&f.expires_at)? > timestamp(&p.expires_at)?
        || now >= timestamp(&f.expires_at)?
    {
        return Err(ReceiptError::Binding);
    }
    Ok(ProviderReceiptLineage {
        chain,
        policy,
        assertion,
    })
}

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

use crate::identity::{
    bootstrap_receipts::{hex, receipt_digest},
    bootstrap_storage::{
        AdmissionRow, AdmissionState, ContextRow, ContextState, IdentityAdmission, Locked,
        ReceiptKind, ReceiptRecord,
    },
    store::{DbUtc, IdentityUnitOfWork},
};

/// These fields are references to nonconstructible actual SQL locks, not row DTOs.
/// The service cannot replace a missing lock with JSON or an asserted success.
pub(crate) struct LockedReceiptInputs<'a> {
    pub(crate) context: &'a Locked<ContextRow>,
    pub(crate) admission: &'a Locked<AdmissionRow>,
    pub(crate) candidate: &'a Locked<ReceiptRecord>,
    pub(crate) nomination: &'a Locked<ReceiptRecord>,
    pub(crate) final_receipt: &'a Locked<ReceiptRecord>,
}
/// Intermediate same-UOW equality/expiry check; not current external readiness,
/// authenticated context, provider reservation or identity/Session admission.
pub(crate) struct LockedReceiptLineage<'a> {
    lineage: ProviderReceiptLineage<'a>,
    inputs: LockedReceiptInputs<'a>,
}
impl<'a> LockedReceiptLineage<'a> {
    pub(crate) fn lineage(&self) -> &ProviderReceiptLineage<'a> {
        &self.lineage
    }
    pub(crate) fn inputs(&self) -> &LockedReceiptInputs<'a> {
        &self.inputs
    }
}

pub(crate) fn check_locked_lineage<'a>(
    lineage: ProviderReceiptLineage<'a>,
    inputs: LockedReceiptInputs<'a>,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
) -> Result<LockedReceiptLineage<'a>, ReceiptError> {
    if !uow.matches_binding(clock.binding())
        || !inputs.context.matches(uow)
        || !inputs.admission.matches(uow)
        || !inputs.candidate.matches(uow)
        || !inputs.nomination.matches(uow)
        || !inputs.final_receipt.matches(uow)
    {
        return Err(ReceiptError::Binding);
    }
    let c = lineage.chain.candidate();
    let n = lineage.chain.nomination();
    let f = lineage.chain.final_receipt();
    let ctx = inputs.context.row();
    let adm = inputs.admission.row();
    let now = clock.value();
    let equal_i = |i: i64, u: u64| i > 0 && u64::try_from(i).ok() == Some(u);
    if !ctx.valid()
        || !adm.valid()
        || ctx.state != ContextState::Bound
        || adm.state != AdmissionState::Bound
        || ctx.consume_receipt_id.is_some()
        || adm.consume_receipt_id.is_some()
        || ctx.id != c.context_id
        || adm.context_id != ctx.id
        || adm.id != c.admission_id
        || ctx.admission_id.as_deref() != Some(adm.id.as_str())
        || ctx.candidate_receipt_id.as_deref() != Some(c.receipt_id.as_str())
        || ctx.final_receipt_id.as_deref() != Some(f.receipt_id.as_str())
        || adm.final_receipt_id.as_deref() != Some(f.receipt_id.as_str())
        || ctx.deployment_id != c.deployment_id
        || adm.deployment_id != ctx.deployment_id
        || adm.identity_id != c.identity_id
        || !equal_i(adm.identity_epoch, c.identity_epoch)
        || match adm.identity_admission {
            IdentityAdmission::CreateReserved => {
                c.identity_admission != "CREATE_RESERVED"
                    || adm.existing_provider_binding_id.is_some()
                    || adm.existing_provider_binding_version.is_some()
            }
            IdentityAdmission::ExistingExactBinding => {
                c.identity_admission != "EXISTING_EXACT_BINDING"
                    || adm.existing_provider_binding_id.is_none()
                    || adm.existing_provider_binding_version.is_none()
            }
        }
        || adm.provider != "TELEGRAM"
        || adm.provider_subject != c.provider_subject
        || adm.audience != c.audience
        || ctx.bootstrap_audience != c.audience
        || ctx.client_id != c.client_id
        || adm.client_id != c.client_id
        || ctx.identity_bot_id != c.identity_bot_id
        || ctx.nonce_hash != c.nonce_hash
        || adm.nonce_hash != c.nonce_hash
        || adm.assertion_mac != c.proof_mac
        || ctx.policy_sha256 != c.policy_sha256
        || adm.policy_sha256 != c.policy_sha256
        || !equal_i(ctx.policy_version, c.policy_version)
        || !equal_i(adm.policy_version, c.policy_version)
        || !equal_i(ctx.trust_registry_version, c.trust_registry_version)
        || !equal_i(adm.trust_registry_version, c.trust_registry_version)
        || !equal_i(ctx.mac_key_version, c.mac_key_version)
        || !equal_i(adm.mac_key_version, c.mac_key_version)
        || !equal_i(ctx.auth_generation, c.auth_generation)
        || !equal_i(adm.auth_generation, c.auth_generation)
        || adm.nomination_digest.as_deref() != Some(n.nomination_digest.as_str())
        || adm.prospective_project_id.as_deref() != Some(n.prospective_project_id.as_str())
        || adm.provider_key_id != lineage.assertion.key_id()
        || adm.provider_key_sha256 != lineage.assertion.key_sha256()
        || adm.jwks_sha256 != lineage.assertion.jwks_sha256()
        || adm.provider_issued_at != lineage.assertion.issued_at()
        || adm.provider_expires_at != lineage.assertion.expires_at()
        || adm.verified_at != timestamp(&c.verified_at)?
        || now >= ctx.expires_at
        || now >= adm.expires_at
        || now >= timestamp(&f.expires_at)?
        || timestamp(&f.expires_at)? > ctx.expires_at
        || timestamp(&f.expires_at)? > adm.expires_at
    {
        return Err(ReceiptError::Binding);
    }
    for (record, id, kind, body, digest) in [
        (
            inputs.candidate.row(),
            &c.receipt_id,
            ReceiptKind::Candidate,
            serde_json::to_value(c),
            receipt_digest(c),
        ),
        (
            inputs.nomination.row(),
            &n.receipt_id,
            ReceiptKind::Nomination,
            serde_json::to_value(n),
            receipt_digest(n),
        ),
        (
            inputs.final_receipt.row(),
            &f.receipt_id,
            ReceiptKind::Final,
            serde_json::to_value(f),
            receipt_digest(f),
        ),
    ] {
        if record.id != *id
            || record.kind != kind
            || record.context_id != ctx.id
            || record.deployment_id != ctx.deployment_id
            || record.body != body.map_err(|_| ReceiptError::Shape)?
            || record.body_sha256 != hex(&digest?)
        {
            return Err(ReceiptError::Binding);
        }
    }
    Ok(LockedReceiptLineage { lineage, inputs })
}

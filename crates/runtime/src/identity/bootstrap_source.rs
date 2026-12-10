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
    policy
        .ensure_valid_at(now.timestamp())
        .map_err(|_| ReceiptError::Trust)?;
    let key_for = |nomination| -> Result<ed25519_dalek::VerifyingKey, ReceiptError> {
        use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
        let issuer = policy
            .signing_issuer(nomination, now.timestamp())
            .map_err(|_| ReceiptError::Trust)?;
        let decoded = URL_SAFE_NO_PAD
            .decode(&issuer.public_key)
            .map_err(|_| ReceiptError::Trust)?;
        let bytes: [u8; 32] = decoded.try_into().map_err(|_| ReceiptError::Trust)?;
        ed25519_dalek::VerifyingKey::from_bytes(&bytes).map_err(|_| ReceiptError::Trust)
    };
    let vk = key_for(false)?;
    let nk = key_for(true)?;
    crate::identity::bootstrap_receipts::verify_candidate_signature(chain.candidate(), &vk)?;
    crate::identity::bootstrap_receipts::verify_nomination_signature(chain.nomination(), &nk)?;
    crate::identity::bootstrap_receipts::verify_final_signature(chain.final_receipt(), &vk)?;
    policy
        .reviewer(
            &chain.nomination().reviewer_id,
            &chain.nomination().reviewer_identity_ref,
            &chain.candidate().identity_id,
            now.timestamp(),
        )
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

use crate::identity::bootstrap_receipts::{
    BootstrapNominationSourceReceipt, Signature, VerifiedTelegramCandidateReceipt,
    nomination_digest, signing_message, verify_candidate_signature,
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::SecondsFormat;
use ed25519_dalek::Signer;

fn fresh_id() -> Result<String, ReceiptError> {
    let mut bytes = [0u8; 32];
    getrandom::getrandom(&mut bytes).map_err(|_| ReceiptError::Trust)?;
    Ok(hex(&bytes))
}
fn signature_metadata(policy: &BootstrapPolicy, nomination: bool) -> Signature {
    let p = policy.document();
    Signature {
        issuer_id: if nomination {
            p.nomination_signing_issuer_id.clone()
        } else {
            p.signing_issuer_id.clone()
        },
        key_id: if nomination {
            p.nomination_signing_key_id.clone()
        } else {
            p.signing_key_id.clone()
        },
        key_version: if nomination {
            p.nomination_signing_key_version
        } else {
            p.signing_key_version
        },
        algorithm: "Ed25519".into(),
        value: URL_SAFE_NO_PAD.encode([0u8; 64]),
    }
}
fn sign<T: serde::Serialize>(
    policy: &BootstrapPolicy,
    nomination: bool,
    now: DateTime<Utc>,
    r: &T,
    domain: &[u8],
) -> Result<String, ReceiptError> {
    let message = signing_message(r, domain)?;
    policy
        .with_signing_key(nomination, now.timestamp(), |key| {
            URL_SAFE_NO_PAD.encode(key.sign(&message).to_bytes())
        })
        .map_err(|_| ReceiptError::Trust)
}
fn verifier_key(
    policy: &BootstrapPolicy,
    now: DateTime<Utc>,
) -> Result<ed25519_dalek::VerifyingKey, ReceiptError> {
    let i = policy
        .signing_issuer(false, now.timestamp())
        .map_err(|_| ReceiptError::Trust)?;
    let b: [u8; 32] = URL_SAFE_NO_PAD
        .decode(&i.public_key)
        .map_err(|_| ReceiptError::Trust)?
        .try_into()
        .map_err(|_| ReceiptError::Trust)?;
    ed25519_dalek::VerifyingKey::from_bytes(&b).map_err(|_| ReceiptError::Trust)
}
fn stamp(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// Early candidate issuance uses ONLY sealed actual provider verification and
/// actual same-primary SQL reservation/context rows. Generated ID is not a claim.
/// Service must execute the current readiness/privacy/provider-key recheck and
/// persist through S4 CAS; this early receipt itself grants no Session/role.
pub(crate) fn issue_candidate(
    authenticated: &AuthenticatedBootstrapContext,
    policy: &BootstrapPolicy,
    assertion: &VerifiedProviderAssertion,
    context: &Locked<ContextRow>,
    pending: &crate::identity::bootstrap_storage::PendingCandidate,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
) -> Result<VerifiedTelegramCandidateReceipt, ReceiptError> {
    let admission = pending.admission();
    authenticated
        .ensure_current(uow, clock, context, policy)
        .map_err(|_| ReceiptError::Trust)?;
    let now = clock.value();
    policy
        .ensure_valid_at(now.timestamp())
        .map_err(|_| ReceiptError::Trust)?;
    assertion
        .ensure_policy_current(policy, now.timestamp())
        .map_err(|_| ReceiptError::Trust)?;
    let ctx = context.row();
    let a = admission.row();
    let p = policy.document();
    if !context.matches(uow)
        || !admission.matches(uow)
        || !uow.matches_binding(clock.binding())
        || !ctx.valid()
        || !a.valid()
        || !matches!(ctx.state, ContextState::Issued | ContextState::Verified)
        || a.state != AdmissionState::Verified
        || ctx.consume_receipt_id.is_some()
        || a.consume_receipt_id.is_some()
        || ctx.id != a.context_id
        || ctx.deployment_id != p.deployment_id
        || a.deployment_id != p.deployment_id
        || ctx.bootstrap_audience != p.bootstrap_audience
        || a.audience != p.bootstrap_audience
        || ctx.client_id != p.client_id
        || a.client_id != p.client_id
        || ctx.identity_bot_id != p.identity_bot_id
        || ctx.nonce_hash != assertion.nonce_hash()
        || a.nonce_hash != assertion.nonce_hash()
        || a.provider != "TELEGRAM"
        || a.provider_subject != assertion.provider_subject()
        || a.assertion_mac != assertion.proof_mac()
        || a.provider_key_id != assertion.key_id()
        || a.provider_key_sha256 != assertion.key_sha256()
        || a.jwks_sha256 != assertion.jwks_sha256()
        || a.provider_issued_at != assertion.issued_at()
        || a.provider_expires_at != assertion.expires_at()
        || a.verified_at.timestamp() != assertion.verified_at()
        || ctx.policy_sha256 != policy.policy_sha256()
        || a.policy_sha256 != policy.policy_sha256()
        || u64::try_from(ctx.policy_version).ok() != Some(p.version)
        || ctx.policy_version != a.policy_version
        || u64::try_from(ctx.trust_registry_version).ok() != Some(policy.issuer_registry_version())
        || ctx.trust_registry_version != a.trust_registry_version
        || u64::try_from(ctx.mac_key_version).ok() != Some(p.mac_key_version)
        || ctx.mac_key_version != a.mac_key_version
        || ctx.auth_generation != a.auth_generation
    {
        return Err(ReceiptError::Binding);
    }
    let verifier = policy
        .signing_issuer(false, now.timestamp())
        .map_err(|_| ReceiptError::Trust)?;
    let expires = ctx
        .expires_at
        .min(a.expires_at)
        .min(DateTime::from_timestamp(assertion.expires_at(), 0).ok_or(ReceiptError::Shape)?)
        .min(timestamp(&p.expires_at)?)
        .min(timestamp(&verifier.expires_at)?);
    if now >= expires {
        return Err(ReceiptError::Expired);
    }
    let mut c = VerifiedTelegramCandidateReceipt {
        receipt_id: fresh_id()?,
        kind: "VERIFIED_TELEGRAM_CANDIDATE".into(),
        deployment_id: p.deployment_id.clone(),
        context_id: ctx.id.clone(),
        admission_id: a.id.clone(),
        identity_id: a.identity_id.clone(),
        identity_admission: match a.identity_admission {
            IdentityAdmission::CreateReserved => "CREATE_RESERVED",
            IdentityAdmission::ExistingExactBinding => "EXISTING_EXACT_BINDING",
        }
        .into(),
        identity_link_receipt_id: (),
        identity_epoch: u64::try_from(a.identity_epoch).map_err(|_| ReceiptError::Shape)?,
        provider: "TELEGRAM".into(),
        provider_subject: assertion.provider_subject().into(),
        audience: p.bootstrap_audience.clone(),
        identity_bot_id: p.identity_bot_id.clone(),
        client_id: p.client_id.clone(),
        nonce_hash: assertion.nonce_hash().into(),
        proof_mac: assertion.proof_mac().into(),
        mac_key_version: p.mac_key_version,
        policy_version: p.version,
        policy_sha256: policy.policy_sha256().into(),
        trust_registry_version: policy.issuer_registry_version(),
        verified_at: stamp(a.verified_at),
        expires_at: stamp(expires),
        signature: signature_metadata(policy, false),
        auth_generation: u64::try_from(a.auth_generation).map_err(|_| ReceiptError::Shape)?,
    };
    c.validate()?;
    c.signature.value = sign(policy, false, now, &c, b"BOOT_CANDIDATE_V1")?;
    Ok(c)
}

/// Authenticated fixed installed nomination signer is the validated policy's
/// scoped service key. No caller-supplied subject/project/reviewer is accepted.
/// One immutable nomination is persisted by the caller's S4 CAS before delivery.
pub(crate) fn issue_nomination(
    authenticated: &AuthenticatedBootstrapContext,
    policy: &BootstrapPolicy,
    candidate: &VerifiedTelegramCandidateReceipt,
    context: &Locked<ContextRow>,
    admission: &Locked<AdmissionRow>,
    stored_candidate: &Locked<ReceiptRecord>,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
) -> Result<BootstrapNominationSourceReceipt, ReceiptError> {
    authenticated
        .ensure_current(uow, clock, context, policy)
        .map_err(|_| ReceiptError::Trust)?;
    let now = clock.value();
    let ctx = context.row();
    let a = admission.row();
    let r = stored_candidate.row();
    let c = candidate;
    policy
        .ensure_valid_at(now.timestamp())
        .map_err(|_| ReceiptError::Trust)?;
    verify_candidate_signature(c, &verifier_key(policy, now)?)?;
    candidate_matches_rows(c, ctx, a)?;
    if !context.matches(uow)
        || !admission.matches(uow)
        || !stored_candidate.matches(uow)
        || !uow.matches_binding(clock.binding())
        || ctx.state != ContextState::Verified
        || a.state != AdmissionState::Verified
        || ctx.id != c.context_id
        || a.id != c.admission_id
        || a.context_id != ctx.id
        || a.identity_id != c.identity_id
        || ctx.candidate_receipt_id.as_deref() != Some(c.receipt_id.as_str())
        || a.nomination_digest.is_some()
        || a.prospective_project_id.is_some()
        || ctx.consume_receipt_id.is_some()
        || a.consume_receipt_id.is_some()
        || r.kind != ReceiptKind::Candidate
        || r.id != c.receipt_id
        || r.context_id != ctx.id
        || r.deployment_id != c.deployment_id
        || r.body != serde_json::to_value(c).map_err(|_| ReceiptError::Shape)?
        || r.body_sha256 != hex(&receipt_digest(c)?)
        || c.policy_sha256 != policy.policy_sha256()
        || c.policy_version != policy.document().version
        || c.trust_registry_version != policy.issuer_registry_version()
        || c.signature.issuer_id != policy.document().signing_issuer_id
        || c.signature.key_id != policy.document().signing_key_id
        || c.signature.key_version != policy.document().signing_key_version
        || u64::try_from(ctx.auth_generation).ok() != Some(c.auth_generation)
        || ctx.auth_generation != a.auth_generation
        || now >= ctx.expires_at
        || now >= a.expires_at
        || now >= timestamp(&c.expires_at)?
    {
        return Err(ReceiptError::Binding);
    }
    let reviewer = policy
        .eligible_reviewer(&c.identity_id, now.timestamp())
        .map_err(|_| ReceiptError::Trust)?;
    let issuer = policy
        .signing_issuer(true, now.timestamp())
        .map_err(|_| ReceiptError::Trust)?;
    let expires = timestamp(&c.expires_at)?
        .min(ctx.expires_at)
        .min(a.expires_at)
        .min(timestamp(&issuer.expires_at)?)
        .min(timestamp(&reviewer.expires_at)?)
        .min(timestamp(&policy.document().expires_at)?);
    if now >= expires {
        return Err(ReceiptError::Expired);
    }
    let mut n = BootstrapNominationSourceReceipt {
        receipt_id: fresh_id()?,
        kind: "BOOTSTRAP_NOMINATION".into(),
        candidate_receipt_id: c.receipt_id.clone(),
        context_id: c.context_id.clone(),
        subject_id: c.identity_id.clone(),
        bootstrap_audience: c.audience.clone(),
        prospective_project_id: fresh_id()?,
        nomination_digest: "00".repeat(32),
        issued_at: stamp(now),
        expires_at: stamp(expires),
        signature: signature_metadata(policy, true),
        reviewer_id: reviewer.reviewer_id.clone(),
        reviewer_identity_ref: reviewer.identity_ref.clone(),
        reviewer_registry_version: policy.reviewer_registry_version(),
    };
    n.nomination_digest = hex(&nomination_digest(&n)?);
    n.validate()?;
    n.signature.value = sign(policy, true, now, &n, b"BOOT_NOMINATION_V1")?;
    Ok(n)
}

fn candidate_matches_rows(
    c: &VerifiedTelegramCandidateReceipt,
    ctx: &ContextRow,
    a: &AdmissionRow,
) -> Result<(), ReceiptError> {
    let n = |v: i64| u64::try_from(v).ok();
    if !ctx.valid()
        || !a.valid()
        || ctx.id != c.context_id
        || a.id != c.admission_id
        || a.context_id != ctx.id
        || a.identity_id != c.identity_id
        || n(a.identity_epoch) != Some(c.identity_epoch)
        || ctx.deployment_id != c.deployment_id
        || a.deployment_id != c.deployment_id
        || ctx.bootstrap_audience != c.audience
        || a.audience != c.audience
        || ctx.client_id != c.client_id
        || a.client_id != c.client_id
        || ctx.identity_bot_id != c.identity_bot_id
        || ctx.nonce_hash != c.nonce_hash
        || a.nonce_hash != c.nonce_hash
        || a.provider != "TELEGRAM"
        || a.provider_subject != c.provider_subject
        || a.assertion_mac != c.proof_mac
        || ctx.policy_sha256 != c.policy_sha256
        || a.policy_sha256 != c.policy_sha256
        || n(ctx.policy_version) != Some(c.policy_version)
        || n(a.policy_version) != Some(c.policy_version)
        || n(ctx.mac_key_version) != Some(c.mac_key_version)
        || n(a.mac_key_version) != Some(c.mac_key_version)
        || n(ctx.trust_registry_version) != Some(c.trust_registry_version)
        || n(a.trust_registry_version) != Some(c.trust_registry_version)
        || n(ctx.auth_generation) != Some(c.auth_generation)
        || n(a.auth_generation) != Some(c.auth_generation)
        || a.verified_at != timestamp(&c.verified_at)?
        || timestamp(&c.expires_at)? > ctx.expires_at
        || timestamp(&c.expires_at)? > a.expires_at
        || match a.identity_admission {
            IdentityAdmission::CreateReserved => {
                c.identity_admission != "CREATE_RESERVED"
                    || a.existing_provider_binding_id.is_some()
                    || a.existing_provider_binding_version.is_some()
            }
            IdentityAdmission::ExistingExactBinding => {
                c.identity_admission != "EXISTING_EXACT_BINDING"
                    || a.existing_provider_binding_id.is_none()
                    || a.existing_provider_binding_version.is_none()
            }
        }
    {
        return Err(ReceiptError::Binding);
    }
    Ok(())
}

/// Bind an already persisted candidate and nomination, preserving their immutable
/// addressed project/reviewer/expiry. No client refs alone can sign this receipt.
pub(crate) fn issue_final(
    authenticated: &AuthenticatedBootstrapContext,
    policy: &BootstrapPolicy,
    candidate: &VerifiedTelegramCandidateReceipt,
    nomination: &BootstrapNominationSourceReceipt,
    context: &Locked<ContextRow>,
    admission: &Locked<AdmissionRow>,
    stored_candidate: &Locked<ReceiptRecord>,
    stored_nomination: &Locked<ReceiptRecord>,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
) -> Result<crate::identity::bootstrap_receipts::VerifiedTelegramBootstrapReceipt, ReceiptError> {
    authenticated
        .ensure_current(uow, clock, context, policy)
        .map_err(|_| ReceiptError::Trust)?;
    let now = clock.value();
    let ctx = context.row();
    let a = admission.row();
    let c = candidate;
    let n = nomination;
    candidate_matches_rows(c, ctx, a)?;
    policy
        .ensure_valid_at(now.timestamp())
        .map_err(|_| ReceiptError::Trust)?;
    let reviewer = policy
        .reviewer(
            &n.reviewer_id,
            &n.reviewer_identity_ref,
            &c.identity_id,
            now.timestamp(),
        )
        .map_err(|_| ReceiptError::Trust)?;
    if !context.matches(uow)
        || !admission.matches(uow)
        || !stored_candidate.matches(uow)
        || !stored_nomination.matches(uow)
        || !uow.matches_binding(clock.binding())
        || ctx.state != ContextState::Verified
        || a.state != AdmissionState::Verified
        || ctx.consume_receipt_id.is_some()
        || a.consume_receipt_id.is_some()
        || ctx.candidate_receipt_id.as_deref() != Some(c.receipt_id.as_str())
        || a.nomination_digest.as_deref() != Some(n.nomination_digest.as_str())
        || a.prospective_project_id.as_deref() != Some(n.prospective_project_id.as_str())
        || c.policy_sha256 != policy.policy_sha256()
        || c.policy_version != policy.document().version
        || c.trust_registry_version != policy.issuer_registry_version()
        || n.reviewer_registry_version != policy.reviewer_registry_version()
        || n.signature.issuer_id != policy.document().nomination_signing_issuer_id
        || n.signature.key_id != policy.document().nomination_signing_key_id
        || n.signature.key_version != policy.document().nomination_signing_key_version
        || c.signature.issuer_id != policy.document().signing_issuer_id
        || c.signature.key_id != policy.document().signing_key_id
        || c.signature.key_version != policy.document().signing_key_version
    {
        return Err(ReceiptError::Binding);
    }
    for (r, id, kind, body, digest) in [
        (
            stored_candidate.row(),
            &c.receipt_id,
            ReceiptKind::Candidate,
            serde_json::to_value(c),
            receipt_digest(c),
        ),
        (
            stored_nomination.row(),
            &n.receipt_id,
            ReceiptKind::Nomination,
            serde_json::to_value(n),
            receipt_digest(n),
        ),
    ] {
        if r.id != *id
            || r.kind != kind
            || r.context_id != ctx.id
            || r.deployment_id != ctx.deployment_id
            || r.body != body.map_err(|_| ReceiptError::Shape)?
            || r.body_sha256 != hex(&digest?)
        {
            return Err(ReceiptError::Binding);
        }
    }
    let vi = policy
        .signing_issuer(false, now.timestamp())
        .map_err(|_| ReceiptError::Trust)?;
    let ni = policy
        .signing_issuer(true, now.timestamp())
        .map_err(|_| ReceiptError::Trust)?;
    let decoded: [u8; 32] = URL_SAFE_NO_PAD
        .decode(&ni.public_key)
        .map_err(|_| ReceiptError::Trust)?
        .try_into()
        .map_err(|_| ReceiptError::Trust)?;
    let nk = ed25519_dalek::VerifyingKey::from_bytes(&decoded).map_err(|_| ReceiptError::Trust)?;
    verify_candidate_signature(c, &verifier_key(policy, now)?)?;
    crate::identity::bootstrap_receipts::verify_nomination_signature(n, &nk)?;
    let expires = timestamp(&c.expires_at)?
        .min(timestamp(&n.expires_at)?)
        .min(ctx.expires_at)
        .min(a.expires_at)
        .min(timestamp(&vi.expires_at)?)
        .min(timestamp(&ni.expires_at)?)
        .min(timestamp(&reviewer.expires_at)?)
        .min(timestamp(&policy.document().expires_at)?);
    if now >= expires {
        return Err(ReceiptError::Expired);
    }
    let mut body = serde_json::to_value(c).map_err(|_| ReceiptError::Shape)?;
    let obj = body.as_object_mut().ok_or(ReceiptError::Shape)?;
    obj.insert("receipt_id".into(), fresh_id()?.into());
    obj.insert("kind".into(), "INDEPENDENT_TELEGRAM_BOOTSTRAP".into());
    obj.insert("nomination_receipt_id".into(), n.receipt_id.clone().into());
    for key in [
        "nomination_digest",
        "prospective_project_id",
        "reviewer_id",
        "reviewer_identity_ref",
        "reviewer_registry_version",
    ] {
        obj.insert(
            key.into(),
            serde_json::to_value(n).map_err(|_| ReceiptError::Shape)?[key].clone(),
        );
    }
    obj.insert("expires_at".into(), stamp(expires).into());
    let mut f: crate::identity::bootstrap_receipts::VerifiedTelegramBootstrapReceipt =
        serde_json::from_value(body).map_err(|_| ReceiptError::Shape)?;
    f.signature = signature_metadata(policy, false);
    f.signature.value = sign(policy, false, now, &f, b"BOOT_TELEGRAM_V1")?;
    crate::identity::bootstrap_receipts::verify_chain(
        c.clone(),
        n.clone(),
        f.clone(),
        &verifier_key(policy, now)?,
        &nk,
        now,
    )?;
    Ok(f)
}

use crate::identity::bootstrap_service::AuthenticatedBootstrapContext;

/// Validated current source preparation. Native fields remain private here until
/// S4 supplies its move-only pending-consume/completion-obligation capability.
/// Preparing this object alone cannot give any caller a native subject/ingress.
pub(crate) struct PreparedBootstrapSource<'a> {
    authenticated: &'a AuthenticatedBootstrapContext,
    locked: LockedReceiptLineage<'a>,
    binding: crate::identity::store::UowBinding,
}
impl<'a> PreparedBootstrapSource<'a> {
    pub(crate) fn context_id(&self) -> &str {
        self.authenticated.context_id()
    }
    pub(crate) fn admission_id(&self) -> &str {
        &self.locked.inputs.admission.row().id
    }
    pub(crate) fn final_receipt_digest(&self) -> [u8; 32] {
        self.locked.lineage.chain.digest()
    }
    pub(crate) fn ensure_current(
        &self,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
    ) -> Result<(), ReceiptError> {
        if !uow.matches_binding(&self.binding) {
            return Err(ReceiptError::Binding);
        }
        self.authenticated
            .ensure_current(
                uow,
                clock,
                self.locked.inputs.context,
                self.locked.lineage.policy,
            )
            .map_err(|_| ReceiptError::Trust)?;
        if clock.value() >= timestamp(&self.locked.lineage.chain.final_receipt().expires_at)? {
            return Err(ReceiptError::Expired);
        }
        Ok(())
    }
}

/// Joins the genuine S1 current context capability, S3 provider/policy, and S4
/// current primary SQL locks. It cannot consume Session or return native authority
/// until the pending-consume obligation is installed in that same transaction.
pub(crate) fn prepare_bound_source<'a>(
    authenticated: &'a AuthenticatedBootstrapContext,
    locked: LockedReceiptLineage<'a>,
    provider: &crate::identity::bootstrap_storage::ProviderIdentityLock,
    schema: &crate::identity::bootstrap_storage::SchemaGate,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
) -> Result<PreparedBootstrapSource<'a>, ReceiptError> {
    authenticated
        .ensure_current(uow, clock, locked.inputs.context, locked.lineage.policy)
        .map_err(|_| ReceiptError::Trust)?;
    if !uow.matches_binding(provider.binding())
        || !schema.matches(uow)
        || !uow.matches_binding(clock.binding())
    {
        return Err(ReceiptError::Binding);
    }
    let c = locked.lineage.chain.candidate();
    let a = locked.inputs.admission.row();
    let tuple = provider.tuple();
    if tuple.provider() != "TELEGRAM"
        || tuple.provider_subject() != c.provider_subject
        || tuple.audience() != c.audience
    {
        return Err(ReceiptError::Binding);
    }
    use crate::identity::principal::{IdentityState, ProviderBindingState};
    match (
        a.identity_admission,
        provider.identity(),
        provider.provider(),
    ) {
        (IdentityAdmission::CreateReserved, None, None) => {
            if a.identity_epoch != 1
                || a.existing_provider_binding_id.is_some()
                || a.existing_provider_binding_version.is_some()
            {
                return Err(ReceiptError::Binding);
            }
        }
        (IdentityAdmission::ExistingExactBinding, Some(identity), Some(binding)) => {
            if identity.state() != IdentityState::Established
                || binding.state() != ProviderBindingState::Verified
                || identity.id().as_str() != a.identity_id
                || identity.epoch().to_pg_i64().ok() != Some(a.identity_epoch)
                || a.existing_provider_binding_id.as_deref() != Some(binding.id().as_str())
                || super::super::principal::positive_to_pg_i64(binding.version()).ok()
                    != a.existing_provider_binding_version
            {
                return Err(ReceiptError::Binding);
            }
        }
        _ => return Err(ReceiptError::Binding),
    }
    let prepared = PreparedBootstrapSource {
        authenticated,
        locked,
        binding: uow.binding(),
    };
    prepared.ensure_current(uow, clock)?;
    Ok(prepared)
}

use super::{BoundBootstrapSubject, TrustedSessionIngress};
use crate::identity::bootstrap_storage::PendingConsume;

/// The only release of native bootstrap authority retains the outstanding native
/// consume obligation. Native fields are private and nonclone/nonserde.
pub(crate) struct BoundBootstrapSource {
    bound: BoundBootstrapSubject,
    ingress: TrustedSessionIngress,
    pending: PendingConsume,
    binding: crate::identity::store::UowBinding,
}
impl BoundBootstrapSource {
    /// Repeat real current storage/runtime/policy guards before native use.
    /// The cached CurrentBinding is not a replacement for these checks.
    pub(crate) fn native<'a>(
        &'a self,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
        context: &Locked<ContextRow>,
        admission: &Locked<AdmissionRow>,
        authenticated: &AuthenticatedBootstrapContext,
        policy: &BootstrapPolicy,
    ) -> Result<(&'a BoundBootstrapSubject, &'a TrustedSessionIngress), ReceiptError> {
        if !uow.matches_binding(&self.binding) {
            return Err(ReceiptError::Binding);
        }
        self.pending
            .ensure_current(uow, clock, context, admission, authenticated, policy)
            .map_err(|_| ReceiptError::Trust)?;
        let c = crate::identity::bootstrap_receipts::parse_candidate(
            &serde_json::to_vec(&self.pending.candidate().row().body)
                .map_err(|_| ReceiptError::Shape)?,
        )?;
        let n = crate::identity::bootstrap_receipts::parse_nomination(
            &serde_json::to_vec(&self.pending.nomination().row().body)
                .map_err(|_| ReceiptError::Shape)?,
        )?;
        let f = crate::identity::bootstrap_receipts::parse_final(
            &serde_json::to_vec(&self.pending.final_receipt().row().body)
                .map_err(|_| ReceiptError::Shape)?,
        )?;
        let (vk, nk) = current_keys(policy, clock.value())?;
        let chain =
            crate::identity::bootstrap_receipts::verify_chain(c, n, f, &vk, &nk, clock.value())?;
        if chain.digest() != self.bound.final_receipt_digest() {
            return Err(ReceiptError::Binding);
        }
        // S1's authenticated guard reloads immutable policy/current registry pins.
        policy
            .reviewer(
                &chain.nomination().reviewer_id,
                &chain.nomination().reviewer_identity_ref,
                &chain.candidate().identity_id,
                clock.value().timestamp(),
            )
            .map_err(|_| ReceiptError::Trust)?;
        self.bound
            .ensure_current(clock.value())
            .map_err(|_| ReceiptError::Trust)?;
        self.ingress
            .ensure_current(clock.value())
            .map_err(|_| ReceiptError::Trust)?;
        Ok((&self.bound, &self.ingress))
    }
    /// Call S4 complete_consume with this token and actual native completion;
    /// dropping it cannot commit, even via an unrelated completion.
    pub(crate) fn into_pending(self) -> PendingConsume {
        self.pending
    }
}
fn current_keys(
    policy: &BootstrapPolicy,
    now: DateTime<Utc>,
) -> Result<(ed25519_dalek::VerifyingKey, ed25519_dalek::VerifyingKey), ReceiptError> {
    let key = |nomination| {
        let i = policy
            .signing_issuer(nomination, now.timestamp())
            .map_err(|_| ReceiptError::Trust)?;
        let b: [u8; 32] = URL_SAFE_NO_PAD
            .decode(&i.public_key)
            .map_err(|_| ReceiptError::Trust)?
            .try_into()
            .map_err(|_| ReceiptError::Trust)?;
        ed25519_dalek::VerifyingKey::from_bytes(&b).map_err(|_| ReceiptError::Trust)
    };
    Ok((key(false)?, key(true)?))
}

/// Genuine closed factory: real pending SQL consume obligation + authenticated
/// context + actual sealed provider/current policy, never IDs/flags/serde input.
/// No network is performed under these SQL locks. S3 key revalidation belongs
/// before prepare_consume; pending contains its actual locked stored snapshots.
pub(crate) fn bind_bootstrap_source(
    mut pending: PendingConsume,
    authenticated: &AuthenticatedBootstrapContext,
    policy: &BootstrapPolicy,
    assertion: &VerifiedProviderAssertion,
    context: &Locked<ContextRow>,
    admission: &Locked<AdmissionRow>,
    schema: &crate::identity::bootstrap_storage::SchemaGate,
    uow: &mut IdentityUnitOfWork,
    clock: &DbUtc,
) -> Result<BoundBootstrapSource, ReceiptError> {
    pending
        .ensure_current(uow, clock, context, admission, authenticated, policy)
        .map_err(|_| ReceiptError::Trust)?;
    let candidate = crate::identity::bootstrap_receipts::parse_candidate(
        &serde_json::to_vec(&pending.candidate().row().body).map_err(|_| ReceiptError::Shape)?,
    )?;
    let nomination = crate::identity::bootstrap_receipts::parse_nomination(
        &serde_json::to_vec(&pending.nomination().row().body).map_err(|_| ReceiptError::Shape)?,
    )?;
    let final_receipt = crate::identity::bootstrap_receipts::parse_final(
        &serde_json::to_vec(&pending.final_receipt().row().body)
            .map_err(|_| ReceiptError::Shape)?,
    )?;
    let now = clock.value();
    let (vk, nk) = current_keys(policy, now)?;
    let chain = crate::identity::bootstrap_receipts::verify_chain(
        candidate,
        nomination,
        final_receipt,
        &vk,
        &nk,
        now,
    )?;
    {
        let lineage = check_provider_lineage(&chain, policy, assertion, now)?;
        let locked = check_locked_lineage(
            lineage,
            LockedReceiptInputs {
                context,
                admission,
                candidate: pending.candidate(),
                nomination: pending.nomination(),
                final_receipt: pending.final_receipt(),
            },
            uow,
            clock,
        )?;
        let prepared = prepare_bound_source(
            authenticated,
            locked,
            pending.provider_identity(),
            schema,
            uow,
            clock,
        )?;
        prepared.ensure_current(uow, clock)?;
    }
    let c = chain.candidate();
    let n = chain.nomination();
    let f = chain.final_receipt();
    // Frozen auth192: native nomination identity IS its service-signed receipt ID.
    // Until S4 preserves this instead of allocating a different ID, fail closed.
    if pending.bootstrap_nomination_id() != n.receipt_id {
        return Err(ReceiptError::Binding);
    }
    let positive = |v: u64| -> Result<genezis_contracts::PositiveInteger, ReceiptError> {
        v.to_string().parse().map_err(|_| ReceiptError::Shape)
    };
    let opaque = |v: &str| -> Result<genezis_contracts::OpaqueId, ReceiptError> {
        genezis_contracts::OpaqueId::try_from(v.to_owned()).map_err(|_| ReceiptError::Shape)
    };
    let generation = positive(c.auth_generation)?;
    let revision = positive(c.trust_registry_version)?;
    let digest = crate::identity::bootstrap_receipts::digest_bytes(&c.policy_sha256)?;
    let issuer = policy
        .signing_issuer(false, now.timestamp())
        .map_err(|_| ReceiptError::Trust)?;
    let nom_issuer = policy
        .signing_issuer(true, now.timestamp())
        .map_err(|_| ReceiptError::Trust)?;
    let reviewer = policy
        .reviewer(
            &n.reviewer_id,
            &n.reviewer_identity_ref,
            &c.identity_id,
            now.timestamp(),
        )
        .map_err(|_| ReceiptError::Trust)?;
    let begins = timestamp(&policy.document().not_before)?
        .max(timestamp(&issuer.not_before)?)
        .max(timestamp(&nom_issuer.not_before)?)
        .max(timestamp(&reviewer.not_before)?);
    let expires = timestamp(&f.expires_at)?
        .min(timestamp(&issuer.expires_at)?)
        .min(timestamp(&nom_issuer.expires_at)?)
        .min(timestamp(&reviewer.expires_at)?);
    // Linear claim occurs only after all fallible current chain checks above.
    pending
        .claim_source(uow, clock, context, admission, authenticated, policy)
        .map_err(|_| ReceiptError::Trust)?;
    let current = std::sync::Arc::new(std::sync::Mutex::new(super::CurrentState {
        generation: generation.clone(),
        issuer_revision: revision.clone(),
        revoked: false,
        ready: true,
        issuer_scoped: true,
        reviewer_scoped: true,
        issuer_not_before: begins,
        issuer_expires_at: expires,
        binding_epoch: None,
        policy_digest: digest,
        reservation: Some(super::ReservationIds {
            identity_id: opaque(&c.identity_id)?,
            admission_id: opaque(&c.admission_id)?,
            nomination_id: opaque(&n.receipt_id)?,
            project_id: opaque(&n.prospective_project_id)?,
        }),
    }));
    let binding = || super::CurrentBinding {
        source: current.clone(),
        generation: generation.clone(),
        issuer_revision: revision.clone(),
        binding_epoch: None,
        expected_policy_digest: digest,
    };
    let audience = super::ConfiguredAudience {
        value: c.audience.clone(),
        origin: policy.document().origin.clone(),
        lineage: super::Lineage::IndependentBootstrap {
            policy_version: positive(c.policy_version)?,
            policy_sha256: digest,
        },
        // Genuine verified Telegram platform provider, with distinct independent
        // bootstrap lineage; no WebApp application binding or fixture constructor.
        provenance: super::SourceProvenance::TelegramPlatform,
    };
    let subject = super::ServerVerifiedSubject {
        audience: audience.clone(),
        provider_subject: c.provider_subject.clone(),
        context_id: opaque(&c.context_id)?,
        nonce_hash: crate::identity::bootstrap_receipts::digest_bytes(&c.nonce_hash)?,
        verified_at: timestamp(&c.verified_at)?,
        expires_at: expires,
        binding: binding(),
    };
    let bound = BoundBootstrapSubject {
        subject,
        reserved_identity_id: opaque(&c.identity_id)?,
        admission_id: opaque(&c.admission_id)?,
        nomination_id: opaque(&n.receipt_id)?,
        prospective_project_id: opaque(&n.prospective_project_id)?,
        final_receipt_digest: chain.digest(),
        identity_epoch: positive(c.identity_epoch)?,
        reviewer_id: opaque(&n.reviewer_id)?,
        reviewer_identity_ref: opaque(&n.reviewer_identity_ref)?,
    };
    let ingress = TrustedSessionIngress {
        audience,
        context_id: opaque(&c.context_id)?,
        binding: binding(),
        issued_at: timestamp(&c.verified_at)?,
        expires_at: expires,
    };
    let source = BoundBootstrapSource {
        bound,
        ingress,
        pending,
        binding: uow.binding(),
    };
    source.native(uow, clock, context, admission, authenticated, policy)?;
    Ok(source)
}

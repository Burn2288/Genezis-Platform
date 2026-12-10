//! Audience and provider proof boundaries. Parsing data never creates provenance.
// Child placement intentionally retains closed source constructors.
#[path = "bootstrap_source.rs"]
pub(crate) mod bootstrap_source;

use chrono::{DateTime, Utc};
use genezis_contracts::{OpaqueId, PositiveInteger};
use std::{
    fmt,
    sync::{Arc, Mutex},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudienceError {
    SourceUnavailable,
    InvalidEvidence,
    AudienceMismatch,
    IssuerMismatch,
    NonceMismatch,
    Expired,
    Revoked,
    IdentityConflict,
    ContextMismatch,
    CurrentStateUnavailable,
    UnsupportedRealm,
    PurposeMismatch,
    GenerationMismatch,
    EntropyUnavailable,
}
impl fmt::Display for AudienceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("IDENTITY_SOURCE_DENIED")
    }
}
impl std::error::Error for AudienceError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SourceProvenance {
    IsolatedNonProduction,
    TelegramPlatform,
}
#[derive(Clone, PartialEq, Eq)]
enum Lineage {
    Application {
        binding_id: OpaqueId,
        binding_epoch: PositiveInteger,
    },
    IndependentBootstrap {
        policy_version: PositiveInteger,
        policy_sha256: [u8; 32],
    },
}
/// Immutable configured metadata, never a public audience/authority constructor.
#[derive(Clone, PartialEq, Eq)]
pub struct ConfiguredAudience {
    value: String,
    origin: String,
    lineage: Lineage,
    provenance: SourceProvenance,
}
impl ConfiguredAudience {
    pub fn as_str(&self) -> &str {
        &self.value
    }
    pub(crate) fn origin(&self) -> &str {
        &self.origin
    }
    pub(crate) fn application_binding(&self) -> Option<(&str, &PositiveInteger)> {
        match &self.lineage {
            Lineage::Application {
                binding_id,
                binding_epoch,
            } => Some((binding_id.as_str(), binding_epoch)),
            _ => None,
        }
    }
    pub(crate) fn is_bootstrap(&self) -> bool {
        matches!(self.lineage, Lineage::IndependentBootstrap { .. })
    }
    pub(crate) fn provenance(&self) -> SourceProvenance {
        self.provenance
    }
}
fn validate_audience(value: &str, bootstrap: bool) -> Result<(), AudienceError> {
    let max = if bootstrap { 128 } else { 2048 };
    if value.is_empty() || value.chars().take(max + 1).count() > max {
        return Err(AudienceError::AudienceMismatch);
    }
    Ok(())
}
struct CurrentState {
    generation: PositiveInteger,
    issuer_revision: PositiveInteger,
    revoked: bool,
    ready: bool,
    issuer_scoped: bool,
    reviewer_scoped: bool,
    issuer_not_before: DateTime<Utc>,
    issuer_expires_at: DateTime<Utc>,
    binding_epoch: Option<PositiveInteger>,
    policy_digest: [u8; 32],
    reservation: Option<ReservationIds>,
}
#[derive(Clone)]
struct ReservationIds {
    identity_id: OpaqueId,
    admission_id: OpaqueId,
    nomination_id: OpaqueId,
    project_id: OpaqueId,
}
fn fixture_policy_digest() -> [u8; 32] {
    use sha2::{Digest, Sha256};
    Sha256::digest(b"DEV10_ISOLATED_POLICY_V1").into()
}
struct CurrentBinding {
    source: Arc<Mutex<CurrentState>>,
    generation: PositiveInteger,
    issuer_revision: PositiveInteger,
    binding_epoch: Option<PositiveInteger>,
    expected_policy_digest: [u8; 32],
}
impl CurrentBinding {
    fn check(&self, now: DateTime<Utc>) -> Result<(), AudienceError> {
        let state = self
            .source
            .lock()
            .map_err(|_| AudienceError::CurrentStateUnavailable)?;
        self.check_state(&state, now)
    }
    fn check_state(&self, state: &CurrentState, now: DateTime<Utc>) -> Result<(), AudienceError> {
        if !state.issuer_scoped {
            return Err(AudienceError::IssuerMismatch);
        }
        if now < state.issuer_not_before || now >= state.issuer_expires_at {
            return Err(AudienceError::Expired);
        }
        if state.policy_digest != self.expected_policy_digest {
            return Err(AudienceError::CurrentStateUnavailable);
        }
        if state.revoked {
            return Err(AudienceError::Revoked);
        }
        if !state.ready {
            return Err(AudienceError::CurrentStateUnavailable);
        }
        if state.generation != self.generation
            || state.issuer_revision != self.issuer_revision
            || state.binding_epoch != self.binding_epoch
        {
            return Err(AudienceError::GenerationMismatch);
        }
        Ok(())
    }
}
/// Early provider evidence only. It cannot establish identity or Session.
pub struct ServerVerifiedSubject {
    audience: ConfiguredAudience,
    provider_subject: String,
    context_id: OpaqueId,
    nonce_hash: [u8; 32],
    verified_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
    binding: CurrentBinding,
}
impl ServerVerifiedSubject {
    pub(crate) fn audience(&self) -> &ConfiguredAudience {
        &self.audience
    }
    pub(crate) fn provider(&self) -> &str {
        "TELEGRAM"
    }
    pub(crate) fn provider_subject(&self) -> &str {
        &self.provider_subject
    }
    pub(crate) fn verified_at(&self) -> DateTime<Utc> {
        self.verified_at
    }
    pub(crate) fn expires_at(&self) -> DateTime<Utc> {
        self.expires_at
    }
    pub(crate) fn context_id(&self) -> &str {
        self.context_id.as_str()
    }
    pub(crate) fn ensure_current(&self, now: DateTime<Utc>) -> Result<(), AudienceError> {
        self.binding.check(now)?;
        if now < self.verified_at || now >= self.expires_at {
            return Err(AudienceError::Expired);
        }
        Ok(())
    }
    pub(crate) fn provenance(&self) -> SourceProvenance {
        self.audience.provenance()
    }
    pub(crate) fn ensure_ingress(
        &self,
        ingress: &TrustedSessionIngress,
        now: DateTime<Utc>,
    ) -> Result<(), AudienceError> {
        self.ensure_current(now)?;
        ingress.ensure_current(now)?;
        if self.audience != ingress.audience {
            return Err(AudienceError::AudienceMismatch);
        }
        if self.context_id != ingress.context_id
            || !Arc::ptr_eq(&self.binding.source, &ingress.binding.source)
        {
            return Err(AudienceError::ContextMismatch);
        }
        Ok(())
    }
}
/// Late bound candidate/nomination/final receipt gate, distinct from early proof.
pub struct BoundBootstrapSubject {
    subject: ServerVerifiedSubject,
    reserved_identity_id: OpaqueId,
    admission_id: OpaqueId,
    nomination_id: OpaqueId,
    prospective_project_id: OpaqueId,
    final_receipt_digest: [u8; 32],
    identity_epoch: PositiveInteger,
    reviewer_id: OpaqueId,
    reviewer_identity_ref: OpaqueId,
}
impl BoundBootstrapSubject {
    pub(crate) fn reviewer_id(&self) -> &str {
        self.reviewer_id.as_str()
    }
    pub(crate) fn reviewer_identity_ref(&self) -> &str {
        self.reviewer_identity_ref.as_str()
    }
    pub(crate) fn identity_epoch(&self) -> &PositiveInteger {
        &self.identity_epoch
    }
    pub(crate) fn final_receipt_digest(&self) -> [u8; 32] {
        self.final_receipt_digest
    }
    pub(crate) fn subject(&self) -> &ServerVerifiedSubject {
        &self.subject
    }
    pub(crate) fn reserved_identity_id(&self) -> &str {
        self.reserved_identity_id.as_str()
    }
    pub(crate) fn admission_id(&self) -> &str {
        self.admission_id.as_str()
    }
    pub(crate) fn nomination_id(&self) -> &str {
        self.nomination_id.as_str()
    }
    pub(crate) fn prospective_project_id(&self) -> &str {
        self.prospective_project_id.as_str()
    }
    pub(crate) fn ensure_current(&self, now: DateTime<Utc>) -> Result<(), AudienceError> {
        self.subject.ensure_current(now)?;
        if !self.subject.audience.is_bootstrap() {
            return Err(AudienceError::PurposeMismatch);
        }
        let state = self
            .subject
            .binding
            .source
            .lock()
            .map_err(|_| AudienceError::CurrentStateUnavailable)?;
        self.subject.binding.check_state(&state, now)?;
        if !state.reviewer_scoped {
            return Err(AudienceError::SourceUnavailable);
        }
        let ids = state
            .reservation
            .as_ref()
            .ok_or(AudienceError::ContextMismatch)?;
        if ids.identity_id != self.reserved_identity_id
            || ids.admission_id != self.admission_id
            || ids.nomination_id != self.nomination_id
            || ids.project_id != self.prospective_project_id
        {
            return Err(AudienceError::ContextMismatch);
        }
        Ok(())
    }
}
/// Actual private-ingress contract. No public JSON/bool/ID constructor.
pub struct TrustedSessionIngress {
    audience: ConfiguredAudience,
    context_id: OpaqueId,
    binding: CurrentBinding,
    issued_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
}
impl TrustedSessionIngress {
    pub(crate) fn audience(&self) -> &ConfiguredAudience {
        &self.audience
    }
    pub(crate) fn context_id(&self) -> &str {
        self.context_id.as_str()
    }
    pub(crate) fn ensure_current(&self, now: DateTime<Utc>) -> Result<(), AudienceError> {
        self.binding.check(now)?;
        if now < self.issued_at || now >= self.expires_at {
            return Err(AudienceError::Expired);
        }
        Ok(())
    }
    pub(crate) fn provenance(&self) -> SourceProvenance {
        self.audience.provenance()
    }
}
/// No installed provider/private ingress/current registry exists in this package.
pub fn require_production_subject_source() -> Result<std::convert::Infallible, AudienceError> {
    Err(AudienceError::SourceUnavailable)
}
macro_rules! redacted {($($t:ty),*)=>{$(impl fmt::Debug for $t {fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result{f.write_str(concat!(stringify!($t),"([REDACTED])"))}})*};}
redacted!(
    ConfiguredAudience,
    ServerVerifiedSubject,
    BoundBootstrapSubject,
    TrustedSessionIngress
);

#[cfg(target_os = "linux")]
#[allow(dead_code)]
pub(crate) mod functional_fixture {
    use super::*;
    use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
    use serde::{Deserialize, Serialize};
    use sha2::{Digest, Sha256};
    const PROVIDER_DOMAIN: &[u8] = b"DEV10_ISOLATED_PROVIDER_V1\0";
    const CANDIDATE_DOMAIN: &[u8] = b"DEV10_ISOLATED_CANDIDATE_V1\0";
    const NOMINATION_DOMAIN: &[u8] = b"DEV10_ISOLATED_NOMINATION_V1\0";
    const FINAL_DOMAIN: &[u8] = b"DEV10_ISOLATED_FINAL_V1\0";
    const MAX_RECEIPT: usize = 8192;
    const ORIGIN: &str = "https://dev10-fixture.invalid";
    const MAX_TELEGRAM_SUBJECT: u64 = 9_007_199_254_740_991;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum FixtureProfile {
        ApplicationTenantA,
        IndependentBootstrapA,
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum FixtureChange {
        Revoke,
        MakeNotReady,
        AdvanceAuthGeneration,
        ChangeIssuerRevision,
        AdvanceBindingEpoch,
        ExpireIssuer,
        RemoveIssuerScope,
        RemoveReviewerScope,
        ChangePolicy,
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum FixtureProbe {
        Valid,
        TamperedSignature,
        WrongAudience,
        WrongIssuer,
        WrongNonce,
        WrongContext,
        Expired,
        FutureIssued,
        WrongPurpose,
        WrongGeneration,
        WrongPolicy,
        ZeroSubject,
        FractionalSubject,
        OversizedSubject,
        OidcSubInsteadOfProfileId,
        OpRealm,
        MissingProducer,
        WrongCandidateSignature,
        WrongNominationSignature,
        WrongNominationIssuer,
        WrongReviewer,
        WrongFinalSignature,
        WrongReservedIdentity,
        WrongNominationDigest,
    }
    #[derive(Serialize, Deserialize, Clone, PartialEq, Eq)]
    #[serde(deny_unknown_fields)]
    struct Claims {
        version: u8,
        provenance: String,
        kind: String,
        issuer: String,
        key_version: u8,
        audience: String,
        origin: String,
        provider: String,
        provider_subject: String,
        context_id: String,
        nonce_hash: String,
        issued_at: String,
        expires_at: String,
        auth_generation: String,
        issuer_revision: String,
        policy_sha256: String,
        identity_id: Option<String>,
        admission_id: Option<String>,
        nomination_id: Option<String>,
        project_id: Option<String>,
        parent_digest: Option<String>,
        reviewer_id: Option<String>,
        reviewer_identity_ref: Option<String>,
        reviewer_registry_version: Option<String>,
    }
    struct SignedReceipt {
        body: Vec<u8>,
        signature: [u8; 64],
    }
    pub struct FixtureAuthority {
        participant: u8,
        profile: FixtureProfile,
        audience: ConfiguredAudience,
        context_id: OpaqueId,
        nonce: [u8; 32],
        issued_at: DateTime<Utc>,
        provider_key: SigningKey,
        candidate_key: SigningKey,
        nomination_key: SigningKey,
        final_key: SigningKey,
        state: Arc<Mutex<CurrentState>>,
    }
    /// Real nonproduction reservation, not an established InternalIdentity.
    pub struct FixtureReservation {
        subject: ServerVerifiedSubject,
        identity_id: OpaqueId,
        admission_id: OpaqueId,
        nomination_id: OpaqueId,
        project_id: OpaqueId,
    }
    redacted!(FixtureAuthority, FixtureReservation);

    fn fixture_now() -> DateTime<Utc> {
        std::time::SystemTime::now().into()
    }
    // Canonicalize BEFORE signing, not after a provider proof is verified. PG
    // timestamptz stores microseconds; all current/expiry checks keep full time.
    fn receipt_instant(now: DateTime<Utc>) -> Result<DateTime<Utc>, AudienceError> {
        DateTime::<Utc>::from_timestamp_micros(now.timestamp_micros())
            .ok_or(AudienceError::InvalidEvidence)
    }
    fn is_representable(value: DateTime<Utc>) -> bool {
        value.timestamp_subsec_nanos() % 1000 == 0
    }

    fn opaque(value: String) -> Result<OpaqueId, AudienceError> {
        OpaqueId::try_from(value).map_err(|_| AudienceError::InvalidEvidence)
    }
    fn one() -> PositiveInteger {
        "1".parse().expect("fixed positive metadata")
    }
    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }
    fn fresh_id() -> Result<OpaqueId, AudienceError> {
        let mut bytes = [0u8; 32];
        getrandom::getrandom(&mut bytes).map_err(|_| AudienceError::EntropyUnavailable)?;
        opaque(hex(&bytes))
    }
    fn policy_hash() -> [u8; 32] {
        fixture_policy_digest()
    }
    fn canonical(claims: &Claims) -> Result<Vec<u8>, AudienceError> {
        serde_json_canonicalizer::to_vec(claims).map_err(|_| AudienceError::InvalidEvidence)
    }
    fn signing_input(domain: &[u8], body: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(domain.len() + body.len());
        out.extend_from_slice(domain);
        out.extend_from_slice(body);
        out
    }
    fn sign(
        claims: &Claims,
        key: &SigningKey,
        domain: &[u8],
    ) -> Result<SignedReceipt, AudienceError> {
        let body = canonical(claims)?;
        if body.len() > MAX_RECEIPT {
            return Err(AudienceError::InvalidEvidence);
        }
        let signature = key.sign(&signing_input(domain, &body)).to_bytes();
        Ok(SignedReceipt { body, signature })
    }
    fn verify(
        receipt: &SignedReceipt,
        key: &VerifyingKey,
        domain: &[u8],
    ) -> Result<Claims, AudienceError> {
        if receipt.body.len() > MAX_RECEIPT {
            return Err(AudienceError::InvalidEvidence);
        }
        let claims: Claims =
            serde_json::from_slice(&receipt.body).map_err(|_| AudienceError::InvalidEvidence)?;
        if canonical(&claims)? != receipt.body {
            return Err(AudienceError::InvalidEvidence);
        }
        key.verify_strict(
            &signing_input(domain, &receipt.body),
            &Signature::from_bytes(&receipt.signature),
        )
        .map_err(|_| AudienceError::InvalidEvidence)?;
        Ok(claims)
    }
    fn instant(value: &str) -> Result<DateTime<Utc>, AudienceError> {
        if !value.ends_with('Z') {
            return Err(AudienceError::InvalidEvidence);
        }
        DateTime::parse_from_rfc3339(value)
            .map(|v| v.with_timezone(&Utc))
            .map_err(|_| AudienceError::InvalidEvidence)
    }
    fn stamp(value: DateTime<Utc>) -> String {
        value.to_rfc3339_opts(chrono::SecondsFormat::Micros, true)
    }
    fn provider_subject(value: &str) -> Result<(), AudienceError> {
        if value.is_empty()
            || value.len() > 16
            || value.starts_with('0')
            || !value.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(AudienceError::InvalidEvidence);
        }
        let n = value
            .parse::<u64>()
            .map_err(|_| AudienceError::InvalidEvidence)?;
        if n == 0 || n > MAX_TELEGRAM_SUBJECT {
            return Err(AudienceError::InvalidEvidence);
        }
        Ok(())
    }
    impl FixtureAuthority {
        /// Concrete fixture registry/signers only. These keys are never production inputs.
        /// Four finite SYNTHETIC identities, signed by the existing isolated provider.
        /// This selects a fixture subject, never a production reviewer/capability.
        /// Distinct signed identities in the SAME independent bootstrap audience.
        pub fn dev13_participant(slot: u8) -> Result<Self, AudienceError> {
            if slot > 3 {
                return Err(AudienceError::InvalidEvidence);
            }
            let mut authority = Self::new(FixtureProfile::IndependentBootstrapA)?;
            authority.participant = slot;
            Ok(authority)
        }
        pub fn core_ops_bootstrap_participant(slot: u8) -> Result<Self, AudienceError> {
            if !(10..=29).contains(&slot) {
                return Err(AudienceError::InvalidEvidence);
            }
            let mut authority = Self::new(FixtureProfile::IndependentBootstrapA)?;
            authority.participant = slot;
            Ok(authority)
        }
        pub fn dev11_participant(slot: u8) -> Result<Self, AudienceError> {
            if slot > 3 {
                return Err(AudienceError::InvalidEvidence);
            }
            let mut authority = Self::new(FixtureProfile::ApplicationTenantA)?;
            authority.participant = slot;
            Ok(authority)
        }
        pub fn new(profile: FixtureProfile) -> Result<Self, AudienceError> {
            let context_id = fresh_id()?;
            let mut nonce = [0u8; 32];
            getrandom::getrandom(&mut nonce).map_err(|_| AudienceError::EntropyUnavailable)?;
            let issued_at = receipt_instant(fixture_now())?;
            let lineage = match profile {
                FixtureProfile::ApplicationTenantA => Lineage::Application {
                    binding_id: opaque("dev10-fixture-binding-a".to_owned())?,
                    binding_epoch: one(),
                },
                FixtureProfile::IndependentBootstrapA => Lineage::IndependentBootstrap {
                    policy_version: one(),
                    policy_sha256: policy_hash(),
                },
            };
            let value = match profile {
                FixtureProfile::ApplicationTenantA => "dev10.fixture.application-a",
                FixtureProfile::IndependentBootstrapA => "dev10.fixture.bootstrap-a",
            }
            .to_owned();
            validate_audience(&value, profile == FixtureProfile::IndependentBootstrapA)?;
            Ok(Self {
                participant: 0,
                profile,
                audience: ConfiguredAudience {
                    value,
                    origin: ORIGIN.to_owned(),
                    lineage,
                    provenance: SourceProvenance::IsolatedNonProduction,
                },
                context_id,
                nonce,
                issued_at,
                provider_key: SigningKey::from_bytes(&[31; 32]),
                candidate_key: SigningKey::from_bytes(&[32; 32]),
                nomination_key: SigningKey::from_bytes(&[33; 32]),
                final_key: SigningKey::from_bytes(&[34; 32]),
                state: Arc::new(Mutex::new(CurrentState {
                    generation: one(),
                    issuer_revision: one(),
                    revoked: false,
                    ready: true,
                    issuer_scoped: true,
                    reviewer_scoped: true,
                    issuer_not_before: issued_at,
                    issuer_expires_at: issued_at + chrono::Duration::days(1),
                    binding_epoch: match profile {
                        FixtureProfile::ApplicationTenantA => Some(one()),
                        FixtureProfile::IndependentBootstrapA => None,
                    },
                    policy_digest: policy_hash(),
                    reservation: None,
                })),
            })
        }
        fn binding(&self) -> CurrentBinding {
            CurrentBinding {
                expected_policy_digest: fixture_policy_digest(),
                source: Arc::clone(&self.state),
                generation: one(),
                issuer_revision: one(),
                binding_epoch: self
                    .audience
                    .application_binding()
                    .map(|(_, epoch)| epoch.clone()),
            }
        }
        pub fn transition(&self, change: FixtureChange) -> Result<(), AudienceError> {
            let mut state = self
                .state
                .lock()
                .map_err(|_| AudienceError::CurrentStateUnavailable)?;
            match change {
                FixtureChange::Revoke => state.revoked = true,
                FixtureChange::MakeNotReady => state.ready = false,
                FixtureChange::AdvanceAuthGeneration => {
                    state.generation = "2".parse().expect("fixed generation")
                }
                FixtureChange::ChangeIssuerRevision => {
                    state.issuer_revision = "2".parse().expect("fixed revision")
                }
                FixtureChange::AdvanceBindingEpoch => {
                    if self.profile != FixtureProfile::ApplicationTenantA {
                        return Err(AudienceError::UnsupportedRealm);
                    }
                    state.binding_epoch = Some("2".parse().expect("fixed binding epoch"));
                }
                FixtureChange::ExpireIssuer => state.issuer_expires_at = fixture_now(),
                FixtureChange::RemoveIssuerScope => state.issuer_scoped = false,
                FixtureChange::RemoveReviewerScope => {
                    if self.profile != FixtureProfile::IndependentBootstrapA {
                        return Err(AudienceError::UnsupportedRealm);
                    }
                    state.reviewer_scoped = false;
                }
                FixtureChange::ChangePolicy => state.policy_digest = [0; 32],
            };
            Ok(())
        }
        fn claims(&self, kind: &str) -> Claims {
            Claims {
                version: 1,
                provenance: "ISOLATED_NONPRODUCTION".to_owned(),
                kind: kind.to_owned(),
                issuer: "dev10-fixture-provider".to_owned(),
                key_version: 1,
                audience: self.audience.as_str().to_owned(),
                origin: ORIGIN.to_owned(),
                provider: "TELEGRAM".to_owned(),
                provider_subject: (90001u32 + u32::from(self.participant)).to_string(),
                context_id: self.context_id.as_str().to_owned(),
                nonce_hash: hex(&Sha256::digest(self.nonce)),
                issued_at: stamp(self.issued_at),
                expires_at: stamp(self.issued_at + chrono::Duration::seconds(300)),
                auth_generation: "1".to_owned(),
                issuer_revision: "1".to_owned(),
                policy_sha256: hex(&policy_hash()),
                identity_id: None,
                admission_id: None,
                nomination_id: None,
                project_id: None,
                parent_digest: None,
                reviewer_id: None,
                reviewer_identity_ref: None,
                reviewer_registry_version: None,
            }
        }
        fn validate_claims(
            &self,
            claims: &Claims,
            kind: &str,
            issuer: &str,
            now: DateTime<Utc>,
        ) -> Result<(), AudienceError> {
            self.binding().check(now)?;
            if claims.provenance != "ISOLATED_NONPRODUCTION"
                || claims.version != 1
                || claims.key_version != 1
            {
                return Err(AudienceError::InvalidEvidence);
            }
            if claims.provider != "TELEGRAM" {
                return Err(AudienceError::UnsupportedRealm);
            }
            if claims.kind != kind {
                return Err(AudienceError::PurposeMismatch);
            }
            if claims.issuer != issuer {
                return Err(AudienceError::IssuerMismatch);
            }
            if matches!(kind, "BOOTSTRAP_NOMINATION" | "BOOTSTRAP_BOUND") {
                let state = self
                    .state
                    .lock()
                    .map_err(|_| AudienceError::CurrentStateUnavailable)?;
                if !state.reviewer_scoped {
                    return Err(AudienceError::SourceUnavailable);
                }
                if claims.reviewer_id.as_deref() != Some("dev10-fixture-reviewer-a")
                    || claims.reviewer_identity_ref.as_deref()
                        != Some("dev10-fixture-reviewer-identity-a")
                    || claims.reviewer_registry_version.as_deref() != Some("1")
                    || claims.reviewer_identity_ref == claims.identity_id
                {
                    return Err(AudienceError::IdentityConflict);
                }
            }
            if claims.audience != self.audience.as_str() || claims.origin != ORIGIN {
                return Err(AudienceError::AudienceMismatch);
            }
            if claims.context_id != self.context_id.as_str() {
                return Err(AudienceError::ContextMismatch);
            }
            if claims.nonce_hash != hex(&Sha256::digest(self.nonce)) {
                return Err(AudienceError::NonceMismatch);
            }
            if claims.auth_generation.parse::<PositiveInteger>().ok() != Some(one())
                || claims.issuer_revision.parse::<PositiveInteger>().ok() != Some(one())
            {
                return Err(AudienceError::GenerationMismatch);
            }
            if claims.policy_sha256 != hex(&policy_hash()) {
                return Err(AudienceError::CurrentStateUnavailable);
            }
            let issued = instant(&claims.issued_at)?;
            let expires = instant(&claims.expires_at)?;
            if !is_representable(issued) || !is_representable(expires) {
                return Err(AudienceError::InvalidEvidence);
            }
            if issued != self.issued_at
                || now < issued
                || now >= expires
                || expires > self.issued_at + chrono::Duration::seconds(300)
                || expires <= issued
            {
                return Err(AudienceError::Expired);
            }
            provider_subject(&claims.provider_subject)
        }
        fn subject_from_receipt(
            &self,
            receipt: &SignedReceipt,
        ) -> Result<ServerVerifiedSubject, AudienceError> {
            let claims = verify(receipt, &self.provider_key.verifying_key(), PROVIDER_DOMAIN)?;
            self.validate_claims(
                &claims,
                "PROVIDER_AUTHENTICATED",
                "dev10-fixture-provider",
                fixture_now(),
            )?;
            if claims.identity_id.is_some()
                || claims.admission_id.is_some()
                || claims.nomination_id.is_some()
                || claims.project_id.is_some()
                || claims.parent_digest.is_some()
                || claims.reviewer_id.is_some()
                || claims.reviewer_identity_ref.is_some()
                || claims.reviewer_registry_version.is_some()
            {
                return Err(AudienceError::InvalidEvidence);
            }
            Ok(ServerVerifiedSubject {
                audience: self.audience.clone(),
                provider_subject: claims.provider_subject,
                context_id: self.context_id.clone(),
                nonce_hash: Sha256::digest(self.nonce).into(),
                verified_at: instant(&claims.issued_at)?,
                expires_at: instant(&claims.expires_at)?,
                binding: self.binding(),
            })
        }
        /// Actual signature verification, even for the positive fixture case.
        pub fn verify_case(
            &self,
            case: FixtureProbe,
        ) -> Result<ServerVerifiedSubject, AudienceError> {
            if case == FixtureProbe::MissingProducer {
                return Err(AudienceError::SourceUnavailable);
            }
            let mut claims = self.claims("PROVIDER_AUTHENTICATED");
            match case {
                FixtureProbe::WrongAudience => {
                    claims.audience = "dev10.fixture.other-audience".to_owned()
                }
                FixtureProbe::WrongIssuer => claims.issuer = "InstallationIssuer".to_owned(),
                FixtureProbe::WrongNonce => claims.nonce_hash = "00".repeat(32),
                FixtureProbe::WrongContext => claims.context_id = "other-context".to_owned(),
                FixtureProbe::Expired => claims.expires_at = stamp(self.issued_at),
                FixtureProbe::FutureIssued => {
                    claims.issued_at = stamp(self.issued_at + chrono::Duration::seconds(1))
                }
                FixtureProbe::WrongPurpose => claims.kind = "GENERIC_VERIFIED_IDENTITY".to_owned(),
                FixtureProbe::WrongGeneration => claims.auth_generation = "2".to_owned(),
                FixtureProbe::WrongPolicy => claims.policy_sha256 = "00".repeat(32),
                FixtureProbe::ZeroSubject => claims.provider_subject = "0".to_owned(),
                FixtureProbe::FractionalSubject => claims.provider_subject = "1.5".to_owned(),
                FixtureProbe::OversizedSubject => {
                    claims.provider_subject = "9007199254740992".to_owned()
                }
                FixtureProbe::OidcSubInsteadOfProfileId => {
                    claims.provider_subject = "oidc-sub".to_owned()
                }
                FixtureProbe::OpRealm => claims.provider = "OP_ENTRY".to_owned(),
                FixtureProbe::Valid | FixtureProbe::TamperedSignature => {}
                _ => return Err(AudienceError::PurposeMismatch),
            }
            let mut receipt = sign(&claims, &self.provider_key, PROVIDER_DOMAIN)?;
            if case == FixtureProbe::TamperedSignature {
                receipt.signature[0] ^= 1;
            }
            self.subject_from_receipt(&receipt)
        }
        pub fn ingress(&self) -> Result<TrustedSessionIngress, AudienceError> {
            self.binding().check(fixture_now())?;
            Ok(TrustedSessionIngress {
                audience: self.audience.clone(),
                context_id: self.context_id.clone(),
                binding: self.binding(),
                issued_at: fixture_now(),
                expires_at: fixture_now() + chrono::Duration::seconds(300),
            })
        }
        pub fn reserve_bootstrap(
            &self,
            subject: ServerVerifiedSubject,
        ) -> Result<FixtureReservation, AudienceError> {
            subject.ensure_current(fixture_now())?;
            if !subject.audience.is_bootstrap()
                || self.profile != FixtureProfile::IndependentBootstrapA
            {
                return Err(AudienceError::PurposeMismatch);
            }
            if !Arc::ptr_eq(&subject.binding.source, &self.state)
                || subject.context_id != self.context_id
                || subject.nonce_hash != <[u8; 32]>::from(Sha256::digest(self.nonce))
            {
                return Err(AudienceError::ContextMismatch);
            }
            let mut state = self
                .state
                .lock()
                .map_err(|_| AudienceError::CurrentStateUnavailable)?;
            let now = fixture_now();
            subject.binding.check_state(&state, now)?;
            if now >= subject.expires_at {
                return Err(AudienceError::Expired);
            }
            let ids = match &state.reservation {
                Some(ids) => ids.clone(),
                None => {
                    let ids = ReservationIds {
                        identity_id: fresh_id()?,
                        admission_id: fresh_id()?,
                        nomination_id: fresh_id()?,
                        project_id: fresh_id()?,
                    };
                    state.reservation = Some(ids.clone());
                    ids
                }
            };
            Ok(FixtureReservation {
                subject,
                identity_id: ids.identity_id,
                admission_id: ids.admission_id,
                nomination_id: ids.nomination_id,
                project_id: ids.project_id,
            })
        }
        pub fn bind_bootstrap(
            &self,
            reservation: FixtureReservation,
        ) -> Result<BoundBootstrapSubject, AudienceError> {
            self.bind_bootstrap_case(reservation, FixtureProbe::Valid)
        }
        pub fn bind_bootstrap_case(
            &self,
            reservation: FixtureReservation,
            case: FixtureProbe,
        ) -> Result<BoundBootstrapSubject, AudienceError> {
            reservation.subject.ensure_current(fixture_now())?;
            if !Arc::ptr_eq(&reservation.subject.binding.source, &self.state)
                || reservation.subject.context_id != self.context_id
                || !self.audience.is_bootstrap()
            {
                return Err(AudienceError::ContextMismatch);
            }
            let mut candidate = self.claims("BOOTSTRAP_CANDIDATE");
            candidate.issuer = "dev10-fixture-candidate".to_owned();
            candidate.identity_id = Some(reservation.identity_id.as_str().to_owned());
            candidate.admission_id = Some(reservation.admission_id.as_str().to_owned());
            let mut candidate_receipt = sign(&candidate, &self.candidate_key, CANDIDATE_DOMAIN)?;
            if case == FixtureProbe::WrongCandidateSignature {
                candidate_receipt.signature[0] ^= 1;
            }
            let checked_candidate = verify(
                &candidate_receipt,
                &self.candidate_key.verifying_key(),
                CANDIDATE_DOMAIN,
            )?;
            self.validate_claims(
                &checked_candidate,
                "BOOTSTRAP_CANDIDATE",
                "dev10-fixture-candidate",
                fixture_now(),
            )?;
            let mut nomination = candidate.clone();
            nomination.kind = "BOOTSTRAP_NOMINATION".to_owned();
            nomination.issuer = "dev10-fixture-nomination".to_owned();
            nomination.nomination_id = Some(reservation.nomination_id.as_str().to_owned());
            nomination.project_id = Some(reservation.project_id.as_str().to_owned());
            nomination.reviewer_id = Some("dev10-fixture-reviewer-a".to_owned());
            nomination.reviewer_identity_ref = Some("dev10-fixture-reviewer-identity-a".to_owned());
            nomination.reviewer_registry_version = Some("1".to_owned());
            if case == FixtureProbe::WrongReviewer {
                nomination.reviewer_identity_ref =
                    Some(reservation.identity_id.as_str().to_owned());
            }
            nomination.parent_digest = Some(hex(&Sha256::digest(&candidate_receipt.body)));
            if case == FixtureProbe::WrongNominationIssuer {
                nomination.issuer = "InstallationIssuer".to_owned();
            }
            let mut nomination_receipt =
                sign(&nomination, &self.nomination_key, NOMINATION_DOMAIN)?;
            if case == FixtureProbe::WrongNominationSignature {
                nomination_receipt.signature[0] ^= 1;
            }
            let checked_nomination = verify(
                &nomination_receipt,
                &self.nomination_key.verifying_key(),
                NOMINATION_DOMAIN,
            )?;
            self.validate_claims(
                &checked_nomination,
                "BOOTSTRAP_NOMINATION",
                "dev10-fixture-nomination",
                fixture_now(),
            )?;
            let mut final_claims = nomination.clone();
            final_claims.kind = "BOOTSTRAP_BOUND".to_owned();
            final_claims.issuer = "dev10-fixture-final".to_owned();
            final_claims.parent_digest = Some(hex(&Sha256::digest(&nomination_receipt.body)));
            if case == FixtureProbe::WrongReservedIdentity {
                final_claims.identity_id = Some("other-identity".to_owned());
            }
            if case == FixtureProbe::WrongNominationDigest {
                final_claims.parent_digest = Some("00".repeat(32));
            }
            let mut final_receipt = sign(&final_claims, &self.final_key, FINAL_DOMAIN)?;
            if case == FixtureProbe::WrongFinalSignature {
                final_receipt.signature[0] ^= 1;
            }
            let checked_final = verify(
                &final_receipt,
                &self.final_key.verifying_key(),
                FINAL_DOMAIN,
            )?;
            self.validate_claims(
                &checked_final,
                "BOOTSTRAP_BOUND",
                "dev10-fixture-final",
                fixture_now(),
            )?;
            if checked_candidate.identity_id.as_deref() != Some(reservation.identity_id.as_str())
                || checked_nomination.identity_id != checked_candidate.identity_id
                || checked_final.identity_id != checked_candidate.identity_id
                || checked_candidate.admission_id.as_deref()
                    != Some(reservation.admission_id.as_str())
                || checked_nomination.admission_id != checked_candidate.admission_id
                || checked_final.admission_id != checked_candidate.admission_id
                || checked_nomination.parent_digest.as_deref()
                    != Some(hex(&Sha256::digest(&candidate_receipt.body)).as_str())
                || checked_final.parent_digest.as_deref()
                    != Some(hex(&Sha256::digest(&nomination_receipt.body)).as_str())
                || checked_final.nomination_id.as_deref()
                    != Some(reservation.nomination_id.as_str())
                || checked_final.project_id.as_deref() != Some(reservation.project_id.as_str())
            {
                return Err(AudienceError::IdentityConflict);
            }
            if !matches!(
                case,
                FixtureProbe::Valid
                    | FixtureProbe::WrongCandidateSignature
                    | FixtureProbe::WrongNominationSignature
                    | FixtureProbe::WrongNominationIssuer
                    | FixtureProbe::WrongReviewer
                    | FixtureProbe::WrongFinalSignature
                    | FixtureProbe::WrongReservedIdentity
                    | FixtureProbe::WrongNominationDigest
            ) {
                return Err(AudienceError::PurposeMismatch);
            }
            Ok(BoundBootstrapSubject {
                subject: reservation.subject,
                reserved_identity_id: reservation.identity_id,
                admission_id: reservation.admission_id,
                nomination_id: reservation.nomination_id,
                prospective_project_id: reservation.project_id,
                final_receipt_digest: Sha256::digest(&final_receipt.body).into(),
                identity_epoch: one(),
                reviewer_id: opaque("dev10-fixture-reviewer-a".to_owned())?,
                reviewer_identity_ref: opaque("dev10-fixture-reviewer-identity-a".to_owned())?,
            })
        }
    }
    #[cfg(all(
        test,
        dev10_real_qualification,
        feature = "dev07-isolated-harness",
        debug_assertions
    ))]
    mod tests {
        use super::*;
        fn authority(profile: FixtureProfile) -> FixtureAuthority {
            FixtureAuthority::new(profile).unwrap()
        }
        #[test]
        fn signed_application_proof_requires_actual_verification_and_exact_lineage() {
            let source = authority(FixtureProfile::ApplicationTenantA);
            let proof = source.verify_case(FixtureProbe::Valid).unwrap();
            let ingress = source.ingress().unwrap();
            proof.ensure_ingress(&ingress, fixture_now()).unwrap();
            assert_eq!(proof.provider(), "TELEGRAM");
            assert_eq!(proof.provider_subject(), "90001");
            assert_eq!(proof.provenance(), SourceProvenance::IsolatedNonProduction);
            assert!(proof.audience().application_binding().is_some());
            assert!(!proof.audience().is_bootstrap());
            let other = authority(FixtureProfile::ApplicationTenantA);
            assert_eq!(
                proof.ensure_ingress(&other.ingress().unwrap(), fixture_now()),
                Err(AudienceError::ContextMismatch)
            );
            let other = authority(FixtureProfile::IndependentBootstrapA);
            assert_eq!(
                proof.ensure_ingress(&other.ingress().unwrap(), fixture_now()),
                Err(AudienceError::AudienceMismatch)
            );
        }
        #[test]
        fn concrete_producer_refuses_unverified_mismatched_and_op_claims() {
            let source = authority(FixtureProfile::ApplicationTenantA);
            for case in [
                FixtureProbe::TamperedSignature,
                FixtureProbe::WrongAudience,
                FixtureProbe::WrongIssuer,
                FixtureProbe::WrongNonce,
                FixtureProbe::WrongContext,
                FixtureProbe::Expired,
                FixtureProbe::FutureIssued,
                FixtureProbe::WrongPurpose,
                FixtureProbe::WrongGeneration,
                FixtureProbe::WrongPolicy,
                FixtureProbe::ZeroSubject,
                FixtureProbe::FractionalSubject,
                FixtureProbe::OversizedSubject,
                FixtureProbe::OidcSubInsteadOfProfileId,
                FixtureProbe::OpRealm,
                FixtureProbe::MissingProducer,
            ] {
                assert!(source.verify_case(case).is_err(), "{case:?}");
            }
            assert_eq!(
                source.verify_case(FixtureProbe::OpRealm).unwrap_err(),
                AudienceError::UnsupportedRealm
            );
            assert_eq!(
                source
                    .verify_case(FixtureProbe::MissingProducer)
                    .unwrap_err(),
                AudienceError::SourceUnavailable
            );
        }
        #[test]
        fn signature_key_and_purpose_separation_are_cryptographic_not_flags() {
            let source = authority(FixtureProfile::ApplicationTenantA);
            let claims = source.claims("PROVIDER_AUTHENTICATED");
            let receipt = sign(&claims, &source.provider_key, PROVIDER_DOMAIN).unwrap();
            assert!(
                verify(
                    &receipt,
                    &source.provider_key.verifying_key(),
                    PROVIDER_DOMAIN
                )
                .is_ok()
            );
            assert!(
                verify(
                    &receipt,
                    &source.provider_key.verifying_key(),
                    CANDIDATE_DOMAIN
                )
                .is_err()
            );
            assert!(
                verify(
                    &receipt,
                    &source.candidate_key.verifying_key(),
                    PROVIDER_DOMAIN
                )
                .is_err()
            );
            let wrong = sign(&claims, &SigningKey::from_bytes(&[99; 32]), PROVIDER_DOMAIN).unwrap();
            assert!(source.subject_from_receipt(&wrong).is_err());
            let mut changed = receipt;
            changed.body[0] ^= 1;
            assert!(source.subject_from_receipt(&changed).is_err());
        }
        #[test]
        fn closed_receipt_parser_rejects_duplicate_unknown_malformed_and_oversize() {
            let source = authority(FixtureProfile::ApplicationTenantA);
            let receipt = sign(
                &source.claims("PROVIDER_AUTHENTICATED"),
                &source.provider_key,
                PROVIDER_DOMAIN,
            )
            .unwrap();
            let body = std::str::from_utf8(&receipt.body).unwrap();
            for bad in [
                format!("{{\"version\":1,{}", &body[1..]).into_bytes(),
                format!("{{\"unknown\":true,{}", &body[1..]).into_bytes(),
                [receipt.body.clone(), b"{}".to_vec()].concat(),
                vec![0xff],
                vec![b' '; MAX_RECEIPT + 1],
            ] {
                let signature = source
                    .provider_key
                    .sign(&signing_input(PROVIDER_DOMAIN, &bad))
                    .to_bytes();
                assert!(
                    source
                        .subject_from_receipt(&SignedReceipt {
                            body: bad,
                            signature
                        })
                        .is_err()
                );
            }
        }
        #[test]
        fn exact_subject_and_audience_limits_preserve_identity_without_rounding() {
            assert!(provider_subject("9007199254740991").is_ok());
            for bad in ["9007199254740992", "1e3", "01", "-1", "1.0", " 1", "0", ""] {
                assert!(provider_subject(bad).is_err());
            }
            assert!(validate_audience(&"🦀".repeat(2048), false).is_ok());
            assert!(validate_audience(&"🦀".repeat(2049), false).is_err());
            assert!(validate_audience(&"x".repeat(128), true).is_ok());
            assert!(validate_audience(&"x".repeat(129), true).is_err());
        }
        #[test]
        fn expiry_equality_and_future_time_refuse_proof_and_issuer() {
            let source = authority(FixtureProfile::ApplicationTenantA);
            let proof = source.verify_case(FixtureProbe::Valid).unwrap();
            assert_eq!(
                proof.ensure_current(proof.expires_at()),
                Err(AudienceError::Expired)
            );
            assert_eq!(
                proof.ensure_current(proof.verified_at() - chrono::Duration::nanoseconds(1)),
                Err(AudienceError::Expired)
            );
            let expiry = source.state.lock().unwrap().issuer_expires_at;
            assert_eq!(source.binding().check(expiry), Err(AudienceError::Expired));
            assert!(instant("2026-12-03T00:00:00+00:00").is_err());
            assert!(instant("2026-02-30T00:00:00Z").is_err());
        }
        #[test]
        fn signed_timestamp_is_pg_exact_before_signature_and_submicrosecond_denies() {
            let raw = DateTime::<Utc>::from_timestamp(1_733_184_000, 999_999_999).unwrap();
            let chosen = receipt_instant(raw).unwrap();
            assert_eq!(chosen.timestamp(), raw.timestamp());
            assert_eq!(chosen.timestamp_subsec_nanos(), 999_999_000);
            assert_eq!(raw - chosen, chrono::Duration::nanoseconds(999));
            assert!(is_representable(chosen));
            assert!(!is_representable(chosen + chrono::Duration::nanoseconds(1)));
            assert_eq!(
                (chosen + chrono::Duration::seconds(300)) - chosen,
                chrono::Duration::seconds(300)
            );
            let source = authority(FixtureProfile::ApplicationTenantA);
            let proof = source.verify_case(FixtureProbe::Valid).unwrap();
            assert!(is_representable(proof.verified_at()));
            assert!(is_representable(proof.expires_at()));
            let decoded = instant(&stamp(proof.verified_at())).unwrap();
            assert_eq!(proof.verified_at(), decoded);
            proof
                .ensure_current(proof.expires_at() - chrono::Duration::nanoseconds(1))
                .unwrap();
            assert_eq!(
                proof.ensure_current(proof.expires_at()),
                Err(AudienceError::Expired)
            );
            for field in ["issued", "expires"] {
                let mut claims = source.claims("PROVIDER_AUTHENTICATED");
                if field == "issued" {
                    claims.issued_at = (proof.verified_at() + chrono::Duration::nanoseconds(1))
                        .to_rfc3339_opts(chrono::SecondsFormat::Nanos, true);
                } else {
                    claims.expires_at = (proof.expires_at() - chrono::Duration::nanoseconds(1))
                        .to_rfc3339_opts(chrono::SecondsFormat::Nanos, true);
                }
                let signed = sign(&claims, &source.provider_key, PROVIDER_DOMAIN).unwrap();
                assert_eq!(
                    source.subject_from_receipt(&signed).unwrap_err(),
                    AudienceError::InvalidEvidence
                );
            }
        }

        #[test]
        fn current_revoke_issuer_scope_policy_and_generation_override_old_signature() {
            for change in [
                FixtureChange::Revoke,
                FixtureChange::MakeNotReady,
                FixtureChange::AdvanceAuthGeneration,
                FixtureChange::ChangeIssuerRevision,
                FixtureChange::AdvanceBindingEpoch,
                FixtureChange::ExpireIssuer,
                FixtureChange::RemoveIssuerScope,
                FixtureChange::ChangePolicy,
            ] {
                let source = authority(FixtureProfile::ApplicationTenantA);
                let proof = source.verify_case(FixtureProbe::Valid).unwrap();
                let ingress = source.ingress().unwrap();
                source.transition(change).unwrap();
                assert!(proof.ensure_current(fixture_now()).is_err(), "{change:?}");
                assert!(ingress.ensure_current(fixture_now()).is_err());
                assert!(source.verify_case(FixtureProbe::Valid).is_err());
            }
        }
        #[test]
        fn bootstrap_two_phase_reservation_is_stable_and_late_chain_verified() {
            let source = authority(FixtureProfile::IndependentBootstrapA);
            let first = source
                .reserve_bootstrap(source.verify_case(FixtureProbe::Valid).unwrap())
                .unwrap();
            let second = source
                .reserve_bootstrap(source.verify_case(FixtureProbe::Valid).unwrap())
                .unwrap();
            assert_eq!(first.identity_id, second.identity_id);
            assert_eq!(first.admission_id, second.admission_id);
            let bound = source.bind_bootstrap(first).unwrap();
            bound.ensure_current(fixture_now()).unwrap();
            assert_eq!(bound.reserved_identity_id(), second.identity_id.as_str());
            assert_eq!(bound.identity_epoch(), &one());
            assert!(bound.subject().audience().is_bootstrap());
            let replay = source.bind_bootstrap(second).unwrap();
            assert_eq!(bound.final_receipt_digest(), replay.final_receipt_digest());
            assert_eq!(bound.subject().expires_at(), replay.subject().expires_at());
        }
        #[test]
        fn late_candidate_nomination_final_and_reserved_identity_tampering_denied() {
            for case in [
                FixtureProbe::WrongCandidateSignature,
                FixtureProbe::WrongNominationSignature,
                FixtureProbe::WrongNominationIssuer,
                FixtureProbe::WrongReviewer,
                FixtureProbe::WrongFinalSignature,
                FixtureProbe::WrongReservedIdentity,
                FixtureProbe::WrongNominationDigest,
            ] {
                let source = authority(FixtureProfile::IndependentBootstrapA);
                let reservation = source
                    .reserve_bootstrap(source.verify_case(FixtureProbe::Valid).unwrap())
                    .unwrap();
                assert!(
                    source.bind_bootstrap_case(reservation, case).is_err(),
                    "{case:?}"
                );
            }
        }
        #[test]
        fn wrong_phase_foreign_context_and_current_revoke_cannot_create_bound_proof() {
            let app = authority(FixtureProfile::ApplicationTenantA);
            assert_eq!(
                app.reserve_bootstrap(app.verify_case(FixtureProbe::Valid).unwrap())
                    .unwrap_err(),
                AudienceError::PurposeMismatch
            );
            let a = authority(FixtureProfile::IndependentBootstrapA);
            let b = authority(FixtureProfile::IndependentBootstrapA);
            assert_eq!(
                b.reserve_bootstrap(a.verify_case(FixtureProbe::Valid).unwrap())
                    .unwrap_err(),
                AudienceError::ContextMismatch
            );
            let reservation = a
                .reserve_bootstrap(a.verify_case(FixtureProbe::Valid).unwrap())
                .unwrap();
            a.transition(FixtureChange::Revoke).unwrap();
            assert_eq!(
                a.bind_bootstrap(reservation).unwrap_err(),
                AudienceError::Revoked
            );
            let source = authority(FixtureProfile::IndependentBootstrapA);
            let r = source
                .reserve_bootstrap(source.verify_case(FixtureProbe::Valid).unwrap())
                .unwrap();
            let bound = source.bind_bootstrap(r).unwrap();
            source
                .transition(FixtureChange::RemoveReviewerScope)
                .unwrap();
            assert_eq!(
                bound.ensure_current(fixture_now()),
                Err(AudienceError::SourceUnavailable)
            );
            assert!(source.verify_case(FixtureProbe::Valid).is_ok()); // no invented early-review requirement
        }
        #[test]
        fn production_source_never_accepts_fixture_provenance_and_diagnostics_redact() {
            assert_eq!(
                require_production_subject_source().unwrap_err(),
                AudienceError::SourceUnavailable
            );
            let source = authority(FixtureProfile::ApplicationTenantA);
            let proof = source.verify_case(FixtureProbe::Valid).unwrap();
            let diagnostics = format!("{source:?} {proof:?} {:?}", source.ingress().unwrap());
            assert!(!diagnostics.contains("90001"));
            assert!(!diagnostics.contains(proof.context_id()));
            assert!(!diagnostics.contains("dev10.fixture.application-a"));
            assert_eq!(
                AudienceError::InvalidEvidence.to_string(),
                "IDENTITY_SOURCE_DENIED"
            );
        }
    }
}

#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
pub mod isolated {
    pub use super::functional_fixture::*;
}

/// Explicit configured Telegram provider admission. Only cryptographic
/// verification below constructs this nonserde/noncloneable source; user JSON
/// and the Wave1 public VerifiedTelegramWebAppUser DTO cannot construct it.
pub(crate) struct TelegramProviderAdmission {
    subject: ServerVerifiedSubject,
    ingress: TrustedSessionIngress,
    user_id: u64,
    bot_id: u64,
    configured_owner: u64,
    replay_key: String,
}
impl TelegramProviderAdmission {
    pub(crate) fn subject(&self) -> &ServerVerifiedSubject {
        &self.subject
    }
    pub(crate) fn ingress(&self) -> &TrustedSessionIngress {
        &self.ingress
    }
    pub(crate) fn user_id(&self) -> u64 {
        self.user_id
    }
    pub(crate) fn bot_id(&self) -> u64 {
        self.bot_id
    }
    pub(crate) fn configured_owner(&self) -> u64 {
        self.configured_owner
    }
    pub(crate) fn replay_key(&self) -> &str {
        &self.replay_key
    }
    pub(crate) fn subject_id(&self) -> String {
        crate::core_ops::telegram_auth::telegram_subject_id(self.user_id)
    }
    pub(crate) fn ensure_current(&self, now: DateTime<Utc>) -> Result<(), AudienceError> {
        self.subject.ensure_ingress(&self.ingress, now)
    }
}
impl fmt::Debug for TelegramProviderAdmission {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TelegramProviderAdmission([REDACTED])")
    }
}
pub(crate) const TELEGRAM_PILOT_MAX_AGE_SECONDS: i64 = 300;
pub(crate) const TELEGRAM_PLATFORM_BINDING_ID: &str = "telegram-platform-binding";
/// Server supplies current mounted credentials/configuration, NOT request flags.
/// The application binding is registered/rechecked durably by identity/store in
/// the same primary UOW; this source alone confers no owner/project capability.
pub(crate) fn verify_platform_telegram(
    raw: &str,
    bot_token: &str,
    configured_owner: &str,
    public_origin: &str,
    now: DateTime<Utc>,
) -> Result<TelegramProviderAdmission, AudienceError> {
    use sha2::{Digest, Sha256};
    let configured_owner = configured_owner
        .parse::<u64>()
        .ok()
        .filter(|v| *v > 0)
        .ok_or(AudienceError::SourceUnavailable)?;
    let bot_id = bot_token
        .split_once(':')
        .and_then(|(id, _)| id.parse::<u64>().ok())
        .filter(|v| *v > 0)
        .ok_or(AudienceError::SourceUnavailable)?;
    let origin = url::Url::parse(public_origin).map_err(|_| AudienceError::AudienceMismatch)?;
    if !matches!(origin.scheme(), "https" | "http")
        || origin.host_str().is_none()
        || origin.path() != "/"
        || origin.query().is_some()
        || origin.fragment().is_some()
        || !origin.username().is_empty()
        || origin.password().is_some()
    {
        return Err(AudienceError::AudienceMismatch);
    }
    if raw.len() > 16384 {
        return Err(AudienceError::InvalidEvidence);
    }
    let mut keys = std::collections::BTreeSet::new();
    for (key, _) in url::form_urlencoded::parse(raw.as_bytes()) {
        if !keys.insert(key.into_owned()) {
            return Err(AudienceError::InvalidEvidence);
        }
    }
    let verified = crate::core_ops::telegram_auth::verify_telegram_webapp_init_data(
        raw,
        bot_token,
        now.timestamp(),
        TELEGRAM_PILOT_MAX_AGE_SECONDS,
    )
    .map_err(|_| AudienceError::InvalidEvidence)?;
    // The verified MAC identifies the signed sorted URL-DECODED content. Raw URL
    // ordering, escape case, '+' vs '%20' and hash hex case cannot refresh replay.
    let signature = url::form_urlencoded::parse(raw.as_bytes())
        .find(|(k, _)| k == "hash")
        .map(|(_, v)| v.to_ascii_lowercase())
        .ok_or(AudienceError::InvalidEvidence)?;
    let mut replay = Sha256::new();
    replay.update(b"GENEZIS/TELEGRAM-SIGNED/v1\0");
    for v in [
        bot_id.to_string(),
        origin.origin().ascii_serialization(),
        signature,
    ] {
        replay.update((v.len() as u64).to_be_bytes());
        replay.update(v.as_bytes());
    }
    let replay_bytes: [u8; 32] = replay.finalize().into();
    let replay_key = replay_bytes
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let policy_digest: [u8; 32] = Sha256::digest(
        format!(
            "platform:{bot_id}:{}:{configured_owner}",
            origin.origin().ascii_serialization()
        )
        .as_bytes(),
    )
    .into();
    let one: PositiveInteger = "1".parse().map_err(|_| AudienceError::InvalidEvidence)?;
    let expires = DateTime::<Utc>::from_timestamp(
        verified
            .auth_date
            .checked_add(TELEGRAM_PILOT_MAX_AGE_SECONDS + 1)
            .ok_or(AudienceError::Expired)?,
        0,
    )
    .ok_or(AudienceError::Expired)?;
    let audience = ConfiguredAudience {
        value: bot_id.to_string(),
        origin: origin.origin().ascii_serialization(),
        lineage: Lineage::Application {
            binding_id: TELEGRAM_PLATFORM_BINDING_ID
                .to_owned()
                .try_into()
                .map_err(|_| AudienceError::InvalidEvidence)?,
            binding_epoch: one.clone(),
        },
        provenance: SourceProvenance::TelegramPlatform,
    };
    let source = Arc::new(Mutex::new(CurrentState {
        generation: one.clone(),
        issuer_revision: one.clone(),
        revoked: false,
        ready: true,
        issuer_scoped: true,
        reviewer_scoped: false,
        issuer_not_before: now,
        issuer_expires_at: expires,
        binding_epoch: Some(one.clone()),
        policy_digest,
        reservation: None,
    }));
    let binding = || CurrentBinding {
        source: source.clone(),
        generation: one.clone(),
        issuer_revision: one.clone(),
        binding_epoch: Some(one.clone()),
        expected_policy_digest: policy_digest,
    };
    let context_id: OpaqueId = format!("tg-proof-{replay_key}")
        .try_into()
        .map_err(|_| AudienceError::InvalidEvidence)?;
    let subject = ServerVerifiedSubject {
        audience: audience.clone(),
        provider_subject: verified.user_id.to_string(),
        context_id: context_id.clone(),
        nonce_hash: replay_bytes,
        verified_at: now,
        expires_at: expires,
        binding: binding(),
    };
    let ingress = TrustedSessionIngress {
        audience,
        context_id,
        binding: binding(),
        issued_at: now,
        expires_at: expires,
    };
    Ok(TelegramProviderAdmission {
        subject,
        ingress,
        user_id: verified.user_id,
        bot_id,
        configured_owner,
        replay_key,
    })
}

#[cfg(test)]
mod live01_provider_tests {
    use super::*;
    fn signed(date: i64) -> String {
        crate::core_ops::telegram_auth::sign_telegram_webapp_init_data_for_test(
            &[
                ("user", r#"{"id":42,"first_name":"A B"}"#),
                ("auth_date", &date.to_string()),
            ],
            "123456:synthetic-wave2-only",
        )
    }
    #[test]
    fn live01_replay_is_signed_content_not_url_representation() {
        let now = DateTime::<Utc>::from_timestamp(1800000000, 0).unwrap();
        let raw = signed(now.timestamp());
        let altered = raw
            .split('&')
            .rev()
            .collect::<Vec<_>>()
            .join("&")
            .replace('+', "%20")
            .replace("%7B", "%7b");
        assert_ne!(raw, altered);
        let a = verify_platform_telegram(
            &raw,
            "123456:synthetic-wave2-only",
            "42",
            "https://genezis.jcmir.ru",
            now,
        )
        .unwrap();
        let b = verify_platform_telegram(
            &altered,
            "123456:synthetic-wave2-only",
            "42",
            "https://genezis.jcmir.ru",
            now,
        )
        .unwrap();
        assert_eq!(a.replay_key(), b.replay_key());
        assert_eq!(a.subject().provenance(), SourceProvenance::TelegramPlatform);
        assert_eq!(a.subject_id(), "subj-tg-42");
        assert!(a.subject().ensure_ingress(a.ingress(), now).is_ok());
    }
    #[test]
    fn live01_pilot_300_seconds_and_mandatory_owner_config() {
        let now = DateTime::<Utc>::from_timestamp(1800000000, 0).unwrap();
        assert!(
            verify_platform_telegram(
                &signed(now.timestamp() - 300),
                "123456:synthetic-wave2-only",
                "42",
                "https://genezis.jcmir.ru",
                now
            )
            .is_ok()
        );
        assert!(
            verify_platform_telegram(
                &signed(now.timestamp() - 301),
                "123456:synthetic-wave2-only",
                "42",
                "https://genezis.jcmir.ru",
                now
            )
            .is_err()
        );
        assert!(
            verify_platform_telegram(
                &signed(now.timestamp()),
                "123456:synthetic-wave2-only",
                "",
                "https://genezis.jcmir.ru",
                now
            )
            .is_err()
        );
        assert!(
            verify_platform_telegram(
                &signed(now.timestamp()),
                "123456:wrong-bot-key",
                "42",
                "https://genezis.jcmir.ru",
                now
            )
            .is_err()
        );
        let duplicate = format!("{}&auth_date={}", signed(now.timestamp()), now.timestamp());
        assert!(
            verify_platform_telegram(
                &duplicate,
                "123456:synthetic-wave2-only",
                "42",
                "https://genezis.jcmir.ru",
                now
            )
            .is_err()
        );
    }
}

/// Finite credential-profile metadata from the already verified deployment policy.
/// This is NOT a provider/identity/bootstrap admission constructor.
pub(crate) fn bootstrap_cookie_audience(
    policy: &super::bootstrap_policy::BootstrapPolicy,
) -> Result<ConfiguredAudience, AudienceError> {
    let p = policy.document();
    Ok(ConfiguredAudience {
        value: p.bootstrap_audience.clone(),
        origin: p.origin.clone(),
        lineage: Lineage::IndependentBootstrap {
            policy_version: p
                .version
                .to_string()
                .parse()
                .map_err(|_| AudienceError::InvalidEvidence)?,
            policy_sha256: super::bootstrap_receipts::digest_bytes(policy.policy_sha256())
                .map_err(|_| AudienceError::InvalidEvidence)?,
        },
        provenance: SourceProvenance::TelegramPlatform,
    })
}
impl TrustedSessionIngress {
    pub(crate) fn is_verified_bootstrap_source(&self) -> bool {
        self.provenance() == SourceProvenance::TelegramPlatform && self.audience.is_bootstrap()
    }
}
impl BoundBootstrapSubject {
    /// Retain the SAME sealed, current nomination for the subsequent native MFA
    /// workflow, not another consumption permit. Reservation/consume remains
    /// single-use in the primary UOW; this exposes no raw-data constructor.
    pub(crate) fn retain_native_nomination(
        &self,
        authenticated: &super::bootstrap_service::AuthenticatedBootstrapContext,
        uow: &super::store::IdentityUnitOfWork,
        clock: &super::store::DbUtc,
        context: &super::bootstrap_storage::Locked<super::bootstrap_storage::ContextRow>,
        policy: &super::bootstrap_policy::BootstrapPolicy,
    ) -> Result<Arc<Self>, AudienceError> {
        authenticated
            .ensure_current(uow, clock, context, policy)
            .map_err(|_| AudienceError::ContextMismatch)?;
        self.ensure_current(clock.value())?;
        if self.subject.context_id() != context.row().id
            || self.subject.provenance() != SourceProvenance::TelegramPlatform
        {
            return Err(AudienceError::ContextMismatch);
        }
        Ok(Arc::new(Self {
            subject: ServerVerifiedSubject {
                audience: self.subject.audience.clone(),
                provider_subject: self.subject.provider_subject.clone(),
                context_id: self.subject.context_id.clone(),
                nonce_hash: self.subject.nonce_hash,
                verified_at: self.subject.verified_at,
                expires_at: self.subject.expires_at,
                binding: CurrentBinding {
                    source: self.subject.binding.source.clone(),
                    generation: self.subject.binding.generation.clone(),
                    issuer_revision: self.subject.binding.issuer_revision.clone(),
                    binding_epoch: self.subject.binding.binding_epoch.clone(),
                    expected_policy_digest: self.subject.binding.expected_policy_digest,
                },
            },
            reserved_identity_id: self.reserved_identity_id.clone(),
            admission_id: self.admission_id.clone(),
            nomination_id: self.nomination_id.clone(),
            prospective_project_id: self.prospective_project_id.clone(),
            final_receipt_digest: self.final_receipt_digest,
            identity_epoch: self.identity_epoch.clone(),
            reviewer_id: self.reviewer_id.clone(),
            reviewer_identity_ref: self.reviewer_identity_ref.clone(),
        }))
    }
}

impl BoundBootstrapSubject {
    pub(crate) fn retain_verified_ingress(
        &self,
        ingress: &TrustedSessionIngress,
        now: DateTime<Utc>,
    ) -> Result<TrustedSessionIngress, AudienceError> {
        self.ensure_current(now)?;
        self.subject.ensure_ingress(ingress, now)?;
        Ok(TrustedSessionIngress {
            audience: ingress.audience.clone(),
            context_id: ingress.context_id.clone(),
            issued_at: ingress.issued_at,
            expires_at: ingress.expires_at,
            binding: CurrentBinding {
                source: ingress.binding.source.clone(),
                generation: ingress.binding.generation.clone(),
                issuer_revision: ingress.binding.issuer_revision.clone(),
                binding_epoch: ingress.binding.binding_epoch.clone(),
                expected_policy_digest: ingress.binding.expected_policy_digest,
            },
        })
    }
}

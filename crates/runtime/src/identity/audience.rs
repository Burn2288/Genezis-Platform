//! Audience and provider proof boundaries. Parsing data never creates provenance.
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
    value: OpaqueId,
    origin: String,
    lineage: Lineage,
    provenance: SourceProvenance,
}
impl ConfiguredAudience {
    pub fn as_str(&self) -> &str {
        self.value.as_str()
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
struct CurrentState {
    generation: PositiveInteger,
    issuer_revision: PositiveInteger,
    revoked: bool,
    ready: bool,
}
struct CurrentBinding {
    source: Arc<Mutex<CurrentState>>,
    generation: PositiveInteger,
    issuer_revision: PositiveInteger,
}
impl CurrentBinding {
    fn check(&self) -> Result<(), AudienceError> {
        let state = self
            .source
            .lock()
            .map_err(|_| AudienceError::CurrentStateUnavailable)?;
        if state.revoked {
            return Err(AudienceError::Revoked);
        }
        if !state.ready {
            return Err(AudienceError::CurrentStateUnavailable);
        }
        if state.generation != self.generation || state.issuer_revision != self.issuer_revision {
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
        self.binding.check()?;
        if now < self.verified_at || now >= self.expires_at {
            return Err(AudienceError::Expired);
        }
        Ok(())
    }
    pub(crate) fn provenance(&self) -> SourceProvenance {
        self.audience.provenance()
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
}
impl BoundBootstrapSubject {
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
        Ok(())
    }
}
/// Actual private-ingress contract. No public JSON/bool/ID constructor.
pub struct TrustedSessionIngress {
    audience: ConfiguredAudience,
    context_id: OpaqueId,
    binding: CurrentBinding,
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
        self.binding.check()?;
        if now >= self.expires_at {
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

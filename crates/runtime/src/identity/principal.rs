//! Purpose-bound operational identity. Metadata is never authentication authority.
use super::audience::{
    BoundBootstrapSubject, ConfiguredAudience, ServerVerifiedSubject, SourceProvenance,
};
use super::store::{CurrentSources, DbUtc, UowBinding};
use chrono::{DateTime, Utc};
use genezis_contracts::{OpaqueId, PositiveInteger};
use std::fmt;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IdentityError {
    InvalidIdentifier,
    InvalidEpoch,
    InvalidProviderTuple,
    IdentityConflict,
    IdentityNotEstablished,
    ProviderRevoked,
    AudienceMismatch,
    EpochChanged,
    AuthorityUnavailable,
    InvalidVerifiedSource,
    PhysicalRepresentationUnavailable,
    EntropyUnavailable,
    StorageUnavailable,
}
impl fmt::Display for IdentityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "IDENTITY_UNAVAILABLE:{self:?}")
    }
}
impl std::error::Error for IdentityError {}

/// Selector/comparison metadata; parsing does not establish an identity.
#[derive(Clone, Eq, PartialEq)]
pub struct IdentityId(OpaqueId);
impl IdentityId {
    pub fn parse_selector(value: String) -> Result<Self, IdentityError> {
        OpaqueId::try_from(value)
            .map(Self)
            .map_err(|_| IdentityError::InvalidIdentifier)
    }
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
    /// Only trusted server reservation uses new random operational IDs.
    pub(crate) fn generate() -> Result<Self, IdentityError> {
        let mut bytes = [0u8; 32];
        getrandom::getrandom(&mut bytes).map_err(|_| IdentityError::EntropyUnavailable)?;
        let mut value = String::from("id-");
        for byte in bytes {
            use fmt::Write;
            write!(&mut value, "{byte:02x}").expect("String write");
        }
        Self::parse_selector(value)
    }
}
#[derive(Clone, Eq, PartialEq, Ord, PartialOrd)]
pub struct IdentityEpoch(PositiveInteger);
impl IdentityEpoch {
    pub fn parse_selector(value: &str) -> Result<Self, IdentityError> {
        value
            .parse()
            .map(Self)
            .map_err(|_| IdentityError::InvalidEpoch)
    }
    pub fn value(&self) -> &PositiveInteger {
        &self.0
    }
    pub(crate) fn from_value(value: PositiveInteger) -> Self {
        Self(value)
    }
    pub(crate) fn to_pg_i64(&self) -> Result<i64, IdentityError> {
        positive_to_pg_i64(&self.0)
    }
}
/// Physical adapter bound only: canonical PositiveInteger never expands large exponents.
pub(crate) fn positive_to_pg_i64(value: &PositiveInteger) -> Result<i64, IdentityError> {
    if value.is_at_least_u64(i64::MAX as u64 + 1) {
        return Err(IdentityError::PhysicalRepresentationUnavailable);
    }
    let canonical = value.to_string();
    let (digits, exponent) = canonical
        .split_once('e')
        .ok_or(IdentityError::PhysicalRepresentationUnavailable)?;
    let digits: i64 = digits
        .parse()
        .map_err(|_| IdentityError::PhysicalRepresentationUnavailable)?;
    let exponent: u32 = exponent
        .parse()
        .map_err(|_| IdentityError::PhysicalRepresentationUnavailable)?;
    digits
        .checked_mul(
            10i64
                .checked_pow(exponent)
                .ok_or(IdentityError::PhysicalRepresentationUnavailable)?,
        )
        .ok_or(IdentityError::PhysicalRepresentationUnavailable)
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IdentityState {
    Established,
    DeletionPending,
    Deleted,
}
impl IdentityState {
    pub(crate) fn from_storage(value: &str) -> Result<Self, IdentityError> {
        match value {
            "ESTABLISHED" => Ok(Self::Established),
            "DELETION_PENDING" => Ok(Self::DeletionPending),
            "DELETED" => Ok(Self::Deleted),
            _ => Err(IdentityError::IdentityNotEstablished),
        }
    }
    pub(crate) fn as_storage(self) -> &'static str {
        match self {
            Self::Established => "ESTABLISHED",
            Self::DeletionPending => "DELETION_PENDING",
            Self::Deleted => "DELETED",
        }
    }
}
/// Exact provider metadata. This type carries NO verified-source provenance.
#[derive(Clone, Eq, PartialEq)]
pub struct ProviderTuple {
    provider: &'static str,
    audience: String,
    subject: String,
}
impl ProviderTuple {
    pub(crate) fn telegram(audience: &str, subject: &str) -> Result<Self, IdentityError> {
        if audience.is_empty()
            || audience.chars().count() > 2048
            || audience.chars().any(char::is_control)
            || subject.is_empty()
            || subject.len() > 16
            || !subject.bytes().all(|b| b.is_ascii_digit())
            || subject.starts_with('0')
        {
            return Err(IdentityError::InvalidProviderTuple);
        }
        let numeric: u64 = subject
            .parse()
            .map_err(|_| IdentityError::InvalidProviderTuple)?;
        if numeric > 9_007_199_254_740_991 {
            return Err(IdentityError::InvalidProviderTuple);
        }
        Ok(Self {
            provider: "TELEGRAM",
            audience: audience.to_owned(),
            subject: subject.to_owned(),
        })
    }
    pub(crate) fn provider(&self) -> &str {
        self.provider
    }
    pub(crate) fn audience(&self) -> &str {
        &self.audience
    }
    pub(crate) fn provider_subject(&self) -> &str {
        &self.subject
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ProviderBindingState {
    Verified,
    Revoked,
}
/// Loaded record data, NOT a current-store witness or authorization token.
#[derive(Clone)]
pub(crate) struct IdentityRecord {
    id: IdentityId,
    version: PositiveInteger,
    epoch: IdentityEpoch,
    state: IdentityState,
}
impl IdentityRecord {
    pub(crate) fn from_storage(
        id: IdentityId,
        version: PositiveInteger,
        epoch: IdentityEpoch,
        state: IdentityState,
    ) -> Self {
        Self {
            id,
            version,
            epoch,
            state,
        }
    }
    pub(crate) fn id(&self) -> &IdentityId {
        &self.id
    }
    pub(crate) fn version(&self) -> &PositiveInteger {
        &self.version
    }
    pub(crate) fn epoch(&self) -> &IdentityEpoch {
        &self.epoch
    }
    pub(crate) fn state(&self) -> IdentityState {
        self.state
    }
}
#[derive(Clone)]
pub(crate) struct ProviderBindingRecord {
    id: OpaqueId,
    version: PositiveInteger,
    identity_id: IdentityId,
    tuple: ProviderTuple,
    verified_at: DateTime<Utc>,
    state: ProviderBindingState,
}
impl ProviderBindingRecord {
    pub(crate) fn from_storage(
        id: OpaqueId,
        version: PositiveInteger,
        identity_id: IdentityId,
        tuple: ProviderTuple,
        verified_at: DateTime<Utc>,
        state: ProviderBindingState,
    ) -> Self {
        Self {
            id,
            version,
            identity_id,
            tuple,
            verified_at,
            state,
        }
    }
    pub(crate) fn id(&self) -> &OpaqueId {
        &self.id
    }
    pub(crate) fn version(&self) -> &PositiveInteger {
        &self.version
    }
    pub(crate) fn identity_id(&self) -> &IdentityId {
        &self.identity_id
    }
    pub(crate) fn tuple(&self) -> &ProviderTuple {
        &self.tuple
    }
    pub(crate) fn verified_at(&self) -> DateTime<Utc> {
        self.verified_at
    }
    pub(crate) fn state(&self) -> ProviderBindingState {
        self.state
    }
}

/// Provisional data decision; not an identity, current witness or commit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ResolutionDecision {
    CreateReserved,
    ReuseExact,
}

/// The authoritative owner must lock exact tuple absence/reservation as well as rows.
/// This pure check never treats a revoked record as absence or reallocates an ID.
fn inspect_binding(
    verified_tuple: &ProviderTuple,
    admitted_id: &IdentityId,
    admitted_epoch: &IdentityEpoch,
    current_identity: Option<&IdentityRecord>,
    current_binding: Option<&ProviderBindingRecord>,
) -> Result<ResolutionDecision, IdentityError> {
    match (current_identity, current_binding) {
        (None, None) => {
            if admitted_epoch != &IdentityEpoch::parse_selector("1")? {
                return Err(IdentityError::EpochChanged);
            }
            Ok(ResolutionDecision::CreateReserved)
        }
        (Some(identity), Some(binding)) => {
            if binding.state != ProviderBindingState::Verified {
                return Err(IdentityError::ProviderRevoked);
            }
            if identity.state != IdentityState::Established {
                return Err(IdentityError::IdentityNotEstablished);
            }
            if identity.id != *admitted_id
                || binding.identity_id != identity.id
                || binding.tuple != *verified_tuple
            {
                return Err(IdentityError::IdentityConflict);
            }
            if identity.epoch != *admitted_epoch {
                return Err(IdentityError::EpochChanged);
            }
            Ok(ResolutionDecision::ReuseExact)
        }
        _ => Err(IdentityError::IdentityConflict),
    }
}

/// Store-loaded data bound to source context. It cannot mint verified evidence or
/// a same-UOW ResolvedSubject; S4 must enforce its locked witness at application.
pub(crate) struct CurrentIdentitySnapshot {
    uow: Arc<UowBinding>,
    audience: ConfiguredAudience,
    tuple: ProviderTuple,
    admitted_id: IdentityId,
    admitted_epoch: IdentityEpoch,
    source_context: OpaqueId,
    now: DateTime<Utc>,
    identity: Option<IdentityRecord>,
    binding: Option<ProviderBindingRecord>,
}
impl CurrentIdentitySnapshot {
    /// Application resolution starts only from actual owner-locked current rows.
    pub(crate) fn from_current_sources(
        subject: &ServerVerifiedSubject,
        source: &CurrentSources,
        uow: UowBinding,
    ) -> Result<Self, IdentityError> {
        if subject.audience().is_bootstrap() || subject.audience().application_binding().is_none() {
            return Err(IdentityError::InvalidVerifiedSource);
        }
        if !uow.matches(source.binding()) || subject.audience() != source.audience() {
            return Err(IdentityError::InvalidVerifiedSource);
        }
        subject
            .ensure_current(source.now())
            .map_err(|_| IdentityError::InvalidVerifiedSource)?;
        let tuple =
            ProviderTuple::telegram(subject.audience().as_str(), subject.provider_subject())?;
        if source.tuple() != &tuple {
            return Err(IdentityError::IdentityConflict);
        }
        let (admitted_id, admitted_epoch) = match source.identity() {
            Some(row) => (row.id.clone(), row.epoch.clone()),
            None => (IdentityId::generate()?, IdentityEpoch::parse_selector("1")?),
        };
        Ok(Self {
            uow: Arc::new(uow),
            audience: source.audience().clone(),
            tuple,
            admitted_id,
            admitted_epoch,
            source_context: subject
                .context_id()
                .to_owned()
                .try_into()
                .map_err(|_| IdentityError::InvalidVerifiedSource)?,
            now: source.now(),
            identity: source.identity().cloned(),
            binding: source.provider_binding().cloned(),
        })
    }
    /// Final bootstrap proof freezes admitted UID/epoch; never substitute today's epoch.
    pub(crate) fn from_bound_bootstrap_sources(
        bound: &BoundBootstrapSubject,
        source: &CurrentSources,
        uow: UowBinding,
    ) -> Result<Self, IdentityError> {
        bound
            .ensure_current(source.now())
            .map_err(|_| IdentityError::InvalidVerifiedSource)?;
        if !uow.matches(source.binding()) || bound.subject().audience() != source.audience() {
            return Err(IdentityError::InvalidVerifiedSource);
        }
        let tuple = ProviderTuple::telegram(
            bound.subject().audience().as_str(),
            bound.subject().provider_subject(),
        )?;
        if source.tuple() != &tuple {
            return Err(IdentityError::IdentityConflict);
        }
        Ok(Self {
            uow: Arc::new(uow),
            audience: source.audience().clone(),
            tuple,
            admitted_id: IdentityId::parse_selector(bound.reserved_identity_id().to_owned())?,
            admitted_epoch: IdentityEpoch::from_value(bound.identity_epoch().clone()),
            source_context: bound
                .subject()
                .context_id()
                .to_owned()
                .try_into()
                .map_err(|_| IdentityError::InvalidVerifiedSource)?,
            now: source.now(),
            identity: source.identity().cloned(),
            binding: source.provider_binding().cloned(),
        })
    }
    pub(crate) fn from_locked_data(
        audience: ConfiguredAudience,
        tuple: ProviderTuple,
        admitted_id: IdentityId,
        admitted_epoch: IdentityEpoch,
        source_context: OpaqueId,
        uow: UowBinding,
        clock: &DbUtc,
        identity: Option<IdentityRecord>,
        binding: Option<ProviderBindingRecord>,
    ) -> Result<Self, IdentityError> {
        if !uow.matches(clock.binding()) {
            return Err(IdentityError::InvalidVerifiedSource);
        }
        if tuple.audience() != audience.as_str() {
            return Err(IdentityError::AudienceMismatch);
        }
        Ok(Self {
            uow: Arc::new(uow),
            audience,
            tuple,
            admitted_id,
            admitted_epoch,
            source_context,
            now: clock.value(),
            identity,
            binding,
        })
    }
    pub(crate) fn identity(&self) -> Option<&IdentityRecord> {
        self.identity.as_ref()
    }
    pub(crate) fn binding(&self) -> Option<&ProviderBindingRecord> {
        self.binding.as_ref()
    }
    pub(crate) fn admitted_id(&self) -> &IdentityId {
        &self.admitted_id
    }
    pub(crate) fn admitted_epoch(&self) -> &IdentityEpoch {
        &self.admitted_epoch
    }
    pub(crate) fn now(&self) -> DateTime<Utc> {
        self.now
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum IdentityResolutionKind {
    CreateReserved,
    ReuseExact,
}
/// Provisional exact write decision. Not committed success or authentication.
pub(crate) struct IdentityResolutionPlan {
    uow: Arc<UowBinding>,
    kind: IdentityResolutionKind,
    identity_id: IdentityId,
    identity_epoch: IdentityEpoch,
    identity_version: PositiveInteger,
    existing_binding: Option<ProviderBindingRecord>,
    tuple: ProviderTuple,
    audience: ConfiguredAudience,
    source_context: OpaqueId,
    verified_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
    provenance: SourceProvenance,
    bootstrap_admission: Option<OpaqueId>,
    bootstrap_final_digest: Option<[u8; 32]>,
}
impl IdentityResolutionPlan {
    pub(crate) fn bootstrap_final_digest(&self) -> Option<[u8; 32]> {
        self.bootstrap_final_digest
    }
    pub(crate) fn recheck_application(
        &self,
        subject: &ServerVerifiedSubject,
        clock: &DbUtc,
    ) -> Result<(), IdentityError> {
        if self.bootstrap_admission.is_some() || subject.audience().is_bootstrap() {
            return Err(IdentityError::InvalidVerifiedSource);
        }
        self.recheck_subject(subject, clock)
    }
    pub(crate) fn recheck_bootstrap(
        &self,
        bound: &BoundBootstrapSubject,
        clock: &DbUtc,
    ) -> Result<(), IdentityError> {
        bound
            .ensure_current(clock.value())
            .map_err(|_| IdentityError::InvalidVerifiedSource)?;
        if self.bootstrap_admission() != Some(bound.admission_id())
            || self.identity_id.as_str() != bound.reserved_identity_id()
            || self.identity_epoch.value() != bound.identity_epoch()
            || self.bootstrap_final_digest != Some(bound.final_receipt_digest())
        {
            return Err(IdentityError::IdentityConflict);
        }
        self.recheck_subject(bound.subject(), clock)
    }
    fn recheck_subject(
        &self,
        subject: &ServerVerifiedSubject,
        clock: &DbUtc,
    ) -> Result<(), IdentityError> {
        if !self.uow.matches(clock.binding()) {
            return Err(IdentityError::InvalidVerifiedSource);
        }
        subject
            .ensure_current(clock.value())
            .map_err(|_| IdentityError::InvalidVerifiedSource)?;
        let tuple =
            ProviderTuple::telegram(subject.audience().as_str(), subject.provider_subject())?;
        if subject.audience() != &self.audience
            || subject.context_id() != self.source_context.as_str()
            || subject.provenance() != self.provenance
            || subject.expires_at() != self.expires_at
            || tuple != self.tuple
        {
            return Err(IdentityError::InvalidVerifiedSource);
        }
        Ok(())
    }
    pub(crate) fn matches_uow(&self, uow: &UowBinding) -> bool {
        self.uow.matches(uow)
    }
    pub(crate) fn kind(&self) -> IdentityResolutionKind {
        self.kind
    }
    pub(crate) fn identity_id(&self) -> &IdentityId {
        &self.identity_id
    }
    pub(crate) fn identity_epoch(&self) -> &IdentityEpoch {
        &self.identity_epoch
    }
    pub(crate) fn identity_version(&self) -> &PositiveInteger {
        &self.identity_version
    }
    pub(crate) fn existing_binding(&self) -> Option<&ProviderBindingRecord> {
        self.existing_binding.as_ref()
    }
    pub(crate) fn tuple(&self) -> &ProviderTuple {
        &self.tuple
    }
    pub(crate) fn audience(&self) -> &ConfiguredAudience {
        &self.audience
    }
    pub(crate) fn source_context(&self) -> &str {
        self.source_context.as_str()
    }
    pub(crate) fn verified_at(&self) -> DateTime<Utc> {
        self.verified_at
    }
    pub(crate) fn expires_at(&self) -> DateTime<Utc> {
        self.expires_at
    }
    pub(crate) fn provenance(&self) -> SourceProvenance {
        self.provenance
    }
    pub(crate) fn bootstrap_admission(&self) -> Option<&str> {
        self.bootstrap_admission.as_ref().map(OpaqueId::as_str)
    }
}

pub(crate) fn plan_application_binding(
    subject: &ServerVerifiedSubject,
    current: &CurrentIdentitySnapshot,
) -> Result<IdentityResolutionPlan, IdentityError> {
    check_application_source(subject)?;
    make_plan(subject, current, None, None)
}
pub(crate) fn plan_bootstrap_binding(
    bound: &BoundBootstrapSubject,
    current: &CurrentIdentitySnapshot,
) -> Result<IdentityResolutionPlan, IdentityError> {
    check_bootstrap_source(
        bound,
        &current.admitted_id,
        &current.admitted_epoch,
        current.now,
    )?;
    let admission = OpaqueId::try_from(bound.admission_id().to_owned())
        .map_err(|_| IdentityError::InvalidVerifiedSource)?;
    make_plan(
        bound.subject(),
        current,
        Some(admission),
        Some(bound.final_receipt_digest()),
    )
}
fn check_application_source(subject: &ServerVerifiedSubject) -> Result<(), IdentityError> {
    if subject.audience().is_bootstrap() || subject.audience().application_binding().is_none() {
        return Err(IdentityError::InvalidVerifiedSource);
    }
    Ok(())
}
fn check_bootstrap_source(
    bound: &BoundBootstrapSubject,
    id: &IdentityId,
    epoch: &IdentityEpoch,
    now: DateTime<Utc>,
) -> Result<(), IdentityError> {
    bound
        .ensure_current(now)
        .map_err(|_| IdentityError::InvalidVerifiedSource)?;
    if bound.reserved_identity_id() != id.as_str() {
        return Err(IdentityError::IdentityConflict);
    }
    if bound.identity_epoch() != epoch.value() {
        return Err(IdentityError::EpochChanged);
    }
    Ok(())
}
/// Shared evidence/row assessment used by actual plan creation. This helper does
/// not construct a store/UOW witness or a ResolvedSubject.
fn assess_resolution(
    subject: &ServerVerifiedSubject,
    audience: &ConfiguredAudience,
    expected_tuple: &ProviderTuple,
    context: &str,
    now: DateTime<Utc>,
    id: &IdentityId,
    epoch: &IdentityEpoch,
    identity: Option<&IdentityRecord>,
    binding: Option<&ProviderBindingRecord>,
) -> Result<(ProviderTuple, ResolutionDecision), IdentityError> {
    subject
        .ensure_current(now)
        .map_err(|_| IdentityError::InvalidVerifiedSource)?;
    if subject.audience() != audience {
        return Err(IdentityError::AudienceMismatch);
    }
    if subject.context_id() != context || subject.provider() != "TELEGRAM" {
        return Err(IdentityError::InvalidVerifiedSource);
    }
    let tuple = ProviderTuple::telegram(subject.audience().as_str(), subject.provider_subject())?;
    if &tuple != expected_tuple {
        return Err(IdentityError::IdentityConflict);
    }
    let decision = inspect_binding(&tuple, id, epoch, identity, binding)?;
    Ok((tuple, decision))
}
fn make_plan(
    subject: &ServerVerifiedSubject,
    current: &CurrentIdentitySnapshot,
    bootstrap_admission: Option<OpaqueId>,
    bootstrap_final_digest: Option<[u8; 32]>,
) -> Result<IdentityResolutionPlan, IdentityError> {
    let (tuple, decision) = assess_resolution(
        subject,
        &current.audience,
        &current.tuple,
        current.source_context.as_str(),
        current.now,
        &current.admitted_id,
        &current.admitted_epoch,
        current.identity.as_ref(),
        current.binding.as_ref(),
    )?;
    let kind = match decision {
        ResolutionDecision::CreateReserved => IdentityResolutionKind::CreateReserved,
        ResolutionDecision::ReuseExact => IdentityResolutionKind::ReuseExact,
    };
    let identity_version = match current.identity.as_ref() {
        Some(row) => row.version.clone(),
        None => "1".parse().map_err(|_| IdentityError::InvalidEpoch)?,
    };
    let verified_at = current
        .binding
        .as_ref()
        .map_or(subject.verified_at(), |row| row.verified_at);
    Ok(IdentityResolutionPlan {
        uow: Arc::clone(&current.uow),
        kind,
        identity_id: current.admitted_id.clone(),
        identity_epoch: current.admitted_epoch.clone(),
        identity_version,
        existing_binding: current.binding.clone(),
        tuple,
        audience: current.audience.clone(),
        source_context: current.source_context.clone(),
        verified_at,
        expires_at: subject.expires_at(),
        provenance: subject.provenance(),
        bootstrap_admission,
        bootstrap_final_digest,
    })
}

/// Same-open-UOW reference only, never prior durable identity or capability.
/// Constructed by the fixed S4 writer after applying the exact plan.
pub(crate) struct ResolvedSubject {
    plan: IdentityResolutionPlan,
    identity: IdentityRecord,
    provider: ProviderBindingRecord,
}
impl ResolvedSubject {
    pub(crate) fn from_applied_plan(
        plan: IdentityResolutionPlan,
        writer_uow: &UowBinding,
        identity: IdentityRecord,
        provider: ProviderBindingRecord,
    ) -> Result<Self, IdentityError> {
        if !plan.uow.matches(writer_uow) {
            return Err(IdentityError::InvalidVerifiedSource);
        }
        if identity.id != plan.identity_id
            || identity.epoch != plan.identity_epoch
            || identity.version != plan.identity_version
            || identity.state != IdentityState::Established
            || provider.identity_id != identity.id
            || provider.tuple != plan.tuple
            || provider.verified_at != plan.verified_at
            || provider.state != ProviderBindingState::Verified
        {
            return Err(IdentityError::IdentityConflict);
        }
        if let Some(existing) = &plan.existing_binding {
            if provider.id != existing.id || provider.version != existing.version {
                return Err(IdentityError::IdentityConflict);
            }
        } else if provider.version != "1".parse().map_err(|_| IdentityError::InvalidEpoch)? {
            return Err(IdentityError::IdentityConflict);
        }
        Ok(Self {
            plan,
            identity,
            provider,
        })
    }
    pub(crate) fn identity_id(&self) -> &IdentityId {
        self.identity.id()
    }
    pub(crate) fn identity_epoch(&self) -> &IdentityEpoch {
        self.identity.epoch()
    }
    pub(crate) fn identity_version(&self) -> &PositiveInteger {
        self.identity.version()
    }
    pub(crate) fn provider_binding(&self) -> &ProviderBindingRecord {
        &self.provider
    }
    pub(crate) fn audience(&self) -> &ConfiguredAudience {
        self.plan.audience()
    }
    pub(crate) fn provenance(&self) -> SourceProvenance {
        self.plan.provenance()
    }
    pub(crate) fn source_context(&self) -> &str {
        self.plan.source_context()
    }
    pub(crate) fn expires_at(&self) -> DateTime<Utc> {
        self.plan.expires_at()
    }
    pub(crate) fn matches_uow(&self, uow: &UowBinding) -> bool {
        self.plan.uow.matches(uow)
    }
    pub(crate) fn uow_binding(&self) -> &UowBinding {
        &self.plan.uow
    }
}

macro_rules! redacted { ($($ty:ty),+ $(,)?) => { $(impl fmt::Debug for $ty { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(concat!(stringify!($ty),"([redacted])")) } })+ }; }
redacted!(
    ResolvedSubject,
    CurrentIdentitySnapshot,
    IdentityResolutionPlan,
    IdentityId,
    IdentityEpoch,
    ProviderTuple,
    IdentityRecord,
    ProviderBindingRecord
);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opaque_uid_preserves_utf8_and_scalar_limits() {
        let value = "🙂".repeat(128);
        assert_eq!(
            IdentityId::parse_selector(value.clone()).unwrap().as_str(),
            value
        );
        assert!(IdentityId::parse_selector("🙂".repeat(129)).is_err());
        assert!(IdentityId::parse_selector(String::new()).is_err());
        assert_ne!(
            IdentityId::parse_selector("é".into()).unwrap(),
            IdentityId::parse_selector("e\u{301}".into()).unwrap()
        );
    }
    #[test]
    fn positive_epoch_is_exact_and_pg_bound_is_explicit() {
        assert_eq!(
            IdentityEpoch::parse_selector("1e3").unwrap().to_pg_i64(),
            Ok(1000)
        );
        assert_eq!(
            IdentityEpoch::parse_selector("9223372036854775807")
                .unwrap()
                .to_pg_i64(),
            Ok(i64::MAX)
        );
        for value in ["9223372036854775808", "1e100000"] {
            assert_eq!(
                IdentityEpoch::parse_selector(value).unwrap().to_pg_i64(),
                Err(IdentityError::PhysicalRepresentationUnavailable)
            );
        }
        assert_eq!(
            IdentityEpoch::parse_selector("1.0").unwrap(),
            IdentityEpoch::parse_selector("1").unwrap()
        );
        for value in ["0", "-1", "1.1", "01"] {
            assert!(IdentityEpoch::parse_selector(value).is_err());
        }
    }
    #[test]
    fn telegram_tuple_is_canonical_and_audience_exact() {
        assert!(ProviderTuple::telegram("🙂".repeat(2048).as_str(), "9007199254740991").is_ok());
        assert!(ProviderTuple::telegram("🙂".repeat(2049).as_str(), "1").is_err());
        for value in ["0", "01", "-1", "1.0", "1e3", "9007199254740992", "١", " 1"] {
            assert!(ProviderTuple::telegram("aud", value).is_err());
        }
        assert_ne!(
            ProviderTuple::telegram("aud", "1").unwrap(),
            ProviderTuple::telegram("AUD", "1").unwrap()
        );
    }
    #[test]
    fn uid_allocation_is_server_random_and_redacted() {
        let a = IdentityId::generate().unwrap();
        let b = IdentityId::generate().unwrap();
        assert_ne!(a, b);
        assert_eq!(a.as_str().len(), 67);
        assert!(a.as_str().starts_with("id-"));
        assert!(!format!("{a:?}").contains(a.as_str()));
        let tuple = ProviderTuple::telegram("private-audience", "123456789").unwrap();
        assert!(!format!("{tuple:?}").contains("123456789"));
    }
}

#[cfg(test)]
mod resolution_tests {
    use super::*;
    fn id(value: &str) -> IdentityId {
        IdentityId::parse_selector(value.to_owned()).unwrap()
    }
    fn identity() -> IdentityRecord {
        IdentityRecord::from_storage(
            id("internal-not-provider"),
            "7".parse().unwrap(),
            IdentityEpoch::parse_selector("9").unwrap(),
            IdentityState::Established,
        )
    }
    fn binding() -> ProviderBindingRecord {
        ProviderBindingRecord::from_storage(
            "binding".to_owned().try_into().unwrap(),
            "3".parse().unwrap(),
            id("internal-not-provider"),
            ProviderTuple::telegram("audience", "12345").unwrap(),
            DateTime::parse_from_rfc3339("2026-12-03T10:00:00Z")
                .unwrap()
                .with_timezone(&Utc),
            ProviderBindingState::Verified,
        )
    }
    #[test]
    fn exact_reuse_preserves_all_loaded_values() {
        let identity = identity();
        let binding = binding();
        assert_eq!(
            inspect_binding(
                binding.tuple(),
                identity.id(),
                identity.epoch(),
                Some(&identity),
                Some(&binding)
            ),
            Ok(ResolutionDecision::ReuseExact)
        );
        assert_eq!(identity.version().to_string(), "7e0");
        assert_eq!(identity.epoch().value().to_string(), "9e0");
        assert_eq!(binding.id().as_str(), "binding");
        assert_eq!(binding.version().to_string(), "3e0");
        assert_eq!(binding.verified_at().timestamp(), 1796292000);
        assert_ne!(identity.id().as_str(), binding.tuple().provider_subject());
    }
    #[test]
    fn exact_reuse_rejects_repoint_cross_audience_and_stale_epoch() {
        let identity = identity();
        let binding = binding();
        let one = IdentityEpoch::parse_selector("1").unwrap();
        assert_eq!(
            inspect_binding(
                binding.tuple(),
                identity.id(),
                &one,
                Some(&identity),
                Some(&binding)
            ),
            Err(IdentityError::EpochChanged)
        );
        assert_eq!(
            inspect_binding(
                binding.tuple(),
                &id("other"),
                identity.epoch(),
                Some(&identity),
                Some(&binding)
            ),
            Err(IdentityError::IdentityConflict)
        );
        for tuple in [
            ProviderTuple::telegram("other-audience", "12345").unwrap(),
            ProviderTuple::telegram("audience", "12346").unwrap(),
        ] {
            assert_eq!(
                inspect_binding(
                    &tuple,
                    identity.id(),
                    identity.epoch(),
                    Some(&identity),
                    Some(&binding)
                ),
                Err(IdentityError::IdentityConflict)
            );
        }
    }
    #[test]
    fn revoked_or_orphan_record_is_never_absence() {
        let identity = identity();
        let mut binding = binding();
        binding.state = ProviderBindingState::Revoked;
        assert_eq!(
            inspect_binding(
                binding.tuple(),
                identity.id(),
                identity.epoch(),
                Some(&identity),
                Some(&binding)
            ),
            Err(IdentityError::ProviderRevoked)
        );
        assert_eq!(
            inspect_binding(
                binding.tuple(),
                identity.id(),
                identity.epoch(),
                None,
                Some(&binding)
            ),
            Err(IdentityError::IdentityConflict)
        );
        assert_eq!(
            inspect_binding(
                binding.tuple(),
                identity.id(),
                identity.epoch(),
                Some(&identity),
                None
            ),
            Err(IdentityError::IdentityConflict)
        );
    }
    #[test]
    fn deleting_identity_denies_and_create_requires_epoch_one() {
        let mut identity = identity();
        let binding = binding();
        for state in [IdentityState::DeletionPending, IdentityState::Deleted] {
            identity.state = state;
            assert_eq!(
                inspect_binding(
                    binding.tuple(),
                    identity.id(),
                    identity.epoch(),
                    Some(&identity),
                    Some(&binding)
                ),
                Err(IdentityError::IdentityNotEstablished)
            );
        }
        let one = IdentityEpoch::parse_selector("1").unwrap();
        assert_eq!(
            inspect_binding(binding.tuple(), identity.id(), &one, None, None),
            Ok(ResolutionDecision::CreateReserved)
        );
        assert_eq!(
            inspect_binding(binding.tuple(), identity.id(), identity.epoch(), None, None),
            Err(IdentityError::EpochChanged)
        );
        assert!(IdentityState::from_storage("ACTIVE").is_err());
    }
}

#[cfg(all(
    test,
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
mod actual_evidence_tests {
    use super::*;
    use crate::identity::audience::isolated::{
        FixtureAuthority, FixtureChange, FixtureProbe, FixtureProfile,
    };
    fn authority(profile: FixtureProfile) -> FixtureAuthority {
        FixtureAuthority::new(profile).unwrap()
    }
    fn id() -> IdentityId {
        IdentityId::generate().unwrap()
    }
    fn epoch(value: &str) -> IdentityEpoch {
        IdentityEpoch::parse_selector(value).unwrap()
    }
    fn tuple(proof: &ServerVerifiedSubject) -> ProviderTuple {
        ProviderTuple::telegram(proof.audience().as_str(), proof.provider_subject()).unwrap()
    }
    fn assess(
        proof: &ServerVerifiedSubject,
        id: &IdentityId,
        epoch: &IdentityEpoch,
        identity: Option<&IdentityRecord>,
        binding: Option<&ProviderBindingRecord>,
    ) -> Result<ResolutionDecision, IdentityError> {
        assess_resolution(
            proof,
            proof.audience(),
            &tuple(proof),
            proof.context_id(),
            proof.verified_at(),
            id,
            epoch,
            identity,
            binding,
        )
        .map(|(_, d)| d)
    }
    #[test]
    fn actual_signed_application_proof_allows_reserved_resolution() {
        let owner = authority(FixtureProfile::ApplicationTenantA);
        let proof = owner.verify_case(FixtureProbe::Valid).unwrap();
        check_application_source(&proof).unwrap();
        let id = id();
        assert_eq!(
            assess(&proof, &id, &epoch("1"), None, None),
            Ok(ResolutionDecision::CreateReserved)
        );
        assert_ne!(id.as_str(), proof.provider_subject());
    }
    #[test]
    fn actual_signed_proof_exact_reuse_preserves_current_identity() {
        let owner = authority(FixtureProfile::ApplicationTenantA);
        let proof = owner.verify_case(FixtureProbe::Valid).unwrap();
        let id = id();
        let row = IdentityRecord::from_storage(
            id.clone(),
            "8".parse().unwrap(),
            epoch("5"),
            IdentityState::Established,
        );
        let binding = ProviderBindingRecord::from_storage(
            "existing-binding".to_owned().try_into().unwrap(),
            "7".parse().unwrap(),
            id.clone(),
            tuple(&proof),
            proof.verified_at() - chrono::Duration::days(1),
            ProviderBindingState::Verified,
        );
        assert_eq!(
            assess(&proof, &id, &epoch("5"), Some(&row), Some(&binding)),
            Ok(ResolutionDecision::ReuseExact)
        );
        assert_eq!(binding.version().to_string(), "7e0");
        assert_eq!(row.version().to_string(), "8e0");
        assert!(binding.verified_at() < proof.verified_at());
        assert_eq!(
            assess(&proof, &id, &epoch("4"), Some(&row), Some(&binding)),
            Err(IdentityError::EpochChanged)
        );
        assert_eq!(
            assess(
                &proof,
                &IdentityId::generate().unwrap(),
                &epoch("5"),
                Some(&row),
                Some(&binding)
            ),
            Err(IdentityError::IdentityConflict)
        );
    }
    #[test]
    fn actual_source_context_and_audience_cannot_be_substituted() {
        let a = authority(FixtureProfile::ApplicationTenantA);
        let proof = a.verify_case(FixtureProbe::Valid).unwrap();
        let b = authority(FixtureProfile::ApplicationTenantA);
        let foreign = b.verify_case(FixtureProbe::Valid).unwrap();
        let id = id();
        let epoch = epoch("1");
        assert_eq!(
            assess_resolution(
                &proof,
                proof.audience(),
                &tuple(&proof),
                foreign.context_id(),
                proof.verified_at(),
                &id,
                &epoch,
                None,
                None
            ),
            Err(IdentityError::InvalidVerifiedSource)
        );
        let bootstrap = authority(FixtureProfile::IndependentBootstrapA);
        let other = bootstrap.verify_case(FixtureProbe::Valid).unwrap();
        assert_eq!(
            assess_resolution(
                &proof,
                other.audience(),
                &tuple(&proof),
                proof.context_id(),
                proof.verified_at(),
                &id,
                &epoch,
                None,
                None
            ),
            Err(IdentityError::AudienceMismatch)
        );
    }
    #[test]
    fn actual_current_source_changes_invalidate_resolution() {
        for change in [
            FixtureChange::Revoke,
            FixtureChange::MakeNotReady,
            FixtureChange::AdvanceAuthGeneration,
            FixtureChange::ChangeIssuerRevision,
            FixtureChange::ExpireIssuer,
            FixtureChange::RemoveIssuerScope,
            FixtureChange::ChangePolicy,
            FixtureChange::AdvanceBindingEpoch,
        ] {
            let owner = authority(FixtureProfile::ApplicationTenantA);
            let proof = owner.verify_case(FixtureProbe::Valid).unwrap();
            owner.transition(change).unwrap();
            assert_eq!(
                assess_resolution(
                    &proof,
                    proof.audience(),
                    &tuple(&proof),
                    proof.context_id(),
                    DateTime::<Utc>::from(std::time::SystemTime::now()),
                    &id(),
                    &epoch("1"),
                    None,
                    None
                )
                .map(|(_, d)| d),
                Err(IdentityError::InvalidVerifiedSource),
                "{change:?}"
            );
        }
    }
    #[test]
    fn actual_proof_expiry_is_closed_at_equality() {
        let owner = authority(FixtureProfile::ApplicationTenantA);
        let proof = owner.verify_case(FixtureProbe::Valid).unwrap();
        assert_eq!(
            assess_resolution(
                &proof,
                proof.audience(),
                &tuple(&proof),
                proof.context_id(),
                proof.expires_at(),
                &id(),
                &epoch("1"),
                None,
                None
            ),
            Err(IdentityError::InvalidVerifiedSource)
        );
    }
    #[test]
    fn early_bootstrap_is_not_application_and_final_binds_uid_epoch() {
        let owner = authority(FixtureProfile::IndependentBootstrapA);
        let proof = owner.verify_case(FixtureProbe::Valid).unwrap();
        assert_eq!(
            check_application_source(&proof),
            Err(IdentityError::InvalidVerifiedSource)
        );
        let reservation = owner.reserve_bootstrap(proof).unwrap();
        let bound = owner.bind_bootstrap(reservation).unwrap();
        let exact = IdentityId::parse_selector(bound.reserved_identity_id().to_owned()).unwrap();
        check_bootstrap_source(&bound, &exact, &epoch("1"), bound.subject().verified_at()).unwrap();
        assert_eq!(
            check_bootstrap_source(&bound, &id(), &epoch("1"), bound.subject().verified_at()),
            Err(IdentityError::IdentityConflict)
        );
        assert_eq!(
            check_bootstrap_source(&bound, &exact, &epoch("2"), bound.subject().verified_at()),
            Err(IdentityError::EpochChanged)
        );
        assert_eq!(
            assess(bound.subject(), &exact, &epoch("1"), None, None),
            Ok(ResolutionDecision::CreateReserved)
        );
    }
    #[test]
    fn real_fixture_verifier_rejects_forged_and_op_sources_before_plan() {
        let owner = authority(FixtureProfile::ApplicationTenantA);
        for probe in [
            FixtureProbe::TamperedSignature,
            FixtureProbe::WrongAudience,
            FixtureProbe::WrongIssuer,
            FixtureProbe::WrongNonce,
            FixtureProbe::WrongContext,
            FixtureProbe::WrongPurpose,
            FixtureProbe::OidcSubInsteadOfProfileId,
            FixtureProbe::OpRealm,
            FixtureProbe::MissingProducer,
        ] {
            assert!(owner.verify_case(probe).is_err());
        }
    }
}

#[cfg(all(
    test,
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
mod native_foreign_uow {
    use super::*;
    use crate::{
        identity::{
            audience::isolated::{FixtureAuthority, FixtureProbe, FixtureProfile},
            store::IdentityUnitOfWork,
        },
        postgres::{ConnectionParameters, PostgresConnection, PrimaryTarget, TlsPolicy},
        secret_resolver::{SecretRef, SecretResolver},
    };
    use tokio::time::Instant;

    async fn connect_native() -> PostgresConnection {
        let mut resolver = SecretResolver::open(
            std::path::Path::new("/run/dev10-secrets"),
            "1".parse().unwrap(),
        )
        .unwrap();
        let secret = resolver
            .resolve(
                &SecretRef::parse("file:///database?version=1").unwrap(),
                &"1".parse().unwrap(),
            )
            .unwrap();
        let target = PrimaryTarget::new("dev10-s4-db", 5432, "postgres").unwrap();
        let tls = TlsPolicy::verify_full(&std::fs::read("/ca.crt").unwrap()).unwrap();
        PostgresConnection::connect(
            ConnectionParameters::from_resolved(&secret, &target, &tls).unwrap(),
        )
        .await
        .unwrap()
    }

    #[tokio::test(flavor = "current_thread")]
    #[ignore = "requires DEV10 isolated real TLS PostgreSQL and mounted SecretResolver driver"]
    async fn resolved_subject_rejects_foreign_real_uow_and_rolls_back() {
        let authority = FixtureAuthority::new(FixtureProfile::ApplicationTenantA).unwrap();
        let proof = authority.verify_case(FixtureProbe::Valid).unwrap();
        let mut first = IdentityUnitOfWork::begin_isolated(
            connect_native().await,
            Instant::now() + std::time::Duration::from_secs(20),
        )
        .await
        .unwrap();
        let second = IdentityUnitOfWork::begin_isolated(
            connect_native().await,
            Instant::now() + std::time::Duration::from_secs(20),
        )
        .await
        .unwrap();
        let (resolved, _) = first.resolve_application(&proof).await.unwrap();
        let own_matches = resolved.matches_uow(&first.binding());
        let foreign_matches = resolved.matches_uow(&second.binding());
        let ResolvedSubject {
            plan,
            identity,
            provider,
        } = resolved;
        let refused = matches!(
            ResolvedSubject::from_applied_plan(plan, &second.binding(), identity, provider),
            Err(IdentityError::InvalidVerifiedSource)
        );
        // Both actual rollback terminals run before reporting any assertion.
        let second_rollback = second.rollback().await;
        let first_rollback = first.rollback().await;
        second_rollback.unwrap();
        first_rollback.unwrap();
        assert!(
            own_matches,
            "actual resolver reference must belong to its writer UOW"
        );
        assert!(!foreign_matches, "different real UOW must not match");
        assert!(
            refused,
            "foreign real writer UOW must be rejected before creating a reference"
        );
        println!("FOREIGN_UOW_DENIED_BOTH_ROLLED_BACK");
    }
}

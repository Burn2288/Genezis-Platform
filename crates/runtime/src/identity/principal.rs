//! Purpose-bound operational identity. Metadata is never authentication authority.
use chrono::{DateTime, Utc};
use genezis_contracts::{OpaqueId, PositiveInteger};
use std::fmt;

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

macro_rules! redacted { ($($ty:ty),+ $(,)?) => { $(impl fmt::Debug for $ty { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(concat!(stringify!($ty),"([redacted])")) } })+ }; }
redacted!(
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

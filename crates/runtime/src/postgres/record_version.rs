//! Exact logical versions, with an explicit positive PostgreSQL bigint projection.
//! Neither a version nor its physical projection conveys mutation authority.
use genezis_contracts::PositiveInteger;
use std::fmt;

#[derive(Clone, Eq, PartialEq, Ord, PartialOrd)]
pub struct RecordVersion {
    value: PositiveInteger,
}
impl fmt::Debug for RecordVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RecordVersion([REDACTED])")
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VersionError {
    PhysicalRepresentationUnavailable,
    InvalidStoredVersion,
}
impl RecordVersion {
    pub fn one() -> Self {
        Self::from_positive("1".parse().expect("positive constant"))
    }
    pub fn from_positive(value: PositiveInteger) -> Self {
        Self { value }
    }
    pub fn positive(&self) -> &PositiveInteger {
        &self.value
    }
    pub fn postgres_compatibility(&self) -> Result<(), VersionError> {
        self.to_postgres().map(|_| ())
    }
    pub(crate) fn to_postgres(&self) -> Result<PgRecordVersion, VersionError> {
        use VersionError::PhysicalRepresentationUnavailable;
        let maximum: PositiveInteger = "9223372036854775807".parse().expect("positive constant");
        if self.value > maximum {
            return Err(PhysicalRepresentationUnavailable);
        }
        // Bound comparison precedes expansion/parsing: a huge virtual exponent
        // is never materialized. Any representable coefficient has <=19 digits
        // and exponent <=18, independent of input numeric notation.
        let compact = self.value.to_string();
        let (digits, exponent) = compact
            .split_once('e')
            .ok_or(PhysicalRepresentationUnavailable)?;
        let coefficient = digits
            .parse::<i64>()
            .map_err(|_| PhysicalRepresentationUnavailable)?;
        let exponent = exponent
            .parse::<u32>()
            .map_err(|_| PhysicalRepresentationUnavailable)?;
        let factor = 10i64
            .checked_pow(exponent)
            .ok_or(PhysicalRepresentationUnavailable)?;
        let value = coefficient
            .checked_mul(factor)
            .ok_or(PhysicalRepresentationUnavailable)?;
        PgRecordVersion::from_stored(value)
    }
}
#[derive(Eq, PartialEq)]
pub(crate) struct PgRecordVersion {
    value: i64,
}
impl fmt::Debug for PgRecordVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PgRecordVersion([REDACTED])")
    }
}
impl PgRecordVersion {
    pub(crate) fn from_stored(value: i64) -> Result<Self, VersionError> {
        if value <= 0 {
            Err(VersionError::InvalidStoredVersion)
        } else {
            Ok(Self { value })
        }
    }
    pub(crate) fn bind_value(&self) -> i64 {
        self.value
    }
    pub(crate) fn logical(&self) -> RecordVersion {
        RecordVersion::from_positive(
            self.value
                .to_string()
                .parse()
                .expect("checked positive bigint"),
        )
    }
    pub(crate) fn successor(&self) -> Result<Self, VersionError> {
        self.value
            .checked_add(1)
            .map(|value| Self { value })
            .ok_or(VersionError::PhysicalRepresentationUnavailable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn v(s: &str) -> RecordVersion {
        RecordVersion::from_positive(s.parse().unwrap())
    }
    #[test]
    fn logical_versions_have_no_bigint_or_json_safe_integer_cap() {
        let huge = v("1e1000000000000000000000000000000000000000000000000000");
        assert!(huge > v("9223372036854775808"));
        assert!(v("9223372036854775808") > v("9223372036854775807"));
        assert_eq!(
            huge.postgres_compatibility(),
            Err(VersionError::PhysicalRepresentationUnavailable)
        );
        assert_eq!(
            v("9223372036854775808").postgres_compatibility(),
            Err(VersionError::PhysicalRepresentationUnavailable)
        );
        assert!(v("9007199254740992").postgres_compatibility().is_ok());
    }
    #[test]
    fn exact_equivalent_numeric_tokens_project_identically() {
        for (a, b) in [
            ("1", "10e-1"),
            ("1000", "1e3"),
            ("9007199254740992", "9007199254740992.0"),
            ("9223372036854775807", "92233720368547758070e-1"),
        ] {
            assert_eq!(v(a), v(b));
            assert_eq!(v(a).to_postgres().unwrap(), v(b).to_postgres().unwrap());
            assert_eq!(v(a).to_postgres().unwrap().logical(), v(a));
        }
    }
    #[test]
    fn physical_successor_exhaustion_never_wraps_or_resets() {
        assert_eq!(
            PgRecordVersion::from_stored(i64::MAX - 1)
                .unwrap()
                .successor()
                .unwrap()
                .bind_value(),
            i64::MAX
        );
        assert_eq!(
            PgRecordVersion::from_stored(i64::MAX).unwrap().successor(),
            Err(VersionError::PhysicalRepresentationUnavailable)
        );
        for invalid in [0, -1, i64::MIN] {
            assert_eq!(
                PgRecordVersion::from_stored(invalid),
                Err(VersionError::InvalidStoredVersion)
            );
        }
        assert_eq!(RecordVersion::one().to_postgres().unwrap().bind_value(), 1);
    }
    #[test]
    fn version_debug_never_discloses_numeric_content() {
        assert_eq!(
            format!("{:?}", v("12345678901234567890")),
            "RecordVersion([REDACTED])"
        );
        assert_eq!(
            format!("{:?}", PgRecordVersion::from_stored(123456789).unwrap()),
            "PgRecordVersion([REDACTED])"
        );
    }
}

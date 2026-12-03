//! Closed release-manifest parsing and canonical migration-plan bytes.
//! No filesystem, artifact execution or authorization is performed here.

mod json;

use std::{cmp::Ordering, collections::BTreeMap, error::Error, fmt};

use chrono::{DateTime, Timelike};
use num_bigint::BigUint;
use serde::Serialize;
use serde_json::Value;

use crate::{OpaqueId, PositiveInteger};
use json::Node;

const ROOT_FIELDS: &[&str] = &[
    "release_id",
    "source_commit",
    "source_tree",
    "backend_lock_sha256",
    "frontend_lock_sha256",
    "assets_sha256",
    "schema_min",
    "schema_max",
    "migration_target",
    "target",
    "toolchain_revision",
    "built_at",
    "files",
    "vendor_lock_sha256",
    "phase0_checksum",
    "op_auth_schema_version",
    "recovery_schema_version",
];
const FILE_FIELDS: &[&str] = &["path", "sha256", "bytes"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManifestError {
    InvalidJson,
    DuplicateKey,
    Schema,
    Canonicalization,
    InexactNumber,
}
impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidJson => "invalid manifest JSON",
            Self::DuplicateKey => "duplicate manifest key",
            Self::Schema => "manifest schema constraint failed",
            Self::Canonicalization => "manifest cannot be canonicalized",
            Self::InexactNumber => "canonicalization changes an exact manifest integer",
        })
    }
}
impl Error for ManifestError {}

/// An exact nonnegative schema integer, independently of machine width.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManifestInteger {
    positive: Option<PositiveInteger>,
    bounded: Option<u64>,
}
impl ManifestInteger {
    pub fn as_u64(&self) -> Option<u64> {
        self.bounded
    }
    pub fn equals_u64(&self, other: u64) -> bool {
        self.bounded == Some(other)
    }
    pub fn compare_u64(&self, value: u64) -> Ordering {
        let other = Self {
            positive: (value > 0).then(|| value.to_string().parse().expect("positive u64")),
            bounded: Some(value),
        };
        self.cmp(&other)
    }
    fn cmp(&self, other: &Self) -> Ordering {
        match (&self.positive, &other.positive) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Less,
            (Some(_), None) => Ordering::Greater,
            (Some(a), Some(b)) => {
                // PositiveInteger Display is exact digits+nonnegative power.
                let a = a.to_string();
                let b = b.to_string();
                let (ad, ae) = a.split_once('e').expect("canonical integer");
                let (bd, be) = b.split_once('e').expect("canonical integer");
                let ae = BigUint::parse_bytes(ae.as_bytes(), 10).expect("canonical exponent");
                let be = BigUint::parse_bytes(be.as_bytes(), 10).expect("canonical exponent");
                let len_cmp = (ae + BigUint::from(ad.len())).cmp(&(be + BigUint::from(bd.len())));
                if len_cmp != Ordering::Equal {
                    return len_cmp;
                }
                for i in 0..ad.len().max(bd.len()) {
                    let a = ad.as_bytes().get(i).copied().unwrap_or(b'0');
                    let b = bd.as_bytes().get(i).copied().unwrap_or(b'0');
                    if a != b {
                        return a.cmp(&b);
                    }
                }
                Ordering::Equal
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct ManifestFile {
    pub path: String,
    pub sha256: String,
    pub bytes: ManifestInteger,
}

pub struct ReleaseManifest {
    schema_min: ManifestInteger,
    schema_max: ManifestInteger,
    pub release_id: OpaqueId,
    pub source_commit: String,
    pub source_tree: String,
    pub assets_sha256: String,
    pub vendor_lock_sha256: String,
    pub phase0_checksum: String,
    pub migration_target: ManifestInteger,
    pub files: Vec<ManifestFile>,
    canonical: Vec<u8>,
}

impl ReleaseManifest {
    pub fn schema_min(&self) -> &ManifestInteger {
        &self.schema_min
    }
    pub fn schema_max(&self) -> &ManifestInteger {
        &self.schema_max
    }

    pub fn parse(input: &[u8]) -> Result<Self, ManifestError> {
        let root = json::parse(input)?;
        let fields = object(&root)?;
        closed(fields, ROOT_FIELDS)?;
        let release_id = OpaqueId::try_from(string(field(fields, "release_id")?)?.to_owned())
            .map_err(|_| ManifestError::Schema)?;
        for key in ["source_commit", "source_tree"] {
            hex(string(field(fields, key)?)?, 40)?;
        }
        for key in [
            "backend_lock_sha256",
            "frontend_lock_sha256",
            "assets_sha256",
            "vendor_lock_sha256",
            "phase0_checksum",
        ] {
            hex(string(field(fields, key)?)?, 64)?;
        }
        if string(field(fields, "target")?)? != "x86_64-unknown-linux-gnu"
            || string(field(fields, "toolchain_revision")?)? != "BUILD-STACK-1"
        {
            return Err(ManifestError::Schema);
        }
        if !datetime(string(field(fields, "built_at")?)?) {
            return Err(ManifestError::Schema);
        }
        let min = integer(field(fields, "schema_min")?, false)?;
        let max = integer(field(fields, "schema_max")?, false)?;
        let migration_target = integer(field(fields, "migration_target")?, false)?;
        if min.cmp(&max) == Ordering::Greater
            || migration_target.cmp(&min) == Ordering::Less
            || migration_target.cmp(&max) == Ordering::Greater
        {
            return Err(ManifestError::Schema);
        }
        for key in ["op_auth_schema_version", "recovery_schema_version"] {
            if !integer(field(fields, key)?, false)?.equals_u64(1) {
                return Err(ManifestError::Schema);
            }
        }
        let Node::Array(entries) = field(fields, "files")? else {
            return Err(ManifestError::Schema);
        };
        if entries.len() < 4 {
            return Err(ManifestError::Schema);
        }
        let mut files = Vec::with_capacity(entries.len());
        for entry in entries {
            let item = object(entry)?;
            closed(item, FILE_FIELDS)?;
            let path = string(field(item, "path")?)?;
            if !schema_path(path) {
                return Err(ManifestError::Schema);
            }
            let sha256 = string(field(item, "sha256")?)?;
            hex(sha256, 64)?;
            files.push(ManifestFile {
                path: path.to_owned(),
                sha256: sha256.to_owned(),
                bytes: integer(field(item, "bytes")?, true)?,
            });
        }
        let canonical = serde_json_canonicalizer::to_vec(&value(&root)?)
            .map_err(|_| ManifestError::Canonicalization)?;
        Ok(Self {
            schema_min: min,
            schema_max: max,
            release_id,
            source_commit: string(field(fields, "source_commit")?)?.to_owned(),
            source_tree: string(field(fields, "source_tree")?)?.to_owned(),
            assets_sha256: string(field(fields, "assets_sha256")?)?.to_owned(),
            vendor_lock_sha256: string(field(fields, "vendor_lock_sha256")?)?.to_owned(),
            phase0_checksum: string(field(fields, "phase0_checksum")?)?.to_owned(),
            migration_target,
            files,
            canonical,
        })
    }
    pub fn canonical_bytes(&self) -> &[u8] {
        &self.canonical
    }
}

fn object(node: &Node) -> Result<&BTreeMap<String, Node>, ManifestError> {
    if let Node::Object(v) = node {
        Ok(v)
    } else {
        Err(ManifestError::Schema)
    }
}
fn string(node: &Node) -> Result<&str, ManifestError> {
    if let Node::String(v) = node {
        Ok(v)
    } else {
        Err(ManifestError::Schema)
    }
}
fn field<'a>(obj: &'a BTreeMap<String, Node>, key: &str) -> Result<&'a Node, ManifestError> {
    obj.get(key).ok_or(ManifestError::Schema)
}
fn closed(obj: &BTreeMap<String, Node>, keys: &[&str]) -> Result<(), ManifestError> {
    if obj.len() != keys.len() || keys.iter().any(|k| !obj.contains_key(*k)) {
        Err(ManifestError::Schema)
    } else {
        Ok(())
    }
}
fn hex(s: &str, length: usize) -> Result<(), ManifestError> {
    if s.len() == length
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        Ok(())
    } else {
        Err(ManifestError::Schema)
    }
}
fn schema_path(s: &str) -> bool {
    if s == "sbom.json" {
        return true;
    }
    ["bin/", "web/", "migrations/", "LICENSES/"]
        .iter()
        .any(|p| {
            s.strip_prefix(p)
                .is_some_and(|v| !v.is_empty() && !v.contains('\\'))
        })
}
fn exact(token: &str) -> Result<Option<PositiveInteger>, ManifestError> {
    if let Ok(p) = token.parse() {
        return Ok(Some(p));
    }
    let coefficient = token
        .split(['e', 'E'])
        .next()
        .unwrap_or("")
        .trim_start_matches('-');
    if !coefficient.is_empty() && coefficient.bytes().all(|b| matches!(b, b'0' | b'.')) {
        Ok(None)
    } else {
        Err(ManifestError::Schema)
    }
}
fn numeric(token: &str) -> Result<(Option<PositiveInteger>, Value, Vec<u8>), ManifestError> {
    let original = exact(token)?;
    // Binary64 is the RFC8785 boundary, not schema integer validation.
    // Require exact original == canonical decimal value before accepting it.
    let f = token
        .parse::<f64>()
        .map_err(|_| ManifestError::Canonicalization)?;
    if !f.is_finite() {
        return Err(ManifestError::Canonicalization);
    }
    // JCS spelling alone is insufficient: it can spell a binary64 integer as
    // a different nearby decimal integer. Check both independent equalities.
    if f.fract() != 0.0 || exact(&format!("{f:.0}"))? != original {
        return Err(ManifestError::InexactNumber);
    }
    let n = serde_json::Number::from_f64(f).ok_or(ManifestError::Canonicalization)?;
    let value = Value::Number(n);
    let bytes =
        serde_json_canonicalizer::to_vec(&value).map_err(|_| ManifestError::Canonicalization)?;
    let canonical = std::str::from_utf8(&bytes).map_err(|_| ManifestError::Canonicalization)?;
    if exact(canonical)? != original {
        return Err(ManifestError::InexactNumber);
    }
    Ok((original, value, bytes))
}
fn integer(node: &Node, allow_zero: bool) -> Result<ManifestInteger, ManifestError> {
    let Node::Number(raw) = node else {
        return Err(ManifestError::Schema);
    };
    let original = exact(raw)?;
    if !allow_zero && original.is_none() {
        return Err(ManifestError::Schema);
    }
    let (_, _, canonical) = numeric(raw)?;
    let bounded = std::str::from_utf8(&canonical)
        .ok()
        .and_then(|s| s.parse().ok());
    Ok(ManifestInteger {
        positive: original,
        bounded,
    })
}
fn value(node: &Node) -> Result<Value, ManifestError> {
    match node {
        Node::Number(raw) => Ok(numeric(raw)?.1),
        Node::String(v) => Ok(Value::String(v.clone())),
        Node::Array(v) => v
            .iter()
            .map(value)
            .collect::<Result<_, _>>()
            .map(Value::Array),
        Node::Object(v) => v
            .iter()
            .map(|(k, v)| Ok((k.clone(), value(v)?)))
            .collect::<Result<_, _>>()
            .map(Value::Object),
        Node::Other => Err(ManifestError::Schema),
    }
}

pub(crate) fn datetime(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() < 20
        || b.get(4) != Some(&b'-')
        || b.get(7) != Some(&b'-')
        || !matches!(b.get(10), Some(b'T' | b't'))
        || b.get(13) != Some(&b':')
        || b.get(16) != Some(&b':')
    {
        return false;
    }
    if b[..19]
        .iter()
        .enumerate()
        .any(|(i, c)| !matches!(i, 4 | 7 | 10 | 13 | 16) && !c.is_ascii_digit())
    {
        return false;
    }
    let tz = if matches!(b.last(), Some(b'Z' | b'z')) {
        b.len() - 1
    } else {
        if b.len() < 25 {
            return false;
        }
        let i = b.len() - 6;
        if !matches!(b[i], b'+' | b'-')
            || b[i + 3] != b':'
            || ![b[i + 1], b[i + 2], b[i + 4], b[i + 5]]
                .iter()
                .all(u8::is_ascii_digit)
        {
            return false;
        }
        i
    };
    if tz != 19
        && (b.get(19) != Some(&b'.') || tz <= 20 || !b[20..tz].iter().all(u8::is_ascii_digit))
    {
        return false;
    }
    let Ok(date) = DateTime::parse_from_rfc3339(s) else {
        return false;
    };
    if date.nanosecond() >= 1_000_000_000 && !LEAP_TRANSITIONS.contains(&(date.timestamp() + 1)) {
        return false;
    }
    true
}
// NIST/IERS finite inserted-positive-leap history through2016-12-31. No I/O.
const LEAP_TRANSITIONS: &[i64] = &[
    78796800, 94694400, 126230400, 157766400, 189302400, 220924800, 252460800, 283996800,
    315532800, 362793600, 394329600, 425865600, 489024000, 567993600, 631152000, 662688000,
    709948800, 741484800, 773020800, 820454400, 867715200, 915148800, 1136073600, 1230768000,
    1341100800, 1435708800, 1483228800,
];

#[derive(Clone, Debug, Serialize)]
pub struct MigrationStep {
    pub sequence: u64,
    pub path: String,
    pub sha256: String,
    pub transactional: bool,
}
#[derive(Clone, Debug, Serialize)]
pub struct MigrationPlan {
    pub version: u64,
    pub from_schema: u64,
    pub migration_target: u64,
    pub migrations: Vec<MigrationStep>,
}
pub fn canonical_plan(plan: &MigrationPlan) -> Result<Vec<u8>, ManifestError> {
    const MAX: u64 = 9_007_199_254_740_991;
    if plan.version != 1
        || plan.from_schema > plan.migration_target
        || plan.migration_target == 0
        || plan.migration_target > MAX
    {
        return Err(ManifestError::Schema);
    }
    let mut sequence = plan.from_schema;
    for step in &plan.migrations {
        sequence = sequence.checked_add(1).ok_or(ManifestError::Schema)?;
        if step.sequence != sequence
            || !step.transactional
            || !step.path.starts_with("migrations/")
            || !schema_path(&step.path)
        {
            return Err(ManifestError::Schema);
        }
        hex(&step.sha256, 64)?;
    }
    if sequence != plan.migration_target {
        return Err(ManifestError::Schema);
    }
    serde_json_canonicalizer::to_vec(plan).map_err(|_| ManifestError::Canonicalization)
}

#[cfg(test)]
mod metadata_tests {
    use super::*;
    #[test]
    fn retained_integer_comparison_does_not_narrow_unbounded_schema_values() {
        let zero = ManifestInteger {
            positive: None,
            bounded: Some(0),
        };
        assert_eq!(zero.compare_u64(0), Ordering::Equal);
        assert_eq!(zero.compare_u64(1), Ordering::Less);
        for (raw, compared, expected) in [
            ("1", 1, Ordering::Equal),
            ("1", 0, Ordering::Greater),
            ("18446744073709551615", u64::MAX, Ordering::Equal),
            ("18446744073709551616", u64::MAX, Ordering::Greater),
            ("1e1000", u64::MAX, Ordering::Greater),
            ("999", 1000, Ordering::Less),
        ] {
            let value = ManifestInteger {
                positive: Some(raw.parse().unwrap()),
                bounded: None,
            };
            assert_eq!(value.compare_u64(compared), expected);
        }
    }
}

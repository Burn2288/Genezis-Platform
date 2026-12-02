//! Integrity of an immutable, flattened in-memory release snapshot.
//!
//! This module performs no IO and grants no release authority. The caller must
//! retain the selected bytes unchanged through subsequent authorization/use.
use genezis_contracts::release_manifest::{
    ManifestInteger, MigrationPlan, MigrationStep, ReleaseManifest, canonical_plan,
};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
};

const MAX_SIGNED_INTEGER: u64 = 9_007_199_254_740_991;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    File,
    Symlink,
    Special,
}

#[derive(Clone, Copy)]
pub struct SnapshotEntry<'a> {
    pub path: &'a str,
    pub bytes: &'a [u8],
    pub kind: EntryKind,
    pub migration_transactional: Option<bool>,
}

/// Fixed diagnostics never include paths, release identifiers or payload bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntegrityError {
    InvalidPath,
    DuplicatePath,
    PrefixCollision,
    UnsupportedEntry,
    MissingManifest,
    InvalidManifest,
    MissingLayout,
    UnexpectedPayload,
    MissingPayload,
    SizeMismatch,
    DigestMismatch,
    VendorLockMismatch,
    Phase0Mismatch,
    AssetsMismatch,
    InvalidMigration,
    DuplicateMigration,
    NonTransactionalMigration,
    InvalidSchemaRange,
    MigrationGap,
    InvalidPlan,
    ExcludedPath,
}
impl fmt::Display for IntegrityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl Error for IntegrityError {}

/// A local integrity result, never a signature check or transferable authority.
/// No public constructor or serialization is provided.
pub(crate) struct VerifiedSql {
    sequence: u64,
    path: String,
    checksum: String,
    transactional: bool,
    sql: Vec<u8>,
}
impl VerifiedSql {
    pub(crate) fn sha256(&self) -> &str {
        self.checksum()
    }
    pub(crate) fn sql(&self) -> &[u8] {
        self.sql_bytes()
    }

    pub(crate) fn sequence(&self) -> u64 {
        self.sequence
    }
    pub(crate) fn path(&self) -> &str {
        &self.path
    }
    pub(crate) fn checksum(&self) -> &str {
        &self.checksum
    }
    pub(crate) fn transactional(&self) -> bool {
        self.transactional
    }
    pub(crate) fn sql_bytes(&self) -> &[u8] {
        &self.sql
    }
}

pub struct VerifiedIntegrity {
    schema_min: ManifestInteger,
    schema_max: ManifestInteger,
    plan: MigrationPlan,
    phase0_bytes: Vec<u8>,
    numbered_sql: Vec<VerifiedSql>,
    release_id: String,
    source_commit: String,
    source_tree: String,
    release_manifest_sha256: String,
    migration_plan_sha256: String,
    phase0_checksum: String,
    migration_target: u64,
}
impl VerifiedIntegrity {
    pub(crate) fn migrations(&self) -> &[VerifiedSql] {
        self.numbered_sql()
    }

    pub(crate) fn schema_min(&self) -> &ManifestInteger {
        &self.schema_min
    }
    pub(crate) fn schema_max(&self) -> &ManifestInteger {
        &self.schema_max
    }
    pub(crate) fn migration_plan(&self) -> &MigrationPlan {
        &self.plan
    }
    pub(crate) fn phase0_bytes(&self) -> &[u8] {
        &self.phase0_bytes
    }
    pub(crate) fn numbered_sql(&self) -> &[VerifiedSql] {
        &self.numbered_sql
    }

    pub fn release_id(&self) -> &str {
        &self.release_id
    }
    pub fn source_commit(&self) -> &str {
        &self.source_commit
    }
    pub fn source_tree(&self) -> &str {
        &self.source_tree
    }
    pub fn release_manifest_sha256(&self) -> &str {
        &self.release_manifest_sha256
    }
    pub fn migration_plan_sha256(&self) -> &str {
        &self.migration_plan_sha256
    }
    pub fn phase0_checksum(&self) -> &str {
        &self.phase0_checksum
    }
    pub fn migration_target(&self) -> u64 {
        self.migration_target
    }
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn valid_path(path: &str) -> bool {
    !path.is_empty()
        && !path.contains('\\')
        && !path.chars().any(char::is_control)
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

fn check_paths<'a>(paths: impl IntoIterator<Item = &'a str>) -> Result<(), IntegrityError> {
    let mut unique = BTreeSet::new();
    for path in paths {
        if !valid_path(path) {
            return Err(IntegrityError::InvalidPath);
        }
        if !unique.insert(path) {
            return Err(IntegrityError::DuplicatePath);
        }
    }
    for path in &unique {
        for (i, _) in path.match_indices('/') {
            if unique.contains(&path[..i]) {
                return Err(IntegrityError::PrefixCollision);
            }
        }
    }
    // Semantic layout exclusions apply equally to snapshot and manifest paths.
    // Match literal Linux components only, after existing structural diagnostics.
    if unique.iter().any(|path| {
        path.split('/')
            .any(|part| matches!(part, ".env" | "node_modules" | "fixtures" | "credentials"))
    }) {
        return Err(IntegrityError::ExcludedPath);
    }
    Ok(())
}

/// Order: validate snapshot names/kinds, parse exact selected release.json,
/// validate manifest names and layout/coverage, payload bytes, special digests,
/// then construct a contiguous, bounded, transactional migration plan.
pub fn verify_integrity(
    entries: &[SnapshotEntry<'_>],
    from_schema: u64,
) -> Result<VerifiedIntegrity, IntegrityError> {
    // Detect collisions before mapping: collecting directly would hide duplicates.
    check_paths(entries.iter().map(|e| e.path))?;
    if entries.iter().any(|e| e.kind != EntryKind::File) {
        return Err(IntegrityError::UnsupportedEntry);
    }
    let snapshot: BTreeMap<_, _> = entries.iter().map(|e| (e.path, e)).collect();
    let manifest_bytes = snapshot
        .get("release.json")
        .ok_or(IntegrityError::MissingManifest)?
        .bytes;
    let manifest =
        ReleaseManifest::parse(manifest_bytes).map_err(|_| IntegrityError::InvalidManifest)?;
    check_paths(manifest.files.iter().map(|f| f.path.as_str()))?;
    // Reserved detached metadata is not a recursive manifest payload.
    if manifest
        .files
        .iter()
        .any(|f| f.path == "release.json" || f.path == "vendor-lock.json")
    {
        return Err(IntegrityError::InvalidManifest);
    }
    let listed: BTreeSet<_> = manifest.files.iter().map(|f| f.path.as_str()).collect();
    for required in [
        "bin/genezis-core",
        "web/index.html",
        "web/vendor/telegram-web-app.js",
        "migrations/phase0.sql",
        "sbom.json",
    ] {
        if !listed.contains(required) {
            return Err(IntegrityError::MissingLayout);
        }
    }
    if !listed.iter().any(|p| p.starts_with("web/assets/"))
        || !listed.iter().any(|p| p.starts_with("LICENSES/"))
    {
        return Err(IntegrityError::MissingLayout);
    }
    for path in snapshot.keys() {
        if *path != "release.json" && *path != "vendor-lock.json" && !listed.contains(path) {
            return Err(IntegrityError::UnexpectedPayload);
        }
    }
    for file in &manifest.files {
        let entry = snapshot
            .get(file.path.as_str())
            .ok_or(IntegrityError::MissingPayload)?;
        let size = u64::try_from(entry.bytes.len()).map_err(|_| IntegrityError::SizeMismatch)?;
        if !file.bytes.equals_u64(size) {
            return Err(IntegrityError::SizeMismatch);
        }
        if digest(entry.bytes) != file.sha256 {
            return Err(IntegrityError::DigestMismatch);
        }
    }
    let vendor = snapshot
        .get("vendor-lock.json")
        .ok_or(IntegrityError::MissingLayout)?;
    if digest(vendor.bytes) != manifest.vendor_lock_sha256 {
        return Err(IntegrityError::VendorLockMismatch);
    }
    let phase0 = snapshot
        .get("migrations/phase0.sql")
        .ok_or(IntegrityError::MissingLayout)?;
    if digest(phase0.bytes) != manifest.phase0_checksum {
        return Err(IntegrityError::Phase0Mismatch);
    }
    // BTreeMap ordering is Rust UTF-8 string byte order. Strip only literal web/.
    let mut assets = Sha256::new();
    for (path, entry) in &snapshot {
        if path.starts_with("web/assets/") {
            assets.update(
                path.strip_prefix("web/")
                    .expect("literal prefix")
                    .as_bytes(),
            );
            assets.update([0]);
            assets.update(digest(entry.bytes).as_bytes());
            assets.update(b"\n");
        }
    }
    if format!("{assets:x}", assets = assets.finalize()) != manifest.assets_sha256 {
        return Err(IntegrityError::AssetsMismatch);
    }
    let target = manifest
        .migration_target
        .as_u64()
        .filter(|n| *n <= MAX_SIGNED_INTEGER && *n > 0)
        .ok_or(IntegrityError::InvalidSchemaRange)?;
    if from_schema > target || from_schema > MAX_SIGNED_INTEGER {
        return Err(IntegrityError::InvalidSchemaRange);
    }
    let mut numbered = BTreeMap::new();
    for (path, entry) in &snapshot {
        let Some(name) = path.strip_prefix("migrations/") else {
            continue;
        };
        if name == "phase0.sql" {
            continue;
        }
        let (digits, suffix) = name
            .split_once('_')
            .ok_or(IntegrityError::InvalidMigration)?;
        if digits.is_empty()
            || !digits.bytes().all(|b| b.is_ascii_digit())
            || suffix.contains('/')
            || !suffix.ends_with(".sql")
            || suffix.len() <= 4
        {
            return Err(IntegrityError::InvalidMigration);
        }
        let sequence = digits
            .parse::<u64>()
            .ok()
            .filter(|n| *n > 0 && *n <= target)
            .ok_or(IntegrityError::InvalidMigration)?;
        if entry.migration_transactional != Some(true) {
            return Err(IntegrityError::NonTransactionalMigration);
        }
        if numbered.insert(sequence, (*path, *entry)).is_some() {
            return Err(IntegrityError::DuplicateMigration);
        }
    }
    let mut numbered_sql = Vec::new();
    let mut next = from_schema;
    let mut steps = Vec::new();
    // Iterate actual entries, never an attacker-sized numeric range.
    for (sequence, (path, entry)) in numbered {
        numbered_sql.push(VerifiedSql {
            sequence,
            path: path.to_owned(),
            checksum: digest(entry.bytes),
            transactional: true,
            sql: entry.bytes.to_vec(),
        });
        if sequence <= from_schema {
            continue;
        }
        next = next
            .checked_add(1)
            .ok_or(IntegrityError::InvalidSchemaRange)?;
        if sequence != next {
            return Err(IntegrityError::MigrationGap);
        }
        steps.push(MigrationStep {
            sequence,
            path: path.to_owned(),
            sha256: digest(entry.bytes),
            transactional: true,
        });
    }
    if next != target {
        return Err(IntegrityError::MigrationGap);
    }
    let plan = MigrationPlan {
        version: 1,
        from_schema,
        migration_target: target,
        migrations: steps,
    };
    let canonical = canonical_plan(&plan).map_err(|_| IntegrityError::InvalidPlan)?;
    Ok(VerifiedIntegrity {
        schema_min: manifest.schema_min().clone(),
        schema_max: manifest.schema_max().clone(),
        plan,
        phase0_bytes: phase0.bytes.to_vec(),
        numbered_sql,
        release_id: manifest.release_id.as_str().to_owned(),
        source_commit: manifest.source_commit.clone(),
        source_tree: manifest.source_tree.clone(),
        release_manifest_sha256: digest(manifest.canonical_bytes()),
        migration_plan_sha256: digest(&canonical),
        phase0_checksum: manifest.phase0_checksum.clone(),
        migration_target: target,
    })
}

#[cfg(test)]
mod tests;

//! DEV-23 S1: Release artifact bundle creation, real SHA-256 + Ed25519 verification,
//! trusted installed-release verifier bridge, and schema/rollback compatibility checks.

use crate::{
    installed_release_verifier::{
        CONTEXT_PATH, InstalledVerifierError, verify_installed_release_identity,
    },
    release_authorization::{
        TrustedIssuerRegistry, TrustedTime, VerificationError as AuthVerificationError,
    },
    release_integrity::{EntryKind, IntegrityError, SnapshotEntry, verify_integrity},
    release_verification::{
        ExpectedSnapshot, VerificationError as ReleaseVerificationError, verify_release,
    },
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, SecondsFormat, TimeDelta, Utc};
use ed25519_dalek::{Signer, SigningKey};
use genezis_contracts::release_manifest::ReleaseManifest;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt, fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

const EXIT_UNAVAILABLE: i32 = 69;
const EXIT_SOFTWARE: i32 = 70;
const EXIT_CONFIG: i32 = 78;

const DEFAULT_ISSUER_ID: &str = "dev23-release-issuer";
const DEFAULT_KEY_ID: &str = "dev23-release-key-1";
const SBOM_FORMAT_V1: &str = "genezis-dev23-sbom-v1";

/// Safe, fixed-variant error taxonomy for release artifact operations.
/// Never echoes raw filesystem paths, signing seeds, or secrets.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArtifactOpsError {
    InvalidInput,
    IoUnavailable,
    MissingFile,
    InvalidManifest,
    InvalidTrustRegistry,
    DigestMismatch,
    SignatureInvalid,
    AuthorizationInvalid,
    IncompatibleSchema,
    RollbackNotAllowed,
    TrustedContextUnavailable,
    TrustedContextInvalid,
    InternalInvariant,
}

impl ArtifactOpsError {
    pub fn code(self) -> &'static str {
        match self {
            Self::InvalidInput => "ARTIFACT_INVALID_INPUT",
            Self::IoUnavailable => "ARTIFACT_IO_UNAVAILABLE",
            Self::MissingFile => "ARTIFACT_MISSING_FILE",
            Self::InvalidManifest => "ARTIFACT_INVALID_MANIFEST",
            Self::InvalidTrustRegistry => "ARTIFACT_INVALID_TRUST_REGISTRY",
            Self::DigestMismatch => "ARTIFACT_DIGEST_MISMATCH",
            Self::SignatureInvalid => "ARTIFACT_SIGNATURE_INVALID",
            Self::AuthorizationInvalid => "ARTIFACT_AUTHORIZATION_INVALID",
            Self::IncompatibleSchema => "ARTIFACT_INCOMPATIBLE_SCHEMA",
            Self::RollbackNotAllowed => "ARTIFACT_ROLLBACK_NOT_ALLOWED",
            Self::TrustedContextUnavailable => "TRUSTED_CONTEXT_UNAVAILABLE",
            Self::TrustedContextInvalid => "TRUSTED_CONTEXT_INVALID",
            Self::InternalInvariant => "ARTIFACT_INTERNAL_INVARIANT",
        }
    }

    pub fn exit_code(self) -> i32 {
        match self {
            Self::IoUnavailable | Self::TrustedContextUnavailable => EXIT_UNAVAILABLE,
            Self::InternalInvariant => EXIT_SOFTWARE,
            Self::InvalidInput
            | Self::MissingFile
            | Self::InvalidManifest
            | Self::InvalidTrustRegistry
            | Self::DigestMismatch
            | Self::SignatureInvalid
            | Self::AuthorizationInvalid
            | Self::IncompatibleSchema
            | Self::RollbackNotAllowed
            | Self::TrustedContextInvalid => EXIT_CONFIG,
        }
    }
}

impl fmt::Display for ArtifactOpsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl Error for ArtifactOpsError {}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CreatedReleaseBundle {
    pub release_dir: PathBuf,
    pub manifest_path: PathBuf,
    pub authorization_path: PathBuf,
    pub release_trust_path: PathBuf,
    pub verifying_key_hex: String,
    pub binary_sha256: String,
    pub static_index_sha256: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct VerifiedBundleSummary {
    pub release_id: String,
    pub deployment_id: String,
    pub channel: String,
    pub source_commit: String,
    pub source_tree: String,
    pub schema_min: u64,
    pub schema_max: u64,
    pub migration_target: u64,
    pub release_manifest_sha256: String,
    pub binary_sha256: String,
    pub static_index_sha256: String,
    pub verified_file_count: usize,
    pub verified_at_utc: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct VerifiedInstalledSummary {
    pub context_path: String,
    pub deployment_id: String,
    pub release_id: String,
    pub release_manifest_sha256: String,
    pub selected_manifest_path: PathBuf,
    pub verified: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CompatibilityReport {
    pub current_schema: u64,
    pub target_release_id: String,
    pub target_schema: u64,
    pub compat_min_schema: u64,
    pub compat_max_schema: u64,
    pub is_rollback: bool,
    pub compatible: bool,
    pub compatible_rollback_from: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SbomStaticFile {
    path: String,
    sha256: String,
    bytes: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BundleSbomMetadata {
    format: String,
    release_id: String,
    deployment_id: String,
    channel: String,
    schema_version: u64,
    compat_min_schema: u64,
    compat_max_schema: u64,
    compatible_rollback_from: Vec<String>,
    static_files: Vec<SbomStaticFile>,
}

#[derive(Deserialize)]
struct AuthHeaderProbe {
    deployment_id: String,
    channel: String,
    migration_from: u64,
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn valid_opaque_id(s: &str) -> bool {
    let count = s.chars().count();
    (1..=128).contains(&count) && !s.chars().any(char::is_control)
}

fn parse_utc_timestamp(raw: &str) -> Result<DateTime<Utc>, ArtifactOpsError> {
    if !raw.ends_with('Z') {
        return Err(ArtifactOpsError::InvalidInput);
    }
    DateTime::parse_from_rfc3339(raw)
        .map(|dt| dt.with_timezone(&Utc))
        .map_err(|_| ArtifactOpsError::InvalidInput)
}

fn format_utc_secs(dt: DateTime<Utc>) -> String {
    dt.to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn is_numbered_migration_path(path: &str) -> bool {
    let Some(name) = path.strip_prefix("migrations/") else {
        return false;
    };
    if name == "phase0.sql" {
        return false;
    }
    let Some((digits, suffix)) = name.split_once('_') else {
        return false;
    };
    !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
        && digits.bytes().any(|b| b != b'0')
        && !suffix.contains('/')
        && suffix.ends_with(".sql")
        && suffix.len() > 4
}

fn validate_relative_posix_path(path: &str) -> Result<(), ArtifactOpsError> {
    if path.is_empty()
        || path.contains('\\')
        || path.starts_with('/')
        || path.chars().any(char::is_control)
        || path
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(ArtifactOpsError::InvalidManifest);
    }
    Ok(())
}

fn read_regular_no_symlink(path: &Path) -> Result<Vec<u8>, ArtifactOpsError> {
    let meta = fs::symlink_metadata(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => ArtifactOpsError::MissingFile,
        _ => ArtifactOpsError::IoUnavailable,
    })?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return Err(ArtifactOpsError::InvalidManifest);
    }
    fs::read(path).map_err(|_| ArtifactOpsError::IoUnavailable)
}

fn read_relative_regular_no_symlink(
    root: &Path,
    rel_posix: &str,
) -> Result<Vec<u8>, ArtifactOpsError> {
    validate_relative_posix_path(rel_posix)?;
    let mut cur = root.to_path_buf();
    for part in rel_posix.split('/') {
        cur.push(part);
        let meta = fs::symlink_metadata(&cur).map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => ArtifactOpsError::MissingFile,
            _ => ArtifactOpsError::IoUnavailable,
        })?;
        if meta.file_type().is_symlink() {
            return Err(ArtifactOpsError::InvalidManifest);
        }
    }
    let meta = fs::symlink_metadata(&cur).map_err(|_| ArtifactOpsError::IoUnavailable)?;
    if !meta.file_type().is_file() {
        return Err(ArtifactOpsError::InvalidManifest);
    }
    fs::read(&cur).map_err(|_| ArtifactOpsError::IoUnavailable)
}

fn walk_bundle_files(
    root: &Path,
    rel_prefix: &str,
    snapshot_files: &mut BTreeMap<String, Vec<u8>>,
    static_files: &mut BTreeMap<String, Vec<u8>>,
) -> Result<(), ArtifactOpsError> {
    let dir_path = if rel_prefix.is_empty() {
        root.to_path_buf()
    } else {
        root.join(rel_prefix)
    };
    let dir_meta = fs::symlink_metadata(&dir_path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => ArtifactOpsError::MissingFile,
        _ => ArtifactOpsError::IoUnavailable,
    })?;
    if dir_meta.file_type().is_symlink() || !dir_meta.file_type().is_dir() {
        return Err(ArtifactOpsError::InvalidManifest);
    }

    let entries = fs::read_dir(&dir_path).map_err(|_| ArtifactOpsError::IoUnavailable)?;
    for entry_res in entries {
        let entry = entry_res.map_err(|_| ArtifactOpsError::IoUnavailable)?;
        let file_name = entry
            .file_name()
            .into_string()
            .map_err(|_| ArtifactOpsError::InvalidManifest)?;
        if file_name.is_empty() || file_name == "." || file_name == ".." {
            return Err(ArtifactOpsError::InvalidManifest);
        }
        let rel = if rel_prefix.is_empty() {
            file_name
        } else {
            format!("{rel_prefix}/{file_name}")
        };
        let path = entry.path();
        let meta = fs::symlink_metadata(&path).map_err(|_| ArtifactOpsError::IoUnavailable)?;
        if meta.file_type().is_symlink() {
            return Err(ArtifactOpsError::InvalidManifest);
        }
        if meta.file_type().is_dir() {
            walk_bundle_files(root, &rel, snapshot_files, static_files)?;
        } else if meta.file_type().is_file() {
            // Detached authorization/trust files live beside release.json in test bundles
            // and are verified separately via release_authorization/release_verification.
            if rel == "release-authorization.json" || rel == "release-trust.json" {
                continue;
            }
            let bytes = fs::read(&path).map_err(|_| ArtifactOpsError::IoUnavailable)?;
            if rel.starts_with("static/") {
                if static_files.insert(rel, bytes).is_some() {
                    return Err(ArtifactOpsError::InvalidManifest);
                }
            } else if snapshot_files.insert(rel, bytes).is_some() {
                return Err(ArtifactOpsError::InvalidManifest);
            }
        } else {
            return Err(ArtifactOpsError::InvalidManifest);
        }
    }
    Ok(())
}

fn map_integrity_error(err: IntegrityError) -> ArtifactOpsError {
    match err {
        IntegrityError::DigestMismatch
        | IntegrityError::SizeMismatch
        | IntegrityError::VendorLockMismatch
        | IntegrityError::Phase0Mismatch
        | IntegrityError::AssetsMismatch => ArtifactOpsError::DigestMismatch,
        IntegrityError::MissingManifest
        | IntegrityError::MissingLayout
        | IntegrityError::MissingPayload => ArtifactOpsError::MissingFile,
        IntegrityError::InvalidSchemaRange => ArtifactOpsError::IncompatibleSchema,
        _ => ArtifactOpsError::InvalidManifest,
    }
}

fn map_release_verification_error(err: ReleaseVerificationError) -> ArtifactOpsError {
    match err {
        ReleaseVerificationError::InvalidIntegrity => ArtifactOpsError::DigestMismatch,
        ReleaseVerificationError::MissingExpected | ReleaseVerificationError::ContextMismatch => {
            ArtifactOpsError::AuthorizationInvalid
        }
        ReleaseVerificationError::Authorization(auth_err) => match auth_err {
            AuthVerificationError::InvalidSignature => ArtifactOpsError::SignatureInvalid,
            AuthVerificationError::MissingRegistry
            | AuthVerificationError::InvalidRegistry
            | AuthVerificationError::RegistryVersionTooOld => {
                ArtifactOpsError::InvalidTrustRegistry
            }
            AuthVerificationError::ContextMismatch
            | AuthVerificationError::UnknownIssuer
            | AuthVerificationError::KeyNotCurrent
            | AuthVerificationError::ScopeMismatch
            | AuthVerificationError::AuthorizationNotCurrent
            | AuthVerificationError::InvalidDocument
            | AuthVerificationError::MissingExpected
            | AuthVerificationError::UncertainTime
            | AuthVerificationError::InvalidTime => ArtifactOpsError::AuthorizationInvalid,
        },
    }
}

fn write_file_creating_parents(path: &Path, bytes: &[u8]) -> Result<(), ArtifactOpsError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|_| ArtifactOpsError::IoUnavailable)?;
    }
    fs::write(path, bytes).map_err(|_| ArtifactOpsError::IoUnavailable)
}

fn is_forbidden_web_dist_component(name: &str) -> bool {
    name.is_empty()
        || name == "."
        || name == ".."
        || name == ".env"
        || name.starts_with(".env.")
        || name == "node_modules"
        || name == "fixtures"
        || name == "credentials"
        || name.contains('\\')
        || name.chars().any(char::is_control)
}

fn walk_web_dist_files(
    root: &Path,
    rel_prefix: &str,
    out: &mut BTreeMap<String, Vec<u8>>,
) -> Result<(), ArtifactOpsError> {
    let dir_path = if rel_prefix.is_empty() {
        root.to_path_buf()
    } else {
        root.join(rel_prefix)
    };
    let dir_meta = fs::symlink_metadata(&dir_path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => ArtifactOpsError::MissingFile,
        _ => ArtifactOpsError::IoUnavailable,
    })?;
    if dir_meta.file_type().is_symlink() || !dir_meta.file_type().is_dir() {
        return Err(ArtifactOpsError::InvalidManifest);
    }

    let entries = fs::read_dir(&dir_path).map_err(|_| ArtifactOpsError::IoUnavailable)?;
    for entry_res in entries {
        let entry = entry_res.map_err(|_| ArtifactOpsError::IoUnavailable)?;
        let file_name = entry
            .file_name()
            .into_string()
            .map_err(|_| ArtifactOpsError::InvalidManifest)?;
        if is_forbidden_web_dist_component(&file_name) {
            return Err(ArtifactOpsError::InvalidManifest);
        }
        let rel = if rel_prefix.is_empty() {
            file_name.clone()
        } else {
            format!("{rel_prefix}/{file_name}")
        };
        let path = entry.path();
        let meta = fs::symlink_metadata(&path).map_err(|_| ArtifactOpsError::IoUnavailable)?;
        if meta.file_type().is_symlink() {
            return Err(ArtifactOpsError::InvalidManifest);
        }
        if meta.file_type().is_dir() {
            walk_web_dist_files(root, &rel, out)?;
        } else if meta.file_type().is_file() {
            if file_name.to_ascii_lowercase().ends_with(".map") {
                return Err(ArtifactOpsError::InvalidManifest);
            }
            validate_relative_posix_path(&rel)?;
            let bytes = fs::read(&path).map_err(|_| ArtifactOpsError::IoUnavailable)?;
            if out.insert(rel, bytes).is_some() {
                return Err(ArtifactOpsError::InvalidManifest);
            }
        } else {
            return Err(ArtifactOpsError::InvalidManifest);
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn create_signed_test_release(
    release_root: &Path,
    binary_source: &Path,
    release_id: &str,
    deployment_id: &str,
    channel: &str,
    schema_version: u64,
    compatible_rollback_from: &[&str],
    compat_min_schema: u64,
    compat_max_schema: u64,
    signing_seed: [u8; 32],
    now_utc: &str,
) -> Result<CreatedReleaseBundle, ArtifactOpsError> {
    if !valid_opaque_id(release_id)
        || !valid_opaque_id(deployment_id)
        || !valid_opaque_id(channel)
        || schema_version == 0
        || compat_min_schema == 0
        || compat_max_schema < compat_min_schema
        || schema_version < compat_min_schema
        || schema_version > compat_max_schema
    {
        return Err(ArtifactOpsError::InvalidInput);
    }

    let mut rollback_set = BTreeSet::new();
    let mut rollback_list = Vec::with_capacity(compatible_rollback_from.len());
    for entry in compatible_rollback_from {
        if !valid_opaque_id(entry) {
            return Err(ArtifactOpsError::InvalidInput);
        }
        if rollback_set.insert((*entry).to_owned()) {
            rollback_list.push((*entry).to_owned());
        }
    }

    let now_dt = parse_utc_timestamp(now_utc)?;
    let signing_key = SigningKey::from_bytes(&signing_seed);
    let verifying_key = signing_key.verifying_key();
    if verifying_key.is_weak() {
        return Err(ArtifactOpsError::InvalidInput);
    }

    let bin_bytes = read_regular_no_symlink(binary_source)?;
    if bin_bytes.is_empty() {
        return Err(ArtifactOpsError::InvalidInput);
    }
    let binary_sha256 = sha256_hex(&bin_bytes);

    let index_html = format!(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><title>GENEZIS Core</title></head>\
         <body><main id=\"app\" data-release=\"{release_id}\">GENEZIS Functional App</main>\
         <script src=\"/app/assets/app.js\"></script></body></html>\n"
    )
    .into_bytes();
    let app_js = format!("window.__GENEZIS_RELEASE__ = \"{release_id}\";\n").into_bytes();
    let telegram_vendor_js = b"// synthetic telegram web-app fixture for DEV-23\n".to_vec();
    let license_txt = b"GENEZIS synthetic DEV-23 functional test license fixture.\n".to_vec();
    let phase0_sql =
        b"-- DEV-23 synthetic Phase0 baseline marker\nSELECT 1 AS dev23_phase0_marker;\n".to_vec();
    let vendor_lock_bytes = b"{\"vendor\":\"locked-dev23\"}\n".to_vec();

    let static_index_sha256 = sha256_hex(&index_html);
    let static_app_js_sha256 = sha256_hex(&app_js);

    let sbom = BundleSbomMetadata {
        format: SBOM_FORMAT_V1.to_owned(),
        release_id: release_id.to_owned(),
        deployment_id: deployment_id.to_owned(),
        channel: channel.to_owned(),
        schema_version,
        compat_min_schema,
        compat_max_schema,
        compatible_rollback_from: rollback_list,
        static_files: vec![
            SbomStaticFile {
                path: "static/app/index.html".to_owned(),
                sha256: static_index_sha256.clone(),
                bytes: u64::try_from(index_html.len())
                    .map_err(|_| ArtifactOpsError::InternalInvariant)?,
            },
            SbomStaticFile {
                path: "static/app/assets/app.js".to_owned(),
                sha256: static_app_js_sha256.clone(),
                bytes: u64::try_from(app_js.len())
                    .map_err(|_| ArtifactOpsError::InternalInvariant)?,
            },
        ],
    };
    let sbom_bytes = serde_json::to_vec_pretty(&sbom)
        .map_err(|_| ArtifactOpsError::InternalInvariant)?;

    let mut payload_files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    payload_files.insert("bin/genezis-core".to_owned(), bin_bytes.clone());
    payload_files.insert("web/index.html".to_owned(), index_html.clone());
    payload_files.insert("web/assets/app.js".to_owned(), app_js.clone());
    payload_files.insert(
        "web/vendor/telegram-web-app.js".to_owned(),
        telegram_vendor_js,
    );
    payload_files.insert("migrations/phase0.sql".to_owned(), phase0_sql.clone());
    payload_files.insert(
        "migrations/0001_phase0.sql".to_owned(),
        b"-- DEV-23 synthetic migration 0001\nSELECT 1 AS dev23_migration_0001;\n".to_vec(),
    );
    for seq in 2..=schema_version {
        payload_files.insert(
            format!("migrations/{seq:04}_schema.sql"),
            format!("-- DEV-23 synthetic migration {seq:04}\nSELECT {seq} AS dev23_migration;\n")
                .into_bytes(),
        );
    }
    payload_files.insert("LICENSES/LICENSE.txt".to_owned(), license_txt);
    payload_files.insert("sbom.json".to_owned(), sbom_bytes);

    let mut manifest_files = Vec::with_capacity(payload_files.len());
    for (rel_path, bytes) in &payload_files {
        manifest_files.push(json!({
            "path": rel_path,
            "sha256": sha256_hex(bytes),
            "bytes": bytes.len(),
        }));
    }

    let mut assets_hasher = Sha256::new();
    for (rel_path, bytes) in &payload_files {
        if rel_path.starts_with("web/assets/") {
            if let Some(stripped) = rel_path.strip_prefix("web/") {
                assets_hasher.update(stripped.as_bytes());
                assets_hasher.update([0]);
                assets_hasher.update(sha256_hex(bytes).as_bytes());
                assets_hasher.update(b"\n");
            }
        }
    }
    let assets_sha256 = format!("{:x}", assets_hasher.finalize());
    let vendor_lock_sha256 = sha256_hex(&vendor_lock_bytes);
    let phase0_checksum = sha256_hex(&phase0_sql);
    let source_commit = sha256_hex(format!("dev23-commit:{release_id}").as_bytes())[..40].to_owned();
    let source_tree = sha256_hex(format!("dev23-tree:{release_id}").as_bytes())[..40].to_owned();
    let built_at = format_utc_secs(now_dt - TimeDelta::seconds(120));

    let manifest_value = json!({
        "release_id": release_id,
        "source_commit": source_commit,
        "source_tree": source_tree,
        "backend_lock_sha256": binary_sha256,
        "frontend_lock_sha256": static_index_sha256,
        "assets_sha256": assets_sha256,
        "schema_min": compat_min_schema,
        "schema_max": compat_max_schema,
        "migration_target": schema_version,
        "target": "x86_64-unknown-linux-gnu",
        "toolchain_revision": "BUILD-STACK-1",
        "built_at": built_at,
        "files": manifest_files,
        "vendor_lock_sha256": vendor_lock_sha256,
        "phase0_checksum": phase0_checksum,
        "op_auth_schema_version": 1,
        "recovery_schema_version": 1,
    });
    let manifest_bytes = serde_json::to_vec_pretty(&manifest_value)
        .map_err(|_| ArtifactOpsError::InternalInvariant)?;

    let mut integrity_map = payload_files.clone();
    integrity_map.insert("vendor-lock.json".to_owned(), vendor_lock_bytes.clone());
    integrity_map.insert("release.json".to_owned(), manifest_bytes.clone());
    let integrity_entries: Vec<SnapshotEntry<'_>> = integrity_map
        .iter()
        .map(|(path, bytes)| SnapshotEntry {
            path: path.as_str(),
            bytes: bytes.as_slice(),
            kind: EntryKind::File,
            migration_transactional: is_numbered_migration_path(path).then_some(true),
        })
        .collect();
    let verified_integrity =
        verify_integrity(&integrity_entries, 0).map_err(map_integrity_error)?;

    let issued_at = format_utc_secs(now_dt - TimeDelta::seconds(60));
    let expires_at = format_utc_secs(now_dt + TimeDelta::days(6));
    let auth_id = format!("auth-{release_id}");
    let mut auth_value = json!({
        "version": 1,
        "record_type": "ReleaseAuthorization",
        "authorization_id": auth_id,
        "issuer_id": DEFAULT_ISSUER_ID,
        "key_id": DEFAULT_KEY_ID,
        "trust_registry_version": 1,
        "deployment_id": deployment_id,
        "channel": channel,
        "release_id": verified_integrity.release_id(),
        "source_commit": verified_integrity.source_commit(),
        "source_tree": verified_integrity.source_tree(),
        "release_manifest_sha256": verified_integrity.release_manifest_sha256(),
        "migration_plan_sha256": verified_integrity.migration_plan_sha256(),
        "phase0_checksum": verified_integrity.phase0_checksum(),
        "migration_from": 0,
        "migration_target": verified_integrity.migration_target(),
        "issued_at": issued_at,
        "expires_at": expires_at,
    });
    let canonical_auth = serde_json_canonicalizer::to_vec(&auth_value)
        .map_err(|_| ArtifactOpsError::InternalInvariant)?;
    let signature = signing_key.sign(&canonical_auth);
    auth_value["signature"] = json!(URL_SAFE_NO_PAD.encode(signature.to_bytes()));
    let auth_bytes = serde_json::to_vec_pretty(&auth_value)
        .map_err(|_| ArtifactOpsError::InternalInvariant)?;

    let trust_not_before = format_utc_secs(now_dt - TimeDelta::hours(1));
    let trust_expires_at = format_utc_secs(now_dt + TimeDelta::days(30));
    let trust_value = json!({
        "version": 1,
        "issuers": [{
            "issuer_id": DEFAULT_ISSUER_ID,
            "key_id": DEFAULT_KEY_ID,
            "algorithm": "Ed25519",
            "public_key": URL_SAFE_NO_PAD.encode(verifying_key.to_bytes()),
            "scopes": [
                "ReleaseSigner",
                format!("deployment-sha256:{}", sha256_hex(deployment_id.as_bytes())),
                format!("release-channel-sha256:{}", sha256_hex(channel.as_bytes())),
            ],
            "not_before": trust_not_before,
            "expires_at": trust_expires_at,
            "revoked": false,
        }],
    });
    let trust_bytes = serde_json::to_vec_pretty(&trust_value)
        .map_err(|_| ArtifactOpsError::InternalInvariant)?;

    // Self-check against the exact release_verification engine before writing to disk.
    let registry = TrustedIssuerRegistry::from_trusted_json(&trust_bytes)
        .map_err(|_| ArtifactOpsError::InternalInvariant)?;
    let expected = ExpectedSnapshot {
        deployment_id,
        channel,
        release_id,
        source_commit: &source_commit,
        source_tree: &source_tree,
        from_schema: 0,
    };
    verify_release(
        &integrity_entries,
        &auth_bytes,
        Some(&registry),
        Some(&expected),
        TrustedTime::KnownUtc(now_utc),
    )
    .map_err(map_release_verification_error)?;

    // Write bundle files to release_root.
    fs::create_dir_all(release_root).map_err(|_| ArtifactOpsError::IoUnavailable)?;
    for (rel_path, bytes) in &integrity_map {
        let dest = release_root.join(rel_path);
        write_file_creating_parents(&dest, bytes)?;
        if rel_path == "bin/genezis-core" {
            fs::set_permissions(&dest, fs::Permissions::from_mode(0o755))
                .map_err(|_| ArtifactOpsError::IoUnavailable)?;
        }
    }
    write_file_creating_parents(&release_root.join("static/app/index.html"), &index_html)?;
    write_file_creating_parents(&release_root.join("static/app/assets/app.js"), &app_js)?;

    let manifest_path = release_root.join("release.json");
    let authorization_path = release_root.join("release-authorization.json");
    let release_trust_path = release_root.join("release-trust.json");
    write_file_creating_parents(&authorization_path, &auth_bytes)?;
    write_file_creating_parents(&release_trust_path, &trust_bytes)?;

    Ok(CreatedReleaseBundle {
        release_dir: release_root.to_path_buf(),
        manifest_path,
        authorization_path,
        release_trust_path,
        verifying_key_hex: bytes_to_hex(&verifying_key.to_bytes()),
        binary_sha256,
        static_index_sha256,
    })
}

#[allow(clippy::too_many_arguments)]
pub fn create_signed_test_release_with_web_dist(
    release_root: &Path,
    binary_source: &Path,
    web_dist_dir: &Path,
    vendor_lock_path: &Path,
    frontend_lock_path: &Path,
    release_id: &str,
    deployment_id: &str,
    channel: &str,
    schema_version: u64,
    compatible_rollback_from: &[&str],
    compat_min_schema: u64,
    compat_max_schema: u64,
    signing_seed: [u8; 32],
    now_utc: &str,
) -> Result<CreatedReleaseBundle, ArtifactOpsError> {
    if !valid_opaque_id(release_id)
        || !valid_opaque_id(deployment_id)
        || !valid_opaque_id(channel)
        || schema_version == 0
        || compat_min_schema == 0
        || compat_max_schema < compat_min_schema
        || schema_version < compat_min_schema
        || schema_version > compat_max_schema
    {
        return Err(ArtifactOpsError::InvalidInput);
    }

    let mut rollback_set = BTreeSet::new();
    let mut rollback_list = Vec::with_capacity(compatible_rollback_from.len());
    for entry in compatible_rollback_from {
        if !valid_opaque_id(entry) {
            return Err(ArtifactOpsError::InvalidInput);
        }
        if rollback_set.insert((*entry).to_owned()) {
            rollback_list.push((*entry).to_owned());
        }
    }

    let now_dt = parse_utc_timestamp(now_utc)?;
    let signing_key = SigningKey::from_bytes(&signing_seed);
    let verifying_key = signing_key.verifying_key();
    if verifying_key.is_weak() {
        return Err(ArtifactOpsError::InvalidInput);
    }

    let bin_bytes = read_regular_no_symlink(binary_source)?;
    if bin_bytes.is_empty() {
        return Err(ArtifactOpsError::InvalidInput);
    }
    let binary_sha256 = sha256_hex(&bin_bytes);

    let vendor_lock_bytes = read_regular_no_symlink(vendor_lock_path)?;
    let vendor_lock_json: Value =
        serde_json::from_slice(&vendor_lock_bytes).map_err(|_| ArtifactOpsError::InvalidManifest)?;
    let frontend_lock_bytes = read_regular_no_symlink(frontend_lock_path)?;
    let _: Value = serde_json::from_slice(&frontend_lock_bytes)
        .map_err(|_| ArtifactOpsError::InvalidManifest)?;
    let frontend_lock_sha256 = sha256_hex(&frontend_lock_bytes);

    let mut web_dist_files = BTreeMap::new();
    walk_web_dist_files(web_dist_dir, "", &mut web_dist_files)?;

    let index_bytes = web_dist_files
        .get("index.html")
        .ok_or(ArtifactOpsError::MissingFile)?;
    let vendor_js_bytes = web_dist_files
        .get("vendor/telegram-web-app.js")
        .ok_or(ArtifactOpsError::MissingFile)?;
    let has_assets_js = web_dist_files
        .keys()
        .any(|p| p.starts_with("assets/") && p.ends_with(".js"));
    let has_assets_css = web_dist_files
        .keys()
        .any(|p| p.starts_with("assets/") && p.ends_with(".css"));
    if !has_assets_js || !has_assets_css {
        return Err(ArtifactOpsError::MissingFile);
    }

    // If vendor-lock.json declares sha256/bytes, require exact match with vendored bridge bytes.
    if let Some(obj) = vendor_lock_json.as_object() {
        if let Some(expected_sha) = obj.get("sha256").and_then(Value::as_str) {
            if sha256_hex(vendor_js_bytes) != expected_sha {
                return Err(ArtifactOpsError::DigestMismatch);
            }
        }
        if let Some(expected_len) = obj.get("bytes").and_then(Value::as_u64) {
            let actual_len = u64::try_from(vendor_js_bytes.len())
                .map_err(|_| ArtifactOpsError::DigestMismatch)?;
            if actual_len != expected_len {
                return Err(ArtifactOpsError::DigestMismatch);
            }
        }
    }

    let static_index_sha256 = sha256_hex(index_bytes);
    let license_txt = b"GENEZIS DEV-25 Mini App & Core functional test license notice.\n".to_vec();
    let phase0_sql =
        b"-- DEV-25 synthetic Phase0 baseline marker\nSELECT 1 AS dev25_phase0_marker;\n".to_vec();

    let mut sbom_static_files = Vec::with_capacity(web_dist_files.len());
    for (rel, bytes) in &web_dist_files {
        sbom_static_files.push(SbomStaticFile {
            path: format!("static/app/{rel}"),
            sha256: sha256_hex(bytes),
            bytes: u64::try_from(bytes.len()).map_err(|_| ArtifactOpsError::InternalInvariant)?,
        });
    }

    let sbom = BundleSbomMetadata {
        format: SBOM_FORMAT_V1.to_owned(),
        release_id: release_id.to_owned(),
        deployment_id: deployment_id.to_owned(),
        channel: channel.to_owned(),
        schema_version,
        compat_min_schema,
        compat_max_schema,
        compatible_rollback_from: rollback_list,
        static_files: sbom_static_files,
    };
    let sbom_bytes = serde_json::to_vec_pretty(&sbom)
        .map_err(|_| ArtifactOpsError::InternalInvariant)?;

    let mut payload_files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    payload_files.insert("bin/genezis-core".to_owned(), bin_bytes);
    for (rel, bytes) in &web_dist_files {
        payload_files.insert(format!("web/{rel}"), bytes.clone());
    }
    payload_files.insert("migrations/phase0.sql".to_owned(), phase0_sql.clone());
    payload_files.insert(
        "migrations/0001_phase0.sql".to_owned(),
        b"-- DEV-25 synthetic migration 0001\nSELECT 1 AS dev25_migration_0001;\n".to_vec(),
    );
    for seq in 2..=schema_version {
        payload_files.insert(
            format!("migrations/{seq:04}_schema.sql"),
            format!("-- DEV-25 synthetic migration {seq:04}\nSELECT {seq} AS dev25_migration;\n")
                .into_bytes(),
        );
    }
    payload_files.insert("LICENSES/LICENSE.txt".to_owned(), license_txt);
    payload_files.insert("sbom.json".to_owned(), sbom_bytes);

    let mut manifest_files = Vec::with_capacity(payload_files.len());
    for (rel_path, bytes) in &payload_files {
        manifest_files.push(json!({
            "path": rel_path,
            "sha256": sha256_hex(bytes),
            "bytes": bytes.len(),
        }));
    }

    let mut assets_hasher = Sha256::new();
    for (rel_path, bytes) in &payload_files {
        if rel_path.starts_with("web/assets/") {
            if let Some(stripped) = rel_path.strip_prefix("web/") {
                assets_hasher.update(stripped.as_bytes());
                assets_hasher.update([0]);
                assets_hasher.update(sha256_hex(bytes).as_bytes());
                assets_hasher.update(b"\n");
            }
        }
    }
    let assets_sha256 = format!("{:x}", assets_hasher.finalize());
    let vendor_lock_sha256 = sha256_hex(&vendor_lock_bytes);
    let phase0_checksum = sha256_hex(&phase0_sql);
    let source_commit =
        sha256_hex(format!("dev25-commit:{release_id}").as_bytes())[..40].to_owned();
    let source_tree = sha256_hex(format!("dev25-tree:{release_id}").as_bytes())[..40].to_owned();
    let built_at = format_utc_secs(now_dt - TimeDelta::seconds(120));

    let manifest_value = json!({
        "release_id": release_id,
        "source_commit": source_commit,
        "source_tree": source_tree,
        "backend_lock_sha256": binary_sha256,
        "frontend_lock_sha256": frontend_lock_sha256,
        "assets_sha256": assets_sha256,
        "schema_min": compat_min_schema,
        "schema_max": compat_max_schema,
        "migration_target": schema_version,
        "target": "x86_64-unknown-linux-gnu",
        "toolchain_revision": "BUILD-STACK-1",
        "built_at": built_at,
        "files": manifest_files,
        "vendor_lock_sha256": vendor_lock_sha256,
        "phase0_checksum": phase0_checksum,
        "op_auth_schema_version": 1,
        "recovery_schema_version": 1,
    });
    let manifest_bytes = serde_json::to_vec_pretty(&manifest_value)
        .map_err(|_| ArtifactOpsError::InternalInvariant)?;

    let mut integrity_map = payload_files;
    integrity_map.insert("vendor-lock.json".to_owned(), vendor_lock_bytes);
    integrity_map.insert("release.json".to_owned(), manifest_bytes);
    let integrity_entries: Vec<SnapshotEntry<'_>> = integrity_map
        .iter()
        .map(|(path, bytes)| SnapshotEntry {
            path: path.as_str(),
            bytes: bytes.as_slice(),
            kind: EntryKind::File,
            migration_transactional: is_numbered_migration_path(path).then_some(true),
        })
        .collect();
    let verified_integrity =
        verify_integrity(&integrity_entries, 0).map_err(map_integrity_error)?;

    let issued_at = format_utc_secs(now_dt - TimeDelta::seconds(60));
    let expires_at = format_utc_secs(now_dt + TimeDelta::days(6));
    let auth_id = format!("auth-{release_id}");
    let mut auth_value = json!({
        "version": 1,
        "record_type": "ReleaseAuthorization",
        "authorization_id": auth_id,
        "issuer_id": DEFAULT_ISSUER_ID,
        "key_id": DEFAULT_KEY_ID,
        "trust_registry_version": 1,
        "deployment_id": deployment_id,
        "channel": channel,
        "release_id": verified_integrity.release_id(),
        "source_commit": verified_integrity.source_commit(),
        "source_tree": verified_integrity.source_tree(),
        "release_manifest_sha256": verified_integrity.release_manifest_sha256(),
        "migration_plan_sha256": verified_integrity.migration_plan_sha256(),
        "phase0_checksum": verified_integrity.phase0_checksum(),
        "migration_from": 0,
        "migration_target": verified_integrity.migration_target(),
        "issued_at": issued_at,
        "expires_at": expires_at,
    });
    let canonical_auth = serde_json_canonicalizer::to_vec(&auth_value)
        .map_err(|_| ArtifactOpsError::InternalInvariant)?;
    let signature = signing_key.sign(&canonical_auth);
    auth_value["signature"] = json!(URL_SAFE_NO_PAD.encode(signature.to_bytes()));
    let auth_bytes = serde_json::to_vec_pretty(&auth_value)
        .map_err(|_| ArtifactOpsError::InternalInvariant)?;

    let trust_not_before = format_utc_secs(now_dt - TimeDelta::hours(1));
    let trust_expires_at = format_utc_secs(now_dt + TimeDelta::days(30));
    let trust_value = json!({
        "version": 1,
        "issuers": [{
            "issuer_id": DEFAULT_ISSUER_ID,
            "key_id": DEFAULT_KEY_ID,
            "algorithm": "Ed25519",
            "public_key": URL_SAFE_NO_PAD.encode(verifying_key.to_bytes()),
            "scopes": [
                "ReleaseSigner",
                format!("deployment-sha256:{}", sha256_hex(deployment_id.as_bytes())),
                format!("release-channel-sha256:{}", sha256_hex(channel.as_bytes())),
            ],
            "not_before": trust_not_before,
            "expires_at": trust_expires_at,
            "revoked": false,
        }],
    });
    let trust_bytes = serde_json::to_vec_pretty(&trust_value)
        .map_err(|_| ArtifactOpsError::InternalInvariant)?;

    // Self-check against the exact release_verification engine before writing to disk.
    let registry = TrustedIssuerRegistry::from_trusted_json(&trust_bytes)
        .map_err(|_| ArtifactOpsError::InternalInvariant)?;
    let expected = ExpectedSnapshot {
        deployment_id,
        channel,
        release_id,
        source_commit: &source_commit,
        source_tree: &source_tree,
        from_schema: 0,
    };
    verify_release(
        &integrity_entries,
        &auth_bytes,
        Some(&registry),
        Some(&expected),
        TrustedTime::KnownUtc(now_utc),
    )
    .map_err(map_release_verification_error)?;

    // Write bundle files to release_root (`web/<rel>` + identical `static/app/<rel>`).
    fs::create_dir_all(release_root).map_err(|_| ArtifactOpsError::IoUnavailable)?;
    for (rel_path, bytes) in &integrity_map {
        let dest = release_root.join(rel_path);
        write_file_creating_parents(&dest, bytes)?;
        if rel_path == "bin/genezis-core" {
            fs::set_permissions(&dest, fs::Permissions::from_mode(0o755))
                .map_err(|_| ArtifactOpsError::IoUnavailable)?;
        }
    }
    for (rel, bytes) in &web_dist_files {
        write_file_creating_parents(&release_root.join("static/app").join(rel), bytes)?;
    }

    let manifest_path = release_root.join("release.json");
    let authorization_path = release_root.join("release-authorization.json");
    let release_trust_path = release_root.join("release-trust.json");
    write_file_creating_parents(&authorization_path, &auth_bytes)?;
    write_file_creating_parents(&release_trust_path, &trust_bytes)?;

    // Self-check the on-disk bundle via verify_release_bundle.
    let _ = verify_release_bundle(release_root, &authorization_path, &release_trust_path, now_utc)?;

    Ok(CreatedReleaseBundle {
        release_dir: release_root.to_path_buf(),
        manifest_path,
        authorization_path,
        release_trust_path,
        verifying_key_hex: bytes_to_hex(&verifying_key.to_bytes()),
        binary_sha256,
        static_index_sha256,
    })
}

pub fn verify_release_bundle(
    release_dir: &Path,
    auth_path: &Path,
    trust_path: &Path,
    now_utc: &str,
) -> Result<VerifiedBundleSummary, ArtifactOpsError> {
    let _ = parse_utc_timestamp(now_utc)?;

    let auth_bytes = read_regular_no_symlink(auth_path)?;
    let trust_bytes = read_regular_no_symlink(trust_path)?;

    let registry = TrustedIssuerRegistry::from_trusted_json(&trust_bytes)
        .map_err(|_| ArtifactOpsError::InvalidTrustRegistry)?;
    let auth_probe: AuthHeaderProbe =
        serde_json::from_slice(&auth_bytes).map_err(|_| ArtifactOpsError::AuthorizationInvalid)?;

    let mut snapshot_files = BTreeMap::new();
    let mut static_files = BTreeMap::new();
    walk_bundle_files(release_dir, "", &mut snapshot_files, &mut static_files)?;

    let manifest_bytes = snapshot_files
        .get("release.json")
        .ok_or(ArtifactOpsError::MissingFile)?;
    let manifest =
        ReleaseManifest::parse(manifest_bytes).map_err(|_| ArtifactOpsError::InvalidManifest)?;

    let entries: Vec<SnapshotEntry<'_>> = snapshot_files
        .iter()
        .map(|(path, bytes)| SnapshotEntry {
            path: path.as_str(),
            bytes: bytes.as_slice(),
            kind: EntryKind::File,
            migration_transactional: is_numbered_migration_path(path).then_some(true),
        })
        .collect();

    // First verify integrity so tampered payload bytes map deterministically to DigestMismatch.
    let integrity =
        verify_integrity(&entries, auth_probe.migration_from).map_err(map_integrity_error)?;

    // Verify signed SBOM metadata and exact static/app/* file bytes.
    let sbom_bytes = snapshot_files
        .get("sbom.json")
        .ok_or(ArtifactOpsError::MissingFile)?;
    let sbom: BundleSbomMetadata =
        serde_json::from_slice(sbom_bytes).map_err(|_| ArtifactOpsError::InvalidManifest)?;
    if sbom.format != SBOM_FORMAT_V1
        || sbom.release_id != manifest.release_id.as_str()
        || sbom.deployment_id != auth_probe.deployment_id
        || sbom.channel != auth_probe.channel
    {
        return Err(ArtifactOpsError::AuthorizationInvalid);
    }

    let mut expected_static_paths = BTreeSet::new();
    for expected_static in &sbom.static_files {
        validate_relative_posix_path(&expected_static.path)?;
        if !expected_static.path.starts_with("static/") {
            return Err(ArtifactOpsError::InvalidManifest);
        }
        if !expected_static_paths.insert(expected_static.path.as_str()) {
            return Err(ArtifactOpsError::InvalidManifest);
        }
        let actual_bytes = static_files
            .get(&expected_static.path)
            .ok_or(ArtifactOpsError::MissingFile)?;
        let actual_len = u64::try_from(actual_bytes.len())
            .map_err(|_| ArtifactOpsError::DigestMismatch)?;
        if actual_len != expected_static.bytes || sha256_hex(actual_bytes) != expected_static.sha256
        {
            return Err(ArtifactOpsError::DigestMismatch);
        }
    }
    for actual_path in static_files.keys() {
        if !expected_static_paths.contains(actual_path.as_str()) {
            return Err(ArtifactOpsError::InvalidManifest);
        }
    }

    let expected = ExpectedSnapshot {
        deployment_id: &auth_probe.deployment_id,
        channel: &auth_probe.channel,
        release_id: manifest.release_id.as_str(),
        source_commit: &manifest.source_commit,
        source_tree: &manifest.source_tree,
        from_schema: auth_probe.migration_from,
    };
    let _verified = verify_release(
        &entries,
        &auth_bytes,
        Some(&registry),
        Some(&expected),
        TrustedTime::KnownUtc(now_utc),
    )
    .map_err(map_release_verification_error)?;

    let binary_bytes = snapshot_files
        .get("bin/genezis-core")
        .ok_or(ArtifactOpsError::MissingFile)?;
    let static_index_bytes = static_files
        .get("static/app/index.html")
        .ok_or(ArtifactOpsError::MissingFile)?;
    let schema_min = manifest
        .schema_min()
        .as_u64()
        .ok_or(ArtifactOpsError::InvalidManifest)?;
    let schema_max = manifest
        .schema_max()
        .as_u64()
        .ok_or(ArtifactOpsError::InvalidManifest)?;

    Ok(VerifiedBundleSummary {
        release_id: integrity.release_id().to_owned(),
        deployment_id: auth_probe.deployment_id,
        channel: auth_probe.channel,
        source_commit: integrity.source_commit().to_owned(),
        source_tree: integrity.source_tree().to_owned(),
        schema_min,
        schema_max,
        migration_target: integrity.migration_target(),
        release_manifest_sha256: integrity.release_manifest_sha256().to_owned(),
        binary_sha256: sha256_hex(binary_bytes),
        static_index_sha256: sha256_hex(static_index_bytes),
        verified_file_count: manifest.files.len() + static_files.len(),
        verified_at_utc: now_utc.to_owned(),
    })
}

pub fn verify_with_trusted_context(
    auth_path: &Path,
    trust_path: &Path,
) -> Result<VerifiedInstalledSummary, ArtifactOpsError> {
    match verify_installed_release_identity(auth_path, trust_path) {
        Ok(verified) => {
            let integrity = verified.release().integrity();
            Ok(VerifiedInstalledSummary {
                context_path: CONTEXT_PATH.to_owned(),
                deployment_id: verified.deployment_id().to_owned(),
                release_id: integrity.release_id().to_owned(),
                release_manifest_sha256: integrity.release_manifest_sha256().to_owned(),
                selected_manifest_path: verified.selected_manifest_path().to_path_buf(),
                verified: true,
            })
        }
        Err(InstalledVerifierError::Context) => {
            if fs::symlink_metadata(CONTEXT_PATH).is_err() {
                Err(ArtifactOpsError::TrustedContextUnavailable)
            } else {
                Err(ArtifactOpsError::TrustedContextInvalid)
            }
        }
        Err(InstalledVerifierError::Time) => Err(ArtifactOpsError::TrustedContextUnavailable),
        Err(
            InstalledVerifierError::Custody
            | InstalledVerifierError::Root
            | InstalledVerifierError::Registry
            | InstalledVerifierError::TrustPath
            | InstalledVerifierError::Separation
            | InstalledVerifierError::AuthorizationInput
            | InstalledVerifierError::Changed
            | InstalledVerifierError::Verification,
        ) => Err(ArtifactOpsError::TrustedContextInvalid),
    }
}

pub fn check_release_compatibility(
    current_schema: u64,
    target_manifest_path: &Path,
    current_release_id: Option<&str>,
) -> Result<CompatibilityReport, ArtifactOpsError> {
    let manifest_bytes = read_regular_no_symlink(target_manifest_path)?;
    let manifest =
        ReleaseManifest::parse(&manifest_bytes).map_err(|_| ArtifactOpsError::InvalidManifest)?;

    let compat_min_schema = manifest
        .schema_min()
        .as_u64()
        .ok_or(ArtifactOpsError::InvalidManifest)?;
    let compat_max_schema = manifest
        .schema_max()
        .as_u64()
        .ok_or(ArtifactOpsError::InvalidManifest)?;
    let target_schema = manifest
        .migration_target
        .as_u64()
        .ok_or(ArtifactOpsError::InvalidManifest)?;
    if compat_min_schema == 0
        || compat_max_schema < compat_min_schema
        || target_schema < compat_min_schema
        || target_schema > compat_max_schema
    {
        return Err(ArtifactOpsError::InvalidManifest);
    }

    let release_dir = target_manifest_path
        .parent()
        .ok_or(ArtifactOpsError::InvalidManifest)?;
    let sbom_entry = manifest
        .files
        .iter()
        .find(|f| f.path == "sbom.json")
        .ok_or(ArtifactOpsError::InvalidManifest)?;
    let sbom_bytes = read_relative_regular_no_symlink(release_dir, "sbom.json")?;
    let sbom_len =
        u64::try_from(sbom_bytes.len()).map_err(|_| ArtifactOpsError::DigestMismatch)?;
    if !sbom_entry.bytes.equals_u64(sbom_len) || sha256_hex(&sbom_bytes) != sbom_entry.sha256 {
        return Err(ArtifactOpsError::DigestMismatch);
    }
    let sbom: BundleSbomMetadata =
        serde_json::from_slice(&sbom_bytes).map_err(|_| ArtifactOpsError::InvalidManifest)?;
    if sbom.format != SBOM_FORMAT_V1
        || sbom.release_id != manifest.release_id.as_str()
        || sbom.compat_min_schema != compat_min_schema
        || sbom.compat_max_schema != compat_max_schema
        || sbom.schema_version != target_schema
    {
        return Err(ArtifactOpsError::InvalidManifest);
    }

    let target_release_id = manifest.release_id.as_str().to_owned();

    // Blank DB (schema 0) is only valid for initial install with no current release.
    if current_schema == 0 {
        if current_release_id.is_some() {
            return Err(ArtifactOpsError::IncompatibleSchema);
        }
        return Ok(CompatibilityReport {
            current_schema,
            target_release_id,
            target_schema,
            compat_min_schema,
            compat_max_schema,
            is_rollback: false,
            compatible: true,
            compatible_rollback_from: sbom.compatible_rollback_from,
        });
    }

    // Current schema must lie within the target release's supported schema window.
    if current_schema < compat_min_schema || current_schema > compat_max_schema {
        return Err(ArtifactOpsError::IncompatibleSchema);
    }

    let same_release = current_release_id == Some(target_release_id.as_str());
    let listed_for_rollback = current_release_id
        .is_some_and(|cur| sbom.compatible_rollback_from.iter().any(|r| r == cur));

    // A target schema strictly lower than current_schema is a schema rollback/downgrade
    // and MUST be explicitly permitted by compatible_rollback_from.
    let is_schema_downgrade = target_schema < current_schema;
    if is_schema_downgrade {
        match current_release_id {
            Some(_) if listed_for_rollback => {}
            _ => return Err(ArtifactOpsError::RollbackNotAllowed),
        }
    }

    let is_rollback = !same_release && (is_schema_downgrade || listed_for_rollback);

    Ok(CompatibilityReport {
        current_schema,
        target_release_id,
        target_schema,
        compat_min_schema,
        compat_max_schema,
        is_rollback,
        compatible: true,
        compatible_rollback_from: sbom.compatible_rollback_from,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    const TEST_NOW: &str = "2026-12-06T00:00:00Z";
    const TEST_SEED: [u8; 32] = [0x5Au8; 32];

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "genezis-dev23-s1-{tag}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn create_verify_and_detect_tampered_payload_bytes() {
        let root = temp_dir("tamper");
        let bin_src = root.join("fake-core");
        fs::write(&bin_src, b"\x7fELF-synthetic-genezis-core-v1").expect("write bin");

        let rel_dir = root.join("rel-1");
        let created = create_signed_test_release(
            &rel_dir,
            &bin_src,
            "rel-001",
            "dep-dev23",
            "functional-test",
            1,
            &[],
            1,
            2,
            TEST_SEED,
            TEST_NOW,
        )
        .expect("create signed release");

        let verified = verify_release_bundle(
            &created.release_dir,
            &created.authorization_path,
            &created.release_trust_path,
            TEST_NOW,
        )
        .expect("verify intact bundle");
        assert_eq!(verified.release_id, "rel-001");
        assert_eq!(verified.binary_sha256, created.binary_sha256);
        assert_eq!(verified.static_index_sha256, created.static_index_sha256);
        assert_eq!(verified.schema_min, 1);
        assert_eq!(verified.schema_max, 2);

        // Tamper one byte of static/app/index.html -> DigestMismatch (exit 78).
        let static_idx = rel_dir.join("static/app/index.html");
        let mut idx_bytes = fs::read(&static_idx).expect("read static index");
        idx_bytes.push(b'!');
        fs::write(&static_idx, &idx_bytes).expect("tamper static index");
        let err = verify_release_bundle(
            &created.release_dir,
            &created.authorization_path,
            &created.release_trust_path,
            TEST_NOW,
        )
        .unwrap_err();
        assert_eq!(err, ArtifactOpsError::DigestMismatch);
        assert_eq!(err.exit_code(), EXIT_CONFIG);

        // Restore static index and tamper bin/genezis-core -> DigestMismatch (exit 78).
        idx_bytes.pop();
        fs::write(&static_idx, &idx_bytes).expect("restore static index");
        let bin_dest = rel_dir.join("bin/genezis-core");
        let mut bin_bytes = fs::read(&bin_dest).expect("read binary");
        bin_bytes[0] ^= 0xFF;
        fs::write(&bin_dest, &bin_bytes).expect("tamper binary");
        let bin_err = verify_release_bundle(
            &created.release_dir,
            &created.authorization_path,
            &created.release_trust_path,
            TEST_NOW,
        )
        .unwrap_err();
        assert_eq!(bin_err, ArtifactOpsError::DigestMismatch);
        assert_eq!(bin_err.exit_code(), EXIT_CONFIG);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn compatibility_checks_upgrade_compatible_rollback_and_rejects_downgrade() {
        let root = temp_dir("compat");
        let bin_src = root.join("fake-core");
        fs::write(&bin_src, b"\x7fELF-synthetic-genezis-core").expect("write bin");

        // R1 supports schema [1, 2], allows rollback from rel-002.
        let r1 = create_signed_test_release(
            &root.join("rel-1"),
            &bin_src,
            "rel-001",
            "dep-dev23",
            "functional-test",
            1,
            &["rel-002"],
            1,
            2,
            TEST_SEED,
            TEST_NOW,
        )
        .expect("create r1");

        // R2 supports schema [1, 2], target schema 2.
        let r2 = create_signed_test_release(
            &root.join("rel-2"),
            &bin_src,
            "rel-002",
            "dep-dev23",
            "functional-test",
            2,
            &[],
            1,
            2,
            TEST_SEED,
            TEST_NOW,
        )
        .expect("create r2");

        // Blank DB install to R1 succeeds.
        let blank = check_release_compatibility(0, &r1.manifest_path, None).expect("blank ok");
        assert!(blank.compatible && !blank.is_rollback);

        // Upgrade R1 (schema 1) -> R2 (schema 2) succeeds.
        let up = check_release_compatibility(1, &r2.manifest_path, Some("rel-001"))
            .expect("upgrade ok");
        assert!(up.compatible && !up.is_rollback);

        // Compatible rollback R2 (schema 2) -> R1 (schema 1, rollback_from=["rel-002"]) succeeds.
        let rb = check_release_compatibility(2, &r1.manifest_path, Some("rel-002"))
            .expect("compatible rollback ok");
        assert!(rb.compatible && rb.is_rollback);

        // Incompatible rollback from unknown release at schema 2 -> RollbackNotAllowed (78).
        let err_unlisted =
            check_release_compatibility(2, &r1.manifest_path, Some("rel-003")).unwrap_err();
        assert_eq!(err_unlisted, ArtifactOpsError::RollbackNotAllowed);
        assert_eq!(err_unlisted.exit_code(), EXIT_CONFIG);

        // Incompatible downgrade beyond schema window (current_schema = 3 > max 2) -> IncompatibleSchema (78).
        let err_schema =
            check_release_compatibility(3, &r1.manifest_path, Some("rel-002")).unwrap_err();
        assert_eq!(err_schema, ArtifactOpsError::IncompatibleSchema);
        assert_eq!(err_schema.exit_code(), EXIT_CONFIG);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn trusted_context_fails_closed_when_not_provisioned() {
        let root = temp_dir("trusted-ctx");
        let auth = root.join("release-authorization.json");
        let trust = root.join("release-trust.json");
        fs::write(&auth, b"{}").expect("write auth");
        fs::write(&trust, b"{}").expect("write trust");

        let err = verify_with_trusted_context(&auth, &trust).unwrap_err();
        assert!(matches!(
            err,
            ArtifactOpsError::TrustedContextUnavailable | ArtifactOpsError::TrustedContextInvalid
        ));
        assert!(matches!(err.exit_code(), EXIT_UNAVAILABLE | EXIT_CONFIG));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn create_with_web_dist_verifies_rejects_sourcemap_and_detects_tamper() {
        let root = temp_dir("web-dist");
        let bin_src = root.join("fake-core");
        fs::write(&bin_src, b"\x7fELF-synthetic-genezis-core-dev25").expect("write bin");

        let dist_dir = root.join("dist");
        let vendor_js = b"// vendored telegram-web-app.js fixture bytes\n";
        let index_html = b"<!doctype html><html lang=\"ru\"><head><script src=\"/app/vendor/telegram-web-app.js\"></script></head><body><div id=\"root\"></div></body></html>\n";
        let asset_js = b"console.info('genezis-dev25-bundle');\n";
        let asset_css = b"body{margin:0;background:#F7F8FA;color:#0F172A;}\n";

        write_file_creating_parents(&dist_dir.join("index.html"), index_html).expect("index");
        write_file_creating_parents(&dist_dir.join("assets/index-abc123.js"), asset_js)
            .expect("js");
        write_file_creating_parents(&dist_dir.join("assets/index-def456.css"), asset_css)
            .expect("css");
        write_file_creating_parents(&dist_dir.join("vendor/telegram-web-app.js"), vendor_js)
            .expect("vendor");

        let vendor_lock = root.join("vendor-lock.json");
        let vendor_lock_bytes = serde_json::to_vec_pretty(&json!({
            "source_url": "https://telegram.org/js/telegram-web-app.js",
            "acquired_at": TEST_NOW,
            "sha256": sha256_hex(vendor_js),
            "bytes": vendor_js.len(),
            "api_compatibility": "Telegram WebApp 6.0+",
            "reviewer": "GENEZIS-S1",
        }))
        .expect("vendor lock json");
        fs::write(&vendor_lock, &vendor_lock_bytes).expect("write vendor lock");

        let frontend_lock = root.join("package-lock.json");
        let frontend_lock_bytes =
            br#"{"name":"@genezis/mini-app","lockfileVersion":3,"packages":{}}"#;
        fs::write(&frontend_lock, frontend_lock_bytes).expect("write frontend lock");

        let rel_dir = root.join("rel-dev25");
        let created = create_signed_test_release_with_web_dist(
            &rel_dir,
            &bin_src,
            &dist_dir,
            &vendor_lock,
            &frontend_lock,
            "rel-dev25-001",
            "dep-dev25",
            "functional-test",
            1,
            &[],
            1,
            2,
            TEST_SEED,
            TEST_NOW,
        )
        .expect("create signed release with web dist");

        // Verify identical placement into web/ and static/app/ plus lockfile hashes.
        assert_eq!(
            fs::read(rel_dir.join("web/index.html")).expect("web index"),
            index_html
        );
        assert_eq!(
            fs::read(rel_dir.join("static/app/index.html")).expect("static index"),
            index_html
        );
        assert_eq!(
            fs::read(rel_dir.join("web/assets/index-abc123.js")).expect("web js"),
            asset_js
        );
        assert_eq!(
            fs::read(rel_dir.join("static/app/assets/index-def456.css")).expect("static css"),
            asset_css
        );
        let manifest_val: Value =
            serde_json::from_slice(&fs::read(&created.manifest_path).expect("manifest"))
                .expect("parse manifest");
        assert_eq!(
            manifest_val["frontend_lock_sha256"],
            json!(sha256_hex(frontend_lock_bytes))
        );
        assert_eq!(
            manifest_val["vendor_lock_sha256"],
            json!(sha256_hex(&vendor_lock_bytes))
        );

        let verified = verify_release_bundle(
            &created.release_dir,
            &created.authorization_path,
            &created.release_trust_path,
            TEST_NOW,
        )
        .expect("verify web dist bundle");
        assert_eq!(verified.release_id, "rel-dev25-001");
        assert_eq!(verified.static_index_sha256, sha256_hex(index_html));

        // Tampering any web/ asset must fail with DigestMismatch (exit 78).
        let web_js_path = rel_dir.join("web/assets/index-abc123.js");
        let mut tampered_js = fs::read(&web_js_path).expect("read web js");
        tampered_js.push(b'x');
        fs::write(&web_js_path, &tampered_js).expect("tamper web js");
        let err_web = verify_release_bundle(
            &created.release_dir,
            &created.authorization_path,
            &created.release_trust_path,
            TEST_NOW,
        )
        .unwrap_err();
        assert_eq!(err_web, ArtifactOpsError::DigestMismatch);
        assert_eq!(err_web.exit_code(), EXIT_CONFIG);
        fs::write(&web_js_path, asset_js).expect("restore web js");

        // Tampering any static/app/ asset must fail with DigestMismatch (exit 78).
        let static_css_path = rel_dir.join("static/app/assets/index-def456.css");
        let mut tampered_css = fs::read(&static_css_path).expect("read static css");
        tampered_css.push(b' ');
        fs::write(&static_css_path, &tampered_css).expect("tamper static css");
        let err_static = verify_release_bundle(
            &created.release_dir,
            &created.authorization_path,
            &created.release_trust_path,
            TEST_NOW,
        )
        .unwrap_err();
        assert_eq!(err_static, ArtifactOpsError::DigestMismatch);
        assert_eq!(err_static.exit_code(), EXIT_CONFIG);

        // Source maps (.map) anywhere in web_dist_dir must be rejected fail-closed (exit 78).
        write_file_creating_parents(&dist_dir.join("assets/index-abc123.js.map"), b"{}")
            .expect("write sourcemap");
        let err_map = create_signed_test_release_with_web_dist(
            &root.join("rel-dev25-map"),
            &bin_src,
            &dist_dir,
            &vendor_lock,
            &frontend_lock,
            "rel-dev25-002",
            "dep-dev25",
            "functional-test",
            1,
            &[],
            1,
            2,
            TEST_SEED,
            TEST_NOW,
        )
        .unwrap_err();
        assert_eq!(err_map, ArtifactOpsError::InvalidManifest);
        assert_eq!(err_map.exit_code(), EXIT_CONFIG);

        let _ = fs::remove_dir_all(&root);
    }
}

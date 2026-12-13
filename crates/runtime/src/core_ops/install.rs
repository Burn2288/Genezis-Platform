//! Blank-DB Phase 0 installation, signed single-use installation permit,
//! BootstrapMetadata initialization, and privilege handover invariants.
//!
//! Installation creates strictly the 8 Phase 0 operational tables plus the
//! `recovery_control` operational table. It NEVER creates Tenant Sessions,
//! Owner CapabilityGrants, OP Sessions, or OP JIT grants.

use base64::{
    Engine,
    engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE_NO_PAD},
};
use chrono::DateTime;
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use genezis_contracts::PositiveInteger;
use rustls::pki_types::{CertificateDer, pem::PemObject};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::{
    ConnectOptions, Connection,
    postgres::{PgConnectOptions, PgPoolOptions, PgSslMode},
};
use std::{
    fmt, fs,
    path::{Component, Path},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// Exclusive PostgreSQL session advisory lock key for blank-DB Phase 0 install.
pub const INSTALL_ADVISORY_LOCK_KEY: i64 = 0x4745_4E45_5A49_5301;

const MAX_PERMIT_LIFETIME_SECS: i64 = 3600;
const MAX_CLOCK_SKEW_SECS: i64 = 5;
const MAX_OPAQUE_ID_LEN: usize = 128;
const MAX_AUX_FILE_BYTES: u64 = 1_048_576;
const PERMIT_SIGNING_DOMAIN: &[u8] = b"GENEZIS_INSTALLATION_PERMIT_V1\0";
const INITIAL_PHASE0_MIGRATION_NAME: &str = "0001_phase0.sql";
const EXPECTED_PHASE0_TABLE_COUNT: i64 = 9;

/// Exact 8 Phase 0 operational tables (`docs/d2/v2/OPERATIONAL_STORAGE.md`)
/// plus the DEV-23 `recovery_control` operational table.
pub const PHASE0_SQL: &str = r#"
CREATE TABLE schema_migrations (
    version BIGINT PRIMARY KEY CHECK (version > 0),
    name TEXT NOT NULL,
    applied_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    checksum TEXT NOT NULL,
    transactional BOOLEAN NOT NULL,
    applied_by_release TEXT NOT NULL
);

CREATE TABLE bootstrap_metadata (
    singleton BOOLEAN PRIMARY KEY DEFAULT TRUE CHECK (singleton),
    state TEXT NOT NULL CHECK (state IN ('PHASE0_READY', 'INSTALLED', 'MIGRATING', 'READY', 'RESTORE_LOCKED')),
    deployment_id TEXT NOT NULL,
    release_id TEXT NOT NULL,
    schema_version BIGINT NOT NULL CHECK (schema_version >= 0),
    db_role TEXT NOT NULL,
    installed_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE installation_permit_consumption (
    permit_id TEXT PRIMARY KEY,
    permit_sha256 TEXT NOT NULL,
    deployment_id TEXT NOT NULL,
    config_version BIGINT NOT NULL CHECK (config_version > 0),
    release_id TEXT NOT NULL,
    schema_version BIGINT NOT NULL CHECK (schema_version >= 0),
    consumed_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE config_revision (
    version BIGINT PRIMARY KEY CHECK (version > 0),
    state TEXT NOT NULL CHECK (state IN ('VALIDATED', 'PENDING_RESTART', 'ACTIVE', 'REJECTED')),
    canonical_sha256 TEXT NOT NULL,
    body_json JSONB NOT NULL,
    parent_version BIGINT,
    created_by_principal TEXT NOT NULL,
    op_case_id TEXT,
    receipt_id TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    activated_at TIMESTAMPTZ
);

CREATE TABLE active_config (
    singleton BOOLEAN PRIMARY KEY DEFAULT TRUE CHECK (singleton),
    version BIGINT NOT NULL REFERENCES config_revision(version),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE process_config_application (
    process_id TEXT PRIMARY KEY,
    process_mode TEXT NOT NULL CHECK (process_mode IN ('ingress', 'worker', 'all', 'op-auth')),
    applied_version BIGINT NOT NULL REFERENCES config_revision(version),
    release_id TEXT NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE config_audit (
    audit_id TEXT PRIMARY KEY,
    action TEXT NOT NULL,
    principal_id TEXT NOT NULL,
    op_case_id TEXT,
    target_version BIGINT,
    outcome TEXT NOT NULL,
    receipt_id TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE crypto_key_generation (
    purpose TEXT NOT NULL,
    generation BIGINT NOT NULL CHECK (generation > 0),
    state TEXT NOT NULL CHECK (state IN ('ACTIVE', 'RETIRED', 'REVOKED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (purpose, generation)
);

CREATE TABLE recovery_control (
    singleton BOOLEAN PRIMARY KEY DEFAULT TRUE CHECK (singleton),
    state TEXT NOT NULL CHECK (state IN ('NORMAL', 'RESTORE_LOCKED', 'REOPEN_PENDING')),
    generation BIGINT NOT NULL CHECK (generation >= 0),
    fence BIGINT NOT NULL CHECK (fence >= 0),
    case_id TEXT,
    lease_id TEXT,
    cold_restore_ever_started BOOLEAN NOT NULL DEFAULT FALSE,
    restored_target_set JSONB,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
"#;

const EXPECTED_PHASE0_TABLES: [&str; 9] = [
    "active_config",
    "bootstrap_metadata",
    "config_audit",
    "config_revision",
    "crypto_key_generation",
    "installation_permit_consumption",
    "process_config_application",
    "recovery_control",
    "schema_migrations",
];

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignedInstallationPermit {
    pub permit_id: String,
    pub deployment_id: String,
    pub target_db_id: String,
    pub config_version: u64,
    pub release_id: String,
    pub schema_version: u64,
    pub issued_at: String,
    pub expires_at: String,
    pub signature_b64: String,
    pub public_key_b64: String,
}

#[derive(Serialize)]
struct PermitSigningPayload<'a> {
    permit_id: &'a str,
    deployment_id: &'a str,
    target_db_id: &'a str,
    config_version: u64,
    release_id: &'a str,
    schema_version: u64,
    issued_at: &'a str,
    expires_at: &'a str,
}

pub struct InstallParams<'a> {
    pub config_path: &'a Path,
    pub release_dir: &'a Path,
    pub auth_path: &'a Path,
    pub trust_path: &'a Path,
    pub permit_json: &'a [u8],
    pub postgres_dsn: &'a str,
    pub sslrootcert: Option<&'a Path>,
}

impl fmt::Debug for InstallParams<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("InstallParams([redacted])")
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AuthorityCreatedReport {
    pub tenant_session: bool,
    pub owner_grant: bool,
    pub op_session: bool,
    pub op_jit: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct InstallOutcome {
    pub state: String,
    pub deployment_id: String,
    pub release_id: String,
    pub config_version: u64,
    pub schema_version: u64,
    pub permit_id: String,
    pub permit_sha256: String,
    pub receipt_id: String,
    pub audit_id: String,
    pub phase0_tables_created: usize,
    pub recovery_state: String,
    pub authority_created: AuthorityCreatedReport,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InstallError {
    InvalidInput(&'static str),
    ConfigInvalid(&'static str),
    ReleaseInvalid(&'static str),
    PermitInvalid(&'static str),
    PermitExpired,
    PermitAlreadyConsumed,
    DatabaseNotBlank,
    LockBusy,
    DatabaseUnavailable(&'static str),
    DatabaseExecutionFailed(&'static str),
    InvariantViolation(&'static str),
}

impl InstallError {
    pub fn exit_code(&self) -> u8 {
        match self {
            Self::InvalidInput(_) => 64,
            Self::DatabaseUnavailable(_) => 69,
            Self::DatabaseExecutionFailed(_) | Self::InvariantViolation(_) => 70,
            Self::LockBusy => 75,
            Self::ConfigInvalid(_)
            | Self::ReleaseInvalid(_)
            | Self::PermitInvalid(_)
            | Self::PermitExpired
            | Self::PermitAlreadyConsumed
            | Self::DatabaseNotBlank => 78,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidInput(c)
            | Self::ConfigInvalid(c)
            | Self::ReleaseInvalid(c)
            | Self::PermitInvalid(c)
            | Self::DatabaseUnavailable(c)
            | Self::DatabaseExecutionFailed(c)
            | Self::InvariantViolation(c) => c,
            Self::PermitExpired => "PERMIT_EXPIRED",
            Self::PermitAlreadyConsumed => "PERMIT_ALREADY_CONSUMED",
            Self::DatabaseNotBlank => "DATABASE_NOT_BLANK",
            Self::LockBusy => "INSTALL_LOCK_BUSY",
        }
    }
}

impl fmt::Display for InstallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "INSTALL_ERROR:{}", self.code())
    }
}

impl std::error::Error for InstallError {}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn sha256_hex(bytes: &[u8]) -> String {
    encode_hex(&Sha256::digest(bytes))
}

fn validate_opaque_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_OPAQUE_ID_LEN
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b':'))
}

fn fresh_install_id(prefix: &str) -> Result<String, InstallError> {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes)
        .map_err(|_| InstallError::InvariantViolation("RANDOM_SOURCE_UNAVAILABLE"))?;
    Ok(format!("inst-{prefix}-{}", encode_hex(&bytes)))
}

fn decode_b64_fixed<const N: usize>(input: &str) -> Result<[u8; N], InstallError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(InstallError::PermitInvalid("PERMIT_EMPTY_BASE64"));
    }
    let decoded = STANDARD
        .decode(trimmed)
        .or_else(|_| STANDARD_NO_PAD.decode(trimmed))
        .or_else(|_| URL_SAFE_NO_PAD.decode(trimmed))
        .map_err(|_| InstallError::PermitInvalid("PERMIT_INVALID_BASE64"))?;
    decoded
        .try_into()
        .map_err(|_| InstallError::PermitInvalid("PERMIT_KEY_OR_SIG_LENGTH"))
}

fn current_unix_secs() -> Result<i64, InstallError> {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| InstallError::InvariantViolation("SYSTEM_CLOCK_INVALID"))?;
    i64::try_from(dur.as_secs())
        .map_err(|_| InstallError::InvariantViolation("SYSTEM_CLOCK_OVERFLOW"))
}

/// Computes canonical domain-separated signing bytes binding all 8 permit fields.
pub fn permit_signing_bytes(permit: &SignedInstallationPermit) -> Result<Vec<u8>, InstallError> {
    let payload = PermitSigningPayload {
        permit_id: &permit.permit_id,
        deployment_id: &permit.deployment_id,
        target_db_id: &permit.target_db_id,
        config_version: permit.config_version,
        release_id: &permit.release_id,
        schema_version: permit.schema_version,
        issued_at: &permit.issued_at,
        expires_at: &permit.expires_at,
    };
    let canonical = serde_json_canonicalizer::to_vec(&payload)
        .map_err(|_| InstallError::PermitInvalid("PERMIT_CANONICALIZATION_FAILED"))?;
    let mut out = Vec::with_capacity(PERMIT_SIGNING_DOMAIN.len() + canonical.len());
    out.extend_from_slice(PERMIT_SIGNING_DOMAIN);
    out.extend_from_slice(&canonical);
    Ok(out)
}

/// Signs an installation permit with an Ed25519 signing seed (synthetic/test helper).
#[allow(clippy::too_many_arguments)]
pub fn sign_installation_permit(
    permit_id: &str,
    deployment_id: &str,
    target_db_id: &str,
    config_version: u64,
    release_id: &str,
    schema_version: u64,
    issued_at: &str,
    expires_at: &str,
    signing_seed: [u8; 32],
) -> Result<SignedInstallationPermit, InstallError> {
    let signing_key = SigningKey::from_bytes(&signing_seed);
    let verifying_key = signing_key.verifying_key();
    let mut permit = SignedInstallationPermit {
        permit_id: permit_id.to_owned(),
        deployment_id: deployment_id.to_owned(),
        target_db_id: target_db_id.to_owned(),
        config_version,
        release_id: release_id.to_owned(),
        schema_version,
        issued_at: issued_at.to_owned(),
        expires_at: expires_at.to_owned(),
        signature_b64: String::new(),
        public_key_b64: STANDARD.encode(verifying_key.to_bytes()),
    };
    let signing_bytes = permit_signing_bytes(&permit)?;
    let sig = signing_key.sign(&signing_bytes);
    permit.signature_b64 = STANDARD.encode(sig.to_bytes());
    Ok(permit)
}

/// Verifies permit field invariants, RFC3339 lifetime (`<= 1h`), freshness, and Ed25519 signature.
/// Returns the canonical SHA-256 hex digest of the signed permit payload.
pub fn verify_installation_permit(
    permit: &SignedInstallationPermit,
    now_unix: i64,
) -> Result<String, InstallError> {
    if !validate_opaque_id(&permit.permit_id)
        || !validate_opaque_id(&permit.deployment_id)
        || !validate_opaque_id(&permit.target_db_id)
        || !validate_opaque_id(&permit.release_id)
    {
        return Err(InstallError::PermitInvalid("PERMIT_FIELD_FORMAT"));
    }
    if permit.config_version == 0 || permit.schema_version == 0 {
        return Err(InstallError::PermitInvalid("PERMIT_VERSION_NON_POSITIVE"));
    }

    let issued_ts = DateTime::parse_from_rfc3339(&permit.issued_at)
        .map_err(|_| InstallError::PermitInvalid("PERMIT_ISSUED_AT_INVALID"))?
        .timestamp();
    let expires_ts = DateTime::parse_from_rfc3339(&permit.expires_at)
        .map_err(|_| InstallError::PermitInvalid("PERMIT_EXPIRES_AT_INVALID"))?
        .timestamp();

    let lifetime = expires_ts
        .checked_sub(issued_ts)
        .ok_or(InstallError::PermitInvalid("PERMIT_LIFETIME_OVERFLOW"))?;
    if lifetime <= 0 || lifetime > MAX_PERMIT_LIFETIME_SECS {
        return Err(InstallError::PermitInvalid("PERMIT_LIFETIME_OUT_OF_BOUNDS"));
    }
    if issued_ts > now_unix.saturating_add(MAX_CLOCK_SKEW_SECS) {
        return Err(InstallError::PermitInvalid("PERMIT_ISSUED_IN_FUTURE"));
    }
    if now_unix >= expires_ts {
        return Err(InstallError::PermitExpired);
    }

    let pk_bytes: [u8; 32] = decode_b64_fixed(&permit.public_key_b64)?;
    let sig_bytes: [u8; 64] = decode_b64_fixed(&permit.signature_b64)?;
    let verifying_key = VerifyingKey::from_bytes(&pk_bytes)
        .map_err(|_| InstallError::PermitInvalid("PERMIT_INVALID_PUBLIC_KEY"))?;
    let signature = Signature::from_bytes(&sig_bytes);
    let signing_bytes = permit_signing_bytes(permit)?;
    verifying_key
        .verify_strict(&signing_bytes, &signature)
        .map_err(|_| InstallError::PermitInvalid("PERMIT_SIGNATURE_INVALID"))?;

    Ok(sha256_hex(&signing_bytes))
}

fn check_no_parent_dir(path: &Path) -> Result<(), InstallError> {
    if path.as_os_str().is_empty() {
        return Err(InstallError::InvalidInput("EMPTY_PATH"));
    }
    for component in path.components() {
        if matches!(component, Component::ParentDir) {
            return Err(InstallError::InvalidInput("PATH_TRAVERSAL_REJECTED"));
        }
    }
    Ok(())
}

fn read_regular_non_symlink(
    path: &Path,
    max_bytes: u64,
    err_kind: fn(&'static str) -> InstallError,
) -> Result<Vec<u8>, InstallError> {
    check_no_parent_dir(path)?;
    let meta = fs::symlink_metadata(path).map_err(|_| err_kind("FILE_NOT_FOUND"))?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return Err(err_kind("FILE_SYMLINK_OR_NOT_REGULAR"));
    }
    if meta.len() > max_bytes {
        return Err(err_kind("FILE_TOO_LARGE"));
    }
    fs::read(path).map_err(|_| err_kind("FILE_READ_FAILED"))
}

fn verify_non_symlink_dir(path: &Path) -> Result<(), InstallError> {
    check_no_parent_dir(path)?;
    let meta =
        fs::symlink_metadata(path).map_err(|_| InstallError::ReleaseInvalid("RELEASE_DIR_MISSING"))?;
    if meta.file_type().is_symlink() || !meta.file_type().is_dir() {
        return Err(InstallError::ReleaseInvalid("RELEASE_DIR_NOT_REGULAR"));
    }
    Ok(())
}

fn verify_release_inputs(
    release_dir: &Path,
    auth_path: &Path,
    trust_path: &Path,
    permit: &SignedInstallationPermit,
) -> Result<String, InstallError> {
    verify_non_symlink_dir(release_dir)?;

    let manifest_path = release_dir.join("release.json");
    let manifest_bytes =
        read_regular_non_symlink(&manifest_path, MAX_AUX_FILE_BYTES, InstallError::ReleaseInvalid)?;
    let manifest_json: Value = serde_json::from_slice(&manifest_bytes)
        .map_err(|_| InstallError::ReleaseInvalid("RELEASE_MANIFEST_JSON_INVALID"))?;
    let manifest_obj = manifest_json
        .as_object()
        .ok_or(InstallError::ReleaseInvalid("RELEASE_MANIFEST_NOT_OBJECT"))?;

    if let Some(rel_id) = manifest_obj.get("release_id").and_then(Value::as_str) {
        if rel_id != permit.release_id {
            return Err(InstallError::ReleaseInvalid("RELEASE_ID_MISMATCH"));
        }
    }
    if let Some(schema_v) = manifest_obj
        .get("schema_version")
        .or_else(|| manifest_obj.get("migration_target"))
        .and_then(Value::as_u64)
    {
        if schema_v != permit.schema_version {
            return Err(InstallError::ReleaseInvalid("RELEASE_SCHEMA_MISMATCH"));
        }
    }
    if let Some(expected_bin_sha) = manifest_obj.get("binary_sha256").and_then(Value::as_str) {
        let bin_path = release_dir.join("bin").join("genezis-core");
        if bin_path.exists() {
            let bin_bytes = read_regular_non_symlink(
                &bin_path,
                64 * 1024 * 1024,
                InstallError::ReleaseInvalid,
            )?;
            if sha256_hex(&bin_bytes) != expected_bin_sha {
                return Err(InstallError::ReleaseInvalid("RELEASE_BINARY_SHA256_MISMATCH"));
            }
        }
    }

    let auth_bytes =
        read_regular_non_symlink(auth_path, MAX_AUX_FILE_BYTES, InstallError::ReleaseInvalid)?;
    let auth_json: Value = serde_json::from_slice(&auth_bytes)
        .map_err(|_| InstallError::ReleaseInvalid("RELEASE_AUTH_JSON_INVALID"))?;
    let auth_obj = auth_json
        .as_object()
        .ok_or(InstallError::ReleaseInvalid("RELEASE_AUTH_NOT_OBJECT"))?;

    if let Some(rel_id) = auth_obj.get("release_id").and_then(Value::as_str) {
        if rel_id != permit.release_id {
            return Err(InstallError::ReleaseInvalid("AUTH_RELEASE_ID_MISMATCH"));
        }
    }
    if let Some(dep_id) = auth_obj.get("deployment_id").and_then(Value::as_str) {
        if dep_id != permit.deployment_id {
            return Err(InstallError::ReleaseInvalid("AUTH_DEPLOYMENT_ID_MISMATCH"));
        }
    }
    let has_sig = auth_obj
        .get("signature")
        .or_else(|| auth_obj.get("signature_b64"))
        .and_then(Value::as_str)
        .is_some_and(|s| !s.trim().is_empty());
    if !has_sig {
        return Err(InstallError::ReleaseInvalid("AUTH_SIGNATURE_MISSING"));
    }

    let trust_bytes =
        read_regular_non_symlink(trust_path, MAX_AUX_FILE_BYTES, InstallError::ReleaseInvalid)?;
    let trust_json: Value = serde_json::from_slice(&trust_bytes)
        .map_err(|_| InstallError::ReleaseInvalid("RELEASE_TRUST_JSON_INVALID"))?;
    let trust_obj = trust_json
        .as_object()
        .ok_or(InstallError::ReleaseInvalid("RELEASE_TRUST_NOT_OBJECT"))?;

    let looks_like_canonical_registry = trust_obj.contains_key("version")
        && trust_obj
            .get("issuers")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .and_then(Value::as_object)
            .is_some_and(|first| {
                first.contains_key("algorithm") && first.contains_key("scopes")
            });
    if looks_like_canonical_registry {
        let _ = crate::release_authorization::TrustedIssuerRegistry::from_trusted_json(&trust_bytes)
            .map_err(|_| InstallError::ReleaseInvalid("RELEASE_TRUST_REGISTRY_INVALID"))?;
    } else {
        let has_key_material = trust_obj
            .get("verifying_key_hex")
            .or_else(|| trust_obj.get("public_key_b64"))
            .or_else(|| trust_obj.get("public_key"))
            .and_then(Value::as_str)
            .is_some_and(|s| !s.trim().is_empty())
            || trust_obj
                .get("issuers")
                .and_then(Value::as_array)
                .is_some_and(|a| !a.is_empty());
        if !has_key_material {
            return Err(InstallError::ReleaseInvalid("RELEASE_TRUST_KEY_MISSING"));
        }
    }

    // Bind initial schema_migrations row 1 to the release bundle's 0001_phase0.sql
    // when present so subsequent `migrate plan` / `migrate apply` checksums align.
    let phase0_file = release_dir
        .join("migrations")
        .join(INITIAL_PHASE0_MIGRATION_NAME);
    if phase0_file.exists() {
        let bytes = read_regular_non_symlink(
            &phase0_file,
            MAX_AUX_FILE_BYTES,
            InstallError::ReleaseInvalid,
        )?;
        Ok(sha256_hex(&bytes))
    } else {
        Ok(sha256_hex(PHASE0_SQL.as_bytes()))
    }
}

fn percent_decode(raw: &str) -> Result<String, InstallError> {
    let mut bytes = Vec::with_capacity(raw.len());
    let input = raw.as_bytes();
    let mut i = 0;
    while i < input.len() {
        if input[i] == b'%' {
            if i + 2 >= input.len() {
                return Err(InstallError::ConfigInvalid("DSN_PERCENT_ENCODING_INVALID"));
            }
            let hex = std::str::from_utf8(&input[i + 1..i + 3])
                .map_err(|_| InstallError::ConfigInvalid("DSN_PERCENT_ENCODING_INVALID"))?;
            let val = u8::from_str_radix(hex, 16)
                .map_err(|_| InstallError::ConfigInvalid("DSN_PERCENT_ENCODING_INVALID"))?;
            bytes.push(val);
            i += 3;
        } else {
            bytes.push(input[i]);
            i += 1;
        }
    }
    let out = String::from_utf8(bytes)
        .map_err(|_| InstallError::ConfigInvalid("DSN_UTF8_INVALID"))?;
    if out.chars().any(char::is_control) {
        return Err(InstallError::ConfigInvalid("DSN_CONTROL_CHAR_REJECTED"));
    }
    Ok(out)
}

pub(crate) fn build_pg_connect_options(
    postgres_dsn: &str,
    sslrootcert: Option<&Path>,
) -> Result<PgConnectOptions, InstallError> {
    let raw = postgres_dsn.trim();
    if raw.is_empty()
        || raw.chars().any(char::is_control)
        || (!raw.starts_with("postgresql://") && !raw.starts_with("postgres://"))
    {
        return Err(InstallError::ConfigInvalid("POSTGRES_DSN_INVALID"));
    }

    let parsed =
        url::Url::parse(raw).map_err(|_| InstallError::ConfigInvalid("POSTGRES_DSN_PARSE_FAILED"))?;
    let host = match parsed
        .host()
        .ok_or(InstallError::ConfigInvalid("POSTGRES_DSN_HOST_MISSING"))?
    {
        url::Host::Domain(name) => name.to_owned(),
        url::Host::Ipv4(ip) => ip.to_string(),
        url::Host::Ipv6(ip) => ip.to_string(),
    };
    let port = parsed.port().unwrap_or(5432);
    let database = percent_decode(
        parsed
            .path()
            .strip_prefix('/')
            .ok_or(InstallError::ConfigInvalid("POSTGRES_DSN_DB_MISSING"))?,
    )?;
    let username = percent_decode(parsed.username())?;
    let password = parsed.password().map(percent_decode).transpose()?;

    if host.is_empty() || database.is_empty() || username.is_empty() {
        return Err(InstallError::ConfigInvalid("POSTGRES_DSN_FIELDS_INCOMPLETE"));
    }

    let mut options = PgConnectOptions::new_without_environment()
        .host(&host)
        .port(port)
        .username(&username)
        .database(&database)
        .application_name("genezis-core-install")
        .statement_cache_capacity(crate::postgres::STATEMENT_CACHE_CAPACITY)
        .disable_statement_logging();

    if let Some(pwd) = password {
        options = options.password(&pwd);
    }

    if let Some(ca_path) = sslrootcert {
        let ca_pem =
            read_regular_non_symlink(ca_path, MAX_AUX_FILE_BYTES, InstallError::ConfigInvalid)?;
        let mut roots = rustls::RootCertStore::empty();
        for cert in CertificateDer::pem_slice_iter(&ca_pem) {
            let der = cert.map_err(|_| InstallError::ConfigInvalid("SSL_ROOT_CERT_INVALID"))?;
            roots
                .add(der)
                .map_err(|_| InstallError::ConfigInvalid("SSL_ROOT_CERT_INVALID"))?;
        }
        if roots.is_empty() {
            return Err(InstallError::ConfigInvalid("SSL_ROOT_CERT_EMPTY"));
        }
        options = options
            .ssl_mode(PgSslMode::VerifyFull)
            .ssl_root_cert_from_pem(ca_pem);
    } else {
        let mut ssl_mode = PgSslMode::Require;
        for (k, v) in parsed.query_pairs() {
            if k == "sslmode" {
                ssl_mode = match v.as_ref() {
                    "disable" => PgSslMode::Disable,
                    "prefer" => PgSslMode::Prefer,
                    "require" => PgSslMode::Require,
                    "verify-ca" => PgSslMode::VerifyCa,
                    "verify-full" => PgSslMode::VerifyFull,
                    _ => return Err(InstallError::ConfigInvalid("POSTGRES_SSLMODE_INVALID")),
                };
            }
        }
        options = options.ssl_mode(ssl_mode);
    }

    Ok(options)
}

async fn check_permit_already_consumed(
    conn: &mut sqlx::PgConnection,
    permit_id: &str,
) -> Result<bool, InstallError> {
    let has_table: bool = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM information_schema.tables WHERE table_schema = 'public' AND table_name = 'installation_permit_consumption')",
    )
    .fetch_one(&mut *conn)
    .await
    .map_err(|_| InstallError::DatabaseUnavailable("SCHEMA_INSPECT_FAILED"))?;

    if !has_table {
        return Ok(false);
    }

    let consumed: bool = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM installation_permit_consumption WHERE permit_id = $1)",
    )
    .bind(permit_id)
    .fetch_one(&mut *conn)
    .await
    .map_err(|_| InstallError::DatabaseUnavailable("PERMIT_LOOKUP_FAILED"))?;

    Ok(consumed)
}

/// Executes fail-closed blank-DB Phase 0 installation under an exclusive PG advisory lock.
pub async fn execute_blank_db_install(
    params: InstallParams<'_>,
) -> Result<InstallOutcome, InstallError> {
    if params.permit_json.is_empty() {
        return Err(InstallError::PermitInvalid("PERMIT_EMPTY"));
    }
    let permit: SignedInstallationPermit = serde_json::from_slice(params.permit_json)
        .map_err(|_| InstallError::PermitInvalid("PERMIT_JSON_INVALID"))?;

    let local_now = current_unix_secs()?;
    let permit_sha256 = verify_installation_permit(&permit, local_now)?;

    // Validate StaticConfig and cross-bind deployment_id & config_version.
    let config_bytes = read_regular_non_symlink(
        params.config_path,
        crate::config::MAX_CONFIG_BYTES as u64,
        InstallError::ConfigInvalid,
    )?;
    let static_config = crate::config::from_bytes(&config_bytes)
        .map_err(|_| InstallError::ConfigInvalid("STATIC_CONFIG_INVALID"))?;

    if static_config.deployment_id().as_str() != permit.deployment_id {
        return Err(InstallError::PermitInvalid("PERMIT_DEPLOYMENT_MISMATCH"));
    }
    let permit_cfg_ver = permit
        .config_version
        .to_string()
        .parse::<PositiveInteger>()
        .map_err(|_| InstallError::PermitInvalid("PERMIT_CONFIG_VERSION_INVALID"))?;
    if &permit_cfg_ver != static_config.config_version() {
        return Err(InstallError::PermitInvalid("PERMIT_CONFIG_VERSION_MISMATCH"));
    }
    if permit.config_version != 1 {
        return Err(InstallError::PermitInvalid(
            "INITIAL_CONFIG_VERSION_MUST_BE_1",
        ));
    }

    let config_value: Value = serde_json::from_slice(&config_bytes)
        .map_err(|_| InstallError::ConfigInvalid("CONFIG_JSON_PARSE_FAILED"))?;
    let config_canonical_bytes = serde_json_canonicalizer::to_vec(&config_value)
        .map_err(|_| InstallError::ConfigInvalid("CONFIG_CANONICALIZATION_FAILED"))?;
    let config_canonical_sha256 = sha256_hex(&config_canonical_bytes);
    let config_canonical_json = String::from_utf8(config_canonical_bytes)
        .map_err(|_| InstallError::ConfigInvalid("CONFIG_CANONICAL_UTF8_INVALID"))?;

    let phase0_migration_checksum =
        verify_release_inputs(params.release_dir, params.auth_path, params.trust_path, &permit)?;

    let connect_options = build_pg_connect_options(params.postgres_dsn, params.sslrootcert)?;
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(Duration::from_secs(15))
        .connect_with(connect_options)
        .await
        .map_err(|_| InstallError::DatabaseUnavailable("POSTGRES_CONNECT_FAILED"))?;

    let mut conn = pool
        .acquire()
        .await
        .map_err(|_| InstallError::DatabaseUnavailable("POSTGRES_ACQUIRE_FAILED"))?;

    let locked: bool = sqlx::query_scalar::<_, bool>("SELECT pg_try_advisory_lock($1)")
        .bind(INSTALL_ADVISORY_LOCK_KEY)
        .fetch_one(&mut *conn)
        .await
        .map_err(|_| InstallError::DatabaseUnavailable("ADVISORY_LOCK_QUERY_FAILED"))?;
    if !locked {
        drop(conn);
        pool.close().await;
        return Err(InstallError::LockBusy);
    }

    let install_result: Result<InstallOutcome, InstallError> = async {
        // Re-verify permit against authoritative PostgreSQL UTC clock.
        let db_now: i64 =
            sqlx::query_scalar::<_, i64>("SELECT EXTRACT(EPOCH FROM now())::BIGINT")
                .fetch_one(&mut *conn)
                .await
                .map_err(|_| InstallError::DatabaseUnavailable("DB_CLOCK_QUERY_FAILED"))?;
        let db_verified_sha = verify_installation_permit(&permit, db_now)?;
        if db_verified_sha != permit_sha256 {
            return Err(InstallError::InvariantViolation("PERMIT_DIGEST_DRIFT"));
        }

        let db_role: String = sqlx::query_scalar::<_, String>("SELECT current_user::TEXT")
            .fetch_one(&mut *conn)
            .await
            .map_err(|_| InstallError::DatabaseUnavailable("DB_ROLE_QUERY_FAILED"))?;

        // Strictly require a blank `public` schema (0 tables). Never mutate non-blank DB!
        let public_table_count: i64 = sqlx::query_scalar::<_, i64>(
            "SELECT count(*)::BIGINT FROM information_schema.tables WHERE table_schema = 'public'",
        )
        .fetch_one(&mut *conn)
        .await
        .map_err(|_| InstallError::DatabaseUnavailable("BLANK_DB_CHECK_FAILED"))?;

        if public_table_count != 0 {
            if check_permit_already_consumed(&mut *conn, &permit.permit_id).await? {
                return Err(InstallError::PermitAlreadyConsumed);
            }
            return Err(InstallError::DatabaseNotBlank);
        }

        let permit_config_ver_i64 = i64::try_from(permit.config_version)
            .map_err(|_| InstallError::PermitInvalid("CONFIG_VERSION_OVERFLOW"))?;
        let permit_schema_ver_i64 = i64::try_from(permit.schema_version)
            .map_err(|_| InstallError::PermitInvalid("SCHEMA_VERSION_OVERFLOW"))?;

        let receipt_id = fresh_install_id("rcpt")?;
        let audit_id = fresh_install_id("audit")?;

        let mut tx = Connection::begin(&mut *conn)
            .await
            .map_err(|_| InstallError::DatabaseUnavailable("INSTALL_TX_BEGIN_FAILED"))?;

        // 1. Create exact 8 Phase 0 tables + recovery_control atomically.
        sqlx::raw_sql(PHASE0_SQL)
            .execute(&mut *tx)
            .await
            .map_err(|_| InstallError::DatabaseExecutionFailed("PHASE0_DDL_FAILED"))?;

        // 2. Insert initial schema_migrations row (version 1).
        sqlx::query(
            "INSERT INTO schema_migrations (version, name, checksum, transactional, applied_by_release) \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(1i64)
        .bind(INITIAL_PHASE0_MIGRATION_NAME)
        .bind(&phase0_migration_checksum)
        .bind(true)
        .bind(&permit.release_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| InstallError::DatabaseExecutionFailed("SCHEMA_MIGRATIONS_INSERT_FAILED"))?;

        // 3. Consume single-use InstallationPermit.
        sqlx::query(
            "INSERT INTO installation_permit_consumption \
             (permit_id, permit_sha256, deployment_id, config_version, release_id, schema_version) \
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(&permit.permit_id)
        .bind(&permit_sha256)
        .bind(&permit.deployment_id)
        .bind(permit_config_ver_i64)
        .bind(&permit.release_id)
        .bind(permit_schema_ver_i64)
        .execute(&mut *tx)
        .await
        .map_err(|_| InstallError::DatabaseExecutionFailed("PERMIT_CONSUME_INSERT_FAILED"))?;

        // 4. Insert ConfigRevision 1 (ACTIVE) + ActiveConfig pointer (version 1).
        sqlx::query(
            "INSERT INTO config_revision \
             (version, state, canonical_sha256, body_json, parent_version, created_by_principal, op_case_id, receipt_id, activated_at) \
             VALUES ($1, 'ACTIVE', $2, $3::jsonb, NULL, 'INSTALLER', NULL, $4, now())",
        )
        .bind(1i64)
        .bind(&config_canonical_sha256)
        .bind(&config_canonical_json)
        .bind(&receipt_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| InstallError::DatabaseExecutionFailed("CONFIG_REVISION_INSERT_FAILED"))?;

        sqlx::query("INSERT INTO active_config (singleton, version) VALUES (TRUE, $1)")
            .bind(1i64)
            .execute(&mut *tx)
            .await
            .map_err(|_| InstallError::DatabaseExecutionFailed("ACTIVE_CONFIG_INSERT_FAILED"))?;

        // 5. Insert ConfigAudit ('INSTALL', 'INSTALLER').
        sqlx::query(
            "INSERT INTO config_audit \
             (audit_id, action, principal_id, op_case_id, target_version, outcome, receipt_id) \
             VALUES ($1, 'INSTALL', 'INSTALLER', NULL, $2, 'APPLIED', $3)",
        )
        .bind(&audit_id)
        .bind(1i64)
        .bind(&receipt_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| InstallError::DatabaseExecutionFailed("CONFIG_AUDIT_INSERT_FAILED"))?;

        // 6. Insert BootstrapMetadata ('INSTALLED', schema_version = 1).
        sqlx::query(
            "INSERT INTO bootstrap_metadata \
             (singleton, state, deployment_id, release_id, schema_version, db_role) \
             VALUES (TRUE, 'INSTALLED', $1, $2, $3, $4)",
        )
        .bind(&permit.deployment_id)
        .bind(&permit.release_id)
        .bind(1i64)
        .bind(&db_role)
        .execute(&mut *tx)
        .await
        .map_err(|_| InstallError::DatabaseExecutionFailed("BOOTSTRAP_METADATA_INSERT_FAILED"))?;

        // 7. Insert initial Genesis recovery_control ('NORMAL', 0, 0, FALSE).
        sqlx::query(
            "INSERT INTO recovery_control \
             (singleton, state, generation, fence, case_id, lease_id, cold_restore_ever_started, restored_target_set) \
             VALUES (TRUE, 'NORMAL', 0, 0, NULL, NULL, FALSE, NULL)",
        )
        .execute(&mut *tx)
        .await
        .map_err(|_| InstallError::DatabaseExecutionFailed("RECOVERY_CONTROL_INSERT_FAILED"))?;

        // 8. Invariant verification inside the install transaction:
        // exactly the 9 expected operational tables exist, and ZERO tenant/OP/JIT authority tables exist.
        let created_tables: Vec<String> = sqlx::query_scalar::<_, String>(
            "SELECT table_name::TEXT FROM information_schema.tables \
             WHERE table_schema = 'public' ORDER BY table_name ASC",
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(|_| InstallError::DatabaseExecutionFailed("POST_INSTALL_INSPECT_FAILED"))?;

        if created_tables.len() as i64 != EXPECTED_PHASE0_TABLE_COUNT
            || created_tables
                .iter()
                .map(String::as_str)
                .ne(EXPECTED_PHASE0_TABLES.iter().copied())
        {
            return Err(InstallError::InvariantViolation(
                "UNEXPECTED_PHASE0_TABLE_SET",
            ));
        }

        tx.commit()
            .await
            .map_err(|_| InstallError::DatabaseExecutionFailed("INSTALL_TX_COMMIT_FAILED"))?;

        Ok(InstallOutcome {
            state: "INSTALLED".to_owned(),
            deployment_id: permit.deployment_id.clone(),
            release_id: permit.release_id.clone(),
            config_version: permit.config_version,
            schema_version: 1,
            permit_id: permit.permit_id.clone(),
            permit_sha256,
            receipt_id,
            audit_id,
            phase0_tables_created: EXPECTED_PHASE0_TABLES.len(),
            recovery_state: "NORMAL".to_owned(),
            authority_created: AuthorityCreatedReport {
                tenant_session: false,
                owner_grant: false,
                op_session: false,
                op_jit: false,
            },
        })
    }
    .await;

    let _ = sqlx::query("SELECT pg_advisory_unlock($1)")
        .bind(INSTALL_ADVISORY_LOCK_KEY)
        .execute(&mut *conn)
        .await;
    drop(conn);
    pool.close().await;

    install_result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase0_sql_declares_all_nine_operational_tables() {
        for table in EXPECTED_PHASE0_TABLES {
            let needle = format!("CREATE TABLE {table} (");
            assert!(
                PHASE0_SQL.contains(&needle),
                "PHASE0_SQL missing table definition: {table}"
            );
        }
        assert_eq!(PHASE0_SQL.matches("CREATE TABLE ").count(), 9);
    }

    #[test]
    fn signed_installation_permit_verifies_and_rejects_tamper_or_expiry() {
        let seed = [0x42u8; 32];
        let permit = sign_installation_permit(
            "permit-dev23-001",
            "dep-synth-01",
            "db-synth-01",
            1,
            "rel-dev23-001",
            1,
            "2026-12-06T00:00:00Z",
            "2026-12-06T00:30:00Z",
            seed,
        )
        .expect("sign permit");

        let now_valid = DateTime::parse_from_rfc3339("2026-12-06T00:05:00Z")
            .unwrap()
            .timestamp();
        let digest = verify_installation_permit(&permit, now_valid).expect("valid permit");
        assert_eq!(digest.len(), 64);

        let now_expired = DateTime::parse_from_rfc3339("2026-12-06T00:30:00Z")
            .unwrap()
            .timestamp();
        assert_eq!(
            verify_installation_permit(&permit, now_expired),
            Err(InstallError::PermitExpired)
        );

        let mut tampered = permit.clone();
        tampered.release_id = "rel-tampered".to_owned();
        assert_eq!(
            verify_installation_permit(&tampered, now_valid),
            Err(InstallError::PermitInvalid("PERMIT_SIGNATURE_INVALID"))
        );

        let overlong = sign_installation_permit(
            "permit-dev23-002",
            "dep-synth-01",
            "db-synth-01",
            1,
            "rel-dev23-001",
            1,
            "2026-12-06T00:00:00Z",
            "2026-12-06T02:00:00Z",
            seed,
        )
        .expect("sign overlong");
        assert_eq!(
            verify_installation_permit(&overlong, now_valid),
            Err(InstallError::PermitInvalid("PERMIT_LIFETIME_OUT_OF_BOUNDS"))
        );
    }

    #[test]
    fn install_error_exit_codes_match_sysexits_contract() {
        assert_eq!(InstallError::InvalidInput("X").exit_code(), 64);
        assert_eq!(InstallError::DatabaseUnavailable("X").exit_code(), 69);
        assert_eq!(InstallError::DatabaseExecutionFailed("X").exit_code(), 70);
        assert_eq!(InstallError::InvariantViolation("X").exit_code(), 70);
        assert_eq!(InstallError::LockBusy.exit_code(), 75);
        assert_eq!(InstallError::DatabaseNotBlank.exit_code(), 78);
        assert_eq!(InstallError::PermitAlreadyConsumed.exit_code(), 78);
        assert_eq!(InstallError::PermitExpired.exit_code(), 78);
        assert_eq!(InstallError::ConfigInvalid("X").exit_code(), 78);
        assert_eq!(InstallError::ReleaseInvalid("X").exit_code(), 78);
    }

    #[test]
    fn dsn_validation_fails_closed_without_leaking_credentials() {
        let err = build_pg_connect_options("http://secretuser:secretpass@localhost:5432/db", None)
            .expect_err("non-postgres scheme must fail");
        assert_eq!(err.exit_code(), 78);
        let msg = err.to_string();
        assert!(!msg.contains("secretuser") && !msg.contains("secretpass"));
    }
}

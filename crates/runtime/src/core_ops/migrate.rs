//! Operational migration commands (`migrate plan`, `migrate apply`, `migrate status`)
//! for DEV-23 `core_ops` (`B23-03` remediated).
//!
//! Enforces real DEV-21 `OpAuthorityStore` verification (`OpSession`, `OpCase`,
//! active `JitGrant`, independent `OpApproval`, single-use `OpProof`, and persisted
//! `OpMutationReceipt` via `core_ops::authority_port`), exclusive PostgreSQL advisory
//! locking (`0x4745_4E45_5A49_5302`), applied checksum verification, strict ascending
//! transactional SQL application, and safe redacted status reporting with zero secrets.

use super::authority_port::{
    AuthorityPortError, OpOperationalAction, OpOperationalCredentials, VerifiedOpAuthority,
    verify_and_consume_op_operation,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{Connection, PgPool};
use std::{
    collections::BTreeMap,
    fmt, fs,
    path::{Component, Path},
};

/// Exclusive PostgreSQL session advisory lock key for operational migrations.
pub const MIGRATE_ADVISORY_LOCK_KEY: i64 = 0x4745_4E45_5A49_5302;

const LOCK_CLASS_ID: i64 = (MIGRATE_ADVISORY_LOCK_KEY >> 32) & 0xFFFF_FFFF;
const LOCK_OBJ_ID: i64 = MIGRATE_ADVISORY_LOCK_KEY & 0xFFFF_FFFF;
const ALLOWED_MIGRATE_SCOPE: &str = "ConfigMigrate";
const MAX_OPAQUE_ID_LEN: usize = 128;
const MAX_REF_LEN: usize = 256;
const MAX_MIGRATION_FILE_BYTES: u64 = 4 * 1024 * 1024;
const NON_TRANSACTIONAL_MARKER: &str = "-- genezis:non-transactional";

fn default_operation_scope() -> String {
    ALLOWED_MIGRATE_SCOPE.to_owned()
}

/// Deterministic intent digest binding `release_id` and `target_version` for
/// `OpOperationalAction::ConfigMigrate` step-up proof verification.
pub fn migrate_intent_digest(release_id: &str, target_version: u64) -> String {
    sha256_hex(format!("DEV23_MIGRATE_V1:{release_id}:{target_version}").as_bytes())
}

/// Real DEV-21 OP maintenance authorization envelope for `migrate apply`.
/// Verified cryptographically and structurally against `OpAuthorityStore` on the
/// authoritative DB UTC clock; `operation_scope` is a secondary guard only, never proof.
/// Secrets/DSNs are read via private FD/env reference and NEVER echoed or printed.
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MigrateAuth {
    pub principal_id: String,
    pub op_session_id: String,
    pub op_session_secret: String,
    pub op_case_id: String,
    pub jit_id: String,
    pub approval_id: String,
    pub proof_id: String,
    pub original_request_receipt_id: String,
    pub deployment_id: String,
    pub maintenance_db_ref: String,
    #[serde(default = "default_operation_scope")]
    pub operation_scope: String,
}

impl MigrateAuth {
    pub fn to_op_credentials(&self) -> OpOperationalCredentials {
        OpOperationalCredentials {
            op_session_id: self.op_session_id.clone(),
            op_session_secret: self.op_session_secret.clone(),
            op_case_id: self.op_case_id.clone(),
            jit_grant_id: self.jit_id.clone(),
            approval_id: self.approval_id.clone(),
            proof_id: self.proof_id.clone(),
            original_request_receipt_id: self.original_request_receipt_id.clone(),
        }
    }
}

impl fmt::Debug for MigrateAuth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MigrateAuth")
            .field("principal_id", &self.principal_id)
            .field("op_session_id", &self.op_session_id)
            .field("op_session_secret", &"[REDACTED]")
            .field("op_case_id", &self.op_case_id)
            .field("jit_id", &self.jit_id)
            .field("approval_id", &self.approval_id)
            .field("proof_id", &self.proof_id)
            .field(
                "original_request_receipt_id",
                &self.original_request_receipt_id,
            )
            .field("deployment_id", &self.deployment_id)
            .field("operation_scope", &self.operation_scope)
            .field("maintenance_db_ref", &"[REDACTED]")
            .finish()
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PendingMigration {
    pub version: u64,
    pub name: String,
    pub checksum: String,
    pub transactional: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct MigrationPlanReport {
    pub current_version: u64,
    pub target_version: u64,
    pub pending: Vec<PendingMigration>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct MigrationApplyReport {
    pub previous_version: u64,
    pub current_version: u64,
    pub target_version: u64,
    pub applied_count: usize,
    pub applied_versions: Vec<u64>,
    pub no_op: bool,
    pub bootstrap_state: String,
    pub release_id: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct MigrationStatusReport {
    pub current_version: u64,
    pub target_version: u64,
    pub in_progress: bool,
    pub compatible: bool,
    pub last_error_code: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MigrateError {
    InvalidInput(&'static str),
    AuthorityDenied(&'static str),
    BootstrapStateInvalid(&'static str),
    ChecksumMismatch { version: u64 },
    SequenceInvalid(&'static str),
    TargetVersionInvalid(&'static str),
    LockBusy,
    DatabaseUnavailable(&'static str),
    MigrationExecutionFailed { version: u64, code: &'static str },
    InvariantViolation(&'static str),
}

impl MigrateError {
    pub fn exit_code(&self) -> u8 {
        match self {
            Self::InvalidInput(_) => 64,
            Self::DatabaseUnavailable(_) => 69,
            Self::MigrationExecutionFailed { .. } | Self::InvariantViolation(_) => 70,
            Self::LockBusy => 75,
            Self::AuthorityDenied(_)
            | Self::BootstrapStateInvalid(_)
            | Self::ChecksumMismatch { .. }
            | Self::SequenceInvalid(_)
            | Self::TargetVersionInvalid(_) => 78,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidInput(c)
            | Self::AuthorityDenied(c)
            | Self::BootstrapStateInvalid(c)
            | Self::SequenceInvalid(c)
            | Self::TargetVersionInvalid(c)
            | Self::DatabaseUnavailable(c)
            | Self::InvariantViolation(c) => c,
            Self::ChecksumMismatch { .. } => "MIGRATION_CHECKSUM_MISMATCH",
            Self::LockBusy => "MIGRATION_LOCK_BUSY",
            Self::MigrationExecutionFailed { code, .. } => code,
        }
    }
}

impl fmt::Display for MigrateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ChecksumMismatch { version } => {
                write!(f, "MIGRATE_ERROR:MIGRATION_CHECKSUM_MISMATCH:v{version}")
            }
            Self::MigrationExecutionFailed { version, code } => {
                write!(f, "MIGRATE_ERROR:{code}:v{version}")
            }
            _ => write!(f, "MIGRATE_ERROR:{}", self.code()),
        }
    }
}

impl std::error::Error for MigrateError {}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ParsedMigrationFile {
    version: u64,
    name: String,
    checksum: String,
    transactional: bool,
    sql: String,
}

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

fn check_no_parent_dir(path: &Path) -> Result<(), MigrateError> {
    if path.as_os_str().is_empty() {
        return Err(MigrateError::InvalidInput("EMPTY_PATH"));
    }
    for component in path.components() {
        if matches!(component, Component::ParentDir) {
            return Err(MigrateError::InvalidInput("PATH_TRAVERSAL_REJECTED"));
        }
    }
    Ok(())
}

fn map_authority_port_error(err: AuthorityPortError) -> MigrateError {
    match err {
        AuthorityPortError::Internal(code) => MigrateError::InvariantViolation(code),
        other => MigrateError::AuthorityDenied(other.code()),
    }
}

/// Parses a `MigrateAuth` envelope from private FD/file JSON bytes.
pub fn parse_migrate_auth_json(bytes: &[u8]) -> Result<MigrateAuth, MigrateError> {
    if bytes.is_empty() {
        return Err(MigrateError::AuthorityDenied("AUTH_ENVELOPE_EMPTY"));
    }
    serde_json::from_slice(bytes)
        .map_err(|_| MigrateError::AuthorityDenied("AUTH_ENVELOPE_INVALID_JSON"))
}

/// Secondary shape/guard validation for `MigrateAuth`. Never sufficient on its own:
/// callers MUST also verify live DEV-21 `OpAuthorityStore` state via
/// `verify_migrate_authority`.
pub fn validate_migrate_auth(auth: &MigrateAuth) -> Result<(), MigrateError> {
    if auth.operation_scope.eq_ignore_ascii_case("INSTALLER") {
        return Err(MigrateError::AuthorityDenied("INSTALLER_AUTHORITY_DENIED"));
    }
    if auth.operation_scope.eq_ignore_ascii_case("TENANT_SESSION") {
        return Err(MigrateError::AuthorityDenied("TENANT_SESSION_DENIED"));
    }
    if auth.operation_scope != ALLOWED_MIGRATE_SCOPE {
        return Err(MigrateError::AuthorityDenied(
            "OPERATION_SCOPE_NOT_CONFIG_MIGRATE",
        ));
    }
    if auth.principal_id.eq_ignore_ascii_case("INSTALLER") {
        return Err(MigrateError::AuthorityDenied("INSTALLER_PRINCIPAL_DENIED"));
    }
    if !validate_opaque_id(&auth.principal_id)
        || !validate_opaque_id(&auth.op_session_id)
        || !validate_opaque_id(&auth.op_case_id)
        || !validate_opaque_id(&auth.jit_id)
        || !validate_opaque_id(&auth.approval_id)
        || !validate_opaque_id(&auth.proof_id)
        || !validate_opaque_id(&auth.original_request_receipt_id)
        || !validate_opaque_id(&auth.deployment_id)
    {
        return Err(MigrateError::AuthorityDenied("AUTH_IDENTIFIERS_INVALID"));
    }
    let secret = auth.op_session_secret.trim();
    if secret.is_empty() || secret.len() > MAX_REF_LEN || secret.chars().any(char::is_control) {
        return Err(MigrateError::AuthorityDenied("OP_SESSION_SECRET_INVALID"));
    }
    let db_ref = auth.maintenance_db_ref.trim();
    if db_ref.is_empty()
        || db_ref.len() > MAX_REF_LEN
        || db_ref.chars().any(char::is_control)
        || db_ref.contains("..")
        || db_ref.starts_with("postgres://")
        || db_ref.starts_with("postgresql://")
    {
        return Err(MigrateError::AuthorityDenied("MAINTENANCE_DB_REF_INVALID"));
    }
    Ok(())
}

/// Verifies (and optionally consumes) real DEV-21 OP authority for `ConfigMigrate`
/// against the persisted `OpAuthorityStore` using an authoritative UTC timestamp.
pub fn verify_migrate_authority(
    auth: &MigrateAuth,
    op_authority_store_path: &Path,
    release_id: &str,
    target_version: u64,
    expected_deployment_id: &str,
    authoritative_now_secs: i64,
    consume_proof: bool,
) -> Result<VerifiedOpAuthority, MigrateError> {
    validate_migrate_auth(auth)?;
    if auth.deployment_id != expected_deployment_id {
        return Err(MigrateError::AuthorityDenied("DEPLOYMENT_ID_MISMATCH"));
    }
    let intent_digest = migrate_intent_digest(release_id, target_version);
    let creds = auth.to_op_credentials();
    let verified = verify_and_consume_op_operation(
        op_authority_store_path,
        OpOperationalAction::ConfigMigrate,
        &creds,
        Some(expected_deployment_id),
        release_id,
        target_version.max(1),
        &intent_digest,
        authoritative_now_secs,
        consume_proof,
    )
    .map_err(map_authority_port_error)?;

    if verified.principal_id != auth.principal_id {
        return Err(MigrateError::AuthorityDenied("PRINCIPAL_ID_MISMATCH"));
    }
    Ok(verified)
}

fn parse_migration_filename(file_name: &str) -> Result<u64, MigrateError> {
    let Some(stem) = file_name.strip_suffix(".sql") else {
        return Err(MigrateError::SequenceInvalid("MIGRATION_EXTENSION_INVALID"));
    };
    let Some((ver_part, slug_part)) = stem.split_once('_') else {
        return Err(MigrateError::SequenceInvalid("MIGRATION_FILENAME_FORMAT"));
    };
    if ver_part.is_empty()
        || ver_part.len() > 10
        || !ver_part.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(MigrateError::SequenceInvalid("MIGRATION_VERSION_FORMAT"));
    }
    if slug_part.is_empty()
        || slug_part.len() > 96
        || !slug_part
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    {
        return Err(MigrateError::SequenceInvalid("MIGRATION_SLUG_FORMAT"));
    }
    let version = ver_part
        .parse::<u64>()
        .map_err(|_| MigrateError::SequenceInvalid("MIGRATION_VERSION_PARSE_FAILED"))?;
    if version == 0 {
        return Err(MigrateError::SequenceInvalid("MIGRATION_VERSION_ZERO"));
    }
    Ok(version)
}

fn load_migrations_dir(migrations_dir: &Path) -> Result<Vec<ParsedMigrationFile>, MigrateError> {
    check_no_parent_dir(migrations_dir)?;
    let dir_meta = fs::symlink_metadata(migrations_dir)
        .map_err(|_| MigrateError::InvalidInput("MIGRATIONS_DIR_MISSING"))?;
    if dir_meta.file_type().is_symlink() || !dir_meta.file_type().is_dir() {
        return Err(MigrateError::InvalidInput("MIGRATIONS_DIR_NOT_REGULAR"));
    }

    let entries = fs::read_dir(migrations_dir)
        .map_err(|_| MigrateError::InvalidInput("MIGRATIONS_DIR_UNREADABLE"))?;

    let mut by_version: BTreeMap<u64, ParsedMigrationFile> = BTreeMap::new();
    for entry_res in entries {
        let entry =
            entry_res.map_err(|_| MigrateError::InvalidInput("MIGRATIONS_DIR_ENTRY_ERROR"))?;
        let file_name_os = entry.file_name();
        let Some(file_name) = file_name_os.to_str() else {
            return Err(MigrateError::SequenceInvalid("MIGRATION_FILENAME_UTF8"));
        };
        if !file_name.ends_with(".sql") || file_name == "phase0.sql" {
            continue;
        }

        let path = entry.path();
        let meta = fs::symlink_metadata(&path)
            .map_err(|_| MigrateError::SequenceInvalid("MIGRATION_FILE_STAT_FAILED"))?;
        if meta.file_type().is_symlink() || !meta.file_type().is_file() {
            return Err(MigrateError::SequenceInvalid(
                "MIGRATION_FILE_SYMLINK_OR_NON_REGULAR",
            ));
        }
        if meta.len() > MAX_MIGRATION_FILE_BYTES {
            return Err(MigrateError::SequenceInvalid("MIGRATION_FILE_TOO_LARGE"));
        }

        let version = parse_migration_filename(file_name)?;
        if by_version.contains_key(&version) {
            return Err(MigrateError::SequenceInvalid("DUPLICATE_MIGRATION_VERSION"));
        }

        let raw_bytes = fs::read(&path)
            .map_err(|_| MigrateError::SequenceInvalid("MIGRATION_FILE_READ_FAILED"))?;
        let sql = String::from_utf8(raw_bytes.clone())
            .map_err(|_| MigrateError::SequenceInvalid("MIGRATION_FILE_INVALID_UTF8"))?;
        if sql.trim().is_empty() {
            return Err(MigrateError::SequenceInvalid("MIGRATION_FILE_EMPTY"));
        }

        let transactional = !sql
            .lines()
            .find(|line| !line.trim().is_empty())
            .is_some_and(|first| {
                first
                    .trim()
                    .eq_ignore_ascii_case(NON_TRANSACTIONAL_MARKER)
            });

        by_version.insert(
            version,
            ParsedMigrationFile {
                version,
                name: file_name.to_owned(),
                checksum: sha256_hex(&raw_bytes),
                transactional,
                sql,
            },
        );
    }

    Ok(by_version.into_values().collect())
}

fn compute_plan<'a>(
    applied: &BTreeMap<u64, String>,
    files: &'a [ParsedMigrationFile],
    target_version: u64,
) -> Result<(u64, Vec<&'a ParsedMigrationFile>), MigrateError> {
    if target_version == 0 {
        return Err(MigrateError::TargetVersionInvalid("TARGET_VERSION_ZERO"));
    }

    let current_version = applied.keys().next_back().copied().unwrap_or(0);
    if target_version < current_version {
        return Err(MigrateError::TargetVersionInvalid(
            "TARGET_BELOW_CURRENT_VERSION",
        ));
    }

    let mut pending = Vec::new();
    for file in files {
        if let Some(applied_checksum) = applied.get(&file.version) {
            if applied_checksum != &file.checksum {
                return Err(MigrateError::ChecksumMismatch {
                    version: file.version,
                });
            }
        } else if file.version <= current_version {
            return Err(MigrateError::SequenceInvalid(
                "OUT_OF_ORDER_UNAPPLIED_MIGRATION",
            ));
        } else if file.version <= target_version {
            pending.push(file);
        }
    }

    if target_version > current_version {
        let mut expected_version = current_version
            .checked_add(1)
            .ok_or(MigrateError::SequenceInvalid("MIGRATION_VERSION_OVERFLOW"))?;
        for mig in &pending {
            if mig.version != expected_version {
                return Err(MigrateError::SequenceInvalid(
                    "NON_CONTIGUOUS_PENDING_MIGRATION",
                ));
            }
            expected_version = expected_version
                .checked_add(1)
                .ok_or(MigrateError::SequenceInvalid("MIGRATION_VERSION_OVERFLOW"))?;
        }
        let reached = pending.last().map(|m| m.version).unwrap_or(current_version);
        if reached != target_version {
            return Err(MigrateError::TargetVersionInvalid(
                "TARGET_MIGRATION_MISSING",
            ));
        }
    }

    Ok((current_version, pending))
}

async fn load_applied_migrations(
    conn: &mut sqlx::PgConnection,
) -> Result<BTreeMap<u64, String>, MigrateError> {
    let rows: Vec<(i64, String)> = sqlx::query_as::<_, (i64, String)>(
        "SELECT version, checksum::TEXT FROM schema_migrations ORDER BY version ASC",
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(|_| MigrateError::DatabaseUnavailable("SCHEMA_MIGRATIONS_QUERY_FAILED"))?;

    let mut applied = BTreeMap::new();
    for (ver_i64, checksum) in rows {
        let ver = u64::try_from(ver_i64)
            .map_err(|_| MigrateError::InvariantViolation("NEGATIVE_MIGRATION_VERSION"))?;
        if ver == 0 {
            return Err(MigrateError::InvariantViolation("ZERO_MIGRATION_VERSION"));
        }
        applied.insert(ver, checksum);
    }
    Ok(applied)
}

fn evaluate_status_report(
    current_version: u64,
    expected_schema: u64,
    bootstrap_row: Option<(&str, u64)>,
    lock_held: bool,
) -> MigrationStatusReport {
    let Some((bootstrap_state, bootstrap_schema_version)) = bootstrap_row else {
        return MigrationStatusReport {
            current_version,
            target_version: expected_schema,
            in_progress: lock_held,
            compatible: false,
            last_error_code: Some("BOOTSTRAP_METADATA_MISSING".to_owned()),
        };
    };

    let in_progress = bootstrap_state == "MIGRATING" || lock_held;
    let last_error_code = if bootstrap_state == "RESTORE_LOCKED" {
        Some("RESTORE_LOCKED".to_owned())
    } else if in_progress {
        Some("MIGRATION_IN_PROGRESS".to_owned())
    } else if current_version != bootstrap_schema_version {
        Some("SCHEMA_VERSION_DRIFT".to_owned())
    } else if current_version < expected_schema {
        Some("SCHEMA_BEHIND_TARGET".to_owned())
    } else if current_version > expected_schema {
        Some("SCHEMA_AHEAD_OF_TARGET".to_owned())
    } else if bootstrap_state != "READY" && bootstrap_state != "INSTALLED" {
        Some("BOOTSTRAP_STATE_NOT_READY".to_owned())
    } else {
        None
    };

    MigrationStatusReport {
        current_version,
        target_version: expected_schema,
        in_progress,
        compatible: last_error_code.is_none(),
        last_error_code,
    }
}

/// Strictly READ-ONLY migration plan. Reads `schema_migrations`, validates checksums
/// and sequence of files in `migrations_dir`, and returns pending migrations up to
/// `target_version` without modifying the database.
pub async fn migrate_plan(
    pool: &PgPool,
    migrations_dir: &Path,
    target_version: u64,
) -> Result<MigrationPlanReport, MigrateError> {
    if target_version == 0 {
        return Err(MigrateError::TargetVersionInvalid("TARGET_VERSION_ZERO"));
    }
    let files = load_migrations_dir(migrations_dir)?;
    let mut conn = pool
        .acquire()
        .await
        .map_err(|_| MigrateError::DatabaseUnavailable("POSTGRES_ACQUIRE_FAILED"))?;
    let applied = load_applied_migrations(&mut *conn).await?;
    let (current_version, pending_files) = compute_plan(&applied, &files, target_version)?;
    let pending = pending_files
        .into_iter()
        .map(|f| PendingMigration {
            version: f.version,
            name: f.name.clone(),
            checksum: f.checksum.clone(),
            transactional: f.transactional,
        })
        .collect();

    Ok(MigrationPlanReport {
        current_version,
        target_version,
        pending,
    })
}

/// Applies pending ascending transactional migrations under live DEV-21 OP
/// `ConfigMigrate` authority (`OpAuthorityStore`) verified on the authoritative DB
/// UTC clock and an exclusive PostgreSQL session advisory lock.
pub async fn migrate_apply(
    pool: &PgPool,
    auth: &MigrateAuth,
    op_authority_store_path: &Path,
    migrations_dir: &Path,
    release_id: &str,
    target_version: u64,
) -> Result<MigrationApplyReport, MigrateError> {
    validate_migrate_auth(auth)?;
    if !validate_opaque_id(release_id) {
        return Err(MigrateError::InvalidInput("INVALID_RELEASE_ID"));
    }
    if target_version == 0 {
        return Err(MigrateError::TargetVersionInvalid("TARGET_VERSION_ZERO"));
    }
    check_no_parent_dir(op_authority_store_path)?;
    let files = load_migrations_dir(migrations_dir)?;

    let mut conn = pool
        .acquire()
        .await
        .map_err(|_| MigrateError::DatabaseUnavailable("POSTGRES_ACQUIRE_FAILED"))?;

    // Query authoritative DB UTC clock before authority verification.
    let db_now: i64 = sqlx::query_scalar::<_, i64>("SELECT EXTRACT(EPOCH FROM now())::BIGINT")
        .fetch_one(&mut *conn)
        .await
        .map_err(|_| MigrateError::DatabaseUnavailable("DB_CLOCK_QUERY_FAILED"))?;

    // Acquire exclusive advisory lock BEFORE consuming single-use OpProof so lock
    // contention (`75`) never burns a valid proof.
    let locked: bool = sqlx::query_scalar::<_, bool>("SELECT pg_try_advisory_lock($1)")
        .bind(MIGRATE_ADVISORY_LOCK_KEY)
        .fetch_one(&mut *conn)
        .await
        .map_err(|_| MigrateError::DatabaseUnavailable("ADVISORY_LOCK_QUERY_FAILED"))?;
    if !locked {
        return Err(MigrateError::LockBusy);
    }

    let apply_result: Result<MigrationApplyReport, MigrateError> = async {
        let bootstrap_row: Option<(String, String, i64)> = sqlx::query_as::<_, (String, String, i64)>(
            "SELECT state::TEXT, deployment_id::TEXT, schema_version \
             FROM bootstrap_metadata WHERE singleton = TRUE",
        )
        .fetch_optional(&mut *conn)
        .await
        .map_err(|_| MigrateError::DatabaseUnavailable("BOOTSTRAP_METADATA_QUERY_FAILED"))?;

        let (bootstrap_state, db_deployment_id, _recorded_schema_version) = bootstrap_row.ok_or(
            MigrateError::BootstrapStateInvalid("BOOTSTRAP_METADATA_MISSING"),
        )?;

        if !matches!(
            bootstrap_state.as_str(),
            "INSTALLED" | "READY" | "MIGRATING"
        ) {
            return Err(MigrateError::BootstrapStateInvalid(
                "BOOTSTRAP_STATE_NOT_MIGRATABLE",
            ));
        }

        let applied = load_applied_migrations(&mut *conn).await?;
        let (previous_version, pending) = compute_plan(&applied, &files, target_version)?;

        // Verify and consume live DEV-21 OP authority bound to DB deployment_id,
        // release_id, target_version, and authoritative DB clock.
        let _verified_op = verify_migrate_authority(
            auth,
            op_authority_store_path,
            release_id,
            target_version,
            &db_deployment_id,
            db_now,
            true,
        )?;

        if pending.is_empty() {
            let final_state = if bootstrap_state == "READY" {
                bootstrap_state
            } else {
                let target_i64 = i64::try_from(previous_version)
                    .map_err(|_| MigrateError::InvariantViolation("VERSION_OVERFLOW"))?;
                sqlx::query(
                    "UPDATE bootstrap_metadata SET state = 'READY', schema_version = $1 \
                     WHERE singleton = TRUE",
                )
                .bind(target_i64)
                .execute(&mut *conn)
                .await
                .map_err(|_| MigrateError::DatabaseUnavailable("BOOTSTRAP_READY_UPDATE_FAILED"))?;
                "READY".to_owned()
            };

            return Ok(MigrationApplyReport {
                previous_version,
                current_version: previous_version,
                target_version,
                applied_count: 0,
                applied_versions: Vec::new(),
                no_op: true,
                bootstrap_state: final_state,
                release_id: release_id.to_owned(),
            });
        }

        sqlx::query("UPDATE bootstrap_metadata SET state = 'MIGRATING' WHERE singleton = TRUE")
            .execute(&mut *conn)
            .await
            .map_err(|_| MigrateError::DatabaseUnavailable("BOOTSTRAP_MIGRATING_UPDATE_FAILED"))?;

        let mut applied_versions = Vec::with_capacity(pending.len());
        let mut current_version = previous_version;

        for mig in pending {
            let ver_i64 = i64::try_from(mig.version)
                .map_err(|_| MigrateError::InvariantViolation("VERSION_OVERFLOW"))?;

            if mig.transactional {
                let mut tx = Connection::begin(&mut *conn)
                    .await
                    .map_err(|_| MigrateError::DatabaseUnavailable("MIGRATION_TX_BEGIN_FAILED"))?;

                sqlx::raw_sql(&mig.sql).execute(&mut *tx).await.map_err(|_| {
                    MigrateError::MigrationExecutionFailed {
                        version: mig.version,
                        code: "MIGRATION_SQL_EXECUTION_FAILED",
                    }
                })?;

                sqlx::query(
                    "INSERT INTO schema_migrations \
                     (version, name, checksum, transactional, applied_by_release) \
                     VALUES ($1, $2, $3, $4, $5)",
                )
                .bind(ver_i64)
                .bind(&mig.name)
                .bind(&mig.checksum)
                .bind(true)
                .bind(release_id)
                .execute(&mut *tx)
                .await
                .map_err(|_| MigrateError::MigrationExecutionFailed {
                    version: mig.version,
                    code: "SCHEMA_MIGRATIONS_INSERT_FAILED",
                })?;

                sqlx::query(
                    "UPDATE bootstrap_metadata SET schema_version = $1, release_id = $2 \
                     WHERE singleton = TRUE",
                )
                .bind(ver_i64)
                .bind(release_id)
                .execute(&mut *tx)
                .await
                .map_err(|_| MigrateError::MigrationExecutionFailed {
                    version: mig.version,
                    code: "BOOTSTRAP_SCHEMA_UPDATE_FAILED",
                })?;

                tx.commit().await.map_err(|_| {
                    MigrateError::MigrationExecutionFailed {
                        version: mig.version,
                        code: "MIGRATION_TX_COMMIT_FAILED",
                    }
                })?;
            } else {
                sqlx::raw_sql(&mig.sql).execute(&mut *conn).await.map_err(|_| {
                    MigrateError::MigrationExecutionFailed {
                        version: mig.version,
                        code: "MIGRATION_SQL_EXECUTION_FAILED",
                    }
                })?;

                let mut tx = Connection::begin(&mut *conn)
                    .await
                    .map_err(|_| MigrateError::DatabaseUnavailable("MIGRATION_TX_BEGIN_FAILED"))?;

                sqlx::query(
                    "INSERT INTO schema_migrations \
                     (version, name, checksum, transactional, applied_by_release) \
                     VALUES ($1, $2, $3, $4, $5)",
                )
                .bind(ver_i64)
                .bind(&mig.name)
                .bind(&mig.checksum)
                .bind(false)
                .bind(release_id)
                .execute(&mut *tx)
                .await
                .map_err(|_| MigrateError::MigrationExecutionFailed {
                    version: mig.version,
                    code: "SCHEMA_MIGRATIONS_INSERT_FAILED",
                })?;

                sqlx::query(
                    "UPDATE bootstrap_metadata SET schema_version = $1, release_id = $2 \
                     WHERE singleton = TRUE",
                )
                .bind(ver_i64)
                .bind(release_id)
                .execute(&mut *tx)
                .await
                .map_err(|_| MigrateError::MigrationExecutionFailed {
                    version: mig.version,
                    code: "BOOTSTRAP_SCHEMA_UPDATE_FAILED",
                })?;

                tx.commit().await.map_err(|_| {
                    MigrateError::MigrationExecutionFailed {
                        version: mig.version,
                        code: "MIGRATION_TX_COMMIT_FAILED",
                    }
                })?;
            }

            current_version = mig.version;
            applied_versions.push(mig.version);
        }

        let final_ver_i64 = i64::try_from(current_version)
            .map_err(|_| MigrateError::InvariantViolation("VERSION_OVERFLOW"))?;
        sqlx::query(
            "UPDATE bootstrap_metadata SET state = 'READY', schema_version = $1, release_id = $2 \
             WHERE singleton = TRUE",
        )
        .bind(final_ver_i64)
        .bind(release_id)
        .execute(&mut *conn)
        .await
        .map_err(|_| MigrateError::DatabaseUnavailable("BOOTSTRAP_READY_UPDATE_FAILED"))?;

        Ok(MigrationApplyReport {
            previous_version,
            current_version,
            target_version,
            applied_count: applied_versions.len(),
            applied_versions,
            no_op: false,
            bootstrap_state: "READY".to_owned(),
            release_id: release_id.to_owned(),
        })
    }
    .await;

    let _ = sqlx::query("SELECT pg_advisory_unlock($1)")
        .bind(MIGRATE_ADVISORY_LOCK_KEY)
        .execute(&mut *conn)
        .await;

    apply_result
}

/// Strictly READ-ONLY migration status query returning safe redacted fields only.
/// Read-only canonical history binding to the existing verified installed release.
pub(crate) async fn verify_startup_history(
    pool: &PgPool,
    authorization: &Path,
    trust: &Path,
    deployment: &str,
) -> Result<bool, MigrateError> {
    let mut conn = pool
        .acquire()
        .await
        .map_err(|_| MigrateError::DatabaseUnavailable("POSTGRES_ACQUIRE_FAILED"))?;
    let profile = super::config_native::startup_profile(&mut conn)
        .await
        .map_err(|_| MigrateError::InvariantViolation("UNKNOWN_OR_MIXED_STARTUP_PROFILE"))?;
    if profile == super::config_native::StartupProfile::Legacy {
        return Ok(false);
    }
    let verified =
        crate::installed_release_verifier::verify_installed_release_identity(authorization, trust)
            .map_err(|_| MigrateError::InvariantViolation("INSTALLED_RELEASE_INVALID"))?;
    if verified.deployment_id() != deployment {
        return Err(MigrateError::InvariantViolation("DEPLOYMENT_ID_MISMATCH"));
    }
    let integrity = verified.release().integrity();
    let meta: Vec<(String, String)> =
        sqlx::query_as("SELECT deployment_id,phase0_checksum::text FROM public.bootstrap_metadata")
            .fetch_all(&mut *conn)
            .await
            .map_err(|_| MigrateError::DatabaseUnavailable("BOOTSTRAP_METADATA_QUERY_FAILED"))?;
    if meta.len() != 1 || meta[0].0 != deployment || meta[0].1 != integrity.phase0_checksum() {
        return Err(MigrateError::InvariantViolation("PHASE0_BINDING_DRIFT"));
    }
    let rows: Vec<(i64, String)> = sqlx::query_as(
        "SELECT version,checksum::text FROM public.schema_migrations ORDER BY version",
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(|_| MigrateError::DatabaseUnavailable("SCHEMA_MIGRATIONS_QUERY_FAILED"))?;
    for (version, checksum) in rows {
        if !integrity
            .numbered_sql()
            .iter()
            .any(|m| m.sequence() == version as u64 && m.checksum() == checksum)
        {
            return Err(MigrateError::InvariantViolation(
                "SIGNED_MIGRATION_HISTORY_DRIFT",
            ));
        }
    }
    Ok(true)
}

pub async fn migrate_status(
    pool: &PgPool,
    expected_schema: u64,
) -> Result<MigrationStatusReport, MigrateError> {
    if expected_schema == 0 {
        return Err(MigrateError::TargetVersionInvalid("EXPECTED_SCHEMA_ZERO"));
    }

    let mut conn = pool
        .acquire()
        .await
        .map_err(|_| MigrateError::DatabaseUnavailable("POSTGRES_ACQUIRE_FAILED"))?;

    let has_tables: bool = sqlx::query_scalar::<_, bool>(
        "SELECT ( \
            EXISTS (SELECT 1 FROM information_schema.tables WHERE table_schema = 'public' AND table_name = 'schema_migrations') \
            AND EXISTS (SELECT 1 FROM information_schema.tables WHERE table_schema = 'public' AND table_name = 'bootstrap_metadata') \
        )",
    )
    .fetch_one(&mut *conn)
    .await
    .map_err(|_| MigrateError::DatabaseUnavailable("SCHEMA_INSPECT_FAILED"))?;

    if !has_tables {
        return Ok(MigrationStatusReport {
            current_version: 0,
            target_version: expected_schema,
            in_progress: false,
            compatible: false,
            last_error_code: Some("PHASE0_TABLES_MISSING".to_owned()),
        });
    }

    let profile = super::config_native::startup_profile(&mut conn)
        .await
        .map_err(|_| MigrateError::InvariantViolation("UNKNOWN_OR_MIXED_STARTUP_PROFILE"))?;
    if profile == super::config_native::StartupProfile::Canonical {
        let rows: Vec<(String, i64)> =
            sqlx::query_as("SELECT state,version FROM public.bootstrap_metadata")
                .fetch_all(&mut *conn)
                .await
                .map_err(|_| {
                    MigrateError::DatabaseUnavailable("BOOTSTRAP_METADATA_QUERY_FAILED")
                })?;
        if rows.len() != 1 || rows[0].1 < 1 {
            return Err(MigrateError::InvariantViolation(
                "BOOTSTRAP_METADATA_INVALID",
            ));
        }
        let (current,count,bad):(i64,i64,bool)=sqlx::query_as("SELECT COALESCE(max(version),0),count(*),COALESCE(bool_or(version<1 OR status<>'APPLIED' OR finished_at IS NULL OR NOT isfinite(started_at) OR NOT isfinite(finished_at) OR finished_at<started_at OR checksum::text !~ '^[0-9a-f]{64}$'),false) FROM public.schema_migrations")
            .fetch_one(&mut *conn).await.map_err(|_|MigrateError::DatabaseUnavailable("SCHEMA_MIGRATIONS_QUERY_FAILED"))?;
        if current < 0 || count != current || bad {
            return Err(MigrateError::InvariantViolation(
                "CANONICAL_MIGRATION_HISTORY_INVALID",
            ));
        }
        let lock_held:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_catalog.pg_locks WHERE locktype='advisory' AND objsubid=1 AND granted AND classid::bigint=$1 AND objid::bigint=$2)")
            .bind(LOCK_CLASS_ID).bind(LOCK_OBJ_ID).fetch_one(&mut *conn).await.map_err(|_|MigrateError::DatabaseUnavailable("ADVISORY_LOCK_STATUS_QUERY_FAILED"))?;
        // CAS metadata.version is never interpreted as schema version.
        return Ok(evaluate_status_report(
            current as u64,
            expected_schema,
            Some((&rows[0].0, current as u64)),
            lock_held,
        ));
    }

    let max_ver_i64: i64 = sqlx::query_scalar::<_, i64>(
        "SELECT COALESCE(MAX(version), 0)::BIGINT FROM schema_migrations",
    )
    .fetch_one(&mut *conn)
    .await
    .map_err(|_| MigrateError::DatabaseUnavailable("SCHEMA_MIGRATIONS_QUERY_FAILED"))?;
    let current_version = u64::try_from(max_ver_i64)
        .map_err(|_| MigrateError::InvariantViolation("NEGATIVE_MIGRATION_VERSION"))?;

    let bootstrap_row: Option<(String, i64)> = sqlx::query_as::<_, (String, i64)>(
        "SELECT state::TEXT, schema_version FROM bootstrap_metadata WHERE singleton = TRUE",
    )
    .fetch_optional(&mut *conn)
    .await
    .map_err(|_| MigrateError::DatabaseUnavailable("BOOTSTRAP_METADATA_QUERY_FAILED"))?;

    let lock_held: bool = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS ( \
            SELECT 1 FROM pg_locks \
            WHERE locktype = 'advisory' AND objsubid = 1 AND granted = TRUE \
              AND classid::BIGINT = $1 AND objid::BIGINT = $2 \
        )",
    )
    .bind(LOCK_CLASS_ID)
    .bind(LOCK_OBJ_ID)
    .fetch_one(&mut *conn)
    .await
    .map_err(|_| MigrateError::DatabaseUnavailable("ADVISORY_LOCK_STATUS_QUERY_FAILED"))?;

    let parsed_bootstrap = match bootstrap_row {
        Some((state, ver_i64)) => {
            let ver = u64::try_from(ver_i64)
                .map_err(|_| MigrateError::InvariantViolation("NEGATIVE_BOOTSTRAP_VERSION"))?;
            Some((state, ver))
        }
        None => None,
    };

    Ok(evaluate_status_report(
        current_version,
        expected_schema,
        parsed_bootstrap
            .as_ref()
            .map(|(state, ver)| (state.as_str(), *ver)),
        lock_held,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_ops::authority_port::{
        establish_op_session, issue_operational_proof, open_and_approve_deployment_jit,
        revoke_op_grant, revoke_op_session, seed_synthetic_deployment_op_trust,
    };
    use std::{
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    fn test_now_secs() -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock")
            .as_secs() as i64
    }

    fn unique_temp_dir(label: &str) -> PathBuf {
        let mut rand_bytes = [0u8; 8];
        let _ = getrandom::getrandom(&mut rand_bytes);
        let dir = std::env::temp_dir().join(format!(
            "genezis-migrate-test-{label}-{}",
            encode_hex(&rand_bytes)
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn seed_valid_migrate_authority(
        store_path: &Path,
        deployment_id: &str,
        release_id: &str,
        target_version: u64,
        now: i64,
    ) -> (
        MigrateAuth,
        crate::core_ops::authority_port::EstablishedOpSession,
        crate::core_ops::authority_port::ApprovedOpJitBundle,
    ) {
        let seeded = seed_synthetic_deployment_op_trust(store_path, deployment_id, now)
            .expect("seed op trust");
        let req_sess = establish_op_session(
            store_path,
            &seeded.requester_roster_id,
            &seeded.requester_subject,
            &seeded.requester_fingerprint,
            "assert-mig-req-1",
            now,
        )
        .expect("requester session");
        let auth_sess = establish_op_session(
            store_path,
            &seeded.authorizer_roster_id,
            &seeded.authorizer_subject,
            &seeded.authorizer_fingerprint,
            "assert-mig-auth-1",
            now,
        )
        .expect("authorizer session");
        let jit = open_and_approve_deployment_jit(
            store_path,
            &req_sess.handle(),
            &auth_sess.handle(),
            &[OpOperationalAction::ConfigMigrate],
            "MIGRATION_MAINTENANCE",
            900,
            now,
        )
        .expect("approve jit");
        let digest = migrate_intent_digest(release_id, target_version);
        let proof_id = issue_operational_proof(
            store_path,
            &req_sess.handle(),
            OpOperationalAction::ConfigMigrate,
            &jit.case_id,
            release_id,
            target_version.max(1),
            &digest,
            now,
        )
        .expect("issue migrate proof");

        let auth = MigrateAuth {
            principal_id: req_sess.principal_id.clone(),
            op_session_id: req_sess.session_id.clone(),
            op_session_secret: req_sess.session_secret.clone(),
            op_case_id: jit.case_id.clone(),
            jit_id: jit.grant_id.clone(),
            approval_id: jit.approval_id.clone(),
            proof_id,
            original_request_receipt_id: jit.decision_receipt_id.clone(),
            deployment_id: deployment_id.to_owned(),
            maintenance_db_ref: "file:///maintenance_db?version=2".to_owned(),
            operation_scope: "ConfigMigrate".to_owned(),
        };
        (auth, req_sess, jit)
    }

    #[test]
    fn migrate_auth_verifies_real_op_authority_and_rejects_forged_or_revoked() {
        let dir = unique_temp_dir("auth-r1");
        let store_path = dir.join("op-authority.json");
        let now = test_now_secs();
        let (auth, req_sess, jit) =
            seed_valid_migrate_authority(&store_path, "dep-mig-01", "rel-v2", 2, now);

        // Redacted Debug never echoes session secret or maintenance_db_ref.
        let dbg = format!("{auth:?}");
        assert!(!dbg.contains(&auth.op_session_secret));
        assert!(!dbg.contains("file:///maintenance_db"));
        assert!(dbg.contains("[REDACTED]"));

        // Secondary guards reject INSTALLER, TENANT_SESSION, and raw DSNs.
        let mut installer = auth.clone();
        installer.operation_scope = "INSTALLER".to_owned();
        assert_eq!(validate_migrate_auth(&installer).unwrap_err().exit_code(), 78);

        let mut tenant = auth.clone();
        tenant.operation_scope = "TENANT_SESSION".to_owned();
        assert_eq!(validate_migrate_auth(&tenant).unwrap_err().exit_code(), 78);

        let mut raw_dsn = auth.clone();
        raw_dsn.maintenance_db_ref = "postgresql://u:secret_p@localhost:5432/db".to_owned();
        let err = validate_migrate_auth(&raw_dsn).unwrap_err();
        assert_eq!(err.exit_code(), 78);
        assert!(!err.to_string().contains("secret_p"));

        // Wrong deployment_id rejected.
        let err = verify_migrate_authority(
            &auth,
            &store_path,
            "rel-v2",
            2,
            "dep-wrong",
            now + 1,
            false,
        )
        .unwrap_err();
        assert_eq!(err.exit_code(), 78);

        // Wrong target_version (intent digest mismatch) rejected.
        let err = verify_migrate_authority(
            &auth,
            &store_path,
            "rel-v2",
            3,
            "dep-mig-01",
            now + 1,
            false,
        )
        .unwrap_err();
        assert_eq!(err.exit_code(), 78);

        // Real OP verification + single-use proof consumption succeeds once...
        let verified = verify_migrate_authority(
            &auth,
            &store_path,
            "rel-v2",
            2,
            "dep-mig-01",
            now + 1,
            true,
        )
        .expect("real OP migrate authority verified");
        assert_eq!(verified.principal_id, req_sess.principal_id);

        // ...and reusing the consumed proof fails closed (exit 78).
        let err = verify_migrate_authority(
            &auth,
            &store_path,
            "rel-v2",
            2,
            "dep-mig-01",
            now + 2,
            true,
        )
        .unwrap_err();
        assert_eq!(err.exit_code(), 78);

        // Issue a fresh proof, then revoke the JIT grant -> denied (exit 78).
        let fresh_proof = issue_operational_proof(
            &store_path,
            &req_sess.handle(),
            OpOperationalAction::ConfigMigrate,
            &jit.case_id,
            "rel-v2",
            2,
            &migrate_intent_digest("rel-v2", 2),
            now + 3,
        )
        .expect("fresh proof");
        let mut auth2 = auth.clone();
        auth2.proof_id = fresh_proof;
        revoke_op_grant(&store_path, &req_sess.handle(), &jit.grant_id, now + 4)
            .expect("revoke jit");
        let err = verify_migrate_authority(
            &auth2,
            &store_path,
            "rel-v2",
            2,
            "dep-mig-01",
            now + 5,
            true,
        )
        .unwrap_err();
        assert_eq!(err.exit_code(), 78);

        // Revoked OP session also denied.
        revoke_op_session(&store_path, &req_sess.session_id, now + 6).expect("revoke session");
        let err = verify_migrate_authority(
            &auth2,
            &store_path,
            "rel-v2",
            2,
            "dep-mig-01",
            now + 7,
            false,
        )
        .unwrap_err();
        assert_eq!(err.exit_code(), 78);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn migration_discovery_planning_checksum_and_sequence_guards() {
        let dir = unique_temp_dir("plan");
        let sql_1 = "CREATE TABLE t1 (id BIGINT PRIMARY KEY);\n";
        let sql_2 = "CREATE TABLE t2 (id BIGINT PRIMARY KEY);\n";
        fs::write(dir.join("phase0.sql"), "-- phase0 baseline artifact\n").unwrap();
        fs::write(dir.join("0001_phase0.sql"), sql_1).unwrap();
        fs::write(dir.join("0002_dev23_ops.sql"), sql_2).unwrap();

        let files = load_migrations_dir(&dir).expect("load migrations");
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].version, 1);
        assert_eq!(files[1].version, 2);

        let mut applied = BTreeMap::new();
        applied.insert(1, sha256_hex(sql_1.as_bytes()));
        let (cur, pending) = compute_plan(&applied, &files, 2).expect("plan v2");
        assert_eq!(cur, 1);
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].version, 2);

        applied.insert(2, sha256_hex(sql_2.as_bytes()));
        let (cur2, pending2) = compute_plan(&applied, &files, 2).expect("no-op plan");
        assert_eq!(cur2, 2);
        assert!(pending2.is_empty());

        let mut bad_applied = BTreeMap::new();
        bad_applied.insert(1, "0".repeat(64));
        let err = compute_plan(&bad_applied, &files, 2).expect_err("checksum mismatch");
        assert_eq!(err, MigrateError::ChecksumMismatch { version: 1 });
        assert_eq!(err.exit_code(), 78);

        let err = compute_plan(&applied, &files, 1).expect_err("downgrade rejected");
        assert_eq!(err.exit_code(), 78);

        fs::write(dir.join("0004_gap.sql"), "SELECT 1;\n").unwrap();
        let files_gap = load_migrations_dir(&dir).expect("load with gap");
        let err = compute_plan(&applied, &files_gap, 4).expect_err("gap rejected");
        assert_eq!(err.exit_code(), 78);

        fs::write(dir.join("0002_duplicate.sql"), "SELECT 1;\n").unwrap();
        let err = load_migrations_dir(&dir).expect_err("duplicate version rejected");
        assert_eq!(err.exit_code(), 78);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn migrate_error_exit_codes_and_status_evaluation_contract() {
        assert_eq!(MigrateError::InvalidInput("X").exit_code(), 64);
        assert_eq!(MigrateError::DatabaseUnavailable("X").exit_code(), 69);
        assert_eq!(
            MigrateError::MigrationExecutionFailed {
                version: 2,
                code: "X"
            }
            .exit_code(),
            70
        );
        assert_eq!(MigrateError::InvariantViolation("X").exit_code(), 70);
        assert_eq!(MigrateError::LockBusy.exit_code(), 75);
        assert_eq!(MigrateError::AuthorityDenied("X").exit_code(), 78);
        assert_eq!(MigrateError::BootstrapStateInvalid("X").exit_code(), 78);
        assert_eq!(MigrateError::ChecksumMismatch { version: 1 }.exit_code(), 78);
        assert_eq!(MigrateError::SequenceInvalid("X").exit_code(), 78);
        assert_eq!(MigrateError::TargetVersionInvalid("X").exit_code(), 78);

        let ok = evaluate_status_report(2, 2, Some(("READY", 2)), false);
        assert!(ok.compatible && !ok.in_progress && ok.last_error_code.is_none());

        let migrating = evaluate_status_report(1, 2, Some(("MIGRATING", 1)), true);
        assert!(!migrating.compatible && migrating.in_progress);
        assert_eq!(
            migrating.last_error_code.as_deref(),
            Some("MIGRATION_IN_PROGRESS")
        );

        let locked = evaluate_status_report(2, 2, Some(("RESTORE_LOCKED", 2)), false);
        assert!(!locked.compatible);
        assert_eq!(locked.last_error_code.as_deref(), Some("RESTORE_LOCKED"));

        let behind = evaluate_status_report(1, 2, Some(("INSTALLED", 1)), false);
        assert!(!behind.compatible);
        assert_eq!(
            behind.last_error_code.as_deref(),
            Some("SCHEMA_BEHIND_TARGET")
        );
    }
}

//! Operational migration commands (`migrate plan`, `migrate apply`, `migrate status`)
//! for DEV-23 `core_ops`.
//!
//! Enforces OP `ConfigMigrate` authority (never accepting `INSTALLER` or `TENANT_SESSION`
//! post-bootstrap), exclusive PostgreSQL advisory locking (`0x4745_4E45_5A49_5302`),
//! applied checksum verification, strict ascending transactional SQL application,
//! and safe redacted status reporting with zero secrets or DSNs.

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

/// OP maintenance authorization envelope for `migrate apply`.
/// Secrets/DSNs are read via private FD/env reference and NEVER echoed or printed.
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MigrateAuth {
    pub principal_id: String,
    pub op_case_id: String,
    pub jit_id: String,
    pub operation_scope: String,
    pub auth_fd_verified: bool,
    pub maintenance_db_ref: String,
}

impl fmt::Debug for MigrateAuth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MigrateAuth")
            .field("principal_id", &self.principal_id)
            .field("op_case_id", &self.op_case_id)
            .field("jit_id", &self.jit_id)
            .field("operation_scope", &self.operation_scope)
            .field("auth_fd_verified", &self.auth_fd_verified)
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

/// Parses a `MigrateAuth` envelope from private FD/file JSON bytes.
pub fn parse_migrate_auth_json(bytes: &[u8]) -> Result<MigrateAuth, MigrateError> {
    if bytes.is_empty() {
        return Err(MigrateError::AuthorityDenied("AUTH_ENVELOPE_EMPTY"));
    }
    serde_json::from_slice(bytes)
        .map_err(|_| MigrateError::AuthorityDenied("AUTH_ENVELOPE_INVALID_JSON"))
}

/// Enforces OP `ConfigMigrate` maintenance authority; rejects `INSTALLER`,
/// `TENANT_SESSION`, unverified auth FDs, or raw DSNs in `maintenance_db_ref`.
pub fn validate_migrate_auth(auth: &MigrateAuth) -> Result<(), MigrateError> {
    if !auth.auth_fd_verified {
        return Err(MigrateError::AuthorityDenied("AUTH_FD_NOT_VERIFIED"));
    }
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
        || !validate_opaque_id(&auth.op_case_id)
        || !validate_opaque_id(&auth.jit_id)
    {
        return Err(MigrateError::AuthorityDenied("AUTH_IDENTIFIERS_INVALID"));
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

/// Applies pending ascending transactional migrations under OP `ConfigMigrate`
/// authority and an exclusive PostgreSQL session advisory lock.
pub async fn migrate_apply(
    pool: &PgPool,
    auth: &MigrateAuth,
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
    let files = load_migrations_dir(migrations_dir)?;

    let mut conn = pool
        .acquire()
        .await
        .map_err(|_| MigrateError::DatabaseUnavailable("POSTGRES_ACQUIRE_FAILED"))?;

    let locked: bool = sqlx::query_scalar::<_, bool>("SELECT pg_try_advisory_lock($1)")
        .bind(MIGRATE_ADVISORY_LOCK_KEY)
        .fetch_one(&mut *conn)
        .await
        .map_err(|_| MigrateError::DatabaseUnavailable("ADVISORY_LOCK_QUERY_FAILED"))?;
    if !locked {
        return Err(MigrateError::LockBusy);
    }

    let apply_result: Result<MigrationApplyReport, MigrateError> = async {
        let bootstrap_row: Option<(String, i64)> = sqlx::query_as::<_, (String, i64)>(
            "SELECT state::TEXT, schema_version FROM bootstrap_metadata WHERE singleton = TRUE",
        )
        .fetch_optional(&mut *conn)
        .await
        .map_err(|_| MigrateError::DatabaseUnavailable("BOOTSTRAP_METADATA_QUERY_FAILED"))?;

        let (bootstrap_state, _recorded_schema_version) = bootstrap_row.ok_or(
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

    let max_ver_i64: i64 =
        sqlx::query_scalar::<_, i64>("SELECT COALESCE(MAX(version), 0)::BIGINT FROM schema_migrations")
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
    use std::path::PathBuf;

    fn valid_auth() -> MigrateAuth {
        MigrateAuth {
            principal_id: "op.maint.1".to_owned(),
            op_case_id: "op.case.100".to_owned(),
            jit_id: "op.jit.200".to_owned(),
            operation_scope: "ConfigMigrate".to_owned(),
            auth_fd_verified: true,
            maintenance_db_ref: "file:///maintenance_db?version=2".to_owned(),
        }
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

    #[test]
    fn migrate_auth_enforces_config_migrate_and_redacts_debug() {
        let ok = valid_auth();
        assert_eq!(validate_migrate_auth(&ok), Ok(()));
        let dbg = format!("{ok:?}");
        assert!(!dbg.contains("file:///maintenance_db"));
        assert!(dbg.contains("[REDACTED]"));

        let mut installer_scope = valid_auth();
        installer_scope.operation_scope = "INSTALLER".to_owned();
        let err = validate_migrate_auth(&installer_scope).expect_err("installer denied");
        assert_eq!(err.exit_code(), 78);

        let mut tenant_scope = valid_auth();
        tenant_scope.operation_scope = "TENANT_SESSION".to_owned();
        let err = validate_migrate_auth(&tenant_scope).expect_err("tenant denied");
        assert_eq!(err.exit_code(), 78);

        let mut installer_principal = valid_auth();
        installer_principal.principal_id = "INSTALLER".to_owned();
        let err = validate_migrate_auth(&installer_principal).expect_err("installer principal");
        assert_eq!(err.exit_code(), 78);

        let mut unverified_fd = valid_auth();
        unverified_fd.auth_fd_verified = false;
        let err = validate_migrate_auth(&unverified_fd).expect_err("unverified fd denied");
        assert_eq!(err.exit_code(), 78);

        let mut raw_dsn = valid_auth();
        raw_dsn.maintenance_db_ref = "postgresql://secret_u:secret_p@localhost:5432/db".to_owned();
        let err = validate_migrate_auth(&raw_dsn).expect_err("raw dsn rejected");
        assert_eq!(err.exit_code(), 78);
        assert!(!err.to_string().contains("secret_p"));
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
        assert!(files[0].transactional);
        assert!(files[1].transactional);

        // Applied v1 -> planning for target v2 returns strictly [v2].
        let mut applied = BTreeMap::new();
        applied.insert(1, sha256_hex(sql_1.as_bytes()));
        let (cur, pending) = compute_plan(&applied, &files, 2).expect("plan v2");
        assert_eq!(cur, 1);
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].version, 2);

        // Repeat when up-to-date -> empty pending (no-op).
        applied.insert(2, sha256_hex(sql_2.as_bytes()));
        let (cur2, pending2) = compute_plan(&applied, &files, 2).expect("no-op plan");
        assert_eq!(cur2, 2);
        assert!(pending2.is_empty());

        // Tampered applied checksum -> ChecksumMismatch (exit 78).
        let mut bad_applied = BTreeMap::new();
        bad_applied.insert(1, "0".repeat(64));
        let err = compute_plan(&bad_applied, &files, 2).expect_err("checksum mismatch");
        assert_eq!(err, MigrateError::ChecksumMismatch { version: 1 });
        assert_eq!(err.exit_code(), 78);

        // Target below current version -> TargetVersionInvalid (exit 78).
        let err = compute_plan(&applied, &files, 1).expect_err("downgrade rejected");
        assert_eq!(err.exit_code(), 78);

        // Non-contiguous gap -> SequenceInvalid (exit 78).
        fs::write(dir.join("0004_gap.sql"), "SELECT 1;\n").unwrap();
        let files_gap = load_migrations_dir(&dir).expect("load with gap");
        let err = compute_plan(&applied, &files_gap, 4).expect_err("gap rejected");
        assert_eq!(err.exit_code(), 78);

        // Duplicate version -> SequenceInvalid (exit 78).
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

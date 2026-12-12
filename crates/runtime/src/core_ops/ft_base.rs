//! Explicit FT operator initialization only; never a startup hook or grant issuer.
#![cfg(all(feature = "ft-provisioning", target_os = "linux"))]
use crate::{
    config::StaticConfig, installed_release_verifier::verify_installed_release_identity,
    postgres::PostgresConnection,
};
use sha2::{Digest, Sha256};
use sqlx::Connection;
use std::path::Path;

const PHASE0: &[u8] = include_bytes!("../../../../migrations/phase0.sql");
const IDENTITY: &[u8] = include_bytes!(
    "../../../../docs/development/DEV-10/migrations/001_isolated_identity_session.sql"
);
const MFA: &[u8] =
    include_bytes!("../../../../docs/development/DEV-11/migrations/001_isolated_mfa.sql");
const BOOTSTRAP: &[u8] = include_bytes!("../../../../migrations/20261210_identity_bootstrap.sql");

pub(super) fn canonical_release(integrity: &crate::release_integrity::VerifiedIntegrity) -> bool {
    let numbered = integrity.numbered_sql();
    integrity.phase0_bytes() == PHASE0
        && integrity.migration_target() == 3
        && numbered.len() == 3
        && numbered
            .iter()
            .zip([IDENTITY, MFA, BOOTSTRAP])
            .enumerate()
            .all(|(i, (sql, bytes))| {
                sql.sequence() == i as u64 + 1 && sql.transactional() && sql.sql_bytes() == bytes
            })
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FtBaseError {
    Profile,
    Operator,
    Configuration,
    Release,
    CanonicalBytes,
    Database,
    NotBlank,
    Lock,
    Sql,
    Recheck,
    CommitUncertain,
}
impl FtBaseError {
    pub fn code(self) -> &'static str {
        match self {
            Self::Profile => "FT_BASE_PROFILE_REQUIRED",
            Self::Operator => "FT_BASE_OPERATOR_REQUIRED",
            Self::Configuration => "FT_BASE_CONFIG_INVALID",
            Self::Release => "FT_BASE_RELEASE_INVALID",
            Self::CanonicalBytes => "FT_BASE_CANONICAL_BYTES_MISMATCH",
            Self::Database => "FT_BASE_DATABASE_INVALID",
            Self::NotBlank => "FT_BASE_NOT_BLANK",
            Self::Lock => "FT_BASE_BUSY",
            Self::Sql => "FT_BASE_SQL_FAILED",
            Self::Recheck => "FT_BASE_RELEASE_CHANGED",
            Self::CommitUncertain => "FT_BASE_COMMIT_UNCERTAIN",
        }
    }
}
impl std::fmt::Display for FtBaseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.code())
    }
}
impl std::error::Error for FtBaseError {}
pub struct FtBaseReceipt {
    pub schema_version: u64,
    pub phase0_sha256: String,
}

/// Fresh dedicated DB only. Uses existing installed protected release verification
/// and its retained signed bytes, identical to canonical accepted Base DDL.
/// All DDL/true APPLIED history/INSTALLED metadata is atomic. NO authority rows,
/// owner assignment, config activation, recovery head or READY marker is minted.
/// Caller supplies a real verify-full PostgresConnection, not a raw SQL pool/DSN.
pub async fn initialize_operator_base(
    db: &mut PostgresConnection,
    config: &StaticConfig,
    authorization: &Path,
    release_trust: &Path,
    expected_database: &str,
) -> Result<FtBaseReceipt, FtBaseError> {
    if std::env::var("GENEZIS_FT_PROFILE").as_deref() != Ok("operator-v1") {
        return Err(FtBaseError::Profile);
    }
    let status = std::fs::read_to_string("/proc/self/status").map_err(|_| FtBaseError::Operator)?;
    if !status
        .lines()
        .any(|l| l.starts_with("Uid:") && l.split_whitespace().nth(2) == Some("0"))
    {
        return Err(FtBaseError::Operator);
    }
    if config.environment() != "pilot"
        || expected_database.is_empty()
        || expected_database.len() > 63
        || expected_database.chars().any(char::is_control)
        || ["postgres", "template0", "template1"].contains(&expected_database)
    {
        return Err(FtBaseError::Configuration);
    }
    let verified = verify_installed_release_identity(authorization, release_trust)
        .map_err(|_| FtBaseError::Release)?;
    if verified.deployment_id() != config.deployment_id().as_str() {
        return Err(FtBaseError::Release);
    }
    let integrity = verified.release().integrity();
    let numbered = integrity.numbered_sql();
    if !canonical_release(integrity) {
        return Err(FtBaseError::CanonicalBytes);
    }
    let manifest = integrity.release_manifest_sha256().to_owned();
    let release_id = integrity.release_id().to_owned();
    let phase0_sha256 = format!("{:x}", Sha256::digest(PHASE0));
    let conn = db.connection_mut().map_err(|_| FtBaseError::Database)?;
    let mut tx = conn.begin().await.map_err(|_| FtBaseError::Database)?;
    sqlx::query("SET LOCAL statement_timeout='30s'")
        .execute(&mut *tx)
        .await
        .map_err(|_| FtBaseError::Sql)?;
    let current: String = sqlx::query_scalar("SELECT current_database()")
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| FtBaseError::Database)?;
    if current != expected_database {
        return Err(FtBaseError::Database);
    }
    let locked:bool=sqlx::query_scalar("SELECT pg_try_advisory_xact_lock(hashtextextended('genezis-ft-base:'||current_database(),0))").fetch_one(&mut *tx).await.map_err(|_|FtBaseError::Lock)?;
    if !locked {
        return Err(FtBaseError::Lock);
    }
    let blank:bool=sqlx::query_scalar("SELECT NOT EXISTS(SELECT 1 FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname !~ '^pg_' AND n.nspname<>'information_schema') AND NOT EXISTS(SELECT 1 FROM pg_catalog.pg_namespace WHERE nspname !~ '^pg_' AND nspname NOT IN ('information_schema','public')) AND NOT EXISTS(SELECT 1 FROM pg_catalog.pg_proc p JOIN pg_catalog.pg_namespace n ON n.oid=p.pronamespace WHERE n.nspname !~ '^pg_' AND n.nspname<>'information_schema')")
        .fetch_one(&mut *tx).await.map_err(|_|FtBaseError::Database)?;
    if !blank {
        return Err(FtBaseError::NotBlank);
    }
    sqlx::raw_sql(
        std::str::from_utf8(integrity.phase0_bytes()).map_err(|_| FtBaseError::CanonicalBytes)?,
    )
    .execute(&mut *tx)
    .await
    .map_err(|_| FtBaseError::Sql)?;
    for sql in numbered {
        sqlx::raw_sql(
            std::str::from_utf8(sql.sql_bytes()).map_err(|_| FtBaseError::CanonicalBytes)?,
        )
        .execute(&mut *tx)
        .await
        .map_err(|_| FtBaseError::Sql)?;
        sqlx::query("INSERT INTO public.schema_migrations(version,checksum,release_id,started_at,finished_at,status) VALUES($1,$2,$3,clock_timestamp(),clock_timestamp(),'APPLIED')")
            .bind(sql.sequence() as i64).bind(sql.checksum()).bind(&release_id).execute(&mut *tx).await.map_err(|_|FtBaseError::Sql)?;
    }
    sqlx::query("INSERT INTO public.bootstrap_metadata(deployment_id,phase0_checksum,state,version,created_at) VALUES($1,$2,'INSTALLED',1,clock_timestamp())")
        .bind(config.deployment_id().as_str()).bind(&phase0_sha256).execute(&mut *tx).await.map_err(|_|FtBaseError::Sql)?;
    let current = verify_installed_release_identity(authorization, release_trust)
        .map_err(|_| FtBaseError::Recheck)?;
    if current.deployment_id() != verified.deployment_id()
        || current.release().integrity().release_manifest_sha256() != manifest
    {
        return Err(FtBaseError::Recheck);
    }
    tx.commit()
        .await
        .map_err(|_| FtBaseError::CommitUncertain)?;
    Ok(FtBaseReceipt {
        schema_version: 3,
        phase0_sha256,
    })
}

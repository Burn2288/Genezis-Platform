//! Explicit, single-use initial ACTIVE transaction on the canonical FT Base.
#![cfg(all(feature = "ft-provisioning", target_os = "linux"))]
use super::{authority_port::ft_op, config_native, ft_base, ft_recovery, install};
use crate::{
    installed_release_verifier::verify_installed_release_identity, postgres::PostgresConnection,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::Connection;
use std::path::Path;

fn error(code: &'static str) -> String {
    code.into()
}
fn read(path: &Path) -> Result<Vec<u8>, String> {
    use std::{io::Read, os::unix::fs::OpenOptionsExt};
    // O_NOFOLLOW, bounded read; trust/custody of the containing directory is
    // independently checked by the OP/recovery and installed-release verifiers.
    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(0x20000)
        .open(path)
        .map_err(|_| error("FT_ACTIVE_INPUT_INVALID"))?;
    if !file
        .metadata()
        .map_err(|_| error("FT_ACTIVE_INPUT_INVALID"))?
        .is_file()
    {
        return Err(error("FT_ACTIVE_INPUT_INVALID"));
    }
    let mut bytes = Vec::new();
    (&mut file)
        .take(1_048_577)
        .read_to_end(&mut bytes)
        .map_err(|_| error("FT_ACTIVE_INPUT_INVALID"))?;
    if bytes.len() > 1_048_576 {
        return Err(error("FT_ACTIVE_INPUT_INVALID"));
    }
    Ok(bytes)
}
fn field<'a>(value: &'a Value, name: &str) -> Result<&'a str, String> {
    value
        .get(name)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| error("FT_ACTIVE_AUTHORIZATION_INVALID"))
}
fn id() -> Result<String, String> {
    let mut bytes = [0u8; 24];
    getrandom::getrandom(&mut bytes).map_err(|_| error("FT_ACTIVE_ENTROPY_FAILED"))?;
    Ok(format!(
        "ft-active-{}",
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ))
}

/// PositiveInteger is strictly positive, so values below two are exactly one.
pub fn initial_version(v: &genezis_contracts::PositiveInteger) -> bool {
    !v.is_at_least_u64(2)
}

pub async fn activate(
    db: &mut PostgresConnection,
    config_bytes: &[u8],
    authorization: &Path,
    release_trust: &Path,
    expected_database: &str,
    dir: &Path,
) -> Result<String, String> {
    if std::env::var("GENEZIS_FT_PROFILE").as_deref() != Ok("operator-v1") {
        return Err(error("FT_ACTIVE_PROFILE_REQUIRED"));
    }
    let config =
        crate::config::from_bytes(config_bytes).map_err(|_| error("FT_ACTIVE_CONFIG_INVALID"))?;
    if config.environment() != "pilot"
        || expected_database.is_empty()
        || ["postgres", "template0", "template1"].contains(&expected_database)
        || !initial_version(config.config_version())
    {
        return Err(error("FT_ACTIVE_CONFIG_INVALID"));
    }
    let value: Value =
        serde_json::from_slice(config_bytes).map_err(|_| error("FT_ACTIVE_CONFIG_INVALID"))?;
    let (canonical, digest) = config_native::canonicalize_config_json(&value)
        .map_err(|_| error("FT_ACTIVE_CONFIG_INVALID"))?;
    let permit_bytes = read(&dir.join("permit.json"))?;
    let permit: install::SignedInstallationPermit =
        serde_json::from_slice(&permit_bytes).map_err(|_| error("FT_ACTIVE_PERMIT_INVALID"))?;
    let auth_bytes = read(authorization)?;
    let auth: Value = serde_json::from_slice(&auth_bytes)
        .map_err(|_| error("FT_ACTIVE_AUTHORIZATION_INVALID"))?;
    let verified = verify_installed_release_identity(authorization, release_trust)
        .map_err(|_| error("FT_ACTIVE_RELEASE_INVALID"))?;
    let integrity = verified.release().integrity();
    if !ft_base::canonical_release(integrity)
        || verified.deployment_id() != config.deployment_id().as_str()
        || permit.deployment_id != verified.deployment_id()
        || permit.release_id != integrity.release_id()
        || permit.target_db_id != expected_database
        || permit.config_version != 1
        || permit.schema_version != 3
        || field(&auth, "deployment_id")? != verified.deployment_id()
        || field(&auth, "release_id")? != integrity.release_id()
        || field(&auth, "source_tree")? != integrity.source_tree()
        || field(&auth, "release_manifest_sha256")? != integrity.release_manifest_sha256()
        || field(&auth, "migration_plan_sha256")? != integrity.migration_plan_sha256()
        || field(&auth, "phase0_checksum")? != integrity.phase0_checksum()
    {
        return Err(error("FT_ACTIVE_BINDING_MISMATCH"));
    }
    // Actual ReleaseAuthorization field names, not permit or manifest aliases.
    let issuer = field(&auth, "issuer_id")?;
    let key = field(&auth, "key_id")?;
    let authorization_digest = format!("{:x}", Sha256::digest(&auth_bytes));
    let receipt = id()?;
    let audit = id()?;
    let conn = db
        .connection_mut()
        .map_err(|_| error("FT_ACTIVE_DATABASE_FAILED"))?;
    let mut tx = conn
        .begin()
        .await
        .map_err(|_| error("FT_ACTIVE_DATABASE_FAILED"))?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE")
        .execute(&mut *tx)
        .await
        .map_err(|_| error("FT_ACTIVE_DATABASE_FAILED"))?;
    sqlx::query("SET LOCAL statement_timeout='30s'")
        .execute(&mut *tx)
        .await
        .map_err(|_| error("FT_ACTIVE_DATABASE_FAILED"))?;
    let locked: bool = sqlx::query_scalar("SELECT pg_try_advisory_xact_lock(hashtextextended('genezis-ft-base:'||current_database(),0))")
        .fetch_one(&mut *tx).await.map_err(|_| error("FT_ACTIVE_DATABASE_FAILED"))?;
    if !locked {
        return Err(error("FT_ACTIVE_BUSY"));
    }
    let (database, now): (String, i64) = sqlx::query_as(
        "SELECT current_database()::text, floor(extract(epoch FROM clock_timestamp()))::bigint",
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| error("FT_ACTIVE_DATABASE_FAILED"))?;
    if database != expected_database {
        return Err(error("FT_ACTIVE_DATABASE_MISMATCH"));
    }
    // Explicit replay denial, including a different permit for this installation.
    let used: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM public.installation_permit_consumption) OR EXISTS(SELECT 1 FROM public.active_config) OR EXISTS(SELECT 1 FROM public.config_revision)")
        .fetch_one(&mut *tx).await.map_err(|_| error("FT_ACTIVE_BASE_INVALID"))?;
    if used {
        return Err(error("FT_ALREADY_ACTIVE"));
    }
    install::verify_installation_permit(&permit, now)
        .map_err(|_| error("FT_ACTIVE_PERMIT_INVALID"))?;
    ft_op::verify(dir, &digest, now).map_err(|_| error("FT_ACTIVE_OP_INVALID"))?;
    ft_recovery::verify(dir, verified.deployment_id())
        .map_err(|_| error("FT_ACTIVE_RECOVERY_INVALID"))?;
    sqlx::query("LOCK TABLE public.bootstrap_metadata,public.schema_migrations,public.installation_permit_consumption,public.config_revision,public.active_config,public.config_audit IN SHARE ROW EXCLUSIVE MODE")
        .execute(&mut *tx).await.map_err(|_| error("FT_ACTIVE_BASE_INVALID"))?;
    let metadata: Vec<(String,String,String,i64)> = sqlx::query_as("SELECT deployment_id,phase0_checksum::text,state,version FROM public.bootstrap_metadata FOR UPDATE")
        .fetch_all(&mut *tx).await.map_err(|_| error("FT_ACTIVE_BASE_INVALID"))?;
    if metadata
        != vec![(
            permit.deployment_id.clone(),
            integrity.phase0_checksum().to_owned(),
            "INSTALLED".into(),
            1,
        )]
    {
        return Err(error("FT_ACTIVE_BASE_INVALID"));
    }
    let history: Vec<(i64,String,String,String,bool)> = sqlx::query_as("SELECT version,checksum::text,release_id,status,finished_at IS NOT NULL AND finished_at>=started_at FROM public.schema_migrations ORDER BY version")
        .fetch_all(&mut *tx).await.map_err(|_| error("FT_ACTIVE_BASE_INVALID"))?;
    let expected: Vec<_> = integrity
        .numbered_sql()
        .iter()
        .map(|sql| {
            (
                sql.sequence() as i64,
                sql.checksum().to_owned(),
                integrity.release_id().to_owned(),
                "APPLIED".to_owned(),
                true,
            )
        })
        .collect();
    if history != expected {
        return Err(error("FT_ACTIVE_MIGRATIONS_INVALID"));
    }
    if !crate::postgres::inspection::observe_bootstrap_catalog(&mut *tx)
        .await
        .map_err(|_| error("FT_ACTIVE_BASE_INVALID"))?
    {
        return Err(error("FT_ACTIVE_BASE_INVALID"));
    }
    // Canonical Phase0 column layout, including types, nullability and order.
    // Do not accept the incompatible historical install.rs Phase0 variant.
    for (table, expected) in [
        (
            "schema_migrations",
            "version:int8:0:true,checksum:bpchar:68:true,release_id:varchar:132:true,started_at:timestamptz:-1:true,finished_at:timestamptz:-1:false,status:text:-1:true",
        ),
        (
            "bootstrap_metadata",
            "deployment_id:varchar:132:true,phase0_checksum:bpchar:68:true,state:text:-1:true,version:int8:0:true,created_at:timestamptz:-1:true",
        ),
        (
            "active_config",
            "deployment_id:varchar:132:true,version:int8:0:true,generation:int8:0:true",
        ),
    ] {
        let actual: Option<String> = sqlx::query_scalar("SELECT string_agg(a.attname||':'||t.typname||':'||CASE WHEN a.atttypmod=-1 AND t.typname IN ('int8') THEN '0' ELSE a.atttypmod::text END||':'||a.attnotnull::text,',' ORDER BY a.attnum) FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace JOIN pg_catalog.pg_attribute a ON a.attrelid=c.oid JOIN pg_catalog.pg_type t ON t.oid=a.atttypid WHERE n.nspname='public' AND c.relname=$1 AND c.relkind='r' AND a.attnum>0 AND NOT a.attisdropped")
            .bind(table).fetch_one(&mut *tx).await.map_err(|_| error("FT_ACTIVE_BASE_INVALID"))?;
        if actual.as_deref() != Some(expected) {
            return Err(error("FT_ACTIVE_BASE_INVALID"));
        }
    }
    let clean: bool = sqlx::query_scalar("SELECT NOT EXISTS(SELECT 1 FROM public.config_audit) AND NOT EXISTS(SELECT 1 FROM public.process_config_application) AND NOT EXISTS(SELECT 1 FROM public.crypto_key_generation) AND NOT EXISTS(SELECT 1 FROM dev10_identity.session) AND NOT EXISTS(SELECT 1 FROM dev10_identity.internal_identity) AND NOT EXISTS(SELECT 1 FROM dev10_identity.provider_binding) AND NOT EXISTS(SELECT 1 FROM dev11_mfa.state)")
        .fetch_one(&mut *tx).await.map_err(|_| error("FT_ACTIVE_BASE_INVALID"))?;
    if !clean {
        return Err(error("FT_ACTIVE_BASE_NOT_CLEAN"));
    }
    sqlx::query("INSERT INTO public.installation_permit_consumption(permit_id,deployment_id,config_digest,release_manifest_sha256,release_authorization_sha256,migration_target,migration_plan_sha256,phase0_checksum,source_tree,issuer_id,key_id,consumed_at,permit_expires_at,receipt_id) VALUES($1,$2,$3,$4,$5,3,$6,$7,$8,$9,$10,clock_timestamp(),$11::text::timestamptz,$12)")
        .bind(&permit.permit_id).bind(&permit.deployment_id).bind(&digest).bind(integrity.release_manifest_sha256()).bind(&authorization_digest).bind(integrity.migration_plan_sha256()).bind(integrity.phase0_checksum()).bind(integrity.source_tree()).bind(issuer).bind(key).bind(&permit.expires_at).bind(&receipt)
        .execute(&mut *tx).await.map_err(|_| error("FT_ACTIVE_CONSUMPTION_FAILED"))?;
    sqlx::query("INSERT INTO public.config_revision(deployment_id,version,expected_parent,digest,normalized_config,installation_receipt_id,created_at,status) VALUES($1,1,0,$2,$3::text::jsonb,$4,clock_timestamp(),'ACTIVE')")
        .bind(&permit.deployment_id).bind(&digest).bind(&canonical).bind(&receipt).execute(&mut *tx).await.map_err(|_| error("FT_ACTIVE_REVISION_FAILED"))?;
    sqlx::query(
        "INSERT INTO public.active_config(deployment_id,version,generation) VALUES($1,1,1)",
    )
    .bind(&permit.deployment_id)
    .execute(&mut *tx)
    .await
    .map_err(|_| error("FT_ACTIVE_POINTER_FAILED"))?;
    sqlx::query("INSERT INTO public.config_audit(audit_id,deployment_id,config_version,digest,authority_ref,action,occurred_at) VALUES($1,$2,1,$3,$4,'FT_INITIAL_ACTIVE_V1',clock_timestamp())")
        .bind(&audit).bind(&permit.deployment_id).bind(&digest).bind(&permit.permit_id).execute(&mut *tx).await.map_err(|_| error("FT_ACTIVE_AUDIT_FAILED"))?;
    // Trust withdrawal/config or signed input changes before consumption close
    // the transaction. Never fabricate READY metadata or historical authority.
    let current = verify_installed_release_identity(authorization, release_trust)
        .map_err(|_| error("FT_ACTIVE_RELEASE_CHANGED"))?;
    let end: i64 =
        sqlx::query_scalar("SELECT floor(extract(epoch FROM clock_timestamp()))::bigint")
            .fetch_one(&mut *tx)
            .await
            .map_err(|_| error("FT_ACTIVE_DATABASE_FAILED"))?;
    if read(authorization)? != auth_bytes
        || read(&dir.join("permit.json"))? != permit_bytes
        || current.deployment_id() != verified.deployment_id()
        || current.release().integrity().release_manifest_sha256()
            != integrity.release_manifest_sha256()
    {
        return Err(error("FT_ACTIVE_RELEASE_CHANGED"));
    }
    install::verify_installation_permit(&permit, end)
        .map_err(|_| error("FT_ACTIVE_PERMIT_INVALID"))?;
    ft_op::verify(dir, &digest, end).map_err(|_| error("FT_ACTIVE_OP_INVALID"))?;
    ft_recovery::verify(dir, verified.deployment_id())
        .map_err(|_| error("FT_ACTIVE_RECOVERY_INVALID"))?;
    tx.commit()
        .await
        .map_err(|_| error("FT_ACTIVE_COMMIT_UNCERTAIN"))?;
    Ok(receipt)
}

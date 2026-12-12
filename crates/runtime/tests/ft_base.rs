//! Precompiled closed operator entry. No DB action in ordinary cargo test.
#![cfg(all(feature = "ft-provisioning", target_os = "linux"))]
use genezis_runtime::{
    config,
    core_ops::ft_base,
    postgres::{ConnectionParameters, PostgresConnection, PrimaryTarget, TlsPolicy},
    secret_resolver::{SecretRef, SecretResolver},
};
fn required(key: &str) -> Result<String, &'static str> {
    std::env::var(key)
        .ok()
        .filter(|s| !s.is_empty())
        .ok_or("FT_BASE_INPUT_REQUIRED")
}
async fn operator_run() -> Result<(), &'static str> {
    if required("GENEZIS_FT_PROFILE")? != "operator-v1" {
        return Err("FT_BASE_PROFILE_REQUIRED");
    }
    let bytes =
        std::fs::read(required("GENEZIS_FT_BASE_CONFIG")?).map_err(|_| "FT_BASE_CONFIG_INVALID")?;
    let cfg = config::from_bytes(&bytes).map_err(|_| "FT_BASE_CONFIG_INVALID")?;
    let root = cfg
        .value("secrets_root")
        .and_then(|v| v.as_str())
        .ok_or("FT_BASE_CONFIG_INVALID")?;
    let mut resolver =
        SecretResolver::open(std::path::Path::new(root), cfg.config_version().clone())
            .map_err(|_| "FT_BASE_SECRET_UNAVAILABLE")?;
    let reference = SecretRef::parse(&required("GENEZIS_FT_BASE_DB_REF")?)
        .map_err(|_| "FT_BASE_SECRET_UNAVAILABLE")?;
    let credential = resolver
        .resolve(&reference, cfg.config_version())
        .map_err(|_| "FT_BASE_SECRET_UNAVAILABLE")?;
    let database = required("GENEZIS_FT_BASE_DATABASE")?;
    let port = required("GENEZIS_FT_BASE_PORT")?
        .parse::<u16>()
        .map_err(|_| "FT_BASE_DATABASE_INVALID")?;
    let target = PrimaryTarget::new(&required("GENEZIS_FT_BASE_HOST")?, port, &database)
        .map_err(|_| "FT_BASE_DATABASE_INVALID")?;
    let ca = std::fs::read(required("GENEZIS_FT_BASE_CA")?).map_err(|_| "FT_BASE_TLS_INVALID")?;
    let tls = TlsPolicy::verify_full(&ca).map_err(|_| "FT_BASE_TLS_INVALID")?;
    let params = ConnectionParameters::from_resolved(&credential, &target, &tls)
        .map_err(|_| "FT_BASE_DATABASE_INVALID")?;
    let mut db = PostgresConnection::connect(params)
        .await
        .map_err(|_| "FT_BASE_DATABASE_UNAVAILABLE")?;
    let auth = required("GENEZIS_FT_BASE_AUTHORIZATION")?;
    let trust = required("GENEZIS_FT_BASE_RELEASE_TRUST")?;
    let outcome = ft_base::initialize_operator_base(
        &mut db,
        &cfg,
        std::path::Path::new(&auth),
        std::path::Path::new(&trust),
        &database,
    )
    .await;
    db.close()
        .await
        .map_err(|_| "FT_BASE_DATABASE_UNAVAILABLE")?;
    outcome.map_err(|e| e.code())?;
    println!("FT_BASE_INITIALIZED=true");
    Ok(())
}
#[tokio::test]
#[ignore = "explicit root operator entry, fresh dedicated DB only"]
async fn operator_initialize() {
    if let Err(code) = operator_run().await {
        eprintln!("{code}");
        panic!("FT_BASE_OPERATOR_FAILED")
    }
}

//! Precompiled closed operator entry. No DB action in ordinary cargo test.
#![cfg(all(feature = "ft-provisioning", target_os = "linux"))]
use genezis_runtime::{
    config,
    core_ops::{ft_active, ft_base},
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
    let action = std::env::var("GENEZIS_FT_BASE_ACTION").unwrap_or_else(|_| "initialize".into());
    let trust_dir = if action == "activate" {
        let dir = std::path::PathBuf::from(required("GENEZIS_FT_BASE_INITIAL_TRUST")?);
        let runtime = std::path::PathBuf::from(required("GENEZIS_FT_BASE_RUNTIME_DIR")?);
        // The exact genuine inputs verified by S1/S5 must be the service inputs.
        use std::os::unix::fs::MetadataExt;
        for name in ["op-authority.json", "recovery.json", "recovery-trust.json"] {
            let installed = runtime.join(name);
            let metadata = std::fs::symlink_metadata(&installed)
                .map_err(|_| "FT_INITIAL_RUNTIME_INPUT_MISMATCH")?;
            if !metadata.is_file()
                || metadata.uid() != 10001
                || metadata.mode() & 0o7777 != 0o600
                || std::fs::read(&installed).map_err(|_| "FT_INITIAL_RUNTIME_INPUT_MISMATCH")?
                    != std::fs::read(dir.join(name))
                        .map_err(|_| "FT_INITIAL_RUNTIME_INPUT_MISMATCH")?
            {
                return Err("FT_INITIAL_RUNTIME_INPUT_MISMATCH");
            }
        }
        if std::fs::read(runtime.join("ft.pilot.json"))
            .map_err(|_| "FT_INITIAL_RUNTIME_INPUT_MISMATCH")?
            != bytes
        {
            return Err("FT_INITIAL_RUNTIME_INPUT_MISMATCH");
        }
        Some(dir)
    } else if action == "initialize" {
        None
    } else {
        return Err("FT_BASE_ACTION_INVALID");
    };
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
    let outcome = if let Some(dir) = trust_dir {
        ft_active::activate(
            &mut db,
            &bytes,
            std::path::Path::new(&auth),
            std::path::Path::new(&trust),
            &database,
            &dir,
        )
        .await
        .map(|_| ())
        .map_err(|code| {
            if code == "FT_ALREADY_ACTIVE" {
                "FT_ALREADY_ACTIVE"
            } else {
                "FT_INITIAL_ACTIVATION_FAILED"
            }
        })
    } else {
        ft_base::initialize_operator_base(
            &mut db,
            &cfg,
            std::path::Path::new(&auth),
            std::path::Path::new(&trust),
            &database,
        )
        .await
        .map(|_| ())
        .map_err(|e| e.code())
    };
    db.close()
        .await
        .map_err(|_| "FT_BASE_DATABASE_UNAVAILABLE")?;
    outcome?;
    if action == "activate" {
        println!("FT_INITIAL_ACTIVE=true");
    } else {
        println!("FT_BASE_INITIALIZED=true");
    }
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

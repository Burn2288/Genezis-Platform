//! Explicit offline first installation only. Never called by serve or restore.
use super::{BrowserSessionRuntimeConfig, BrowserSessionService};
use crate::core_ops::CliCommandOutput;
use std::{fs, path::Path};

pub async fn run(config: &Path, ca: &Path, secrets: &Path, parent: &Path) -> CliCommandOutput {
    match prepare(config, ca, secrets, parent).await {
        Ok(()) => CliCommandOutput {
            exit_code: 0,
            stdout: "FT_PRIVACY_INITIALIZED\n".into(),
            stderr: String::new(),
        },
        Err(code) => CliCommandOutput::err(78, code),
    }
}

async fn prepare(config: &Path, ca: &Path, secrets: &Path, parent: &Path) -> Result<(), &'static str> {
    let config = crate::config::from_reader(fs::File::open(config).map_err(|_| "FT_CONFIG_OPEN")?)
        .map_err(|_| "FT_CONFIG_INVALID")?;
    if config.environment() != "pilot"
        || std::env::var_os("DEV22_PRIVATE_STORAGE_DIR").is_some()
        || std::env::var_os("DEV22_PRIVACY_STORAGE_ROOT").is_some()
    {
        return Err("FT_PRIVACY_SETUP_CONTEXT");
    }
    let service = BrowserSessionService::new(BrowserSessionRuntimeConfig {
        deployment_id: config.deployment_id().as_str().to_owned(),
        sslrootcert: Some(ca.to_owned()),
        secrets_dir: secrets.to_owned(),
        db_dsn_env: String::new(),
        allow_synthetic_host_secrets: false,
    })
    .map_err(|_| "FT_PRIVACY_CONFIG")?
    .with_static_config(&config);
    let (mut uow, _) = service.open_uow_and_mac_key().await.map_err(|_| "FT_PRIVACY_DB")?;
    // Never insert a missing state row. Keep the lock through exclusive creation.
    let payload = uow.mfa_kernel().run(|conn| Box::pin(async move {
        sqlx::query_scalar::<_, String>(
            "SELECT payload::text FROM dev11_mfa.state WHERE id='isolated-functional' FOR UPDATE NOWAIT",
        ).fetch_one(conn).await
    })).await;
    let result = payload.map_err(|_| "FT_PRIVACY_LOCK").and_then(|raw| {
        check_state(&raw)?;
        if fs::read_dir(parent).map_err(|_| "FT_PRIVACY_PARENT")?.next().is_some() {
            return Err("FT_PRIVACY_PARENT_NOT_EMPTY");
        }
        crate::privacy::store::create_fresh_pilot_root(&parent.join("store"))
            .map_err(|_| "FT_PRIVACY_CREATE")
    });
    uow.rollback().await.map_err(|_| "FT_PRIVACY_UNLOCK")?;
    result
}

fn check_state(raw: &str) -> Result<(), &'static str> {
    #[derive(serde::Deserialize)]
    struct Required {
        privacy: crate::privacy::model::PrivacyState,
        portal: crate::core_ops::portal::model::PortalState,
    }
    let s: Required = serde_json::from_str(raw).map_err(|_| "FT_PRIVACY_STATE")?;
    if s.privacy != Default::default() || s.portal.profile_delete_watermark != 0
        || s.portal.profile_cache_ack_generation != 0
        || s.portal.profiles.values().any(|p| p.deleted || p.deleted_at_secs.is_some())
    {
        return Err("FT_PRIVACY_PRIOR_ACTIVITY");
    }
    Ok(())
}

#[test]
fn privacy_setup_requires_pristine_state() {
    let mut state = crate::mfa::MfaState::default();
    assert!(check_state("{}").is_err());
    assert!(check_state(&serde_json::to_string(&state).unwrap()).is_ok());
    state.privacy.next_seq = 1;
    assert_eq!(check_state(&serde_json::to_string(&state).unwrap()), Err("FT_PRIVACY_PRIOR_ACTIVITY"));
}

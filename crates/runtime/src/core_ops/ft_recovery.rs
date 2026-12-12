//! Initial public recovery trust for the isolated operator-v1 profile only.
//! Never generates a private key and never resets an existing recovery state.
#![cfg(all(feature = "ft-provisioning", target_os = "linux"))]

use super::{authority_port, restore_budget::RecoveryControlStore};
use base64::{Engine, engine::general_purpose::STANDARD};
use ed25519_dalek::VerifyingKey;
use serde_json::Value;
use std::{
    fs,
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::{Component, Path},
};

type Result<T> = std::result::Result<T, String>;
fn err(code: &str) -> String {
    code.to_owned()
}

fn protected_dir(dir: &Path) -> Result<()> {
    if std::env::var("GENEZIS_FT_PROFILE").as_deref() != Ok("operator-v1") {
        return Err(err("FT_RECOVERY_PROFILE_REQUIRED"));
    }
    if !dir.is_absolute() {
        return Err(err("FT_RECOVERY_PATH_INVALID"));
    }
    let mut prefix = std::path::PathBuf::new();
    for component in dir.components() {
        if matches!(component, Component::ParentDir | Component::CurDir) {
            return Err(err("FT_RECOVERY_PATH_INVALID"));
        }
        prefix.push(component);
        let meta =
            fs::symlink_metadata(&prefix).map_err(|_| err("FT_RECOVERY_DIRECTORY_INVALID"))?;
        if !meta.is_dir() || meta.file_type().is_symlink() {
            return Err(err("FT_RECOVERY_DIRECTORY_INVALID"));
        }
    }
    let meta = fs::symlink_metadata(dir).map_err(|_| err("FT_RECOVERY_DIRECTORY_INVALID"))?;
    let uid = fs::metadata("/proc/self")
        .map_err(|_| err("FT_RECOVERY_OWNER_UNAVAILABLE"))?
        .uid();
    if meta.uid() != uid || meta.mode() & 0o077 != 0 {
        return Err(err("FT_RECOVERY_DIRECTORY_UNPROTECTED"));
    }
    Ok(())
}

fn read_private(path: &Path) -> Result<Vec<u8>> {
    let meta = fs::symlink_metadata(path).map_err(|_| err("FT_RECOVERY_FILE_MISSING"))?;
    let parent = path
        .parent()
        .ok_or_else(|| err("FT_RECOVERY_PATH_INVALID"))?;
    let owner = fs::metadata(parent).map_err(|_| err("FT_RECOVERY_DIRECTORY_INVALID"))?;
    if !meta.is_file()
        || meta.file_type().is_symlink()
        || meta.uid() != owner.uid()
        || meta.mode() & 0o077 != 0
        || meta.len() > 128 * 1024
    {
        return Err(err("FT_RECOVERY_FILE_UNPROTECTED"));
    }
    fs::read(path).map_err(|_| err("FT_RECOVERY_FILE_READ"))
}

fn cold_pin(dir: &Path) -> Result<String> {
    let pins: Value = serde_json::from_slice(&read_private(&dir.join("pins.json"))?)
        .map_err(|_| err("FT_RECOVERY_PINS_INVALID"))?;
    // The exception applies only with both explicit process opt-ins and the
    // exact single-owner public pins format. Missing mode keeps the dual path.
    let roles: &[&str] = match std::env::var("GENEZIS_FT_INITIAL_MODE") {
        Ok(mode) if mode == "single-owner-v1" => {
            let object = pins
                .as_object()
                .ok_or_else(|| err("FT_RECOVERY_PINS_INVALID"))?;
            if object.len() != 3
                || object.get("mode").and_then(Value::as_str) != Some("single-owner-v1")
            {
                return Err(err("FT_RECOVERY_MODE_MISMATCH"));
            }
            &["issuer", "cold"]
        }
        Err(std::env::VarError::NotPresent) => {
            if pins.get("mode").is_some() {
                return Err(err("FT_RECOVERY_MODE_MISMATCH"));
            }
            &["issuer", "requester", "authorizer", "cold"]
        }
        _ => return Err(err("FT_RECOVERY_MODE_INVALID")),
    };
    let mut keys = Vec::new();
    let mut cold = None;
    for &role in roles {
        let pin = pins
            .get(role)
            .and_then(Value::as_str)
            .ok_or_else(|| err("FT_RECOVERY_PINS_INVALID"))?;
        let bytes: [u8; 32] = STANDARD
            .decode(pin)
            .map_err(|_| err("FT_RECOVERY_PINS_INVALID"))?
            .try_into()
            .map_err(|_| err("FT_RECOVERY_PINS_INVALID"))?;
        let key = VerifyingKey::from_bytes(&bytes).map_err(|_| err("FT_RECOVERY_PINS_INVALID"))?;
        if key.is_weak() || keys.contains(&bytes) {
            return Err(err("FT_RECOVERY_PINS_NOT_INDEPENDENT"));
        }
        keys.push(bytes);
        if role == "cold" {
            cold = Some(STANDARD.encode(bytes));
        }
    }
    cold.ok_or_else(|| err("FT_RECOVERY_PINS_INVALID"))
}

/// Creates new recovery state and public cold trust, without replacing any output.
/// A failed preparation remains closed; it must not be retried as a reset.
pub fn prepare(dir: &Path, deployment: &str) -> Result<()> {
    protected_dir(dir)?;
    let cold = cold_pin(dir)?;
    for name in ["recovery.json", "recovery-trust.json"] {
        match fs::symlink_metadata(dir.join(name)) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            _ => return Err(err("FT_RECOVERY_ALREADY_EXISTS")),
        }
    }
    // Exclusive persistent staging directory also serializes preparation. Native
    // writers operate here; hard-link publication cannot overwrite final files.
    let staging = dir.join(".ft-recovery-new");
    fs::DirBuilder::new()
        .mode(0o700)
        .create(&staging)
        .map_err(|_| err("FT_RECOVERY_ALREADY_EXISTS"))?;
    authority_port::write_cold_recovery_trust(
        &staging.join("recovery-trust.json"),
        deployment,
        &cold,
    )
    .map_err(|_| err("FT_RECOVERY_TRUST_CREATE_FAILED"))?;
    RecoveryControlStore::genesis()
        .save(&staging.join("recovery.json"))
        .map_err(|_| err("FT_RECOVERY_GENESIS_CREATE_FAILED"))?;
    for name in ["recovery-trust.json", "recovery.json"] {
        fs::hard_link(staging.join(name), dir.join(name))
            .map_err(|_| err("FT_RECOVERY_PUBLISH_FAILED"))?;
    }
    fs::File::open(dir)
        .and_then(|f| f.sync_all())
        .map_err(|_| err("FT_RECOVERY_SYNC_FAILED"))?;
    verify(dir, deployment)
}

/// Verification is for first activation only: any later recovery state is rejected.
pub fn verify(dir: &Path, deployment: &str) -> Result<()> {
    protected_dir(dir)?;
    let cold = cold_pin(dir)?;
    read_private(&dir.join("recovery-trust.json"))?;
    let trust = authority_port::load_cold_recovery_trust(&dir.join("recovery-trust.json"))
        .map_err(|_| err("FT_RECOVERY_TRUST_INVALID"))?;
    if trust.deployment_id != deployment
        || trust.public_key_b64 != cold
        || trust.issuer_id != authority_port::DEFAULT_COLD_RECOVERY_ISSUER_ID
        || trust.key_id != authority_port::DEFAULT_COLD_RECOVERY_KEY_ID
    {
        return Err(err("FT_RECOVERY_TRUST_MISMATCH"));
    }
    let actual: Value = serde_json::from_slice(&read_private(&dir.join("recovery.json"))?)
        .map_err(|_| err("FT_RECOVERY_STATE_INVALID"))?;
    let genesis = serde_json::to_value(RecoveryControlStore::genesis())
        .map_err(|_| err("FT_RECOVERY_GENESIS_INVALID"))?;
    if actual != genesis {
        return Err(err("FT_RECOVERY_NOT_GENESIS"));
    }
    Ok(())
}

//! Offline, explicit operator-v1 initial trust. No DB, server, generated keys or grants.
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
mod cli {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use ed25519_dalek::{Signer, SigningKey};
    use genezis_runtime::{
        config,
        core_ops::{authority_port::ft_op, config_native, ft_recovery, install},
    };
    use serde_json::Value;
    use std::{
        collections::BTreeMap,
        fs::{self, OpenOptions},
        io::{Read, Write},
        os::unix::fs::{MetadataExt, OpenOptionsExt},
        path::{Component, Path, PathBuf},
    };
    type Result<T> = std::result::Result<T, &'static str>;
    fn protected(p: &Path, directory: bool) -> Result<()> {
        if !p.is_absolute()
            || p.components()
                .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
        {
            return Err("FT_TRUST_PATH_INVALID");
        }
        for ancestor in p.ancestors() {
            let m = fs::symlink_metadata(ancestor).map_err(|_| "FT_TRUST_PATH_INVALID")?;
            if m.file_type().is_symlink() || m.uid() != 0 || m.mode() & 0o022 != 0 {
                return Err("FT_TRUST_CUSTODY_INVALID");
            }
        }
        let m = fs::symlink_metadata(p).map_err(|_| "FT_TRUST_PATH_INVALID")?;
        if (directory && (!m.is_dir() || m.mode() & 0o077 != 0))
            || (!directory && (!m.is_file() || m.mode() & 0o7777 != 0o600))
        {
            return Err("FT_TRUST_CUSTODY_INVALID");
        }
        Ok(())
    }
    fn read(p: &Path) -> Result<Vec<u8>> {
        protected(p, false)?;
        let mut file = OpenOptions::new()
            .read(true)
            .custom_flags(0o400000)
            .open(p)
            .map_err(|_| "FT_TRUST_INPUT_INVALID")?; // Linux O_NOFOLLOW.
        let mut bytes = Vec::new();
        Read::by_ref(&mut file)
            .take(1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "FT_TRUST_INPUT_INVALID")?;
        if bytes.len() > 1024 * 1024 {
            return Err("FT_TRUST_INPUT_INVALID");
        }
        Ok(bytes)
    }
    fn json(p: &Path) -> Result<Value> {
        serde_json::from_slice(&read(p)?).map_err(|_| "FT_TRUST_INPUT_INVALID")
    }
    fn exclusive(p: &Path, bytes: &[u8]) -> Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(p)
            .map_err(|_| "FT_TRUST_OUTPUT_EXISTS_OR_INVALID")?;
        file.write_all(bytes)
            .and_then(|_| file.sync_all())
            .map_err(|_| "FT_TRUST_WRITE_FAILED")
    }
    fn required<'a>(args: &'a BTreeMap<String, String>, key: &str) -> Result<&'a str> {
        args.get(key)
            .map(String::as_str)
            .filter(|s| !s.is_empty())
            .ok_or("FT_TRUST_ARGUMENT_INVALID")
    }
    fn key(path: &Path, pins: &Value, role: &str) -> Result<SigningKey> {
        let mut bytes = read(path)?;
        let decoded = STANDARD
            .decode(bytes.trim_ascii())
            .map_err(|_| "FT_TRUST_KEY_INVALID");
        bytes.fill(0);
        let mut decoded = decoded?;
        let mut seed: [u8; 32] = decoded
            .as_slice()
            .try_into()
            .map_err(|_| "FT_TRUST_KEY_INVALID")?;
        decoded.fill(0);
        let key = SigningKey::from_bytes(&seed);
        seed.fill(0);
        if pins.get(role).and_then(Value::as_str)
            != Some(STANDARD.encode(key.verifying_key().as_bytes()).as_str())
        {
            return Err("FT_TRUST_KEY_PIN_MISMATCH");
        }
        Ok(key)
    }
    fn initial_mode() -> Result<bool> {
        match std::env::var("GENEZIS_FT_INITIAL_MODE") {
            Err(std::env::VarError::NotPresent) => Ok(false),
            Ok(value) if value == "single-owner-v1" => Ok(true),
            _ => Err("FT_TRUST_INITIAL_MODE_INVALID"),
        }
    }
    fn pins_check(pins: &Value, single: bool) -> Result<()> {
        let fields = pins.as_object().ok_or("FT_TRUST_PINS_INVALID")?;
        if single {
            if fields.len() != 3
                || pins.get("mode").and_then(Value::as_str) != Some("single-owner-v1")
            {
                return Err("FT_TRUST_PINS_INVALID");
            }
        } else if fields.len() != 6 {
            return Err("FT_TRUST_PINS_INVALID");
        }
        let roles: &[&str] = if single {
            &["issuer", "cold"]
        } else {
            &["issuer", "requester", "authorizer", "cold"]
        };
        let mut keys = Vec::new();
        for &role in roles {
            let raw = pins
                .get(role)
                .and_then(Value::as_str)
                .ok_or("FT_TRUST_PINS_INVALID")?;
            let decoded = STANDARD.decode(raw).map_err(|_| "FT_TRUST_PINS_INVALID")?;
            if decoded.len() != 32 || keys.contains(&decoded) {
                return Err("FT_TRUST_PINS_INVALID");
            }
            keys.push(decoded);
        }
        if single {
            return Ok(());
        }
        let requester = pins
            .get("requester_id")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or("FT_TRUST_PINS_INVALID")?;
        let authorizer = pins
            .get("authorizer_id")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or("FT_TRUST_PINS_INVALID")?;
        if requester == authorizer {
            return Err("FT_TRUST_PINS_INVALID");
        }
        Ok(())
    }
    pub fn run() -> Result<()> {
        let status =
            fs::read_to_string("/proc/self/status").map_err(|_| "FT_TRUST_OPERATOR_REQUIRED")?;
        if std::env::var("GENEZIS_FT_PROFILE").as_deref() != Ok("operator-v1")
            || !status
                .lines()
                .any(|l| l.starts_with("Uid:") && l.split_whitespace().nth(2) == Some("0"))
        {
            return Err("FT_TRUST_OPERATOR_REQUIRED");
        }
        let single = initial_mode()?;
        let mut iter = std::env::args().skip(1);
        let command = iter.next().ok_or("FT_TRUST_ARGUMENT_INVALID")?;
        let mut args = BTreeMap::new();
        while let Some(name) = iter.next() {
            if ![
                "--dir",
                "--config",
                "--authorization",
                "--database",
                "--key-file",
                "--role",
            ]
            .contains(&name.as_str())
            {
                return Err("FT_TRUST_ARGUMENT_INVALID");
            }
            let value = iter.next().ok_or("FT_TRUST_ARGUMENT_INVALID")?;
            if args.insert(name, value).is_some() {
                return Err("FT_TRUST_ARGUMENT_INVALID");
            }
        }
        let dir = PathBuf::from(required(&args, "--dir")?);
        protected(&dir, true)?;
        let bytes = read(Path::new(required(&args, "--config")?))?;
        let cfg = config::from_bytes(&bytes).map_err(|_| "FT_TRUST_CONFIG_INVALID")?;
        if cfg.environment() != "pilot" {
            return Err("FT_TRUST_CONFIG_INVALID");
        }
        let config_value: Value =
            serde_json::from_slice(&bytes).map_err(|_| "FT_TRUST_CONFIG_INVALID")?;
        let (_, digest) = config_native::canonicalize_config_json(&config_value)
            .map_err(|_| "FT_TRUST_CONFIG_INVALID")?;
        if config_value.get("config_version").and_then(Value::as_u64) != Some(1) {
            return Err("FT_TRUST_CONFIG_INVALID");
        }
        let pins = json(&dir.join("pins.json"))?;
        pins_check(&pins, single)?;
        if single
            && (fs::symlink_metadata(dir.join("requester.sig")).is_ok()
                || fs::symlink_metadata(dir.join("authorizer.sig")).is_ok())
        {
            return Err("FT_TRUST_PINS_INVALID");
        }
        if single && command == "sign" {
            return Err("FT_TRUST_SIGN_NOT_ALLOWED_SINGLE");
        }
        let elapsed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| "FT_TRUST_CLOCK_INVALID")?;
        let seconds = i64::try_from(elapsed.as_secs()).map_err(|_| "FT_TRUST_CLOCK_INVALID")?;
        let now = chrono::DateTime::<chrono::Utc>::from_timestamp(seconds, elapsed.subsec_nanos())
            .ok_or("FT_TRUST_CLOCK_INVALID")?;
        if command == "issue" {
            let auth = json(Path::new(required(&args, "--authorization")?))?;
            if auth.get("deployment_id").and_then(Value::as_str)
                != Some(cfg.deployment_id().as_str())
            {
                return Err("FT_TRUST_BINDING_INVALID");
            }
            let release = auth
                .get("release_id")
                .and_then(Value::as_str)
                .ok_or("FT_TRUST_BINDING_INVALID")?;
            let database = required(&args, "--database")?;
            let signing = key(Path::new(required(&args, "--key-file")?), &pins, "issuer")?;
            let mut challenge = [0u8; 32];
            getrandom::getrandom(&mut challenge).map_err(|_| "FT_TRUST_RANDOM_FAILED")?;
            let id = format!(
                "ft-initial-{}",
                challenge
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>()
            );
            let mut seed = signing.to_bytes();
            let signed = install::sign_installation_permit(
                &id,
                cfg.deployment_id().as_str(),
                database,
                1,
                release,
                3,
                &now.to_rfc3339(),
                &(now + chrono::Duration::minutes(15)).to_rfc3339(),
                seed,
            );
            seed.fill(0);
            let permit = signed.map_err(|_| "FT_TRUST_PERMIT_INVALID")?;
            install::verify_installation_permit(&permit, now.timestamp())
                .map_err(|_| "FT_TRUST_PERMIT_INVALID")?;
            let message = ft_op::signing_bytes(&permit, &pins, &digest, "issuer")
                .map_err(|_| "FT_TRUST_BINDING_INVALID")?;
            let signature = STANDARD.encode(signing.sign(&message).to_bytes());
            let raw = serde_json::to_vec(&permit).map_err(|_| "FT_TRUST_PERMIT_INVALID")?;
            exclusive(&dir.join("permit.json"), &raw)?;
            exclusive(&dir.join("issuer.sig"), signature.as_bytes())?;
            println!("FT_INITIAL_PERMIT_ISSUED");
            return Ok(());
        }
        let permit: install::SignedInstallationPermit =
            serde_json::from_slice(&read(&dir.join("permit.json"))?)
                .map_err(|_| "FT_TRUST_PERMIT_INVALID")?;
        if permit.deployment_id != cfg.deployment_id().as_str()
            || permit.config_version != 1
            || permit.schema_version != 3
        {
            return Err("FT_TRUST_BINDING_INVALID");
        }
        install::verify_installation_permit(&permit, now.timestamp())
            .map_err(|_| "FT_TRUST_PERMIT_INVALID")?;
        match command.as_str() {
            "sign" => {
                let role = required(&args, "--role")?;
                if !["requester", "authorizer"].contains(&role) {
                    return Err("FT_TRUST_ARGUMENT_INVALID");
                }
                let signing = key(Path::new(required(&args, "--key-file")?), &pins, role)?;
                let message = ft_op::signing_bytes(&permit, &pins, &digest, role)
                    .map_err(|_| "FT_TRUST_BINDING_INVALID")?;
                exclusive(
                    &dir.join(format!("{role}.sig")),
                    STANDARD
                        .encode(signing.sign(&message).to_bytes())
                        .as_bytes(),
                )?;
                println!("FT_INITIAL_ROLE_SIGNED");
            }
            "prepare" => {
                ft_op::prepare(&dir, &digest, now.timestamp())
                    .map_err(|_| "FT_TRUST_OP_PREPARE_FAILED")?;
                ft_recovery::prepare(&dir, cfg.deployment_id().as_str())
                    .map_err(|_| "FT_TRUST_RECOVERY_PREPARE_FAILED")?;
                ft_op::verify(&dir, &digest, now.timestamp())
                    .map_err(|_| "FT_TRUST_OP_VERIFY_FAILED")?;
                ft_recovery::verify(&dir, cfg.deployment_id().as_str())
                    .map_err(|_| "FT_TRUST_RECOVERY_VERIFY_FAILED")?;
                println!("FT_INITIAL_TRUST_PREPARED");
            }
            "verify" => {
                ft_op::verify(&dir, &digest, now.timestamp())
                    .map_err(|_| "FT_TRUST_OP_VERIFY_FAILED")?;
                ft_recovery::verify(&dir, cfg.deployment_id().as_str())
                    .map_err(|_| "FT_TRUST_RECOVERY_VERIFY_FAILED")?;
                println!("FT_INITIAL_TRUST_VERIFIED");
            }
            _ => return Err("FT_TRUST_ARGUMENT_INVALID"),
        }
        Ok(())
    }
}
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
fn main() {
    if let Err(code) = cli::run() {
        eprintln!("{code}");
        std::process::exit(78);
    }
}
#[cfg(not(all(feature = "ft-provisioning", target_os = "linux")))]
fn main() {
    eprintln!("FT_TRUST_PROFILE_REQUIRED");
    std::process::exit(78);
}

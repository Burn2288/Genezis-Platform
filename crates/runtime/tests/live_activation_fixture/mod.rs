//! Shared Wave3 infrastructure only. No owner/candidate/approval/READY seeds.
//! Targets must perform the actual protocol and call cleanup on every outcome.
use sqlx::{
    Connection, PgConnection,
    postgres::{PgConnectOptions, PgSslMode},
};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::{
    env, fmt, fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
};
pub type Result<T> = std::result::Result<T, FixtureError>;
#[derive(Debug)]
pub struct FixtureError(pub &'static str);
impl fmt::Display for FixtureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}
impl std::error::Error for FixtureError {}
fn err(_: impl fmt::Debug) -> FixtureError {
    FixtureError("LIVE_ACT_FIXTURE_OPERATION_FAILED")
}
pub const ENV_NAMES: &[&str] = &[
    "CORE_BIN",
    "NODE_BIN",
    "CHROME_BIN",
    "REPO_ROOT",
    "WORK_DIR",
    "SCREENSHOT_DIR",
    "E2E_SCRIPT",
    "DB_DSN",
    "PG_HOST",
    "PG_PORT",
    "PG_DB",
    "PG_USER",
    "PG_PASSWORD",
    "PG_CA_PATH",
    "SCHEMA_10",
    "SCHEMA_11",
    "RELEASE_ARCHIVE",
    "SOURCE_COMMIT",
    "SOURCE_TREE",
    "PLATFORM_BOT_TOKEN",
    "WEBHOOK_SECRET",
    "OWNER_TELEGRAM_USER_ID",
];
/// Private input container: intentionally no Debug/Serialize or environment dump.
pub struct Inputs {
    values: std::collections::BTreeMap<&'static str, String>,
}
impl Inputs {
    pub fn from_env() -> Result<Self> {
        let mut values = std::collections::BTreeMap::new();
        for key in ENV_NAMES {
            let v = env::var(format!("LIVE_ACT_{key}")).map_err(err)?;
            if v.is_empty() || v.contains('\0') {
                return Err(FixtureError("LIVE_ACT_INPUT_MISSING"));
            }
            values.insert(*key, v);
        }
        if values["PG_HOST"] != "127.0.0.1" {
            return Err(FixtureError("LIVE_ACT_NON_LOOPBACK_DB"));
        }
        Ok(Self { values })
    }
    pub fn get(&self, key: &str) -> Result<&str> {
        self.values
            .get(key)
            .map(String::as_str)
            .ok_or(FixtureError("LIVE_ACT_UNKNOWN_INPUT"))
    }
    pub fn path(&self, key: &str) -> Result<PathBuf> {
        Ok(PathBuf::from(self.get(key)?))
    }
    fn options(&self, database: &str) -> Result<PgConnectOptions> {
        Ok(PgConnectOptions::new_without_environment()
            .host(self.get("PG_HOST")?)
            .port(self.get("PG_PORT")?.parse().map_err(err)?)
            .username(self.get("PG_USER")?)
            .password(self.get("PG_PASSWORD")?)
            .database(database)
            .ssl_mode(PgSslMode::VerifyFull)
            .ssl_root_cert(self.path("PG_CA_PATH")?)
            .application_name("liveact-owned-fixture"))
    }
}
/// One target owns one fresh database/directory and its child processes.
pub struct TargetFixture {
    pub inputs: Inputs,
    pub work: PathBuf,
    database: String,
    children: Vec<Child>,
    cleaned: bool,
}
impl TargetFixture {
    pub async fn allocate(target: &str) -> Result<Self> {
        if !matches!(target, "security" | "functional") {
            return Err(FixtureError("LIVE_ACT_TARGET_INVALID"));
        }
        let inputs = Inputs::from_env()?;
        let mut random = [0u8; 12];
        getrandom::getrandom(&mut random).map_err(err)?;
        let suffix = random
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let database = format!("liveact_{target}_{suffix}");
        let work = inputs.path("WORK_DIR")?.join(&database);
        fs::create_dir(&work).map_err(err)?;
        fs::set_permissions(&work, fs::Permissions::from_mode(0o700)).map_err(err)?;
        let mut fixture = Self {
            inputs,
            work,
            database,
            children: Vec::new(),
            cleaned: false,
        };
        let mut admin =
            PgConnection::connect_with(&fixture.inputs.options(fixture.inputs.get("PG_DB")?)?)
                .await
                .map_err(err)?;
        // Identifier is derived exclusively from fixed target + CSPRNG lowercase hex.
        if sqlx::query(&format!("CREATE DATABASE {}", fixture.database))
            .execute(&mut admin)
            .await
            .is_err()
        {
            fixture.cleaned = true;
            return Err(FixtureError("LIVE_ACT_CREATE_DB_FAILED"));
        }
        admin.close().await.map_err(err)?;
        Ok(fixture)
    }
    pub fn database_name(&self) -> &str {
        &self.database
    }
    pub async fn connect(&self) -> Result<PgConnection> {
        PgConnection::connect_with(&self.inputs.options(&self.database)?)
            .await
            .map_err(err)
    }
    /// Strict SecretResolver leaf provisioner. No UID/mode fallback. Caller must
    /// supply a trusted parent chain (UID0/10001, no group/world write).
    pub fn write_private(&self, path: &Path, bytes: &[u8]) -> Result<()> {
        if !path.starts_with(&self.work) {
            return Err(FixtureError("LIVE_ACT_PRIVATE_PATH_OUTSIDE_TARGET"));
        }
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)
            .map_err(err)?;
        use std::io::Write;
        f.write_all(bytes).map_err(err)?;
        f.sync_all().map_err(err)?;
        if f.metadata().map_err(err)?.uid() != 10001 {
            std::os::unix::fs::chown(path, Some(10001), None).map_err(err)?;
        }
        let m = fs::symlink_metadata(path).map_err(err)?;
        if !m.is_file() || m.uid() != 10001 || m.mode() & 0o7777 != 0o600 {
            return Err(FixtureError("LIVE_ACT_SECRET_CUSTODY_INVALID"));
        }
        Ok(())
    }
    /// Explicit Node CLI: serve --config PRIVATE_JSON --ready PRIVATE_JSON.
    /// This launches actual loopback services; it does not install runtime trust.
    pub fn start_mock(&mut self, config: &Path, ready: &Path) -> Result<()> {
        let script = self
            .inputs
            .path("REPO_ROOT")?
            .join("docs/development/LIVE-ACTIVATION-01/live_activation_fixture.mjs");
        let child = Command::new(self.inputs.get("NODE_BIN")?)
            .arg(script)
            .args(["serve", "--config"])
            .arg(config)
            .arg("--ready")
            .arg(ready)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(err)?;
        self.children.push(child);
        Ok(())
    }
    /// Caller uses actual S1-published pilot arguments; no session-adapter flag.
    pub fn start_core(&mut self, args: &[String]) -> Result<()> {
        if args
            .iter()
            .any(|a| a.contains("functional-session-adapter"))
        {
            return Err(FixtureError("LIVE_ACT_SESSION_ADAPTER_FORBIDDEN"));
        }
        let child = Command::new(self.inputs.get("CORE_BIN")?)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(err)?;
        self.children.push(child);
        Ok(())
    }
    fn stop_children(&mut self) {
        for child in self.children.iter_mut().rev() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.children.clear();
    }
    pub async fn cleanup(&mut self) -> Result<()> {
        self.stop_children();
        let mut admin =
            PgConnection::connect_with(&self.inputs.options(self.inputs.get("PG_DB")?)?)
                .await
                .map_err(err)?;
        sqlx::query(&format!("DROP DATABASE {} WITH (FORCE)", self.database))
            .execute(&mut admin)
            .await
            .map_err(err)?;
        admin.close().await.map_err(err)?;
        fs::remove_dir_all(&self.work).map_err(err)?;
        self.cleaned = true;
        Ok(())
    }
}
impl Drop for TargetFixture {
    fn drop(&mut self) {
        self.stop_children();
        if !self.cleaned {
            // Parent runner also owns/removes the entire disposable PG container.
            let _ = fs::remove_dir_all(&self.work);
        }
    }
}

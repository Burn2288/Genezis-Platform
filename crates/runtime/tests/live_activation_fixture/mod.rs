//! Shared Wave3 infrastructure only. No owner/candidate/approval/READY seeds.
//! Targets must perform the actual protocol and call cleanup on every outcome.
use sqlx::{
    Connection, PgConnection,
    postgres::{PgConnectOptions, PgSslMode},
};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::{
    env, fmt, fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
};
/// Closed diagnostic protocol shared with the runner, never input data.
/// S2/S3 call before a phase; no value, URL or error body may be appended.
pub fn diagnostic_phase(code: &'static str) {
    match code {
        "prepare_namespace"
        | "prepare_database"
        | "prepare_tools"
        | "prepare_external"
        | "prepare_mock"
        | "prepare_release"
        | "prepare_pilot"
        | "prepare_legacy_base"
        | "prepare_config"
        | "prepare_resolver"
        | "prepare_verifier_mounts"
        | "prepare_signed_apply"
        | "prepare_recovery"
        | "prepare_core_start"
        | "prepare_core_ready"
        | "prepare_webapp_wire"
        | "prepare_complete"
        | "sec_prepare"
        | "sec_reviewer"
        | "sec_webhook"
        | "sec_webapp_replay"
        | "sec_oidc_trust"
        | "sec_request_boundary"
        | "sec_factor_review"
        | "sec_byob_scope"
        | "sec_provider_outcome"
        | "sec_secret_outputs"
        | "sec_cleanup"
        | "functional_prepare"
        | "functional_scenario"
        | "functional_cleanup" => {
            eprintln!("LIVE_ACT_PHASE={code}");
        }
        _ => {} // Unknown labels never enter even private diagnostic output.
    }
}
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
    core: Option<Child>,
    core_stderr: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
    browser_started: bool,
    mounts: Vec<PathBuf>,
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
            core: None,
            core_stderr: Default::default(),
            browser_started: false,
            mounts: Vec::new(),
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
        if !path.starts_with(&self.work)
            || path
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
        {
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
        let source = self
            .inputs
            .path("REPO_ROOT")?
            .join("docs/development/LIVE-ACTIVATION-01/live_activation_fixture.mjs");
        // Child UID10001 cannot traverse a runner-owned private checkout. Copy
        // identical public helper bytes beside the already copied Node/Core;
        // leave source pins, checkout parents and private input modes untouched.
        let script = self.work.join("tools/live_activation_fixture.mjs");
        fs::copy(source, &script).map_err(err)?;
        fs::set_permissions(&script, fs::Permissions::from_mode(0o644)).map_err(err)?;
        let child = Command::new(self.inputs.get("NODE_BIN")?)
            .arg(script)
            .args(["serve", "--config"])
            .arg(config)
            .arg("--ready")
            .arg(ready)
            .uid(10001)
            .gid(10001)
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
        if self.core.is_some() {
            return Err(FixtureError("LIVE_ACT_CORE_ALREADY_RUNNING"));
        }
        if args
            .iter()
            .any(|a| a.contains("functional-session-adapter"))
        {
            return Err(FixtureError("LIVE_ACT_SESSION_ADAPTER_FORBIDDEN"));
        }
        let child = Command::new("setpriv")
            .args([
                "--reuid=10001",
                "--regid=10001",
                "--clear-groups",
                "--inh-caps=+dac_read_search",
                "--ambient-caps=+dac_read_search",
            ])
            .arg(self.inputs.get("CORE_BIN")?)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(err)?;
        self.core = Some(child);
        Ok(())
    }
    fn stop_children(&mut self) {
        if let Some(mut core) = self.core.take() {
            let _ = core.kill();
            let _ = core.wait();
        }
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
        for path in self.mounts.drain(..).rev() {
            if !Command::new("umount")
                .arg(path)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map_err(err)?
                .success()
            {
                return Err(FixtureError("LIVE_ACT_VERIFIER_UNMOUNT_FAILED"));
            }
        }
        fs::remove_dir_all(&self.work).map_err(err)?;
        self.cleaned = true;
        Ok(())
    }
}
impl Drop for TargetFixture {
    fn drop(&mut self) {
        self.stop_children();
        if !self.cleaned {
            // Failure-path fallback uses a separate bounded runtime/thread,
            // never blocks the test's own executor waiting on itself. Success
            // evidence still requires explicit cleanup().await returning Ok.
            if let Ok(options) = self.inputs.options(self.inputs.get("PG_DB").unwrap_or("")) {
                let database = self.database.clone();
                let _ = std::thread::spawn(move || {
                    if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                    {
                        rt.block_on(async move {
                            let _ = tokio::time::timeout(
                                std::time::Duration::from_secs(20),
                                async move {
                                    if let Ok(mut admin) =
                                        PgConnection::connect_with(&options).await
                                    {
                                        let _ = sqlx::query(&format!(
                                            "DROP DATABASE IF EXISTS {database} WITH (FORCE)"
                                        ))
                                        .execute(&mut admin)
                                        .await;
                                        let _ = admin.close().await;
                                    }
                                },
                            )
                            .await;
                        });
                    }
                })
                .join();
            }
        }
        for path in self.mounts.drain(..).rev() {
            let _ = Command::new("umount")
                .arg(path)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        let _ = fs::remove_dir_all(&self.work);
    }
}

/// URLs are selectors for declared external mocks, never runtime authority.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MockReady {
    pub schema: String,
    pub gateway_url: String,
    pub oidc_url: String,
    pub jwks_url: String,
    pub bot_api_url: String,
}
impl TargetFixture {
    pub fn wait_mock_ready(&mut self, path: &Path) -> Result<MockReady> {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            if path.exists() {
                let m = fs::symlink_metadata(path).map_err(err)?;
                if !m.is_file() || m.mode() & 0o7777 != 0o600 || m.len() > 8192 {
                    return Err(FixtureError("LIVE_ACT_MOCK_READY_INVALID"));
                }
                let value: MockReady =
                    serde_json::from_slice(&fs::read(path).map_err(err)?).map_err(err)?;
                if value.schema != "LIVE_ACT_MOCK_READY_V1" {
                    return Err(FixtureError("LIVE_ACT_MOCK_READY_INVALID"));
                }
                for (raw, scheme) in [
                    (&value.gateway_url, "https"),
                    (&value.oidc_url, "https"),
                    (&value.jwks_url, "https"),
                    (&value.bot_api_url, "http"),
                ] {
                    let u = url::Url::parse(raw).map_err(err)?;
                    if u.scheme() != scheme
                        || u.host_str() != Some("127.0.0.1")
                        || u.port().is_none()
                        || !u.username().is_empty()
                        || u.password().is_some()
                        || u.query().is_some()
                        || u.fragment().is_some()
                    {
                        return Err(FixtureError("LIVE_ACT_MOCK_READY_INVALID"));
                    }
                }
                return Ok(value);
            }
            for child in &mut self.children {
                if child.try_wait().map_err(err)?.is_some() {
                    return Err(FixtureError("LIVE_ACT_MOCK_EXITED"));
                }
            }
            if std::time::Instant::now() >= deadline {
                return Err(FixtureError("LIVE_ACT_MOCK_TIMEOUT"));
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
    pub fn request(&self, input: &serde_json::Value) -> Result<serde_json::Value> {
        let mut random = [0u8; 12];
        getrandom::getrandom(&mut random).map_err(err)?;
        let stem = random
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let request = self.work.join(format!("request-{stem}.json"));
        let output = self.work.join(format!("response-{stem}.json"));
        self.write_private(&request, &serde_json::to_vec(input).map_err(err)?)?;
        let result = (|| {
            let script = self
                .inputs
                .path("REPO_ROOT")?
                .join("docs/development/LIVE-ACTIVATION-01/live_activation_fixture.mjs");
            let status = Command::new(self.inputs.get("NODE_BIN")?)
                .arg(script)
                .args(["request", "--input"])
                .arg(&request)
                .arg("--out")
                .arg(&output)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map_err(err)?;
            if !status.success() {
                return Err(FixtureError("LIVE_ACT_HTTP_REQUEST_FAILED"));
            }
            let m = fs::symlink_metadata(&output).map_err(err)?;
            if !m.is_file() || m.mode() & 0o7777 != 0o600 || m.len() > 3 * 1024 * 1024 {
                return Err(FixtureError("LIVE_ACT_HTTP_OUTPUT_INVALID"));
            }
            serde_json::from_slice(&fs::read(&output).map_err(err)?).map_err(err)
        })();
        let _ = fs::remove_file(request);
        let _ = fs::remove_file(output);
        result
    }
    pub fn database_dsn(&self) -> Result<String> {
        let mut u = url::Url::parse("postgresql://127.0.0.1/").map_err(err)?;
        u.set_port(Some(self.inputs.get("PG_PORT")?.parse().map_err(err)?))
            .map_err(err)?;
        u.set_username(self.inputs.get("PG_USER")?).map_err(err)?;
        u.set_password(Some(self.inputs.get("PG_PASSWORD")?))
            .map_err(err)?;
        u.set_path(&self.database);
        u.query_pairs_mut()
            .append_pair("sslmode", "verify-full")
            .append_pair("sslrootcert", self.inputs.get("PG_CA_PATH")?);
        Ok(u.to_string()) // private only; never Display/Debug/log
    }
    pub fn start_core_with_mock(
        &mut self,
        args: &[String],
        ready: &MockReady,
        ca: &Path,
    ) -> Result<()> {
        if self.core.is_some()
            || args
                .iter()
                .any(|a| a.contains("functional-session-adapter"))
        {
            return Err(FixtureError("LIVE_ACT_CORE_LIFECYCLE_INVALID"));
        }
        let mut child = Command::new("setpriv")
            .args([
                "--reuid=10001",
                "--regid=10001",
                "--clear-groups",
                "--inh-caps=+dac_read_search",
                "--ambient-caps=+dac_read_search",
            ])
            .arg(self.inputs.get("CORE_BIN")?)
            .args(args)
            .env("GENEZIS_ISOLATED_BOOTSTRAP_JWKS_URL", &ready.jwks_url)
            .env("GENEZIS_ISOLATED_BOOTSTRAP_CA_CERT", ca)
            .env("GENEZIS_ISOLATED_TELEGRAM_API_URL", &ready.bot_api_url)
            .env("LIVE_ACT_DB_DSN", self.database_dsn()?)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(err)?;
        self.core_stderr = Default::default();
        let capture = self.core_stderr.clone();
        let mut pipe = child
            .stderr
            .take()
            .ok_or(FixtureError("LIVE_ACT_CORE_CAPTURE_FAILED"))?;
        // Private bounded memory; drain excess so the process cannot block.
        std::thread::spawn(move || {
            use std::io::Read;
            let mut chunk = [0u8; 4096];
            while let Ok(n) = pipe.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                if let Ok(mut bytes) = capture.lock() {
                    let keep = n.min(65536usize.saturating_sub(bytes.len()));
                    bytes.extend_from_slice(&chunk[..keep]);
                }
            }
        });
        self.core = Some(child);
        Ok(())
    }
    /// Safe actual snapshot BEFORE Drop/cleanup; raw stderr never serialized.
    pub async fn startup_snapshot(&mut self, base: &str) -> serde_json::Value {
        use std::os::unix::process::ExitStatusExt;
        const CODES: &[&str] = &[
            "HTTP_BIND_FAILED",
            "UNKNOWN_OR_MIXED_STARTUP_PROFILE",
            "INSTALLED_RELEASE_INVALID",
            "PHASE0_BINDING_DRIFT",
            "SIGNED_MIGRATION_HISTORY_DRIFT",
            "CANONICAL_MIGRATION_HISTORY_INVALID",
            "BOOTSTRAP_RUNTIME_UNAVAILABLE",
            "BYOB_CUSTODY_UNAVAILABLE",
            "TELEGRAM_API_CONFIG_INVALID",
            "LIVE_PROVIDER_UNAVAILABLE",
            "DB_REF_ENV_REQUIRED",
            "CONFIG_INVALID",
            "RELEASE_INVALID",
            "SECRET_UNAVAILABLE",
            "STORAGE_UNAVAILABLE",
            "SCHEMA_INCOMPATIBLE",
            "CLOCK_UNSAFE",
            "RESTORE_BARRIER_CLOSED",
            "RECOVERY_CONTROL_UNVERIFIED",
            "RECOVERY_HISTORY_CONTRADICTION",
            "RECOVERY_FENCE_INVALID",
            "RECOVERY_GENERATION_INVALID",
            "RECOVERY_CASE_INCOMPLETE",
            "RECOVERY_TARGETS_UNVERIFIED",
            "RECOVERY_RECEIPT_FENCE_MISMATCH",
            "RESTORE_WATERMARK_UNAVAILABLE",
            "RECOVERY_READY_ACK_REQUIRED",
            "PROCESS_MODE_MISMATCH",
            "SHUTTING_DOWN_DRAIN",
            "POSTGRES_CONNECT_FAILED",
            "DB_CLOCK_QUERY_FAILED",
            "ACTIVE_CONFIG_STARTUP_BINDING_DRIFT",
            "PENDING_CONFIG_AUTO_ACTIVATED",
            "RECOVERY_STATE_INVALID",
            "RECOVERY_STATE_UNVERIFIED",
            "RECOVERY_TRUST_REQUIRED",
            "PILOT_AUTH_PORT_UNAVAILABLE",
            "BYOB_CUSTODY_ROOT_REQUIRED",
            "OP_AUTHORITY_STORE_REQUIRED",
            "DEPLOYMENT_ID_MISMATCH",
            "INVALID_LISTEN_ADDR",
            "RUNTIME_INIT_FAILED",
            "DB_REF_ENV_MISSING",
            "DB_REF_ENV_EMPTY",
            "AUTH_FILE_PERMISSIONS_TOO_OPEN",
            "AUTH_FILE_UNAVAILABLE",
            "AUTH_FILE_READ_FAILED",
            "RELEASE_MANIFEST_INVALID",
            "STORAGE_ROOT_UNRESOLVED",
            "TARGET_SCHEMA_UNRESOLVED",
        ];
        let live = self
            .request(&serde_json::json!({"url":format!("{base}/health/live")}))
            .ok();
        let response = self
            .request(&serde_json::json!({"url":format!("{base}/health/ready")}))
            .ok();
        let http_status = response.as_ref().and_then(|v| v["status"].as_u64());
        let readiness_codes: Vec<&str> = CODES
            .iter()
            .copied()
            .filter(|code| {
                response
                    .as_ref()
                    .and_then(|v| v["body"]["codes"].as_array())
                    .is_some_and(|v| v.iter().any(|v| v.as_str() == Some(*code)))
            })
            .collect();
        let mut stderr_codes = Vec::new();
        if let Ok(bytes) = self.core_stderr.lock() {
            for code in CODES {
                let exact = format!("genezis-core: {code}");
                if bytes.split(|b| *b == b'\n').any(|line| {
                    line == exact.as_bytes() || line.starts_with(format!("{exact}:").as_bytes())
                }) {
                    stderr_codes.push(*code);
                }
            }
        }
        let pid = self.core.as_ref().map(Child::id);
        let exit = self.core.as_mut().and_then(|p| p.try_wait().ok().flatten());
        let db_available = match self.connect().await {
            Ok(mut c) => {
                let ok = sqlx::query_scalar::<_, i32>("SELECT 1")
                    .fetch_one(&mut c)
                    .await
                    .ok()
                    == Some(1);
                let _ = c.close().await;
                ok
            }
            Err(_) => false,
        };
        let mut files = Vec::new();
        for (label, path) in [
            ("config", self.work.join("pilot.json")),
            ("pg_ca", self.work.join("postgres-ca.crt")),
            ("secrets_root", self.work.join("secrets")),
            ("recovery", self.work.join("recovery.json")),
            ("recovery_trust", self.work.join("recovery-trust.json")),
            ("op_store", self.work.join("op-authority.json")),
            (
                "release_registry",
                PathBuf::from("/etc/genezis/release-trust/registry.json"),
            ),
            (
                "verifier_context",
                PathBuf::from(genezis_runtime::installed_release_verifier::CONTEXT_PATH),
            ),
        ] {
            let meta = fs::symlink_metadata(path).ok();
            files.push(serde_json::json!({"label":label,"exists":meta.is_some(),"uid":meta.as_ref().map(|m|m.uid()),"mode":meta.as_ref().map(|m|m.mode()&0o7777)}));
        }
        serde_json::json!({"pid":pid,"running":pid.is_some()&&exit.is_none(),"exit_code":exit.as_ref().and_then(|e|e.code()),
            "signal":exit.as_ref().and_then(|e|e.signal()),"http_status":http_status,"live_http_status":live.as_ref().and_then(|v|v["status"].as_u64()),
            "ready_request_failed":response.is_none(),"live_request_failed":live.is_none(),"readiness_codes":readiness_codes,
            "stderr_codes":stderr_codes,"db_available":db_available,"files":files})
    }
    pub fn stop_core(&mut self) -> Result<()> {
        let mut core = self
            .core
            .take()
            .ok_or(FixtureError("LIVE_ACT_CORE_NOT_RUNNING"))?;
        core.kill().map_err(err)?;
        core.wait().map_err(err)?;
        Ok(())
    }
    /// S3 owns browser CLI arguments; invoke its actual E2E_SCRIPT exactly once.
    pub fn run_browser(&mut self, args: &[String]) -> Result<std::process::Output> {
        if self.browser_started {
            return Err(FixtureError("LIVE_ACT_BROWSER_ALREADY_RUN"));
        }
        self.browser_started = true;
        let output = Command::new(self.inputs.get("NODE_BIN")?)
            .arg(self.inputs.path("E2E_SCRIPT")?)
            .args(args)
            .stdin(Stdio::null())
            .output()
            .map_err(err)?;
        if !output.status.success() {
            return Err(FixtureError("LIVE_ACT_BROWSER_FAILED"));
        }
        Ok(output)
    }
    /// Exactly two packaging operations over identical already-built inputs.
    /// No compiler/build/browser invocation and no binary reproducibility claim.
    pub fn compare_packaging(
        &self,
        web: &Path,
        migrations: &Path,
        deploy: &Path,
        epoch: u64,
    ) -> Result<String> {
        use sha2::{Digest, Sha256};
        let script = self
            .inputs
            .path("REPO_ROOT")?
            .join("scripts/release/package_linux_x86_64.sh");
        let mut digest = None;
        for suffix in ["pack-a", "pack-b"] {
            let out = self.work.join(suffix);
            let output = Command::new("bash")
                .arg(&script)
                .args(["--version", "liveact-identical-inputs", "--binary"])
                .arg(self.inputs.path("CORE_BIN")?)
                .arg("--web-dir")
                .arg(web)
                .arg("--migrations-dir")
                .arg(migrations)
                .arg("--deploy-dir")
                .arg(deploy)
                .arg("--out-dir")
                .arg(&out)
                .env("SOURCE_DATE_EPOCH", epoch.to_string())
                .stdin(Stdio::null())
                .output()
                .map_err(err)?;
            if !output.status.success() {
                return Err(FixtureError("LIVE_ACT_PACKAGING_FAILED"));
            }
            let path = out.join("genezis-release-liveact-identical-inputs-linux-x86_64.tar.gz");
            if fs::metadata(&path).map_err(err)?.len() > 512 * 1024 * 1024 {
                return Err(FixtureError("LIVE_ACT_PACKAGE_LIMIT"));
            }
            let actual = format!("{:x}", Sha256::digest(fs::read(path).map_err(err)?));
            if digest.as_ref().is_some_and(|expected| expected != &actual) {
                return Err(FixtureError("LIVE_ACT_PACKAGING_MISMATCH"));
            }
            digest = Some(actual);
        }
        digest.ok_or(FixtureError("LIVE_ACT_PACKAGING_MISSING"))
    }
    /// Actual OP operations from independently declared disposable initial trust.
    /// Does NOT initialize canonical phase0/INSTALLED state; that missing bridge
    /// must be supplied by the actual registered installer, never SQL fixtures.
    pub async fn apply_signed_bootstrap(
        &self,
        connection: &mut genezis_runtime::postgres::PostgresConnection,
        authorization: &Path,
        trust: &Path,
        op_store: &Path,
        deployment: &str,
        release: &str,
        target: u64,
    ) -> Result<genezis_runtime::postgres::migration::SchemaInspection> {
        use genezis_runtime::core_ops::{authority_port as op, migrate};
        let mut db = self.connect().await?;
        let now = sqlx::query_scalar::<_, i64>(
            "SELECT floor(extract(epoch FROM clock_timestamp()))::bigint",
        )
        .fetch_one(&mut db)
        .await
        .map_err(err)?;
        db.close().await.map_err(err)?;
        let initial =
            op::seed_synthetic_deployment_op_trust(op_store, deployment, now).map_err(err)?;
        let requester = op::establish_op_session(
            op_store,
            &initial.requester_roster_id,
            &initial.requester_subject,
            &initial.requester_fingerprint,
            "liveact-requester-assertion",
            now,
        )
        .map_err(err)?;
        let authorizer = op::establish_op_session(
            op_store,
            &initial.authorizer_roster_id,
            &initial.authorizer_subject,
            &initial.authorizer_fingerprint,
            "liveact-authorizer-assertion",
            now,
        )
        .map_err(err)?;
        let jit = op::open_and_approve_deployment_jit(
            op_store,
            &requester.handle(),
            &authorizer.handle(),
            &[op::OpOperationalAction::ConfigMigrate],
            "MIGRATION_MAINTENANCE",
            900,
            now,
        )
        .map_err(err)?;
        let intent = migrate::migrate_intent_digest(release, target);
        let proof = op::issue_operational_proof(
            op_store,
            &requester.handle(),
            op::OpOperationalAction::ConfigMigrate,
            &jit.case_id,
            release,
            target.max(1),
            &intent,
            now,
        )
        .map_err(err)?;
        let auth = migrate::MigrateAuth {
            principal_id: requester.principal_id,
            op_session_id: requester.session_id,
            op_session_secret: requester.session_secret,
            op_case_id: jit.case_id,
            jit_id: jit.grant_id,
            approval_id: jit.approval_id,
            proof_id: proof,
            original_request_receipt_id: jit.decision_receipt_id,
            deployment_id: deployment.into(),
            maintenance_db_ref: "file:///database?version=1".into(),
            operation_scope: "ConfigMigrate".into(),
        };
        genezis_runtime::postgres::migration::apply_signed_bootstrap(
            connection,
            authorization,
            trust,
            op_store,
            &auth,
        )
        .await
        .map_err(err)
    }
}

/// Explicit initial-input receipt, NOT a production installation authority.
#[derive(serde::Serialize)]
pub struct LegacyBaseReceipt {
    pub provenance: &'static str,
    pub phase0_sha256: String,
    pub executed_prior_versions: [u64; 2],
}
impl TargetFixture {
    /// ROOT a370e937 disposition: declare already-installed canonical legacy
    /// input, but actually execute its exact signed phase0/DEV10/DEV11 DDL before
    /// recording ONLY that prior history. The NEW migration is never seeded.
    pub async fn initialize_legacy_base(
        &self,
        entries: &[genezis_runtime::release_integrity::SnapshotEntry<'_>],
        authorization: &[u8],
        registry: &genezis_runtime::release_authorization::TrustedIssuerRegistry,
        expected: genezis_runtime::release_verification::ExpectedSnapshot<'_>,
        time: genezis_runtime::release_authorization::TrustedTime<'_>,
    ) -> Result<LegacyBaseReceipt> {
        use genezis_runtime::{
            release_integrity::verify_integrity, release_verification::verify_release,
        };
        use sha2::{Digest, Sha256};
        if expected.source_commit != self.inputs.get("SOURCE_COMMIT")?
            || expected.source_tree != self.inputs.get("SOURCE_TREE")?
            || expected.from_schema != 2
        {
            return Err(FixtureError("LIVE_ACT_SIGNED_BASE_SELECTION_INVALID"));
        }
        let _verified = verify_release(
            entries,
            authorization,
            Some(registry),
            Some(&expected),
            time,
        )
        .map_err(err)?;
        let integrity = verify_integrity(entries, 2).map_err(err)?;
        if integrity.migration_target() != 3 {
            return Err(FixtureError("LIVE_ACT_SIGNED_BASE_SELECTION_INVALID"));
        }
        let get = |path: &str| {
            entries
                .iter()
                .find(|e| e.path == path)
                .map(|e| e.bytes)
                .ok_or(FixtureError("LIVE_ACT_SIGNED_BASE_PAYLOAD_MISSING"))
        };
        let phase0 = get("migrations/phase0.sql")?;
        let identity = get("migrations/1_identity_session.sql")?;
        let mfa = get("migrations/2_mfa.sql")?;
        let bootstrap = get("migrations/3_identity_bootstrap.sql")?;
        if phase0
            != fs::read(self.inputs.path("REPO_ROOT")?.join("migrations/phase0.sql"))
                .map_err(err)?
            || identity != fs::read(self.inputs.path("SCHEMA_10")?).map_err(err)?
            || mfa != fs::read(self.inputs.path("SCHEMA_11")?).map_err(err)?
            || bootstrap
                != fs::read(
                    self.inputs
                        .path("REPO_ROOT")?
                        .join("migrations/20261210_identity_bootstrap.sql"),
                )
                .map_err(err)?
        {
            return Err(FixtureError("LIVE_ACT_SIGNED_BASE_BYTES_MISMATCH"));
        }
        let checksum = format!("{:x}", Sha256::digest(phase0));
        let mut db = self.connect().await?;
        let mut tx = db.begin().await.map_err(err)?;
        let objects:i64=sqlx::query_scalar("SELECT count(*) FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname !~ '^pg_' AND n.nspname<>'information_schema'").fetch_one(&mut *tx).await.map_err(err)?;
        if objects != 0 {
            return Err(FixtureError("LIVE_ACT_INITIAL_BASE_NOT_BLANK"));
        }
        sqlx::raw_sql(std::str::from_utf8(phase0).map_err(err)?)
            .execute(&mut *tx)
            .await
            .map_err(err)?;
        for (version, bytes) in [(1i64, identity), (2i64, mfa)] {
            sqlx::raw_sql(std::str::from_utf8(bytes).map_err(err)?)
                .execute(&mut *tx)
                .await
                .map_err(err)?;
            // Truthful prior executed DDL, not the new bootstrap APPLIED record.
            sqlx::query("INSERT INTO public.schema_migrations(version,checksum,release_id,started_at,finished_at,status) VALUES($1,$2,$3,clock_timestamp(),clock_timestamp(),'APPLIED')")
                .bind(version).bind(format!("{:x}",Sha256::digest(bytes))).bind(expected.release_id).execute(&mut *tx).await.map_err(err)?;
        }
        sqlx::query("INSERT INTO public.bootstrap_metadata(deployment_id,phase0_checksum,state,version,created_at) VALUES($1,$2,'INSTALLED',1,clock_timestamp())")
            .bind(expected.deployment_id).bind(&checksum).execute(&mut *tx).await.map_err(err)?;
        let absent:bool=sqlx::query_scalar("SELECT NOT EXISTS(SELECT 1 FROM pg_catalog.pg_namespace WHERE nspname='identity_private')")
            .fetch_one(&mut *tx).await.map_err(err)?;
        if !absent {
            return Err(FixtureError("LIVE_ACT_NEW_BOOTSTRAP_NOT_ABSENT"));
        }
        tx.commit().await.map_err(err)?;
        db.close().await.map_err(err)?;
        Ok(LegacyBaseReceipt {
            provenance: "DECLARED_ALREADY_INSTALLED_CANONICAL_LEGACY_BASE_NOT_INSTALLER_QUALIFICATION",
            phase0_sha256: checksum,
            executed_prior_versions: [1, 2],
        })
    }
}

/// Private live scenario handle. No Debug/Serialize: credentials/cookies must
/// never enter target stdout. No pre-created owner/Session/proof/approval.
pub struct PreparedPilot {
    pub fixture: TargetFixture,
    pub core_http_url: String,
    pub origin: String,
    pub bootstrap_audience: String,
    pub mock_config: PathBuf,
    pub mock_ready: MockReady,
    pub ca_path: PathBuf,
    pub chromium_spki: String,
    pub owner_init_data: String,
    pub reviewer_init_data: String,
    pub owner_credential: String,
    pub reviewer_factor_id: String,
    pub source_epoch: u64,
    pub byob_token: String,
    pub byob_chat_id: i64,
    core_args: Vec<String>,
}
fn require_namespace() -> Result<()> {
    let uid = fs::read_to_string("/proc/self/status").map_err(err)?;
    if !uid
        .lines()
        .any(|l| l.starts_with("Uid:") && l.split_whitespace().nth(2) == Some("0"))
    {
        return Err(FixtureError("LIVE_ACT_TRUSTED_NAMESPACE_ROOT_REQUIRED"));
    }
    let work = env::var("LIVE_ACT_WORK_DIR").map_err(err)?;
    let mounts = fs::read_to_string("/proc/self/mountinfo").map_err(err)?;
    if !work.starts_with("/run/liveact-")
        || !mounts
            .lines()
            .any(|l| l.contains(" /etc ") && l.contains(" - tmpfs "))
    {
        return Err(FixtureError("LIVE_ACT_DISPOSABLE_MOUNT_NAMESPACE_REQUIRED"));
    }
    Ok(())
}
fn fixed_mount(source: &Path, target: &Path) -> Result<()> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(err)?;
    }
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(target)
        .map_err(err)?;
    for args in [
        vec![
            "--bind".into(),
            source.as_os_str().to_owned(),
            target.as_os_str().to_owned(),
        ],
        vec![
            "-o".into(),
            "remount,bind,ro".into(),
            target.as_os_str().to_owned(),
        ],
    ] {
        if !Command::new("mount")
            .args(args)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(err)?
            .success()
        {
            return Err(FixtureError("LIVE_ACT_READONLY_VERIFIER_MOUNT_FAILED"));
        }
    }
    Ok(())
}
impl TargetFixture {
    fn node_operation(
        &self,
        op: &str,
        input: &serde_json::Value,
        out_name: &str,
    ) -> Result<serde_json::Value> {
        let request = self.work.join(format!("{out_name}-input.json"));
        let out = self.work.join(format!("{out_name}.json"));
        self.write_private(&request, &serde_json::to_vec(input).map_err(err)?)?;
        let script = self
            .inputs
            .path("REPO_ROOT")?
            .join("docs/development/LIVE-ACTIVATION-01/live_activation_fixture.mjs");
        let status = Command::new(self.inputs.get("NODE_BIN")?)
            .arg(script)
            .arg(op)
            .arg("--input")
            .arg(&request)
            .arg("--out")
            .arg(&out)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(err)?;
        if !status.success() {
            return Err(FixtureError("LIVE_ACT_NODE_PROVISIONING_FAILED"));
        }
        serde_json::from_slice(&fs::read(out).map_err(err)?).map_err(err)
    }
}
/// Shared real setup entry for both existing targets. It fails on actual missing
/// permissions/readiness rather than returning a fabricated admitted fixture.
pub async fn prepare(target: &str) -> Result<PreparedPilot> {
    use genezis_runtime::{
        postgres::{ConnectionParameters, PostgresConnection, PrimaryTarget, TlsPolicy},
        release_authorization::{TrustedIssuerRegistry, TrustedTime},
        release_integrity::{EntryKind, SnapshotEntry},
        release_verification::ExpectedSnapshot,
        secret_resolver::{SecretRef, SecretResolver},
    };
    use serde_json::json;
    diagnostic_phase("prepare_namespace");
    require_namespace()?;
    diagnostic_phase("prepare_database");
    let mut f = TargetFixture::allocate(target).await?;
    fs::set_permissions(&f.work, fs::Permissions::from_mode(0o700)).map_err(err)?;
    std::os::unix::fs::chown(&f.work, Some(10001), Some(10001)).map_err(err)?;
    // Child10001 cannot traverse the parent runner's private /tmp tree. Copy
    // only identical public executables/CA into this owned trusted namespace.
    diagnostic_phase("prepare_tools");
    let tools = f.work.join("tools");
    fs::create_dir(&tools).map_err(err)?;
    fs::set_permissions(&tools, fs::Permissions::from_mode(0o755)).map_err(err)?;
    for name in ["CORE_BIN", "NODE_BIN"] {
        let p = tools.join(name);
        fs::copy(f.inputs.path(name)?, &p).map_err(err)?;
        fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).map_err(err)?;
        f.inputs
            .values
            .insert(name, p.to_string_lossy().into_owned());
    }
    let ca = f.work.join("postgres-ca.crt");
    fs::copy(f.inputs.path("PG_CA_PATH")?, &ca).map_err(err)?;
    fs::set_permissions(&ca, fs::Permissions::from_mode(0o644)).map_err(err)?;
    f.inputs
        .values
        .insert("PG_CA_PATH", ca.to_string_lossy().into_owned());
    let socket = std::net::TcpListener::bind("127.0.0.1:0").map_err(err)?;
    let port = socket.local_addr().map_err(err)?.port();
    drop(socket);
    let mut credential = url::Url::parse(&f.database_dsn()?).map_err(err)?;
    credential.set_query(None);
    diagnostic_phase("prepare_external");
    let external=f.node_operation("external",&json!({"work":f.work,"core_port":port,"owner_id":f.inputs.get("OWNER_TELEGRAM_USER_ID")?,"platform_token":f.inputs.get("PLATFORM_BOT_TOKEN")?,"webhook_secret":f.inputs.get("WEBHOOK_SECRET")?,"database_dsn":credential.as_str()}),"external")?;
    let mock_config = f.work.join("mock.json");
    let ready_path = f.work.join("mock-ready.json");
    diagnostic_phase("prepare_mock");
    f.start_mock(&mock_config, &ready_path)?;
    let ready = f.wait_mock_ready(&ready_path)?;
    let deployment = format!("liveact-{target}");
    let release_id = format!("liveact-{target}-signed");
    let epoch = Command::new("git")
        .arg("-c")
        .arg(format!(
            "safe.directory={}",
            f.inputs.path("REPO_ROOT")?.display()
        ))
        .arg("-C")
        .arg(f.inputs.path("REPO_ROOT")?)
        .args(["show", "-s", "--format=%ct", f.inputs.get("SOURCE_COMMIT")?])
        .output()
        .map_err(err)?;
    if !epoch.status.success() {
        return Err(FixtureError("LIVE_ACT_SOURCE_EPOCH_FAILED"));
    }
    let epoch: u64 = std::str::from_utf8(&epoch.stdout)
        .map_err(err)?
        .trim()
        .parse()
        .map_err(err)?;
    let release = f.work.join("signed-release");
    let core_release = f.work.join("core-release");
    let authorization = f.work.join("release-authorization.json");
    let registry = f.work.join("release-registry.json");
    diagnostic_phase("prepare_release");
    let _signed=f.node_operation("release",&json!({"root":release,"core_root":core_release,"repo":f.inputs.path("REPO_ROOT")?,"core":f.inputs.path("CORE_BIN")?,"web":f.inputs.path("REPO_ROOT")?.join("apps/mini-app/dist"),"schema10":f.inputs.path("SCHEMA_10")?,"schema11":f.inputs.path("SCHEMA_11")?,"source_commit":f.inputs.get("SOURCE_COMMIT")?,"source_tree":f.inputs.get("SOURCE_TREE")?,"deployment_id":deployment,"release_id":release_id,"channel":"liveact-fixture","built_epoch":epoch,"authorization":authorization,"registry":registry}),"signed-release-inputs")?;
    diagnostic_phase("prepare_pilot");
    let pilot=f.node_operation("pilot",&json!({"work":f.work,"repo":f.inputs.path("REPO_ROOT")?,"release_root":core_release,"deployment_id":deployment,"core_port":port}),"pilot-inputs")?;
    // Read retained signed snapshot into one immutable set for actual crypto and
    // truthful initial DDL execution. No ready migration/Session result inserts.
    fn collect(root: &Path, rel: &Path, out: &mut Vec<(String, Vec<u8>)>) -> Result<()> {
        for entry in fs::read_dir(root.join(rel)).map_err(err)? {
            let e = entry.map_err(err)?;
            let p = rel.join(e.file_name());
            let m = fs::symlink_metadata(e.path()).map_err(err)?;
            if m.is_dir() {
                collect(root, &p, out)?;
            } else if m.is_file() {
                out.push((
                    p.to_string_lossy().into_owned(),
                    fs::read(e.path()).map_err(err)?,
                ));
            } else {
                return Err(FixtureError("LIVE_ACT_SIGNED_SNAPSHOT_SPECIAL"));
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    collect(&release, Path::new(""), &mut files)?;
    let entries = files
        .iter()
        .map(|(path, bytes)| SnapshotEntry {
            path,
            bytes,
            kind: EntryKind::File,
            migration_transactional: if path.starts_with("migrations/")
                && path != "migrations/phase0.sql"
            {
                Some(true)
            } else {
                None
            },
        })
        .collect::<Vec<_>>();
    let trust = TrustedIssuerRegistry::from_trusted_json(&fs::read(&registry).map_err(err)?)
        .map_err(err)?;
    let mut db = f.connect().await?;
    let now: String = sqlx::query_scalar(
        "SELECT to_char(clock_timestamp() AT TIME ZONE 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"')",
    )
    .fetch_one(&mut db)
    .await
    .map_err(err)?;
    db.close().await.map_err(err)?;
    let expected = ExpectedSnapshot {
        deployment_id: &deployment,
        channel: "liveact-fixture",
        release_id: &release_id,
        source_commit: f.inputs.get("SOURCE_COMMIT")?,
        source_tree: f.inputs.get("SOURCE_TREE")?,
        from_schema: 2,
    };
    diagnostic_phase("prepare_legacy_base");
    let _base = f
        .initialize_legacy_base(
            &entries,
            &fs::read(&authorization).map_err(err)?,
            &trust,
            expected,
            TrustedTime::KnownUtc(&now),
        )
        .await?;
    // Only disclosed initial deployment config; target provisions legitimate R1.
    // Owner/candidate/factor enrollment/proofs/approvals remain empty.
    diagnostic_phase("prepare_config");
    let config = fs::read(f.work.join("pilot.json")).map_err(err)?;
    let _validated = genezis_runtime::config::from_bytes(&config).map_err(err)?;
    let config_value: serde_json::Value = serde_json::from_slice(&config).map_err(err)?;
    let (_, digest) =
        genezis_runtime::core_ops::config_native::canonicalize_config_json(&config_value)
            .map_err(err)?;
    let factor = external["reviewer_factor_id"]
        .as_str()
        .ok_or(FixtureError("LIVE_ACT_R1_INPUT_MISSING"))?;
    let mut db = f.connect().await?;
    let mut tx = db.begin().await.map_err(err)?;
    sqlx::query("INSERT INTO public.config_revision(deployment_id,version,expected_parent,digest,normalized_config,installation_receipt_id,created_at,status) VALUES($1,1,0,$2,$3,'DECLARED_ALREADY_INSTALLED_BASE_INPUT',clock_timestamp(),'ACTIVE')").bind(&deployment).bind(digest).bind(&config_value).execute(&mut *tx).await.map_err(err)?;
    sqlx::query(
        "INSERT INTO public.active_config(deployment_id,version,generation) VALUES($1,1,1)",
    )
    .bind(&deployment)
    .execute(&mut *tx)
    .await
    .map_err(err)?;
    tx.commit().await.map_err(err)?;
    db.close().await.map_err(err)?;
    let secrets = f.work.join("secrets");
    diagnostic_phase("prepare_resolver");
    let mut resolver = SecretResolver::open(&secrets, "1".parse().map_err(err)?).map_err(err)?;
    let value = resolver
        .resolve(
            &SecretRef::parse("file:///database?version=1").map_err(err)?,
            &"1".parse().map_err(err)?,
        )
        .map_err(err)?;
    let parameters = ConnectionParameters::from_resolved(
        &value,
        &PrimaryTarget::new(
            "127.0.0.1",
            f.inputs.get("PG_PORT")?.parse().map_err(err)?,
            f.database_name(),
        )
        .map_err(err)?,
        &TlsPolicy::verify_full(&fs::read(f.inputs.path("PG_CA_PATH")?).map_err(err)?)
            .map_err(err)?,
    )
    .map_err(err)?;
    diagnostic_phase("prepare_verifier_mounts");
    let protected_registry = Path::new("/etc/genezis/release-trust/registry.json");
    f.mounts.push(protected_registry.to_path_buf());
    fixed_mount(&registry, protected_registry)?;
    let context_request = json!({"release_root":release,"registry_file":registry,"registry_path":protected_registry,"deployment_id":deployment,"release_id":release_id,"channel":"liveact-fixture","source_commit":f.inputs.get("SOURCE_COMMIT")?,"source_tree":f.inputs.get("SOURCE_TREE")?});
    // context CLI emits exact JSON, not the metadata wrapper parsed by node_operation.
    let ci = f.work.join("context-input.json");
    f.write_private(&ci, &serde_json::to_vec(&context_request).map_err(err)?)?;
    let co = f.work.join("context.json");
    let status = Command::new(f.inputs.get("NODE_BIN")?)
        .arg(
            f.inputs
                .path("REPO_ROOT")?
                .join("docs/development/LIVE-ACTIVATION-01/live_activation_fixture.mjs"),
        )
        .args(["context", "--input"])
        .arg(ci)
        .arg("--out")
        .arg(&co)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(err)?;
    if !status.success() {
        return Err(FixtureError("LIVE_ACT_CONTEXT_PROVISION_FAILED"));
    }
    f.mounts.push(PathBuf::from(
        genezis_runtime::installed_release_verifier::CONTEXT_PATH,
    ));
    fixed_mount(
        &co,
        Path::new(genezis_runtime::installed_release_verifier::CONTEXT_PATH),
    )?;
    let mut primary = PostgresConnection::connect(parameters).await.map_err(err)?;
    let op_store = f.work.join("op-authority.json");
    diagnostic_phase("prepare_signed_apply");
    let result = f
        .apply_signed_bootstrap(
            &mut primary,
            &authorization,
            protected_registry,
            &op_store,
            &deployment,
            &release_id,
            3,
        )
        .await?;
    result.require_serve_compatible().map_err(err)?;
    primary.close().await.map_err(err)?;
    diagnostic_phase("prepare_recovery");
    let recovery = f.work.join("recovery.json");
    let recovery_trust = f.work.join("recovery-trust.json");
    let mut seed = [0u8; 32];
    getrandom::getrandom(&mut seed).map_err(err)?;
    let public = ed25519_dalek::SigningKey::from_bytes(&seed).verifying_key();
    use base64::Engine;
    let key = base64::engine::general_purpose::STANDARD.encode(public.as_bytes());
    genezis_runtime::core_ops::authority_port::write_cold_recovery_trust(
        &recovery_trust,
        &deployment,
        &key,
    )
    .map_err(err)?;
    genezis_runtime::core_ops::restore_budget::RecoveryControlStore::genesis()
        .save(&recovery)
        .map_err(err)?;
    // Child10001 retains namespace-scoped DAC read/search for the actual
    // root0600 readonly registry. Use the context's exact trust path, not a
    // readable substitute: S1 re-verifies installed custody on every probe.
    let core_trust = protected_registry.to_path_buf();
    for p in [&recovery, &recovery_trust, &op_store] {
        std::os::unix::fs::chown(p, Some(10001), Some(10001)).map_err(err)?;
    }
    let ca_path = PathBuf::from(
        external["ca_file"]
            .as_str()
            .ok_or(FixtureError("LIVE_ACT_CA_MISSING"))?,
    );
    // Actual empty intake/custody storage, owned by the Core process. Core's
    // existing PrivateCustody initializes its receipt key and receives tokens
    // through the real wizard; no token or custody record is preseeded here.
    let custody_root = f.work.join("byob-custody");
    fs::create_dir(&custody_root).map_err(err)?;
    fs::set_permissions(&custody_root, fs::Permissions::from_mode(0o700)).map_err(err)?;
    std::os::unix::fs::chown(&custody_root, Some(10001), Some(10001)).map_err(err)?;
    let args = vec![
        "serve".into(),
        "--mode".into(),
        "all".into(),
        "--config".into(),
        f.work.join("pilot.json").to_string_lossy().into_owned(),
        "--release".into(),
        core_release.to_string_lossy().into_owned(),
        "--release-authorization".into(),
        authorization.to_string_lossy().into_owned(),
        "--release-trust".into(),
        core_trust.to_string_lossy().into_owned(),
        "--listen".into(),
        format!("127.0.0.1:{port}"),
        "--db-ref-env".into(),
        "LIVE_ACT_DB_DSN".into(),
        "--sslrootcert".into(),
        f.inputs.get("PG_CA_PATH")?.into(),
        "--bootstrap-secrets-dir".into(),
        secrets.to_string_lossy().into_owned(),
        "--byob-custody-root".into(),
        custody_root.to_string_lossy().into_owned(),
        "--recovery-state".into(),
        recovery.to_string_lossy().into_owned(),
        "--recovery-trust".into(),
        recovery_trust.to_string_lossy().into_owned(),
        "--op-authority-store".into(),
        op_store.to_string_lossy().into_owned(),
        "--deployment-id".into(),
        deployment,
    ];
    diagnostic_phase("prepare_core_start");
    f.start_core_with_mock(&args, &ready, &ca_path)?;
    let core_http_url = pilot["core_http_url"]
        .as_str()
        .ok_or(FixtureError("LIVE_ACT_CORE_URL_MISSING"))?
        .to_owned();
    diagnostic_phase("prepare_core_ready");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    loop {
        if f.request(&json!({"url":format!("{core_http_url}/health/ready")}))
            .ok()
            .is_some_and(|v| v["status"] == 200)
        {
            break;
        }
        if f.core
            .as_mut()
            .and_then(|p| p.try_wait().ok().flatten())
            .is_some()
            || std::time::Instant::now() >= deadline
        {
            let diagnostic = f.startup_snapshot(&core_http_url).await;
            eprintln!("LIVE_ACT_STARTUP_JSON={diagnostic}");
            return Err(FixtureError("LIVE_ACT_REAL_CORE_NOT_READY"));
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    // Each target invokes the S2 reviewer helper exactly once after prepare.
    // Infrastructure does not create an aggregate, Session or R1 factor.
    diagnostic_phase("prepare_webapp_wire");
    let wire = |id: &serde_json::Value| {
        f.request(&json!({"url":format!("{}/__fixture/webapp",ready.oidc_url),"method":"POST","headers":{"content-type":"application/json"},"body":{"user_id":id},"ca_file":ca_path}))
    };
    let owner = wire(&external["owner_id"])?["body"]["init_data"]
        .as_str()
        .ok_or(FixtureError("LIVE_ACT_WEBAPP_WIRE_MISSING"))?
        .to_owned();
    let reviewer = wire(&external["reviewer_id"])?["body"]["init_data"]
        .as_str()
        .ok_or(FixtureError("LIVE_ACT_WEBAPP_WIRE_MISSING"))?
        .to_owned();
    diagnostic_phase("prepare_complete");
    Ok(PreparedPilot {
        core_http_url,
        origin: ready.gateway_url.clone(),
        bootstrap_audience: pilot["bootstrap_audience"]
            .as_str()
            .ok_or(FixtureError("LIVE_ACT_AUDIENCE_MISSING"))?
            .into(),
        mock_config,
        mock_ready: ready,
        ca_path,
        chromium_spki: external["chromium_spki"]
            .as_str()
            .ok_or(FixtureError("LIVE_ACT_SPKI_MISSING"))?
            .into(),
        owner_init_data: owner,
        reviewer_init_data: reviewer,
        owner_credential: external["owner_credential"]
            .as_str()
            .ok_or(FixtureError("LIVE_ACT_CREDENTIAL_MISSING"))?
            .into(),
        reviewer_factor_id: factor.into(),
        source_epoch: epoch,
        byob_token: external["byob_token"]
            .as_str()
            .ok_or(FixtureError("LIVE_ACT_CREDENTIAL_MISSING"))?
            .into(),
        byob_chat_id: -10012345,
        core_args: args,
        fixture: f,
    })
}
impl PreparedPilot {
    pub fn restart(&mut self) -> Result<()> {
        self.fixture.stop_core()?;
        self.fixture
            .start_core_with_mock(&self.core_args, &self.mock_ready, &self.ca_path)
    }
    /// Real platform ingress; no direct mock send or fake start URL.
    pub fn webhook(&self, update: serde_json::Value) -> Result<serde_json::Value> {
        let origin = url::Url::parse(&self.origin).map_err(err)?;
        let host = origin[url::Position::BeforeHost..url::Position::AfterPort].to_owned();
        self.fixture.request(&serde_json::json!({"url":format!("{}/v2/telegram/webhook/platform",self.core_http_url),"method":"POST","headers":{"host":host,"content-type":"application/json","x-telegram-bot-api-secret-token":self.fixture.inputs.get("WEBHOOK_SECRET")?},"body":update}))
    }
    pub fn observed_start_url(&self) -> Result<String> {
        let value = self.fixture.request(
            &serde_json::json!({"url":format!("{}/__fixture/start",self.mock_ready.bot_api_url)}),
        )?;
        if value["status"] != 200 {
            return Err(FixtureError("LIVE_ACT_REAL_START_NOT_OBSERVED"));
        }
        value["body"]["url"]
            .as_str()
            .map(str::to_owned)
            .ok_or(FixtureError("LIVE_ACT_REAL_START_NOT_OBSERVED"))
    }
    /// Actual current native cookie goes through the real WorkerAdmission gate.
    /// Caller supplies actual operation/event IDs returned by protocol outcomes.
    pub fn worker(
        &self,
        session_cookie: &str,
        request: serde_json::Value,
    ) -> Result<serde_json::Value> {
        let u = url::Url::parse(&self.origin).map_err(err)?;
        self.fixture.request(&serde_json::json!({"url":format!("{}/internal/worker/admit",self.core_http_url),"method":"POST","headers":{"host":u[url::Position::BeforeHost..url::Position::AfterPort].to_owned(),"content-type":"application/json","x-worker-session-cookie":session_cookie},"body":request}))
    }
    /// Read-only PRIVATE aggregate observation, not a response/authority object.
    pub async fn read_aggregate_private(&self) -> Result<serde_json::Value> {
        let mut db = self.fixture.connect().await?;
        let value = sqlx::query_scalar::<_, serde_json::Value>(
            "SELECT payload FROM dev11_mfa.state WHERE id='isolated-functional'",
        )
        .fetch_one(&mut db)
        .await
        .map_err(err)?;
        db.close().await.map_err(err)?;
        Ok(value)
    }
    pub async fn effect_operation_private(&self, id: &str) -> Result<serde_json::Value> {
        self.read_aggregate_private().await?["effect_outbox"]["operations"]
            .get(id)
            .cloned()
            .ok_or(FixtureError("LIVE_ACT_ACTUAL_EFFECT_NOT_FOUND"))
    }
    pub async fn cleanup(&mut self) -> Result<()> {
        self.fixture.cleanup().await
    }
}
impl PreparedPilot {
    /// A real configured platform /start update followed by observation of the
    /// actual sendMessage web_app button; no template start URL is supplied.
    pub fn start(&self) -> Result<String> {
        let owner: u64 = self
            .fixture
            .inputs
            .get("OWNER_TELEGRAM_USER_ID")?
            .parse()
            .map_err(err)?;
        let mut bytes = [0u8; 8];
        getrandom::getrandom(&mut bytes).map_err(err)?;
        let update = u64::from_be_bytes(bytes) % 9_007_199_254_740_991;
        let value=self.webhook(serde_json::json!({"update_id":update,"message":{"message_id":1,"date":std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(err)?.as_secs(),"chat":{"id":owner,"type":"private"},"from":{"id":owner,"is_bot":false,"first_name":"Synthetic"},"text":"/start"}}))?;
        if value["status"] != 200 {
            return Err(FixtureError("LIVE_ACT_REAL_START_FAILED"));
        }
        self.observed_start_url()
    }
    pub fn provider_mode(&self, mode: &str) -> Result<()> {
        if !matches!(mode, "ok" | "definite_failure" | "ambiguous") {
            return Err(FixtureError("LIVE_ACT_PROVIDER_MODE_INVALID"));
        }
        let bot = self
            .byob_token
            .split_once(':')
            .ok_or(FixtureError("LIVE_ACT_BYOB_TOKEN_INVALID"))?
            .0;
        let v=self.fixture.request(&serde_json::json!({"url":format!("{}/__fixture/mode",self.mock_ready.bot_api_url),"method":"POST","headers":{"content-type":"application/json"},"body":{"bot_id":bot,"mode":mode}}))?;
        if v["status"] != 200 {
            return Err(FixtureError("LIVE_ACT_PROVIDER_MODE_FAILED"));
        }
        Ok(())
    }
    /// Mandatory current-trust negative input, not a bypass/revocation flag sent
    /// to Core. Edit only this owned mounted fixture registry; actual backend
    /// policy/hash/current-source checks must reject the changed trusted input.
    pub fn revoke_fixture_verifier(&self) -> Result<()> {
        let path = self
            .fixture
            .work
            .join("secrets/bootstrap_trusted_issuers/1");
        let mut value: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).map_err(err)?).map_err(err)?;
        let issuer = value["issuers"]
            .as_array_mut()
            .and_then(|v| {
                v.iter_mut()
                    .find(|v| v["issuer_id"] == "liveact-installed-verifier")
            })
            .ok_or(FixtureError("LIVE_ACT_ISSUER_INPUT_MISSING"))?;
        issuer["revoked"] = serde_json::json!(true);
        fs::write(path, serde_json::to_vec(&value).map_err(err)?).map_err(err)
    }
    pub fn packaging_comparison(&self) -> Result<String> {
        let repo = self.fixture.inputs.path("REPO_ROOT")?;
        self.fixture.compare_packaging(
            &repo.join("apps/mini-app/dist"),
            &repo.join("migrations"),
            &repo.join("deploy"),
            self.source_epoch,
        )
    }
}

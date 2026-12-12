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
// STARTUP_DIAGNOSTIC_FILTER_BEGIN
// Closed startup/HTTP/readiness enum inventory from S1 evidence1032ea30.
// Legacy NOT_READY nesting uses the same fixed atoms. Python consumes exactly
// this table and preflights it against that immutable reviewed inventory.
pub const STARTUP_SAFE_LABELS: &str = r#"
BOOTSTRAP_POLICY_UNAVAILABLE ORIGIN_OR_HOST_MISMATCH
ACTIVE_CONFIG_BINDING_DRIFT ACTIVE_CONFIG_INVALID ACTIVE_CONFIG_MISSING ACTIVE_CONFIG_MISSING_OR_AMBIGUOUS ACTIVE_CONFIG_QUERY_FAILED
ACTIVE_CONFIG_STARTUP_BINDING_DRIFT ACTIVE_REVISION_JSON_CORRUPT ACTIVE_REVISION_MISSING ACTIVE_REVISION_QUERY_FAILED ACTIVE_REVISION_STATE_DRIFT
ACTIVE_VERSION_INVALID ADVISORY_LOCK_STATUS_QUERY_FAILED ARTIFACT_AUTHORIZATION_INVALID ARTIFACT_DIGEST_MISMATCH ARTIFACT_INCOMPATIBLE_SCHEMA
ARTIFACT_INTERNAL_INVARIANT ARTIFACT_INVALID_INPUT ARTIFACT_INVALID_MANIFEST ARTIFACT_INVALID_TRUST_REGISTRY ARTIFACT_IO_UNAVAILABLE
ARTIFACT_MISSING_FILE ARTIFACT_ROLLBACK_NOT_ALLOWED ARTIFACT_SIGNATURE_INVALID BOOTSTRAP_DEPLOYMENT_ID_INVALID BOOTSTRAP_GENERATION_INVALID
BOOTSTRAP_METADATA_INVALID BOOTSTRAP_METADATA_MISSING BOOTSTRAP_METADATA_QUERY_FAILED BOOTSTRAP_REGISTRATION_FAILED BOOTSTRAP_REGISTRY_BUILD_FAILED
BOOTSTRAP_RUNTIME_UNAVAILABLE BOOTSTRAP_STATE_NOT_READY BYOB_CUSTODY_ROOT_REQUIRED BYOB_CUSTODY_UNAVAILABLE CANONICAL_MIGRATION_HISTORY_INVALID
CLOCK_UNSAFE CONFIG_CANONICALIZATION_FAILED CONFIG_CANONICAL_UTF8_INVALID CONFIG_INVALID CONFIG_NOT_JSON_OBJECT
CONFIG_RELOAD_REJECTED CONFIG_TOO_LARGE DATABASE_AUTHORITY_UNAVAILABLE DB_CLOCK_QUERY_FAILED DB_CONNECTED
DB_INVALID DB_NOT_CONNECTED DB_PREREQUISITES_VERIFIED DB_REF_ENV_EMPTY DB_REF_ENV_MISSING
DB_REF_ENV_NAME_INVALID DB_REF_ENV_REQUIRED DB_UNAVAILABLE DEPENDENCY_UNAVAILABLE DEPLOYMENT_ID_MISMATCH
DSN_CONTROL_CHAR_REJECTED DSN_PERCENT_ENCODING_INVALID DSN_UTF8_INVALID EMPTY_PATH EXPECTED_SCHEMA_ZERO
EXTERNAL_EFFECTS_FORBIDDEN_IN_DEV23 FILE_NOT_FOUND FILE_READ_FAILED FILE_SYMLINK_OR_NOT_REGULAR FILE_TOO_LARGE
FURTHER_AUTHORITY_UNAVAILABLE HTTP_BIND_FAILED HTTP_DRAIN_TIMEOUT HTTP_INVALID_ADAPTER_FILE HTTP_INVALID_LISTEN_ADDR
HTTP_INVALID_RELEASE_DIR HTTP_REGISTRY_INIT_FAILED HTTP_RUNTIME_INIT_FAILED HTTP_SIGNAL_HANDLER_FAILED INSTALLED_RELEASE_INVALID
INVALID_CUSTODY_ROOT INVALID_DEPLOYMENT_ID INVALID_ISOLATED_TELEGRAM_API_URL INVALID_LISTEN_ADDR INVALID_PROCESS_MODE
INVALID_SECRETS_DIR INVALID_WORKER_DATABASE_REF INVALID_WORKER_PROFILE ISOLATED_TELEGRAM_API_PROFILE_DENIED KEY_VERSION
LIVE_ADAPTER_UNAVAILABLE LIVE_PROVIDER_UNAVAILABLE MIGRATION_INVALID MIGRATION_IN_PROGRESS NEGATIVE_BOOTSTRAP_VERSION
NEGATIVE_MIGRATION_VERSION NOT_READY PARENT_VERSION_INVALID PATH_EMPTY PATH_TRAVERSAL_REJECTED
PENDING_CONFIG_AUTO_ACTIVATED PENDING_REVISION_QUERY_FAILED PENDING_VERSION_INVALID PHASE0_BINDING_DRIFT PHASE0_TABLES_MISSING
PILOT_AUTH_PORT_UNAVAILABLE PILOT_PORTS_PROFILE_MISMATCH POSTGRES_ACQUIRE_FAILED POSTGRES_CONNECT_FAILED POSTGRES_DSN_DB_MISSING
POSTGRES_DSN_FIELDS_INCOMPLETE POSTGRES_DSN_HOST_MISSING POSTGRES_DSN_INVALID POSTGRES_DSN_PARSE_FAILED POSTGRES_SSLMODE_INVALID
PROCESS_MODE_MISMATCH RECOVERY_CASE_INCOMPLETE RECOVERY_CONTROL_UNVERIFIED RECOVERY_FENCE_INVALID RECOVERY_GENERATION_INVALID
RECOVERY_HISTORY_CONTRADICTION RECOVERY_READY_ACK_REQUIRED RECOVERY_RECEIPT_FENCE_MISMATCH RECOVERY_TARGETS_UNVERIFIED RELEASE_INVALID
RESTORE_BARRIER_CLOSED RESTORE_WATERMARK_UNAVAILABLE RUNTIME_INIT_FAILED RUNTIME_UNAVAILABLE SCHEMA_AHEAD_OF_TARGET
SCHEMA_BEHIND_TARGET SCHEMA_INCOMPATIBLE SCHEMA_INSPECT_FAILED SCHEMA_MIGRATIONS_QUERY_FAILED SCHEMA_VERSION_DRIFT
SECRET_UNAVAILABLE SHUTTING_DOWN_DRAIN SIGNED_MIGRATION_HISTORY_DRIFT SOCKET_BIND_FAILED SOCKET_CHMOD_0600_FAILED
SOCKET_MODE_NOT_0600 SOCKET_NONBLOCK_FAILED SOCKET_PARENT_MISSING SOCKET_PARENT_NOT_REAL_DIR SOCKET_PARENT_UNAVAILABLE
SOCKET_PATH_SYMLINK_OR_DIR SOCKET_STAT_FAILED SSL_ROOT_CERT_EMPTY SSL_ROOT_CERT_INVALID STALE_SOCKET_REMOVE_FAILED
STARTUP_PROFILE_QUERY_FAILED STORAGE_UNAVAILABLE SYNTHETIC_SESSION_ADAPTER_FORBIDDEN SYSTEM_CLOCK_INVALID SYSTEM_CLOCK_OVERFLOW
TELEGRAM_API_CONFIG_INVALID TRUSTED_CONTEXT_INVALID TRUSTED_CONTEXT_UNAVAILABLE UNKNOWN_OR_MIXED_STARTUP_PROFILE
"#;
#[derive(Default)]
pub struct StartupOutputCodes {
    pub codes: std::collections::BTreeSet<String>,
    pub evidence_gap: bool,
}
pub fn startup_safe_label(value: &str) -> bool {
    STARTUP_SAFE_LABELS
        .split_ascii_whitespace()
        .any(|label| label == value)
}
pub fn startup_output_codes(raw: &[u8]) -> StartupOutputCodes {
    fn add(value: &str, result: &mut StartupOutputCodes) {
        if startup_safe_label(value) {
            result.codes.insert(value.to_owned());
        } else {
            result.evidence_gap = true;
        }
    }
    fn json_codes(value: &serde_json::Value, result: &mut StartupOutputCodes, depth: usize) {
        if depth > 16 {
            result.evidence_gap = true;
            return;
        }
        if let Some(object) = value.as_object() {
            for (key, value) in object {
                match key.as_str() {
                    "code" | "error" => {
                        if let Some(code) = value.as_str() {
                            add(code, result);
                        } else {
                            json_codes(value, result, depth + 1);
                        }
                    }
                    "codes" => {
                        if let Some(codes) = value.as_array() {
                            for code in codes {
                                if let Some(code) = code.as_str() {
                                    add(code, result);
                                } else {
                                    result.evidence_gap = true;
                                }
                            }
                        } else {
                            result.evidence_gap = true;
                        }
                    }
                    _ => json_codes(value, result, depth + 1),
                }
            }
        } else if let Some(values) = value.as_array() {
            for value in values {
                json_codes(value, result, depth + 1);
            }
        }
    }
    let mut result = StartupOutputCodes::default();
    if raw.iter().all(u8::is_ascii_whitespace) {
        return result;
    }
    if let Ok(value) = serde_json::from_slice::<serde_json::Value>(raw) {
        json_codes(&value, &mut result, 0);
        return result;
    }
    for line in raw.split(|b| *b == b'\n').filter(|line| !line.is_empty()) {
        let Ok(line) = std::str::from_utf8(line) else {
            result.evidence_gap = true;
            continue;
        };
        if let Some(code) = line.strip_prefix("genezis-core: ") {
            for part in code.trim_end_matches('\r').split(':') {
                add(part, &mut result);
            }
        } else if let Ok(value) = serde_json::from_str::<serde_json::Value>(line) {
            json_codes(&value, &mut result, 0);
        } else {
            result.evidence_gap = true;
        }
    }
    result
}
// STARTUP_DIAGNOSTIC_FILTER_END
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
    core_stdout: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
    core_capture_done: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    browser_started: bool,
    ft_operator_profile: bool,
    initial_trust_dir: Option<PathBuf>,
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
            core_stdout: Default::default(),
            core_capture_done: Default::default(),
            browser_started: false,
            ft_operator_profile: false,
            initial_trust_dir: None,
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
        if let Some(dir) = self.initial_trust_dir.take() {
            fs::remove_dir_all(dir).map_err(err)?;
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
        if let Some(dir) = self.initial_trust_dir.take() {
            let _ = fs::remove_dir_all(dir);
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
        let mut command = Command::new("setpriv");
        // Initial-installation exception must never enter the running Core.
        command.env_remove("GENEZIS_FT_INITIAL_MODE");
        if self.ft_operator_profile {
            command.env("GENEZIS_FT_PROFILE", "operator-v1");
        } else {
            command.env_remove("GENEZIS_FT_PROFILE");
        }
        let mut child = command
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
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(err)?;
        fn capture<R: std::io::Read + Send + 'static>(
            mut pipe: R,
            bytes: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
            done: std::sync::Arc<std::sync::atomic::AtomicUsize>,
        ) {
            std::thread::spawn(move || {
                let mut chunk = [0u8; 4096];
                while let Ok(n) = pipe.read(&mut chunk) {
                    if n == 0 {
                        break;
                    }
                    if let Ok(mut bytes) = bytes.lock() {
                        let keep = n.min(65536usize.saturating_sub(bytes.len()));
                        bytes.extend_from_slice(&chunk[..keep]);
                    }
                }
                done.fetch_add(1, std::sync::atomic::Ordering::Release);
            });
        }
        self.core_stderr = Default::default();
        self.core_stdout = Default::default();
        self.core_capture_done = Default::default();
        capture(
            child
                .stderr
                .take()
                .ok_or(FixtureError("LIVE_ACT_CORE_CAPTURE_FAILED"))?,
            self.core_stderr.clone(),
            self.core_capture_done.clone(),
        );
        capture(
            child
                .stdout
                .take()
                .ok_or(FixtureError("LIVE_ACT_CORE_CAPTURE_FAILED"))?,
            self.core_stdout.clone(),
            self.core_capture_done.clone(),
        );
        self.core = Some(child);
        Ok(())
    }
    /// Safe actual snapshot BEFORE Drop/cleanup; raw stderr never serialized.
    pub async fn startup_snapshot(&mut self, base: &str) -> serde_json::Value {
        use std::os::unix::process::ExitStatusExt;
        let pid = self.core.as_ref().map(Child::id);
        let exit = self.core.as_mut().and_then(|p| p.try_wait().ok().flatten());
        if exit.is_some() {
            // Bounded pipe-drain synchronization, not another startup attempt.
            for _ in 0..20 {
                if self
                    .core_capture_done
                    .load(std::sync::atomic::Ordering::Acquire)
                    == 2
                {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(5)).await;
            }
        }
        let live = self
            .request(&serde_json::json!({"url":format!("{base}/health/live")}))
            .ok();
        let response = self
            .request(&serde_json::json!({"url":format!("{base}/health/ready")}))
            .ok();
        let http_status = response.as_ref().and_then(|v| v["status"].as_u64());
        let mut readiness_codes = Vec::new();
        let mut readiness_code_gap = false;
        if let Some(codes) = response
            .as_ref()
            .and_then(|v| v["body"]["codes"].as_array())
        {
            for value in codes {
                if let Some(code) = value.as_str().filter(|v| startup_safe_label(v)) {
                    readiness_codes.push(code.to_owned());
                } else {
                    readiness_code_gap = true;
                }
            }
        }
        let stderr = self.core_stderr.lock().ok();
        let stdout = self.core_stdout.lock().ok();
        let stderr_codes = stderr
            .as_ref()
            .map(|bytes| startup_output_codes(bytes))
            .unwrap_or_default();
        let stdout_codes = stdout
            .as_ref()
            .map(|bytes| startup_output_codes(bytes))
            .unwrap_or_default();
        let output_truncated = stderr.as_ref().is_some_and(|b| b.len() >= 65536)
            || stdout.as_ref().is_some_and(|b| b.len() >= 65536);
        let stderr_bytes = stderr.as_ref().map(|b| b.len());
        let stdout_bytes = stdout.as_ref().map(|b| b.len());
        let capture_complete = self
            .core_capture_done
            .load(std::sync::atomic::Ordering::Acquire)
            == 2;
        let evidence_gap = readiness_code_gap
            || stderr_codes.evidence_gap
            || stdout_codes.evidence_gap
            || output_truncated
            || (exit.is_some() && !capture_complete)
            || (exit.as_ref().is_some_and(|e| !e.success())
                && stderr_codes.codes.is_empty()
                && stdout_codes.codes.is_empty());
        drop(stderr);
        drop(stdout);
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
            (
                "config",
                if self.ft_operator_profile {
                    self.work.join("ft-runtime/ft.pilot.json")
                } else {
                    self.work.join("pilot.json")
                },
            ),
            ("pg_ca", self.work.join("postgres-ca.crt")),
            ("secrets_root", self.work.join("secrets")),
            (
                "recovery",
                if self.ft_operator_profile {
                    self.work.join("ft-runtime/recovery.json")
                } else {
                    self.work.join("recovery.json")
                },
            ),
            (
                "recovery_trust",
                if self.ft_operator_profile {
                    self.work.join("ft-runtime/recovery-trust.json")
                } else {
                    self.work.join("recovery-trust.json")
                },
            ),
            (
                "op_store",
                if self.ft_operator_profile {
                    self.work.join("ft-runtime/op-authority.json")
                } else {
                    self.work.join("op-authority.json")
                },
            ),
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
            "stderr_codes":stderr_codes.codes,"stdout_codes":stdout_codes.codes,"diagnostic_evidence_gap":evidence_gap,"output_truncated":output_truncated,"capture_complete":capture_complete,"stderr_bytes":stderr_bytes,"stdout_bytes":stdout_bytes,"db_available":db_available,"files":files})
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
    pub ft_activation_receipt: Option<String>,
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
/// Shared APIs return fixed FT codes. Keep only the bounded code token and a
/// closed local stage; never print arbitrary errors, credential bytes or Debug.
#[cfg(feature = "ft-provisioning")]
fn ft_shared_failure(stage: &'static str, code: &str, fallback: &'static str) -> FixtureError {
    let known_stage = matches!(
        stage,
        "CREDENTIAL_SIGNING"
            | "BASE_INITIALIZE"
            | "OP_PREPARE"
            | "RECOVERY_PREPARE"
            | "OP_VERIFY"
            | "RECOVERY_VERIFY"
            | "FIRST_ACTIVE"
            | "ACTIVE_REPLAY"
            | "CLI_VERIFY"
            | "CLI_DEFAULT_VERIFY"
    );
    if known_stage
        && (4..=128).contains(&code.len())
        && code.starts_with("FT_")
        && code
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
    {
        eprintln!("FT_INITIAL_TRUST_DIAGNOSTIC stage={stage} code={code}");
    }
    FixtureError(fallback)
}

/// Invoke the retained operator executable selected by ROOT. Only fixed FT
/// tokens are relayed; test output, env values and credential data stay private.
#[cfg(feature = "ft-provisioning")]
fn retained_ft_operator(
    fixture: &TargetFixture,
    action: &'static str,
    config: &Path,
    authorization: &Path,
    release_trust: &Path,
    trust_dir: &Path,
    runtime_dir: &Path,
    expect_already_active: bool,
) -> Result<()> {
    let path = PathBuf::from(
        env::var("FT_RETAINED_HELPER").map_err(|_| FixtureError("FT_RETAINED_HELPER_REQUIRED"))?,
    );
    let meta =
        fs::symlink_metadata(&path).map_err(|_| FixtureError("FT_RETAINED_HELPER_UNREADABLE"))?;
    if !path.is_absolute()
        || !meta.is_file()
        || meta.file_type().is_symlink()
        || meta.mode() & 0o111 == 0
        || !matches!(action, "initialize" | "activate")
    {
        return Err(FixtureError("FT_RETAINED_HELPER_INVALID"));
    }
    let output = Command::new(path)
        .args(["--exact", "operator_initialize", "--ignored", "--nocapture"])
        .env("GENEZIS_FT_PROFILE", "operator-v1")
        .env("GENEZIS_FT_INITIAL_MODE", "single-owner-v1")
        .env("GENEZIS_FT_BASE_ACTION", action)
        .env("GENEZIS_FT_BASE_CONFIG", config)
        .env("GENEZIS_FT_BASE_AUTHORIZATION", authorization)
        .env("GENEZIS_FT_BASE_RELEASE_TRUST", release_trust)
        .env("GENEZIS_FT_BASE_DB_REF", "file:///database?version=1")
        .env("GENEZIS_FT_BASE_HOST", fixture.inputs.get("PG_HOST")?)
        .env("GENEZIS_FT_BASE_PORT", fixture.inputs.get("PG_PORT")?)
        .env("GENEZIS_FT_BASE_DATABASE", fixture.database_name())
        .env("GENEZIS_FT_BASE_CA", fixture.inputs.path("PG_CA_PATH")?)
        .env("GENEZIS_FT_BASE_INITIAL_TRUST", trust_dir)
        .env("GENEZIS_FT_BASE_RUNTIME_DIR", runtime_dir)
        .env("RUST_BACKTRACE", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|_| FixtureError("FT_RETAINED_HELPER_START_FAILED"))?;
    if output.stdout.len() + output.stderr.len() > 65_536 {
        return Err(FixtureError("FT_RETAINED_HELPER_OUTPUT_LIMIT"));
    }
    let raw: Vec<u8> = output
        .stdout
        .iter()
        .chain(output.stderr.iter())
        .copied()
        .collect();
    let text =
        std::str::from_utf8(&raw).map_err(|_| FixtureError("FT_RETAINED_HELPER_OUTPUT_INVALID"))?;
    let codes: Vec<&str> = text
        .split(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
        .filter(|code| code.starts_with("FT_") && (4..=128).contains(&code.len()))
        .collect();
    if expect_already_active {
        if !output.status.success() && codes.contains(&"FT_ALREADY_ACTIVE") {
            return Ok(());
        }
    } else {
        let marker = if action == "initialize" {
            "FT_BASE_INITIALIZED=true"
        } else {
            "FT_INITIAL_ACTIVE=true"
        };
        if output.status.success()
            && text.split_whitespace().any(|word| word == marker)
            && text.contains("1 passed; 0 failed;")
        {
            return Ok(());
        }
    }
    let stage = if action == "initialize" {
        "BASE_INITIALIZE"
    } else if expect_already_active {
        "ACTIVE_REPLAY"
    } else {
        "FIRST_ACTIVE"
    };
    for code in codes {
        let _ = ft_shared_failure(stage, code, "FT_RETAINED_HELPER_FAILED");
    }
    Err(FixtureError("FT_RETAINED_HELPER_FAILED"))
}

/// Same CLI/input with only the child mode removed proves that the ordinary
/// default still demands independent confirmation. No global env mutation.
#[cfg(feature = "ft-provisioning")]
fn retained_single_owner_cli_verify(dir: &Path, single: bool) -> Result<()> {
    let cli = PathBuf::from(
        env::var("FT_RETAINED_CLI").map_err(|_| FixtureError("FT_RETAINED_CLI_REQUIRED"))?,
    );
    let meta =
        fs::symlink_metadata(&cli).map_err(|_| FixtureError("FT_RETAINED_CLI_UNREADABLE"))?;
    if !cli.is_absolute()
        || !meta.is_file()
        || meta.file_type().is_symlink()
        || meta.mode() & 0o111 == 0
    {
        return Err(FixtureError("FT_RETAINED_CLI_INVALID"));
    }
    let config = dir.join("ft.pilot.json");
    let protected = fs::symlink_metadata(&config).map_err(err)?;
    if !protected.is_file()
        || protected.uid() != 0
        || protected.mode() & 0o7777 != 0o600
        || protected.nlink() != 1
    {
        return Err(FixtureError("FT_CLI_PROTECTED_CONFIG_REQUIRED"));
    }
    let mut command = Command::new(cli);
    command
        .args(["verify", "--dir"])
        .arg(dir)
        .arg("--config")
        .arg(config)
        .env("GENEZIS_FT_PROFILE", "operator-v1")
        .env("RUST_BACKTRACE", "0");
    if single {
        command.env("GENEZIS_FT_INITIAL_MODE", "single-owner-v1");
    } else {
        command.env_remove("GENEZIS_FT_INITIAL_MODE");
    }
    let output = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|_| FixtureError("FT_RETAINED_CLI_START_FAILED"))?;
    if output.stdout.len() + output.stderr.len() > 65_536 {
        return Err(FixtureError("FT_RETAINED_CLI_OUTPUT_LIMIT"));
    }
    let raw: Vec<u8> = output
        .stdout
        .iter()
        .chain(output.stderr.iter())
        .copied()
        .collect();
    let text =
        std::str::from_utf8(&raw).map_err(|_| FixtureError("FT_RETAINED_CLI_OUTPUT_INVALID"))?;
    let codes: Vec<&str> = text
        .split(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
        .filter(|code| code.starts_with("FT_") && (4..=128).contains(&code.len()))
        .collect();
    if single
        && output.status.success()
        && text
            .split_whitespace()
            .any(|word| word == "FT_INITIAL_TRUST_VERIFIED")
    {
        return Ok(());
    }
    if !single
        && !output.status.success()
        && codes
            .iter()
            .any(|code| matches!(*code, "FT_TRUST_PINS_INVALID" | "FT_TRUST_OP_VERIFY_FAILED"))
    {
        return Ok(());
    }
    for code in codes {
        let _ = ft_shared_failure(
            if single {
                "CLI_VERIFY"
            } else {
                "CLI_DEFAULT_VERIFY"
            },
            code,
            "FT_SINGLE_OWNER_CLI_BOUNDARY_FAILED",
        );
    }
    Err(FixtureError("FT_SINGLE_OWNER_CLI_BOUNDARY_FAILED"))
}

/// Independent disposable Ed25519 signer inputs for the one isolated scenario.
/// Real cryptography is exercised; this does not qualify human/offline custody.
/// No signing seed/private cold key is written into the installed directory.
#[cfg(feature = "ft-provisioning")]
fn prepare_ft_trust_inputs(
    fixture: &TargetFixture,
    dir: &Path,
    deployment: &str,
    release: &str,
    digest: &str,
    now: &str,
    config: &[u8],
) -> Result<()> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use ed25519_dalek::{Signer, SigningKey};
    use std::io::Write;
    let database = fixture.database_name();
    if database.is_empty()
        || database.len() > 63
        || !database
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        || !database.as_bytes()[0].is_ascii_lowercase()
    {
        return Err(FixtureError("FT_PERMIT_DATABASE_ID_INVALID"));
    }
    let mut seeds = [[0u8; 32]; 2];
    for seed in &mut seeds {
        getrandom::getrandom(seed).map_err(err)?;
    }
    let keys: [SigningKey; 2] = std::array::from_fn(|i| SigningKey::from_bytes(&seeds[i]));
    let public: Vec<String> = keys
        .iter()
        .map(|key| STANDARD.encode(key.verifying_key().to_bytes()))
        .collect();
    if public
        .iter()
        .collect::<std::collections::BTreeSet<_>>()
        .len()
        != 2
    {
        return Err(FixtureError("FT_DISTINCT_SIGNER_KEYS_REQUIRED"));
    }
    let mut challenge = [0u8; 32];
    getrandom::getrandom(&mut challenge).map_err(err)?;
    let challenge: String = challenge.iter().map(|b| format!("{b:02x}")).collect();
    let current = chrono::DateTime::parse_from_rfc3339(now).map_err(err)?;
    let expires = (current + chrono::Duration::seconds(900)).to_rfc3339();
    let permit = genezis_runtime::core_ops::install::sign_installation_permit(
        &format!("ft-permit-{challenge}"),
        deployment,
        database,
        1,
        release,
        3,
        now,
        &expires,
        seeds[0],
    )
    .map_err(err)?;
    for seed in &mut seeds {
        seed.fill(0);
    }
    genezis_runtime::core_ops::install::verify_installation_permit(&permit, current.timestamp())
        .map_err(err)?;
    let pins = serde_json::json!({"mode":"single-owner-v1","issuer":public[0],"cold":public[1]});
    let write = |name: &str, bytes: &[u8]| -> Result<()> {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(dir.join(name))
            .map_err(err)?;
        file.write_all(bytes).map_err(err)?;
        file.sync_all().map_err(err)?;
        let meta = file.metadata().map_err(err)?;
        if meta.uid() != 0 || meta.mode() & 0o7777 != 0o600 || meta.nlink() != 1 {
            return Err(FixtureError("FT_INITIAL_TRUST_INPUT_CUSTODY_INVALID"));
        }
        Ok(())
    };
    // CLI verifies a protected root-owned copy, not the service UID copy.
    write("ft.pilot.json", config)?;
    write("permit.json", &serde_json::to_vec(&permit).map_err(err)?)?;
    write("pins.json", &serde_json::to_vec(&pins).map_err(err)?)?;
    for (index, role) in ["issuer"].iter().enumerate() {
        let bytes = genezis_runtime::core_ops::authority_port::ft_op::signing_bytes(
            &permit, &pins, digest, role,
        )
        .map_err(|code| {
            ft_shared_failure(
                "CREDENTIAL_SIGNING",
                &code,
                "FT_INITIAL_TRUST_SIGNING_BYTES_FAILED",
            )
        })?;
        write(
            &format!("{role}.sig"),
            STANDARD
                .encode(keys[index].sign(&bytes).to_bytes())
                .as_bytes(),
        )?;
    }
    fs::File::open(dir)
        .and_then(|file| file.sync_all())
        .map_err(err)
}

/// Shared real setup entry for both existing targets. It fails on actual missing
/// permissions/readiness rather than returning a fabricated admitted fixture.
pub async fn prepare(target: &str) -> Result<PreparedPilot> {
    prepare_profile(target, false).await
}
/// Separate explicitly selected nondefault FT build; no mutation of process env
/// or ordinary pilot startup. Only disposable operator inputs are provisioned.
#[cfg(feature = "ft-provisioning")]
pub async fn prepare_ft_provisioning() -> Result<PreparedPilot> {
    // S5's real operator API requires explicit selection in this process too.
    // Never set process-global env from a multithreaded async test.
    if env::var("GENEZIS_FT_PROFILE").as_deref() != Ok("operator-v1") {
        return Err(FixtureError("FT_FIXTURE_PARENT_PROFILE_REQUIRED"));
    }
    if env::var("GENEZIS_FT_INITIAL_MODE").as_deref() != Ok("single-owner-v1") {
        return Err(FixtureError("FT_FIXTURE_INITIAL_MODE_REQUIRED"));
    }
    prepare_profile("security", true).await
}
async fn prepare_profile(target: &str, ft_operator: bool) -> Result<PreparedPilot> {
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
    f.ft_operator_profile = ft_operator;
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
    if !ft_operator {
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
    }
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
    async fn publish_declared_config(
        fixture: &TargetFixture,
        deployment: &str,
        digest: &str,
        config_value: &serde_json::Value,
    ) -> Result<()> {
        let mut db = fixture.connect().await?;
        let mut tx = db.begin().await.map_err(err)?;
        sqlx::query("INSERT INTO public.config_revision(deployment_id,version,expected_parent,digest,normalized_config,installation_receipt_id,created_at,status) VALUES($1,1,0,$2,$3,'DECLARED_ALREADY_INSTALLED_BASE_INPUT',clock_timestamp(),'ACTIVE')").bind(deployment).bind(digest).bind(config_value).execute(&mut *tx).await.map_err(err)?;
        sqlx::query(
            "INSERT INTO public.active_config(deployment_id,version,generation) VALUES($1,1,1)",
        )
        .bind(deployment)
        .execute(&mut *tx)
        .await
        .map_err(err)?;
        tx.commit().await.map_err(err)?;
        db.close().await.map_err(err)?;
        Ok(())
    }
    if !ft_operator {
        publish_declared_config(&f, &deployment, &digest, &config_value).await?;
    }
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
    let trust_dir = if ft_operator {
        let parent = f.inputs.path("WORK_DIR")?;
        let metadata = fs::symlink_metadata(&parent).map_err(err)?;
        if !metadata.is_dir() || metadata.uid() != 0 || metadata.mode() & 0o022 != 0 {
            return Err(FixtureError("FT_INITIAL_TRUST_PARENT_UNPROTECTED"));
        }
        let dir = parent.join(format!("{}-initial-trust", f.database_name()));
        fs::create_dir(&dir).map_err(err)?;
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).map_err(err)?;
        f.initial_trust_dir = Some(dir.clone());
        dir
    } else {
        f.work.clone()
    };
    let runtime_dir = if ft_operator {
        f.work.join("ft-runtime")
    } else {
        trust_dir.clone()
    };
    let runtime_config = if ft_operator {
        runtime_dir.join("ft.pilot.json")
    } else {
        f.work.join("pilot.json")
    };
    let op_store = runtime_dir.join("op-authority.json");
    let mut ft_activation_receipt = None;
    if ft_operator {
        #[cfg(feature = "ft-provisioning")]
        {
            diagnostic_phase("prepare_ft_operator_base");
            retained_ft_operator(
                &f,
                "initialize",
                &f.work.join("pilot.json"),
                &authorization,
                protected_registry,
                &trust_dir,
                &runtime_dir,
                false,
            )?;
            diagnostic_phase("prepare_ft_initial_trust");
            // The actual signed permit/pins are the ONLY initial trust source.
            prepare_ft_trust_inputs(
                &f,
                &trust_dir,
                &deployment,
                &release_id,
                &digest,
                &now,
                &config,
            )?;
            let operator_now = chrono::DateTime::parse_from_rfc3339(&now)
                .map_err(err)?
                .timestamp();
            genezis_runtime::core_ops::authority_port::ft_op::prepare(
                &trust_dir,
                &digest,
                operator_now,
            )
            .map_err(|code| ft_shared_failure("OP_PREPARE", &code, "FT_OP_PREPARE_FAILED"))?;
            genezis_runtime::core_ops::ft_recovery::prepare(&trust_dir, &deployment).map_err(
                |code| ft_shared_failure("RECOVERY_PREPARE", &code, "FT_RECOVERY_PREPARE_FAILED"),
            )?;
            genezis_runtime::core_ops::authority_port::ft_op::verify(
                &trust_dir,
                &digest,
                operator_now,
            )
            .map_err(|code| ft_shared_failure("OP_VERIFY", &code, "FT_OP_VERIFY_FAILED"))?;
            genezis_runtime::core_ops::ft_recovery::verify(&trust_dir, &deployment).map_err(
                |code| ft_shared_failure("RECOVERY_VERIFY", &code, "FT_RECOVERY_VERIFY_FAILED"),
            )?;
            retained_single_owner_cli_verify(&trust_dir, true)?;
            retained_single_owner_cli_verify(&trust_dir, false)?;
            // The helper validates exact genuine originals against isolated
            // service copies, including UID10001/0600 and identical config bytes.
            fs::create_dir(&runtime_dir).map_err(err)?;
            fs::set_permissions(&runtime_dir, fs::Permissions::from_mode(0o700)).map_err(err)?;
            std::os::unix::fs::chown(&runtime_dir, Some(10001), Some(10001)).map_err(err)?;
            for name in ["op-authority.json", "recovery.json", "recovery-trust.json"] {
                let bytes = fs::read(trust_dir.join(name)).map_err(err)?;
                f.write_private(&runtime_dir.join(name), &bytes)?;
            }
            f.write_private(&runtime_config, &config)?;
            diagnostic_phase("prepare_ft_first_active");
            retained_ft_operator(
                &f,
                "activate",
                &runtime_config,
                &authorization,
                protected_registry,
                &trust_dir,
                &runtime_dir,
                false,
            )?;
            let mut observed = f.connect().await.map_err(|e| {
                eprintln!("FT_CHECK=POSTGRES_FAIL");
                e
            })?;
            eprintln!("FT_CHECK=POSTGRES_PASS");
            let active = sqlx::query_scalar::<_, String>(
                "SELECT p.receipt_id FROM public.installation_permit_consumption p JOIN public.config_revision c ON c.installation_receipt_id=p.receipt_id AND c.deployment_id=p.deployment_id AND c.version=1 AND c.status='ACTIVE' JOIN public.active_config a ON a.deployment_id=c.deployment_id AND a.version=c.version WHERE p.deployment_id=$1 AND p.config_digest=$2",
            ).bind(&deployment).bind(&digest).fetch_one(&mut observed).await;
            observed.close().await.map_err(err)?;
            eprintln!(
                "FT_CHECK={}",
                if active.as_ref().is_ok_and(|v| !v.is_empty()) {
                    "ACTIVE_PASS"
                } else {
                    "ACTIVE_FAIL"
                }
            );
            let active = active.map_err(|_| FixtureError("FT_ACTIVE_RECEIPT_READ_FAILED"))?;
            if active.is_empty() {
                return Err(FixtureError("FT_ACTIVE_RECEIPT_MISSING"));
            }
            retained_ft_operator(
                &f,
                "activate",
                &runtime_config,
                &authorization,
                protected_registry,
                &trust_dir,
                &runtime_dir,
                true,
            )?;
            ft_activation_receipt = Some(active);
        }
        #[cfg(not(feature = "ft-provisioning"))]
        return Err(FixtureError("FT_FIXTURE_FEATURE_REQUIRED"));
    } else {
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
    }
    primary.close().await.map_err(err)?;
    let recovery = runtime_dir.join("recovery.json");
    let recovery_trust = runtime_dir.join("recovery-trust.json");
    if !ft_operator {
        diagnostic_phase("prepare_recovery");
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
    }
    // Child10001 retains namespace-scoped DAC read/search for the actual
    // root0600 readonly registry. Use the context's exact trust path, not a
    // readable substitute: S1 re-verifies installed custody on every probe.
    let core_trust = protected_registry.to_path_buf();
    if !ft_operator {
        for p in [&recovery, &recovery_trust, &op_store] {
            std::os::unix::fs::chown(p, Some(10001), Some(10001)).map_err(err)?;
        }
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
        runtime_config.to_string_lossy().into_owned(),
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
    if ft_operator {
        let owner = f.inputs.get("OWNER_TELEGRAM_USER_ID")?.to_owned();
        let path = f.work.join("secrets/ft_allowlist");
        f.write_private(&path, format!("{owner}\n").as_bytes())?;
    }
    if ft_operator && env::var("FT_CONTINUOUS_SCENARIO").as_deref() == Ok("1") {
        for installed in [false, true] {
            let mut verify = Command::new(f.inputs.path("CORE_BIN")?);
            verify
                .env_remove("GENEZIS_FT_INITIAL_MODE")
                .args([
                    "artifact",
                    "verify",
                    "--manifest",
                    "release.json",
                    "--authorization",
                ])
                .arg(&authorization)
                .arg("--release-trust")
                .arg(&core_trust);
            if !installed {
                verify.arg("--release-root").arg(&core_release);
            }
            let output = verify.output().map_err(err)?;
            eprintln!(
                "FT_CHECK={}",
                match (installed, output.status.success()) {
                    (false, true) => "RELEASE_PASS",
                    (false, false) => "RELEASE_FAIL",
                    (true, true) => "CONTEXT_PASS",
                    (true, false) => "CONTEXT_FAIL",
                }
            );
            if !output.status.success() {
                for bytes in [&output.stdout, &output.stderr] {
                    for code in startup_output_codes(bytes).codes {
                        eprintln!("FT_VERIFY_CODE={code}");
                    }
                }
            }
        }
    }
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
    eprintln!("FT_CHECK=CORE_READY");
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
        ft_activation_receipt,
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

impl PreparedPilot {
    /// One anonymous first-view capture only; no login/session injection or suite.
    /// S1 calls before cleanup and records the returned boolean separately.
    pub fn first_browser_screenshot(&mut self) -> Result<bool> {
        if self.fixture.browser_started {
            return Err(FixtureError("LIVE_ACT_BROWSER_ALREADY_STARTED"));
        }
        self.fixture.browser_started = true;
        let chrome = self.fixture.inputs.path("CHROME_BIN")?;
        if chrome == Path::new("/usr/bin/false") || !chrome.is_file() {
            return Ok(false);
        }
        let work = self.fixture.work.join("first-browser");
        fs::create_dir(&work).map_err(err)?;
        fs::set_permissions(&work, fs::Permissions::from_mode(0o700)).map_err(err)?;
        std::os::unix::fs::chown(&work, Some(10001), Some(10001)).map_err(err)?;
        let png = work.join("first-interface.png");
        let mut child = Command::new("setsid")
            .arg(chrome)
            .args([
                "--headless=new",
                "--no-sandbox",
                "--disable-gpu",
                "--disable-dev-shm-usage",
                "--disable-background-networking",
                "--no-first-run",
                "--no-default-browser-check",
                "--hide-scrollbars",
                "--window-size=1280,900",
                "--timeout=15000",
                "--virtual-time-budget=3000",
            ])
            .arg(format!(
                "--user-data-dir={}",
                work.join("profile").display()
            ))
            .arg(format!(
                "--ignore-certificate-errors-spki-list={}",
                self.chromium_spki
            ))
            .arg(format!("--screenshot={}", png.display()))
            .arg(format!("{}/app/", self.origin))
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", &work)
            .env("TMPDIR", &work)
            .env("LANG", "C.UTF-8")
            .uid(10001)
            .gid(10001)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(err)?;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) if std::time::Instant::now() < deadline => {
                    std::thread::sleep(std::time::Duration::from_millis(50))
                }
                _ => break None,
            }
        };
        // Own isolated process group only; reap Chrome and any remaining helpers.
        let _ = Command::new("kill")
            .args(["-KILL", "--", &format!("-{}", child.id())])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = child.wait();
        if !status.is_some_and(|s| s.success()) {
            return Ok(false);
        }
        let meta = fs::symlink_metadata(&png).map_err(err)?;
        if !meta.is_file()
            || meta.file_type().is_symlink()
            || meta.uid() != 10001
            || meta.len() > 2 * 1024 * 1024
        {
            return Ok(false);
        }
        let bytes = fs::read(png).map_err(err)?;
        if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Ok(false);
        }
        let path = self
            .fixture
            .inputs
            .path("SCREENSHOT_DIR")?
            .join("first-interface.png");
        use std::io::Write;
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(path)
            .map_err(err)?;
        file.write_all(&bytes).map_err(err)?;
        Ok(true)
    }
}

impl PreparedPilot {
    /// Atomic disposable protected-file replacement, no SQL/authority write.
    #[cfg(feature = "ft-provisioning")]
    pub fn ft_replace_allowlist(&self, ids: &[u64]) -> Result<()> {
        if !self.fixture.ft_operator_profile || ids.iter().any(|id| *id == 0) {
            return Err(FixtureError("FT_FIXTURE_PROFILE_REQUIRED"));
        }
        let mut unique = std::collections::BTreeSet::new();
        if !ids.iter().all(|id| unique.insert(*id)) {
            return Err(FixtureError("FT_FIXTURE_DUPLICATE_ID"));
        }
        let parent = self.fixture.work.join("secrets");
        let temporary = parent.join("ft_allowlist.next");
        let bytes = ids.iter().map(|id| format!("{id}\n")).collect::<String>();
        self.fixture.write_private(&temporary, bytes.as_bytes())?;
        fs::rename(&temporary, parent.join("ft_allowlist")).map_err(err)?;
        fs::File::open(parent)
            .and_then(|file| file.sync_all())
            .map_err(err)
    }
}

impl PreparedPilot {
    /// DATA inspection of actual initialized outputs, never a constructed role.
    #[cfg(feature = "ft-provisioning")]
    pub fn ft_assert_single_owner_inputs(&self) -> Result<()> {
        if !self.fixture.ft_operator_profile {
            return Err(FixtureError("FT_SINGLE_OWNER_FIXTURE_REQUIRED"));
        }
        let dir = self
            .fixture
            .initial_trust_dir
            .as_ref()
            .ok_or(FixtureError("FT_SINGLE_OWNER_TRUST_MISSING"))?;
        let pins: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.join("pins.json")).map_err(err)?).map_err(err)?;
        if pins.as_object().is_none_or(|fields| fields.len() != 3)
            || pins["mode"] != "single-owner-v1"
            || !pins["issuer"].is_string()
            || !pins["cold"].is_string()
            || pins["issuer"] == pins["cold"]
        {
            return Err(FixtureError("FT_SINGLE_OWNER_PINS_INVALID"));
        }
        for name in ["requester.sig", "authorizer.sig"] {
            match fs::symlink_metadata(dir.join(name)) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                _ => return Err(FixtureError("FT_SINGLE_OWNER_FAKE_SIGNATURE_FORBIDDEN")),
            }
        }
        let store: serde_json::Value = serde_json::from_slice(
            &fs::read(self.fixture.work.join("ft-runtime/op-authority.json")).map_err(err)?,
        )
        .map_err(err)?;
        let state = &store["op_case"];
        if state["trust_head"]["issuer_id"] != "ft-initial-issuer" {
            return Err(FixtureError("FT_SINGLE_OWNER_TRUST_HEAD_INVALID"));
        }
        for field in [
            "roster",
            "principals",
            "factors",
            "used_assertions",
            "challenges",
            "sessions",
            "proofs",
            "cases",
            "grants",
            "approvals",
            "receipts",
            "receipt_keys",
        ] {
            if state[field]
                .as_object()
                .is_none_or(|records| !records.is_empty())
            {
                return Err(FixtureError("FT_SINGLE_OWNER_FAKE_OP_AUTHORITY_FORBIDDEN"));
            }
        }
        for field in ["history", "audit"] {
            if state[field]
                .as_array()
                .is_none_or(|records| !records.is_empty())
            {
                return Err(FixtureError("FT_SINGLE_OWNER_FAKE_OP_HISTORY_FORBIDDEN"));
            }
        }
        Ok(())
    }
}

/// Numeric-only observation protocol. Credentials and response bodies stay private.
#[cfg(feature = "ft-provisioning")]
#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct FtRefreshMetrics {
    session_statuses: Vec<u64>,
    ready_statuses: Vec<u64>,
    before_status: u64,
    during_status: u64,
    after_status: u64,
    ready_status: u64,
    request_start_ns: u64,
    request_end_ns: u64,
    replace_start_ns: u64,
    replace_end_ns: u64,
    overlap_ns: u64,
    first_failure_ns: u64,
    recovered_ns: u64,
    recovery_ms: u64,
    probe_count: u64,
    ready_probe_count: u64,
    read_method_post: u64,
    replace_failed: u64,
}

#[cfg(feature = "ft-provisioning")]
impl PreparedPilot {
    pub fn ft_continuous_enabled(&self) -> Result<bool> {
        match env::var("FT_CONTINUOUS_SCENARIO") {
            Err(env::VarError::NotPresent) => Ok(false),
            Ok(value) if value == "1" && self.fixture.ft_operator_profile => Ok(true),
            _ => Err(FixtureError("FT_CONTINUOUS_MODE_INVALID")),
        }
    }

    /// Real wall time and the shared operator implementation, inside the same
    /// disposable mount namespace. No systemd, clock changes or signing keys.
    pub async fn ft_continuous_window(
        &self,
        cookie: &str,
        csrf: &str,
        subject: &str,
    ) -> Result<()> {
        require_namespace()?;
        let target = Path::new(genezis_runtime::installed_release_verifier::CONTEXT_PATH);
        let before: serde_json::Value =
            serde_json::from_slice(&fs::read(target).map_err(err)?).map_err(err)?;
        let module = PathBuf::from(
            env::var("FT_CONTEXT_MODULE")
                .map_err(|_| FixtureError("FT_CONTEXT_MODULE_REQUIRED"))?,
        );
        let meta = fs::symlink_metadata(&module).map_err(err)?;
        if !module.is_absolute() || !meta.is_file() || meta.file_type().is_symlink() {
            return Err(FixtureError("FT_CONTEXT_MODULE_INVALID"));
        }
        let backing = self
            .fixture
            .initial_trust_dir
            .as_ref()
            .ok_or(FixtureError("FT_SINGLE_OWNER_TRUST_MISSING"))?
            .join("context-refresh");
        fs::create_dir(&backing).map_err(err)?;
        fs::set_permissions(&backing, fs::Permissions::from_mode(0o700)).map_err(err)?;
        // Only public signed authorization, registry and context enter Python.
        // It verifies the real Ed25519 signature before calling S2's pure renew
        // and mount replacement. Backing retains one context and its shared lock.
        const REFRESH: &str = r#"
import base64,datetime,hashlib,http.client,importlib.util,json,os,pathlib,ssl,stat,subprocess,sys,threading,time,urllib.parse
# No trace or exception text crosses the child boundary.
stage=40
def failed(kind,value,trace):
 os._exit(stage)
sys.excepthook=failed
module,target,auth,backing=map(pathlib.Path,sys.argv[1:])
private=json.loads(sys.stdin.buffer.read(16385))
def need(ok):
 if not ok: raise ValueError()
def stamp(v):
 t=datetime.datetime.fromisoformat(v.replace('Z','+00:00'));need(t.utcoffset()==datetime.timedelta(0));return t
need(sys.dont_write_bytecode and len(json.dumps(private))<=16384)
origin=urllib.parse.urlsplit(private['origin']);core=urllib.parse.urlsplit(private['core'])
need(origin.scheme=='https' and origin.hostname=='127.0.0.1' and origin.port and not origin.username and not origin.password)
need(core.scheme=='http' and core.hostname=='127.0.0.1' and core.port and not core.username and not core.password)
tls=ssl.create_default_context(cafile=private['ca'])
headers={'origin':private['origin'],'cookie':private['cookie'],'x-csrf-token':private['csrf'],
 'content-type':'application/json','X-Contract-Manifest':'2','X-Contract-Version':'1'}
body=json.dumps({'request_id':'ft-refresh-session-read','scope':{'kind':'GLOBAL_OWNER'},'input':{}})
probes=0
ready_probes=0
session_statuses=[]
ready_statuses=[]
def connection(): return http.client.HTTPSConnection(origin.hostname,origin.port,context=tls,timeout=2)
def probe(conn=None):
 global probes
 probes+=1;need(probes<=8)
 conn=connection() if conn is None else conn
 start=time.monotonic_ns()
 try:
  # Retained Core exposes this read-only session contract via POST, not GET.
  conn.request('POST','/v2/contracts/CR-02.session.read.v1',body,headers)
  reply=conn.getresponse();status=reply.status;raw=reply.read(65537)
  need(len(raw)<=65536);value=json.loads(raw)
 except Exception:
  status=0;value={}
 finally: conn.close()
 session_statuses.append(status)
 return status,value,time.monotonic_ns(),start
def same(value,session):
 result=value.get('result',{})
 return result.get('session_id')==session and result.get('subject_id')==private['subject'] and result.get('role')=='owner' and result.get('purpose')=='STANDARD'
def ready():
 global ready_probes
 ready_probes+=1;need(ready_probes<=6)
 conn=http.client.HTTPConnection(core.hostname,core.port,timeout=2)
 try:
  conn.request('GET','/health/ready');reply=conn.getresponse();reply.read(65537);return reply.status
 except Exception: return 0
 finally: conn.close()
spec=importlib.util.spec_from_file_location('ft_context',module)
m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
time.sleep(120)
stage=41
now=datetime.datetime.now(datetime.timezone.utc)
c=json.loads(target.read_bytes());a=json.loads(auth.read_bytes())
need(stamp(c['authoritative_utc'])<=now<stamp(c['authoritative_until_utc']))
stage=42
reg=pathlib.Path(c['registry_path']);rb=reg.read_bytes();r=json.loads(rb)
need(hashlib.sha256(rb).hexdigest()==c['registry_sha256'])
stage=43
issuers=[i for i in r['issuers'] if i['issuer_id']==a['issuer_id'] and i['key_id']==a['key_id']]
need(len(issuers)==1);i=issuers[0]
need(i['revoked'] is False and i['algorithm']=='Ed25519')
need(stamp(a['issued_at'])<=now<stamp(a['expires_at']) and stamp(i['not_before'])<=now<stamp(i['expires_at']))
need(all(a[k]==c[k] for k in ('deployment_id','release_id','source_commit','source_tree','channel')))
stage=44
expiry=min(stamp(a['expires_at']),stamp(i['expires_at']))
def decode(v): return base64.urlsafe_b64decode(v+'='*((-len(v))%4))
key=decode(i['public_key']);sig=decode(a['signature']);need(len(key)==32 and len(sig)==64)
def write(p,b):
 with p.open('xb') as f:
  os.fchmod(f.fileno(),0o600);f.write(b);f.flush();os.fsync(f.fileno())
stage=45
msg=backing/'message';signature=backing/'signature';public=backing/'public.der'
write(msg,json.dumps({k:v for k,v in a.items() if k!='signature'},sort_keys=True,separators=(',',':'),ensure_ascii=False).encode())
write(signature,sig);write(public,bytes.fromhex('302a300506032b6570032100')+key)
stage=46
p=subprocess.run(['openssl','pkeyutl','-verify','-rawin','-pubin','-keyform','DER','-inkey',str(public),'-in',str(msg),'-sigfile',str(signature)],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,timeout=15)
need(p.returncode==0)
for path in (msg,signature,public): path.unlink()
stage=47
old=dict(c);new=m.renew(c,now,expiry);need(c==old)
need({k:v for k,v in new.items() if k not in ('authoritative_utc','authoritative_until_utc')}=={k:v for k,v in old.items() if k not in ('authoritative_utc','authoritative_until_utc')})
need(stamp(new['authoritative_utc'])<=now<stamp(new['authoritative_until_utc'])<=expiry)
need(datetime.timedelta(0)<stamp(new['authoritative_until_utc'])-stamp(new['authoritative_utc'])<=datetime.timedelta(seconds=300))
stage=48
source=backing/'context.json';write(source,json.dumps(new,separators=(',',':')).encode())
# Preconnect the reading client before triggering the real mount call. The
# replacing thread signals entry, immediately calls the shared function once,
# and never sleeps or waits for the HTTP request during the mount operation.
before_status,before_body,_,_=probe()
session=before_body.get('result',{}).get('session_id')
need(before_status==200 and isinstance(session,str) and session and same(before_body,session))
reading=connection();reading.connect()
entered=threading.Event();timing={'start':0,'end':0,'failed':0}
def replace():
 entered.set()
 timing['start']=time.monotonic_ns()
 try: m.replace_context(source,target)
 except BaseException: timing['failed']=1
 finally: timing['end']=time.monotonic_ns()
stage=49
worker=threading.Thread(target=replace)
worker.start();need(entered.wait(5))
during_status,during_body,request_end,request_start=probe(reading)
worker.join(95);need(not worker.is_alive())
replace_start,replace_end=timing['start'],timing['end']
overlap=max(0,min(request_end,replace_end)-max(request_start,replace_start))
first_failure=request_start if during_status!=200 else 0
after_status=0;ready_status=0;recovered=0
for attempt in range(6):
 after_status,after_body,end,start=probe()
 if after_status!=200 and not first_failure: first_failure=start
 ready_status=ready()
 ready_statuses.append(ready_status)
 if after_status not in (200,503) or ready_status not in (200,503): break
 if after_status==200 and same(after_body,session) and ready_status==200:
  recovered=time.monotonic_ns();break
 time.sleep(0.2)
metrics=dict(session_statuses=session_statuses,ready_statuses=ready_statuses,before_status=before_status,during_status=during_status,after_status=after_status,ready_status=ready_status,
 request_start_ns=request_start,request_end_ns=request_end,replace_start_ns=replace_start,replace_end_ns=replace_end,overlap_ns=overlap,
 first_failure_ns=first_failure,recovered_ns=recovered,recovery_ms=((recovered-first_failure+999999)//1000000 if first_failure and recovered else 0),
 probe_count=probes,ready_probe_count=ready_probes,read_method_post=1,replace_failed=timing['failed'])
# Emit numbers only, including failed overlap/recovery observations.
print(json.dumps(metrics,separators=(',',':')),flush=True)
need(timing['failed']==0)
need(overlap>0 and during_status in (200,503))
need(during_status!=200 or same(during_body,session))
need(after_status==200 and same(after_body,session) and ready_status==200 and recovered>0)
need(metrics['recovery_ms']<=30000)
stage=50
need(target.read_bytes()==source.read_bytes())
need({p.name for p in backing.iterdir()}=={'context.json','.replace-context.lock'})
need(backing.is_absolute() and backing.resolve()==backing)
stage=51
for path in backing.iterdir():
 meta=path.lstat()
 need(path.resolve()==path and stat.S_ISREG(meta.st_mode) and meta.st_uid==0 and meta.st_mode&0o7777==0o600 and meta.st_nlink==1)
 need(0<meta.st_size<=1048576 if path.name=='context.json' else meta.st_size==0)
stage=52
need((target.stat().st_dev,target.stat().st_ino)==(source.stat().st_dev,source.stat().st_ino))
"#;
        let mut child = Command::new("python3")
            .args(["-I", "-B", "-c", REFRESH])
            .arg(module)
            .arg(target)
            .arg(self.fixture.work.join("release-authorization.json"))
            .arg(&backing)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| FixtureError("FT_CONTEXT_REFRESH_START_FAILED"))?;
        // Same genuine cookie/CSRF only over a private pipe, never argv or files.
        let private = serde_json::to_vec(
            &serde_json::json!({"origin":self.origin,"core":self.core_http_url,
            "ca":self.ca_path,"cookie":cookie,"csrf":csrf,"subject":subject}),
        )
        .map_err(err)?;
        let sent = child
            .stdin
            .take()
            .ok_or(FixtureError("FT_REFRESH_PIPE_MISSING"))
            .and_then(|mut pipe| std::io::Write::write_all(&mut pipe, &private).map_err(err));
        if let Err(error) = sent {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }
        let start = std::time::Instant::now();
        let mut refreshed = false;
        while start.elapsed() < std::time::Duration::from_secs(310) {
            if !refreshed {
                match child.try_wait() {
                    Ok(Some(status)) if status.success() => {
                        eprintln!("FT_REFRESH_EXIT=0");
                        Self::ft_refresh_metrics(&mut child, true)?;
                        refreshed = true;
                        // Recheck immediately after the completed mount swap,
                        // then again past the original 300-second window.
                        self.ft_wait_ready().await?;
                    }
                    Ok(Some(status)) => {
                        eprintln!("FT_REFRESH_EXIT={}", status.code().unwrap_or(-1));
                        let _ = Self::ft_refresh_metrics(&mut child, false);
                        return Err(FixtureError("FT_CONTEXT_REFRESH_FAILED"));
                    }
                    Ok(None) => {}
                    Err(_) => {
                        let _ = child.kill();
                        let _ = child.wait();
                        return Err(FixtureError("FT_CONTEXT_REFRESH_WAIT_FAILED"));
                    }
                }
            }
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        }
        if !refreshed {
            let _ = child.kill();
            let _ = child.wait();
            return Err(FixtureError("FT_CONTEXT_REFRESH_TIMEOUT"));
        }
        let after: serde_json::Value =
            serde_json::from_slice(&fs::read(target).map_err(err)?).map_err(err)?;
        let parse =
            |v: &serde_json::Value, key: &str| -> Result<chrono::DateTime<chrono::FixedOffset>> {
                chrono::DateTime::parse_from_rfc3339(
                    v[key]
                        .as_str()
                        .ok_or(FixtureError("FT_CONTEXT_WINDOW_INVALID"))?,
                )
                .map_err(err)
            };
        let old_start = parse(&before, "authoritative_utc")?;
        let old_end = parse(&before, "authoritative_until_utc")?;
        let new_start = parse(&after, "authoritative_utc")?;
        let new_end = parse(&after, "authoritative_until_utc")?;
        let now = chrono::DateTime::<chrono::Utc>::from_timestamp(
            i64::try_from(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_err(err)?
                    .as_secs(),
            )
            .map_err(err)?,
            0,
        )
        .ok_or(FixtureError("FT_CONTEXT_CLOCK_INVALID"))?;
        if now.signed_duration_since(old_start).num_seconds() <= 300
            || now <= old_end
            || new_start <= old_start
            || new_end <= old_end
            || now >= new_end
            || new_end.signed_duration_since(new_start).num_seconds() > 300
        {
            return Err(FixtureError("FT_CONTEXT_CONTINUITY_NOT_OBSERVED"));
        }
        self.ft_assert_context_backing(&backing, target)?;
        self.ft_wait_ready().await
    }

    fn ft_refresh_metrics(child: &mut Child, success: bool) -> Result<()> {
        use std::io::Read;
        let mut raw = Vec::new();
        child
            .stdout
            .take()
            .ok_or(FixtureError("FT_REFRESH_METRICS_MISSING"))?
            .take(8193)
            .read_to_end(&mut raw)
            .map_err(err)?;
        if raw.len() > 8192 {
            return Err(FixtureError("FT_REFRESH_METRICS_INVALID"));
        }
        let metrics: FtRefreshMetrics =
            serde_json::from_slice(&raw).map_err(|_| FixtureError("FT_REFRESH_METRICS_INVALID"))?;
        // Deserialize a closed numeric schema; never forward arbitrary stdout.
        eprintln!(
            "FT_REFRESH_METRICS={}",
            serde_json::to_value(&metrics).map_err(err)?
        );
        if success
            && (metrics.before_status != 200
                || ![200, 503].contains(&metrics.during_status)
                || metrics.after_status != 200
                || metrics.ready_status != 200
                || metrics.overlap_ns == 0
                || metrics.probe_count > 8
                || metrics.ready_probe_count > 6
                || metrics.recovery_ms > 30000
                || metrics.read_method_post != 1
                || metrics.replace_failed != 0
                || metrics.request_start_ns >= metrics.request_end_ns
                || metrics.replace_start_ns >= metrics.replace_end_ns
                || metrics.overlap_ns
                    != metrics
                        .request_end_ns
                        .min(metrics.replace_end_ns)
                        .saturating_sub(metrics.request_start_ns.max(metrics.replace_start_ns)))
        {
            return Err(FixtureError("FT_REFRESH_OBSERVATION_FAILED"));
        }
        Ok(())
    }

    fn ft_assert_context_backing(&self, backing: &Path, target: &Path) -> Result<()> {
        let directory = fs::symlink_metadata(backing).map_err(err)?;
        if !backing.is_absolute()
            || fs::canonicalize(backing).map_err(err)? != backing
            || !directory.is_dir()
            || directory.uid() != 0
            || directory.mode() & 0o7777 != 0o700
        {
            return Err(FixtureError("FT_CONTEXT_BACKING_PATH_INVALID"));
        }
        let entries = fs::read_dir(backing)
            .map_err(err)?
            .map(|entry| entry.map(|entry| entry.file_name()))
            .collect::<std::io::Result<std::collections::BTreeSet<_>>>()
            .map_err(err)?;
        let expected = [
            std::ffi::OsString::from("context.json"),
            std::ffi::OsString::from(".replace-context.lock"),
        ]
        .into_iter()
        .collect::<std::collections::BTreeSet<_>>();
        if entries != expected {
            return Err(FixtureError("FT_CONTEXT_BACKING_FILES_INVALID"));
        }
        for name in ["context.json", ".replace-context.lock"] {
            let path = backing.join(name);
            let meta = fs::symlink_metadata(&path).map_err(err)?;
            let size_valid = if name == "context.json" {
                (1..=1_048_576).contains(&meta.len())
            } else {
                meta.len() == 0
            };
            if !meta.is_file()
                || meta.uid() != 0
                || meta.mode() & 0o7777 != 0o600
                || meta.nlink() != 1
                || !size_valid
                || fs::canonicalize(&path).map_err(err)? != path
            {
                return Err(FixtureError("FT_CONTEXT_BACKING_FILE_INVALID"));
            }
        }
        let mounted = fs::symlink_metadata(target).map_err(err)?;
        let source = fs::symlink_metadata(backing.join("context.json")).map_err(err)?;
        if !mounted.is_file() || (mounted.dev(), mounted.ino()) != (source.dev(), source.ino()) {
            return Err(FixtureError("FT_CONTEXT_BACKING_MOUNT_MISMATCH"));
        }
        Ok(())
    }

    pub async fn ft_wait_ready(&self) -> Result<()> {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        // A single success can race the unmount/bind/remount transition or a
        // cached probe. Require repeated success across a full second.
        let mut ready_since = None;
        loop {
            if self
                .fixture
                .request(&serde_json::json!({"url":format!("{}/health/ready",self.core_http_url)}))
                .ok()
                .is_some_and(|r| r["status"] == 200)
            {
                let since = ready_since.get_or_insert_with(std::time::Instant::now);
                if since.elapsed() >= std::time::Duration::from_secs(1) {
                    return Ok(());
                }
            } else {
                ready_since = None;
            }
            if std::time::Instant::now() >= deadline {
                return Err(FixtureError("FT_CONTINUOUS_CORE_NOT_READY"));
            }
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        }
    }

    /// Observe the original installed Base/ACTIVE receipt, never activate again.
    pub async fn ft_assert_same_base(&self) -> Result<()> {
        let mut db = self.fixture.connect().await?;
        let result = sqlx::query_scalar::<_, String>(
            "SELECT p.receipt_id FROM public.installation_permit_consumption p JOIN public.config_revision c ON c.installation_receipt_id=p.receipt_id AND c.deployment_id=p.deployment_id AND c.version=1 AND c.status='ACTIVE' JOIN public.active_config a ON a.deployment_id=c.deployment_id AND a.version=c.version"
        ).fetch_all(&mut db).await;
        db.close().await.map_err(err)?;
        if result.map_err(err)?
            != vec![
                self.ft_activation_receipt
                    .clone()
                    .ok_or(FixtureError("FT_ACTIVE_RECEIPT_MISSING"))?,
            ]
        {
            return Err(FixtureError("FT_RESTART_BASE_OR_RECEIPT_CHANGED"));
        }
        Ok(())
    }

    /// Change only signature bytes on the genuine authorization, restart the
    /// retained Core and require fail-closed, then restore and prove readiness.
    pub async fn ft_reject_tampered_authorization(&mut self) -> Result<()> {
        let path = self.fixture.work.join("release-authorization.json");
        let original = fs::read(&path).map_err(err)?;
        let mut value: serde_json::Value = serde_json::from_slice(&original).map_err(err)?;
        let signature = value["signature"]
            .as_str()
            .ok_or(FixtureError("FT_SIGNATURE_INPUT_MISSING"))?;
        let mut altered = signature.to_owned();
        altered.replace_range(..1, if signature.starts_with('A') { "B" } else { "A" });
        value["signature"] = altered.into();
        self.fixture.stop_core()?;
        fs::write(&path, serde_json::to_vec(&value).map_err(err)?).map_err(err)?;
        let attempted =
            self.fixture
                .start_core_with_mock(&self.core_args, &self.mock_ready, &self.ca_path);
        let mut rejected = false;
        if attempted.is_ok() {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
            loop {
                if self
                    .fixture
                    .request(
                        &serde_json::json!({"url":format!("{}/health/ready",self.core_http_url)}),
                    )
                    .ok()
                    .is_some_and(|r| r["status"] == 200)
                {
                    break;
                }
                if self
                    .fixture
                    .core
                    .as_mut()
                    .and_then(|p| p.try_wait().ok().flatten())
                    .is_some()
                {
                    rejected = true;
                    break;
                }
                if std::time::Instant::now() >= deadline {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            }
            if rejected {
                for _ in 0..20 {
                    if self
                        .fixture
                        .core_capture_done
                        .load(std::sync::atomic::Ordering::Acquire)
                        == 2
                    {
                        break;
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
                }
                // Require the actual signature failure, not an unrelated exit.
                rejected = [&self.fixture.core_stderr, &self.fixture.core_stdout]
                    .iter()
                    .any(|capture| {
                        capture.lock().ok().is_some_and(|bytes| {
                            startup_output_codes(&bytes)
                                .codes
                                .iter()
                                .any(|code| code == "ARTIFACT_SIGNATURE_INVALID")
                        })
                    });
            }
            // Reap an exited negative child; stop_core expects a live child.
            if let Some(mut child) = self.fixture.core.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
        fs::write(&path, original).map_err(err)?;
        self.fixture
            .start_core_with_mock(&self.core_args, &self.mock_ready, &self.ca_path)?;
        self.ft_wait_ready().await?;
        if !rejected {
            return Err(FixtureError("FT_TAMPERED_AUTHORIZATION_NOT_REJECTED"));
        }
        self.ft_assert_same_base().await
    }
}

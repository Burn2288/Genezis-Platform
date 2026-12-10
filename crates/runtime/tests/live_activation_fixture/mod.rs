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
    core: Option<Child>,
    browser_started: bool,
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
            browser_started: false,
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
        if self.core.is_some() {
            return Err(FixtureError("LIVE_ACT_CORE_ALREADY_RUNNING"));
        }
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
        let child = Command::new(self.inputs.get("CORE_BIN")?)
            .args(args)
            .env("GENEZIS_ISOLATED_BOOTSTRAP_JWKS_URL", &ready.jwks_url)
            .env("GENEZIS_ISOLATED_BOOTSTRAP_CA_CERT", ca)
            .env("GENEZIS_ISOLATED_TELEGRAM_API_URL", &ready.bot_api_url)
            .env("LIVE_ACT_DB_DSN", self.database_dsn()?)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(err)?;
        self.core = Some(child);
        Ok(())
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

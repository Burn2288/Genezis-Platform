//! DEV-27 Stream 9 functional integration harness:
//! Real `--release genezis-core` + signed `apps/mini-app/dist` web bundle + isolated TLS
//! `verify-full` PostgreSQL (`dev27_core`) + real headless Chromium CDP
//! (`apps/mini-app/e2e/dev27_browser.mjs`) across a real `genezis-core` `SIGTERM` restart.
#![allow(dead_code, clippy::too_many_arguments)]
#![cfg(all(feature = "dev07-isolated-harness", target_os = "linux"))]

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, SecondsFormat, TimeDelta, Utc};
use genezis_runtime::core_ops::{
    artifacts::create_signed_test_release_with_web_dist,
    authority_port::seed_synthetic_deployment_op_trust,
    install::sign_installation_permit,
    readiness::{EXIT_CONFIG, EXIT_OK},
};
use serde_json::{Value, json};
use sqlx::{
    ConnectOptions, PgPool,
    postgres::{PgConnectOptions, PgPoolOptions, PgSslMode},
};
use std::{
    collections::BTreeSet,
    env,
    fs::{self, OpenOptions},
    io::{Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    os::{
        raw::c_int,
        unix::fs::{OpenOptionsExt, PermissionsExt},
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const DEPLOYMENT_ID: &str = "dep-dev27-onboarding";
const CHANNEL_ID: &str = "functional-test";
const REL_V1: &str = "rel-dev27-v1";
const RELEASE_SIGNING_SEED: [u8; 32] = [0x7Cu8; 32];
const PERMIT_SIGNING_SEED: [u8; 32] = [0x5Eu8; 32];
const DB_ENV_NAME: &str = "DEV27_DB_DSN";

const REQUIRED_SCREENSHOTS: [&str; 18] = [
    "01_community_home_mobile.png",
    "02_community_rules_mobile.png",
    "03_form_editor_ru.png",
    "04_form_editor_en.png",
    "05_form_draft_saved.png",
    "06_form_preview.png",
    "07_form_publish_confirmation.png",
    "08_form_versions.png",
    "09_onboarding_start.png",
    "10_onboarding_source_choice.png",
    "11_onboarding_other_input.png",
    "12_onboarding_rules_acceptance.png",
    "13_onboarding_draft_resumed.png",
    "14_onboarding_submitted.png",
    "15_mobile_320px.png",
    "16_desktop_responsive.png",
    "17_onboarding_validation_error.png",
    "18_onboarding_english.png",
];

unsafe extern "C" {
    fn kill(pid: c_int, sig: c_int) -> c_int;
}

const SIGTERM: c_int = 15;

struct ChildGuard {
    child: Option<Child>,
}

impl ChildGuard {
    fn new(child: Child) -> Self {
        Self { child: Some(child) }
    }
    fn id(&self) -> u32 {
        self.child.as_ref().expect("child present").id()
    }
    fn try_wait(&mut self) -> std::io::Result<Option<std::process::ExitStatus>> {
        self.child.as_mut().expect("child present").try_wait()
    }
    fn take(&mut self) -> Child {
        self.child.take().expect("child already taken")
    }
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

fn require_env(name: &str) -> String {
    env::var(name).unwrap_or_else(|_| panic!("missing required environment variable {name}"))
}

fn now_unix_secs() -> i64 {
    i64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock after epoch")
            .as_secs(),
    )
    .expect("unix secs fit i64")
}

fn now_utc_str() -> String {
    DateTime::<Utc>::from(SystemTime::now()).to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn random_urlsafe_b64(byte_len: usize) -> String {
    let mut bytes = vec![0u8; byte_len];
    getrandom::getrandom(&mut bytes).expect("getrandom entropy");
    URL_SAFE_NO_PAD.encode(&bytes)
}

fn allocate_loopback_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral loopback port");
    listener.local_addr().expect("ephemeral local_addr").port()
}

fn create_private_dir(path: &Path) {
    fs::create_dir_all(path).expect("create private dir");
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).expect("chmod 0700 dir");
}

fn write_private_file(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        create_private_dir(parent);
    }
    let _ = fs::remove_file(path);
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(path)
        .expect("create private 0600 file");
    file.write_all(bytes).expect("write private file");
    file.flush().expect("flush private file");
}

fn write_json_private<T: serde::Serialize>(path: &Path, value: &T) {
    let bytes = serde_json::to_vec_pretty(value).expect("serialize json");
    write_private_file(path, &bytes);
}

fn copy_dir_recursive(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).expect("create copy dst");
    for entry in fs::read_dir(src).expect("read copy src") {
        let entry = entry.expect("dir entry");
        let target = dst.join(entry.file_name());
        if entry.file_type().expect("file_type").is_dir() {
            copy_dir_recursive(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).expect("copy file");
        }
    }
}

fn redact_diagnostic(raw: &str, pg_password: &str) -> String {
    let mut out = raw.trim().to_owned();
    if !pg_password.is_empty() {
        out = out.replace(pg_password, "[REDACTED_PW]");
    }
    out = out
        .replace("postgresql://", "[REDACTED_DSN]://")
        .replace("postgres://", "[REDACTED_DSN]://");
    out
}

fn run_cli(bin: &Path, args: &[&str], envs: &[(&str, &str)]) -> (i32, String, String) {
    let mut cmd = Command::new(bin);
    cmd.args(args);
    for (k, v) in envs {
        cmd.env(k, v);
    }
    let out = cmd.output().expect("spawn genezis-core cli");
    let code = out.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    (code, stdout, stderr)
}

fn parse_json_stdout(stdout: &str, label: &str) -> Value {
    serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("{label}: invalid JSON stdout ({e})"))
}

fn raw_http_get(addr: SocketAddr, path: &str) -> (u16, Vec<u8>) {
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(5))
        .expect("connect loopback health endpoint");
    stream
        .set_read_timeout(Some(Duration::from_secs(15)))
        .expect("set read timeout");
    stream
        .set_write_timeout(Some(Duration::from_secs(5)))
        .expect("set write timeout");
    let req = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).expect("write http get");
    stream.flush().expect("flush http get");
    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).expect("read http response");
    let header_end = buf
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("http header separator");
    let head = String::from_utf8_lossy(&buf[..header_end]);
    let status_line = head.split("\r\n").next().expect("http status line");
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .expect("http status code token")
        .parse()
        .expect("http status numeric");
    (status, buf[header_end + 4..].to_vec())
}

fn make_static_config(
    listen_addr: SocketAddr,
    secrets_dir: &Path,
    assets_dir: &Path,
    migration_dir: &Path,
) -> Value {
    let origin = format!("http://{listen_addr}");
    let mut allowed_origins = vec![origin];
    if allowed_origins[0] != "http://127.0.0.1:8080" {
        allowed_origins.push("http://127.0.0.1:8080".to_owned());
    }
    json!({
        "deployment_id": DEPLOYMENT_ID,
        "region_id": "region-dev27-synth",
        "config_version": 1,
        "environment": "synthetic",
        "process_mode": "all",
        "database_ref": "file:///database?version=1",
        "secrets_root": secrets_dir.to_str().expect("secrets_dir utf8"),
        "public_origin": "http://127.0.0.1:8080",
        "assets_dir": assets_dir.to_str().expect("assets_dir utf8"),
        "migration_dir": migration_dir.to_str().expect("migration_dir utf8"),
        "external_effects_enabled": false,
        "max_attempts": 3,
        "allowed_browser_origins": allowed_origins,
        "webauthn_rp_id": "127.0.0.1",
        "trusted_issuer_registry_ref": "file:///synthetic_ref?version=1",
        "trusted_reviewer_registry_ref": "file:///synthetic_ref?version=1",
        "custody_connection_descriptor_ref": "file:///synthetic_ref?version=1",
        "op_public_origin": "https://op.example.invalid",
        "op_bind": "127.0.0.1:8443",
        "op_tls_certificate_ref": "file:///synthetic_ref?version=1",
        "op_tls_key_ref": "file:///synthetic_ref?version=1",
        "op_trust_bundle_ref": "file:///synthetic_ref?version=1",
        "op_trust_anchors_ref": "file:///synthetic_ref?version=1",
        "op_provider_client_ref": "file:///synthetic_ref?version=1",
        "op_broker_signing_key_ref": "file:///synthetic_ref?version=1",
        "op_session_hash_key_ref": "file:///synthetic_ref?version=1",
        "op_session_hash_key_version": 1,
        "recovery_profile_ref": "file:///synthetic_ref?version=1",
        "recovery_policy_ref": "file:///synthetic_ref?version=1",
        "entitlement_policy_ref": "file:///synthetic_ref?version=1",
        "entitlement_policy_sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "trusted_reviewer_registry_sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "session_credential_hash_key_ref": "file:///synthetic_ref?version=1",
        "session_credential_hash_key_version": 1,
        "bootstrap_telegram_policy_ref": "file:///synthetic_ref?version=1",
        "bootstrap_telegram_policy_sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
    })
}

fn spawn_serve(
    core_bin: &Path,
    config_path: &Path,
    release_dir: &Path,
    auth_path: &Path,
    trust_path: &Path,
    listen_addr: SocketAddr,
    ca_cert: &Path,
    db_dsn: &str,
    adapter_file: &Path,
    op_authority_store: &Path,
    bootstrap_secrets_dir: &Path,
) -> ChildGuard {
    let listen_str = listen_addr.to_string();
    let config_str = config_path.to_str().expect("config utf8").to_owned();
    let release_str = release_dir.to_str().expect("release utf8").to_owned();
    let auth_str = auth_path.to_str().expect("auth utf8").to_owned();
    let trust_str = trust_path.to_str().expect("trust utf8").to_owned();
    let ca_str = ca_cert.to_str().expect("ca utf8").to_owned();
    let adapter_str = adapter_file.to_str().expect("adapter utf8").to_owned();
    let op_store_str = op_authority_store.to_str().expect("op store utf8").to_owned();
    let secrets_str = bootstrap_secrets_dir.to_str().expect("secrets utf8").to_owned();

    let mut cmd = Command::new(core_bin);
    cmd.args([
        "serve",
        "--mode",
        "all",
        "--config",
        &config_str,
        "--release",
        &release_str,
        "--release-authorization",
        &auth_str,
        "--release-trust",
        &trust_str,
        "--listen",
        &listen_str,
        "--db-ref-env",
        DB_ENV_NAME,
        "--sslrootcert",
        &ca_str,
        "--functional-session-adapter",
        &adapter_str,
        "--op-authority-store",
        &op_store_str,
        "--deployment-id",
        DEPLOYMENT_ID,
        "--bootstrap-secrets-dir",
        &secrets_str,
    ]);
    cmd.env(DB_ENV_NAME, db_dsn)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    ChildGuard::new(cmd.spawn().expect("spawn genezis-core serve"))
}

fn wait_for_ready(child: &mut ChildGuard, addr: SocketAddr, label: &str, pg_password: &str) {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if let Some(status) = child.try_wait().expect("try_wait serve") {
            let output = child.take().wait_with_output().expect("collect exited serve");
            let stderr = redact_diagnostic(&String::from_utf8_lossy(&output.stderr), pg_password);
            panic!(
                "{label}: genezis-core serve exited early with {:?}; stderr={stderr}",
                status.code()
            );
        }
        if TcpStream::connect_timeout(&addr, Duration::from_millis(120)).is_ok() {
            let (live_st, _) = raw_http_get(addr, "/health/live");
            if live_st == 200 {
                let (ready_st, _) = raw_http_get(addr, "/health/ready");
                if ready_st == 200 {
                    return;
                }
            }
        }
        assert!(
            Instant::now() < deadline,
            "{label}: timed out waiting for /health/live and /health/ready on {addr}"
        );
        thread::sleep(Duration::from_millis(50));
    }
}

fn stop_serve_with_sigterm(mut child: ChildGuard, label: &str, pg_password: &str) -> Value {
    let pid = child.id() as c_int;
    let rc = unsafe { kill(pid, SIGTERM) };
    assert_eq!(rc, 0, "{label}: failed to deliver SIGTERM");
    let raw_child = child.take();
    let out = raw_child.wait_with_output().expect("wait serve output");
    let code = out.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = redact_diagnostic(&String::from_utf8_lossy(&out.stderr), pg_password);
    assert_eq!(
        code, 0,
        "{label}: expected clean exit 0 after SIGTERM, got {code}; stderr={stderr}"
    );
    parse_json_stdout(&stdout, label)
}

async fn connect_verify_pool(
    host: &str,
    port: u16,
    database: &str,
    username: &str,
    password: &str,
    ca_cert: &Path,
) -> PgPool {
    let mut opts = PgConnectOptions::new()
        .host(host)
        .port(port)
        .database(database)
        .username(username)
        .ssl_mode(PgSslMode::VerifyFull)
        .ssl_root_cert(ca_cert)
        .disable_statement_logging();
    if !password.is_empty() {
        opts = opts.password(password);
    }
    PgPoolOptions::new()
        .max_connections(4)
        .connect_with(opts)
        .await
        .expect("connect verification TLS postgres pool")
}

fn is_safe_browser_marker_line(line: &str) -> bool {
    line.starts_with("DEV27_BROWSER_VERSIONS ")
        || line.starts_with("DEV27_SCREENSHOT ")
        || line.starts_with("DEV27_CRITERION_")
        || line == "TELEGRAM_LIVE_GUI_NOT_RUN=true"
}

fn run_browser_phase(
    phase: u8,
    node_bin: &Path,
    script_path: &Path,
    chrome_bin: Option<&str>,
    base_url: &str,
    adapter_file: &Path,
    screenshot_dir: &Path,
    state_file: &Path,
    pg_password: &str,
    observed_criteria: &mut BTreeSet<String>,
    observed_screenshots: &mut BTreeSet<String>,
) {
    let phase_str = phase.to_string();
    let script_str = script_path.to_str().expect("script utf8").to_owned();
    let adapter_str = adapter_file.to_str().expect("adapter utf8").to_owned();
    let shot_str = screenshot_dir.to_str().expect("screenshot dir utf8").to_owned();
    let state_str = state_file.to_str().expect("state file utf8").to_owned();

    let mut cmd = Command::new(node_bin);
    cmd.args([
        &script_str,
        "--phase",
        &phase_str,
        "--base-url",
        base_url,
        "--adapter-secret-file",
        &adapter_str,
        "--screenshot-dir",
        &shot_str,
        "--state-file",
        &state_str,
    ]);
    if let Some(cb) = chrome_bin {
        if !cb.trim().is_empty() {
            cmd.args(["--chrome-bin", cb.trim()]);
        }
    }

    let out = cmd.output().expect("spawn node dev27_browser.mjs");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = redact_diagnostic(&String::from_utf8_lossy(&out.stderr), pg_password);

    for line in stdout.lines() {
        let trimmed = line.trim();
        if is_safe_browser_marker_line(trimmed) {
            println!("{trimmed}");
            if let Some(rest) = trimmed.strip_prefix("DEV27_CRITERION_") {
                if rest.ends_with("=PASS") {
                    observed_criteria.insert(trimmed.to_owned());
                }
            } else if let Some(rest) = trimmed.strip_prefix("DEV27_SCREENSHOT ") {
                if let Some(name) = rest.split_whitespace().next() {
                    observed_screenshots.insert(name.to_owned());
                }
            }
        }
    }

    assert!(
        out.status.success(),
        "dev27_browser.mjs phase {phase} failed (exit={:?}): {stderr}",
        out.status.code()
    );
}

async fn run_dev27_functional_async() {
    let core_bin = PathBuf::from(require_env("DEV27_CORE_BIN"));
    let node_bin = PathBuf::from(require_env("DEV27_NODE_BIN"));
    let chrome_bin = env::var("DEV27_CHROME_BIN").ok();
    let repo_root = PathBuf::from(require_env("DEV27_REPO_ROOT"));
    let pg_host = require_env("DEV27_PG_HOST");
    let pg_port: u16 = require_env("DEV27_PG_PORT")
        .parse()
        .expect("DEV27_PG_PORT u16");
    let pg_db = require_env("DEV27_PG_DB");
    let pg_user = require_env("DEV27_PG_USER");
    let pg_password = require_env("DEV27_PG_PASSWORD");
    let ca_cert = PathBuf::from(require_env("DEV27_PG_CA_PATH"));
    let schema_10_path = PathBuf::from(require_env("DEV27_SCHEMA_10"));
    let schema_11_path = PathBuf::from(require_env("DEV27_SCHEMA_11"));
    let work_dir = PathBuf::from(require_env("DEV27_WORK_DIR"));
    let screenshot_dir = PathBuf::from(require_env("DEV27_SCREENSHOT_DIR"));

    create_private_dir(&work_dir);
    fs::create_dir_all(&screenshot_dir).expect("create screenshot_dir");

    let db_dsn = format!("postgresql://{pg_user}:{pg_password}@{pg_host}:{pg_port}/{pg_db}");
    let pool = connect_verify_pool(&pg_host, pg_port, &pg_db, &pg_user, &pg_password, &ca_cert).await;

    // 1. Verify blank database before config install.
    let initial_tables: i64 = sqlx::query_scalar(
        "SELECT count(*)::BIGINT FROM information_schema.tables WHERE table_schema = 'public'",
    )
    .fetch_one(&pool)
    .await
    .expect("query initial public tables");
    assert_eq!(initial_tables, 0, "dev27_core must start with 0 public tables");

    // 2. Package signed release bundle with compiled Mini App dist & verify fail-closed tamper check.
    let mini_app_dir = repo_root.join("apps").join("mini-app");
    let web_dist_dir = mini_app_dir.join("dist");
    let vendor_lock_path = mini_app_dir.join("vendor-lock.json");
    let frontend_lock_path = mini_app_dir.join("package-lock.json");
    let browser_script = mini_app_dir.join("e2e").join("dev27_browser.mjs");
    assert!(
        web_dist_dir.join("index.html").is_file(),
        "missing compiled apps/mini-app/dist/index.html"
    );
    assert!(vendor_lock_path.is_file(), "missing apps/mini-app/vendor-lock.json");
    assert!(frontend_lock_path.is_file(), "missing apps/mini-app/package-lock.json");
    assert!(browser_script.is_file(), "missing apps/mini-app/e2e/dev27_browser.mjs");

    let releases_root = work_dir.join("releases");
    fs::create_dir_all(&releases_root).expect("create releases root");
    let now_utc = now_utc_str();
    let release_bundle = create_signed_test_release_with_web_dist(
        &releases_root.join(REL_V1),
        &core_bin,
        &web_dist_dir,
        &vendor_lock_path,
        &frontend_lock_path,
        REL_V1,
        DEPLOYMENT_ID,
        CHANNEL_ID,
        1,
        &[],
        1,
        2,
        RELEASE_SIGNING_SEED,
        &now_utc,
    )
    .expect("create signed DEV-27 release bundle with web dist");

    let release_dir_str = release_bundle.release_dir.to_str().expect("release_dir utf8").to_owned();
    let auth_path_str = release_bundle.authorization_path.to_str().expect("auth utf8").to_owned();
    let trust_path_str = release_bundle.release_trust_path.to_str().expect("trust utf8").to_owned();
    let ca_cert_str = ca_cert.to_str().expect("ca_cert utf8").to_owned();

    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &[
            "artifact",
            "verify",
            "--manifest",
            "release.json",
            "--authorization",
            &auth_path_str,
            "--release-trust",
            &trust_path_str,
            "--release-root",
            &release_dir_str,
        ],
        &[],
    );
    assert_eq!(
        code,
        EXIT_OK,
        "artifact verify failed: {}",
        redact_diagnostic(&stderr, &pg_password)
    );
    assert_eq!(parse_json_stdout(&stdout, "artifact verify")["release_id"], REL_V1);

    // Tamper web/index.html in temporary copy -> must fail closed with exit 78 (EXIT_CONFIG).
    let tampered_dir = work_dir.join("tampered-rel");
    copy_dir_recursive(&release_bundle.release_dir, &tampered_dir);
    let tamper_target = tampered_dir.join("web").join("index.html");
    let mut tampered_bytes = fs::read(&tamper_target).expect("read web/index.html");
    tampered_bytes.push(b'!');
    fs::write(&tamper_target, &tampered_bytes).expect("write tampered web/index.html");
    let tamper_auth_str = tampered_dir
        .join("release-authorization.json")
        .to_str()
        .expect("tamper auth utf8")
        .to_owned();
    let tamper_trust_str = tampered_dir
        .join("release-trust.json")
        .to_str()
        .expect("tamper trust utf8")
        .to_owned();
    let tamper_dir_str = tampered_dir.to_str().expect("tamper dir utf8").to_owned();
    let (tamper_code, _, _) = run_cli(
        &core_bin,
        &[
            "artifact",
            "verify",
            "--manifest",
            "release.json",
            "--authorization",
            &tamper_auth_str,
            "--release-trust",
            &tamper_trust_str,
            "--release-root",
            &tamper_dir_str,
        ],
        &[],
    );
    assert_eq!(tamper_code, EXIT_CONFIG, "tampered web bundle must exit 78");
    let _ = fs::remove_dir_all(&tampered_dir);

    // 3. Provision 0700/0600 bootstrap secrets dir, adapter token, OP authority store, and static config.
    let listen_port = allocate_loopback_port();
    let listen_addr: SocketAddr = format!("127.0.0.1:{listen_port}").parse().expect("loopback addr");
    let base_url = format!("http://{listen_addr}");

    let secrets_dir = work_dir.join("secrets");
    create_private_dir(&secrets_dir);
    write_private_file(&secrets_dir.join("database").join("1"), db_dsn.as_bytes());
    let mac_secret = random_urlsafe_b64(32);
    write_private_file(
        &secrets_dir.join("dev10_session_mac").join("1"),
        mac_secret.as_bytes(),
    );

    let adapter_token = format!("dev27-adapter-{}", random_urlsafe_b64(24));
    let adapter_file = work_dir.join("adapter.json");
    write_json_private(&adapter_file, &json!({ "token": adapter_token }));

    let op_store_path = work_dir.join("op-authority-store.json");
    let _seeded_op =
        seed_synthetic_deployment_op_trust(&op_store_path, DEPLOYMENT_ID, now_unix_secs())
            .expect("seed OP authority store");

    let assets_dir = work_dir.join("assets");
    let migration_dir = work_dir.join("migrations");
    fs::create_dir_all(&assets_dir).expect("create assets_dir");
    fs::create_dir_all(&migration_dir).expect("create migration_dir");

    let config_path = work_dir.join("static-all-v1.json");
    write_json_private(
        &config_path,
        &make_static_config(listen_addr, &secrets_dir, &assets_dir, &migration_dir),
    );
    let config_path_str = config_path.to_str().expect("config_path utf8").to_owned();

    // 4. Phase 0 `genezis-core config install` onto blank `dev27_core`.
    let permit_path = work_dir.join("install-permit.json");
    let now_dt = DateTime::<Utc>::from(SystemTime::now());
    let permit_issued =
        (now_dt - TimeDelta::seconds(30)).to_rfc3339_opts(SecondsFormat::Secs, true);
    let permit_exp =
        (now_dt + TimeDelta::minutes(30)).to_rfc3339_opts(SecondsFormat::Secs, true);
    let permit = sign_installation_permit(
        "permit-dev27-001",
        DEPLOYMENT_ID,
        &pg_db,
        1,
        REL_V1,
        1,
        &permit_issued,
        &permit_exp,
        PERMIT_SIGNING_SEED,
    )
    .expect("sign installation permit");
    write_json_private(&permit_path, &permit);
    let permit_path_str = permit_path.to_str().expect("permit_path utf8").to_owned();

    let (inst_code, inst_stdout, inst_stderr) = run_cli(
        &core_bin,
        &[
            "config",
            "install",
            "--config",
            &config_path_str,
            "--release",
            &release_dir_str,
            "--authorization",
            &auth_path_str,
            "--release-trust",
            &trust_path_str,
            "--permit",
            &permit_path_str,
            "--db-ref-env",
            DB_ENV_NAME,
            "--sslrootcert",
            &ca_cert_str,
        ],
        &[(DB_ENV_NAME, &db_dsn)],
    );
    assert_eq!(
        inst_code,
        EXIT_OK,
        "config install failed: {}",
        redact_diagnostic(&inst_stderr, &pg_password)
    );
    let inst_v = parse_json_stdout(&inst_stdout, "config install");
    assert_eq!(inst_v["state"], "INSTALLED");

    let post_install_tables: i64 = sqlx::query_scalar(
        "SELECT count(*)::BIGINT FROM information_schema.tables WHERE table_schema = 'public'",
    )
    .fetch_one(&pool)
    .await
    .expect("query post-install tables");
    assert_eq!(post_install_tables, 9, "expected 9 operational tables after install");

    // 5. Apply DEV-10 & DEV-11 isolated schemas to `dev27_core`.
    let sql_10 = fs::read_to_string(&schema_10_path).expect("read DEV-10 schema SQL");
    sqlx::raw_sql(&sql_10)
        .execute(&pool)
        .await
        .expect("apply DEV-10 schema");
    let sql_11 = fs::read_to_string(&schema_11_path).expect("read DEV-11 schema SQL");
    sqlx::raw_sql(&sql_11)
        .execute(&pool)
        .await
        .expect("apply DEV-11 schema");

    // 6. Start Core Instance #1, run Chromium Phase 1 (C01..C07, C08 part 1 + PNGs 01..14, 17), stop cleanly via SIGTERM.
    let state_file = work_dir.join("browser-phase-state.json");
    let mut observed_criteria = BTreeSet::new();
    let mut observed_screenshots = BTreeSet::new();

    let mut core_1 = spawn_serve(
        &core_bin,
        &config_path,
        &release_bundle.release_dir,
        &release_bundle.authorization_path,
        &release_bundle.release_trust_path,
        listen_addr,
        &ca_cert,
        &db_dsn,
        &adapter_file,
        &op_store_path,
        &secrets_dir,
    );
    wait_for_ready(&mut core_1, listen_addr, "core-instance-1", &pg_password);

    run_browser_phase(
        1,
        &node_bin,
        &browser_script,
        chrome_bin.as_deref(),
        &base_url,
        &adapter_file,
        &screenshot_dir,
        &state_file,
        &pg_password,
        &mut observed_criteria,
        &mut observed_screenshots,
    );

    let _shutdown_1 = stop_serve_with_sigterm(core_1, "core-instance-1", &pg_password);

    // 6b. B27-01 Live PG Verification: every consumed DEV-27 Step-Up proof in
    //     `management_ops.proofs` MUST be synchronized to `BOUND` with non-empty
    //     `bound_at` and `mutation_receipt_id` in `step_up.proofs` (zero lingering `ACTIVE`).
    let mfa_payload_text: String = sqlx::query_scalar(
        "SELECT payload::text FROM dev11_mfa.state WHERE id = 'isolated-functional'",
    )
    .fetch_one(&pool)
    .await
    .expect("query dev11_mfa.state payload for B27-01 check");
    let mfa_payload: Value =
        serde_json::from_str(&mfa_payload_text).expect("parse dev11_mfa.state payload JSON");
    let mgmt_proofs = mfa_payload["management_ops"]["proofs"]
        .as_object()
        .expect("dev11_mfa.state missing management_ops.proofs object");
    let step_up_proofs = mfa_payload["step_up"]["proofs"]
        .as_object()
        .expect("dev11_mfa.state missing step_up.proofs object");

    let mut saw_settings_update: usize = 0;
    let mut saw_form_publish: usize = 0;
    for (proof_id, mgmt_rec) in mgmt_proofs {
        let intent_cmd = mgmt_rec
            .get("intent_command_id")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if intent_cmd != "CR-01.settings.update.v1" && intent_cmd != "CR-04.form.publish.v1" {
            continue;
        }
        let mgmt_state = mgmt_rec.get("state").and_then(|v| v.as_str()).unwrap_or("");
        if mgmt_state != "CONSUMED" {
            continue;
        }
        if intent_cmd == "CR-01.settings.update.v1" {
            saw_settings_update += 1;
        } else if intent_cmd == "CR-04.form.publish.v1" {
            saw_form_publish += 1;
        }
        let su_rec = step_up_proofs.get(proof_id).unwrap_or_else(|| {
            panic!(
                "B27-01: consumed DEV-27 proof {proof_id} ({intent_cmd}) missing from step_up.proofs"
            )
        });
        let su_state = su_rec.get("state").and_then(|v| v.as_str()).unwrap_or("");
        assert_eq!(
            su_state, "BOUND",
            "B27-01: consumed DEV-27 proof {proof_id} ({intent_cmd}) has step_up.state={su_state}, expected BOUND"
        );
        let bound_at = su_rec.get("bound_at").and_then(|v| v.as_str()).unwrap_or("");
        assert!(
            !bound_at.is_empty(),
            "B27-01: consumed DEV-27 proof {proof_id} ({intent_cmd}) missing bound_at in step_up.proofs"
        );
        let receipt_id = su_rec
            .get("mutation_receipt_id")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        assert!(
            !receipt_id.is_empty(),
            "B27-01: consumed DEV-27 proof {proof_id} ({intent_cmd}) missing mutation_receipt_id in step_up.proofs"
        );
    }
    assert!(
        saw_settings_update >= 1,
        "B27-01: expected >= 1 consumed CR-01.settings.update.v1 proof, saw {saw_settings_update}"
    );
    assert!(
        saw_form_publish >= 1,
        "B27-01: expected >= 1 consumed CR-04.form.publish.v1 proof, saw {saw_form_publish}"
    );
    println!("DEV27_B27_01_STEP_UP_CONSISTENCY=PASS");

    // 7. Start Core Instance #2 on SAME port & SAME PG DB, run Chromium Phase 2 (C08 durability, C09, C10 + PNGs 15, 16, 18), stop cleanly via SIGTERM.
    let mut core_2 = spawn_serve(
        &core_bin,
        &config_path,
        &release_bundle.release_dir,
        &release_bundle.authorization_path,
        &release_bundle.release_trust_path,
        listen_addr,
        &ca_cert,
        &db_dsn,
        &adapter_file,
        &op_store_path,
        &secrets_dir,
    );
    wait_for_ready(&mut core_2, listen_addr, "core-instance-2", &pg_password);

    run_browser_phase(
        2,
        &node_bin,
        &browser_script,
        chrome_bin.as_deref(),
        &base_url,
        &adapter_file,
        &screenshot_dir,
        &state_file,
        &pg_password,
        &mut observed_criteria,
        &mut observed_screenshots,
    );

    let _shutdown_2 = stop_serve_with_sigterm(core_2, "core-instance-2", &pg_password);

    // 8. Final assertions: all 10 criteria & all 18 screenshots observed.
    for n in 1..=10 {
        let marker = format!("DEV27_CRITERION_{n:02}=PASS");
        assert!(
            observed_criteria.contains(&marker),
            "missing asserted criterion marker {marker}"
        );
    }
    for shot in REQUIRED_SCREENSHOTS {
        assert!(
            observed_screenshots.contains(shot),
            "missing verified screenshot marker for {shot}"
        );
    }

    pool.close().await;
}

#[test]
#[ignore]
fn dev27_onboarding_e2e_functional_test() {
    let handle = thread::Builder::new()
        .name("dev27-functional".to_owned())
        .stack_size(64 * 1024 * 1024)
        .spawn(|| {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("build tokio current_thread runtime");
            rt.block_on(run_dev27_functional_async());
        })
        .expect("spawn dev27-functional worker thread");
    handle
        .join()
        .expect("dev27_onboarding_e2e_functional_test panicked");
}

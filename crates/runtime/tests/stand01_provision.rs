//! STAND-01 Isolated Provisioning Harness (`stand01_provision.rs`):
//! Idempotently packages a signed `genezis-core` + `apps/mini-app/dist` release bundle,
//! verifies it via `genezis-core artifact verify`, provisions `0700`/`0600` bootstrap
//! secrets, adapter token, OP trust store, and static config, runs `config install`
//! and DEV-10/DEV-11 schema setup against TLS `verify-full` PostgreSQL (`stand01_core`),
//! and emits `0600` `$STAND01_WORK_DIR/runtime.env` for `START_TEST_STAND.sh` /
//! `RESTART_TEST_STAND.sh`.
//!
//! Plain `cargo test` without `STAND01_WORK_DIR` skips cleanly with exit 0.
#![allow(dead_code, clippy::too_many_arguments)]
#![cfg(all(feature = "dev07-isolated-harness", target_os = "linux"))]

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, SecondsFormat, TimeDelta, Utc};
use genezis_runtime::core_ops::{
    artifacts::create_signed_test_release_with_web_dist,
    authority_port::seed_synthetic_deployment_op_trust,
    install::sign_installation_permit,
    readiness::EXIT_OK,
};
use serde_json::{Value, json};
use sqlx::{
    ConnectOptions, PgPool,
    postgres::{PgConnectOptions, PgPoolOptions, PgSslMode},
};
use std::{
    env,
    fs::{self, OpenOptions},
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

const DEPLOYMENT_ID: &str = "dep-stand01-functional";
const CHANNEL_ID: &str = "functional-test";
const REL_V1: &str = "rel-stand01-v1";
const RELEASE_SIGNING_SEED: [u8; 32] = [0xA1u8; 32];
const PERMIT_SIGNING_SEED: [u8; 32] = [0x6Bu8; 32];
const DB_ENV_NAME: &str = "STAND01_DB_DSN";

fn env_non_empty(key: &str) -> Option<String> {
    env::var(key)
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
}

fn require_env(primary: &str, fallback: Option<&str>) -> String {
    if let Some(v) = env_non_empty(primary) {
        return v;
    }
    if let Some(fb) = fallback {
        if let Some(v) = env_non_empty(fb) {
            return v;
        }
    }
    panic!("missing required environment variable {primary}");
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

fn shell_single_quote(raw: &str) -> String {
    format!("'{}'", raw.replace('\'', "'\"'\"'"))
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

fn make_static_config(
    listen_port: u16,
    secrets_dir: &Path,
    assets_dir: &Path,
    migration_dir: &Path,
) -> Value {
    let public_origin = format!("http://127.0.0.1:{listen_port}");
    let localhost_origin = format!("http://localhost:{listen_port}");
    let mut allowed_origins = vec![public_origin.clone(), localhost_origin];
    if listen_port != 8080 {
        allowed_origins.push("http://127.0.0.1:8080".to_owned());
    }
    json!({
        "deployment_id": DEPLOYMENT_ID,
        "region_id": "region-stand01-synth",
        "config_version": 1,
        "environment": "synthetic",
        "process_mode": "all",
        "database_ref": "file:///database?version=1",
        "secrets_root": secrets_dir.to_str().expect("secrets_dir utf8"),
        "public_origin": public_origin,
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
        .expect("connect stand01 TLS verify-full postgres pool")
}

async fn run_provision_async(work_dir: PathBuf) {
    let core_bin = PathBuf::from(require_env("STAND01_CORE_BIN", None));
    let repo_root = PathBuf::from(require_env("STAND01_REPO_ROOT", None));
    let listen_port: u16 = env_non_empty("STAND01_LISTEN_PORT")
        .unwrap_or_else(|| "8080".to_owned())
        .parse()
        .expect("STAND01_LISTEN_PORT must be valid u16");
    let pg_host = env_non_empty("STAND01_PG_HOST").unwrap_or_else(|| "127.0.0.1".to_owned());
    let pg_port: u16 = env_non_empty("STAND01_PG_PORT")
        .unwrap_or_else(|| "55432".to_owned())
        .parse()
        .expect("STAND01_PG_PORT must be valid u16");
    let pg_db = env_non_empty("STAND01_PG_DB").unwrap_or_else(|| "stand01_core".to_owned());
    let pg_user = env_non_empty("STAND01_PG_USER").unwrap_or_else(|| "postgres".to_owned());
    let pg_password = require_env("STAND01_PG_PASSWORD", None);
    let ca_cert = PathBuf::from(require_env("STAND01_CA_CERT", Some("STAND01_PG_CA_PATH")));
    let schema_10_path = env_non_empty("STAND01_SCHEMA_10")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            repo_root
                .join("docs")
                .join("development")
                .join("DEV-10")
                .join("migrations")
                .join("001_isolated_identity_session.sql")
        });
    let schema_11_path = env_non_empty("STAND01_SCHEMA_11")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            repo_root
                .join("docs")
                .join("development")
                .join("DEV-11")
                .join("migrations")
                .join("001_isolated_mfa.sql")
        });
    let db_dsn = env_non_empty(DB_ENV_NAME)
        .unwrap_or_else(|| format!("postgresql://{pg_user}:{pg_password}@{pg_host}:{pg_port}/{pg_db}"));

    assert!(core_bin.is_file(), "STAND01_CORE_BIN missing");
    assert!(ca_cert.is_file(), "STAND01_CA_CERT missing");
    assert!(schema_10_path.is_file(), "STAND01_SCHEMA_10 missing");
    assert!(schema_11_path.is_file(), "STAND01_SCHEMA_11 missing");

    create_private_dir(&work_dir);

    let mini_app_dir = repo_root.join("apps").join("mini-app");
    let web_dist_dir = mini_app_dir.join("dist");
    let vendor_lock_path = mini_app_dir.join("vendor-lock.json");
    let frontend_lock_path = mini_app_dir.join("package-lock.json");
    assert!(
        web_dist_dir.join("index.html").is_file(),
        "missing compiled apps/mini-app/dist/index.html"
    );
    assert!(vendor_lock_path.is_file(), "missing apps/mini-app/vendor-lock.json");
    assert!(frontend_lock_path.is_file(), "missing apps/mini-app/package-lock.json");

    // 1. Package signed release bundle with compiled Mini App dist.
    let releases_root = work_dir.join("releases");
    let rel_target = releases_root.join(REL_V1);
    if rel_target.exists() {
        let _ = fs::remove_dir_all(&rel_target);
    }
    fs::create_dir_all(&releases_root).expect("create releases root");
    let now_utc = now_utc_str();
    let release_bundle = create_signed_test_release_with_web_dist(
        &rel_target,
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
    .expect("create signed STAND-01 release bundle with web dist");

    let release_dir_str = release_bundle
        .release_dir
        .to_str()
        .expect("release_dir utf8")
        .to_owned();
    let auth_path_str = release_bundle
        .authorization_path
        .to_str()
        .expect("auth utf8")
        .to_owned();
    let trust_path_str = release_bundle
        .release_trust_path
        .to_str()
        .expect("trust utf8")
        .to_owned();
    let ca_cert_str = ca_cert.to_str().expect("ca_cert utf8").to_owned();

    // 2. Verify signed artifact bundle fail-closed via `genezis-core artifact verify`.
    let (verify_code, verify_stdout, verify_stderr) = run_cli(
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
        verify_code,
        EXIT_OK,
        "artifact verify failed: {}",
        redact_diagnostic(&verify_stderr, &pg_password)
    );
    assert_eq!(
        parse_json_stdout(&verify_stdout, "artifact verify")["release_id"],
        REL_V1
    );

    // 3. Provision 0700/0600 bootstrap secrets dir, adapter.json, OP store, and static config.
    let secrets_dir = work_dir.join("secrets");
    create_private_dir(&secrets_dir);
    write_private_file(&secrets_dir.join("database").join("1"), db_dsn.as_bytes());
    let session_mac_path = secrets_dir.join("dev10_session_mac").join("1");
    if !session_mac_path.is_file() {
        let mac_secret = random_urlsafe_b64(32);
        write_private_file(&session_mac_path, mac_secret.as_bytes());
    }

    let adapter_file = work_dir.join("adapter.json");
    if !adapter_file.is_file() {
        let adapter_token = format!("stand01-adapter-{}", random_urlsafe_b64(24));
        write_json_private(&adapter_file, &json!({ "token": adapter_token }));
    }

    let op_store_path = work_dir.join("op-authority-store.json");
    if !op_store_path.is_file() {
        let _seeded_op =
            seed_synthetic_deployment_op_trust(&op_store_path, DEPLOYMENT_ID, now_unix_secs())
                .expect("seed STAND-01 OP authority store");
    }

    let assets_dir = work_dir.join("assets");
    let migration_dir = work_dir.join("migrations");
    fs::create_dir_all(&assets_dir).expect("create assets_dir");
    fs::create_dir_all(&migration_dir).expect("create migration_dir");

    let config_path = work_dir.join("static-all-v1.json");
    write_json_private(
        &config_path,
        &make_static_config(listen_port, &secrets_dir, &assets_dir, &migration_dir),
    );
    let config_path_str = config_path.to_str().expect("config_path utf8").to_owned();

    // 4. Connect TLS verify-full PostgreSQL pool and idempotently install schema.
    let pool = connect_verify_pool(&pg_host, pg_port, &pg_db, &pg_user, &pg_password, &ca_cert).await;

    let public_tables: i64 = sqlx::query_scalar(
        "SELECT count(*)::BIGINT FROM information_schema.tables WHERE table_schema = 'public'",
    )
    .fetch_one(&pool)
    .await
    .expect("query public tables count");

    if public_tables == 0 {
        let permit_path = work_dir.join("install-permit.json");
        let now_dt = DateTime::<Utc>::from(SystemTime::now());
        let permit_issued =
            (now_dt - TimeDelta::seconds(30)).to_rfc3339_opts(SecondsFormat::Secs, true);
        let permit_exp =
            (now_dt + TimeDelta::minutes(30)).to_rfc3339_opts(SecondsFormat::Secs, true);
        let permit = sign_installation_permit(
            "permit-stand01-001",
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
        assert_eq!(
            parse_json_stdout(&inst_stdout, "config install")["state"],
            "INSTALLED"
        );
    }

    let has_dev10: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM information_schema.schemata WHERE schema_name = 'dev10_identity')",
    )
    .fetch_one(&pool)
    .await
    .expect("check dev10_identity schema");
    if !has_dev10 {
        let sql_10 = fs::read_to_string(&schema_10_path).expect("read DEV-10 schema SQL");
        sqlx::raw_sql(&sql_10)
            .execute(&pool)
            .await
            .expect("apply DEV-10 schema");
    }

    let has_dev11: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM information_schema.schemata WHERE schema_name = 'dev11_mfa')",
    )
    .fetch_one(&pool)
    .await
    .expect("check dev11_mfa schema");
    if !has_dev11 {
        let sql_11 = fs::read_to_string(&schema_11_path).expect("read DEV-11 schema SQL");
        sqlx::raw_sql(&sql_11)
            .execute(&pool)
            .await
            .expect("apply DEV-11 schema");
    }

    pool.close().await;

    // 5. Write 0600 `$STAND01_WORK_DIR/runtime.env` with shell-safe single-quoted exports.
    let adapter_str = adapter_file.to_str().expect("adapter utf8");
    let op_store_str = op_store_path.to_str().expect("op_store utf8");
    let secrets_str = secrets_dir.to_str().expect("secrets utf8");
    let listen_addr = format!("127.0.0.1:{listen_port}");
    let base_url = format!("http://127.0.0.1:{listen_port}");

    let runtime_env_content = format!(
        "export STAND01_CONFIG_PATH={}\n\
         export STAND01_RELEASE_DIR={}\n\
         export STAND01_AUTH_PATH={}\n\
         export STAND01_TRUST_PATH={}\n\
         export STAND01_ADAPTER_FILE={}\n\
         export STAND01_OP_STORE_PATH={}\n\
         export STAND01_SECRETS_DIR={}\n\
         export STAND01_DEPLOYMENT_ID={}\n\
         export STAND01_LISTEN_ADDR={}\n\
         export STAND01_BASE_URL={}\n",
        shell_single_quote(&config_path_str),
        shell_single_quote(&release_dir_str),
        shell_single_quote(&auth_path_str),
        shell_single_quote(&trust_path_str),
        shell_single_quote(adapter_str),
        shell_single_quote(op_store_str),
        shell_single_quote(secrets_str),
        shell_single_quote(DEPLOYMENT_ID),
        shell_single_quote(&listen_addr),
        shell_single_quote(&base_url),
    );
    let runtime_env_path = work_dir.join("runtime.env");
    write_private_file(&runtime_env_path, runtime_env_content.as_bytes());

    println!("STAND01_PROVISION_OK=true release={REL_V1} base_url={base_url}");
}

#[test]
fn provision_stand01_bundle() {
    let Some(work_dir_str) = env_non_empty("STAND01_WORK_DIR") else {
        eprintln!("STAND01_PROVISION_SKIPPED=no_STAND01_WORK_DIR");
        return;
    };
    let work_dir = PathBuf::from(work_dir_str);
    let handle = std::thread::Builder::new()
        .name("stand01-provision".to_owned())
        .stack_size(32 * 1024 * 1024)
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("build tokio runtime");
            rt.block_on(run_provision_async(work_dir));
        })
        .expect("spawn stand01-provision thread");
    handle.join().expect("stand01-provision panicked");
}

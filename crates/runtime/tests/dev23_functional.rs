#![cfg(all(
    target_os = "linux",
    feature = "dev07-isolated-harness",
    debug_assertions
))]

use base64::{Engine as _, engine::general_purpose::STANDARD};
use chrono::{DateTime, SecondsFormat, TimeDelta, Utc};
use ed25519_dalek::SigningKey;
use genezis_runtime::{
    byob::custody::FixtureBot,
    core_ops::{
        artifacts::{create_signed_test_release, verify_release_bundle},
        authority_port::{
            ApprovedOpJitBundle, EstablishedOpSession, OpOperationalAction, SeededOpDeployment,
            establish_op_session, issue_operational_proof, open_and_approve_deployment_jit,
            revoke_op_grant, revoke_op_session, seed_synthetic_deployment_op_trust,
            sign_recovery_operation_auth, write_cold_recovery_trust,
        },
        config_native::{
            ConfigNativeOp, ConfigNativeRequest, NativeOpAuthEnvelope, canonicalize_config_json,
        },
        install::sign_installation_permit,
        migrate::{MigrateAuth, migrate_intent_digest},
        readiness::{
            AdmissionSurface, EXIT_CONFIG, EXIT_OK, EXIT_TEMPFAIL, EXIT_UNAVAILABLE, EXIT_USAGE,
            ReadinessInputs, RecoverySnapshot, ShutdownCoordinator, evaluate_all_surfaces,
            evaluate_readiness,
        },
        release_controller::{HostControllerLock, ReleaseSwitchAuth, seed_initial_host_pointer},
        restore_budget::{
            LaunchGateInputs, OperationsBudgetInput, RecoveryControlStore,
            reject_cold_receipt_authority_escalation, sign_recovery_ready_ack,
        },
    },
    effect_outbox::demo::DemoApp as B23WorkerDemoApp,
};
use serde_json::{Value, json};
use sqlx::{
    ConnectOptions, PgPool,
    postgres::{PgConnectOptions, PgPoolOptions, PgSslMode},
};
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    os::{
        raw::c_int,
        unix::fs::{FileTypeExt, OpenOptionsExt, PermissionsExt},
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use url::Url;

const DEPLOYMENT_ID: &str = "dep-dev23-func";
const CHANNEL_ID: &str = "functional-test";
const REL_V1: &str = "rel-dev23-v1";
const REL_V2: &str = "rel-dev23-v2";
const REL_V3: &str = "rel-dev23-v3";
const RELEASE_SIGNING_SEED: [u8; 32] = [0x5Au8; 32];
const PERMIT_SIGNING_SEED: [u8; 32] = [0x33u8; 32];
const RECOVERY_ACK_SEED: [u8; 32] = [0x42u8; 32];
const DB_ENV_NAME: &str = "DEV23_DB_DSN";

const EXPECTED_PHASE0_TABLES: [&str; 9] = [
    "active_config",
    "bootstrap_metadata",
    "config_audit",
    "config_revision",
    "crypto_key_generation",
    "installation_permit_consumption",
    "process_config_application",
    "recovery_control",
    "schema_migrations",
];

unsafe extern "C" {
    fn kill(pid: c_int, sig: c_int) -> c_int;
}

struct ChildGuard(Option<Child>);

impl ChildGuard {
    fn new(child: Child) -> Self {
        Self(Some(child))
    }

    fn id(&self) -> u32 {
        self.0.as_ref().expect("child present").id()
    }

    fn try_wait(&mut self) -> std::io::Result<Option<std::process::ExitStatus>> {
        self.0.as_mut().expect("child present").try_wait()
    }

    fn take(&mut self) -> Child {
        self.0.take().expect("child already taken")
    }
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn send_sigterm(pid: u32) {
    // SAFETY: POSIX kill(pid, SIGTERM) targets a child process owned by this test.
    let rc = unsafe { kill(pid as c_int, 15) };
    assert_eq!(rc, 0, "failed to send SIGTERM to genezis-core");
}

fn now_utc_dt() -> DateTime<Utc> {
    DateTime::<Utc>::from(SystemTime::now())
}

fn now_utc_str() -> String {
    now_utc_dt().to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn format_unix_utc(ts: i64) -> String {
    DateTime::<Utc>::from_timestamp(ts, 0)
        .expect("valid unix timestamp")
        .to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn now_unix_secs() -> i64 {
    i64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock")
            .as_secs(),
    )
    .expect("unix secs i64")
}

fn allocate_loopback_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral loopback port");
    listener.local_addr().expect("local_addr").port()
}

fn write_private_file(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent dir");
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)
        .expect("open private file");
    file.write_all(bytes).expect("write private file");
    file.flush().expect("flush private file");
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).expect("chmod 0600");
}

fn write_json_private(path: &Path, value: &impl serde::Serialize) {
    let bytes = serde_json::to_vec_pretty(value).expect("serialize json");
    write_private_file(path, &bytes);
}

fn copy_dir_recursive(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).expect("create dst dir");
    for entry in fs::read_dir(src).expect("read src dir") {
        let entry = entry.expect("dir entry");
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        let meta = fs::symlink_metadata(&src_path).expect("stat src");
        if meta.file_type().is_dir() {
            copy_dir_recursive(&src_path, &dst_path);
        } else if meta.file_type().is_file() {
            fs::copy(&src_path, &dst_path).expect("copy file");
            let mode = meta.permissions().mode() & 0o777;
            fs::set_permissions(&dst_path, fs::Permissions::from_mode(mode)).expect("chmod copy");
        }
    }
}

fn run_cli(core_bin: &Path, args: &[&str], extra_env: &[(&str, &str)]) -> (i32, String, String) {
    let mut cmd = Command::new(core_bin);
    cmd.args(args);
    for (k, v) in extra_env {
        cmd.env(k, v);
    }
    let output = cmd.output().expect("spawn genezis-core");
    let code = output.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    (code, stdout, stderr)
}

fn parse_json_stdout(stdout: &str, context: &str) -> Value {
    serde_json::from_str(stdout).unwrap_or_else(|e| panic!("{context}: invalid JSON stdout: {e}"))
}

fn raw_http_request(
    addr: SocketAddr,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &[u8],
) -> (u16, String, Vec<u8>) {
    let mut stream = TcpStream::connect(addr).expect("connect loopback http");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("set read timeout");
    stream
        .set_write_timeout(Some(Duration::from_secs(5)))
        .expect("set write timeout");

    let mut req = format!("{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n");
    for (k, v) in headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    if !body.is_empty() || method == "POST" {
        req.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    req.push_str("\r\n");

    stream.write_all(req.as_bytes()).expect("write http head");
    if !body.is_empty() {
        stream.write_all(body).expect("write http body");
    }
    stream.flush().expect("flush http request");

    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).expect("read http response");

    let split = buf
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("http header/body separator");
    let head = String::from_utf8(buf[..split].to_vec()).expect("utf8 head");
    let resp_body = buf[split + 4..].to_vec();
    let status: u16 = head
        .lines()
        .next()
        .expect("status line")
        .split_whitespace()
        .nth(1)
        .expect("status code")
        .parse()
        .expect("numeric status");
    let content_type = head
        .lines()
        .find_map(|line| {
            let (k, v) = line.split_once(':')?;
            if k.eq_ignore_ascii_case("content-type") {
                Some(v.trim().to_owned())
            } else {
                None
            }
        })
        .unwrap_or_default();

    (status, content_type, resp_body)
}

#[allow(clippy::too_many_arguments)]
fn spawn_serve(
    core_bin: &Path,
    mode: &str,
    config_path: &Path,
    release_dir: &Path,
    auth_path: &Path,
    trust_path: &Path,
    listen_addr: SocketAddr,
    ca_cert: &Path,
    db_dsn: &str,
    adapter_file: Option<&Path>,
    config_socket: Option<&Path>,
    recovery_state: Option<&Path>,
    recovery_trust: Option<&Path>,
    op_authority_store: Option<&Path>,
    deployment_id: Option<&str>,
    bootstrap_secrets_dir: Option<&Path>,
    byob_custody_root: Option<&Path>,
) -> ChildGuard {
    let listen_str = listen_addr.to_string();
    let mut cmd = Command::new(core_bin);
    cmd.args([
        "serve",
        "--mode",
        mode,
        "--config",
        config_path.to_str().expect("config utf8"),
        "--release",
        release_dir.to_str().expect("release utf8"),
        "--release-authorization",
        auth_path.to_str().expect("auth utf8"),
        "--release-trust",
        trust_path.to_str().expect("trust utf8"),
        "--listen",
        &listen_str,
        "--db-ref-env",
        DB_ENV_NAME,
        "--sslrootcert",
        ca_cert.to_str().expect("ca utf8"),
    ]);
    if let Some(adapter) = adapter_file {
        cmd.args([
            "--functional-session-adapter",
            adapter.to_str().expect("adapter utf8"),
        ]);
    }
    if let Some(sock) = config_socket {
        cmd.args(["--config-socket", sock.to_str().expect("socket utf8")]);
    }
    if let Some(rec) = recovery_state {
        cmd.args(["--recovery-state", rec.to_str().expect("recovery utf8")]);
    }
    if let Some(rec_trust) = recovery_trust {
        cmd.args([
            "--recovery-trust",
            rec_trust.to_str().expect("recovery trust utf8"),
        ]);
    }
    if let Some(op_store) = op_authority_store {
        cmd.args([
            "--op-authority-store",
            op_store.to_str().expect("op store utf8"),
        ]);
    }
    if let Some(dep_id) = deployment_id {
        cmd.args(["--deployment-id", dep_id]);
    }
    if let Some(bs_dir) = bootstrap_secrets_dir {
        cmd.args([
            "--bootstrap-secrets-dir",
            bs_dir.to_str().expect("bootstrap secrets dir utf8"),
        ]);
    }
    if let Some(custody_dir) = byob_custody_root {
        cmd.args([
            "--byob-custody-root",
            custody_dir.to_str().expect("byob custody root utf8"),
        ]);
    }
    cmd.env(DB_ENV_NAME, db_dsn)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    ChildGuard::new(cmd.spawn().expect("spawn genezis-core serve"))
}

fn wait_for_live(child: &mut ChildGuard, addr: SocketAddr, label: &str) {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if let Some(status) = child.try_wait().expect("try_wait serve") {
            let output = child.take().wait_with_output().expect("collect exited serve");
            let stderr = String::from_utf8_lossy(&output.stderr);
            panic!(
                "{label}: genezis-core serve exited early with {:?}; stderr={}",
                status.code(),
                stderr.trim()
            );
        }
        if TcpStream::connect_timeout(&addr, Duration::from_millis(100)).is_ok() {
            let (st, _, _) = raw_http_request(addr, "GET", "/health/live", &[], b"");
            if st == 200 {
                return;
            }
        }
        assert!(
            Instant::now() < deadline,
            "{label}: timed out waiting for /health/live on {addr}"
        );
        thread::sleep(Duration::from_millis(25));
    }
}

fn wait_for_socket(sock_path: &Path) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Ok(meta) = fs::symlink_metadata(sock_path) {
            if meta.file_type().is_socket() {
                assert_eq!(
                    meta.permissions().mode() & 0o777,
                    0o600,
                    "config socket must be strictly 0600"
                );
                return;
            }
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for config socket"
        );
        thread::sleep(Duration::from_millis(25));
    }
}

fn stop_serve_with_sigterm(mut child: ChildGuard, label: &str) -> Value {
    let pid = child.id();
    send_sigterm(pid);
    let output = child.take().wait_with_output().expect("wait_with_output serve");
    let code = output.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(
        code,
        EXIT_OK,
        "{label}: expected clean exit 0 on SIGTERM, got {code}; stderr={}",
        stderr.trim()
    );
    parse_json_stdout(&stdout, label)
}

async fn connect_verify_pool(dsn: &str, ca_cert: &Path) -> PgPool {
    let parsed = Url::parse(dsn).expect("parse db dsn");
    let host = match parsed.host().expect("db host") {
        url::Host::Domain(d) => d.to_owned(),
        url::Host::Ipv4(ip) => ip.to_string(),
        url::Host::Ipv6(ip) => ip.to_string(),
    };
    let port = parsed.port().unwrap_or(5432);
    let database = parsed.path().strip_prefix('/').expect("db name").to_owned();
    let username = parsed.username().to_owned();
    let password = parsed.password().map(ToOwned::to_owned);
    let ca_pem = fs::read(ca_cert).expect("read ca cert");

    let mut opts = PgConnectOptions::new_without_environment()
        .host(&host)
        .port(port)
        .username(&username)
        .database(&database)
        .application_name("dev23-functional-verifier")
        .statement_cache_capacity(0)
        .disable_statement_logging()
        .ssl_mode(PgSslMode::VerifyFull)
        .ssl_root_cert_from_pem(ca_pem);
    if let Some(pwd) = password {
        opts = opts.password(&pwd);
    }

    PgPoolOptions::new()
        .max_connections(2)
        .acquire_timeout(Duration::from_secs(15))
        .connect_with(opts)
        .await
        .expect("connect verify pg pool")
}

fn make_static_config_json(
    deployment_id: &str,
    config_version: u64,
    process_mode: &str,
    max_attempts: u64,
) -> Value {
    json!({
        "deployment_id": deployment_id,
        "region_id": "region-dev23-synth",
        "config_version": config_version,
        "environment": "synthetic",
        "process_mode": process_mode,
        "database_ref": "file:///synthetic_ref?version=1",
        "secrets_root": "/run/dev23-secrets",
        "public_origin": "http://127.0.0.1:8080",
        "assets_dir": "/private/dev23/assets",
        "migration_dir": "/private/dev23/migrations",
        "external_effects_enabled": false,
        "max_attempts": max_attempts,
        "allowed_browser_origins": ["http://127.0.0.1:8080"],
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

#[allow(clippy::too_many_arguments)]
fn make_op_config_auth(
    auth_kind: &str,
    seeded: &SeededOpDeployment,
    sess: &EstablishedOpSession,
    jit: &ApprovedOpJitBundle,
    bound_action: &str,
    parent_version: u64,
    bound_digest: &str,
    proof_id: &str,
    receipt_id: &str,
    proof_ts: i64,
) -> NativeOpAuthEnvelope {
    NativeOpAuthEnvelope {
        principal_id: seeded.requester_principal_id.clone(),
        auth_kind: auth_kind.to_owned(),
        op_session_id: sess.session_id.clone(),
        op_session_secret: sess.session_secret.clone(),
        op_case_id: jit.case_id.clone(),
        jit_grant_id: jit.grant_id.clone(),
        independent_approval_id: jit.approval_id.clone(),
        approver_principal_id: Some(seeded.authorizer_principal_id.clone()),
        proof_id: proof_id.to_owned(),
        fresh_intent_proof_ts: proof_ts,
        bound_action: bound_action.to_owned(),
        bound_parent_version: parent_version,
        bound_candidate_digest: bound_digest.to_owned(),
        bound_target: DEPLOYMENT_ID.to_owned(),
        original_request_receipt_id: receipt_id.to_owned(),
    }
}

#[allow(clippy::too_many_arguments)]
fn make_release_switch_auth(
    seeded: &SeededOpDeployment,
    sess: &EstablishedOpSession,
    jit: &ApprovedOpJitBundle,
    proof_id: &str,
    target: &str,
    op_id: &str,
    forged_now_utc: Option<String>,
    forged_exp_utc: Option<String>,
) -> ReleaseSwitchAuth {
    ReleaseSwitchAuth {
        principal_id: seeded.requester_principal_id.clone(),
        auth_kind: "OP_SESSION".to_owned(),
        deployment_id: DEPLOYMENT_ID.to_owned(),
        op_session_id: sess.session_id.clone(),
        op_session_secret: sess.session_secret.clone(),
        op_case_id: jit.case_id.clone(),
        jit_grant_id: jit.grant_id.clone(),
        approval_id: jit.approval_id.clone(),
        proof_id: proof_id.to_owned(),
        request_receipt_id: jit.request_receipt_id.clone(),
        approver_principal_id: Some(seeded.authorizer_principal_id.clone()),
        bound_target_release: target.to_owned(),
        operation_id: Some(op_id.to_owned()),
        now_utc: forged_now_utc,
        expires_at_utc: forged_exp_utc,
    }
}

struct B23WorkerContext {
    cookie: String,
    binding_id: String,
    custody_receipt_id: String,
    binding_epoch: u64,
    credential_epoch: u64,
    root_grant_id: String,
}

impl B23WorkerContext {
    fn receive_body(&self, update_id: u64, user_id: &str, request_key: &str) -> Vec<u8> {
        serde_json::to_vec(&json!({
            "op": "receive_and_process",
            "actor_slot": 0,
            "update_id": update_id,
            "provider_chat_id": "-140001",
            "provider_user_id": user_id,
            "binding_id": self.binding_id,
            "custody_receipt_id": self.custody_receipt_id,
            "binding_epoch": self.binding_epoch,
            "credential_epoch": self.credential_epoch,
            "grant_id": self.root_grant_id,
            "resource_id": "dev14.resource.a",
            "request_key": request_key,
            "create_effect": true,
        }))
        .expect("serialize worker admit request")
    }
}

fn b23_detail(v: Value, label: &str) -> Value {
    assert!(
        v["status"] != "DENIED" && v["status"] != "COMMIT_OUTCOME_UNAVAILABLE",
        "b23 B23-04 setup step refused: {label}"
    );
    v["result"]["detail"].clone()
}

async fn seed_b23_04_worker_context() -> B23WorkerContext {
    const CTRL_CRED: &str = "dev23-b2304-control";
    const OWNER_CRED: &str = "dev23-b2304-owner-0";

    let mut app = B23WorkerDemoApp::from_environment()
        .await
        .expect("init B23WorkerDemoApp from environment");
    let ctrl = b23_detail(
        app.project(3, json!({"kind": "control_enroll", "credential": CTRL_CRED}))
            .await
            .expect("control_enroll"),
        "control_enroll",
    );
    let ctrl_factor = ctrl["factor"].as_str().expect("control factor").to_owned();

    let proj = b23_detail(
        app.project(0, json!({"kind": "create", "name": "DEV23 B23-04 Project"}))
            .await
            .expect("create project"),
        "create",
    );
    let project_id = proj["project_id"].as_str().expect("project_id").to_owned();
    let _ = b23_detail(
        app.project_with_peer(
            3,
            json!({"kind": "review_first", "project_id": project_id}),
            Some(0),
        )
        .await
        .expect("review_first"),
        "review_first",
    );
    let start = b23_detail(
        app.project(0, json!({"kind": "begin_first", "project_id": project_id}))
            .await
            .expect("begin_first"),
        "begin_first",
    );
    let enrollment = start["enrollment"].as_str().expect("enrollment").to_owned();
    let f = b23_detail(
        app.project(
            0,
            json!({
                "kind": "complete_factor",
                "enrollment": enrollment,
                "challenge": start["challenge"],
                "credential": OWNER_CRED,
            }),
        )
        .await
        .expect("complete_factor"),
        "complete_factor",
    );
    let owner_factor = f["factor"].as_str().expect("owner factor").to_owned();
    let prep = b23_detail(
        app.project(
            0,
            json!({
                "kind": "prepare_owner",
                "project_id": project_id,
                "enrollment": enrollment,
            }),
        )
        .await
        .expect("prepare_owner"),
        "prepare_owner",
    );
    let proof = b23_detail(
        app.project(
            0,
            json!({
                "kind": "prove_owner",
                "project_id": project_id,
                "enrollment": enrollment,
                "challenge": prep["challenge"],
                "factor": owner_factor,
                "credential": OWNER_CRED,
            }),
        )
        .await
        .expect("prove_owner"),
        "prove_owner",
    );
    let _ = b23_detail(
        app.project(
            3,
            json!({
                "kind": "approve",
                "approval": prep["approval"],
                "factor": ctrl_factor,
                "credential": CTRL_CRED,
            }),
        )
        .await
        .expect("approve owner"),
        "approve_owner",
    );
    let raw_act = app
        .project(
            0,
            json!({
                "kind": "activate_owner",
                "project_id": project_id,
                "enrollment": enrollment,
                "proof": proof["proof"],
                "approval": prep["approval"],
            }),
        )
        .await
        .expect("activate_owner");
    assert_eq!(raw_act["private_cookie_rotated"], true);
    let act = b23_detail(raw_act, "activate_owner");
    let root_grant_id = act["root_grant_id"]
        .as_str()
        .expect("root_grant_id")
        .to_owned();

    // Helper closure-style sequence for BYOB protected mutations.
    let p_in = b23_detail(
        app.byob(0, json!({"kind": "prepare_intake", "project_id": project_id}))
            .await
            .expect("prepare_intake"),
        "prepare_intake",
    );
    let pr_in = b23_detail(
        app.byob(
            0,
            json!({
                "kind": "prove",
                "challenge": p_in["challenge"],
                "factor": owner_factor,
                "credential": OWNER_CRED,
            }),
        )
        .await
        .expect("prove intake"),
        "prove_intake",
    );
    let _ = b23_detail(
        app.byob(
            3,
            json!({
                "kind": "approve",
                "approval": p_in["approval"],
                "factor": ctrl_factor,
                "credential": CTRL_CRED,
            }),
        )
        .await
        .expect("approve intake"),
        "approve_intake",
    );
    let rcpt = b23_detail(
        app.intake(
            0,
            json!({
                "kind": "intake",
                "challenge": p_in["challenge"],
                "proof": pr_in["proof"],
                "approval": p_in["approval"],
            }),
            FixtureBot::One,
        )
        .await
        .expect("intake bot"),
        "intake",
    );
    assert_eq!(rcpt["secret_protected"], true);

    let p_st = b23_detail(
        app.byob(
            0,
            json!({
                "kind": "prepare_binding",
                "mutation": {
                    "kind": "stage",
                    "project_id": project_id,
                    "resource_id": "dev14.resource.a",
                    "custody_receipt_id": rcpt["custody_receipt"]["receipt_id"],
                    "expected_receipt_version": rcpt["custody_receipt"]["version"],
                }
            }),
        )
        .await
        .expect("prepare stage"),
        "prepare_stage",
    );
    let pr_st = b23_detail(
        app.byob(
            0,
            json!({
                "kind": "prove",
                "challenge": p_st["challenge"],
                "factor": owner_factor,
                "credential": OWNER_CRED,
            }),
        )
        .await
        .expect("prove stage"),
        "prove_stage",
    );
    let _ = b23_detail(
        app.byob(
            3,
            json!({
                "kind": "approve",
                "approval": p_st["approval"],
                "factor": ctrl_factor,
                "credential": CTRL_CRED,
            }),
        )
        .await
        .expect("approve stage"),
        "approve_stage",
    );
    let staged = b23_detail(
        app.byob(
            0,
            json!({
                "kind": "commit",
                "challenge": p_st["challenge"],
                "proof": pr_st["proof"],
                "approval": p_st["approval"],
            }),
        )
        .await
        .expect("commit stage"),
        "commit_stage",
    );
    let binding_id = staged["binding"]["id"]
        .as_str()
        .expect("binding_id")
        .to_owned();
    let binding_ver = staged["binding"]["version"].clone();

    let ev1 = b23_detail(
        app.byob(
            0,
            json!({
                "kind": "control",
                "binding_id": binding_id,
                "resource_id": "dev14.resource.a",
            }),
        )
        .await
        .expect("control ev1"),
        "control_ev1",
    );
    let p_act = b23_detail(
        app.byob(
            0,
            json!({
                "kind": "prepare_binding",
                "mutation": {
                    "kind": "activate",
                    "binding_id": binding_id,
                    "expected_version": binding_ver,
                    "control_evidence_id": ev1["evidence_id"],
                    "expected_control_version": ev1["version"],
                }
            }),
        )
        .await
        .expect("prepare activate"),
        "prepare_activate",
    );
    let pr_act = b23_detail(
        app.byob(
            0,
            json!({
                "kind": "prove",
                "challenge": p_act["challenge"],
                "factor": owner_factor,
                "credential": OWNER_CRED,
            }),
        )
        .await
        .expect("prove activate"),
        "prove_activate",
    );
    let _ = b23_detail(
        app.byob(
            3,
            json!({
                "kind": "approve",
                "approval": p_act["approval"],
                "factor": ctrl_factor,
                "credential": CTRL_CRED,
            }),
        )
        .await
        .expect("approve activate"),
        "approve_activate",
    );
    let _ = b23_detail(
        app.byob(
            0,
            json!({
                "kind": "commit",
                "challenge": p_act["challenge"],
                "proof": pr_act["proof"],
                "approval": p_act["approval"],
            }),
        )
        .await
        .expect("commit activate"),
        "commit_activate",
    );

    let ev2 = b23_detail(
        app.byob(
            0,
            json!({
                "kind": "control",
                "binding_id": binding_id,
                "resource_id": "dev14.resource.a",
            }),
        )
        .await
        .expect("control ev2"),
        "control_ev2",
    );
    let p_res = b23_detail(
        app.byob(
            0,
            json!({
                "kind": "prepare_resource",
                "evidence_id": ev2["evidence_id"],
                "expected_version": ev2["version"],
            }),
        )
        .await
        .expect("prepare resource"),
        "prepare_resource",
    );
    let pr_res = b23_detail(
        app.byob(
            0,
            json!({
                "kind": "prove",
                "challenge": p_res["challenge"],
                "factor": owner_factor,
                "credential": OWNER_CRED,
            }),
        )
        .await
        .expect("prove resource"),
        "prove_resource",
    );
    let _ = b23_detail(
        app.byob(
            3,
            json!({
                "kind": "approve",
                "approval": p_res["approval"],
                "factor": ctrl_factor,
                "credential": CTRL_CRED,
            }),
        )
        .await
        .expect("approve resource"),
        "approve_resource",
    );
    let _ = b23_detail(
        app.byob(
            0,
            json!({
                "kind": "commit",
                "challenge": p_res["challenge"],
                "proof": pr_res["proof"],
                "approval": p_res["approval"],
            }),
        )
        .await
        .expect("commit resource"),
        "commit_resource",
    );

    let list = b23_detail(
        app.byob(0, json!({"kind": "list", "project_id": project_id}))
            .await
            .expect("list bindings"),
        "list_bindings",
    );
    let active_b = list["bindings"]
        .as_array()
        .expect("bindings array")
        .iter()
        .find(|b| b["id"] == binding_id)
        .expect("active binding");
    assert_eq!(active_b["status"], "ACTIVE");

    let cookie = app
        .local_http_access_cookie(0)
        .expect("owner post-rotation access cookie");
    B23WorkerContext {
        cookie,
        binding_id,
        custody_receipt_id: active_b["custody_receipt_id"]
            .as_str()
            .expect("custody_receipt_id")
            .to_owned(),
        binding_epoch: active_b["epoch"].as_u64().expect("binding_epoch"),
        credential_epoch: active_b["credential_epoch"]
            .as_u64()
            .expect("credential_epoch"),
        root_grant_id,
    }
}

async fn run_dev23_journey() {
    let core_bin = PathBuf::from(
        std::env::var("DEV23_CORE_BIN").expect("DEV23_CORE_BIN env var required"),
    );
    let ca_cert = PathBuf::from(
        std::env::var("DEV23_CA_CERT").expect("DEV23_CA_CERT env var required"),
    );
    let db_secret_file = PathBuf::from(
        std::env::var("DEV23_DB_SECRET_FILE").expect("DEV23_DB_SECRET_FILE env var required"),
    );
    let adapter_file = PathBuf::from(
        std::env::var("DEV23_ADAPTER_FILE").expect("DEV23_ADAPTER_FILE env var required"),
    );
    let work_dir = PathBuf::from(
        std::env::var("DEV23_WORK_DIR").expect("DEV23_WORK_DIR env var required"),
    );
    let bootstrap_secrets_dir = std::env::var("DEV23_BOOTSTRAP_SECRETS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            db_secret_file
                .parent()
                .and_then(Path::parent)
                .expect("secrets dir from db secret file")
                .to_path_buf()
        });
    let byob_custody_root = std::env::var("DEV23_BYOB_CUSTODY_ROOT")
        .or_else(|_| std::env::var("DEV14_CUSTODY_ROOT"))
        .map(PathBuf::from)
        .ok();
    let schema_10_path = std::env::var("DEV23_SCHEMA_10").map(PathBuf::from).ok();
    let schema_11_path = std::env::var("DEV23_SCHEMA_11").map(PathBuf::from).ok();

    fs::create_dir_all(&work_dir).expect("create work dir");
    let db_dsn = fs::read_to_string(&db_secret_file)
        .expect("read db secret file")
        .trim()
        .to_owned();
    let adapter_val: Value = serde_json::from_slice(
        &fs::read(&adapter_file).expect("read adapter file"),
    )
    .expect("parse adapter json");
    let adapter_token = adapter_val["token"]
        .as_str()
        .expect("adapter token string")
        .to_owned();

    let pool = connect_verify_pool(&db_dsn, &ca_cert).await;

    // Seed independent Cold Recovery Trust Registry (0600) and real DEV-21 OpAuthorityStore (0600).
    let trust_dir = work_dir.join("trust");
    fs::create_dir_all(&trust_dir).expect("create trust dir");
    let recovery_trust_path = trust_dir.join("cold-recovery-trust.json");
    let ack_pk_b64 = STANDARD.encode(
        SigningKey::from_bytes(&RECOVERY_ACK_SEED)
            .verifying_key()
            .to_bytes(),
    );
    write_cold_recovery_trust(&recovery_trust_path, DEPLOYMENT_ID, &ack_pk_b64)
        .expect("write cold recovery trust registry");

    let op_store_path = trust_dir.join("op-authority-store.json");
    let op_seed_ts = now_unix_secs() - 360;
    let seeded_op = seed_synthetic_deployment_op_trust(&op_store_path, DEPLOYMENT_ID, op_seed_ts)
        .expect("seed synthetic deployment op trust");
    let op_live_ts = now_unix_secs();
    let req_sess = establish_op_session(
        &op_store_path,
        &seeded_op.requester_roster_id,
        &seeded_op.requester_subject,
        &seeded_op.requester_fingerprint,
        "assert-dev23-req-live-1",
        op_live_ts,
    )
    .expect("establish requester op session");
    let auth_sess = establish_op_session(
        &op_store_path,
        &seeded_op.authorizer_roster_id,
        &seeded_op.authorizer_subject,
        &seeded_op.authorizer_fingerprint,
        "assert-dev23-auth-live-1",
        op_live_ts,
    )
    .expect("establish authorizer op session");

    // =========================================================================
    // CRITERION 01: Signed Release Bundles, Tamper Fail-Closed, Compatibility,
    //               Installed Verifier Fail-Closed
    // =========================================================================
    let releases_root = work_dir.join("releases");
    fs::create_dir_all(&releases_root).expect("create releases root");
    let now_utc = now_utc_str();

    let b1 = create_signed_test_release(
        &releases_root.join(REL_V1),
        &core_bin,
        REL_V1,
        DEPLOYMENT_ID,
        CHANNEL_ID,
        1,
        &[REL_V2],
        1,
        2,
        RELEASE_SIGNING_SEED,
        &now_utc,
    )
    .expect("create signed bundle v1");
    let b2 = create_signed_test_release(
        &releases_root.join(REL_V2),
        &core_bin,
        REL_V2,
        DEPLOYMENT_ID,
        CHANNEL_ID,
        2,
        &[],
        1,
        2,
        RELEASE_SIGNING_SEED,
        &now_utc,
    )
    .expect("create signed bundle v2");
    let b3 = create_signed_test_release(
        &releases_root.join(REL_V3),
        &core_bin,
        REL_V3,
        DEPLOYMENT_ID,
        CHANNEL_ID,
        3,
        &[],
        3,
        3,
        RELEASE_SIGNING_SEED,
        &now_utc,
    )
    .expect("create signed bundle v3");

    for (bundle, expected_id) in [(&b1, REL_V1), (&b2, REL_V2), (&b3, REL_V3)] {
        let (code, stdout, stderr) = run_cli(
            &core_bin,
            &[
                "artifact",
                "verify",
                "--manifest",
                "release.json",
                "--authorization",
                bundle.authorization_path.to_str().unwrap(),
                "--release-trust",
                bundle.release_trust_path.to_str().unwrap(),
                "--release-root",
                bundle.release_dir.to_str().unwrap(),
            ],
            &[],
        );
        assert_eq!(code, EXIT_OK, "artifact verify {expected_id} failed: {stderr}");
        let v = parse_json_stdout(&stdout, "artifact verify");
        assert_eq!(v["release_id"], expected_id);
        assert_eq!(v["binary_sha256"], bundle.binary_sha256);
        assert_eq!(v["static_index_sha256"], bundle.static_index_sha256);
    }

    // Compatibility: upgrade v1(1) -> v2(2) succeeds.
    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &[
            "artifact",
            "compatibility",
            "--release",
            b2.release_dir.to_str().unwrap(),
            "--current-schema",
            "1",
            "--from-release",
            REL_V1,
        ],
        &[],
    );
    assert_eq!(code, EXIT_OK, "compat upgrade failed: {stderr}");
    let v_up = parse_json_stdout(&stdout, "compat upgrade");
    assert_eq!(v_up["compatible"], true);
    assert_eq!(v_up["is_rollback"], false);

    // Compatibility: compatible rollback v2(2) -> v1(1) succeeds.
    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &[
            "artifact",
            "compatibility",
            "--release",
            b1.release_dir.to_str().unwrap(),
            "--current-schema",
            "2",
            "--from-release",
            REL_V2,
        ],
        &[],
    );
    assert_eq!(code, EXIT_OK, "compat rollback failed: {stderr}");
    let v_rb = parse_json_stdout(&stdout, "compat rollback");
    assert_eq!(v_rb["compatible"], true);
    assert_eq!(v_rb["is_rollback"], true);

    // Compatibility: incompatible rollback v3(3) -> v1(1) denied (exit 78).
    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "artifact",
            "compatibility",
            "--release",
            b1.release_dir.to_str().unwrap(),
            "--current-schema",
            "3",
            "--from-release",
            REL_V3,
        ],
        &[],
    );
    assert_eq!(code, EXIT_CONFIG, "incompatible schema rollback must exit 78");

    // Compatibility: unlisted rollback from v3 at schema 2 denied (exit 78).
    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "artifact",
            "compatibility",
            "--release",
            b1.release_dir.to_str().unwrap(),
            "--current-schema",
            "2",
            "--from-release",
            REL_V3,
        ],
        &[],
    );
    assert_eq!(code, EXIT_CONFIG, "unlisted rollback must exit 78");

    // 1-byte tamper in binary and in static asset must fail closed with exit 78.
    let tamper_dir = work_dir.join("tamper-rel-v1");
    copy_dir_recursive(&b1.release_dir, &tamper_dir);
    let tamper_auth = tamper_dir.join("release-authorization.json");
    let tamper_trust = tamper_dir.join("release-trust.json");
    let tamper_bin = tamper_dir.join("bin/genezis-core");
    let orig_bin_bytes = fs::read(&tamper_bin).expect("read tamper bin");
    let mut bad_bin = orig_bin_bytes.clone();
    bad_bin[0] ^= 0xFF;
    fs::write(&tamper_bin, &bad_bin).expect("write tampered bin");
    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "artifact",
            "verify",
            "--manifest",
            "release.json",
            "--authorization",
            tamper_auth.to_str().unwrap(),
            "--release-trust",
            tamper_trust.to_str().unwrap(),
            "--release-root",
            tamper_dir.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_CONFIG, "1-byte binary tamper must exit 78");

    fs::write(&tamper_bin, &orig_bin_bytes).expect("restore bin");
    let tamper_idx = tamper_dir.join("static/app/index.html");
    let mut bad_idx = fs::read(&tamper_idx).expect("read static index");
    bad_idx.push(b'!');
    fs::write(&tamper_idx, &bad_idx).expect("write tampered index");
    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "artifact",
            "verify",
            "--manifest",
            "release.json",
            "--authorization",
            tamper_auth.to_str().unwrap(),
            "--release-trust",
            tamper_trust.to_str().unwrap(),
            "--release-root",
            tamper_dir.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_CONFIG, "1-byte static asset tamper must exit 78");
    let _ = fs::remove_dir_all(&tamper_dir);

    // Installed release verifier without trusted host context fails closed (exit 78, RELEASE_INVALID).
    let (code, _, stderr) = run_cli(
        &core_bin,
        &[
            "artifact",
            "verify",
            "--manifest",
            "release.json",
            "--authorization",
            b1.authorization_path.to_str().unwrap(),
            "--release-trust",
            b1.release_trust_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_CONFIG, "installed verifier without context must exit 78");
    assert!(stderr.contains("RELEASE_INVALID"), "expected RELEASE_INVALID stderr");

    println!("DEV23_CRITERION_01=PASS");

    // =========================================================================
    // CRITERION 02: Blank-DB Phase 0 Install, Single-Use Permit, Zero Authority
    // =========================================================================
    let initial_tables: i64 = sqlx::query_scalar(
        "SELECT count(*)::BIGINT FROM information_schema.tables WHERE table_schema = 'public'",
    )
    .fetch_one(&pool)
    .await
    .expect("count initial tables");
    assert_eq!(initial_tables, 0, "postgres DB must start 100% blank");

    let cfg_dir = work_dir.join("configs");
    fs::create_dir_all(&cfg_dir).expect("create configs dir");
    let cfg_all_v1_val = make_static_config_json(DEPLOYMENT_ID, 1, "all", 5);
    let cfg_all_v1_path = cfg_dir.join("config-all-v1.json");
    write_json_private(&cfg_all_v1_path, &cfg_all_v1_val);

    let cfg_ingress_v1_path = cfg_dir.join("config-ingress-v1.json");
    write_json_private(
        &cfg_ingress_v1_path,
        &make_static_config_json(DEPLOYMENT_ID, 1, "ingress", 5),
    );
    let cfg_worker_v1_path = cfg_dir.join("config-worker-v1.json");
    write_json_private(
        &cfg_worker_v1_path,
        &make_static_config_json(DEPLOYMENT_ID, 1, "worker", 5),
    );

    let now_dt = now_utc_dt();
    let permit_issued = (now_dt - TimeDelta::seconds(30)).to_rfc3339_opts(SecondsFormat::Secs, true);
    let permit_expires = (now_dt + TimeDelta::minutes(30)).to_rfc3339_opts(SecondsFormat::Secs, true);
    let permit = sign_installation_permit(
        "permit-dev23-001",
        DEPLOYMENT_ID,
        "db-dev23-synth",
        1,
        REL_V1,
        1,
        &permit_issued,
        &permit_expires,
        PERMIT_SIGNING_SEED,
    )
    .expect("sign installation permit");
    let permit_path = cfg_dir.join("install-permit.json");
    write_json_private(&permit_path, &permit);

    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &[
            "config",
            "install",
            "--config",
            cfg_all_v1_path.to_str().unwrap(),
            "--release",
            b1.release_dir.to_str().unwrap(),
            "--authorization",
            b1.authorization_path.to_str().unwrap(),
            "--release-trust",
            b1.release_trust_path.to_str().unwrap(),
            "--permit",
            permit_path.to_str().unwrap(),
            "--db-ref-env",
            DB_ENV_NAME,
            "--sslrootcert",
            ca_cert.to_str().unwrap(),
        ],
        &[(DB_ENV_NAME, &db_dsn)],
    );
    assert_eq!(code, EXIT_OK, "config install failed: {stderr}");
    let inst = parse_json_stdout(&stdout, "config install");
    assert_eq!(inst["state"], "INSTALLED");
    assert_eq!(inst["deployment_id"], DEPLOYMENT_ID);
    assert_eq!(inst["release_id"], REL_V1);
    assert_eq!(inst["config_version"], 1);
    assert_eq!(inst["schema_version"], 1);
    assert_eq!(inst["phase0_tables_created"], 9);
    assert_eq!(inst["recovery_state"], "NORMAL");
    assert_eq!(inst["authority_created"]["tenant_session"], false);
    assert_eq!(inst["authority_created"]["owner_grant"], false);
    assert_eq!(inst["authority_created"]["op_session"], false);
    assert_eq!(inst["authority_created"]["op_jit"], false);

    // Direct PostgreSQL verification of exact 9 tables and Genesis state.
    let pg_tables: Vec<String> = sqlx::query_scalar(
        "SELECT table_name::TEXT FROM information_schema.tables \
         WHERE table_schema = 'public' ORDER BY table_name ASC",
    )
    .fetch_all(&pool)
    .await
    .expect("query public tables");
    assert_eq!(
        pg_tables.iter().map(String::as_str).collect::<Vec<_>>(),
        EXPECTED_PHASE0_TABLES
    );

    let (bs_state, bs_dep, bs_rel, bs_schema): (String, String, String, i64) = sqlx::query_as(
        "SELECT state::TEXT, deployment_id, release_id, schema_version \
         FROM bootstrap_metadata WHERE singleton = TRUE",
    )
    .fetch_one(&pool)
    .await
    .expect("query bootstrap_metadata");
    assert_eq!(bs_state, "INSTALLED");
    assert_eq!(bs_dep, DEPLOYMENT_ID);
    assert_eq!(bs_rel, REL_V1);
    assert_eq!(bs_schema, 1);

    let active_ver: i64 =
        sqlx::query_scalar("SELECT version FROM active_config WHERE singleton = TRUE")
            .fetch_one(&pool)
            .await
            .expect("query active_config");
    assert_eq!(active_ver, 1);

    let (rev_state, rev_principal): (String, String) = sqlx::query_as(
        "SELECT state::TEXT, created_by_principal FROM config_revision WHERE version = 1",
    )
    .fetch_one(&pool)
    .await
    .expect("query config_revision");
    assert_eq!(rev_state, "ACTIVE");
    assert_eq!(rev_principal, "INSTALLER");

    let (rec_state, rec_gen, rec_fence, rec_cold): (String, i64, i64, bool) = sqlx::query_as(
        "SELECT state::TEXT, generation, fence, cold_restore_ever_started \
         FROM recovery_control WHERE singleton = TRUE",
    )
    .fetch_one(&pool)
    .await
    .expect("query recovery_control");
    assert_eq!(rec_state, "NORMAL");
    assert_eq!(rec_gen, 0);
    assert_eq!(rec_fence, 0);
    assert!(!rec_cold);

    // Repeat install with same consumed permit must fail closed (exit 78) and leave DB unchanged.
    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "config",
            "install",
            "--config",
            cfg_all_v1_path.to_str().unwrap(),
            "--release",
            b1.release_dir.to_str().unwrap(),
            "--authorization",
            b1.authorization_path.to_str().unwrap(),
            "--release-trust",
            b1.release_trust_path.to_str().unwrap(),
            "--permit",
            permit_path.to_str().unwrap(),
            "--db-ref-env",
            DB_ENV_NAME,
            "--sslrootcert",
            ca_cert.to_str().unwrap(),
        ],
        &[(DB_ENV_NAME, &db_dsn)],
    );
    assert_eq!(code, EXIT_CONFIG, "repeat config install must exit 78");

    let permit_count: i64 =
        sqlx::query_scalar("SELECT count(*)::BIGINT FROM installation_permit_consumption")
            .fetch_one(&pool)
            .await
            .expect("count permits");
    let audit_count: i64 = sqlx::query_scalar("SELECT count(*)::BIGINT FROM config_audit")
        .fetch_one(&pool)
        .await
        .expect("count audits");
    assert_eq!(permit_count, 1);
    assert_eq!(audit_count, 1);

    println!("DEV23_CRITERION_02=PASS");

    // =========================================================================
    // CRITERION 03 (B23-03): Operational Migrations with real DEV-21 OP Authority
    // =========================================================================
    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &[
            "migrate",
            "plan",
            "--release",
            b2.release_dir.to_str().unwrap(),
            "--db-ref-env",
            DB_ENV_NAME,
            "--target-schema",
            "2",
            "--sslrootcert",
            ca_cert.to_str().unwrap(),
        ],
        &[(DB_ENV_NAME, &db_dsn)],
    );
    assert_eq!(code, EXIT_OK, "migrate plan failed: {stderr}");
    let plan = parse_json_stdout(&stdout, "migrate plan");
    assert_eq!(plan["current_version"], 1);
    assert_eq!(plan["target_version"], 2);
    assert_eq!(plan["pending"].as_array().expect("pending array").len(), 1);
    assert_eq!(plan["pending"][0]["version"], 2);

    // Verify migrate plan was strictly read-only.
    let mig_rows_before: i64 =
        sqlx::query_scalar("SELECT count(*)::BIGINT FROM schema_migrations")
            .fetch_one(&pool)
            .await
            .expect("count schema_migrations");
    assert_eq!(mig_rows_before, 1);

    let mig_now = now_unix_secs();
    let mig_jit = open_and_approve_deployment_jit(
        &op_store_path,
        &req_sess.handle(),
        &auth_sess.handle(),
        &[OpOperationalAction::ConfigMigrate],
        "DEV23_MIGRATE_SCHEMA_2",
        900,
        mig_now,
    )
    .expect("open & approve migrate jit");
    let mig_digest = migrate_intent_digest(REL_V2, 2);
    let mig_proof_1 = issue_operational_proof(
        &op_store_path,
        &req_sess.handle(),
        OpOperationalAction::ConfigMigrate,
        &mig_jit.case_id,
        REL_V2,
        2,
        &mig_digest,
        now_unix_secs(),
    )
    .expect("issue migrate proof 1");

    let mig_auth_dir = work_dir.join("migrate-auth");
    let valid_mig_auth = mig_auth_dir.join("op-config-migrate.json");
    write_json_private(
        &valid_mig_auth,
        &MigrateAuth {
            principal_id: seeded_op.requester_principal_id.clone(),
            op_session_id: req_sess.session_id.clone(),
            op_session_secret: req_sess.session_secret.clone(),
            op_case_id: mig_jit.case_id.clone(),
            jit_id: mig_jit.grant_id.clone(),
            approval_id: mig_jit.approval_id.clone(),
            proof_id: mig_proof_1.clone(),
            original_request_receipt_id: mig_jit.request_receipt_id.clone(),
            deployment_id: DEPLOYMENT_ID.to_owned(),
            maintenance_db_ref: "env://DEV23_DB_DSN".to_owned(),
            operation_scope: "ConfigMigrate".to_owned(),
        },
    );

    // B23-03 negative: missing --op-authority-store fails closed (exit 78).
    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "migrate",
            "apply",
            "--release",
            b2.release_dir.to_str().unwrap(),
            "--db-ref-env",
            DB_ENV_NAME,
            "--auth-fd",
            valid_mig_auth.to_str().unwrap(),
            "--target-schema",
            "2",
            "--sslrootcert",
            ca_cert.to_str().unwrap(),
        ],
        &[(DB_ENV_NAME, &db_dsn)],
    );
    assert_eq!(code, EXIT_CONFIG, "migrate apply without op-authority-store must exit 78");

    // B23-03 negative: INSTALLER and TENANT_SESSION authorities denied (exit 78).
    let bad_installer_auth = mig_auth_dir.join("installer.json");
    write_json_private(
        &bad_installer_auth,
        &MigrateAuth {
            principal_id: "INSTALLER".to_owned(),
            op_session_id: req_sess.session_id.clone(),
            op_session_secret: req_sess.session_secret.clone(),
            op_case_id: mig_jit.case_id.clone(),
            jit_id: mig_jit.grant_id.clone(),
            approval_id: mig_jit.approval_id.clone(),
            proof_id: mig_proof_1.clone(),
            original_request_receipt_id: mig_jit.request_receipt_id.clone(),
            deployment_id: DEPLOYMENT_ID.to_owned(),
            maintenance_db_ref: "env://DEV23_DB_DSN".to_owned(),
            operation_scope: "INSTALLER".to_owned(),
        },
    );
    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "migrate",
            "apply",
            "--release",
            b2.release_dir.to_str().unwrap(),
            "--db-ref-env",
            DB_ENV_NAME,
            "--auth-fd",
            bad_installer_auth.to_str().unwrap(),
            "--op-authority-store",
            op_store_path.to_str().unwrap(),
            "--target-schema",
            "2",
            "--sslrootcert",
            ca_cert.to_str().unwrap(),
        ],
        &[(DB_ENV_NAME, &db_dsn)],
    );
    assert_eq!(code, EXIT_CONFIG, "INSTALLER migrate apply must exit 78");

    let bad_tenant_auth = mig_auth_dir.join("tenant.json");
    write_json_private(
        &bad_tenant_auth,
        &MigrateAuth {
            principal_id: "tenant-user-1".to_owned(),
            op_session_id: req_sess.session_id.clone(),
            op_session_secret: req_sess.session_secret.clone(),
            op_case_id: mig_jit.case_id.clone(),
            jit_id: mig_jit.grant_id.clone(),
            approval_id: mig_jit.approval_id.clone(),
            proof_id: mig_proof_1.clone(),
            original_request_receipt_id: mig_jit.request_receipt_id.clone(),
            deployment_id: DEPLOYMENT_ID.to_owned(),
            maintenance_db_ref: "env://DEV23_DB_DSN".to_owned(),
            operation_scope: "TENANT_SESSION".to_owned(),
        },
    );
    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "migrate",
            "apply",
            "--release",
            b2.release_dir.to_str().unwrap(),
            "--db-ref-env",
            DB_ENV_NAME,
            "--auth-fd",
            bad_tenant_auth.to_str().unwrap(),
            "--op-authority-store",
            op_store_path.to_str().unwrap(),
            "--target-schema",
            "2",
            "--sslrootcert",
            ca_cert.to_str().unwrap(),
        ],
        &[(DB_ENV_NAME, &db_dsn)],
    );
    assert_eq!(code, EXIT_CONFIG, "TENANT_SESSION migrate apply must exit 78");

    // B23-03 negative: revoked JIT grant denied (exit 78).
    let mig_jit_rev = open_and_approve_deployment_jit(
        &op_store_path,
        &req_sess.handle(),
        &auth_sess.handle(),
        &[OpOperationalAction::ConfigMigrate],
        "DEV23_MIGRATE_REVOKED",
        900,
        now_unix_secs(),
    )
    .expect("open throwaway migrate jit");
    let mig_proof_rev = issue_operational_proof(
        &op_store_path,
        &req_sess.handle(),
        OpOperationalAction::ConfigMigrate,
        &mig_jit_rev.case_id,
        REL_V2,
        2,
        &mig_digest,
        now_unix_secs(),
    )
    .expect("issue throwaway migrate proof");
    revoke_op_grant(
        &op_store_path,
        &auth_sess.handle(),
        &mig_jit_rev.grant_id,
        now_unix_secs(),
    )
    .expect("revoke throwaway migrate jit");
    let revoked_mig_auth = mig_auth_dir.join("revoked-jit.json");
    write_json_private(
        &revoked_mig_auth,
        &MigrateAuth {
            principal_id: seeded_op.requester_principal_id.clone(),
            op_session_id: req_sess.session_id.clone(),
            op_session_secret: req_sess.session_secret.clone(),
            op_case_id: mig_jit_rev.case_id.clone(),
            jit_id: mig_jit_rev.grant_id.clone(),
            approval_id: mig_jit_rev.approval_id.clone(),
            proof_id: mig_proof_rev,
            original_request_receipt_id: mig_jit_rev.request_receipt_id.clone(),
            deployment_id: DEPLOYMENT_ID.to_owned(),
            maintenance_db_ref: "env://DEV23_DB_DSN".to_owned(),
            operation_scope: "ConfigMigrate".to_owned(),
        },
    );
    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "migrate",
            "apply",
            "--release",
            b2.release_dir.to_str().unwrap(),
            "--db-ref-env",
            DB_ENV_NAME,
            "--auth-fd",
            revoked_mig_auth.to_str().unwrap(),
            "--op-authority-store",
            op_store_path.to_str().unwrap(),
            "--target-schema",
            "2",
            "--sslrootcert",
            ca_cert.to_str().unwrap(),
        ],
        &[(DB_ENV_NAME, &db_dsn)],
    );
    assert_eq!(code, EXIT_CONFIG, "revoked JIT migrate apply must exit 78");

    // Positive: real DEV-21 ConfigMigrate OP authority applies migration 0002 cleanly.
    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &[
            "migrate",
            "apply",
            "--release",
            b2.release_dir.to_str().unwrap(),
            "--db-ref-env",
            DB_ENV_NAME,
            "--auth-fd",
            valid_mig_auth.to_str().unwrap(),
            "--op-authority-store",
            op_store_path.to_str().unwrap(),
            "--target-schema",
            "2",
            "--sslrootcert",
            ca_cert.to_str().unwrap(),
        ],
        &[(DB_ENV_NAME, &db_dsn)],
    );
    assert_eq!(code, EXIT_OK, "migrate apply failed: {stderr}");
    let applied = parse_json_stdout(&stdout, "migrate apply");
    assert_eq!(applied["previous_version"], 1);
    assert_eq!(applied["current_version"], 2);
    assert_eq!(applied["applied_count"], 1);
    assert_eq!(applied["applied_versions"], json!([2]));
    assert_eq!(applied["no_op"], false);
    assert_eq!(applied["bootstrap_state"], "READY");

    // B23-03 negative: replaying the already-consumed single-use proof fails closed (exit 78).
    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "migrate",
            "apply",
            "--release",
            b2.release_dir.to_str().unwrap(),
            "--db-ref-env",
            DB_ENV_NAME,
            "--auth-fd",
            valid_mig_auth.to_str().unwrap(),
            "--op-authority-store",
            op_store_path.to_str().unwrap(),
            "--target-schema",
            "2",
            "--sslrootcert",
            ca_cert.to_str().unwrap(),
        ],
        &[(DB_ENV_NAME, &db_dsn)],
    );
    assert_eq!(code, EXIT_CONFIG, "replaying consumed migrate proof must exit 78");

    // migrate status confirms compatible schema 2 and no lock held.
    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &[
            "migrate",
            "status",
            "--release",
            b2.release_dir.to_str().unwrap(),
            "--db-ref-env",
            DB_ENV_NAME,
            "--target-schema",
            "2",
            "--sslrootcert",
            ca_cert.to_str().unwrap(),
        ],
        &[(DB_ENV_NAME, &db_dsn)],
    );
    assert_eq!(code, EXIT_OK, "migrate status failed: {stderr}");
    let status_rep = parse_json_stdout(&stdout, "migrate status");
    assert_eq!(status_rep["current_version"], 2);
    assert_eq!(status_rep["target_version"], 2);
    assert_eq!(status_rep["in_progress"], false);
    assert_eq!(status_rep["compatible"], true);
    assert!(status_rep["last_error_code"].is_null());

    // Repeat migrate apply with a fresh single-use proof is an idempotent no-op.
    let mig_proof_2 = issue_operational_proof(
        &op_store_path,
        &req_sess.handle(),
        OpOperationalAction::ConfigMigrate,
        &mig_jit.case_id,
        REL_V2,
        2,
        &mig_digest,
        now_unix_secs(),
    )
    .expect("issue migrate proof 2");
    let valid_mig_auth_2 = mig_auth_dir.join("op-config-migrate-2.json");
    write_json_private(
        &valid_mig_auth_2,
        &MigrateAuth {
            principal_id: seeded_op.requester_principal_id.clone(),
            op_session_id: req_sess.session_id.clone(),
            op_session_secret: req_sess.session_secret.clone(),
            op_case_id: mig_jit.case_id.clone(),
            jit_id: mig_jit.grant_id.clone(),
            approval_id: mig_jit.approval_id.clone(),
            proof_id: mig_proof_2,
            original_request_receipt_id: mig_jit.request_receipt_id.clone(),
            deployment_id: DEPLOYMENT_ID.to_owned(),
            maintenance_db_ref: "env://DEV23_DB_DSN".to_owned(),
            operation_scope: "ConfigMigrate".to_owned(),
        },
    );
    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &[
            "migrate",
            "apply",
            "--release",
            b2.release_dir.to_str().unwrap(),
            "--db-ref-env",
            DB_ENV_NAME,
            "--auth-fd",
            valid_mig_auth_2.to_str().unwrap(),
            "--op-authority-store",
            op_store_path.to_str().unwrap(),
            "--target-schema",
            "2",
            "--sslrootcert",
            ca_cert.to_str().unwrap(),
        ],
        &[(DB_ENV_NAME, &db_dsn)],
    );
    assert_eq!(code, EXIT_OK, "idempotent migrate apply failed: {stderr}");
    let noop = parse_json_stdout(&stdout, "migrate apply no-op");
    assert_eq!(noop["no_op"], true);
    assert_eq!(noop["applied_count"], 0);
    assert_eq!(noop["current_version"], 2);

    println!("DEV23_CRITERION_03=PASS");

    // Apply DEV-10 & DEV-11 isolated schemas AFTER verifying 100% blank install (Criterion 02)
    // and seed real BYOB owner context for B23-04 BootstrapAdmission & WorkerAdmission validation.
    let b23_ctx: Option<B23WorkerContext> = if let (Some(s10), Some(s11)) =
        (schema_10_path.as_deref(), schema_11_path.as_deref())
    {
        let sql10 = fs::read_to_string(s10).expect("read DEV23_SCHEMA_10");
        sqlx::raw_sql(&sql10)
            .execute(&pool)
            .await
            .expect("apply DEV23_SCHEMA_10");
        let sql11 = fs::read_to_string(s11).expect("read DEV23_SCHEMA_11");
        sqlx::raw_sql(&sql11)
            .execute(&pool)
            .await
            .expect("apply DEV23_SCHEMA_11");
        Some(seed_b23_04_worker_context().await)
    } else {
        None
    };

    // =========================================================================
    // CRITERIA 04, 05, 06 (B23-02 + B23-04): Server Modes, All 5 Unified
    //                      Admission Surfaces, Raw Recovery DTO Rejection,
    //                      Sysexits (0/64/69/75/78), Graceful SIGTERM Drain
    // =========================================================================
    let all_addr: SocketAddr = format!("127.0.0.1:{}", allocate_loopback_port())
        .parse()
        .expect("all listen addr");
    let mut serve_all = spawn_serve(
        &core_bin,
        "all",
        &cfg_all_v1_path,
        &b2.release_dir,
        &b2.authorization_path,
        &b2.release_trust_path,
        all_addr,
        &ca_cert,
        &db_dsn,
        Some(&adapter_file),
        None,
        None,
        None,
        Some(&op_store_path),
        Some(DEPLOYMENT_ID),
        b23_ctx.as_ref().map(|_| bootstrap_secrets_dir.as_path()),
        b23_ctx
            .as_ref()
            .and_then(|_| byob_custody_root.as_deref()),
    );
    wait_for_live(&mut serve_all, all_addr, "serve-all");
    thread::sleep(Duration::from_millis(80));

    let (st, ct, body) = raw_http_request(all_addr, "GET", "/health/live", &[], b"");
    assert_eq!(st, 200);
    assert!(ct.starts_with("application/json"));
    let live_v: Value = serde_json::from_slice(&body).expect("live json");
    assert_eq!(live_v["status"], "LIVE");
    assert_eq!(live_v["mode"], "all");
    assert_eq!(live_v["external_effects_enabled"], false);
    assert_eq!(live_v["draining"], false);

    // Surface 2 (ProductIngress): Genesis readiness opens WITHOUT RecoveryReadyAck.
    let (st, ct, body) = raw_http_request(all_addr, "GET", "/health/ready", &[], b"");
    assert_eq!(st, 200);
    assert!(ct.starts_with("application/json"));
    let ready_v: Value = serde_json::from_slice(&body).expect("ready json");
    assert_eq!(ready_v["status"], "READY");
    assert_eq!(ready_v["surface"], "ProductIngress");
    assert_eq!(ready_v["post_cold"], false);
    assert_eq!(ready_v["external_effects_enabled"], false);
    assert_eq!(ready_v["codes"], json!([]));

    // Static assets under /app/ & /app/assets/app.js + missing asset 404 JSON + traversal 400.
    let (st, ct, body) = raw_http_request(all_addr, "GET", "/app/", &[], b"");
    assert_eq!(st, 200);
    assert!(ct.starts_with("text/html"));
    assert!(String::from_utf8_lossy(&body).contains(REL_V2));

    let (st, ct, body) = raw_http_request(all_addr, "GET", "/app/assets/app.js", &[], b"");
    assert_eq!(st, 200);
    assert!(ct.starts_with("application/javascript"));
    assert!(String::from_utf8_lossy(&body).contains(REL_V2));

    let (st, ct, body) = raw_http_request(all_addr, "GET", "/app/assets/missing.js", &[], b"");
    assert_eq!(st, 404);
    assert!(ct.starts_with("application/json"));
    let miss_v: Value = serde_json::from_slice(&body).expect("missing asset json");
    assert_eq!(miss_v["error"], "ASSET_NOT_FOUND");

    let (st, ct, body) = raw_http_request(all_addr, "GET", "/app/../release.json", &[], b"");
    assert_eq!(st, 400);
    assert!(ct.starts_with("application/json"));
    let trav_v: Value = serde_json::from_slice(&body).expect("traversal json");
    assert_eq!(trav_v["error"], "INVALID_ASSET_PATH");

    // Real Dispatcher via POST /v2/contracts/{childID}.
    let echo_payload =
        br#"{"request_id":"req-dev23-1","scope_id":"fixture-tenant-a","input":{"text":"hello-dev23-live"}}"#;

    let (st, ct, body) = raw_http_request(
        all_addr,
        "POST",
        "/v2/contracts/dev09.fixture.echo.v1",
        &[],
        echo_payload,
    );
    assert_eq!(st, 400);
    assert!(ct.starts_with("application/json"));
    let bad_man_v: Value = serde_json::from_slice(&body).expect("bad manifest json");
    assert_eq!(bad_man_v["error"], "UNSUPPORTED_CONTRACT_MANIFEST");

    let (st, ct, body) = raw_http_request(
        all_addr,
        "POST",
        "/v2/contracts/dev09.fixture.echo.v1",
        &[("X-Contract-Manifest", "2")],
        echo_payload,
    );
    assert_eq!(st, 401);
    assert!(ct.starts_with("application/json"));
    let unauth_v: Value = serde_json::from_slice(&body).expect("unauth json");
    assert_eq!(unauth_v["error"], "UNAUTHENTICATED");

    let (st, ct, body) = raw_http_request(
        all_addr,
        "POST",
        "/v2/contracts/dev09.fixture.echo.v1",
        &[
            ("X-Contract-Manifest", "2"),
            ("X-Functional-Session-Token", &adapter_token),
        ],
        echo_payload,
    );
    assert_eq!(st, 200);
    assert!(ct.starts_with("application/json"));
    let echo_v: Value = serde_json::from_slice(&body).expect("echo dispatch json");
    assert_eq!(echo_v["scope_id"], "fixture-tenant-a");
    assert_eq!(echo_v["result"]["echo"], "hello-dev23-live");

    let (st, ct, body) = raw_http_request(
        all_addr,
        "POST",
        "/v2/contracts/dev09.fixture.absent.v1",
        &[
            ("X-Contract-Manifest", "2"),
            ("X-Functional-Session-Token", &adapter_token),
        ],
        echo_payload,
    );
    assert_eq!(st, 404);
    assert!(ct.starts_with("application/json"));
    let absent_v: Value = serde_json::from_slice(&body).expect("absent cmd json");
    assert_eq!(absent_v["error"], "NOT_FOUND");

    // Surface 3 (WorkerAdmission): real durable DEV-16/17 PostgreSQL Inbox/Outbox admission.
    let worker_ctx = b23_ctx
        .as_ref()
        .expect("DEV23_SCHEMA_10/11 and B23-04 worker context required");
    let worker_work_body = worker_ctx.receive_body(23001, "170001", "req-dev23-w1");
    let (st, _, _) = raw_http_request(
        all_addr,
        "POST",
        "/internal/worker/admit",
        &[],
        &worker_work_body,
    );
    assert_eq!(st, 401, "worker admit without session cookie must return 401");

    let (st, ct, body) = raw_http_request(
        all_addr,
        "POST",
        "/internal/worker/admit",
        &[("X-Worker-Session-Cookie", worker_ctx.cookie.as_str())],
        &worker_work_body,
    );
    assert_eq!(st, 200, "durable worker admit must succeed");
    assert!(ct.starts_with("application/json"));
    let work_v: Value = serde_json::from_slice(&body).expect("worker admit json");
    assert_eq!(work_v["surface"], "WorkerAdmission");
    assert_eq!(work_v["disposition"], "ACCEPTED");
    assert_eq!(work_v["effect_status"], "CONFIRMED");
    assert_eq!(work_v["attempt_fence"], 1);
    assert_eq!(work_v["adapter_calls"], 1);
    assert_eq!(work_v["external_effects_enabled"], false);
    assert!(
        !work_v["audit_receipts"]
            .as_array()
            .expect("audit_receipts")
            .is_empty()
    );

    // Repeat exact update_id -> DUPLICATE with zero extra sends.
    let (st, _, body) = raw_http_request(
        all_addr,
        "POST",
        "/internal/worker/admit",
        &[("X-Worker-Session-Cookie", worker_ctx.cookie.as_str())],
        &worker_work_body,
    );
    assert_eq!(st, 200);
    let dup_w: Value = serde_json::from_slice(&body).expect("dup worker json");
    assert_eq!(dup_w["disposition"], "DUPLICATE");
    assert_eq!(dup_w["adapter_calls"], 0);

    // Surface 4 (OpEntry HTTP): verifies active DEV-21 OP_SESSION and rejects missing/revoked sessions.
    let (st, _, _) = raw_http_request(all_addr, "POST", "/v2/op/entry", &[], b"{}");
    assert_eq!(st, 401, "op entry without session must return 401");

    let valid_op_entry_body = serde_json::to_vec(&json!({
        "op_session_id": req_sess.session_id,
        "op_session_secret": req_sess.session_secret,
        "action": "ConfigRead",
    }))
    .expect("serialize op entry body");
    let (st, ct, body) = raw_http_request(
        all_addr,
        "POST",
        "/v2/op/entry",
        &[],
        &valid_op_entry_body,
    );
    assert_eq!(st, 200);
    assert!(ct.starts_with("application/json"));
    let op_ent_v: Value = serde_json::from_slice(&body).expect("op entry json");
    assert_eq!(op_ent_v["status"], "OP_ENTRY_ALLOWED");
    assert_eq!(op_ent_v["surface"], "OpEntry");
    assert_eq!(op_ent_v["deployment_id"], DEPLOYMENT_ID);
    assert_eq!(op_ent_v["external_effects_enabled"], false);

    // Establish and revoke a throwaway OP session -> /v2/op/entry immediately denies (401).
    let throwaway_sess = establish_op_session(
        &op_store_path,
        &seeded_op.requester_roster_id,
        &seeded_op.requester_subject,
        &seeded_op.requester_fingerprint,
        "assert-dev23-revoke-check-1",
        now_unix_secs(),
    )
    .expect("establish throwaway op session");
    let throwaway_body = serde_json::to_vec(&json!({
        "op_session_id": throwaway_sess.session_id,
        "op_session_secret": throwaway_sess.session_secret,
        "action": "ConfigRead",
    }))
    .expect("serialize throwaway op entry");
    let (st, _, _) = raw_http_request(all_addr, "POST", "/v2/op/entry", &[], &throwaway_body);
    assert_eq!(st, 200);
    revoke_op_session(&op_store_path, &throwaway_sess.session_id, now_unix_secs())
        .expect("revoke throwaway op session");
    let (st, _, _) = raw_http_request(all_addr, "POST", "/v2/op/entry", &[], &throwaway_body);
    assert!(
        st == 401 || st == 403,
        "revoked op session must be denied at /v2/op/entry, got {st}"
    );

    // Surface 5 (BootstrapAdmission): real DEV-10 identity bootstrap + fail-closed negatives.
    let (st, _, _) = raw_http_request(all_addr, "POST", "/v2/bootstrap/admit", &[], b"{}");
    assert_eq!(st, 400);
    let (st, _, _) = raw_http_request(
        all_addr,
        "POST",
        "/v2/bootstrap/admit",
        &[],
        br#"{"request_id":"req-dev23-bs-neg","idempotency_key":"idem-dev23-bs-neg","admission_source":"tampered_signature","participant_slot":12}"#,
    );
    assert_eq!(st, 401, "tampered bootstrap signature must fail closed 401");
    let (st, ct, body) = raw_http_request(
        all_addr,
        "POST",
        "/v2/bootstrap/admit",
        &[],
        br#"{"request_id":"req-dev23-bs-1","idempotency_key":"idem-dev23-bs-1","admission_source":"valid","participant_slot":10}"#,
    );
    assert_eq!(st, 200, "real DEV-10 bootstrap admission must return 200");
    assert!(ct.starts_with("application/json"));
    let bs_admit_v: Value = serde_json::from_slice(&body).expect("bootstrap admit json");
    assert_eq!(bs_admit_v["status"], "BOOTSTRAP_CONSUMED");
    assert_eq!(bs_admit_v["surface"], "BootstrapAdmission");
    assert_eq!(bs_admit_v["scope_kind"], "GLOBAL_OWNER");
    assert_eq!(bs_admit_v["purpose"], "BOOTSTRAP_RESTRICTED");
    assert_eq!(bs_admit_v["authority_class"], "BOOTSTRAP");
    assert_eq!(bs_admit_v["tenant_authority_created"], false);
    assert_eq!(bs_admit_v["op_authority_created"], false);
    assert_eq!(bs_admit_v["post_cold"], false);
    assert_eq!(bs_admit_v["external_effects_enabled"], false);
    let (st, _, _) = raw_http_request(
        all_addr,
        "POST",
        "/v2/bootstrap/admit",
        &[],
        br#"{"request_id":"req-dev23-bs-replay","idempotency_key":"idem-dev23-bs-replay","admission_source":"consumed_replay","participant_slot":10}"#,
    );
    assert_eq!(st, 409, "replayed bootstrap admission must fail closed 409");

    // Surface 1 (ProductStartup) + SIGTERM clean graceful drain for `serve --mode all`.
    let all_outcome = stop_serve_with_sigterm(serve_all, "serve-all-sigterm");
    assert_eq!(all_outcome["exit_code"], 0);
    assert_eq!(all_outcome["mode"], "all");
    assert_eq!(all_outcome["external_effects_enabled"], false);
    assert_eq!(all_outcome["startup_readiness"]["ready"], true);
    assert_eq!(all_outcome["startup_readiness"]["surface"], "ProductStartup");
    assert_eq!(all_outcome["startup_readiness"]["post_cold"], false);
    assert!(all_outcome["requests_handled"].as_u64().unwrap_or(0) >= 12);
    assert!(all_outcome["worker_heartbeats"].as_u64().unwrap_or(0) >= 1);

    // `serve --mode ingress` serves HTTP & /v2/, rejects /internal/worker/admit, 0 worker heartbeats.
    let ingress_addr: SocketAddr = format!("127.0.0.1:{}", allocate_loopback_port())
        .parse()
        .expect("ingress listen addr");
    let mut serve_ingress = spawn_serve(
        &core_bin,
        "ingress",
        &cfg_ingress_v1_path,
        &b2.release_dir,
        &b2.authorization_path,
        &b2.release_trust_path,
        ingress_addr,
        &ca_cert,
        &db_dsn,
        Some(&adapter_file),
        None,
        None,
        None,
        Some(&op_store_path),
        Some(DEPLOYMENT_ID),
        Some(&bootstrap_secrets_dir),
        byob_custody_root.as_deref(),
    );
    wait_for_live(&mut serve_ingress, ingress_addr, "serve-ingress");
    let (st, _, _) = raw_http_request(ingress_addr, "GET", "/app/", &[], b"");
    assert_eq!(st, 200);
    let (st, _, body) = raw_http_request(
        ingress_addr,
        "POST",
        "/internal/worker/admit",
        &[("X-Worker-Session-Cookie", worker_ctx.cookie.as_str())],
        &worker_work_body,
    );
    assert_eq!(st, 404);
    let ing_w_v: Value = serde_json::from_slice(&body).expect("ingress worker disabled json");
    assert_eq!(ing_w_v["error"], "WORKER_DISABLED_IN_INGRESS_MODE");
    let ingress_outcome = stop_serve_with_sigterm(serve_ingress, "serve-ingress-sigterm");
    assert_eq!(ingress_outcome["mode"], "ingress");
    assert_eq!(ingress_outcome["worker_heartbeats"], 0);
    assert_eq!(ingress_outcome["external_effects_enabled"], false);

    // `serve --mode worker` rejects /app/ and /v2/*, admits durable inbox/outbox work via /internal/worker/admit.
    let worker_addr: SocketAddr = format!("127.0.0.1:{}", allocate_loopback_port())
        .parse()
        .expect("worker listen addr");
    let mut serve_worker = spawn_serve(
        &core_bin,
        "worker",
        &cfg_worker_v1_path,
        &b2.release_dir,
        &b2.authorization_path,
        &b2.release_trust_path,
        worker_addr,
        &ca_cert,
        &db_dsn,
        None,
        None,
        None,
        None,
        Some(&op_store_path),
        Some(DEPLOYMENT_ID),
        Some(&bootstrap_secrets_dir),
        byob_custody_root.as_deref(),
    );
    wait_for_live(&mut serve_worker, worker_addr, "serve-worker");
    thread::sleep(Duration::from_millis(150));

    let (st, _, body) = raw_http_request(worker_addr, "GET", "/health/ready", &[], b"");
    assert_eq!(st, 200);
    let w_ready: Value = serde_json::from_slice(&body).expect("worker ready json");
    assert_eq!(w_ready["surface"], "WorkerAdmission");

    let (st, ct, body) = raw_http_request(worker_addr, "GET", "/app/", &[], b"");
    assert_eq!(st, 404);
    assert!(ct.starts_with("application/json"));
    let w_app: Value = serde_json::from_slice(&body).expect("worker app denied");
    assert_eq!(w_app["error"], "INGRESS_DISABLED_IN_WORKER_MODE");

    let (st, ct, body) = raw_http_request(
        worker_addr,
        "POST",
        "/v2/contracts/dev09.fixture.echo.v1",
        &[("X-Contract-Manifest", "2")],
        echo_payload,
    );
    assert_eq!(st, 404);
    assert!(ct.starts_with("application/json"));
    let w_v2: Value = serde_json::from_slice(&body).expect("worker v2 denied");
    assert_eq!(w_v2["error"], "INGRESS_DISABLED_IN_WORKER_MODE");

    let worker_mode_body = worker_ctx.receive_body(23002, "170001", "req-dev23-w2");
    let (st, _, body) = raw_http_request(
        worker_addr,
        "POST",
        "/internal/worker/admit",
        &[("X-Worker-Session-Cookie", worker_ctx.cookie.as_str())],
        &worker_mode_body,
    );
    assert_eq!(st, 200);
    let w_admit: Value = serde_json::from_slice(&body).expect("worker mode admit json");
    assert_eq!(w_admit["disposition"], "ACCEPTED");
    assert_eq!(w_admit["effect_status"], "CONFIRMED");
    assert_eq!(w_admit["external_effects_enabled"], false);

    let worker_outcome = stop_serve_with_sigterm(serve_worker, "serve-worker-sigterm");
    assert_eq!(worker_outcome["mode"], "worker");
    assert!(worker_outcome["worker_heartbeats"].as_u64().unwrap_or(0) >= 1);
    assert_eq!(worker_outcome["external_effects_enabled"], false);

    // B23-02 + B23-04 negative live HTTP probe: raw RecoverySnapshot DTO JSON MUST fail closed
    // across ALL 5 admission surfaces!
    let forged_raw_dto_path = trust_dir.join("forged-raw-recovery-snapshot.json");
    write_json_private(&forged_raw_dto_path, &RecoverySnapshot::genesis());
    let forged_addr: SocketAddr = format!("127.0.0.1:{}", allocate_loopback_port())
        .parse()
        .expect("forged dto listen addr");
    let mut serve_forged = spawn_serve(
        &core_bin,
        "all",
        &cfg_all_v1_path,
        &b2.release_dir,
        &b2.authorization_path,
        &b2.release_trust_path,
        forged_addr,
        &ca_cert,
        &db_dsn,
        Some(&adapter_file),
        None,
        Some(&forged_raw_dto_path),
        Some(&recovery_trust_path),
        Some(&op_store_path),
        Some(DEPLOYMENT_ID),
        Some(&bootstrap_secrets_dir),
        byob_custody_root.as_deref(),
    );
    wait_for_live(&mut serve_forged, forged_addr, "serve-forged-dto");
    let (st, _, body) = raw_http_request(forged_addr, "GET", "/health/ready", &[], b"");
    assert_eq!(st, 503, "raw RecoverySnapshot DTO must fail closed 503");
    let fg_v: Value = serde_json::from_slice(&body).expect("forged ready json");
    assert_eq!(fg_v["status"], "NOT_READY");

    let (st, _, _) = raw_http_request(
        forged_addr,
        "POST",
        "/v2/contracts/dev09.fixture.echo.v1",
        &[
            ("X-Contract-Manifest", "2"),
            ("X-Functional-Session-Token", &adapter_token),
        ],
        echo_payload,
    );
    assert_eq!(st, 503, "raw DTO must block ProductIngress 503");

    let (st, _, _) = raw_http_request(
        forged_addr,
        "POST",
        "/v2/op/entry",
        &[],
        &valid_op_entry_body,
    );
    assert_eq!(st, 503, "raw DTO must block OpEntry 503");

    let (st, _, _) = raw_http_request(
        forged_addr,
        "POST",
        "/v2/bootstrap/admit",
        &[],
        br#"{"request_id":"req-dev23-bs-blk","idempotency_key":"idem-dev23-bs-blk","admission_source":"valid","participant_slot":13}"#,
    );
    assert_eq!(st, 503, "raw DTO must block BootstrapAdmission 503");

    let (st, _, _) = raw_http_request(
        forged_addr,
        "POST",
        "/internal/worker/admit",
        &[("X-Worker-Session-Cookie", worker_ctx.cookie.as_str())],
        &worker_work_body,
    );
    assert_eq!(st, 503, "raw DTO must block WorkerAdmission 503");

    let forged_outcome = stop_serve_with_sigterm(serve_forged, "serve-forged-dto-stop");
    assert_eq!(forged_outcome["startup_readiness"]["ready"], false);

    println!("DEV23_CRITERION_04=PASS");
    println!("DEV23_CRITERION_05=PASS");

    // Representative sysexits: 64 (usage), 69 (unavailable DB), 75 (lock contention), 78 (mode mismatch).
    let (code_64, _, _) = run_cli(&core_bin, &["serve", "--unknown-flag", "bad"], &[]);
    assert_eq!(code_64, EXIT_USAGE, "malformed CLI must exit 64");

    let (code_69_env, _, _) = run_cli(
        &core_bin,
        &[
            "serve",
            "--mode",
            "all",
            "--config",
            cfg_all_v1_path.to_str().unwrap(),
            "--release",
            b2.release_dir.to_str().unwrap(),
            "--release-authorization",
            b2.authorization_path.to_str().unwrap(),
            "--release-trust",
            b2.release_trust_path.to_str().unwrap(),
            "--listen",
            "127.0.0.1:18089",
            "--db-ref-env",
            "DEV23_MISSING_DB_ENV_VAR",
        ],
        &[],
    );
    assert_eq!(code_69_env, EXIT_UNAVAILABLE, "missing db env must exit 69");

    let (code_69_conn, _, _) = run_cli(
        &core_bin,
        &[
            "serve",
            "--mode",
            "all",
            "--config",
            cfg_all_v1_path.to_str().unwrap(),
            "--release",
            b2.release_dir.to_str().unwrap(),
            "--release-authorization",
            b2.authorization_path.to_str().unwrap(),
            "--release-trust",
            b2.release_trust_path.to_str().unwrap(),
            "--listen",
            "127.0.0.1:18090",
            "--db-ref-env",
            "DEV23_DEAD_DB_DSN",
        ],
        &[("DEV23_DEAD_DB_DSN", "postgresql://postgres:x@127.0.0.1:1/postgres")],
    );
    assert_eq!(code_69_conn, EXIT_UNAVAILABLE, "unreachable DB must exit 69");

    let lock_test_dir = work_dir.join("lock-test");
    fs::create_dir_all(&lock_test_dir).expect("create lock test dir");
    let test_lock_path = lock_test_dir.join("controller.lock");
    let test_ptr_path = lock_test_dir.join("pointer.json");
    let test_jrn_path = lock_test_dir.join("journal.json");
    {
        let _held_lock = HostControllerLock::acquire(&test_lock_path).expect("acquire test lock");
        let (code_75, _, _) = run_cli(
            &core_bin,
            &[
                "release",
                "status",
                "--journal",
                test_jrn_path.to_str().unwrap(),
                "--pointer",
                test_ptr_path.to_str().unwrap(),
                "--lock",
                test_lock_path.to_str().unwrap(),
            ],
            &[],
        );
        assert_eq!(code_75, EXIT_TEMPFAIL, "lock contention must exit 75");
    }

    let (code_78_mode, _, _) = run_cli(
        &core_bin,
        &[
            "serve",
            "--mode",
            "worker",
            "--config",
            cfg_all_v1_path.to_str().unwrap(),
            "--release",
            b2.release_dir.to_str().unwrap(),
            "--release-authorization",
            b2.authorization_path.to_str().unwrap(),
            "--release-trust",
            b2.release_trust_path.to_str().unwrap(),
            "--listen",
            "127.0.0.1:18091",
            "--db-ref-env",
            DB_ENV_NAME,
            "--sslrootcert",
            ca_cert.to_str().unwrap(),
        ],
        &[(DB_ENV_NAME, &db_dsn)],
    );
    assert_eq!(code_78_mode, EXIT_CONFIG, "CLI/config mode mismatch must exit 78");

    // Unified DOC-P04 readiness checks: clock skew > 2s, draining, and UNKNOWN preservation.
    let skew_inputs = ReadinessInputs {
        config_valid: true,
        cli_mode_matches_config: true,
        release_verified: true,
        secrets_resolved: true,
        db_connected: true,
        schema_compatible: true,
        db_clock_skew_secs: 3,
        draining: false,
        recovery: RecoverySnapshot::genesis(),
        external_effects_enabled: false,
    };
    for verdict in evaluate_all_surfaces(&skew_inputs) {
        assert!(!verdict.ready);
        assert!(verdict.codes.contains(&"CLOCK_UNSAFE".to_owned()));
    }
    let mut drain_inputs = skew_inputs.clone();
    drain_inputs.db_clock_skew_secs = 0;
    drain_inputs.draining = true;
    for verdict in evaluate_all_surfaces(&drain_inputs) {
        assert!(!verdict.ready);
        assert_eq!(verdict.codes, vec!["SHUTTING_DOWN_DRAIN".to_owned()]);
    }
    let coord = ShutdownCoordinator::with_drain_budget(1);
    coord.record_unknown_effect("eff-dev23-drain-unknown-1");
    assert!(!coord.try_start_external_call());
    assert!(coord.try_admit_request());
    assert_eq!(coord.drain_complete(Duration::from_millis(15)), Err(EXIT_TEMPFAIL));
    coord.finish_request();
    assert_eq!(coord.exit_code_after_drain(Duration::from_millis(50)), EXIT_OK);
    assert_eq!(
        coord.unknown_effects(),
        vec!["eff-dev23-drain-unknown-1".to_owned()]
    );

    println!("DEV23_CRITERION_06=PASS");

    // =========================================================================
    // CRITERION 07 (B23-01 + B23-04): Native Config Controller over 0600 Unix
    //              Socket with Real DEV-21 OpAuthorityStore & OpEntry Gate
    // =========================================================================
    let cfg_jit = open_and_approve_deployment_jit(
        &op_store_path,
        &req_sess.handle(),
        &auth_sess.handle(),
        &[
            OpOperationalAction::ConfigRead,
            OpOperationalAction::ConfigApply,
            OpOperationalAction::ConfigActivate,
        ],
        "DEV23_CONFIG_V2_ROLLOUT",
        900,
        now_unix_secs(),
    )
    .expect("open & approve config jit");

    let cfg_ops_dir = work_dir.join("config-native");
    fs::create_dir_all(&cfg_ops_dir).expect("create config-native dir");
    let sock_path = cfg_ops_dir.join("config-native.sock");
    let c07_addr: SocketAddr = format!("127.0.0.1:{}", allocate_loopback_port())
        .parse()
        .expect("c07 listen addr");

    let mut serve_cfg1 = spawn_serve(
        &core_bin,
        "all",
        &cfg_all_v1_path,
        &b2.release_dir,
        &b2.authorization_path,
        &b2.release_trust_path,
        c07_addr,
        &ca_cert,
        &db_dsn,
        Some(&adapter_file),
        Some(&sock_path),
        None,
        None,
        Some(&op_store_path),
        Some(DEPLOYMENT_ID),
        Some(&bootstrap_secrets_dir),
        byob_custody_root.as_deref(),
    );
    wait_for_live(&mut serve_cfg1, c07_addr, "serve-c07-1");
    wait_for_socket(&sock_path);

    let db_now_ts: i64 = sqlx::query_scalar("SELECT EXTRACT(EPOCH FROM now())::BIGINT")
        .fetch_one(&pool)
        .await
        .expect("query db clock");

    // 1. config read (read-only) with --out-fd verifying 0600 output & zero secret leak.
    let read_req_path = cfg_ops_dir.join("req-read.json");
    let read_auth_path = cfg_ops_dir.join("auth-read.json");
    let read_out_path = cfg_ops_dir.join("out-read.json");
    write_json_private(
        &read_req_path,
        &ConfigNativeRequest {
            op: ConfigNativeOp::Read,
            request_id: "req-cfg-read-1".to_owned(),
            target: DEPLOYMENT_ID.to_owned(),
            parent_version: 1,
            candidate_version: None,
            candidate_config: None,
            candidate_digest: None,
            apply_receipt_id: None,
            force_restart: None,
        },
    );
    write_json_private(
        &read_auth_path,
        &make_op_config_auth(
            "OP_SESSION",
            &seeded_op,
            &req_sess,
            &cfg_jit,
            "Read",
            1,
            "",
            "",
            &cfg_jit.request_receipt_id,
            db_now_ts,
        ),
    );
    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &[
            "config",
            "read",
            "--socket",
            sock_path.to_str().unwrap(),
            "--request-fd",
            read_req_path.to_str().unwrap(),
            "--auth-fd",
            read_auth_path.to_str().unwrap(),
            "--out-fd",
            read_out_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_OK, "config read failed: {stderr}");
    let read_v = parse_json_stdout(&stdout, "config read");
    assert_eq!(read_v["active_version"], 1);
    assert_eq!(read_v["mutated"], false);
    let out_raw = fs::read_to_string(&read_out_path).expect("read out-fd file");
    assert!(!out_raw.contains(&req_sess.session_secret));
    assert!(!out_raw.contains(&cfg_jit.grant_id));
    assert!(!out_raw.contains(&cfg_jit.approval_id));
    assert_eq!(
        fs::symlink_metadata(&read_out_path)
            .expect("stat out-fd")
            .permissions()
            .mode()
            & 0o777,
        0o600
    );

    // 2. config propose with static change (max_attempts 5 -> 6, config_version 1 -> 2).
    let cfg_all_v2_val = make_static_config_json(DEPLOYMENT_ID, 2, "all", 6);
    let (_v2_canon, v2_digest) =
        canonicalize_config_json(&cfg_all_v2_val).expect("canonicalize v2 config");

    let prop_req_path = cfg_ops_dir.join("req-propose.json");
    let prop_auth_path = cfg_ops_dir.join("auth-propose.json");
    write_json_private(
        &prop_req_path,
        &ConfigNativeRequest {
            op: ConfigNativeOp::Propose,
            request_id: "req-cfg-propose-1".to_owned(),
            target: DEPLOYMENT_ID.to_owned(),
            parent_version: 1,
            candidate_version: Some(2),
            candidate_config: Some(cfg_all_v2_val.clone()),
            candidate_digest: Some(v2_digest.clone()),
            apply_receipt_id: None,
            force_restart: None,
        },
    );
    write_json_private(
        &prop_auth_path,
        &make_op_config_auth(
            "OP_SESSION",
            &seeded_op,
            &req_sess,
            &cfg_jit,
            "Propose",
            1,
            &v2_digest,
            "",
            &cfg_jit.request_receipt_id,
            db_now_ts,
        ),
    );
    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &[
            "config",
            "propose",
            "--socket",
            sock_path.to_str().unwrap(),
            "--request-fd",
            prop_req_path.to_str().unwrap(),
            "--auth-fd",
            prop_auth_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_OK, "config propose failed: {stderr}");
    let prop_v = parse_json_stdout(&stdout, "config propose");
    assert_eq!(prop_v["active_version"], 1);
    assert_eq!(prop_v["candidate_version"], 2);
    assert_eq!(prop_v["candidate_state"], "VALIDATED");
    assert_eq!(prop_v["restart_required"], true);
    assert_eq!(prop_v["mutated"], false);

    // Issue genuine single-use ConfigApply proof.
    let apply_proof_id = issue_operational_proof(
        &op_store_path,
        &req_sess.handle(),
        OpOperationalAction::ConfigApply,
        &cfg_jit.case_id,
        DEPLOYMENT_ID,
        1,
        &v2_digest,
        now_unix_secs(),
    )
    .expect("issue config apply proof");

    let apply_req_path = cfg_ops_dir.join("req-apply.json");
    write_json_private(
        &apply_req_path,
        &ConfigNativeRequest {
            op: ConfigNativeOp::Apply,
            request_id: "req-cfg-apply-1".to_owned(),
            target: DEPLOYMENT_ID.to_owned(),
            parent_version: 1,
            candidate_version: Some(2),
            candidate_config: Some(cfg_all_v2_val.clone()),
            candidate_digest: Some(v2_digest.clone()),
            apply_receipt_id: None,
            force_restart: None,
        },
    );
    let apply_auth_path = cfg_ops_dir.join("auth-apply-op.json");
    let valid_apply_env = make_op_config_auth(
        "OP_SESSION",
        &seeded_op,
        &req_sess,
        &cfg_jit,
        "Apply",
        1,
        &v2_digest,
        &apply_proof_id,
        &cfg_jit.request_receipt_id,
        db_now_ts,
    );
    write_json_private(&apply_auth_path, &valid_apply_env);

    // 3. B23-01 negative checks on config apply:
    // (a) Direct-DB mode without --op-authority-store fails closed (exit 69).
    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "config",
            "apply",
            "--db-ref-env",
            DB_ENV_NAME,
            "--sslrootcert",
            ca_cert.to_str().unwrap(),
            "--request-fd",
            apply_req_path.to_str().unwrap(),
            "--auth-fd",
            apply_auth_path.to_str().unwrap(),
        ],
        &[(DB_ENV_NAME, &db_dsn)],
    );
    assert_eq!(
        code, EXIT_UNAVAILABLE,
        "direct-DB config apply without --op-authority-store must exit 69"
    );

    // (b) TENANT_SESSION denied (exit 78).
    let mut tenant_env = valid_apply_env.clone();
    tenant_env.auth_kind = "TENANT_SESSION".to_owned();
    let tenant_auth_path = cfg_ops_dir.join("auth-apply-tenant.json");
    write_json_private(&tenant_auth_path, &tenant_env);
    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "config",
            "apply",
            "--socket",
            sock_path.to_str().unwrap(),
            "--request-fd",
            apply_req_path.to_str().unwrap(),
            "--auth-fd",
            tenant_auth_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_CONFIG, "TENANT_SESSION config apply must exit 78");

    // (c) 0644 auth file permissions denied (exit 78).
    let open_perm_auth = cfg_ops_dir.join("auth-apply-0644.json");
    write_json_private(&open_perm_auth, &valid_apply_env);
    fs::set_permissions(&open_perm_auth, fs::Permissions::from_mode(0o644)).expect("chmod 0644");
    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "config",
            "apply",
            "--socket",
            sock_path.to_str().unwrap(),
            "--request-fd",
            apply_req_path.to_str().unwrap(),
            "--auth-fd",
            open_perm_auth.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_CONFIG, "0644 auth file must exit 78");

    // (d) Nonexistent/wrong-secret OP_SESSION denied (exit 78).
    let mut bad_sess_env = valid_apply_env.clone();
    bad_sess_env.op_session_secret = "forged-wrong-secret-0000".to_owned();
    let bad_sess_path = cfg_ops_dir.join("auth-apply-bad-sess.json");
    write_json_private(&bad_sess_path, &bad_sess_env);
    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "config",
            "apply",
            "--socket",
            sock_path.to_str().unwrap(),
            "--request-fd",
            apply_req_path.to_str().unwrap(),
            "--auth-fd",
            bad_sess_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_CONFIG, "forged OP_SESSION secret must exit 78");

    // (e) Self-approval denied (exit 78).
    let mut self_appr_env = valid_apply_env.clone();
    self_appr_env.approver_principal_id = Some(seeded_op.requester_principal_id.clone());
    let self_appr_path = cfg_ops_dir.join("auth-apply-self-appr.json");
    write_json_private(&self_appr_path, &self_appr_env);
    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "config",
            "apply",
            "--socket",
            sock_path.to_str().unwrap(),
            "--request-fd",
            apply_req_path.to_str().unwrap(),
            "--auth-fd",
            self_appr_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_CONFIG, "self-approval must exit 78");

    // (f) Revoked JIT grant denied (exit 78).
    let cfg_jit_rev = open_and_approve_deployment_jit(
        &op_store_path,
        &req_sess.handle(),
        &auth_sess.handle(),
        &[OpOperationalAction::ConfigApply],
        "DEV23_CFG_REVOKED_JIT",
        900,
        now_unix_secs(),
    )
    .expect("open throwaway config jit");
    let cfg_proof_rev = issue_operational_proof(
        &op_store_path,
        &req_sess.handle(),
        OpOperationalAction::ConfigApply,
        &cfg_jit_rev.case_id,
        DEPLOYMENT_ID,
        1,
        &v2_digest,
        now_unix_secs(),
    )
    .expect("issue throwaway config apply proof");
    revoke_op_grant(
        &op_store_path,
        &auth_sess.handle(),
        &cfg_jit_rev.grant_id,
        now_unix_secs(),
    )
    .expect("revoke throwaway config jit");
    let rev_cfg_auth = cfg_ops_dir.join("auth-apply-revoked-jit.json");
    write_json_private(
        &rev_cfg_auth,
        &make_op_config_auth(
            "OP_SESSION",
            &seeded_op,
            &req_sess,
            &cfg_jit_rev,
            "Apply",
            1,
            &v2_digest,
            &cfg_proof_rev,
            &cfg_jit_rev.request_receipt_id,
            db_now_ts,
        ),
    );
    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "config",
            "apply",
            "--socket",
            sock_path.to_str().unwrap(),
            "--request-fd",
            apply_req_path.to_str().unwrap(),
            "--auth-fd",
            rev_cfg_auth.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_CONFIG, "revoked JIT config apply must exit 78");

    // 4. Positive: OP Apply creates PENDING_RESTART v2 without mutating active_config(1) and consumes apply_proof_id.
    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &[
            "config",
            "apply",
            "--socket",
            sock_path.to_str().unwrap(),
            "--request-fd",
            apply_req_path.to_str().unwrap(),
            "--auth-fd",
            apply_auth_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_OK, "config apply failed: {stderr}");
    let apply_v = parse_json_stdout(&stdout, "config apply");
    assert_eq!(apply_v["active_version"], 1);
    assert_eq!(apply_v["pending_version"], 2);
    assert_eq!(apply_v["candidate_state"], "PENDING_RESTART");
    assert_eq!(apply_v["restart_required"], true);
    assert_eq!(apply_v["mutated"], true);

    // 5. Restart server and prove startup NEVER auto-activates PENDING_RESTART.
    let _ = stop_serve_with_sigterm(serve_cfg1, "serve-c07-1-stop");

    let c07_addr_2: SocketAddr = format!("127.0.0.1:{}", allocate_loopback_port())
        .parse()
        .expect("c07 restart addr");
    let mut serve_cfg2 = spawn_serve(
        &core_bin,
        "all",
        &cfg_all_v1_path,
        &b2.release_dir,
        &b2.authorization_path,
        &b2.release_trust_path,
        c07_addr_2,
        &ca_cert,
        &db_dsn,
        Some(&adapter_file),
        Some(&sock_path),
        None,
        None,
        Some(&op_store_path),
        Some(DEPLOYMENT_ID),
        Some(&bootstrap_secrets_dir),
        byob_custody_root.as_deref(),
    );
    wait_for_live(&mut serve_cfg2, c07_addr_2, "serve-c07-2");
    wait_for_socket(&sock_path);

    let db_now_ts_2: i64 = sqlx::query_scalar("SELECT EXTRACT(EPOCH FROM now())::BIGINT")
        .fetch_one(&pool)
        .await
        .expect("query db clock 2");

    let active_after_restart: i64 =
        sqlx::query_scalar("SELECT version FROM active_config WHERE singleton = TRUE")
            .fetch_one(&pool)
            .await
            .expect("query active_config after restart");
    assert_eq!(
        active_after_restart, 1,
        "startup MUST NOT auto-activate PENDING_RESTART"
    );

    let status_req_path = cfg_ops_dir.join("req-status.json");
    let status_auth_path = cfg_ops_dir.join("auth-status.json");
    write_json_private(
        &status_req_path,
        &ConfigNativeRequest {
            op: ConfigNativeOp::Status,
            request_id: "req-cfg-status-1".to_owned(),
            target: DEPLOYMENT_ID.to_owned(),
            parent_version: 1,
            candidate_version: None,
            candidate_config: None,
            candidate_digest: None,
            apply_receipt_id: None,
            force_restart: None,
        },
    );
    write_json_private(
        &status_auth_path,
        &make_op_config_auth(
            "OP_SESSION",
            &seeded_op,
            &req_sess,
            &cfg_jit,
            "Status",
            1,
            "",
            "",
            &cfg_jit.request_receipt_id,
            db_now_ts_2,
        ),
    );
    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &[
            "config",
            "status",
            "--socket",
            sock_path.to_str().unwrap(),
            "--request-fd",
            status_req_path.to_str().unwrap(),
            "--auth-fd",
            status_auth_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_OK, "config status failed: {stderr}");
    let status_v = parse_json_stdout(&stdout, "config status");
    assert_eq!(status_v["active_version"], 1);
    assert_eq!(status_v["pending_version"], 2);
    assert_eq!(status_v["candidate_state"], "PENDING_RESTART");

    // 6. Negative Activate checks: reused Apply receipt AND reused consumed OpProof both fail closed (78).
    let act_req_path = cfg_ops_dir.join("req-activate.json");
    write_json_private(
        &act_req_path,
        &ConfigNativeRequest {
            op: ConfigNativeOp::Activate,
            request_id: "req-cfg-activate-1".to_owned(),
            target: DEPLOYMENT_ID.to_owned(),
            parent_version: 1,
            candidate_version: Some(2),
            candidate_config: None,
            candidate_digest: Some(v2_digest.clone()),
            apply_receipt_id: Some(cfg_jit.request_receipt_id.clone()),
            force_restart: None,
        },
    );

    let act_proof_id = issue_operational_proof(
        &op_store_path,
        &req_sess.handle(),
        OpOperationalAction::ConfigActivate,
        &cfg_jit.case_id,
        DEPLOYMENT_ID,
        1,
        &v2_digest,
        now_unix_secs(),
    )
    .expect("issue config activate proof");

    let act_reused_rcpt_auth = cfg_ops_dir.join("auth-activate-reused-rcpt.json");
    write_json_private(
        &act_reused_rcpt_auth,
        &make_op_config_auth(
            "OP_SESSION",
            &seeded_op,
            &req_sess,
            &cfg_jit,
            "Activate",
            1,
            &v2_digest,
            &act_proof_id,
            &cfg_jit.request_receipt_id,
            db_now_ts_2,
        ),
    );
    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "config",
            "activate",
            "--socket",
            sock_path.to_str().unwrap(),
            "--request-fd",
            act_req_path.to_str().unwrap(),
            "--auth-fd",
            act_reused_rcpt_auth.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_CONFIG, "activate reusing apply receipt must exit 78");

    let act_reused_proof_auth = cfg_ops_dir.join("auth-activate-reused-proof.json");
    write_json_private(
        &act_reused_proof_auth,
        &make_op_config_auth(
            "OP_SESSION",
            &seeded_op,
            &req_sess,
            &cfg_jit,
            "Activate",
            1,
            &v2_digest,
            &apply_proof_id,
            &cfg_jit.decision_receipt_id,
            db_now_ts_2,
        ),
    );
    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "config",
            "activate",
            "--socket",
            sock_path.to_str().unwrap(),
            "--request-fd",
            act_req_path.to_str().unwrap(),
            "--auth-fd",
            act_reused_proof_auth.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_CONFIG, "activate reusing consumed OpProof must exit 78");

    // 7. Positive: Activate with fresh OpProof + distinct decision_receipt_id promotes v2 -> ACTIVE.
    let act_fresh_auth = cfg_ops_dir.join("auth-activate-fresh.json");
    write_json_private(
        &act_fresh_auth,
        &make_op_config_auth(
            "OP_SESSION",
            &seeded_op,
            &req_sess,
            &cfg_jit,
            "Activate",
            1,
            &v2_digest,
            &act_proof_id,
            &cfg_jit.decision_receipt_id,
            db_now_ts_2,
        ),
    );
    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &[
            "config",
            "activate",
            "--socket",
            sock_path.to_str().unwrap(),
            "--request-fd",
            act_req_path.to_str().unwrap(),
            "--auth-fd",
            act_fresh_auth.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_OK, "config activate failed: {stderr}");
    let act_v = parse_json_stdout(&stdout, "config activate");
    assert_eq!(act_v["active_version"], 2);
    assert!(act_v["pending_version"].is_null());
    assert_eq!(act_v["candidate_state"], "ACTIVE");
    assert_eq!(act_v["mutated"], true);

    let active_after_promote: i64 =
        sqlx::query_scalar("SELECT version FROM active_config WHERE singleton = TRUE")
            .fetch_one(&pool)
            .await
            .expect("query promoted active_config");
    assert_eq!(active_after_promote, 2);

    let _ = stop_serve_with_sigterm(serve_cfg2, "serve-c07-2-stop");

    println!("DEV23_CRITERION_07=PASS");

    // =========================================================================
    // CRITERION 08 (B23-03): Host Release Switch Controller with Real DEV-21 OP
    //              Authority, Mid-Switch JIT Revocation, OS Clock Expiry,
    //              Compatible/Incompatible Rollback, UNKNOWN Crash Block
    // =========================================================================
    let rel_state_dir = work_dir.join("release-switch");
    fs::create_dir_all(&rel_state_dir).expect("create release-switch dir");
    let pointer_path = rel_state_dir.join("host-pointer.json");
    let lock_path = rel_state_dir.join("controller.lock");

    let v1_summary = verify_release_bundle(
        &b1.release_dir,
        &b1.authorization_path,
        &b1.release_trust_path,
        &now_utc,
    )
    .expect("verify v1 summary");
    let v2_summary = verify_release_bundle(
        &b2.release_dir,
        &b2.authorization_path,
        &b2.release_trust_path,
        &now_utc,
    )
    .expect("verify v2 summary");

    let seeded_ptr = seed_initial_host_pointer(
        &releases_root,
        &pointer_path,
        &lock_path,
        REL_V1,
        &v1_summary,
        &now_utc,
    )
    .expect("seed initial host pointer");
    assert_eq!(seeded_ptr.generation, 1);
    assert_eq!(seeded_ptr.release_id, REL_V1);

    let rel_jit = open_and_approve_deployment_jit(
        &op_store_path,
        &req_sess.handle(),
        &auth_sess.handle(),
        &[OpOperationalAction::ReleaseSwitch],
        "DEV23_RELEASE_SWITCH",
        900,
        now_unix_secs(),
    )
    .expect("open & approve release switch jit");

    // B23-03 negative: expired proof against real OS SystemTime rejected even with forged valid now_utc!
    let old_ts = now_unix_secs() - 300;
    let old_req_sess = establish_op_session(
        &op_store_path,
        &seeded_op.requester_roster_id,
        &seeded_op.requester_subject,
        &seeded_op.requester_fingerprint,
        "assert-dev23-old-req",
        old_ts,
    )
    .expect("establish old requester session");
    let old_auth_sess = establish_op_session(
        &op_store_path,
        &seeded_op.authorizer_roster_id,
        &seeded_op.authorizer_subject,
        &seeded_op.authorizer_fingerprint,
        "assert-dev23-old-auth",
        old_ts,
    )
    .expect("establish old authorizer session");
    let old_rel_jit = open_and_approve_deployment_jit(
        &op_store_path,
        &old_req_sess.handle(),
        &old_auth_sess.handle(),
        &[OpOperationalAction::ReleaseSwitch],
        "DEV23_EXPIRED_PROOF_CHECK",
        900,
        old_ts,
    )
    .expect("open old release jit");
    let expired_proof = issue_operational_proof(
        &op_store_path,
        &old_req_sess.handle(),
        OpOperationalAction::ReleaseSwitch,
        &old_rel_jit.case_id,
        REL_V2,
        2,
        &v2_summary.release_manifest_sha256,
        old_ts,
    )
    .expect("issue expired proof at old_ts");
    let jrn_expired = rel_state_dir.join("journal-expired.json");
    let auth_expired_path = rel_state_dir.join("auth-expired.json");
    write_json_private(
        &auth_expired_path,
        &make_release_switch_auth(
            &seeded_op,
            &old_req_sess,
            &old_rel_jit,
            &expired_proof,
            REL_V2,
            "op-dev23-expired",
            Some(format_unix_utc(old_ts + 10)),
            Some(format_unix_utc(now_unix_secs() + 600)),
        ),
    );
    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "release",
            "switch",
            "--action",
            "prepare",
            "--releases-root",
            releases_root.to_str().unwrap(),
            "--pointer",
            pointer_path.to_str().unwrap(),
            "--journal",
            jrn_expired.to_str().unwrap(),
            "--lock",
            lock_path.to_str().unwrap(),
            "--target-release",
            REL_V2,
            "--current-schema",
            "2",
            "--auth-fd",
            auth_expired_path.to_str().unwrap(),
            "--op-authority-store",
            op_store_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(
        code, EXIT_CONFIG,
        "expired OP proof against OS clock must exit 78 despite forged now_utc"
    );

    // 1. Upgrade v1 -> v2 (schema 2): missing --op-authority-store fails (78), valid prepare -> execute -> CONFIRMED.
    let proof_up_v2 = issue_operational_proof(
        &op_store_path,
        &req_sess.handle(),
        OpOperationalAction::ReleaseSwitch,
        &rel_jit.case_id,
        REL_V2,
        2,
        &v2_summary.release_manifest_sha256,
        now_unix_secs(),
    )
    .expect("issue proof upgrade v2");
    let jrn_up = rel_state_dir.join("journal-upgrade.json");
    let auth_up_path = rel_state_dir.join("auth-upgrade.json");
    write_json_private(
        &auth_up_path,
        &make_release_switch_auth(
            &seeded_op,
            &req_sess,
            &rel_jit,
            &proof_up_v2,
            REL_V2,
            "op-dev23-up-v2",
            None,
            None,
        ),
    );
    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "release",
            "switch",
            "--action",
            "prepare",
            "--releases-root",
            releases_root.to_str().unwrap(),
            "--pointer",
            pointer_path.to_str().unwrap(),
            "--journal",
            jrn_up.to_str().unwrap(),
            "--lock",
            lock_path.to_str().unwrap(),
            "--target-release",
            REL_V2,
            "--current-schema",
            "2",
            "--auth-fd",
            auth_up_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_CONFIG, "release switch without op-authority-store must exit 78");

    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &[
            "release",
            "switch",
            "--action",
            "prepare",
            "--releases-root",
            releases_root.to_str().unwrap(),
            "--pointer",
            pointer_path.to_str().unwrap(),
            "--journal",
            jrn_up.to_str().unwrap(),
            "--lock",
            lock_path.to_str().unwrap(),
            "--target-release",
            REL_V2,
            "--current-schema",
            "2",
            "--auth-fd",
            auth_up_path.to_str().unwrap(),
            "--op-authority-store",
            op_store_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_OK, "release prepare v2 failed: {stderr}");
    let prep_up = parse_json_stdout(&stdout, "release prepare v2");
    assert_eq!(prep_up["state"], "PREPARED");
    assert_eq!(prep_up["outcome"], "NOT_SWITCHED");
    assert_eq!(prep_up["is_rollback"], false);

    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &[
            "release",
            "switch",
            "--action",
            "execute",
            "--releases-root",
            releases_root.to_str().unwrap(),
            "--pointer",
            pointer_path.to_str().unwrap(),
            "--journal",
            jrn_up.to_str().unwrap(),
            "--lock",
            lock_path.to_str().unwrap(),
            "--target-release",
            REL_V2,
            "--current-schema",
            "2",
            "--auth-fd",
            auth_up_path.to_str().unwrap(),
            "--op-authority-store",
            op_store_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_OK, "release execute v2 failed: {stderr}");
    let exec_up = parse_json_stdout(&stdout, "release execute v2");
    assert_eq!(exec_up["outcome"], "CONFIRMED");
    assert_eq!(exec_up["pointer_generation"], 2);
    assert_eq!(exec_up["active_release_id"], REL_V2);

    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &[
            "release",
            "status",
            "--journal",
            jrn_up.to_str().unwrap(),
            "--pointer",
            pointer_path.to_str().unwrap(),
            "--lock",
            lock_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_OK, "release status v2 failed: {stderr}");
    let st_up = parse_json_stdout(&stdout, "release status v2");
    assert_eq!(st_up["outcome"], "CONFIRMED");
    assert_eq!(st_up["pointer"]["release_id"], REL_V2);

    // 2. Compatible rollback v2 -> v1 (schema 2): CONFIRMED, pointer gen 3.
    let proof_rb_v1 = issue_operational_proof(
        &op_store_path,
        &req_sess.handle(),
        OpOperationalAction::ReleaseSwitch,
        &rel_jit.case_id,
        REL_V1,
        2,
        &v1_summary.release_manifest_sha256,
        now_unix_secs(),
    )
    .expect("issue proof rollback v1");
    let jrn_rb = rel_state_dir.join("journal-rollback.json");
    let auth_rb_path = rel_state_dir.join("auth-rollback.json");
    write_json_private(
        &auth_rb_path,
        &make_release_switch_auth(
            &seeded_op,
            &req_sess,
            &rel_jit,
            &proof_rb_v1,
            REL_V1,
            "op-dev23-rb-v1",
            None,
            None,
        ),
    );
    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &[
            "release",
            "switch",
            "--action",
            "prepare",
            "--releases-root",
            releases_root.to_str().unwrap(),
            "--pointer",
            pointer_path.to_str().unwrap(),
            "--journal",
            jrn_rb.to_str().unwrap(),
            "--lock",
            lock_path.to_str().unwrap(),
            "--target-release",
            REL_V1,
            "--current-schema",
            "2",
            "--auth-fd",
            auth_rb_path.to_str().unwrap(),
            "--op-authority-store",
            op_store_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_OK, "compatible rollback prepare failed: {stderr}");
    assert_eq!(parse_json_stdout(&stdout, "rb prepare")["is_rollback"], true);

    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &[
            "release",
            "switch",
            "--action",
            "execute",
            "--releases-root",
            releases_root.to_str().unwrap(),
            "--pointer",
            pointer_path.to_str().unwrap(),
            "--journal",
            jrn_rb.to_str().unwrap(),
            "--lock",
            lock_path.to_str().unwrap(),
            "--target-release",
            REL_V1,
            "--current-schema",
            "2",
            "--auth-fd",
            auth_rb_path.to_str().unwrap(),
            "--op-authority-store",
            op_store_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_OK, "compatible rollback execute failed: {stderr}");
    let exec_rb = parse_json_stdout(&stdout, "rb execute");
    assert_eq!(exec_rb["outcome"], "CONFIRMED");
    assert_eq!(exec_rb["pointer_generation"], 3);
    assert_eq!(exec_rb["active_release_id"], REL_V1);
    assert_eq!(exec_rb["is_rollback"], true);

    // 3. B23-03 negative: revoking JIT between `prepare` and `execute` blocks `execute` (78), pointer stays REL_V1 gen 3!
    let rel_jit_midrev = open_and_approve_deployment_jit(
        &op_store_path,
        &req_sess.handle(),
        &auth_sess.handle(),
        &[OpOperationalAction::ReleaseSwitch],
        "DEV23_MID_SWITCH_REVOKE",
        900,
        now_unix_secs(),
    )
    .expect("open midrev jit");
    let proof_midrev = issue_operational_proof(
        &op_store_path,
        &req_sess.handle(),
        OpOperationalAction::ReleaseSwitch,
        &rel_jit_midrev.case_id,
        REL_V2,
        2,
        &v2_summary.release_manifest_sha256,
        now_unix_secs(),
    )
    .expect("issue midrev proof");
    let jrn_midrev = rel_state_dir.join("journal-midrev.json");
    let auth_midrev_path = rel_state_dir.join("auth-midrev.json");
    write_json_private(
        &auth_midrev_path,
        &make_release_switch_auth(
            &seeded_op,
            &req_sess,
            &rel_jit_midrev,
            &proof_midrev,
            REL_V2,
            "op-dev23-midrev",
            None,
            None,
        ),
    );
    let (code, _, stderr) = run_cli(
        &core_bin,
        &[
            "release",
            "switch",
            "--action",
            "prepare",
            "--releases-root",
            releases_root.to_str().unwrap(),
            "--pointer",
            pointer_path.to_str().unwrap(),
            "--journal",
            jrn_midrev.to_str().unwrap(),
            "--lock",
            lock_path.to_str().unwrap(),
            "--target-release",
            REL_V2,
            "--current-schema",
            "2",
            "--auth-fd",
            auth_midrev_path.to_str().unwrap(),
            "--op-authority-store",
            op_store_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_OK, "midrev prepare failed: {stderr}");

    revoke_op_grant(
        &op_store_path,
        &auth_sess.handle(),
        &rel_jit_midrev.grant_id,
        now_unix_secs(),
    )
    .expect("revoke midrev jit before execute");

    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "release",
            "switch",
            "--action",
            "execute",
            "--releases-root",
            releases_root.to_str().unwrap(),
            "--pointer",
            pointer_path.to_str().unwrap(),
            "--journal",
            jrn_midrev.to_str().unwrap(),
            "--lock",
            lock_path.to_str().unwrap(),
            "--target-release",
            REL_V2,
            "--current-schema",
            "2",
            "--auth-fd",
            auth_midrev_path.to_str().unwrap(),
            "--op-authority-store",
            op_store_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_CONFIG, "mid-switch JIT revocation must block execute (78)");

    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &[
            "release",
            "status",
            "--journal",
            jrn_midrev.to_str().unwrap(),
            "--pointer",
            pointer_path.to_str().unwrap(),
            "--lock",
            lock_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_OK, "status after midrev failed: {stderr}");
    let st_midrev = parse_json_stdout(&stdout, "status midrev");
    assert_eq!(st_midrev["pointer"]["release_id"], REL_V1);
    assert_eq!(st_midrev["pointer"]["generation"], 3);

    // Move back to v2 (gen 4) cleanly before incompatible rollback & crash tests.
    let proof_up2 = issue_operational_proof(
        &op_store_path,
        &req_sess.handle(),
        OpOperationalAction::ReleaseSwitch,
        &rel_jit.case_id,
        REL_V2,
        2,
        &v2_summary.release_manifest_sha256,
        now_unix_secs(),
    )
    .expect("issue proof re-upgrade v2");
    let jrn_up2 = rel_state_dir.join("journal-upgrade-2.json");
    let auth_up2_path = rel_state_dir.join("auth-upgrade-2.json");
    write_json_private(
        &auth_up2_path,
        &make_release_switch_auth(
            &seeded_op,
            &req_sess,
            &rel_jit,
            &proof_up2,
            REL_V2,
            "op-dev23-up2-v2",
            None,
            None,
        ),
    );
    let (code, _, stderr) = run_cli(
        &core_bin,
        &[
            "release",
            "switch",
            "--action",
            "prepare",
            "--releases-root",
            releases_root.to_str().unwrap(),
            "--pointer",
            pointer_path.to_str().unwrap(),
            "--journal",
            jrn_up2.to_str().unwrap(),
            "--lock",
            lock_path.to_str().unwrap(),
            "--target-release",
            REL_V2,
            "--current-schema",
            "2",
            "--auth-fd",
            auth_up2_path.to_str().unwrap(),
            "--op-authority-store",
            op_store_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_OK, "re-upgrade prepare failed: {stderr}");
    let (code, _, stderr) = run_cli(
        &core_bin,
        &[
            "release",
            "switch",
            "--action",
            "execute",
            "--releases-root",
            releases_root.to_str().unwrap(),
            "--pointer",
            pointer_path.to_str().unwrap(),
            "--journal",
            jrn_up2.to_str().unwrap(),
            "--lock",
            lock_path.to_str().unwrap(),
            "--target-release",
            REL_V2,
            "--current-schema",
            "2",
            "--auth-fd",
            auth_up2_path.to_str().unwrap(),
            "--op-authority-store",
            op_store_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_OK, "re-upgrade execute failed: {stderr}");

    // 4. Incompatible rollback (schema 3 -> v1 max 2) fails closed (exit 78), pointer untouched.
    let proof_unsafe = issue_operational_proof(
        &op_store_path,
        &req_sess.handle(),
        OpOperationalAction::ReleaseSwitch,
        &rel_jit.case_id,
        REL_V1,
        3,
        &v1_summary.release_manifest_sha256,
        now_unix_secs(),
    )
    .expect("issue proof unsafe rb");
    let jrn_unsafe = rel_state_dir.join("journal-unsafe-rb.json");
    let auth_unsafe_path = rel_state_dir.join("auth-unsafe-rb.json");
    write_json_private(
        &auth_unsafe_path,
        &make_release_switch_auth(
            &seeded_op,
            &req_sess,
            &rel_jit,
            &proof_unsafe,
            REL_V1,
            "op-dev23-unsafe-rb",
            None,
            None,
        ),
    );
    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "release",
            "switch",
            "--action",
            "prepare",
            "--releases-root",
            releases_root.to_str().unwrap(),
            "--pointer",
            pointer_path.to_str().unwrap(),
            "--journal",
            jrn_unsafe.to_str().unwrap(),
            "--lock",
            lock_path.to_str().unwrap(),
            "--target-release",
            REL_V1,
            "--current-schema",
            "3",
            "--auth-fd",
            auth_unsafe_path.to_str().unwrap(),
            "--op-authority-store",
            op_store_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_CONFIG, "incompatible rollback must exit 78");

    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &[
            "release",
            "status",
            "--journal",
            jrn_unsafe.to_str().unwrap(),
            "--pointer",
            pointer_path.to_str().unwrap(),
            "--lock",
            lock_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_OK, "status after unsafe rb failed: {stderr}");
    let st_unsafe = parse_json_stdout(&stdout, "status unsafe rb");
    assert_eq!(st_unsafe["outcome"], "ABORTED");
    assert_eq!(st_unsafe["admission_closed_on_unsafe_rollback"], true);
    assert_eq!(st_unsafe["pointer"]["release_id"], REL_V2);
    assert_eq!(st_unsafe["pointer"]["generation"], 4);

    // 5. Simulated post-intent crash leaves UNKNOWN journal blocking repeat execute; pointer untouched.
    let proof_crash = issue_operational_proof(
        &op_store_path,
        &req_sess.handle(),
        OpOperationalAction::ReleaseSwitch,
        &rel_jit.case_id,
        REL_V1,
        2,
        &v1_summary.release_manifest_sha256,
        now_unix_secs(),
    )
    .expect("issue proof crash");
    let jrn_crash = rel_state_dir.join("journal-crash.json");
    let auth_crash_path = rel_state_dir.join("auth-crash.json");
    write_json_private(
        &auth_crash_path,
        &make_release_switch_auth(
            &seeded_op,
            &req_sess,
            &rel_jit,
            &proof_crash,
            REL_V1,
            "op-dev23-crash",
            None,
            None,
        ),
    );
    let (code, _, stderr) = run_cli(
        &core_bin,
        &[
            "release",
            "switch",
            "--action",
            "prepare",
            "--releases-root",
            releases_root.to_str().unwrap(),
            "--pointer",
            pointer_path.to_str().unwrap(),
            "--journal",
            jrn_crash.to_str().unwrap(),
            "--lock",
            lock_path.to_str().unwrap(),
            "--target-release",
            REL_V1,
            "--current-schema",
            "2",
            "--auth-fd",
            auth_crash_path.to_str().unwrap(),
            "--op-authority-store",
            op_store_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_OK, "crash test prepare failed: {stderr}");

    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "release",
            "switch",
            "--action",
            "execute",
            "--releases-root",
            releases_root.to_str().unwrap(),
            "--pointer",
            pointer_path.to_str().unwrap(),
            "--journal",
            jrn_crash.to_str().unwrap(),
            "--lock",
            lock_path.to_str().unwrap(),
            "--target-release",
            REL_V1,
            "--current-schema",
            "2",
            "--auth-fd",
            auth_crash_path.to_str().unwrap(),
            "--op-authority-store",
            op_store_path.to_str().unwrap(),
            "--simulate-crash",
        ],
        &[],
    );
    assert_eq!(code, EXIT_CONFIG, "simulate-crash must exit 78 with UNKNOWN");

    // Subsequent execute against UNKNOWN journal MUST fail closed without mutating pointer.
    let proof_crash_retry = issue_operational_proof(
        &op_store_path,
        &req_sess.handle(),
        OpOperationalAction::ReleaseSwitch,
        &rel_jit.case_id,
        REL_V1,
        2,
        &v1_summary.release_manifest_sha256,
        now_unix_secs(),
    )
    .expect("issue proof crash retry");
    let auth_crash_retry_path = rel_state_dir.join("auth-crash-retry.json");
    write_json_private(
        &auth_crash_retry_path,
        &make_release_switch_auth(
            &seeded_op,
            &req_sess,
            &rel_jit,
            &proof_crash_retry,
            REL_V1,
            "op-dev23-crash",
            None,
            None,
        ),
    );
    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "release",
            "switch",
            "--action",
            "execute",
            "--releases-root",
            releases_root.to_str().unwrap(),
            "--pointer",
            pointer_path.to_str().unwrap(),
            "--journal",
            jrn_crash.to_str().unwrap(),
            "--lock",
            lock_path.to_str().unwrap(),
            "--target-release",
            REL_V1,
            "--current-schema",
            "2",
            "--auth-fd",
            auth_crash_retry_path.to_str().unwrap(),
            "--op-authority-store",
            op_store_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_CONFIG, "repeat execute on UNKNOWN must exit 78");

    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &[
            "release",
            "status",
            "--journal",
            jrn_crash.to_str().unwrap(),
            "--pointer",
            pointer_path.to_str().unwrap(),
            "--lock",
            lock_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_OK, "status after crash failed: {stderr}");
    let st_crash = parse_json_stdout(&stdout, "status crash");
    assert_eq!(st_crash["outcome"], "UNKNOWN");
    assert_eq!(st_crash["pointer"]["release_id"], REL_V2);
    assert_eq!(st_crash["pointer"]["generation"], 4);

    println!("DEV23_CRITERION_08=PASS");

    // =========================================================================
    // CRITERION 09 (B23-02 + B23-03 + B23-04): Authoritative Post-Cold Restore,
    //              Signed Cold Recovery Auth, Live DB vs Swapped Genesis File,
    //              B22-01/B22-02, Signed RecoveryReadyAck, All 5 Surfaces Flip
    // =========================================================================
    let rec_dir = work_dir.join("recovery-drill");
    let storage_root = rec_dir.join("privacy-storage");
    fs::create_dir_all(&storage_root).expect("create recovery storage root");
    let rec_state_path = rec_dir.join("recovery-state.json");
    let seed_ts = now_unix_secs() - 60;

    let mut rec_store = RecoveryControlStore::genesis();
    rec_store.pinned_ack_public_key_b64 = Some(ack_pk_b64);
    let drill_ids = rec_store
        .seed_restore_drill_fixture(&storage_root, "snap-dev23-c09", seed_ts)
        .expect("seed restore drill fixture");
    rec_store.save(&rec_state_path).expect("save initial recovery state");

    let snap_file = storage_root.join("snapshots/snap-dev23-c09.json");
    let ext_control_file = storage_root.join("control/external_control.json");

    let rec_case_id = "case-dev23-cold-01";
    let rec_lease_id = "lease-dev23-cold-01";
    let rec_auth_now = now_unix_secs();
    let restore_auth_path = rec_dir.join("auth-cold-restore.json");
    write_json_private(
        &restore_auth_path,
        &sign_recovery_operation_auth(
            "restore",
            DEPLOYMENT_ID,
            rec_case_id,
            rec_lease_id,
            "snap-dev23-c09",
            rec_auth_now - 10,
            rec_auth_now + 600,
            RECOVERY_ACK_SEED,
        )
        .expect("sign cold restore auth"),
    );

    // B23-03 negative checks: recovery restore MUST reject missing trust, missing auth,
    // InstallationPermit, TENANT_SESSION, OP_SESSION, and wrong-key recovery auth!
    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "recovery",
            "restore",
            "--state",
            rec_state_path.to_str().unwrap(),
            "--snapshot",
            snap_file.to_str().unwrap(),
            "--ext-control",
            ext_control_file.to_str().unwrap(),
            "--recovery-auth-fd",
            restore_auth_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_CONFIG, "recovery restore without --recovery-trust must exit 78");

    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "recovery",
            "restore",
            "--state",
            rec_state_path.to_str().unwrap(),
            "--snapshot",
            snap_file.to_str().unwrap(),
            "--ext-control",
            ext_control_file.to_str().unwrap(),
            "--recovery-trust",
            recovery_trust_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_CONFIG, "recovery restore without --recovery-auth-fd must exit 78");

    let tenant_rec_auth = rec_dir.join("auth-tenant-rejected.json");
    write_json_private(
        &tenant_rec_auth,
        &json!({ "auth_kind": "TENANT_SESSION", "session_id": "tenant-sess-1" }),
    );
    let wrong_key_rec_auth = rec_dir.join("auth-wrong-key-restore.json");
    write_json_private(
        &wrong_key_rec_auth,
        &sign_recovery_operation_auth(
            "restore",
            DEPLOYMENT_ID,
            rec_case_id,
            rec_lease_id,
            "snap-dev23-c09",
            rec_auth_now - 10,
            rec_auth_now + 600,
            [0x99u8; 32],
        )
        .expect("sign wrong-key restore auth"),
    );
    for (bad_auth_path, label) in [
        (&permit_path, "InstallationPermit"),
        (&tenant_rec_auth, "TENANT_SESSION"),
        (&apply_auth_path, "OP_SESSION"),
        (&wrong_key_rec_auth, "wrong-key recovery auth"),
    ] {
        let (code, _, _) = run_cli(
            &core_bin,
            &[
                "recovery",
                "restore",
                "--state",
                rec_state_path.to_str().unwrap(),
                "--snapshot",
                snap_file.to_str().unwrap(),
                "--ext-control",
                ext_control_file.to_str().unwrap(),
                "--recovery-trust",
                recovery_trust_path.to_str().unwrap(),
                "--recovery-auth-fd",
                bad_auth_path.to_str().unwrap(),
                "--deployment-id",
                DEPLOYMENT_ID,
            ],
            &[],
        );
        assert_eq!(
            code, EXIT_CONFIG,
            "recovery restore with {label} must exit 78"
        );
    }

    // 1. Positive CLI recovery restore transitions into RESTORE_LOCKED (gen=2, fence=1, cold_restore_ever_started=true).
    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &[
            "recovery",
            "restore",
            "--state",
            rec_state_path.to_str().unwrap(),
            "--snapshot",
            snap_file.to_str().unwrap(),
            "--ext-control",
            ext_control_file.to_str().unwrap(),
            "--recovery-trust",
            recovery_trust_path.to_str().unwrap(),
            "--recovery-auth-fd",
            restore_auth_path.to_str().unwrap(),
            "--deployment-id",
            DEPLOYMENT_ID,
        ],
        &[],
    );
    assert_eq!(code, EXIT_OK, "recovery restore failed: {stderr}");
    let rest_v = parse_json_stdout(&stdout, "recovery restore");
    assert_eq!(rest_v["restored"], true);
    assert_eq!(rest_v["state"], "RESTORE_LOCKED");
    assert_eq!(rest_v["generation"], 2);
    assert_eq!(rest_v["fence"], 1);
    assert_eq!(rest_v["cold_restore_ever_started"], true);
    assert_eq!(rest_v["case_id"], rec_case_id);
    let target_set_sha = rest_v["target_set_sha256"]
        .as_str()
        .expect("target_set_sha256")
        .to_owned();
    assert_eq!(rest_v["required_targets"].as_array().expect("targets").len(), 2);

    // Record durable post-cold marker in PG `recovery_control` so live DB probe enforces
    // non-resettable post-cold history against any swapped Genesis file (B23-02).
    sqlx::query(
        "UPDATE recovery_control \
         SET state = 'RESTORE_LOCKED', generation = 2, fence = 1, \
             case_id = $1, lease_id = $2, cold_restore_ever_started = TRUE \
         WHERE singleton = TRUE",
    )
    .bind(rec_case_id)
    .bind(rec_lease_id)
    .execute(&pool)
    .await
    .expect("update recovery_control post-cold");

    // 2. Spawn live `serve` with --recovery-state, --recovery-trust, --op-authority-store, --config-socket.
    let c09_addr: SocketAddr = format!("127.0.0.1:{}", allocate_loopback_port())
        .parse()
        .expect("c09 listen addr");
    let c09_sock = rec_dir.join("c09-config.sock");
    let mut serve_rec = spawn_serve(
        &core_bin,
        "all",
        &cfg_all_v1_path,
        &b2.release_dir,
        &b2.authorization_path,
        &b2.release_trust_path,
        c09_addr,
        &ca_cert,
        &db_dsn,
        Some(&adapter_file),
        Some(&c09_sock),
        Some(&rec_state_path),
        Some(&recovery_trust_path),
        Some(&op_store_path),
        Some(DEPLOYMENT_ID),
        Some(&bootstrap_secrets_dir),
        byob_custody_root.as_deref(),
    );
    wait_for_live(&mut serve_rec, c09_addr, "serve-c09");
    wait_for_socket(&c09_sock);

    // Verify ALL admission surfaces are CLOSED while RESTORE_LOCKED (B23-04).
    let (st, _, body) = raw_http_request(c09_addr, "GET", "/health/ready", &[], b"");
    assert_eq!(st, 503);
    let r_locked: Value = serde_json::from_slice(&body).expect("locked ready json");
    assert_eq!(r_locked["status"], "NOT_READY");
    assert_eq!(r_locked["post_cold"], true);
    assert!(
        r_locked["codes"]
            .as_array()
            .expect("codes")
            .iter()
            .any(|c| c == "RESTORE_BARRIER_CLOSED")
    );

    let postcold_echo =
        br#"{"request_id":"req-dev23-c09","scope_id":"fixture-tenant-a","input":{"text":"postcold-reopened-ok"}}"#;
    let (st, _, _) = raw_http_request(
        c09_addr,
        "POST",
        "/v2/contracts/dev09.fixture.echo.v1",
        &[
            ("X-Contract-Manifest", "2"),
            ("X-Functional-Session-Token", &adapter_token),
        ],
        postcold_echo,
    );
    assert_eq!(st, 503, "/v2/ ingress must be blocked during RESTORE_LOCKED");

    let (st, _, body) = raw_http_request(
        c09_addr,
        "POST",
        "/v2/op/entry",
        &[],
        &valid_op_entry_body,
    );
    assert_eq!(st, 503, "/v2/op/entry must be blocked during RESTORE_LOCKED");
    assert_eq!(
        serde_json::from_slice::<Value>(&body).expect("op entry locked json")["surface"],
        "OpEntry"
    );

    let (st, _, body) = raw_http_request(
        c09_addr,
        "POST",
        "/v2/bootstrap/admit",
        &[],
        br#"{"request_id":"req-dev23-bs-c09-blk","idempotency_key":"idem-dev23-bs-c09-blk","admission_source":"valid","participant_slot":11}"#,
    );
    assert_eq!(st, 503, "/v2/bootstrap/admit must be blocked during RESTORE_LOCKED");
    assert_eq!(
        serde_json::from_slice::<Value>(&body).expect("bootstrap locked json")["surface"],
        "BootstrapAdmission"
    );

    let (st, _, body) = raw_http_request(
        c09_addr,
        "POST",
        "/internal/worker/admit",
        &[("X-Worker-Session-Cookie", worker_ctx.cookie.as_str())],
        &worker_work_body,
    );
    assert_eq!(st, 503, "/internal/worker/admit must be blocked during RESTORE_LOCKED");
    assert_eq!(
        serde_json::from_slice::<Value>(&body).expect("worker locked json")["surface"],
        "WorkerAdmission"
    );

    // B23-04: 0600 --config-socket OpEntry gate rejects config read with exit 69 while RESTORE_LOCKED.
    let c09_db_now: i64 = sqlx::query_scalar("SELECT EXTRACT(EPOCH FROM now())::BIGINT")
        .fetch_one(&pool)
        .await
        .expect("query db clock c09");
    let c09_read_req = rec_dir.join("req-c09-read.json");
    let c09_read_auth = rec_dir.join("auth-c09-read.json");
    write_json_private(
        &c09_read_req,
        &ConfigNativeRequest {
            op: ConfigNativeOp::Read,
            request_id: "req-c09-read-1".to_owned(),
            target: DEPLOYMENT_ID.to_owned(),
            parent_version: 2,
            candidate_version: None,
            candidate_config: None,
            candidate_digest: None,
            apply_receipt_id: None,
            force_restart: None,
        },
    );
    write_json_private(
        &c09_read_auth,
        &make_op_config_auth(
            "OP_SESSION",
            &seeded_op,
            &req_sess,
            &cfg_jit,
            "Read",
            2,
            "",
            "",
            &cfg_jit.request_receipt_id,
            c09_db_now,
        ),
    );
    let (code, _, stderr) = run_cli(
        &core_bin,
        &[
            "config",
            "read",
            "--socket",
            c09_sock.to_str().unwrap(),
            "--request-fd",
            c09_read_req.to_str().unwrap(),
            "--auth-fd",
            c09_read_auth.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(
        code, EXIT_UNAVAILABLE,
        "config socket OpEntry gate must reject with 69 while RESTORE_LOCKED; stderr={stderr}"
    );
    assert!(stderr.contains("OP_ENTRY_NOT_READY"));

    // B23-02 negative live HTTP probe #2: swapping a clean Genesis RecoveryControlStore file over a
    // post-cold PG DB MUST stay 503 NOT_READY!
    let saved_locked_bytes = fs::read(&rec_state_path).expect("save locked state bytes");
    let clean_genesis_bytes =
        serde_json::to_vec_pretty(&RecoveryControlStore::genesis()).expect("serialize genesis");
    write_private_file(&rec_state_path, &clean_genesis_bytes);
    let (st, _, body) = raw_http_request(c09_addr, "GET", "/health/ready", &[], b"");
    assert_eq!(
        st, 503,
        "swapping Genesis file over post-cold PG DB MUST fail closed 503"
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&body).expect("swapped genesis ready")["status"],
        "NOT_READY"
    );
    write_private_file(&rec_state_path, &saved_locked_bytes);

    // 3. --reset-to-genesis is permanently forbidden (exit 78).
    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "recovery",
            "reopen",
            "--state",
            rec_state_path.to_str().unwrap(),
            "--reset-to-genesis",
        ],
        &[],
    );
    assert_eq!(code, EXIT_CONFIG, "reset-to-genesis must exit 78");

    // 4. Verify zero resurrection and B22-01 preservation via authoritative CLI recovery status.
    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &[
            "recovery",
            "status",
            "--state",
            rec_state_path.to_str().unwrap(),
            "--recovery-trust",
            recovery_trust_path.to_str().unwrap(),
            "--deployment-id",
            DEPLOYMENT_ID,
        ],
        &[],
    );
    assert_eq!(code, EXIT_OK, "recovery status failed: {stderr}");
    let rec_st = parse_json_stdout(&stdout, "recovery status");
    assert_eq!(
        rec_st["invariants"]["revoked_grant_statuses"][&drill_ids.revoked_grant_id],
        "REVOKED"
    );
    assert_eq!(
        rec_st["invariants"]["submission_states"][&drill_ids.deleted_submission_id],
        "DELETED"
    );
    assert_eq!(
        rec_st["invariants"]["profile_states"][&drill_ids.deleted_profile_id],
        "DELETION_PENDING"
    );
    assert_eq!(rec_st["invariants"]["deleted_submission_fields_wiped"], true);
    assert_eq!(rec_st["invariants"]["profile_fields_wiped"], true);
    assert!(
        rec_st["invariants"]["unknown_effect_ids"]
            .as_array()
            .expect("unknown effects")
            .iter()
            .any(|v| v == &drill_ids.unknown_effect_id)
    );

    // Sign valid Cold Recovery "reopen" operation auth bound to exact case_id, lease_id, target_set_sha.
    let reopen_auth_now = now_unix_secs();
    let reopen_auth_path = rec_dir.join("auth-cold-reopen.json");
    write_json_private(
        &reopen_auth_path,
        &sign_recovery_operation_auth(
            "reopen",
            DEPLOYMENT_ID,
            rec_case_id,
            rec_lease_id,
            &target_set_sha,
            reopen_auth_now - 10,
            reopen_auth_now + 600,
            RECOVERY_ACK_SEED,
        )
        .expect("sign cold reopen auth"),
    );

    // 5. Run 5 lanes on submission target, ONLY 4 lanes on profile target -> reopen denied (B22-01/B22-02).
    let mut loaded_store =
        RecoveryControlStore::load(&rec_state_path).expect("load recovery store");
    let wm_sub = loaded_store
        .required_targets
        .iter()
        .find(|t| t.target_kind == "ANSWER_SUBMISSION")
        .expect("submission target")
        .required_watermark_id
        .clone();
    let wm_prof = loaded_store
        .required_targets
        .iter()
        .find(|t| t.target_kind == "GLOBAL_PROFILE")
        .expect("profile target")
        .required_watermark_id
        .clone();
    let lane_ts = now_unix_secs();
    loaded_store
        .run_restore_consumer_lanes(&storage_root, &wm_sub, true, lane_ts)
        .expect("run 5 lanes on submission");
    loaded_store
        .run_restore_consumer_lanes(&storage_root, &wm_prof, false, lane_ts + 2)
        .expect("run 4 lanes on profile");
    loaded_store.save(&rec_state_path).expect("save partial lanes state");

    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "recovery",
            "reopen",
            "--state",
            rec_state_path.to_str().unwrap(),
            "--ext-control",
            ext_control_file.to_str().unwrap(),
            "--recovery-trust",
            recovery_trust_path.to_str().unwrap(),
            "--recovery-auth-fd",
            reopen_auth_path.to_str().unwrap(),
            "--deployment-id",
            DEPLOYMENT_ID,
        ],
        &[],
    );
    assert_eq!(code, EXIT_CONFIG, "reopen with incomplete 4/5 profile lanes must exit 78");

    // 6. Complete 5th RESTORE lane on profile target -> REOPEN_PENDING (still 503 without signed ACK!).
    let mut loaded_store_2 =
        RecoveryControlStore::load(&rec_state_path).expect("reload recovery store");
    loaded_store_2
        .run_restore_consumer_lanes(&storage_root, &wm_prof, true, lane_ts + 5)
        .expect("complete 5th restore lane on profile");
    loaded_store_2.save(&rec_state_path).expect("save completed lanes state");

    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &[
            "recovery",
            "reopen",
            "--state",
            rec_state_path.to_str().unwrap(),
            "--ext-control",
            ext_control_file.to_str().unwrap(),
            "--recovery-trust",
            recovery_trust_path.to_str().unwrap(),
            "--recovery-auth-fd",
            reopen_auth_path.to_str().unwrap(),
            "--deployment-id",
            DEPLOYMENT_ID,
        ],
        &[],
    );
    assert_eq!(code, EXIT_OK, "advance to REOPEN_PENDING failed: {stderr}");
    let pend_v = parse_json_stdout(&stdout, "reopen pending");
    assert_eq!(pend_v["state"], "REOPEN_PENDING");
    assert_eq!(pend_v["ready"], false);

    let (st, _, _) = raw_http_request(c09_addr, "GET", "/health/ready", &[], b"");
    assert_eq!(st, 503, "REOPEN_PENDING without ACK must remain 503");

    // 7. Stale gen-1 ACK, wrong-key ACK, and missing --recovery-auth-fd all fail closed (exit 78).
    let ack_now = now_utc_str();
    let stale_ack_path = rec_dir.join("ack-stale.json");
    write_json_private(
        &stale_ack_path,
        &sign_recovery_ready_ack(
            1,
            1,
            rec_case_id,
            &target_set_sha,
            true,
            &ack_now,
            "cold-controller-1",
            RECOVERY_ACK_SEED,
        )
        .expect("sign stale ack"),
    );
    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "recovery",
            "reopen",
            "--state",
            rec_state_path.to_str().unwrap(),
            "--ext-control",
            ext_control_file.to_str().unwrap(),
            "--recovery-trust",
            recovery_trust_path.to_str().unwrap(),
            "--recovery-auth-fd",
            reopen_auth_path.to_str().unwrap(),
            "--ack",
            stale_ack_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_CONFIG, "stale generation ACK must exit 78");

    let wrong_key_ack_path = rec_dir.join("ack-wrong-key.json");
    write_json_private(
        &wrong_key_ack_path,
        &sign_recovery_ready_ack(
            2,
            1,
            rec_case_id,
            &target_set_sha,
            true,
            &ack_now,
            "cold-controller-1",
            [0x99u8; 32],
        )
        .expect("sign wrong key ack"),
    );
    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "recovery",
            "reopen",
            "--state",
            rec_state_path.to_str().unwrap(),
            "--ext-control",
            ext_control_file.to_str().unwrap(),
            "--recovery-trust",
            recovery_trust_path.to_str().unwrap(),
            "--recovery-auth-fd",
            reopen_auth_path.to_str().unwrap(),
            "--ack",
            wrong_key_ack_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_CONFIG, "wrong-key ACK must exit 78");

    let valid_ack_path = rec_dir.join("ack-valid.json");
    write_json_private(
        &valid_ack_path,
        &sign_recovery_ready_ack(
            2,
            1,
            rec_case_id,
            &target_set_sha,
            true,
            &ack_now,
            "cold-controller-1",
            RECOVERY_ACK_SEED,
        )
        .expect("sign valid ack"),
    );
    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "recovery",
            "reopen",
            "--state",
            rec_state_path.to_str().unwrap(),
            "--ext-control",
            ext_control_file.to_str().unwrap(),
            "--recovery-trust",
            recovery_trust_path.to_str().unwrap(),
            "--ack",
            valid_ack_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_CONFIG, "reopen without --recovery-auth-fd must exit 78");

    // 8. Positive: valid current-generation signed RecoveryReadyAck + Cold Recovery auth reopens to NORMAL!
    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &[
            "recovery",
            "reopen",
            "--state",
            rec_state_path.to_str().unwrap(),
            "--ext-control",
            ext_control_file.to_str().unwrap(),
            "--recovery-trust",
            recovery_trust_path.to_str().unwrap(),
            "--recovery-auth-fd",
            reopen_auth_path.to_str().unwrap(),
            "--ack",
            valid_ack_path.to_str().unwrap(),
            "--deployment-id",
            DEPLOYMENT_ID,
        ],
        &[],
    );
    assert_eq!(code, EXIT_OK, "valid ACK reopen failed: {stderr}");
    let reopened_v = parse_json_stdout(&stdout, "recovery reopen");
    assert_eq!(reopened_v["reopened"], true);
    assert_eq!(reopened_v["state"], "NORMAL");
    assert_eq!(reopened_v["cold_restore_ever_started"], true);

    // Probe ALL live admission surfaces on the SAME running serve process: now OPEN (200 / 0)!
    let (st, _, body) = raw_http_request(c09_addr, "GET", "/health/ready", &[], b"");
    assert_eq!(st, 200, "live serve must reopen to 200 READY after valid ACK");
    let r_open: Value = serde_json::from_slice(&body).expect("postcold ready json");
    assert_eq!(r_open["status"], "READY");
    assert_eq!(r_open["post_cold"], true);
    assert_eq!(r_open["codes"], json!([]));

    let (st, _, body) = raw_http_request(
        c09_addr,
        "POST",
        "/v2/contracts/dev09.fixture.echo.v1",
        &[
            ("X-Contract-Manifest", "2"),
            ("X-Functional-Session-Token", &adapter_token),
        ],
        postcold_echo,
    );
    assert_eq!(st, 200);
    let postcold_v: Value = serde_json::from_slice(&body).expect("postcold echo json");
    assert_eq!(postcold_v["result"]["echo"], "postcold-reopened-ok");

    let (st, _, body) = raw_http_request(
        c09_addr,
        "POST",
        "/v2/op/entry",
        &[],
        &valid_op_entry_body,
    );
    assert_eq!(st, 200, "/v2/op/entry must reopen after valid post-cold ACK");
    assert_eq!(
        serde_json::from_slice::<Value>(&body).expect("postcold op entry")["status"],
        "OP_ENTRY_ALLOWED"
    );

    let (st, _, body) = raw_http_request(
        c09_addr,
        "POST",
        "/v2/bootstrap/admit",
        &[],
        br#"{"request_id":"req-dev23-bs-c09-open","idempotency_key":"idem-dev23-bs-c09-open","admission_source":"valid","participant_slot":11}"#,
    );
    assert_eq!(st, 200, "/v2/bootstrap/admit must reopen after valid post-cold ACK");
    let bs_post: Value = serde_json::from_slice(&body).expect("postcold bootstrap");
    assert_eq!(bs_post["status"], "BOOTSTRAP_CONSUMED");
    assert_eq!(bs_post["post_cold"], true);

    let postcold_worker_body = worker_ctx.receive_body(23003, "170001", "req-dev23-w3");
    let (st, _, body) = raw_http_request(
        c09_addr,
        "POST",
        "/internal/worker/admit",
        &[("X-Worker-Session-Cookie", worker_ctx.cookie.as_str())],
        &postcold_worker_body,
    );
    assert_eq!(st, 200, "/internal/worker/admit must reopen after valid post-cold ACK");
    let w_post: Value = serde_json::from_slice(&body).expect("postcold worker");
    assert_eq!(w_post["disposition"], "ACCEPTED");
    assert_eq!(w_post["effect_status"], "CONFIRMED");

    // 0600 --config-socket OpEntry gate now admits config read (exit 0, active_version == 2).
    let c09_db_now_2: i64 = sqlx::query_scalar("SELECT EXTRACT(EPOCH FROM now())::BIGINT")
        .fetch_one(&pool)
        .await
        .expect("query db clock c09 post-reopen");
    write_json_private(
        &c09_read_auth,
        &make_op_config_auth(
            "OP_SESSION",
            &seeded_op,
            &req_sess,
            &cfg_jit,
            "Read",
            2,
            "",
            "",
            &cfg_jit.request_receipt_id,
            c09_db_now_2,
        ),
    );
    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &[
            "config",
            "read",
            "--socket",
            c09_sock.to_str().unwrap(),
            "--request-fd",
            c09_read_req.to_str().unwrap(),
            "--auth-fd",
            c09_read_auth.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_OK, "config read via socket after reopen failed: {stderr}");
    assert_eq!(parse_json_stdout(&stdout, "c09 config read")["active_version"], 2);

    // Cold receipt can never be escalated into ConfigApply, OP_CASE, or Tenant authority.
    for action in ["ConfigApply", "OP_CASE", "Tenant"] {
        assert!(reject_cold_receipt_authority_escalation(action).is_err());
    }
    // Reset to genesis remains permanently forbidden even after reopen.
    let (code, _, _) = run_cli(
        &core_bin,
        &[
            "recovery",
            "reopen",
            "--state",
            rec_state_path.to_str().unwrap(),
            "--reset-to-genesis",
        ],
        &[],
    );
    assert_eq!(code, EXIT_CONFIG, "post-reopen reset-to-genesis must still exit 78");

    let c09_outcome = stop_serve_with_sigterm(serve_rec, "serve-c09-stop");
    assert_eq!(c09_outcome["startup_readiness"]["ready"], false);

    println!("DEV23_CRITERION_09=PASS");

    // =========================================================================
    // CRITERION 10: Budget Cap (3000 RUB vs 3001 RUB) & Launch Gates (7 NOT_READY)
    // =========================================================================
    let ops_dir = work_dir.join("ops-reports");
    fs::create_dir_all(&ops_dir).expect("create ops-reports dir");

    let mut budget_3000 = OperationsBudgetInput::baseline_3000();
    budget_3000.ai_api_rub = 1200;
    budget_3000.taxes_rub = 500;
    budget_3000.legal_rub = 800;
    let budget_3000_path = ops_dir.join("budget-3000.json");
    write_json_private(&budget_3000_path, &budget_3000);

    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &["ops", "budget", "--input", budget_3000_path.to_str().unwrap()],
        &[],
    );
    assert_eq!(code, EXIT_OK, "ops budget 3000 failed: {stderr}");
    let b3000 = parse_json_stdout(&stdout, "ops budget 3000");
    assert_eq!(b3000["cap_rub"], 3000);
    assert_eq!(b3000["infra_line_count"], 6);
    assert_eq!(b3000["infra_total_rub"], 3000);
    assert_eq!(b3000["within_cap"], true);
    assert_eq!(b3000["over_cap_by_rub"], 0);
    assert_eq!(b3000["separate_total_rub"], 2500);
    assert_eq!(b3000["separate_excluded_from_infra_cap"], true);
    assert_eq!(b3000["procurement_authorized"], false);
    assert_eq!(b3000["status"], "WITHIN_CAP");

    let mut budget_3001 = budget_3000.clone();
    budget_3001.reserve_rub = 601;
    let budget_3001_path = ops_dir.join("budget-3001.json");
    write_json_private(&budget_3001_path, &budget_3001);

    let (code, stdout, _) = run_cli(
        &core_bin,
        &["ops", "budget", "--input", budget_3001_path.to_str().unwrap()],
        &[],
    );
    assert_eq!(code, EXIT_CONFIG, "ops budget 3001 must exit 78");
    let b3001 = parse_json_stdout(&stdout, "ops budget 3001");
    assert_eq!(b3001["infra_total_rub"], 3001);
    assert_eq!(b3001["within_cap"], false);
    assert_eq!(b3001["over_cap_by_rub"], 1);
    assert_eq!(b3001["status"], "OVER_CAP_EXPANSION_PAUSED");

    let gates_input = LaunchGateInputs {
        functional_checks_passed: true,
        ..LaunchGateInputs::default()
    };
    let gates_path = ops_dir.join("launch-gates.json");
    write_json_private(&gates_path, &gates_input);

    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &["ops", "launch-gates", "--input", gates_path.to_str().unwrap()],
        &[],
    );
    assert_eq!(code, EXIT_OK, "ops launch-gates failed: {stderr}");
    let gates_v = parse_json_stdout(&stdout, "ops launch-gates");
    let gate_list = gates_v["gates"].as_array().expect("gates array");
    assert_eq!(gate_list.len(), 7);
    assert!(gate_list.iter().all(|g| g["status"] == "NOT_READY"));
    assert_eq!(gates_v["all_pilot_gates_ready"], false);
    assert_eq!(gates_v["blocking_gates"].as_array().expect("blocking").len(), 7);
    assert_eq!(gates_v["functional_runtime_status"], "FUNCTIONAL_RUNTIME_READY");
    assert_eq!(gates_v["pilot_production_status"], "PRODUCTION_OR_PILOT_NOT_READY");
    assert_eq!(gates_v["achieved_level"], "NONE");
    assert_eq!(gates_v["production_ready"], false);
    assert_eq!(gates_v["external_effects_enabled"], false);

    // Final readiness sanity check: Genesis verdict requires no RecoveryReadyAck.
    let gen_verdict = evaluate_readiness(
        &ReadinessInputs {
            config_valid: true,
            cli_mode_matches_config: true,
            release_verified: true,
            secrets_resolved: true,
            db_connected: true,
            schema_compatible: true,
            db_clock_skew_secs: 0,
            draining: false,
            recovery: RecoverySnapshot::genesis(),
            external_effects_enabled: false,
        },
        AdmissionSurface::ProductStartup,
    );
    assert!(gen_verdict.ready && !gen_verdict.post_cold);

    pool.close().await;
    println!("DEV23_CRITERION_10=PASS");
}

#[tokio::test]
#[ignore]
async fn dev23_functional() {
    let handle = thread::Builder::new()
        .name("dev23-functional-worker".to_owned())
        .stack_size(64 * 1024 * 1024)
        .spawn(|| {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("build current_thread runtime");
            rt.block_on(Box::pin(run_dev23_journey()));
        })
        .expect("spawn 64MiB worker thread");
    handle.join().expect("dev23_functional journey panicked");
}

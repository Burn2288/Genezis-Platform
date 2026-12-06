//! DEV-24 unified 10-criterion Core functional integration acceptance candidate
//! (`FC-CORE-FIRST`, `DEV-01`..`DEV-23-CORRECTION-R1` + `B23-04` real `BootstrapAdmission`
//! and real durable `WorkerAdmission`) over one fresh blank `dev24_core` TLS PostgreSQL instance.
#![allow(dead_code, clippy::too_many_arguments)]
#![cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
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
            revoke_op_session, seed_synthetic_deployment_op_trust, sign_recovery_operation_auth,
            write_cold_recovery_trust,
        },
        config_native::{
            ConfigNativeOp, ConfigNativeRequest, NativeOpAuthEnvelope, canonicalize_config_json,
        },
        install::sign_installation_permit,
        migrate::{MigrateAuth, migrate_intent_digest},
        readiness::{
            AdmissionSurface, EXIT_CONFIG, EXIT_OK, EXIT_UNAVAILABLE, ReadinessInputs,
            RecoverySnapshot, evaluate_all_surfaces,
        },
        release_controller::{ReleaseSwitchAuth, seed_initial_host_pointer},
        restore_budget::{
            LaunchGateInputs, OperationsBudgetInput, RecoveryControlStore, sign_recovery_ready_ack,
        },
    },
    privacy::demo::DemoApp,
    support_tickets::shared::HoursProfile,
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

const DEPLOYMENT_ID: &str = "dep-dev24-core";
const CHANNEL_ID: &str = "functional-test";
const REL_V1: &str = "rel-dev24-v1";
const REL_V2: &str = "rel-dev24-v2";
const REL_V3: &str = "rel-dev24-v3";
const RELEASE_SIGNING_SEED: [u8; 32] = [0x6Au8; 32];
const PERMIT_SIGNING_SEED: [u8; 32] = [0x44u8; 32];
const RECOVERY_ACK_SEED: [u8; 32] = [0x88u8; 32];
const DB_ENV_NAME: &str = "DEV24_DB_DSN";

const CONTROL_CREDENTIAL: &str = "dev24-synthetic-control";
const SENSITIVE_TICKET_BODY: &str = "DEV24_SENSITIVE_TICKET_BODY_SECRET";
const SENSITIVE_STAFF_NOTE: &str = "DEV24_STAFF_ONLY_SECRET_NOTE";
const CUSTODY_NOTE_MARKER: &str = "DEV24_PRIVATE_CUSTODY_NOTE_ONLY";
const CRED_MARKER_A: &str = "DEV24_MARKER_CRED_A";
const CRED_MARKER_B: &str = "DEV24_CREDENTIAL_SECRET";
const DAY_SECS: i64 = 86_400;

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

fn allocate_loopback_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral loopback port");
    listener.local_addr().expect("ephemeral local_addr").port()
}

fn write_private_file(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent dir");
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

fn raw_http_request(
    addr: SocketAddr,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &[u8],
) -> (u16, String, Vec<u8>) {
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(5))
        .expect("connect to loopback server");
    stream
        .set_read_timeout(Some(Duration::from_secs(25)))
        .expect("set read timeout");
    stream
        .set_write_timeout(Some(Duration::from_secs(10)))
        .expect("set write timeout");

    let mut req = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\nContent-Length: {}\r\n",
        body.len()
    );
    for (k, v) in headers {
        req.push_str(k);
        req.push_str(": ");
        req.push_str(v);
        req.push_str("\r\n");
    }
    req.push_str("\r\n");
    stream.write_all(req.as_bytes()).expect("write http head");
    if !body.is_empty() {
        stream.write_all(body).expect("write http body");
    }
    stream.flush().expect("flush http request");

    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).expect("read http response");
    let header_end = buf
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("http header separator");
    let head = String::from_utf8_lossy(&buf[..header_end]);
    let mut lines = head.split("\r\n");
    let status_line = lines.next().expect("http status line");
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .expect("http status token")
        .parse()
        .expect("http status numeric");
    let mut content_type = String::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-type") {
                content_type = v.trim().to_owned();
            }
        }
    }
    let resp_body = buf[header_end + 4..].to_vec();
    (status, content_type, resp_body)
}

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
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if let Ok(meta) = fs::symlink_metadata(sock_path) {
            if meta.file_type().is_socket() {
                assert_eq!(meta.permissions().mode() & 0o777, 0o600);
                return;
            }
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for 0600 unix config socket"
        );
        thread::sleep(Duration::from_millis(20));
    }
}

fn stop_serve_with_sigterm(mut child: ChildGuard, label: &str) -> Value {
    let pid = child.id() as c_int;
    let rc = unsafe { kill(pid, SIGTERM) };
    assert_eq!(rc, 0, "{label}: failed to deliver SIGTERM");
    let raw_child = child.take();
    let out = raw_child.wait_with_output().expect("wait serve output");
    let code = out.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(
        code, 0,
        "{label}: expected clean exit 0 after SIGTERM, got {code}; stderr={}",
        stderr.trim()
    );
    parse_json_stdout(&stdout, label)
}

async fn connect_verify_pool(dsn: &str, ca_cert: &Path) -> PgPool {
    let parsed = Url::parse(dsn).expect("parse postgres dsn");
    let host = parsed.host_str().expect("dsn host");
    let port = parsed.port().unwrap_or(5432);
    let database = parsed.path().trim_start_matches('/');
    let username = parsed.username();
    let mut opts = PgConnectOptions::new()
        .host(host)
        .port(port)
        .database(database)
        .username(username)
        .ssl_mode(PgSslMode::VerifyFull)
        .ssl_root_cert(ca_cert)
        .disable_statement_logging();
    if let Some(pw) = parsed.password() {
        opts = opts.password(pw);
    }
    PgPoolOptions::new()
        .max_connections(4)
        .connect_with(opts)
        .await
        .expect("connect verification TLS postgres pool")
}

fn make_static_config(config_version: u64, process_mode: &str, max_attempts: u64) -> Value {
    json!({
        "deployment_id": DEPLOYMENT_ID,
        "region_id": "region-dev24-synth",
        "config_version": config_version,
        "environment": "synthetic",
        "process_mode": process_mode,
        "database_ref": "file:///synthetic_ref?version=1",
        "secrets_root": "/run/dev24-secrets",
        "public_origin": "http://127.0.0.1:8080",
        "assets_dir": "/private/dev24/assets",
        "migration_dir": "/private/dev24/migrations",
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

fn make_release_switch_auth(
    seeded: &SeededOpDeployment,
    sess: &EstablishedOpSession,
    jit: &ApprovedOpJitBundle,
    proof_id: &str,
    target: &str,
    op_id: &str,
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
        now_utc: None,
        expires_at_utc: None,
    }
}

// =============================================================================
// DemoApp compact helpers
// =============================================================================

fn ok<T>(r: Result<T, &'static str>) -> T {
    r.unwrap_or_else(|e| panic!("dev24 fixture route error: {e}"))
}

#[track_caller]
fn detail(v: Value, obs: &mut Vec<u8>, label: &str) -> Value {
    obs.extend(serde_json::to_vec(&v).expect("serialize wire obs"));
    assert!(
        v["status"] != "DENIED" && v["status"] != "COMMIT_OUTCOME_UNAVAILABLE",
        "route refused unexpectedly at {label}"
    );
    assert!(v["result"]["detail"].is_object(), "missing detail at {label}");
    v["result"]["detail"].clone()
}

fn text(v: &Value, key: &str) -> String {
    v[key]
        .as_str()
        .unwrap_or_else(|| panic!("expected string field {key}"))
        .to_owned()
}

async fn proj_ok(a: &mut DemoApp, slot: usize, cmd: Value, obs: &mut Vec<u8>) -> Value {
    detail(ok(a.project(slot, cmd).await), obs, "project")
}

async fn proj_denied(a: &mut DemoApp, slot: usize, cmd: Value, obs: &mut Vec<u8>) {
    let v = ok(a.project(slot, cmd).await);
    obs.extend(serde_json::to_vec(&v).expect("serialize denial"));
    assert_eq!(v["status"], "DENIED", "project route must deny");
}

async fn byob_ok(a: &DemoApp, slot: usize, cmd: Value, obs: &mut Vec<u8>) -> Value {
    detail(ok(a.byob(slot, cmd).await), obs, "byob")
}

async fn byob_denied(a: &DemoApp, slot: usize, cmd: Value, obs: &mut Vec<u8>) {
    let v = ok(a.byob(slot, cmd).await);
    obs.extend(serde_json::to_vec(&v).expect("serialize denial"));
    assert_eq!(v["status"], "DENIED", "byob route must deny");
}

async fn rules_ok(a: &DemoApp, cmd: Value, obs: &mut Vec<u8>) -> Value {
    detail(ok(a.rules(0, cmd).await), obs, "rules")
}

async fn auto_ok(a: &DemoApp, cmd: Value, obs: &mut Vec<u8>) -> Value {
    detail(ok(a.automation(0, cmd).await), obs, "automation")
}

async fn effects_ok(a: &DemoApp, cmd: Value, obs: &mut Vec<u8>) -> Value {
    detail(ok(a.effects(0, cmd).await), obs, "effects")
}

async fn support_ok(a: &DemoApp, slot: usize, cmd: Value, obs: &mut Vec<u8>) -> Value {
    detail(ok(a.support_call(slot, cmd).await), obs, "support")
}

async fn op_auth_ok(a: &DemoApp, cmd: Value, obs: &mut Vec<u8>) -> Value {
    detail(ok(a.op_auth(cmd).await), obs, "op_auth")
}

async fn op_case_ok(a: &DemoApp, op_slot: usize, cmd: Value, obs: &mut Vec<u8>) -> Value {
    detail(ok(a.op_case(op_slot, cmd).await), obs, "op_case")
}

async fn op_read_ok(a: &DemoApp, op_slot: usize, cmd: Value, obs: &mut Vec<u8>) -> Value {
    detail(ok(a.op_read(op_slot, cmd).await), obs, "op_read")
}

async fn privacy_ok(a: &DemoApp, slot: usize, cmd: Value, obs: &mut Vec<u8>) -> Value {
    detail(ok(a.privacy_call(slot, cmd).await), obs, "privacy")
}

async fn privacy_denied(a: &DemoApp, slot: usize, cmd: Value, obs: &mut Vec<u8>) -> Value {
    let v = ok(a.privacy_call(slot, cmd).await);
    obs.extend(serde_json::to_vec(&v).expect("serialize privacy denial"));
    assert_eq!(v["status"], "DENIED", "privacy route must deny");
    v
}

struct Owner {
    slot: usize,
    project: String,
    factor: String,
    credential: String,
    root: String,
}

struct Member {
    slot: usize,
    subject: String,
    factor: String,
    credential: String,
}

async fn activate_owner_fixture(
    a: &mut DemoApp,
    slot: usize,
    control_factor: &str,
    obs: &mut Vec<u8>,
) -> Owner {
    let p = proj_ok(
        a,
        slot,
        json!({"kind": "create", "name": format!("DEV24 Core Project {slot}")}),
        obs,
    )
    .await;
    assert_eq!(p["state"], "STAGED");
    let project_id = text(&p, "project_id");
    detail(
        ok(a.project_with_peer(
            3,
            json!({"kind": "review_first", "project_id": project_id}),
            Some(slot),
        )
        .await),
        obs,
        "review_first",
    );
    let start = proj_ok(
        a,
        slot,
        json!({"kind": "begin_first", "project_id": project_id}),
        obs,
    )
    .await;
    let enrollment = text(&start, "enrollment");
    let credential = format!("dev24-synthetic-owner-{slot}");
    let f = proj_ok(
        a,
        slot,
        json!({
            "kind": "complete_factor",
            "enrollment": enrollment,
            "challenge": start["challenge"],
            "credential": credential,
        }),
        obs,
    )
    .await;
    let factor = text(&f, "factor");
    let prep = proj_ok(
        a,
        slot,
        json!({
            "kind": "prepare_owner",
            "project_id": project_id,
            "enrollment": enrollment,
        }),
        obs,
    )
    .await;
    let proof = proj_ok(
        a,
        slot,
        json!({
            "kind": "prove_owner",
            "project_id": project_id,
            "enrollment": enrollment,
            "challenge": prep["challenge"],
            "factor": factor,
            "credential": credential,
        }),
        obs,
    )
    .await;
    proj_ok(
        a,
        3,
        json!({
            "kind": "approve",
            "approval": prep["approval"],
            "factor": control_factor,
            "credential": CONTROL_CREDENTIAL,
        }),
        obs,
    )
    .await;
    let raw = ok(a
        .project(
            slot,
            json!({
                "kind": "activate_owner",
                "project_id": project_id,
                "enrollment": enrollment,
                "proof": proof["proof"],
                "approval": prep["approval"],
            }),
        )
        .await);
    assert_eq!(raw["private_cookie_rotated"], true);
    let active = detail(raw, obs, "activate_owner");
    assert_eq!(active["status"], "ACTIVE");
    let st = proj_ok(a, slot, json!({"kind": "status"}), obs).await;
    assert_eq!(st["tenant_id"], project_id);
    Owner {
        slot,
        project: project_id,
        factor,
        credential,
        root: text(&active, "root_grant_id"),
    }
}

async fn project_mutation(
    a: &mut DemoApp,
    slot: usize,
    factor: &str,
    credential: &str,
    reviewer: usize,
    review_factor: &str,
    review_credential: &str,
    mutation: Value,
    obs: &mut Vec<u8>,
) -> Value {
    let prep = detail(
        ok(a.project_with_peer(
            slot,
            json!({"kind": "prepare", "mutation": mutation}),
            Some(reviewer),
        )
        .await),
        obs,
        "prepare_mutation",
    );
    let proof = proj_ok(
        a,
        slot,
        json!({
            "kind": "prove",
            "challenge": prep["challenge"],
            "factor": factor,
            "credential": credential,
        }),
        obs,
    )
    .await;
    proj_ok(
        a,
        reviewer,
        json!({
            "kind": "approve",
            "approval": prep["approval"],
            "factor": review_factor,
            "credential": review_credential,
        }),
        obs,
    )
    .await;
    proj_ok(
        a,
        slot,
        json!({
            "kind": "mutate",
            "mutation": mutation,
            "proof": proof["proof"],
            "approval": prep["approval"],
        }),
        obs,
    )
    .await
}

async fn invite_member_fixture(
    a: &mut DemoApp,
    w: &Owner,
    control_factor: &str,
    slot: usize,
    subject: String,
    role: &str,
    actions: Value,
    obs: &mut Vec<u8>,
) -> Member {
    let expires = now_unix_secs() + 180;
    let invitation = json!({
        "recipient_subject_id": subject,
        "project_id": w.project,
        "role": role,
        "scope": {"kind": "PROJECT", "project_id": w.project},
        "actions": actions,
        "delegable": false,
        "parent_grant_id": w.root,
        "expected_parent_version": 1,
        "expires_at": expires,
        "recipient_audience": "dev10.fixture.bootstrap-a",
    });
    let issued = project_mutation(
        a,
        w.slot,
        &w.factor,
        &w.credential,
        3,
        control_factor,
        CONTROL_CREDENTIAL,
        json!({"domain": "team", "mutation": {"kind": "invite", "invitation": invitation}}),
        obs,
    )
    .await;
    let invitation_id = text(&issued["change"], "invitation_id");
    let version = issued["change"]["invitation_version"].clone();
    let start = proj_ok(
        a,
        slot,
        json!({
            "kind": "begin_invited",
            "invitation_id": invitation_id,
            "expected_version": version,
        }),
        obs,
    )
    .await;
    let credential = format!("dev24-synthetic-member-{slot}");
    let enrolled = proj_ok(
        a,
        slot,
        json!({
            "kind": "complete_factor",
            "enrollment": start["enrollment"],
            "challenge": start["challenge"],
            "credential": credential,
        }),
        obs,
    )
    .await;
    let factor = text(&enrolled, "factor");
    project_mutation(
        a,
        slot,
        &factor,
        &credential,
        w.slot,
        &w.factor,
        &w.credential,
        json!({
            "domain": "team",
            "mutation": {
                "kind": "accept",
                "invitation_id": invitation_id,
                "expected_version": version,
            }
        }),
        obs,
    )
    .await;
    let st = proj_ok(a, slot, json!({"kind": "status"}), obs).await;
    assert_eq!(st["tenant_id"], w.project);
    assert_eq!(st["session_purpose"], "STANDARD");
    Member {
        slot,
        subject,
        factor,
        credential,
    }
}

async fn byob_protected(
    a: &DemoApp,
    w: &Owner,
    control_factor: &str,
    prep_cmd: Value,
    intake_bot: Option<FixtureBot>,
    obs: &mut Vec<u8>,
) -> Value {
    let prep = byob_ok(a, w.slot, prep_cmd, obs).await;
    let proof = byob_ok(
        a,
        w.slot,
        json!({
            "kind": "prove",
            "challenge": prep["challenge"],
            "factor": w.factor,
            "credential": w.credential,
        }),
        obs,
    )
    .await;
    byob_ok(
        a,
        3,
        json!({
            "kind": "approve",
            "approval": prep["approval"],
            "factor": control_factor,
            "credential": CONTROL_CREDENTIAL,
        }),
        obs,
    )
    .await;
    match intake_bot {
        Some(bot) => detail(
            ok(a.intake(
                w.slot,
                json!({
                    "kind": "intake",
                    "challenge": prep["challenge"],
                    "proof": proof["proof"],
                    "approval": prep["approval"],
                }),
                bot,
            )
            .await),
            obs,
            "byob_intake",
        ),
        None => byob_ok(
            a,
            w.slot,
            json!({
                "kind": "commit",
                "challenge": prep["challenge"],
                "proof": proof["proof"],
                "approval": prep["approval"],
            }),
            obs,
        )
        .await,
    }
}

async fn op_step_up_proof(a: &DemoApp, op_slot: usize, intent: Value, obs: &mut Vec<u8>) -> String {
    let begun = op_case_ok(
        a,
        op_slot,
        json!({"kind": "step_up_begin", "intent": intent}),
        obs,
    )
    .await;
    let challenge_id = text(&begun, "challenge_id");
    let completed = op_case_ok(
        a,
        op_slot,
        json!({"kind": "step_up_complete", "challenge_id": challenge_id}),
        obs,
    )
    .await;
    text(&completed, "proof_id")
}

async fn support_pages(
    a: &DemoApp,
    slot: usize,
    ticket_id: &str,
    view: &str,
    kind: &str,
    limit: usize,
    obs: &mut Vec<u8>,
) -> Vec<Value> {
    let mut all = Vec::new();
    let mut after: u64 = 0;
    for _ in 0..16 {
        let cmd = json!({
            "kind": kind,
            "ticket_id": ticket_id,
            "view": view,
            "after_version": after,
            "limit": limit,
        });
        let d = support_ok(a, slot, cmd, obs).await;
        let page = &d[kind];
        let items = page["items"].as_array().expect("page items");
        all.extend(items.iter().cloned());
        if page["next"].is_null() {
            return all;
        }
        let next = page["next"].as_u64().expect("page next cursor");
        assert!(next > after, "page must advance");
        after = next;
    }
    panic!("bounded support pagination did not terminate");
}

// =============================================================================
// Main connected DEV-24 Core acceptance journey (Criteria 01..10)
// =============================================================================

async fn run_dev24_journey() {
    let core_bin = PathBuf::from(
        std::env::var("DEV24_CORE_BIN").expect("DEV24_CORE_BIN required"),
    );
    let ca_cert = PathBuf::from(
        std::env::var("DEV24_CA_CERT").expect("DEV24_CA_CERT required"),
    );
    let db_secret_file = PathBuf::from(
        std::env::var("DEV24_DB_SECRET_FILE").expect("DEV24_DB_SECRET_FILE required"),
    );
    let adapter_file = PathBuf::from(
        std::env::var("DEV24_ADAPTER_FILE").expect("DEV24_ADAPTER_FILE required"),
    );
    let work_dir = PathBuf::from(
        std::env::var("DEV24_WORK_DIR").expect("DEV24_WORK_DIR required"),
    );
    let bootstrap_secrets_dir = PathBuf::from(
        std::env::var("DEV24_BOOTSTRAP_SECRETS_DIR")
            .expect("DEV24_BOOTSTRAP_SECRETS_DIR required"),
    );
    let byob_custody_root = PathBuf::from(
        std::env::var("DEV24_BYOB_CUSTODY_ROOT").expect("DEV24_BYOB_CUSTODY_ROOT required"),
    );
    let schema_10_path = PathBuf::from(
        std::env::var("DEV24_SCHEMA_10").expect("DEV24_SCHEMA_10 required"),
    );
    let schema_11_path = PathBuf::from(
        std::env::var("DEV24_SCHEMA_11").expect("DEV24_SCHEMA_11 required"),
    );

    fs::create_dir_all(&work_dir).expect("create DEV24 work dir");
    let db_dsn = fs::read_to_string(&db_secret_file)
        .expect("read db secret file")
        .trim()
        .to_owned();
    let adapter_val: Value =
        serde_json::from_slice(&fs::read(&adapter_file).expect("read adapter file"))
            .expect("parse adapter json");
    let adapter_token = adapter_val["token"]
        .as_str()
        .expect("adapter token string")
        .to_owned();

    let pool = connect_verify_pool(&db_dsn, &ca_cert).await;
    let mut obs: Vec<u8> = Vec::new();

    // Seed independent Cold Recovery Trust Registry (0600) & DEV-21 OpAuthorityStore (0600).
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
        "assert-dev24-req-live-1",
        op_live_ts,
    )
    .expect("establish requester op session");
    let auth_sess = establish_op_session(
        &op_store_path,
        &seeded_op.authorizer_roster_id,
        &seeded_op.authorizer_subject,
        &seeded_op.authorizer_fingerprint,
        "assert-dev24-auth-live-1",
        op_live_ts,
    )
    .expect("establish authorizer op session");

    // =========================================================================
    // CRITERION 01: Signed Release Bundles, Blank DB Phase 0 Install,
    //               Authorized Migrate, Apply DEV-10/11 Schemas, Live Serve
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
    .expect("create signed rel-v1");
    let b2 = create_signed_test_release(
        &releases_root.join(REL_V2),
        &core_bin,
        REL_V2,
        DEPLOYMENT_ID,
        CHANNEL_ID,
        2,
        &[REL_V1],
        1,
        2,
        RELEASE_SIGNING_SEED,
        &now_utc,
    )
    .expect("create signed rel-v2");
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
    .expect("create signed rel-v3");

    let (code, stdout, stderr) = run_cli(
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
            "--release-root",
            b1.release_dir.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_OK, "artifact verify v1 failed: {stderr}");
    assert_eq!(parse_json_stdout(&stdout, "verify v1")["release_id"], REL_V1);

    // Tamper fail-closed check (exit 78).
    let tampered_dir = work_dir.join("tampered-v1");
    copy_dir_recursive(&b1.release_dir, &tampered_dir);
    let tamper_auth = tampered_dir.join("release-authorization.json");
    let tamper_trust = tampered_dir.join("release-trust.json");
    let tamper_idx = tampered_dir.join("static/app/index.html");
    let mut bad_idx = fs::read(&tamper_idx).expect("read static index");
    bad_idx.push(b'!');
    fs::write(&tamper_idx, &bad_idx).expect("tamper static index");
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
            tampered_dir.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_CONFIG, "tampered bundle must exit 78");
    let _ = fs::remove_dir_all(&tampered_dir);

    // Verify 100% blank dev24_core DB before config install.
    let initial_tables: i64 = sqlx::query_scalar(
        "SELECT count(*)::BIGINT FROM information_schema.tables WHERE table_schema = 'public'",
    )
    .fetch_one(&pool)
    .await
    .expect("query blank public tables");
    assert_eq!(initial_tables, 0, "dev24_core must start with 0 public tables");

    let cfg_dir = work_dir.join("configs");
    fs::create_dir_all(&cfg_dir).expect("create configs dir");
    let cfg_all_v1_path = cfg_dir.join("static-all-v1.json");
    write_json_private(&cfg_all_v1_path, &make_static_config(1, "all", 3));

    let permit_path = work_dir.join("install-permit.json");
    let now_dt = DateTime::<Utc>::from(SystemTime::now());
    let permit_issued =
        (now_dt - TimeDelta::seconds(30)).to_rfc3339_opts(SecondsFormat::Secs, true);
    let permit_exp =
        (now_dt + TimeDelta::minutes(30)).to_rfc3339_opts(SecondsFormat::Secs, true);
    let permit = sign_installation_permit(
        "permit-dev24-001",
        DEPLOYMENT_ID,
        "dev24_core",
        1,
        REL_V1,
        1,
        &permit_issued,
        &permit_exp,
        PERMIT_SIGNING_SEED,
    )
    .expect("sign installation permit");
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
    let inst_v = parse_json_stdout(&stdout, "config install");
    assert_eq!(inst_v["state"], "INSTALLED");
    assert_eq!(inst_v["config_version"], 1);

    let post_install_tables: i64 = sqlx::query_scalar(
        "SELECT count(*)::BIGINT FROM information_schema.tables WHERE table_schema = 'public'",
    )
    .fetch_one(&pool)
    .await
    .expect("query installed public tables");
    assert_eq!(post_install_tables, 9, "expected 9 operational tables after install");

    // Authorized migrate plan | apply | status to schema v2.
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
    assert_eq!(parse_json_stdout(&stdout, "migrate plan")["target_version"], 2);

    let mig_jit = open_and_approve_deployment_jit(
        &op_store_path,
        &req_sess.handle(),
        &auth_sess.handle(),
        &[OpOperationalAction::ConfigMigrate],
        "DEV24_SCHEMA_MIGRATION",
        900,
        now_unix_secs(),
    )
    .expect("open & approve migrate jit");
    let mig_digest = migrate_intent_digest(REL_V2, 2);
    let mig_proof = issue_operational_proof(
        &op_store_path,
        &req_sess.handle(),
        OpOperationalAction::ConfigMigrate,
        &mig_jit.case_id,
        REL_V2,
        2,
        &mig_digest,
        now_unix_secs(),
    )
    .expect("issue migrate proof");
    let mig_auth_path = work_dir.join("mig-auth.json");
    write_json_private(
        &mig_auth_path,
        &MigrateAuth {
            principal_id: seeded_op.requester_principal_id.clone(),
            op_session_id: req_sess.session_id.clone(),
            op_session_secret: req_sess.session_secret.clone(),
            op_case_id: mig_jit.case_id.clone(),
            jit_id: mig_jit.grant_id.clone(),
            approval_id: mig_jit.approval_id.clone(),
            proof_id: mig_proof,
            original_request_receipt_id: mig_jit.request_receipt_id.clone(),
            deployment_id: DEPLOYMENT_ID.to_owned(),
            maintenance_db_ref: "env://DEV24_DB_DSN".to_owned(),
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
            mig_auth_path.to_str().unwrap(),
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
    assert_eq!(parse_json_stdout(&stdout, "migrate apply")["current_version"], 2);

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
    assert_eq!(parse_json_stdout(&stdout, "migrate status")["compatible"], true);

    // Apply isolated DEV-10 (`dev10_identity`) and DEV-11 (`dev11_mfa`) schemas AFTER blank install!
    let sql10 = fs::read_to_string(&schema_10_path).expect("read DEV24_SCHEMA_10");
    sqlx::raw_sql(&sql10)
        .execute(&pool)
        .await
        .expect("apply DEV24_SCHEMA_10");
    let sql11 = fs::read_to_string(&schema_11_path).expect("read DEV24_SCHEMA_11");
    sqlx::raw_sql(&sql11)
        .execute(&pool)
        .await
        .expect("apply DEV24_SCHEMA_11");

    // Spawn primary live `--release genezis-core serve --mode all` with B23-04 runtimes & config socket.
    let main_addr: SocketAddr = format!("127.0.0.1:{}", allocate_loopback_port())
        .parse()
        .expect("main listen addr");
    let main_sock = work_dir.join("dev24-config.sock");
    let mut serve_main = spawn_serve(
        &core_bin,
        "all",
        &cfg_all_v1_path,
        &b2.release_dir,
        &b2.authorization_path,
        &b2.release_trust_path,
        main_addr,
        &ca_cert,
        &db_dsn,
        Some(&adapter_file),
        Some(&main_sock),
        None,
        None,
        Some(&op_store_path),
        Some(DEPLOYMENT_ID),
        Some(&bootstrap_secrets_dir),
        Some(&byob_custody_root),
    );
    wait_for_live(&mut serve_main, main_addr, "serve-dev24-main");
    wait_for_socket(&main_sock);

    let (st, _, _) = raw_http_request(main_addr, "GET", "/health/live", &[], b"");
    assert_eq!(st, 200);
    let (st, _, body) = raw_http_request(main_addr, "GET", "/health/ready", &[], b"");
    assert_eq!(st, 200);
    assert_eq!(serde_json::from_slice::<Value>(&body).expect("ready")["status"], "READY");
    let (st, _, _) = raw_http_request(main_addr, "GET", "/app/", &[], b"");
    assert_eq!(st, 200);
    let (st, _, body) = raw_http_request(
        main_addr,
        "POST",
        "/v2/contracts/dev09.fixture.echo.v1",
        &[
            ("X-Contract-Manifest", "2"),
            ("X-Functional-Session-Token", &adapter_token),
        ],
        br#"{"request_id":"req-dev24-echo","scope_id":"fixture-tenant-a","input":{"text":"dev24-core-ok"}}"#,
    );
    assert_eq!(st, 200);
    assert_eq!(
        serde_json::from_slice::<Value>(&body).expect("echo")["result"]["echo"],
        "dev24-core-ok"
    );

    println!("DEV24_CRITERION_01=PASS");

    // =========================================================================
    // CRITERION 02 (B23-04 Part 1): Real DEV-10 BootstrapAdmission on Live Serve
    // =========================================================================
    let (st, _, body) = raw_http_request(
        main_addr,
        "POST",
        "/v2/bootstrap/admit",
        &[],
        br#"{"request_id":"req-bs24-1","idempotency_key":"idem-bs24-1","admission_source":"valid","participant_slot":10}"#,
    );
    assert_eq!(st, 200, "real DEV-10 bootstrap admit must return 200");
    let bs_v: Value = serde_json::from_slice(&body).expect("bs24 json");
    assert_eq!(bs_v["status"], "BOOTSTRAP_CONSUMED");
    assert_eq!(bs_v["surface"], "BootstrapAdmission");
    assert_eq!(bs_v["scope_kind"], "GLOBAL_OWNER");
    assert_eq!(bs_v["purpose"], "BOOTSTRAP_RESTRICTED");
    assert_eq!(bs_v["authority_class"], "BOOTSTRAP");
    assert_eq!(bs_v["tenant_authority_created"], false);
    assert_eq!(bs_v["op_authority_created"], false);
    assert_eq!(bs_v["external_effects_enabled"], false);
    let bs_session_id = text(&bs_v, "session_id");
    let bs_identity_id = text(&bs_v, "identity_id");
    let bs_receipt_id = text(&bs_v, "receipt_id");

    // Direct SQL readback on dev10_identity.{session, bootstrap_consume, internal_identity}.
    let (s_state, s_purpose, s_scope, s_auth_cls, s_tenant): (
        String,
        String,
        String,
        String,
        Option<String>,
    ) = sqlx::query_as(
        "SELECT state, purpose, scope_kind, authority_class, tenant_id \
         FROM dev10_identity.session WHERE id = $1",
    )
    .bind(&bs_session_id)
    .fetch_one(&pool)
    .await
    .expect("readback dev10_identity.session");
    assert_eq!(s_state, "BOOTSTRAP");
    assert_eq!(s_purpose, "BOOTSTRAP_RESTRICTED");
    assert_eq!(s_scope, "GLOBAL_OWNER");
    assert_eq!(s_auth_cls, "BOOTSTRAP");
    assert!(s_tenant.is_none());

    let consume_cnt: i64 = sqlx::query_scalar(
        "SELECT count(*)::BIGINT FROM dev10_identity.bootstrap_consume \
         WHERE session_id = $1 AND receipt_id = $2",
    )
    .bind(&bs_session_id)
    .bind(&bs_receipt_id)
    .fetch_one(&pool)
    .await
    .expect("readback bootstrap_consume");
    assert_eq!(consume_cnt, 1);

    let ident_cnt: i64 = sqlx::query_scalar(
        "SELECT count(*)::BIGINT FROM dev10_identity.internal_identity WHERE id = $1",
    )
    .bind(&bs_identity_id)
    .fetch_one(&pool)
    .await
    .expect("readback internal_identity");
    assert_eq!(ident_cnt, 1);

    let session_count_before: i64 =
        sqlx::query_scalar("SELECT count(*)::BIGINT FROM dev10_identity.session")
            .fetch_one(&pool)
            .await
            .expect("session count before negatives");

    for (src, slot, expected_statuses) in [
        ("tampered_signature", 11u8, &[401u16][..]),
        ("wrong_audience", 12, &[401]),
        ("wrong_reviewer", 13, &[403]),
        ("revoked_source", 14, &[403]),
        ("consumed_replay", 10, &[409]),
        ("tenant_application_wrong_purpose", 15, &[403]),
    ] {
        let payload = serde_json::to_vec(&json!({
            "request_id": format!("req-bs24-neg-{src}"),
            "idempotency_key": format!("idem-bs24-neg-{src}"),
            "admission_source": src,
            "participant_slot": slot,
        }))
        .expect("serialize neg bootstrap");
        let (st, _, _) = raw_http_request(main_addr, "POST", "/v2/bootstrap/admit", &[], &payload);
        assert!(
            expected_statuses.contains(&st),
            "negative bootstrap source {src} returned unexpected status {st}"
        );
    }
    let session_count_after_neg: i64 =
        sqlx::query_scalar("SELECT count(*)::BIGINT FROM dev10_identity.session")
            .fetch_one(&pool)
            .await
            .expect("session count after negatives");
    assert_eq!(
        session_count_after_neg, session_count_before,
        "negative bootstrap attempts must insert 0 rows in dev10_identity.session"
    );

    // Closed readiness barrier on serve (forged raw RecoverySnapshot DTO) -> 503 NOT_READY, 0 new sessions.
    let forged_dto_path = trust_dir.join("forged-raw-dto.json");
    write_json_private(&forged_dto_path, &RecoverySnapshot::genesis());
    let closed_addr: SocketAddr = format!("127.0.0.1:{}", allocate_loopback_port())
        .parse()
        .expect("closed addr");
    let mut serve_closed = spawn_serve(
        &core_bin,
        "all",
        &cfg_all_v1_path,
        &b2.release_dir,
        &b2.authorization_path,
        &b2.release_trust_path,
        closed_addr,
        &ca_cert,
        &db_dsn,
        Some(&adapter_file),
        None,
        Some(&forged_dto_path),
        Some(&recovery_trust_path),
        Some(&op_store_path),
        Some(DEPLOYMENT_ID),
        Some(&bootstrap_secrets_dir),
        Some(&byob_custody_root),
    );
    wait_for_live(&mut serve_closed, closed_addr, "serve-closed-c02");
    let (st, _, _) = raw_http_request(
        closed_addr,
        "POST",
        "/v2/bootstrap/admit",
        &[],
        br#"{"request_id":"req-bs24-closed","idempotency_key":"idem-bs24-closed","admission_source":"valid","participant_slot":16}"#,
    );
    assert_eq!(st, 503, "closed readiness barrier must block bootstrap with 503");
    let _ = stop_serve_with_sigterm(serve_closed, "serve-closed-c02-stop");
    let session_count_after_closed: i64 =
        sqlx::query_scalar("SELECT count(*)::BIGINT FROM dev10_identity.session")
            .fetch_one(&pool)
            .await
            .expect("session count after closed barrier");
    assert_eq!(session_count_after_closed, session_count_before);

    println!("DEV24_CRITERION_02=PASS");

    // =========================================================================
    // CRITERION 03: Session, MFA, Authority, Projects & Teams (ONE DemoApp)
    // =========================================================================
    let mut app = if let Ok(dir) = std::env::var("DEV22_PRIVACY_STORAGE_ROOT") {
        ok(DemoApp::from_environment_with_root(HoursProfile::CurrentUtc, PathBuf::from(dir)).await)
    } else {
        ok(DemoApp::from_environment().await)
    };
    let ids = app.identities();

    let ctrl = proj_ok(
        &mut app,
        3,
        json!({"kind": "control_enroll", "credential": CONTROL_CREDENTIAL}),
        &mut obs,
    )
    .await;
    assert_eq!(ctrl["tenant_authority"], false);
    let control_factor = text(&ctrl, "factor");

    let owner = activate_owner_fixture(&mut app, 0, &control_factor, &mut obs).await;
    let tenant_a = owner.project.clone();

    // Invite slot 1 (ADMIN) and accept team membership.
    let staff = invite_member_fixture(
        &mut app,
        &owner,
        &control_factor,
        1,
        ids.reviewer_one.clone(),
        "ADMIN",
        json!(["ticket.self", "ticket.read", "ticket.review", "ticket.reply"]),
        &mut obs,
    )
    .await;

    // Individual capability grant -> allowed -> revoke -> denied.
    proj_denied(
        &mut app,
        1,
        json!({
            "kind": "act",
            "action": "access.manage",
            "scope": {"kind": "PROJECT", "project_id": tenant_a},
        }),
        &mut obs,
    )
    .await;
    let ind_grant = project_mutation(
        &mut app,
        0,
        &owner.factor,
        &owner.credential,
        3,
        &control_factor,
        CONTROL_CREDENTIAL,
        json!({
            "domain": "individual",
            "mutation": {
                "kind": "issue",
                "proposal": {
                    "subject_id": staff.subject,
                    "parent_grant_id": owner.root,
                    "expected_parent_version": 1,
                    "scope": {"kind": "PROJECT", "project_id": tenant_a},
                    "actions": ["access.manage"],
                    "delegable": false,
                    "expires_at": null,
                }
            }
        }),
        &mut obs,
    )
    .await;
    let ind_grant_id = text(&ind_grant["change"], "grant_id");
    let act_ok = proj_ok(
        &mut app,
        1,
        json!({
            "kind": "act",
            "action": "access.manage",
            "scope": {"kind": "PROJECT", "project_id": tenant_a},
        }),
        &mut obs,
    )
    .await;
    assert_eq!(act_ok["status"], "AUTHORIZED");

    project_mutation(
        &mut app,
        0,
        &owner.factor,
        &owner.credential,
        3,
        &control_factor,
        CONTROL_CREDENTIAL,
        json!({
            "domain": "individual",
            "mutation": {
                "kind": "revoke",
                "grant_id": ind_grant_id,
                "expected_version": 1,
            }
        }),
        &mut obs,
    )
    .await;
    proj_denied(
        &mut app,
        1,
        json!({
            "kind": "act",
            "action": "access.manage",
            "scope": {"kind": "PROJECT", "project_id": tenant_a},
        }),
        &mut obs,
    )
    .await;

    // Foreign scope denied.
    proj_denied(
        &mut app,
        0,
        json!({
            "kind": "act",
            "action": "project.read",
            "scope": {"kind": "PROJECT", "project_id": "foreign.project.999"},
        }),
        &mut obs,
    )
    .await;

    // Tenant session strictly rejected on OP route (handler_calls == 0).
    let tenant_on_op = ok(app
        .attempt_op_with_tenant_session(0, json!({"kind": "session_read"}))
        .await);
    obs.extend(serde_json::to_vec(&tenant_on_op).expect("serialize tenant_on_op"));
    assert_eq!(tenant_on_op["status"], "DENIED");
    assert_eq!(tenant_on_op["handler_calls"], 0);
    assert_eq!(tenant_on_op["execution_entered"], false);

    // Grant staff ticket actions to slot 1 (omitting data.export) & invite slot 2 (MODERATOR).
    project_mutation(
        &mut app,
        0,
        &owner.factor,
        &owner.credential,
        3,
        &control_factor,
        CONTROL_CREDENTIAL,
        json!({
            "domain": "individual",
            "mutation": {
                "kind": "issue",
                "proposal": {
                    "subject_id": staff.subject,
                    "parent_grant_id": owner.root,
                    "expected_parent_version": 1,
                    "scope": {"kind": "PROJECT", "project_id": tenant_a},
                    "actions": [
                        "ticket.read",
                        "ticket.assign",
                        "ticket.review",
                        "ticket.reply",
                        "ticket.escalate",
                        "ticket.resolve",
                        "ticket.close",
                        "ticket.reopen",
                        "appeal.review",
                        "support.availability"
                    ],
                    "delegable": false,
                    "expires_at": null,
                }
            }
        }),
        &mut obs,
    )
    .await;
    let _member2 = invite_member_fixture(
        &mut app,
        &owner,
        &control_factor,
        2,
        ids.reviewer_two.clone(),
        "MODERATOR",
        json!(["ticket.self", "ticket.read"]),
        &mut obs,
    )
    .await;

    println!("DEV24_CRITERION_03=PASS");

    // =========================================================================
    // CRITERION 04: BYOB Credential Intake, Binding, Resource & Rotation
    // =========================================================================
    let intake_v = byob_protected(
        &app,
        &owner,
        &control_factor,
        json!({"kind": "prepare_intake", "project_id": tenant_a}),
        Some(FixtureBot::One),
        &mut obs,
    )
    .await;
    assert_eq!(intake_v["secret_protected"], true);
    assert_eq!(intake_v["custody_receipt"]["bot_id"], "900001");

    let staged = byob_protected(
        &app,
        &owner,
        &control_factor,
        json!({
            "kind": "prepare_binding",
            "mutation": {
                "kind": "stage",
                "project_id": tenant_a,
                "resource_id": "dev14.resource.a",
                "custody_receipt_id": intake_v["custody_receipt"]["receipt_id"],
                "expected_receipt_version": intake_v["custody_receipt"]["version"],
            }
        }),
        None,
        &mut obs,
    )
    .await;
    let binding_id = text(&staged["binding"], "id");

    let ev1 = byob_ok(
        &app,
        0,
        json!({"kind": "control", "binding_id": binding_id, "resource_id": "dev14.resource.a"}),
        &mut obs,
    )
    .await;
    byob_protected(
        &app,
        &owner,
        &control_factor,
        json!({
            "kind": "prepare_binding",
            "mutation": {
                "kind": "activate",
                "binding_id": binding_id,
                "expected_version": staged["binding"]["version"],
                "control_evidence_id": ev1["evidence_id"],
                "expected_control_version": ev1["version"],
            }
        }),
        None,
        &mut obs,
    )
    .await;

    let list_pre = byob_ok(&app, 0, json!({"kind": "list", "project_id": tenant_a}), &mut obs).await;
    let old_binding = list_pre["bindings"]
        .as_array()
        .expect("bindings")
        .iter()
        .find(|b| b["id"] == binding_id)
        .expect("activated binding")
        .clone();
    assert_eq!(old_binding["status"], "ACTIVE");

    // Rotate credential to FixtureBot::OneReplacement & confirm stale receipt denied.
    let repl_intake = byob_protected(
        &app,
        &owner,
        &control_factor,
        json!({"kind": "prepare_intake", "project_id": tenant_a}),
        Some(FixtureBot::OneReplacement),
        &mut obs,
    )
    .await;
    assert_eq!(repl_intake["secret_protected"], true);
    assert_eq!(repl_intake["custody_receipt"]["bot_id"], "900001");

    let list_mid = byob_ok(&app, 0, json!({"kind": "list", "project_id": tenant_a}), &mut obs).await;
    let before_rot = list_mid["bindings"]
        .as_array()
        .expect("bindings")
        .iter()
        .find(|b| b["id"] == binding_id)
        .expect("before rotate")
        .clone();
    byob_protected(
        &app,
        &owner,
        &control_factor,
        json!({
            "kind": "prepare_rotate",
            "mutation": {
                "binding_id": before_rot["id"],
                "expected_version": before_rot["version"],
                "expected_binding_epoch": before_rot["epoch"],
                "expected_credential_epoch": before_rot["credential_epoch"],
                "new_custody_receipt_id": repl_intake["custody_receipt"]["receipt_id"],
            }
        }),
        None,
        &mut obs,
    )
    .await;

    let list_post =
        byob_ok(&app, 0, json!({"kind": "list", "project_id": tenant_a}), &mut obs).await;
    let active_binding = list_post["bindings"]
        .as_array()
        .expect("bindings")
        .iter()
        .find(|b| b["id"] == binding_id)
        .expect("rotated binding")
        .clone();
    assert_eq!(active_binding["status"], "ACTIVE");
    assert!(
        active_binding["credential_epoch"].as_u64().unwrap()
            > old_binding["credential_epoch"].as_u64().unwrap()
    );
    byob_denied(
        &app,
        0,
        json!({
            "kind": "use_credential",
            "binding_id": old_binding["id"],
            "expected_binding_epoch": old_binding["epoch"],
            "expected_credential_epoch": old_binding["credential_epoch"],
            "expected_receipt_id": old_binding["custody_receipt_id"],
        }),
        &mut obs,
    )
    .await;

    // Register resource against the post-rotation active binding so resource.target pins
    // the current (binding_version, binding_epoch) for Criterion 05 durable worker admission.
    let ev2 = byob_ok(
        &app,
        0,
        json!({"kind": "control", "binding_id": binding_id, "resource_id": "dev14.resource.a"}),
        &mut obs,
    )
    .await;
    byob_protected(
        &app,
        &owner,
        &control_factor,
        json!({
            "kind": "prepare_resource",
            "evidence_id": ev2["evidence_id"],
            "expected_version": ev2["version"],
        }),
        None,
        &mut obs,
    )
    .await;
    let rights = byob_ok(
        &app,
        0,
        json!({"kind": "rights", "resource_id": "dev14.resource.a"}),
        &mut obs,
    )
    .await;
    assert_eq!(rights["resource"]["rights"]["is_administrator"], true);

    let active_receipt_id = text(&active_binding, "custody_receipt_id");
    let active_binding_epoch = active_binding["epoch"].as_u64().expect("binding epoch");
    let active_cred_epoch = active_binding["credential_epoch"]
        .as_u64()
        .expect("credential epoch");

    println!("DEV24_CRITERION_04=PASS");

    // =========================================================================
    // CRITERION 05 (B23-04 Part 2): Real Durable WorkerAdmission on Live Serve
    // =========================================================================
    let worker_cookie = app
        .local_http_access_cookie(0)
        .expect("owner post-rotation access cookie");

    let w_req_1 = serde_json::to_vec(&json!({
        "op": "receive_and_process",
        "actor_slot": 0,
        "update_id": 24001,
        "provider_chat_id": "-140001",
        "provider_user_id": "170001",
        "binding_id": binding_id,
        "custody_receipt_id": active_receipt_id,
        "binding_epoch": active_binding_epoch,
        "credential_epoch": active_cred_epoch,
        "grant_id": owner.root,
        "resource_id": "dev14.resource.a",
        "request_key": "req-w24-confirmed-1",
        "create_effect": true,
    }))
    .expect("serialize worker req 1");

    // Missing cookie -> 401.
    let (st, _, _) = raw_http_request(main_addr, "POST", "/internal/worker/admit", &[], &w_req_1);
    assert_eq!(st, 401, "missing X-Worker-Session-Cookie must return 401");

    let (st, _, body) = raw_http_request(
        main_addr,
        "POST",
        "/internal/worker/admit",
        &[("X-Worker-Session-Cookie", worker_cookie.as_str())],
        &w_req_1,
    );
    assert_eq!(st, 200, "live durable worker admit must return 200");
    let w1: Value = serde_json::from_slice(&body).expect("worker w1 json");
    assert_eq!(w1["surface"], "WorkerAdmission");
    assert_eq!(w1["disposition"], "ACCEPTED");
    assert!(w1["consumer_applied_count"].as_u64().unwrap_or(0) >= 1);
    assert_eq!(w1["effect_status"], "CONFIRMED");
    assert_eq!(w1["attempt_fence"], 1);
    assert_eq!(w1["adapter_calls"], 1);
    assert_eq!(w1["external_effects_enabled"], false);
    assert!(
        !w1["audit_receipts"]
            .as_array()
            .expect("audit_receipts")
            .is_empty()
    );
    let inbox_event_id_1 = text(&w1, "inbox_event_id");
    let confirmed_op_id = text(&w1, "operation_id");

    // Direct SQL readback on dev11_mfa.state & dev11_mfa.audit!
    let (_st_ver_1, payload_txt_1): (i64, String) = sqlx::query_as(
        "SELECT version, payload::text FROM dev11_mfa.state WHERE id = 'isolated-functional'",
    )
    .fetch_one(&pool)
    .await
    .expect("readback dev11_mfa.state");
    let state_json_1: Value = serde_json::from_str(&payload_txt_1).expect("parse mfa state json");
    assert!(
        state_json_1["event_inbox"]["records"]
            .get(&inbox_event_id_1)
            .is_some(),
        "event_inbox.records must contain persisted event"
    );
    assert!(
        !state_json_1["event_inbox"]["dedup"]
            .as_object()
            .expect("dedup map")
            .is_empty()
    );
    assert!(
        state_json_1["event_inbox"]["consumers"].is_object()
            && state_json_1["event_inbox"]["facts"].is_object()
    );
    let ops_count_1 = state_json_1["effect_outbox"]["operations"]
        .as_object()
        .expect("operations map")
        .len();
    assert_eq!(
        state_json_1["effect_outbox"]["operations"][&confirmed_op_id]["status"],
        "CONFIRMED"
    );
    assert!(
        !state_json_1["effect_outbox"]["attempts"]
            .as_object()
            .expect("attempts map")
            .is_empty()
    );
    let audit_cnt_1: i64 = sqlx::query_scalar("SELECT count(*)::BIGINT FROM dev11_mfa.audit")
        .fetch_one(&pool)
        .await
        .expect("count dev11_mfa.audit");
    assert!(audit_cnt_1 >= 4, "expected durable audit rows in dev11_mfa.audit");

    // Repeat exact update_id 24001 -> DUPLICATE, zero extra operations in PostgreSQL!
    let (st, _, body) = raw_http_request(
        main_addr,
        "POST",
        "/internal/worker/admit",
        &[("X-Worker-Session-Cookie", worker_cookie.as_str())],
        &w_req_1,
    );
    assert_eq!(st, 200);
    let w_dup: Value = serde_json::from_slice(&body).expect("worker dup json");
    assert_eq!(w_dup["disposition"], "DUPLICATE");
    assert_eq!(w_dup["adapter_calls"], 0);
    let (_, payload_txt_dup): (i64, String) = sqlx::query_as(
        "SELECT version, payload::text FROM dev11_mfa.state WHERE id = 'isolated-functional'",
    )
    .fetch_one(&pool)
    .await
    .expect("readback state after dup");
    let state_json_dup: Value = serde_json::from_str(&payload_txt_dup).expect("parse dup state");
    assert_eq!(
        state_json_dup["effect_outbox"]["operations"]
            .as_object()
            .expect("ops")
            .len(),
        ops_count_1,
        "duplicate update must create 0 extra outbox operations"
    );

    // Ambiguous user 170003 -> UNKNOWN preserved & repeat run_effect refused (409)!
    let w_req_unk = serde_json::to_vec(&json!({
        "op": "receive_and_process",
        "actor_slot": 0,
        "update_id": 24002,
        "provider_chat_id": "-140001",
        "provider_user_id": "170003",
        "binding_id": binding_id,
        "custody_receipt_id": active_receipt_id,
        "binding_epoch": active_binding_epoch,
        "credential_epoch": active_cred_epoch,
        "grant_id": owner.root,
        "resource_id": "dev14.resource.a",
        "request_key": "req-w24-unknown-1",
        "create_effect": true,
    }))
    .expect("serialize unknown worker req");
    let (st, _, body) = raw_http_request(
        main_addr,
        "POST",
        "/internal/worker/admit",
        &[("X-Worker-Session-Cookie", worker_cookie.as_str())],
        &w_req_unk,
    );
    assert_eq!(st, 200);
    let w_unk: Value = serde_json::from_slice(&body).expect("worker unknown json");
    assert_eq!(w_unk["effect_status"], "UNKNOWN");
    assert_eq!(w_unk["adapter_calls"], 1);
    assert!(w_unk["unknown_effect_id"].is_string());
    let inbox_event_id_2 = text(&w_unk, "inbox_event_id");
    let unknown_op_id = text(&w_unk, "operation_id");

    let retry_unk = serde_json::to_vec(&json!({
        "op": "run_effect",
        "actor_slot": 0,
        "operation_id": unknown_op_id,
    }))
    .expect("serialize retry unknown");
    let (st, _, _) = raw_http_request(
        main_addr,
        "POST",
        "/internal/worker/admit",
        &[("X-Worker-Session-Cookie", worker_cookie.as_str())],
        &retry_unk,
    );
    assert_eq!(st, 409, "re-running UNKNOWN operation must fail closed 409");

    // Closed readiness barrier on worker admit -> 503 NOT_READY and SQL version/event count UNCHANGED!
    let (ver_before_blk, payload_before_blk): (i64, String) = sqlx::query_as(
        "SELECT version, payload::text FROM dev11_mfa.state WHERE id = 'isolated-functional'",
    )
    .fetch_one(&pool)
    .await
    .expect("state before worker barrier");
    let events_before_blk = serde_json::from_str::<Value>(&payload_before_blk)
        .expect("parse state before blk")["event_inbox"]["records"]
        .as_object()
        .expect("records")
        .len();

    let locked_addr: SocketAddr = format!("127.0.0.1:{}", allocate_loopback_port())
        .parse()
        .expect("locked worker addr");
    let mut serve_locked_w = spawn_serve(
        &core_bin,
        "all",
        &cfg_all_v1_path,
        &b2.release_dir,
        &b2.authorization_path,
        &b2.release_trust_path,
        locked_addr,
        &ca_cert,
        &db_dsn,
        Some(&adapter_file),
        None,
        Some(&forged_dto_path),
        Some(&recovery_trust_path),
        Some(&op_store_path),
        Some(DEPLOYMENT_ID),
        Some(&bootstrap_secrets_dir),
        Some(&byob_custody_root),
    );
    wait_for_live(&mut serve_locked_w, locked_addr, "serve-locked-c05");
    let w_req_blk = serde_json::to_vec(&json!({
        "op": "receive_and_process",
        "actor_slot": 0,
        "update_id": 24099,
        "provider_chat_id": "-140001",
        "provider_user_id": "170001",
        "binding_id": binding_id,
        "custody_receipt_id": active_receipt_id,
        "binding_epoch": active_binding_epoch,
        "credential_epoch": active_cred_epoch,
        "grant_id": owner.root,
        "resource_id": "dev14.resource.a",
        "request_key": "req-w24-blocked",
        "create_effect": true,
    }))
    .expect("serialize blocked worker req");
    let (st, _, _) = raw_http_request(
        locked_addr,
        "POST",
        "/internal/worker/admit",
        &[("X-Worker-Session-Cookie", worker_cookie.as_str())],
        &w_req_blk,
    );
    assert_eq!(st, 503, "closed readiness barrier must block worker admit 503");
    let _ = stop_serve_with_sigterm(serve_locked_w, "serve-locked-c05-stop");

    let (ver_after_blk, payload_after_blk): (i64, String) = sqlx::query_as(
        "SELECT version, payload::text FROM dev11_mfa.state WHERE id = 'isolated-functional'",
    )
    .fetch_one(&pool)
    .await
    .expect("state after worker barrier");
    let events_after_blk = serde_json::from_str::<Value>(&payload_after_blk)
        .expect("parse state after blk")["event_inbox"]["records"]
        .as_object()
        .expect("records")
        .len();
    assert_eq!(ver_after_blk, ver_before_blk);
    assert_eq!(events_after_blk, events_before_blk);

    println!("DEV24_CRITERION_05=PASS");

    // =========================================================================
    // CRITERION 06: RuleSpec, Causal Budget, Automation & Kill Switch
    // =========================================================================
    // Observe the VERY inbox events persisted by live `genezis-core serve` in Criterion 05!
    let obs_greet = rules_ok(
        &app,
        json!({
            "kind": "observe",
            "source_event_id": inbox_event_id_1,
            "fixture": "MESSAGE_GREETING",
        }),
        &mut obs,
    )
    .await;
    let greeting_input_id = text(&obs_greet["input"], "id");
    assert_eq!(obs_greet["input"]["subject_id"], "170001");

    let obs_unk = rules_ok(
        &app,
        json!({
            "kind": "observe",
            "source_event_id": inbox_event_id_2,
            "fixture": "MESSAGE_GREETING",
        }),
        &mut obs,
    )
    .await;
    let unk_input_id = text(&obs_unk["input"], "id");
    assert_eq!(obs_unk["input"]["subject_id"], "170003");

    let rule_v1 = json!({
        "ruleId": "dev24.multi",
        "tenantId": tenant_a,
        "resourceId": "dev14.resource.a",
        "version": 1,
        "enabled": true,
        "trigger": "MESSAGE",
        "predicate": {"op": "eq", "field": "event.type", "value": "MESSAGE"},
        "actions": [
            {"type": "warn"},
            {"type": "review"},
            {"type": "restrict", "durationSeconds": 60, "dimension": "sendMessages"}
        ],
        "limitsVersion": 2,
    });
    rules_ok(
        &app,
        json!({"kind": "save", "rule_json": rule_v1.to_string()}),
        &mut obs,
    )
    .await;

    let outbox_before_preview =
        effects_ok(&app, json!({"kind": "list", "project_id": tenant_a}), &mut obs).await;
    let prev = rules_ok(
        &app,
        json!({
            "kind": "preview",
            "rules": [{"rule_id": "dev24.multi", "version": 1}],
            "input_id": greeting_input_id,
        }),
        &mut obs,
    )
    .await;
    assert_eq!(prev["mode"], "PREVIEW");
    assert_eq!(prev["effects_created"], 0);
    assert_eq!(
        effects_ok(&app, json!({"kind": "list", "project_id": tenant_a}), &mut obs).await,
        outbox_before_preview
    );

    // Execute automation (E1 reserve -> E2 complete) -> 3 intents committed.
    let exec_1 = detail(
        ok(app
            .execute_automation(
                0,
                json!({
                    "kind": "reserve",
                    "rule_id": "dev24.multi",
                    "version": 1,
                    "input_id": greeting_input_id,
                    "grant_id": owner.root,
                }),
            )
            .await),
        &mut obs,
        "execute_automation_v1",
    );
    assert_eq!(exec_1["commit"]["status"], "MATCH");
    assert_eq!(exec_1["items"].as_array().expect("items").len(), 3);
    assert_eq!(exec_1["root"]["intents_committed"], 3);
    let auto_op_0 = text(&exec_1["items"][0]["outbox"], "operation_id");
    let auto_op_1 = text(&exec_1["items"][1]["outbox"], "operation_id");

    // Causal dedup: repeat reserve -> no repeat causal budget / zero duplicate ops.
    let ops_after_v1 =
        effects_ok(&app, json!({"kind": "list", "project_id": tenant_a}), &mut obs).await;
    let dup_auto = auto_ok(
        &app,
        json!({
            "kind": "reserve",
            "rule_id": "dev24.multi",
            "version": 1,
            "input_id": greeting_input_id,
            "grant_id": owner.root,
        }),
        &mut obs,
    )
    .await;
    assert_eq!(dup_auto, exec_1);
    assert_eq!(
        effects_ok(&app, json!({"kind": "list", "project_id": tenant_a}), &mut obs).await,
        ops_after_v1
    );

    // Whole-plan-or-zero causal intent budget (v2=3 + v3=2 -> 8; v4=3 -> STOPPED INTENT_CAPACITY).
    for (ver, count) in [(2u64, 3usize), (3, 2)] {
        let mut next = rule_v1.clone();
        next["version"] = json!(ver);
        next["actions"] = json!(rule_v1["actions"].as_array().unwrap()[..count].to_vec());
        rules_ok(
            &app,
            json!({"kind": "save", "rule_json": next.to_string()}),
            &mut obs,
        )
        .await;
        let c = detail(
            ok(app
                .execute_automation(
                    0,
                    json!({
                        "kind": "reserve",
                        "rule_id": "dev24.multi",
                        "version": ver,
                        "input_id": greeting_input_id,
                        "grant_id": owner.root,
                    }),
                )
                .await),
            &mut obs,
            "execute_automation_fill",
        );
        assert_eq!(c["commit"]["status"], "MATCH");
    }
    let ops_before_overflow =
        effects_ok(&app, json!({"kind": "list", "project_id": tenant_a}), &mut obs).await;
    let mut rule_v4 = rule_v1.clone();
    rule_v4["version"] = json!(4);
    rules_ok(
        &app,
        json!({"kind": "save", "rule_json": rule_v4.to_string()}),
        &mut obs,
    )
    .await;
    let overflow = detail(
        ok(app
            .execute_automation(
                0,
                json!({
                    "kind": "reserve",
                    "rule_id": "dev24.multi",
                    "version": 4,
                    "input_id": greeting_input_id,
                    "grant_id": owner.root,
                }),
            )
            .await),
        &mut obs,
        "execute_automation_overflow",
    );
    assert_eq!(overflow["commit"]["status"], "STOPPED");
    assert_eq!(overflow["commit"]["reason"], "INTENT_CAPACITY");
    assert_eq!(overflow["commit"]["committed_intents"], 0);
    assert_eq!(
        effects_ok(&app, json!({"kind": "list", "project_id": tenant_a}), &mut obs).await,
        ops_before_overflow
    );

    // Run auto_op_0 -> CONFIRMED; run unknown-subject plan -> UNKNOWN; kill switch stops unsent auto_op_1.
    let run_0 = detail(ok(app.run_effect(0, &auto_op_0).await), &mut obs, "run_op0");
    assert_eq!(run_0["operation"]["status"], "CONFIRMED");

    let unk_plan = detail(
        ok(app
            .execute_automation(
                0,
                json!({
                    "kind": "reserve",
                    "rule_id": "dev24.multi",
                    "version": 1,
                    "input_id": unk_input_id,
                    "grant_id": owner.root,
                }),
            )
            .await),
        &mut obs,
        "execute_automation_unk",
    );
    let auto_unk_op = text(&unk_plan["items"][0]["outbox"], "operation_id");
    let run_u = detail(
        ok(app.run_effect(0, &auto_unk_op).await),
        &mut obs,
        "run_unk",
    );
    assert_eq!(run_u["operation"]["status"], "UNKNOWN");

    let kill_r = auto_ok(
        &app,
        json!({"kind": "kill_read", "resource_id": "dev14.resource.a"}),
        &mut obs,
    )
    .await;
    let kill_off = auto_ok(
        &app,
        json!({
            "kind": "kill",
            "resource_id": "dev14.resource.a",
            "expected_epoch": kill_r["kill"]["epoch"],
            "enabled": false,
        }),
        &mut obs,
    )
    .await;
    assert_eq!(kill_off["kill"]["enabled"], false);
    let blocked_1 = detail(
        ok(app.run_effect(0, &auto_op_1).await),
        &mut obs,
        "run_killed",
    );
    assert_eq!(blocked_1["dispatch"], "BLOCKED_CURRENT_SOURCE");
    let cancelled_1 = effects_ok(
        &app,
        json!({"kind": "read", "operation_id": auto_op_1}),
        &mut obs,
    )
    .await;
    assert_eq!(cancelled_1["operation"]["status"], "CANCELLED");
    assert_eq!(cancelled_1["adapter_calls"], 0);

    // UNKNOWN preserved after kill switch & refuses resend.
    let unk_after = effects_ok(
        &app,
        json!({"kind": "read", "operation_id": auto_unk_op}),
        &mut obs,
    )
    .await;
    assert_eq!(unk_after["operation"]["status"], "UNKNOWN");

    println!("DEV24_CRITERION_06=PASS");

    // =========================================================================
    // CRITERION 07: Support Tickets & Appeal Lifecycle (UNKNOWN Preserved)
    // =========================================================================
    let avail = support_ok(
        &app,
        0,
        json!({"kind": "availability", "community_id": "dev20-community"}),
        &mut obs,
    )
    .await;
    assert_eq!(avail["availability"]["time_zone"], "UTC");

    let created_t = support_ok(
        &app,
        0,
        json!({
            "kind": "create",
            "input": {
                "community_id": "dev20-community",
                "kind": "APPEAL",
                "restriction_id": "dev20-own-measure-a",
                "body": SENSITIVE_TICKET_BODY,
                "expected_version": 1,
                "idempotency_key": "dev24.ticket.appeal.1",
            }
        }),
        &mut obs,
    )
    .await;
    let ticket_id = text(&created_t["mutation"]["receipt"], "ticket_id");
    let mut ticket = support_ok(
        &app,
        0,
        json!({"kind": "read", "ticket_id": ticket_id, "view": "OWN"}),
        &mut obs,
    )
    .await["ticket"]
        .clone();
    assert_eq!(ticket["state"], "OPEN");
    assert_eq!(ticket["basis"]["external_state"], "UNKNOWN");
    let basis_snapshot = ticket["basis"].clone();

    // Assign staff -> start_review -> STAFF_ONLY note + PUBLIC reply.
    support_ok(
        &app,
        1,
        json!({
            "kind": "mutate",
            "input": {
                "ticket_id": ticket_id,
                "expected_version": ticket["version"],
                "idempotency_key": "dev24.ticket.assign",
                "mutation": {
                    "kind": "assign",
                    "assignee_id": staff.subject,
                    "reason_code": "DEV24_ASSIGN",
                }
            }
        }),
        &mut obs,
    )
    .await;
    ticket = support_ok(
        &app,
        1,
        json!({"kind": "read", "ticket_id": ticket_id, "view": "QUEUE"}),
        &mut obs,
    )
    .await["ticket"]
        .clone();

    support_ok(
        &app,
        1,
        json!({
            "kind": "mutate",
            "input": {
                "ticket_id": ticket_id,
                "expected_version": ticket["version"],
                "idempotency_key": "dev24.ticket.review",
                "mutation": {"kind": "start_review"},
            }
        }),
        &mut obs,
    )
    .await;
    ticket = support_ok(
        &app,
        1,
        json!({"kind": "read", "ticket_id": ticket_id, "view": "QUEUE"}),
        &mut obs,
    )
    .await["ticket"]
        .clone();

    support_ok(
        &app,
        1,
        json!({
            "kind": "reply",
            "input": {
                "ticket_id": ticket_id,
                "expected_version": ticket["version"],
                "idempotency_key": "dev24.ticket.staff_note",
                "body": SENSITIVE_STAFF_NOTE,
                "visibility": "STAFF_ONLY",
            }
        }),
        &mut obs,
    )
    .await;
    ticket = support_ok(
        &app,
        1,
        json!({"kind": "read", "ticket_id": ticket_id, "view": "QUEUE"}),
        &mut obs,
    )
    .await["ticket"]
        .clone();

    support_ok(
        &app,
        1,
        json!({
            "kind": "reply",
            "input": {
                "ticket_id": ticket_id,
                "expected_version": ticket["version"],
                "idempotency_key": "dev24.ticket.public_reply",
                "body": "Synthetic public reply for DEV-24",
                "visibility": "PUBLIC",
            }
        }),
        &mut obs,
    )
    .await;
    ticket = support_ok(
        &app,
        1,
        json!({"kind": "read", "ticket_id": ticket_id, "view": "QUEUE"}),
        &mut obs,
    )
    .await["ticket"]
        .clone();

    // STAFF_ONLY hidden from OWN view, visible on QUEUE view.
    let own_msgs = support_pages(&app, 0, &ticket_id, "OWN", "messages", 1, &mut obs).await;
    assert_eq!(own_msgs.len(), 2);
    assert!(own_msgs.iter().all(|m| m["visibility"] == "PUBLIC"));
    assert!(own_msgs.iter().all(|m| m["body"] != SENSITIVE_STAFF_NOTE));
    let queue_msgs = support_pages(&app, 1, &ticket_id, "QUEUE", "messages", 1, &mut obs).await;
    assert_eq!(queue_msgs.len(), 3);
    assert!(queue_msgs.iter().any(|m| m["visibility"] == "STAFF_ONLY"));

    // Appeal review -> resolve -> close; basis UNKNOWN never overwritten.
    support_ok(
        &app,
        1,
        json!({
            "kind": "mutate",
            "input": {
                "ticket_id": ticket_id,
                "expected_version": ticket["version"],
                "idempotency_key": "dev24.ticket.appeal_review",
                "mutation": {
                    "kind": "appeal_review",
                    "decision": "UPHOLD",
                    "reason_code": "SYNTHETIC_UPHOLD",
                }
            }
        }),
        &mut obs,
    )
    .await;
    ticket = support_ok(
        &app,
        1,
        json!({"kind": "read", "ticket_id": ticket_id, "view": "QUEUE"}),
        &mut obs,
    )
    .await["ticket"]
        .clone();

    support_ok(
        &app,
        1,
        json!({
            "kind": "mutate",
            "input": {
                "ticket_id": ticket_id,
                "expected_version": ticket["version"],
                "idempotency_key": "dev24.ticket.resolve",
                "mutation": {
                    "kind": "resolve",
                    "outcome": "UPHELD",
                    "participant_reason": "Synthetic recorded appeal decision",
                }
            }
        }),
        &mut obs,
    )
    .await;
    ticket = support_ok(
        &app,
        1,
        json!({"kind": "read", "ticket_id": ticket_id, "view": "QUEUE"}),
        &mut obs,
    )
    .await["ticket"]
        .clone();
    assert_eq!(ticket["state"], "RESOLVED");

    support_ok(
        &app,
        1,
        json!({
            "kind": "mutate",
            "input": {
                "ticket_id": ticket_id,
                "expected_version": ticket["version"],
                "idempotency_key": "dev24.ticket.close",
                "mutation": {"kind": "close"},
            }
        }),
        &mut obs,
    )
    .await;
    ticket = support_ok(
        &app,
        1,
        json!({"kind": "read", "ticket_id": ticket_id, "view": "QUEUE"}),
        &mut obs,
    )
    .await["ticket"]
        .clone();
    assert_eq!(ticket["state"], "CLOSED");
    assert_eq!(ticket["basis"], basis_snapshot);
    assert_eq!(ticket["basis"]["external_state"], "UNKNOWN");

    println!("DEV24_CRITERION_07=PASS");

    // =========================================================================
    // CRITERION 08: Separate OP Requester/Authorizer, Linked OP_CASE, JIT,
    //               Redacted Diagnostics, Scope & Revocation Denials
    // =========================================================================
    let res_a = "dev14.resource.a";
    let res_b = "dev14.resource.b";
    detail(
        ok(app
            .op_seed_trust(
                vec![tenant_a.clone()],
                vec![res_a.to_owned(), res_b.to_owned()],
            )
            .await),
        &mut obs,
        "op_seed_trust",
    );

    let req_chal = op_auth_ok(
        &app,
        json!({"kind": "login_begin", "roster_id": "dev21.roster.requester.1"}),
        &mut obs,
    )
    .await;
    // uv: false must fail closed.
    let uv_false = ok(app
        .op_auth(json!({
            "kind": "login_complete",
            "op_slot": 0,
            "challenge_id": req_chal["challenge_id"],
            "uv": false,
        }))
        .await);
    assert_eq!(uv_false["status"], "DENIED");

    let req_chal2 = op_auth_ok(
        &app,
        json!({"kind": "login_begin", "roster_id": "dev21.roster.requester.1"}),
        &mut obs,
    )
    .await;
    op_auth_ok(
        &app,
        json!({
            "kind": "login_complete",
            "op_slot": 0,
            "challenge_id": req_chal2["challenge_id"],
            "uv": true,
        }),
        &mut obs,
    )
    .await;
    let auth_chal = op_auth_ok(
        &app,
        json!({"kind": "login_begin", "roster_id": "dev21.roster.authorizer.1"}),
        &mut obs,
    )
    .await;
    op_auth_ok(
        &app,
        json!({
            "kind": "login_complete",
            "op_slot": 1,
            "challenge_id": auth_chal["challenge_id"],
            "uv": true,
        }),
        &mut obs,
    )
    .await;

    let op_opened = op_case_ok(
        &app,
        0,
        json!({
            "kind": "open_case",
            "input": {
                "scope": {
                    "kind": "TENANT_CASE",
                    "tenant_id": tenant_a,
                    "ticket_id": ticket_id,
                    "resource_ids": [res_a],
                },
                "reason_code": "TICKET_DIAGNOSTICS",
                "requested_actions": ["DIAGNOSTICS_READ"],
                "duration_seconds": 1800,
                "idempotency_key": "dev24.op.open.case",
            }
        }),
        &mut obs,
    )
    .await;
    let op_case_id = text(&op_opened["case"], "id");

    let jit_req_proof = op_step_up_proof(
        &app,
        0,
        json!({
            "target": "jit_request",
            "case_id": op_case_id,
            "requested_duration_seconds": 300,
            "expected_version": 1,
        }),
        &mut obs,
    )
    .await;
    let jit_req = op_case_ok(
        &app,
        0,
        json!({
            "kind": "request_jit",
            "input": {
                "case_id": op_case_id,
                "requested_duration_seconds": 300,
                "proof_id": jit_req_proof,
                "idempotency_key": "dev24.op.req.jit",
            }
        }),
        &mut obs,
    )
    .await;
    assert_eq!(jit_req["grant"]["state"], "PENDING");
    let op_grant_id = text(&jit_req["grant"], "id");

    // Diagnostics MUST be denied while JIT is PENDING.
    let pending_deny = ok(app
        .op_read(
            0,
            json!({
                "kind": "diagnostics_read",
                "case_id": op_case_id,
                "grant_id": op_grant_id,
                "ticket_id": ticket_id,
                "resource_id": res_a,
                "limit": 10,
                "cursor": null,
            }),
        )
        .await);
    assert_eq!(pending_deny["status"], "DENIED");

    // Self-approval by requester (op_slot 0) MUST fail closed.
    let self_proof = op_step_up_proof(
        &app,
        0,
        json!({
            "target": "jit_decide",
            "case_id": op_case_id,
            "grant_id": op_grant_id,
            "approve": true,
            "expected_version": 1,
        }),
        &mut obs,
    )
    .await;
    let self_deny = ok(app
        .op_case(
            0,
            json!({
                "kind": "decide_jit",
                "input": {
                    "grant_id": op_grant_id,
                    "approve": true,
                    "expected_version": 1,
                    "proof_id": self_proof,
                    "idempotency_key": "dev24.op.self.approve",
                }
            }),
        )
        .await);
    assert_eq!(self_deny["status"], "DENIED");

    // Independent approval by distinct authorizer (op_slot 1) -> ACTIVE.
    let decide_proof = op_step_up_proof(
        &app,
        1,
        json!({
            "target": "jit_decide",
            "case_id": op_case_id,
            "grant_id": op_grant_id,
            "approve": true,
            "expected_version": 1,
        }),
        &mut obs,
    )
    .await;
    let decided = op_case_ok(
        &app,
        1,
        json!({
            "kind": "decide_jit",
            "input": {
                "grant_id": op_grant_id,
                "approve": true,
                "expected_version": 1,
                "proof_id": decide_proof,
                "idempotency_key": "dev24.op.decide.jit",
            }
        }),
        &mut obs,
    )
    .await;
    assert_eq!(decided["grant"]["state"], "ACTIVE");

    // Scoped redacted diagnostics read succeeds with zero sensitive leakage.
    let diag = op_read_ok(
        &app,
        0,
        json!({
            "kind": "diagnostics_read",
            "case_id": op_case_id,
            "grant_id": op_grant_id,
            "ticket_id": ticket_id,
            "resource_id": res_a,
            "limit": 10,
            "cursor": null,
        }),
        &mut obs,
    )
    .await;
    let diag_rows = diag["page"]["rows"].as_array().expect("diag rows");
    assert!(!diag_rows.is_empty());
    let diag_wire = serde_json::to_string(&diag["page"]).expect("serialize diag");
    assert!(!diag_wire.contains(SENSITIVE_TICKET_BODY));
    assert!(!diag_wire.contains(SENSITIVE_STAFF_NOTE));
    assert!(!diag_wire.contains("STAFF_ONLY"));

    // Foreign scope (res_b) denied.
    let foreign_diag = ok(app
        .op_read(
            0,
            json!({
                "kind": "diagnostics_read",
                "case_id": op_case_id,
                "grant_id": op_grant_id,
                "ticket_id": ticket_id,
                "resource_id": res_b,
                "limit": 10,
                "cursor": null,
            }),
        )
        .await);
    assert_eq!(foreign_diag["status"], "DENIED");

    // Revoke JIT -> diagnostics immediately denied!
    let rev_proof = op_step_up_proof(
        &app,
        1,
        json!({
            "target": "jit_revoke",
            "case_id": op_case_id,
            "grant_id": op_grant_id,
            "expected_version": 2,
        }),
        &mut obs,
    )
    .await;
    let rev_jit = op_case_ok(
        &app,
        1,
        json!({
            "kind": "revoke_jit",
            "input": {
                "grant_id": op_grant_id,
                "expected_version": 2,
                "proof_id": rev_proof,
                "idempotency_key": "dev24.op.revoke.jit",
            }
        }),
        &mut obs,
    )
    .await;
    assert_eq!(rev_jit["grant"]["state"], "REVOKED");
    let post_rev_diag = ok(app
        .op_read(
            0,
            json!({
                "kind": "diagnostics_read",
                "case_id": op_case_id,
                "grant_id": op_grant_id,
                "ticket_id": ticket_id,
                "resource_id": res_a,
                "limit": 10,
                "cursor": null,
            }),
        )
        .await);
    assert_eq!(post_rev_diag["status"], "DENIED");

    // Tenant session rejected on OP diagnostics route (handler_calls == 0).
    let tenant_op_diag = ok(app
        .attempt_op_with_tenant_session(
            1,
            json!({
                "kind": "diagnostics_read",
                "case_id": op_case_id,
                "grant_id": op_grant_id,
                "ticket_id": ticket_id,
                "resource_id": res_a,
                "limit": 5,
                "cursor": null,
            }),
        )
        .await);
    assert_eq!(tenant_op_diag["status"], "DENIED");
    assert_eq!(tenant_op_diag["handler_calls"], 0);
    assert_eq!(tenant_op_diag["execution_entered"], false);

    println!("DEV24_CRITERION_08=PASS");

    // =========================================================================
    // CRITERION 09: Privacy Data Register, Redacted Export, Correction/Deletion,
    //               B22-01, TENANT/GLOBAL_OWNER Separation, Cold Restore B22-02
    //               & Live `genezis-core serve` 503 -> Valid Reopen
    // =========================================================================
    let tenant_scope = json!({"kind": "TENANT", "tenant_id": tenant_a});
    let global_scope = json!({"kind": "GLOBAL_OWNER"});

    let reg = privacy_ok(&app, 0, json!({"kind": "register_summary"}), &mut obs).await;
    assert_eq!(reg["category_count"], 11);
    privacy_denied(
        &app,
        0,
        json!({
            "kind": "register_check",
            "category": "CREDENTIAL",
            "usage": "EXPORT",
            "scope_kind": "DEPLOYMENT_CUSTODY",
            "purpose": "AUTHENTICATION_CUSTODY",
        }),
        &mut obs,
    )
    .await;

    let clock_probe = privacy_ok(
        &app,
        0,
        json!({
            "kind": "register_retention_check",
            "category": "DRAFT",
            "reference_ts": 1_700_000_000i64,
        }),
        &mut obs,
    )
    .await;
    let base_ts = clock_probe["checked_at"].as_i64().expect("db clock");

    // TENANT vs GLOBAL_OWNER separation + OP denied on privacy export.
    privacy_ok(
        &app,
        3,
        json!({
            "kind": "seed_global_profile",
            "display_name": "DEV24 Outsider Global Profile",
            "bio": "Preserved across tenant actions",
            "clock_override": base_ts,
        }),
        &mut obs,
    )
    .await;
    let op_on_priv = ok(app
        .privacy_op_export_attempt(
            0,
            json!({
                "kind": "export_request",
                "scope": tenant_scope,
                "from_ts": base_ts,
                "to_ts": base_ts + 60,
                "expected_version": 1,
                "idempotency_key": "dev24.exp.deny.op",
                "clock_override": base_ts + 10,
            }),
        )
        .await);
    assert_eq!(op_on_priv["status"], "DENIED");
    assert_eq!(op_on_priv["handler_calls"], 0);
    assert_eq!(op_on_priv["execution_entered"], false);

    // Seed credential + security audit + submission -> correct -> export -> redacted ZIP download.
    privacy_ok(
        &app,
        0,
        json!({
            "kind": "seed_credential",
            "tenant_id": tenant_a,
            "raw_secret_marker": CRED_MARKER_A,
            "clock_override": base_ts + 5,
        }),
        &mut obs,
    )
    .await;
    privacy_ok(
        &app,
        0,
        json!({
            "kind": "seed_security_audit",
            "tenant_id": tenant_a,
            "action": "DEV24_SECURITY_CHECK",
            "clock_override": base_ts + 5,
        }),
        &mut obs,
    )
    .await;
    let sub1 = privacy_ok(
        &app,
        0,
        json!({
            "kind": "seed_submission",
            "tenant_id": tenant_a,
            "choice_id": "choice_v1",
            "answer_text": "Initial DEV24 answer",
            "internal_custody_note": CUSTODY_NOTE_MARKER,
            "retention_anchor_at": base_ts + 15,
            "clock_override": base_ts + 15,
        }),
        &mut obs,
    )
    .await;
    let sub1_id = text(&sub1, "submission_id");

    let corr = privacy_ok(
        &app,
        0,
        json!({
            "kind": "correct_submission",
            "scope": tenant_scope,
            "submission_id": sub1_id,
            "new_choice_id": "choice_v2_corrected",
            "new_answer_text": "Corrected DEV24 answer",
            "expected_version": 1,
            "reason_code": "USER_FIX",
            "idempotency_key": "dev24.corr.1",
            "clock_override": base_ts + 16,
        }),
        &mut obs,
    )
    .await;
    assert_eq!(corr["state"], "CORRECTED");
    assert_eq!(corr["version"], 2);
    let corr_id = text(&corr, "correction_id");
    let corr_wm = privacy_ok(
        &app,
        0,
        json!({
            "kind": "get_correction_watermark",
            "scope": tenant_scope,
            "correction_id": corr_id,
        }),
        &mut obs,
    )
    .await;
    let corr_wm_id = text(&corr_wm, "watermark_id");
    privacy_ok(
        &app,
        0,
        json!({"kind": "run_four_cleanup_consumers", "watermark_id": corr_wm_id, "clock_override": base_ts + 17}),
        &mut obs,
    )
    .await;
    privacy_ok(
        &app,
        0,
        json!({"kind": "run_restore_consumer_ack", "watermark_id": corr_wm_id, "clock_override": base_ts + 17}),
        &mut obs,
    )
    .await;
    let corr_q5 = privacy_ok(
        &app,
        0,
        json!({"kind": "evaluate_quorum", "watermark_id": corr_wm_id, "require_restore_lane": true}),
        &mut obs,
    )
    .await;
    assert_eq!(corr_q5["confirmed"], true);

    let exp_req = privacy_ok(
        &app,
        0,
        json!({
            "kind": "export_request",
            "scope": tenant_scope,
            "from_ts": base_ts + 10,
            "to_ts": base_ts + 60,
            "expected_version": 1,
            "idempotency_key": "dev24.exp.req.1",
            "clock_override": base_ts + 20,
        }),
        &mut obs,
    )
    .await;
    let exp_id = text(&exp_req, "export_id");
    let exp_mat = privacy_ok(
        &app,
        0,
        json!({
            "kind": "export_materialize",
            "export_id": exp_id,
            "clock_override": base_ts + 22,
        }),
        &mut obs,
    )
    .await;
    let expected_sha = text(&exp_mat, "artifact_sha256");
    let rcpt = privacy_ok(
        &app,
        0,
        json!({
            "kind": "export_download_issue",
            "scope": tenant_scope,
            "export_id": exp_id,
            "expected_version": 2,
            "idempotency_key": "dev24.exp.rcpt.1",
            "clock_override": base_ts + 23,
        }),
        &mut obs,
    )
    .await;
    let rcpt_id = text(&rcpt, "download_receipt_id");
    let dl = detail(
        ok(app.privacy_download_at(0, &rcpt_id, Some(base_ts + 24)).await),
        &mut obs,
        "privacy_download",
    );
    assert_eq!(dl["content_type"], "application/zip");
    assert_eq!(dl["cache_control"], "private, no-store");
    assert_eq!(dl["zip_magic_ok"], true);
    assert_eq!(dl["artifact_sha256"], expected_sha);
    let dl_wire = serde_json::to_string(&dl).expect("serialize dl");
    assert!(!dl_wire.contains(CRED_MARKER_A));
    assert!(!dl_wire.contains(CUSTODY_NOTE_MARKER));
    assert!(!dl_wire.contains("DEV24_SECURITY_CHECK"));
    // Single-use replay denied.
    assert_eq!(
        ok(app.privacy_download_at(0, &rcpt_id, Some(base_ts + 25)).await)["status"],
        "DENIED"
    );

    // Deletion -> immediate hide + B22-01 (DELETION_PENDING until 5-lane quorum).
    privacy_ok(
        &app,
        2,
        json!({
            "kind": "seed_global_profile",
            "display_name": "DEV24 Member2 Profile",
            "bio": "Deleted with B22-01 5-lane check",
            "clock_override": base_ts + 30,
        }),
        &mut obs,
    )
    .await;
    let s2_del = privacy_ok(
        &app,
        2,
        json!({
            "kind": "delete_global_profile",
            "expected_version": 1,
            "idempotency_key": "dev24.s2.del.prof",
            "clock_override": base_ts + 31,
        }),
        &mut obs,
    )
    .await;
    assert_eq!(s2_del["state"], "DELETION_PENDING");
    let s2_corr_id = text(&s2_del, "correction_id");
    let s2_wm_id = text(&s2_del, "watermark_id");
    privacy_denied(
        &app,
        2,
        json!({"kind": "read_global_profile", "scope": global_scope, "clock_override": base_ts + 31}),
        &mut obs,
    )
    .await;
    privacy_ok(
        &app,
        2,
        json!({"kind": "run_four_cleanup_consumers", "watermark_id": s2_wm_id, "clock_override": base_ts + 32}),
        &mut obs,
    )
    .await;
    let s2_st_4 = privacy_ok(
        &app,
        2,
        json!({
            "kind": "read_global_profile_deletion_status",
            "scope": global_scope,
            "correction_id": s2_corr_id,
        }),
        &mut obs,
    )
    .await;
    assert_eq!(s2_st_4["state"], "DELETION_PENDING");
    assert_eq!(s2_st_4["remaining_consumers"], json!(["RESTORE"]));
    privacy_ok(
        &app,
        2,
        json!({"kind": "run_restore_consumer_ack", "watermark_id": s2_wm_id, "clock_override": base_ts + 33}),
        &mut obs,
    )
    .await;
    let s2_q5 = privacy_ok(
        &app,
        2,
        json!({"kind": "evaluate_quorum", "watermark_id": s2_wm_id, "require_restore_lane": true}),
        &mut obs,
    )
    .await;
    assert_eq!(s2_q5["confirmed"], true);

    // Cold restore + B22-02 inside DemoApp (mandatory multi-target restore barrier).
    let sub_del_post = privacy_ok(
        &app,
        0,
        json!({
            "kind": "seed_submission",
            "tenant_id": tenant_a,
            "choice_id": "choice_no_resurrect",
            "answer_text": "Must stay deleted after restore",
            "retention_anchor_at": base_ts + 40,
            "clock_override": base_ts + 40,
        }),
        &mut obs,
    )
    .await;
    let sub_del_post_id = text(&sub_del_post, "submission_id");
    let s0_prof = privacy_ok(
        &app,
        0,
        json!({
            "kind": "seed_global_profile",
            "display_name": "DEV24 Owner Profile",
            "bio": "Deleted after snapshot",
            "clock_override": base_ts + 40,
        }),
        &mut obs,
    )
    .await;
    let s0_prof_id = text(&s0_prof, "profile_id");
    privacy_ok(
        &app,
        0,
        json!({"kind": "capture_snapshot", "snapshot_id": "snap-dev24-1", "clock_override": base_ts + 45}),
        &mut obs,
    )
    .await;
    privacy_ok(
        &app,
        0,
        json!({
            "kind": "delete_submission",
            "scope": tenant_scope,
            "submission_id": sub_del_post_id,
            "expected_version": 1,
            "reason_code": "POST_SNAP_DEL",
            "idempotency_key": "dev24.del.post.sub",
            "clock_override": base_ts + 50,
        }),
        &mut obs,
    )
    .await;
    privacy_ok(
        &app,
        0,
        json!({
            "kind": "delete_global_profile",
            "expected_version": 1,
            "idempotency_key": "dev24.del.post.prof",
            "clock_override": base_ts + 51,
        }),
        &mut obs,
    )
    .await;
    privacy_ok(&app, 2, json!({"kind": "external_revoke_session"}), &mut obs).await;

    let restored = privacy_ok(
        &app,
        0,
        json!({"kind": "restore_snapshot", "snapshot_id": "snap-dev24-1", "clock_override": base_ts + 55}),
        &mut obs,
    )
    .await;
    assert_eq!(restored["status"], "RESTORE_LOCKED");
    assert_eq!(restored["ready_acknowledged"], false);
    let targets = restored["required_restore_targets"]
        .as_array()
        .expect("required_restore_targets");
    assert_eq!(targets.len(), 2);
    let wm_t1 = targets
        .iter()
        .find(|t| t["target_id"] == sub_del_post_id)
        .and_then(|t| t["required_watermark_id"].as_str())
        .expect("wm t1")
        .to_owned();
    let wm_t2 = targets
        .iter()
        .find(|t| t["target_id"] == s0_prof_id)
        .and_then(|t| t["required_watermark_id"].as_str())
        .expect("wm t2")
        .to_owned();

    // B22-02: only 1 of 2 targets confirmed -> reopen denied!
    privacy_ok(
        &app,
        0,
        json!({"kind": "run_four_cleanup_consumers", "watermark_id": wm_t1, "clock_override": base_ts + 56}),
        &mut obs,
    )
    .await;
    privacy_ok(
        &app,
        0,
        json!({"kind": "run_restore_consumer_ack", "watermark_id": wm_t1, "clock_override": base_ts + 57}),
        &mut obs,
    )
    .await;
    privacy_denied(
        &app,
        0,
        json!({"kind": "attempt_restore_reopen", "clock_override": base_ts + 57}),
        &mut obs,
    )
    .await;

    // Complete 5 lanes on Target 2 -> reopen succeeds, zero resurrection!
    privacy_ok(
        &app,
        0,
        json!({"kind": "run_four_cleanup_consumers", "watermark_id": wm_t2, "clock_override": base_ts + 58}),
        &mut obs,
    )
    .await;
    privacy_ok(
        &app,
        0,
        json!({"kind": "run_restore_consumer_ack", "watermark_id": wm_t2, "clock_override": base_ts + 59}),
        &mut obs,
    )
    .await;
    let app_reopened = privacy_ok(
        &app,
        0,
        json!({"kind": "attempt_restore_reopen", "clock_override": base_ts + 60}),
        &mut obs,
    )
    .await;
    assert_eq!(app_reopened["reopened"], true);
    assert_eq!(app_reopened["status"], "NORMAL");
    privacy_denied(
        &app,
        0,
        json!({
            "kind": "read_submission",
            "scope": tenant_scope,
            "submission_id": sub_del_post_id,
            "clock_override": base_ts + 61,
        }),
        &mut obs,
    )
    .await;
    privacy_denied(
        &app,
        0,
        json!({"kind": "read_global_profile", "scope": global_scope, "clock_override": base_ts + 61}),
        &mut obs,
    )
    .await;

    // Live `--release genezis-core serve` Post-Cold Restore (503 RESTORE_LOCKED -> valid ACK reopen -> 200 READY).
    let rec_dir = work_dir.join("recovery-live");
    let rec_storage = rec_dir.join("storage");
    fs::create_dir_all(&rec_storage).expect("rec storage dir");
    let rec_state_path = rec_dir.join("recovery-state.json");
    let mut rec_store = RecoveryControlStore::genesis();
    rec_store.pinned_ack_public_key_b64 = Some(ack_pk_b64);
    let drill_ids = rec_store
        .seed_restore_drill_fixture(&rec_storage, "snap-dev24-live", now_unix_secs() - 60)
        .expect("seed live restore drill");
    rec_store.save(&rec_state_path).expect("save rec state");

    let snap_file = rec_storage.join("snapshots/snap-dev24-live.json");
    let ext_ctrl = rec_storage.join("control/external_control.json");
    let rec_case = "case-dev24-cold-1";
    let rec_lease = "lease-dev24-cold-1";
    let rnow = now_unix_secs();
    let restore_auth_path = rec_dir.join("auth-restore.json");
    write_json_private(
        &restore_auth_path,
        &sign_recovery_operation_auth(
            "restore",
            DEPLOYMENT_ID,
            rec_case,
            rec_lease,
            "snap-dev24-live",
            rnow - 10,
            rnow + 600,
            RECOVERY_ACK_SEED,
        )
        .expect("sign restore auth"),
    );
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
            ext_ctrl.to_str().unwrap(),
            "--recovery-trust",
            recovery_trust_path.to_str().unwrap(),
            "--recovery-auth-fd",
            restore_auth_path.to_str().unwrap(),
            "--deployment-id",
            DEPLOYMENT_ID,
        ],
        &[],
    );
    assert_eq!(code, EXIT_OK, "live recovery restore failed: {stderr}");
    let r_val = parse_json_stdout(&stdout, "live recovery restore");
    assert_eq!(r_val["state"], "RESTORE_LOCKED");
    let target_set_sha = text(&r_val, "target_set_sha256");

    sqlx::query(
        "UPDATE recovery_control \
         SET state = 'RESTORE_LOCKED', generation = 2, fence = 1, \
             case_id = $1, lease_id = $2, cold_restore_ever_started = TRUE \
         WHERE singleton = TRUE",
    )
    .bind(rec_case)
    .bind(rec_lease)
    .execute(&pool)
    .await
    .expect("update recovery_control post-cold");

    let rec_addr: SocketAddr = format!("127.0.0.1:{}", allocate_loopback_port())
        .parse()
        .expect("rec serve addr");
    let mut serve_rec = spawn_serve(
        &core_bin,
        "all",
        &cfg_all_v1_path,
        &b2.release_dir,
        &b2.authorization_path,
        &b2.release_trust_path,
        rec_addr,
        &ca_cert,
        &db_dsn,
        Some(&adapter_file),
        None,
        Some(&rec_state_path),
        Some(&recovery_trust_path),
        Some(&op_store_path),
        Some(DEPLOYMENT_ID),
        Some(&bootstrap_secrets_dir),
        Some(&byob_custody_root),
    );
    wait_for_live(&mut serve_rec, rec_addr, "serve-dev24-rec");
    let (st, _, _) = raw_http_request(rec_addr, "GET", "/health/ready", &[], b"");
    assert_eq!(st, 503, "live serve must return 503 while RESTORE_LOCKED");
    let (st, _, _) = raw_http_request(
        rec_addr,
        "POST",
        "/v2/bootstrap/admit",
        &[],
        br#"{"request_id":"req-bs24-rec-blk","idempotency_key":"idem-bs24-rec-blk","admission_source":"valid","participant_slot":17}"#,
    );
    assert_eq!(st, 503);
    let (st, _, _) = raw_http_request(
        rec_addr,
        "POST",
        "/internal/worker/admit",
        &[("X-Worker-Session-Cookie", worker_cookie.as_str())],
        &w_req_1,
    );
    assert_eq!(st, 503);

    // Complete 5 lanes on BOTH mandatory targets in RecoveryControlStore + signed ACK reopen.
    let mut loaded = RecoveryControlStore::load(&rec_state_path).expect("load rec store");
    let wm_sub = loaded
        .required_targets
        .iter()
        .find(|t| t.target_kind == "ANSWER_SUBMISSION")
        .expect("sub target")
        .required_watermark_id
        .clone();
    let wm_prof = loaded
        .required_targets
        .iter()
        .find(|t| t.target_kind == "GLOBAL_PROFILE")
        .expect("prof target")
        .required_watermark_id
        .clone();
    let lts = now_unix_secs();
    loaded
        .run_restore_consumer_lanes(&rec_storage, &wm_sub, true, lts)
        .expect("5 lanes sub");
    loaded
        .run_restore_consumer_lanes(&rec_storage, &wm_prof, true, lts + 2)
        .expect("5 lanes prof");
    loaded.save(&rec_state_path).expect("save completed lanes");

    let reopen_auth_path = rec_dir.join("auth-reopen.json");
    write_json_private(
        &reopen_auth_path,
        &sign_recovery_operation_auth(
            "reopen",
            DEPLOYMENT_ID,
            rec_case,
            rec_lease,
            &target_set_sha,
            rnow - 10,
            rnow + 600,
            RECOVERY_ACK_SEED,
        )
        .expect("sign reopen auth"),
    );
    let valid_ack_path = rec_dir.join("ack-valid.json");
    write_json_private(
        &valid_ack_path,
        &sign_recovery_ready_ack(
            2,
            1,
            rec_case,
            &target_set_sha,
            true,
            &now_utc_str(),
            "cold-controller-dev24",
            RECOVERY_ACK_SEED,
        )
        .expect("sign valid ack"),
    );
    let (code, _, stderr) = run_cli(
        &core_bin,
        &[
            "recovery",
            "reopen",
            "--state",
            rec_state_path.to_str().unwrap(),
            "--ext-control",
            ext_ctrl.to_str().unwrap(),
            "--recovery-trust",
            recovery_trust_path.to_str().unwrap(),
            "--recovery-auth-fd",
            reopen_auth_path.to_str().unwrap(),
            "--deployment-id",
            DEPLOYMENT_ID,
        ],
        &[],
    );
    assert_eq!(code, EXIT_OK, "advance REOPEN_PENDING failed: {stderr}");
    let (st, _, _) = raw_http_request(rec_addr, "GET", "/health/ready", &[], b"");
    assert_eq!(st, 503, "REOPEN_PENDING without ACK must remain 503");

    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &[
            "recovery",
            "reopen",
            "--state",
            rec_state_path.to_str().unwrap(),
            "--ext-control",
            ext_ctrl.to_str().unwrap(),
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
    assert_eq!(code, EXIT_OK, "signed ACK reopen failed: {stderr}");
    assert_eq!(parse_json_stdout(&stdout, "reopen")["state"], "NORMAL");

    // Verify zero resurrection in authoritative recovery status + live serve flips to 200 READY!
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

    let (st, _, body) = raw_http_request(rec_addr, "GET", "/health/ready", &[], b"");
    assert_eq!(st, 200, "live serve must reopen to 200 READY after valid ACK");
    let r_open: Value = serde_json::from_slice(&body).expect("postcold ready");
    assert_eq!(r_open["status"], "READY");
    assert_eq!(r_open["post_cold"], true);

    let _ = stop_serve_with_sigterm(serve_rec, "serve-dev24-rec-stop");

    println!("DEV24_CRITERION_09=PASS");

    // =========================================================================
    // CRITERION 10: All 5 Readiness Surfaces, B23-01..03 Config Socket &
    //               Release Switch/Rollback, Budget & Launch Gates, SIGTERM
    //               Drain & End-to-End Secret Leak Verification
    // =========================================================================
    // Reset PG recovery_control to clean post-cold reopened state isn't needed for main_addr
    // because we can verify OpEntry HTTP + config socket + release switch + ops directly.
    // Wait: restore recovery_control back to clean genesis? No — `main_addr` uses DB recovery_control!
    // Check: when we updated `recovery_control` in PG in C09, `main_addr` has no `--recovery-state`,
    // so `main_addr`'s live DB probe sees `db_cold_restore_ever_started = true`!
    // Spawn a dedicated serve for C10 config-socket with `--recovery-state rec_state_path --recovery-trust recovery_trust_path`
    // (which has valid post-cold ACK -> ALL 5 surfaces OPEN!).
    let main_outcome = stop_serve_with_sigterm(serve_main, "serve-dev24-main-sigterm");
    assert_eq!(main_outcome["exit_code"], 0);
    assert_eq!(main_outcome["external_effects_enabled"], false);
    assert_eq!(main_outcome["startup_readiness"]["surface"], "ProductStartup");
    assert_eq!(main_outcome["startup_readiness"]["ready"], true);

    // Spawn post-cold-reopened serve with 0600 --config-socket + all 5 surfaces live!
    let c10_addr: SocketAddr = format!("127.0.0.1:{}", allocate_loopback_port())
        .parse()
        .expect("c10 addr");
    let c10_sock = work_dir.join("c10-config.sock");
    let mut serve_c10 = spawn_serve(
        &core_bin,
        "all",
        &cfg_all_v1_path,
        &b2.release_dir,
        &b2.authorization_path,
        &b2.release_trust_path,
        c10_addr,
        &ca_cert,
        &db_dsn,
        Some(&adapter_file),
        Some(&c10_sock),
        Some(&rec_state_path),
        Some(&recovery_trust_path),
        Some(&op_store_path),
        Some(DEPLOYMENT_ID),
        Some(&bootstrap_secrets_dir),
        Some(&byob_custody_root),
    );
    wait_for_live(&mut serve_c10, c10_addr, "serve-dev24-c10");
    wait_for_socket(&c10_sock);

    // Verify HTTP OpEntry (/v2/op/entry) with valid + revoked OP session.
    let (st, _, body) = raw_http_request(
        c10_addr,
        "POST",
        "/v2/op/entry",
        &[],
        &serde_json::to_vec(&json!({
            "op_session_id": req_sess.session_id,
            "op_session_secret": req_sess.session_secret,
            "action": "ConfigRead",
        }))
        .expect("op entry json"),
    );
    assert_eq!(st, 200);
    assert_eq!(
        serde_json::from_slice::<Value>(&body).expect("op entry")["status"],
        "OP_ENTRY_ALLOWED"
    );
    let rev_sess = establish_op_session(
        &op_store_path,
        &seeded_op.requester_roster_id,
        &seeded_op.requester_subject,
        &seeded_op.requester_fingerprint,
        "assert-dev24-rev-1",
        now_unix_secs(),
    )
    .expect("establish throwaway op session");
    revoke_op_session(&op_store_path, &rev_sess.session_id, now_unix_secs())
        .expect("revoke throwaway op session");
    let (st, _, _) = raw_http_request(
        c10_addr,
        "POST",
        "/v2/op/entry",
        &[],
        &serde_json::to_vec(&json!({
            "op_session_id": rev_sess.session_id,
            "op_session_secret": rev_sess.session_secret,
            "action": "ConfigRead",
        }))
        .expect("revoked op entry"),
    );
    assert!(st == 401 || st == 403);

    // Native 0600 config socket: read -> apply (PENDING_RESTART) -> restart -> activate v2.
    let cfg_jit = open_and_approve_deployment_jit(
        &op_store_path,
        &req_sess.handle(),
        &auth_sess.handle(),
        &[
            OpOperationalAction::ConfigRead,
            OpOperationalAction::ConfigApply,
            OpOperationalAction::ConfigActivate,
        ],
        "DEV24_CONFIG_LIFECYCLE",
        900,
        now_unix_secs(),
    )
    .expect("open & approve config jit");
    let db_now: i64 = sqlx::query_scalar("SELECT EXTRACT(EPOCH FROM now())::BIGINT")
        .fetch_one(&pool)
        .await
        .expect("db clock c10");
    let v2_cfg = make_static_config(2, "all", 5);
    let (_, v2_digest) = canonicalize_config_json(&v2_cfg).expect("canonicalize v2 cfg");
    let cfg_ops_dir = work_dir.join("cfg-ops");
    fs::create_dir_all(&cfg_ops_dir).expect("cfg ops dir");

    let apply_proof = issue_operational_proof(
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
    let req_apply = cfg_ops_dir.join("req-apply.json");
    let auth_apply = cfg_ops_dir.join("auth-apply.json");
    write_json_private(
        &req_apply,
        &ConfigNativeRequest {
            op: ConfigNativeOp::Apply,
            request_id: "req-dev24-apply-1".to_owned(),
            target: DEPLOYMENT_ID.to_owned(),
            parent_version: 1,
            candidate_version: None,
            candidate_config: Some(v2_cfg),
            candidate_digest: Some(v2_digest.clone()),
            apply_receipt_id: None,
            force_restart: None,
        },
    );
    write_json_private(
        &auth_apply,
        &make_op_config_auth(
            "OP_SESSION",
            &seeded_op,
            &req_sess,
            &cfg_jit,
            "Apply",
            1,
            &v2_digest,
            &apply_proof,
            &cfg_jit.request_receipt_id,
            db_now,
        ),
    );
    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &[
            "config",
            "apply",
            "--socket",
            c10_sock.to_str().unwrap(),
            "--request-fd",
            req_apply.to_str().unwrap(),
            "--auth-fd",
            auth_apply.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_OK, "config apply failed: {stderr}");
    let app_v = parse_json_stdout(&stdout, "config apply");
    assert_eq!(app_v["candidate_state"], "PENDING_RESTART");
    assert_eq!(app_v["pending_version"], 2);
    assert_eq!(app_v["active_version"], 1);
    let apply_receipt_id = text(&app_v, "receipt_id");

    let c10_out_1 = stop_serve_with_sigterm(serve_c10, "serve-c10-1-stop");
    assert_eq!(c10_out_1["exit_code"], 0);

    // Restart proves PENDING_RESTART is never auto-activated, then activate v2.
    let c10_addr_2: SocketAddr = format!("127.0.0.1:{}", allocate_loopback_port())
        .parse()
        .expect("c10 addr 2");
    let mut serve_c10_2 = spawn_serve(
        &core_bin,
        "all",
        &cfg_all_v1_path,
        &b2.release_dir,
        &b2.authorization_path,
        &b2.release_trust_path,
        c10_addr_2,
        &ca_cert,
        &db_dsn,
        Some(&adapter_file),
        Some(&c10_sock),
        Some(&rec_state_path),
        Some(&recovery_trust_path),
        Some(&op_store_path),
        Some(DEPLOYMENT_ID),
        Some(&bootstrap_secrets_dir),
        Some(&byob_custody_root),
    );
    wait_for_live(&mut serve_c10_2, c10_addr_2, "serve-dev24-c10-2");
    wait_for_socket(&c10_sock);

    let active_v_before: i64 =
        sqlx::query_scalar("SELECT version FROM active_config WHERE singleton = TRUE")
            .fetch_one(&pool)
            .await
            .expect("active_config before activate");
    assert_eq!(active_v_before, 1);

    let act_proof = issue_operational_proof(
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
    let req_act = cfg_ops_dir.join("req-activate.json");
    let auth_act = cfg_ops_dir.join("auth-activate.json");
    write_json_private(
        &req_act,
        &ConfigNativeRequest {
            op: ConfigNativeOp::Activate,
            request_id: "req-dev24-act-1".to_owned(),
            target: DEPLOYMENT_ID.to_owned(),
            parent_version: 1,
            candidate_version: Some(2),
            candidate_config: None,
            candidate_digest: Some(v2_digest.clone()),
            apply_receipt_id: Some(apply_receipt_id),
            force_restart: None,
        },
    );
    write_json_private(
        &auth_act,
        &make_op_config_auth(
            "OP_SESSION",
            &seeded_op,
            &req_sess,
            &cfg_jit,
            "Activate",
            1,
            &v2_digest,
            &act_proof,
            &cfg_jit.decision_receipt_id,
            db_now,
        ),
    );
    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &[
            "config",
            "activate",
            "--socket",
            c10_sock.to_str().unwrap(),
            "--request-fd",
            req_act.to_str().unwrap(),
            "--auth-fd",
            auth_act.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_OK, "config activate failed: {stderr}");
    assert_eq!(parse_json_stdout(&stdout, "config activate")["active_version"], 2);
    let c10_out_2 = stop_serve_with_sigterm(serve_c10_2, "serve-c10-2-stop");
    assert_eq!(c10_out_2["exit_code"], 0);
    assert_eq!(c10_out_2["external_effects_enabled"], false);

    // Release switch v1 -> v2 (CONFIRMED), compatible rollback v2 -> v1 (CONFIRMED),
    // incompatible rollback v3 -> v1 denied (exit 78).
    let rel_state_dir = work_dir.join("release-ctrl");
    fs::create_dir_all(&rel_state_dir).expect("rel state dir");
    let pointer_path = rel_state_dir.join("current.json");
    let lock_path = rel_state_dir.join("controller.lock");
    let v1_sum = verify_release_bundle(
        &b1.release_dir,
        &b1.authorization_path,
        &b1.release_trust_path,
        &now_utc,
    )
    .expect("v1 sum");
    let v2_sum = verify_release_bundle(
        &b2.release_dir,
        &b2.authorization_path,
        &b2.release_trust_path,
        &now_utc,
    )
    .expect("v2 sum");
    let _ = verify_release_bundle(
        &b3.release_dir,
        &b3.authorization_path,
        &b3.release_trust_path,
        &now_utc,
    )
    .expect("v3 sum");
    seed_initial_host_pointer(
        &releases_root,
        &pointer_path,
        &lock_path,
        REL_V1,
        &v1_sum,
        &now_utc,
    )
    .expect("seed host pointer");
    let rel_jit = open_and_approve_deployment_jit(
        &op_store_path,
        &req_sess.handle(),
        &auth_sess.handle(),
        &[OpOperationalAction::ReleaseSwitch],
        "DEV24_RELEASE_SWITCH",
        900,
        now_unix_secs(),
    )
    .expect("open rel jit");

    // Upgrade v1 -> v2.
    let p_up = issue_operational_proof(
        &op_store_path,
        &req_sess.handle(),
        OpOperationalAction::ReleaseSwitch,
        &rel_jit.case_id,
        REL_V2,
        2,
        &v2_sum.release_manifest_sha256,
        now_unix_secs(),
    )
    .expect("proof up v2");
    let auth_up = rel_state_dir.join("auth-up-v2.json");
    let jrn_up = rel_state_dir.join("jrn-up-v2.json");
    write_json_private(
        &auth_up,
        &make_release_switch_auth(&seeded_op, &req_sess, &rel_jit, &p_up, REL_V2, "op-dev24-up"),
    );
    for act in ["prepare", "execute"] {
        let (code, stdout, stderr) = run_cli(
            &core_bin,
            &[
                "release",
                "switch",
                "--action",
                act,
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
                auth_up.to_str().unwrap(),
                "--op-authority-store",
                op_store_path.to_str().unwrap(),
            ],
            &[],
        );
        assert_eq!(code, EXIT_OK, "release switch {act} v2 failed: {stderr}");
        if act == "execute" {
            assert_eq!(parse_json_stdout(&stdout, "exec v2")["outcome"], "CONFIRMED");
        }
    }

    // Compatible rollback v2 -> v1.
    let p_rb = issue_operational_proof(
        &op_store_path,
        &req_sess.handle(),
        OpOperationalAction::ReleaseSwitch,
        &rel_jit.case_id,
        REL_V1,
        2,
        &v1_sum.release_manifest_sha256,
        now_unix_secs(),
    )
    .expect("proof rb v1");
    let auth_rb = rel_state_dir.join("auth-rb-v1.json");
    let jrn_rb = rel_state_dir.join("jrn-rb-v1.json");
    write_json_private(
        &auth_rb,
        &make_release_switch_auth(&seeded_op, &req_sess, &rel_jit, &p_rb, REL_V1, "op-dev24-rb"),
    );
    for act in ["prepare", "execute"] {
        let (code, stdout, stderr) = run_cli(
            &core_bin,
            &[
                "release",
                "switch",
                "--action",
                act,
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
                auth_rb.to_str().unwrap(),
                "--op-authority-store",
                op_store_path.to_str().unwrap(),
            ],
            &[],
        );
        assert_eq!(code, EXIT_OK, "rollback {act} v1 failed: {stderr}");
        if act == "execute" {
            assert_eq!(parse_json_stdout(&stdout, "rb v1")["outcome"], "CONFIRMED");
        }
    }

    // Incompatible rollback (schema 3 -> rel-v1 max_schema=2) fails closed (exit 78).
    let p_bad = issue_operational_proof(
        &op_store_path,
        &req_sess.handle(),
        OpOperationalAction::ReleaseSwitch,
        &rel_jit.case_id,
        REL_V1,
        3,
        &v1_sum.release_manifest_sha256,
        now_unix_secs(),
    )
    .expect("proof incompatible rb");
    let auth_bad = rel_state_dir.join("auth-bad-rb.json");
    let jrn_bad = rel_state_dir.join("jrn-bad-rb.json");
    write_json_private(
        &auth_bad,
        &make_release_switch_auth(
            &seeded_op,
            &req_sess,
            &rel_jit,
            &p_bad,
            REL_V1,
            "op-dev24-bad-rb",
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
            jrn_bad.to_str().unwrap(),
            "--lock",
            lock_path.to_str().unwrap(),
            "--target-release",
            REL_V1,
            "--current-schema",
            "3",
            "--auth-fd",
            auth_bad.to_str().unwrap(),
            "--op-authority-store",
            op_store_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, EXIT_CONFIG, "incompatible rollback must exit 78");

    // ops budget (3000 ok / 3001 exit 78) & ops launch-gates.
    let ops_dir = work_dir.join("ops");
    fs::create_dir_all(&ops_dir).expect("ops dir");
    let b_ok = ops_dir.join("budget-3000.json");
    write_json_private(&b_ok, &OperationsBudgetInput::baseline_3000());
    let (code, stdout, stderr) =
        run_cli(&core_bin, &["ops", "budget", "--input", b_ok.to_str().unwrap()], &[]);
    assert_eq!(code, EXIT_OK, "budget 3000 failed: {stderr}");
    assert_eq!(parse_json_stdout(&stdout, "budget 3000")["infra_total_rub"], 3000);

    let b_over = ops_dir.join("budget-3001.json");
    let mut over_in = OperationsBudgetInput::baseline_3000();
    over_in.reserve_rub += 1;
    write_json_private(&b_over, &over_in);
    let (code, _, _) =
        run_cli(&core_bin, &["ops", "budget", "--input", b_over.to_str().unwrap()], &[]);
    assert_eq!(code, EXIT_CONFIG, "budget 3001 must exit 78");

    let gates_p = ops_dir.join("launch-gates.json");
    write_json_private(
        &gates_p,
        &LaunchGateInputs {
            functional_checks_passed: true,
            operator_authorized: false,
            region_authorized: false,
            provider_authorized: false,
            real_spend_authorized: false,
            real_data_authorized: false,
            pilot_live_admission_authorized: false,
            external_effects_authorized: false,
            independent_audit_1_passed: false,
            independent_audit_2_passed: false,
        },
    );
    let (code, stdout, stderr) = run_cli(
        &core_bin,
        &["ops", "launch-gates", "--input", gates_p.to_str().unwrap()],
        &[],
    );
    assert_eq!(code, EXIT_OK, "launch-gates failed: {stderr}");
    let gv = parse_json_stdout(&stdout, "launch-gates");
    assert_eq!(gv["functional_runtime_status"], "FUNCTIONAL_RUNTIME_READY");
    assert_eq!(gv["pilot_production_status"], "PRODUCTION_OR_PILOT_NOT_READY");
    assert_eq!(gv["achieved_level"], "NONE");
    assert_eq!(gv["production_ready"], false);
    assert_eq!(gv["external_effects_enabled"], false);

    // All 5 readiness surfaces evaluated cleanly on Genesis.
    let all_s = evaluate_all_surfaces(&ReadinessInputs {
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
    });
    assert_eq!(all_s.len(), 5);
    assert!(all_s.iter().all(|v| v.ready && !v.external_effects_enabled));
    let _ = AdmissionSurface::ALL;
    let _ = EXIT_UNAVAILABLE;

    // End-to-end secret leak scan across all captured wire observations & dev11_mfa.audit rows!
    let audit_rows: Vec<(String,)> =
        sqlx::query_as("SELECT row_to_json(a)::text FROM dev11_mfa.audit a")
            .fetch_all(&pool)
            .await
            .expect("audit readback");
    assert!(!audit_rows.is_empty());
    for (row,) in audit_rows {
        obs.extend(row.as_bytes());
    }
    let mac_secret = fs::read(bootstrap_secrets_dir.join("dev10_session_mac/1"))
        .expect("read dev10_session_mac");
    for secret in [
        db_dsn.as_bytes(),
        mac_secret.as_slice(),
        adapter_token.as_bytes(),
        worker_cookie.as_bytes(),
    ] {
        assert!(!secret.is_empty());
        assert!(
            !obs.windows(secret.len()).any(|w| w == secret),
            "private credential/cookie material leaked into ordinary wire or audit surface"
        );
    }
    let mut token_files = 0usize;
    for entry in fs::read_dir(&byob_custody_root).expect("read byob custody root") {
        let path = entry.expect("entry").path();
        if path.extension().and_then(|s| s.to_str()) == Some("token") {
            let mut tok = fs::read(&path).expect("read custody token");
            assert!(!tok.is_empty());
            assert!(
                !obs.windows(tok.len()).any(|w| w == tok),
                "BYOB token leaked into ordinary wire or audit surface"
            );
            tok.fill(0);
            token_files += 1;
        }
    }
    assert!(token_files >= 1, "expected persisted BYOB custody token files");

    pool.close().await;
    println!("DEV24_CRITERION_10=PASS");
}

#[tokio::test]
#[ignore]
async fn dev24_functional() {
    let handle = thread::Builder::new()
        .name("dev24-functional-worker".to_owned())
        .stack_size(64 * 1024 * 1024)
        .spawn(|| {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("build current_thread runtime");
            rt.block_on(Box::pin(run_dev24_journey()));
        })
        .expect("spawn 64MiB worker thread");
    handle.join().expect("dev24_functional journey panicked");
}

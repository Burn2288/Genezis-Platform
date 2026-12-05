//! DEV-23 S4: Loopback HTTP/1.1 server (`/health/live`, `/health/ready`,
//! `/app/`, `/v2/contracts/{childID}` via real Registry/Dispatcher) and
//! bounded no-effect worker heartbeat loop with SIGTERM/SIGINT graceful drain.
//! Uses only `std::net::TcpListener`, `std::io`, and workspace `tokio` (zero new crates).
#![allow(dead_code)]

use super::readiness::{
    AdmissionSurface, DEFAULT_DRAIN_BUDGET_SECS, EXIT_CONFIG, EXIT_SOFTWARE, EXIT_TEMPFAIL,
    EXIT_UNAVAILABLE, EXIT_USAGE, ProcessMode, ReadinessInputs, ReadinessVerdict, RecoveryMode,
    RecoverySnapshot, ShutdownCoordinator, evaluate_readiness, install_shutdown_handlers,
};
use crate::command_dispatch::{
    dispatcher::{DispatchErrorCode, DispatchRequest, DispatchStage, Dispatcher},
    execution,
    registry::{CommandId, CommandKey, ContractManifest, ContractVersion, RegistryCandidate},
};
use genezis_contracts::PositiveInteger;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    error::Error,
    fmt, fs,
    io::{BufRead, BufReader, ErrorKind, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    path::{Component, Path, PathBuf},
    sync::{
        Arc, RwLock,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

const MAX_HEADER_BYTES: usize = 16 * 1024;
const MAX_HEADER_COUNT: usize = 64;
const MAX_REQUEST_BODY_BYTES: usize = 64 * 1024;
const MAX_ADAPTER_TOKEN_BYTES: usize = 4096;
const MAX_CONCURRENT_CONNECTIONS: usize = 64;
const SOCKET_IO_TIMEOUT: Duration = Duration::from_secs(5);
const ACCEPT_POLL_INTERVAL: Duration = Duration::from_millis(20);
const DEFAULT_WORKER_HEARTBEAT_INTERVAL: Duration = Duration::from_millis(50);

/// Safe closed error classification for `core_ops::http_server`.
/// Never echoes filesystem paths, tokens, DSNs, or raw secrets.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HttpServerError {
    InvalidListenAddr,
    InvalidReleaseDir,
    InvalidAdapterFile,
    BindFailed,
    RegistryInitFailed,
    RuntimeInitFailed,
    SignalHandlerFailed,
    DrainTimeout,
}

impl HttpServerError {
    pub fn code(self) -> &'static str {
        match self {
            Self::InvalidListenAddr => "HTTP_INVALID_LISTEN_ADDR",
            Self::InvalidReleaseDir => "HTTP_INVALID_RELEASE_DIR",
            Self::InvalidAdapterFile => "HTTP_INVALID_ADAPTER_FILE",
            Self::BindFailed => "HTTP_BIND_FAILED",
            Self::RegistryInitFailed => "HTTP_REGISTRY_INIT_FAILED",
            Self::RuntimeInitFailed => "HTTP_RUNTIME_INIT_FAILED",
            Self::SignalHandlerFailed => "HTTP_SIGNAL_HANDLER_FAILED",
            Self::DrainTimeout => "HTTP_DRAIN_TIMEOUT",
        }
    }

    pub fn exit_code(self) -> i32 {
        match self {
            Self::InvalidListenAddr => EXIT_USAGE,
            Self::InvalidReleaseDir | Self::InvalidAdapterFile => EXIT_CONFIG,
            Self::BindFailed => EXIT_UNAVAILABLE,
            Self::RegistryInitFailed | Self::RuntimeInitFailed | Self::SignalHandlerFailed => {
                EXIT_SOFTWARE
            }
            Self::DrainTimeout => EXIT_TEMPFAIL,
        }
    }
}

impl fmt::Display for HttpServerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl Error for HttpServerError {}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.is_empty() || a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn reject_unsafe_fs_path(path: &Path) -> Result<(), HttpServerError> {
    if path.as_os_str().is_empty() {
        return Err(HttpServerError::InvalidAdapterFile);
    }
    for comp in path.components() {
        if matches!(comp, Component::ParentDir) {
            return Err(HttpServerError::InvalidAdapterFile);
        }
    }
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => Err(HttpServerError::InvalidAdapterFile),
        Ok(_) => Ok(()),
        Err(_) => Err(HttpServerError::InvalidAdapterFile),
    }
}

/// Synthetic `FUNCTIONAL_TEST` transport session adapter token loaded strictly
/// from a private file (`--functional-session-adapter`). Never printed in Debug.
#[derive(Clone, Eq, PartialEq)]
pub struct FunctionalSessionAdapter {
    token: String,
}

impl fmt::Debug for FunctionalSessionAdapter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("FunctionalSessionAdapter([REDACTED])")
    }
}

impl FunctionalSessionAdapter {
    pub fn from_token(token: impl Into<String>) -> Result<Self, HttpServerError> {
        let trimmed = token.into().trim().to_owned();
        if trimmed.is_empty()
            || trimmed.len() > MAX_ADAPTER_TOKEN_BYTES
            || trimmed.bytes().any(|b| b.is_ascii_control())
        {
            return Err(HttpServerError::InvalidAdapterFile);
        }
        Ok(Self { token: trimmed })
    }

    pub fn load_from_file(path: &Path) -> Result<Self, HttpServerError> {
        reject_unsafe_fs_path(path)?;
        let raw = fs::read_to_string(path).map_err(|_| HttpServerError::InvalidAdapterFile)?;
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.len() > MAX_ADAPTER_TOKEN_BYTES * 2 {
            return Err(HttpServerError::InvalidAdapterFile);
        }
        if trimmed.starts_with('{') {
            let parsed: Value =
                serde_json::from_str(trimmed).map_err(|_| HttpServerError::InvalidAdapterFile)?;
            let tok = parsed
                .get("token")
                .or_else(|| parsed.get("session_token"))
                .or_else(|| parsed.get("adapter_token"))
                .and_then(Value::as_str)
                .ok_or(HttpServerError::InvalidAdapterFile)?;
            return Self::from_token(tok);
        }
        Self::from_token(trimmed)
    }

    pub fn verify_token(&self, candidate: &str) -> bool {
        constant_time_eq(self.token.as_bytes(), candidate.trim().as_bytes())
    }
}

/// Lenient view accepting both `RecoverySnapshot` and `RecoveryControlStore`
/// JSON persisted by `--recovery-state` without failing on extra metadata fields.
#[derive(Deserialize)]
struct RecoveryFileView {
    state: RecoveryMode,
    generation: u64,
    fence: u64,
    #[serde(default)]
    case_id: Option<String>,
    #[serde(default)]
    lease_id: Option<String>,
    #[serde(default)]
    cold_restore_ever_started: bool,
    #[serde(default)]
    all_mandatory_targets_verified: bool,
    #[serde(default)]
    completed_case_stored: bool,
    #[serde(default)]
    final_receipt_fence_matches: bool,
    #[serde(default)]
    valid_recovery_ready_ack_generation: Option<u64>,
    #[serde(default)]
    privacy_and_unknown_barriers_clear: bool,
}

impl From<RecoveryFileView> for RecoverySnapshot {
    fn from(v: RecoveryFileView) -> Self {
        Self {
            state: v.state,
            generation: v.generation,
            fence: v.fence,
            case_id: v.case_id,
            lease_id: v.lease_id,
            cold_restore_ever_started: v.cold_restore_ever_started,
            all_mandatory_targets_verified: v.all_mandatory_targets_verified,
            completed_case_stored: v.completed_case_stored,
            final_receipt_fence_matches: v.final_receipt_fence_matches,
            valid_recovery_ready_ack_generation: v.valid_recovery_ready_ack_generation,
            privacy_and_unknown_barriers_clear: v.privacy_and_unknown_barriers_clear,
        }
    }
}

fn load_recovery_snapshot_fail_closed(path: &Path) -> RecoverySnapshot {
    let fail_closed = || RecoverySnapshot {
        state: RecoveryMode::RestoreLocked,
        generation: 0,
        fence: 0,
        case_id: None,
        lease_id: None,
        cold_restore_ever_started: true,
        all_mandatory_targets_verified: false,
        completed_case_stored: false,
        final_receipt_fence_matches: false,
        valid_recovery_ready_ack_generation: None,
        privacy_and_unknown_barriers_clear: false,
    };

    if reject_unsafe_fs_path(path).is_err() {
        return fail_closed();
    }
    let Ok(bytes) = fs::read(path) else {
        return fail_closed();
    };
    if let Ok(direct) = serde_json::from_slice::<RecoverySnapshot>(&bytes) {
        return direct;
    }
    if let Ok(view) = serde_json::from_slice::<RecoveryFileView>(&bytes) {
        return view.into();
    }
    if let Ok(value) = serde_json::from_slice::<Value>(&bytes) {
        if let Some(nested) = value.get("recovery").or_else(|| value.get("snapshot")) {
            if let Ok(view) = serde_json::from_value::<RecoveryFileView>(nested.clone()) {
                return view.into();
            }
        }
    }
    fail_closed()
}

/// Shared live readiness and shutdown state evaluated dynamically on every
/// `/health/ready`, `/v2/contracts/*`, and worker heartbeat check.
pub struct LiveReadinessState {
    pub mode: ProcessMode,
    pub inputs: Arc<RwLock<ReadinessInputs>>,
    pub shutdown: Arc<ShutdownCoordinator>,
    pub session_adapter: Option<FunctionalSessionAdapter>,
    pub recovery_state_path: Option<PathBuf>,
}

impl LiveReadinessState {
    pub fn new(
        mode: ProcessMode,
        inputs: Arc<RwLock<ReadinessInputs>>,
        shutdown: Arc<ShutdownCoordinator>,
        session_adapter: Option<FunctionalSessionAdapter>,
        recovery_state_path: Option<PathBuf>,
    ) -> Self {
        Self {
            mode,
            inputs,
            shutdown,
            session_adapter,
            recovery_state_path,
        }
    }

    /// Captures a consistent snapshot of current readiness inputs, refreshing
    /// `--recovery-state` (when configured), syncing POSIX shutdown drain state,
    /// and enforcing `external_effects_enabled = false`.
    pub fn current_inputs(&self) -> ReadinessInputs {
        let mut snapshot = match self.inputs.read() {
            Ok(guard) => guard.clone(),
            Err(_) => ReadinessInputs {
                config_valid: false,
                cli_mode_matches_config: false,
                release_verified: false,
                secrets_resolved: false,
                db_connected: false,
                schema_compatible: false,
                db_clock_skew_secs: 0,
                draining: true,
                recovery: RecoverySnapshot {
                    state: RecoveryMode::RestoreLocked,
                    cold_restore_ever_started: true,
                    privacy_and_unknown_barriers_clear: false,
                    ..RecoverySnapshot::genesis()
                },
                external_effects_enabled: false,
            },
        };

        if let Some(ref path) = self.recovery_state_path {
            snapshot.recovery = load_recovery_snapshot_fail_closed(path);
        }
        snapshot.draining = snapshot.draining || self.shutdown.is_draining();
        snapshot.external_effects_enabled = false;
        snapshot
    }

    pub fn evaluate(&self, surface: AdmissionSurface) -> ReadinessVerdict {
        let current = self.current_inputs();
        evaluate_readiness(&current, surface)
    }

    fn verify_functional_token(&self, token_header: Option<&str>) -> bool {
        match (&self.session_adapter, token_header) {
            (Some(adapter), Some(candidate)) => adapter.verify_token(candidate),
            _ => false,
        }
    }
}

pub struct ServeRuntimeConfig {
    pub listen_addr: SocketAddr,
    pub mode: ProcessMode,
    pub release_dir: PathBuf,
    pub live_state: Arc<LiveReadinessState>,
    pub drain_timeout: Duration,
    pub install_signals: bool,
    pub worker_heartbeat_interval: Duration,
}

impl ServeRuntimeConfig {
    pub fn new(
        listen_addr: SocketAddr,
        mode: ProcessMode,
        release_dir: PathBuf,
        live_state: Arc<LiveReadinessState>,
    ) -> Self {
        Self {
            listen_addr,
            mode,
            release_dir,
            live_state,
            drain_timeout: Duration::from_secs(DEFAULT_DRAIN_BUDGET_SECS),
            install_signals: true,
            worker_heartbeat_interval: DEFAULT_WORKER_HEARTBEAT_INTERVAL,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ServeOutcome {
    pub exit_code: i32,
    pub bound_addr: String,
    pub mode: ProcessMode,
    pub requests_handled: u64,
    pub worker_heartbeats: u64,
    pub external_effects_enabled: bool,
    pub unknown_effects_preserved: Vec<String>,
}

/// Builds the real compiled Registry snapshot + `Dispatcher` used by
/// `POST /v2/contracts/{childID}`.
pub fn build_core_ops_dispatcher() -> Result<Arc<Dispatcher>, HttpServerError> {
    let entries = execution::fixture_registrations(false, false)
        .map_err(|_| HttpServerError::RegistryInitFailed)?;
    let candidate =
        RegistryCandidate::build(entries).map_err(|_| HttpServerError::RegistryInitFailed)?;
    let gen_one = "1"
        .parse::<PositiveInteger>()
        .map_err(|_| HttpServerError::RegistryInitFailed)?;
    let snapshot = Arc::new(candidate.into_snapshot(gen_one));
    Ok(Arc::new(Dispatcher::from_snapshot(snapshot)))
}

struct ParsedHttpRequest {
    method: String,
    path: String,
    headers: BTreeMap<String, String>,
    body: Vec<u8>,
}

struct HttpResponse {
    status: u16,
    reason: &'static str,
    content_type: &'static str,
    body: Vec<u8>,
    suppress_body: bool,
}

impl HttpResponse {
    fn json(status: u16, value: &Value) -> Self {
        let body = serde_json::to_vec(value).unwrap_or_else(|_| b"{}".to_vec());
        Self {
            status,
            reason: status_reason(status),
            content_type: "application/json",
            body,
            suppress_body: false,
        }
    }

    fn raw(status: u16, content_type: &'static str, body: Vec<u8>, suppress_body: bool) -> Self {
        Self {
            status,
            reason: status_reason(status),
            content_type,
            body,
            suppress_body,
        }
    }

    fn write_to(&self, stream: &mut TcpStream) {
        let head = format!(
            "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n\r\n",
            self.status,
            self.reason,
            self.content_type,
            self.body.len(),
        );
        if stream.write_all(head.as_bytes()).is_ok() && !self.suppress_body {
            let _ = stream.write_all(&self.body);
        }
        let _ = stream.flush();
    }
}

fn status_reason(code: u16) -> &'static str {
    match code {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        413 => "Payload Too Large",
        503 => "Service Unavailable",
        _ => "Internal Server Error",
    }
}

fn read_http_request(stream: &TcpStream) -> Result<ParsedHttpRequest, HttpResponse> {
    let mut reader = BufReader::new(stream);
    let mut request_line = String::new();
    let line_len = reader
        .read_line(&mut request_line)
        .map_err(|_| HttpResponse::json(400, &json!({"error": "MALFORMED_REQUEST"})))?;
    if line_len == 0 || line_len > MAX_HEADER_BYTES {
        return Err(HttpResponse::json(
            400,
            &json!({"error": "MALFORMED_REQUEST"}),
        ));
    }

    let trimmed_line = request_line.trim_end_matches(['\r', '\n']);
    let mut parts = trimmed_line.split_whitespace();
    let method = parts
        .next()
        .ok_or_else(|| HttpResponse::json(400, &json!({"error": "MALFORMED_REQUEST"})))?
        .to_owned();
    let target = parts
        .next()
        .ok_or_else(|| HttpResponse::json(400, &json!({"error": "MALFORMED_REQUEST"})))?;
    let version = parts
        .next()
        .ok_or_else(|| HttpResponse::json(400, &json!({"error": "MALFORMED_REQUEST"})))?;
    if parts.next().is_some() || (version != "HTTP/1.1" && version != "HTTP/1.0") {
        return Err(HttpResponse::json(
            400,
            &json!({"error": "MALFORMED_REQUEST"}),
        ));
    }

    let path = target.split('?').next().unwrap_or(target).to_owned();
    if !path.starts_with('/') {
        return Err(HttpResponse::json(
            400,
            &json!({"error": "MALFORMED_REQUEST"}),
        ));
    }

    let mut headers = BTreeMap::new();
    let mut total_header_bytes = line_len;
    loop {
        let mut line = String::new();
        let n = reader
            .read_line(&mut line)
            .map_err(|_| HttpResponse::json(400, &json!({"error": "MALFORMED_HEADERS"})))?;
        if n == 0 {
            break;
        }
        total_header_bytes = total_header_bytes.saturating_add(n);
        if total_header_bytes > MAX_HEADER_BYTES {
            return Err(HttpResponse::json(
                400,
                &json!({"error": "HEADERS_TOO_LARGE"}),
            ));
        }
        let clean = line.trim_end_matches(['\r', '\n']);
        if clean.is_empty() {
            break;
        }
        if headers.len() >= MAX_HEADER_COUNT {
            return Err(HttpResponse::json(
                400,
                &json!({"error": "TOO_MANY_HEADERS"}),
            ));
        }
        let Some((name, value)) = clean.split_once(':') else {
            return Err(HttpResponse::json(
                400,
                &json!({"error": "MALFORMED_HEADERS"}),
            ));
        };
        let key = name.trim().to_ascii_lowercase();
        if key.is_empty() {
            return Err(HttpResponse::json(
                400,
                &json!({"error": "MALFORMED_HEADERS"}),
            ));
        }
        headers.insert(key, value.trim().to_owned());
    }

    let content_length = match headers.get("content-length") {
        Some(raw) => raw
            .parse::<usize>()
            .map_err(|_| HttpResponse::json(400, &json!({"error": "INVALID_CONTENT_LENGTH"})))?,
        None => 0,
    };
    if content_length > MAX_REQUEST_BODY_BYTES {
        return Err(HttpResponse::json(
            413,
            &json!({"error": "PAYLOAD_TOO_LARGE"}),
        ));
    }

    let mut body = vec![0u8; content_length];
    if content_length > 0 {
        reader
            .read_exact(&mut body)
            .map_err(|_| HttpResponse::json(400, &json!({"error": "INCOMPLETE_BODY"})))?;
    }

    Ok(ParsedHttpRequest {
        method,
        path,
        headers,
        body,
    })
}

fn content_type_for_path(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("html") | Some("htm") => "text/html; charset=utf-8",
        Some("js") | Some("mjs") => "application/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("ico") => "image/x-icon",
        Some("txt") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn serve_static_app_asset(release_dir: &Path, request_path: &str, head_only: bool) -> HttpResponse {
    let raw_rel = if request_path == "/app" || request_path == "/app/" {
        "index.html"
    } else if let Some(rest) = request_path.strip_prefix("/app/") {
        if rest.is_empty() {
            "index.html"
        } else {
            rest
        }
    } else {
        return HttpResponse::json(404, &json!({"error": "ASSET_NOT_FOUND"}));
    };

    let lower = raw_rel.to_ascii_lowercase();
    if raw_rel.contains("..")
        || raw_rel.contains('\\')
        || raw_rel.contains('\0')
        || raw_rel.starts_with('/')
        || lower.contains("%2e")
        || lower.contains("%2f")
        || lower.contains("%5c")
        || lower.contains("%00")
    {
        return HttpResponse::json(400, &json!({"error": "INVALID_ASSET_PATH"}));
    }

    let static_root = release_dir.join("static").join("app");
    let Ok(canon_root) = fs::canonicalize(&static_root) else {
        return HttpResponse::json(404, &json!({"error": "ASSET_NOT_FOUND"}));
    };
    if !canon_root.is_dir() {
        return HttpResponse::json(404, &json!({"error": "ASSET_NOT_FOUND"}));
    }

    let mut current = canon_root.clone();
    let mut component_count = 0usize;
    for comp in Path::new(raw_rel).components() {
        match comp {
            Component::Normal(part) => {
                component_count += 1;
                current.push(part);
                match fs::symlink_metadata(&current) {
                    Ok(meta) if meta.file_type().is_symlink() => {
                        return HttpResponse::json(400, &json!({"error": "INVALID_ASSET_PATH"}));
                    }
                    Ok(_) => {}
                    Err(_) => {
                        return HttpResponse::json(404, &json!({"error": "ASSET_NOT_FOUND"}));
                    }
                }
            }
            _ => {
                return HttpResponse::json(400, &json!({"error": "INVALID_ASSET_PATH"}));
            }
        }
    }

    if component_count == 0 {
        return HttpResponse::json(404, &json!({"error": "ASSET_NOT_FOUND"}));
    }

    let Ok(canon_target) = fs::canonicalize(&current) else {
        return HttpResponse::json(404, &json!({"error": "ASSET_NOT_FOUND"}));
    };
    if !canon_target.starts_with(&canon_root) || !canon_target.is_file() {
        return HttpResponse::json(404, &json!({"error": "ASSET_NOT_FOUND"}));
    }

    match fs::read(&canon_target) {
        Ok(bytes) => {
            let ct = content_type_for_path(&canon_target);
            HttpResponse::raw(200, ct, bytes, head_only)
        }
        Err(_) => HttpResponse::json(404, &json!({"error": "ASSET_NOT_FOUND"})),
    }
}

fn handle_contract_dispatch(
    req: &ParsedHttpRequest,
    child_id: &str,
    live_state: &LiveReadinessState,
    dispatcher: &Dispatcher,
    rt_handle: &tokio::runtime::Handle,
) -> HttpResponse {
    if !live_state.mode.allows_ingress() {
        return HttpResponse::json(404, &json!({"error": "INGRESS_DISABLED_IN_WORKER_MODE"}));
    }
    if req.method != "POST" {
        return HttpResponse::json(405, &json!({"error": "METHOD_NOT_ALLOWED"}));
    }
    if child_id.is_empty() || child_id.contains('/') {
        return HttpResponse::json(404, &json!({"error": "ROUTE_NOT_FOUND"}));
    }

    let manifest_hdr = req
        .headers
        .get("x-contract-manifest")
        .map(String::as_str)
        .unwrap_or("");
    let Ok(manifest) = ContractManifest::parse_selector(manifest_hdr) else {
        return HttpResponse::json(400, &json!({"error": "UNSUPPORTED_CONTRACT_MANIFEST"}));
    };

    let version_hdr = req
        .headers
        .get("x-contract-version")
        .map(String::as_str)
        .unwrap_or("1");
    let Ok(contract_version) = ContractVersion::parse_selector(version_hdr) else {
        return HttpResponse::json(400, &json!({"error": "INVALID_CONTRACT_VERSION"}));
    };

    let verdict = live_state.evaluate(AdmissionSurface::ProductIngress);
    if !verdict.ready {
        return HttpResponse::json(
            503,
            &json!({
                "error": "NOT_READY",
                "codes": verdict.codes,
            }),
        );
    }

    let Some(_permit) = live_state.shutdown.try_admit_request_guard() else {
        return HttpResponse::json(
            503,
            &json!({
                "error": "NOT_READY",
                "codes": ["SHUTTING_DOWN_DRAIN"],
            }),
        );
    };

    let Ok(command_id) = CommandId::parse_selector(child_id.to_owned()) else {
        return HttpResponse::json(400, &json!({"error": "INVALID_COMMAND_SELECTOR"}));
    };

    let key = CommandKey::new(manifest, command_id, contract_version);
    let dispatch_req = DispatchRequest::new(key, req.body.clone());

    let token_hdr = req
        .headers
        .get("x-functional-session-token")
        .map(String::as_str);
    let has_valid_adapter_session = live_state.verify_functional_token(token_hdr);

    let result = if has_valid_adapter_session {
        rt_handle.block_on(dispatcher.dispatch_core_ops_functional(dispatch_req))
    } else {
        rt_handle.block_on(dispatcher.dispatch(dispatch_req))
    };

    match result {
        Ok(resp) => HttpResponse::raw(200, "application/json", resp.into_wire(), false),
        Err(err) => {
            let corr = err.trace().correlation_id();
            let (status, code) = match err.code() {
                DispatchErrorCode::NotFound => (404, "NOT_FOUND"),
                DispatchErrorCode::InvalidRequest => (400, "INVALID_REQUEST"),
                DispatchErrorCode::Forbidden => (403, "FORBIDDEN"),
                DispatchErrorCode::VersionConflict => (409, "VERSION_CONFLICT"),
                DispatchErrorCode::IdempotencyConflict => (409, "IDEMPOTENCY_CONFLICT"),
                DispatchErrorCode::AuditUnavailable => (503, "AUDIT_UNAVAILABLE"),
                DispatchErrorCode::TemporarilyUnavailable => {
                    let reached_policy = err
                        .trace()
                        .stages()
                        .any(|stage| stage == DispatchStage::Validated);
                    if !has_valid_adapter_session && reached_policy {
                        (401, "UNAUTHENTICATED")
                    } else {
                        (503, "TEMPORARILY_UNAVAILABLE")
                    }
                }
            };
            HttpResponse::json(
                status,
                &json!({
                    "error": code,
                    "correlation_id": corr,
                }),
            )
        }
    }
}

fn route_http_request(
    req: &ParsedHttpRequest,
    release_dir: &Path,
    live_state: &LiveReadinessState,
    dispatcher: &Dispatcher,
    rt_handle: &tokio::runtime::Handle,
) -> HttpResponse {
    let head_only = req.method == "HEAD";

    if req.path == "/health/live" {
        if req.method != "GET" && !head_only {
            return HttpResponse::json(405, &json!({"error": "METHOD_NOT_ALLOWED"}));
        }
        let mut resp = HttpResponse::json(
            200,
            &json!({
                "status": "LIVE",
                "mode": live_state.mode.as_str(),
                "external_effects_enabled": false,
                "draining": live_state.shutdown.is_draining(),
            }),
        );
        resp.suppress_body = head_only;
        return resp;
    }

    if req.path == "/health/ready" {
        if req.method != "GET" && !head_only {
            return HttpResponse::json(405, &json!({"error": "METHOD_NOT_ALLOWED"}));
        }
        let surface = if live_state.mode == ProcessMode::Worker {
            AdmissionSurface::WorkerAdmission
        } else {
            AdmissionSurface::ProductIngress
        };
        let verdict = live_state.evaluate(surface);
        let status = if verdict.ready { 200 } else { 503 };
        let mut resp = HttpResponse::json(
            status,
            &json!({
                "status": verdict.status,
                "surface": verdict.surface.as_str(),
                "post_cold": verdict.post_cold,
                "external_effects_enabled": false,
                "codes": verdict.codes,
            }),
        );
        resp.suppress_body = head_only;
        return resp;
    }

    if req.path == "/app" || req.path.starts_with("/app/") {
        if !live_state.mode.allows_ingress() {
            return HttpResponse::json(404, &json!({"error": "INGRESS_DISABLED_IN_WORKER_MODE"}));
        }
        if req.method != "GET" && !head_only {
            return HttpResponse::json(405, &json!({"error": "METHOD_NOT_ALLOWED"}));
        }
        return serve_static_app_asset(release_dir, &req.path, head_only);
    }

    if let Some(child_id) = req.path.strip_prefix("/v2/contracts/") {
        return handle_contract_dispatch(req, child_id, live_state, dispatcher, rt_handle);
    }

    if req.path == "/v2" || req.path.starts_with("/v2/") {
        if !live_state.mode.allows_ingress() {
            return HttpResponse::json(404, &json!({"error": "INGRESS_DISABLED_IN_WORKER_MODE"}));
        }
        return HttpResponse::json(404, &json!({"error": "ROUTE_NOT_FOUND"}));
    }

    HttpResponse::json(404, &json!({"error": "NOT_FOUND"}))
}

fn handle_tcp_connection(
    mut stream: TcpStream,
    release_dir: &Path,
    live_state: &LiveReadinessState,
    dispatcher: &Dispatcher,
    rt_handle: &tokio::runtime::Handle,
) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(SOCKET_IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(SOCKET_IO_TIMEOUT));

    let response = match read_http_request(&stream) {
        Ok(req) => route_http_request(&req, release_dir, live_state, dispatcher, rt_handle),
        Err(err_resp) => err_resp,
    };
    response.write_to(&mut stream);
}

/// Bound loopback HTTP/1.1 + optional worker-heartbeat runtime server.
/// Call `BoundHttpServer::bind(config)` to obtain the actual bound `SocketAddr`
/// (including ephemeral `127.0.0.1:0` ports), then call `run()` to serve until
/// `SIGTERM`/`SIGINT` or `ShutdownCoordinator::begin_drain()`.
pub struct BoundHttpServer {
    listener: TcpListener,
    bound_addr: SocketAddr,
    config: ServeRuntimeConfig,
    dispatcher: Arc<Dispatcher>,
    runtime: tokio::runtime::Runtime,
}

impl BoundHttpServer {
    pub fn bind(config: ServeRuntimeConfig) -> Result<Self, HttpServerError> {
        if !config.listen_addr.ip().is_loopback() {
            return Err(HttpServerError::InvalidListenAddr);
        }
        if config.release_dir.as_os_str().is_empty() || !config.release_dir.is_dir() {
            return Err(HttpServerError::InvalidReleaseDir);
        }
        if config.install_signals {
            install_shutdown_handlers().map_err(|_| HttpServerError::SignalHandlerFailed)?;
        }

        let dispatcher = build_core_ops_dispatcher()?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_time()
            .build()
            .map_err(|_| HttpServerError::RuntimeInitFailed)?;

        let listener =
            TcpListener::bind(config.listen_addr).map_err(|_| HttpServerError::BindFailed)?;
        listener
            .set_nonblocking(true)
            .map_err(|_| HttpServerError::BindFailed)?;
        let bound_addr = listener
            .local_addr()
            .map_err(|_| HttpServerError::BindFailed)?;

        Ok(Self {
            listener,
            bound_addr,
            config,
            dispatcher,
            runtime,
        })
    }

    pub fn local_addr(&self) -> SocketAddr {
        self.bound_addr
    }

    pub fn run(self) -> ServeOutcome {
        let Self {
            listener,
            bound_addr,
            config,
            dispatcher,
            runtime,
        } = self;

        let rt_handle = runtime.handle().clone();
        let release_dir = Arc::new(config.release_dir);
        let live_state = config.live_state;
        let requests_handled = Arc::new(AtomicU64::new(0));
        let worker_heartbeats = Arc::new(AtomicU64::new(0));
        let active_connections = Arc::new(AtomicUsize::new(0));

        let worker_handle = if config.mode.allows_worker() {
            let state_clone = Arc::clone(&live_state);
            let beats_clone = Arc::clone(&worker_heartbeats);
            let interval = config.worker_heartbeat_interval.max(Duration::from_millis(5));
            Some(thread::spawn(move || {
                while !state_clone.shutdown.sync_from_signal() {
                    let verdict = state_clone.evaluate(AdmissionSurface::WorkerAdmission);
                    if verdict.ready {
                        if let Some(_lease) = state_clone.shutdown.try_acquire_lease_guard() {
                            // DEV-23 invariant: external effects remain strictly disabled.
                            let _ = state_clone.shutdown.try_start_external_call();
                            beats_clone.fetch_add(1, Ordering::SeqCst);
                        }
                    }
                    if state_clone.shutdown.sync_from_signal() {
                        break;
                    }
                    thread::sleep(interval);
                }
            }))
        } else {
            None
        };

        let mut conn_handles: Vec<JoinHandle<()>> = Vec::new();

        while !live_state.shutdown.sync_from_signal() {
            conn_handles.retain(|h| !h.is_finished());

            match listener.accept() {
                Ok((mut stream, _peer)) => {
                    let current_active = active_connections.fetch_add(1, Ordering::SeqCst);
                    if current_active >= MAX_CONCURRENT_CONNECTIONS {
                        active_connections.fetch_sub(1, Ordering::SeqCst);
                        let resp =
                            HttpResponse::json(503, &json!({"error": "CONNECTION_LIMIT_REACHED"}));
                        resp.write_to(&mut stream);
                        continue;
                    }

                    requests_handled.fetch_add(1, Ordering::SeqCst);
                    let rel = Arc::clone(&release_dir);
                    let state = Arc::clone(&live_state);
                    let disp = Arc::clone(&dispatcher);
                    let handle = rt_handle.clone();
                    let active_ctr = Arc::clone(&active_connections);

                    let jh = thread::spawn(move || {
                        handle_tcp_connection(stream, &rel, &state, &disp, &handle);
                        active_ctr.fetch_sub(1, Ordering::SeqCst);
                    });
                    conn_handles.push(jh);
                }
                Err(err) if err.kind() == ErrorKind::WouldBlock => {
                    thread::sleep(ACCEPT_POLL_INTERVAL);
                }
                Err(_) => {
                    thread::sleep(ACCEPT_POLL_INTERVAL);
                }
            }
        }

        // Stop accepting new TCP connections immediately on drain.
        drop(listener);
        live_state.shutdown.begin_drain();

        let exit_code = live_state
            .shutdown
            .exit_code_after_drain(config.drain_timeout);

        if let Some(handle) = worker_handle {
            let _ = handle.join();
        }
        if exit_code == 0 {
            for handle in conn_handles {
                let _ = handle.join();
            }
        }

        ServeOutcome {
            exit_code,
            bound_addr: bound_addr.to_string(),
            mode: config.mode,
            requests_handled: requests_handled.load(Ordering::SeqCst),
            worker_heartbeats: worker_heartbeats.load(Ordering::SeqCst),
            external_effects_enabled: false,
            unknown_effects_preserved: live_state.shutdown.unknown_effects(),
        }
    }
}

/// Convenience entry point binding and serving until clean shutdown or drain timeout.
pub fn run_serve(config: ServeRuntimeConfig) -> Result<ServeOutcome, HttpServerError> {
    let server = BoundHttpServer::bind(config)?;
    Ok(server.run())
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::readiness::EXIT_OK;
    use std::net::{IpAddr, Ipv4Addr};

    fn make_temp_release_dir(tag: &str) -> PathBuf {
        let mut rand_bytes = [0u8; 8];
        let _ = getrandom::getrandom(&mut rand_bytes);
        let hex: String = rand_bytes.iter().map(|b| format!("{b:02x}")).collect();
        let dir = std::env::temp_dir().join(format!("dev23-s4-http-{tag}-{hex}"));
        let assets = dir.join("static").join("app").join("assets");
        fs::create_dir_all(&assets).expect("create temp static assets dir");
        fs::write(
            dir.join("static").join("app").join("index.html"),
            b"<!doctype html><html><body>GENEZIS_DEV23_APP</body></html>",
        )
        .expect("write index.html");
        fs::write(assets.join("app.js"), b"console.log('dev23-app-ok');")
            .expect("write app.js");
        dir
    }

    fn healthy_inputs() -> ReadinessInputs {
        ReadinessInputs {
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
        }
    }

    fn raw_http_request(addr: SocketAddr, raw: &str) -> (u16, String, Vec<u8>) {
        let mut stream = TcpStream::connect(addr).expect("connect loopback");
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("set read timeout");
        stream.write_all(raw.as_bytes()).expect("write request");
        stream.flush().expect("flush request");

        let mut buf = Vec::new();
        stream.read_to_end(&mut buf).expect("read response");

        let split = buf
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .expect("header/body separator");
        let head = String::from_utf8(buf[..split].to_vec()).expect("utf8 head");
        let body = buf[split + 4..].to_vec();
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
        (status, content_type, body)
    }

    #[test]
    fn ingress_serves_health_static_assets_and_real_dispatcher_contracts() {
        let release_dir = make_temp_release_dir("ingress");
        let adapter_file = release_dir.join("adapter.json");
        fs::write(&adapter_file, r#"{"token":"synthetic-dev23-adapter-tok"}"#)
            .expect("write adapter file");
        let adapter = FunctionalSessionAdapter::load_from_file(&adapter_file).expect("load adapter");
        assert!(!format!("{adapter:?}").contains("synthetic-dev23-adapter-tok"));

        let inputs = Arc::new(RwLock::new(healthy_inputs()));
        let shutdown = Arc::new(ShutdownCoordinator::with_drain_budget(5));
        let live_state = Arc::new(LiveReadinessState::new(
            ProcessMode::Ingress,
            Arc::clone(&inputs),
            Arc::clone(&shutdown),
            Some(adapter),
            None,
        ));

        let mut cfg = ServeRuntimeConfig::new(
            SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0),
            ProcessMode::Ingress,
            release_dir.clone(),
            Arc::clone(&live_state),
        );
        cfg.install_signals = false;

        let server = BoundHttpServer::bind(cfg).expect("bind ingress server");
        let addr = server.local_addr();
        let handle = thread::spawn(move || server.run());

        // 1. /health/live -> 200 LIVE
        let (st, ct, body) = raw_http_request(addr, "GET /health/live HTTP/1.1\r\nHost: localhost\r\n\r\n");
        assert_eq!(st, 200);
        assert!(ct.starts_with("application/json"));
        let v: Value = serde_json::from_slice(&body).expect("live json");
        assert_eq!(v["status"], "LIVE");
        assert_eq!(v["mode"], "ingress");
        assert_eq!(v["external_effects_enabled"], false);

        // 2. /health/ready -> 200 READY
        let (st, _, body) = raw_http_request(addr, "GET /health/ready HTTP/1.1\r\nHost: localhost\r\n\r\n");
        assert_eq!(st, 200);
        let v: Value = serde_json::from_slice(&body).expect("ready json");
        assert_eq!(v["status"], "READY");
        assert_eq!(v["surface"], "ProductIngress");
        assert_eq!(v["post_cold"], false);

        // 3. Static /app/ and /app/assets/app.js
        let (st, ct, body) = raw_http_request(addr, "GET /app/ HTTP/1.1\r\nHost: localhost\r\n\r\n");
        assert_eq!(st, 200);
        assert!(ct.starts_with("text/html"));
        assert!(String::from_utf8_lossy(&body).contains("GENEZIS_DEV23_APP"));

        let (st, ct, body) = raw_http_request(addr, "GET /app/assets/app.js HTTP/1.1\r\nHost: localhost\r\n\r\n");
        assert_eq!(st, 200);
        assert!(ct.starts_with("application/javascript"));
        assert!(String::from_utf8_lossy(&body).contains("dev23-app-ok"));

        // 4. Missing asset -> 404 JSON (NO SPA fallback)
        let (st, ct, body) = raw_http_request(addr, "GET /app/assets/missing.js HTTP/1.1\r\nHost: localhost\r\n\r\n");
        assert_eq!(st, 404);
        assert!(ct.starts_with("application/json"));
        let v: Value = serde_json::from_slice(&body).expect("missing asset json");
        assert_eq!(v["error"], "ASSET_NOT_FOUND");

        // 5. Path traversal rejected -> 400 JSON
        let (st, ct, body) = raw_http_request(addr, "GET /app/../adapter.json HTTP/1.1\r\nHost: localhost\r\n\r\n");
        assert_eq!(st, 400);
        assert!(ct.starts_with("application/json"));
        let v: Value = serde_json::from_slice(&body).expect("traversal json");
        assert_eq!(v["error"], "INVALID_ASSET_PATH");

        // 6. POST /v2/contracts/dev09.fixture.echo.v1 missing manifest -> 400 JSON
        let echo_body = r#"{"request_id":"req-1","scope_id":"fixture-tenant-a","input":{"text":"hello-dev23"}}"#;
        let req_bad_manifest = format!(
            "POST /v2/contracts/dev09.fixture.echo.v1 HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\n\r\n{}",
            echo_body.len(),
            echo_body
        );
        let (st, ct, body) = raw_http_request(addr, &req_bad_manifest);
        assert_eq!(st, 400);
        assert!(ct.starts_with("application/json"));
        let v: Value = serde_json::from_slice(&body).expect("bad manifest json");
        assert_eq!(v["error"], "UNSUPPORTED_CONTRACT_MANIFEST");

        // 7. POST /v2/contracts/dev09.fixture.echo.v1 without valid session token -> fails closed 401 JSON
        let req_unauth = format!(
            "POST /v2/contracts/dev09.fixture.echo.v1 HTTP/1.1\r\nHost: localhost\r\nX-Contract-Manifest: 2\r\nContent-Length: {}\r\n\r\n{}",
            echo_body.len(),
            echo_body
        );
        let (st, ct, body) = raw_http_request(addr, &req_unauth);
        assert_eq!(st, 401);
        assert!(ct.starts_with("application/json"));
        let v: Value = serde_json::from_slice(&body).expect("unauth json");
        assert_eq!(v["error"], "UNAUTHENTICATED");

        // 8. POST /v2/contracts/dev09.fixture.echo.v1 WITH valid adapter token -> real Dispatcher 200 JSON!
        let req_ok = format!(
            "POST /v2/contracts/dev09.fixture.echo.v1 HTTP/1.1\r\nHost: localhost\r\nX-Contract-Manifest: 2\r\nX-Functional-Session-Token: synthetic-dev23-adapter-tok\r\nContent-Length: {}\r\n\r\n{}",
            echo_body.len(),
            echo_body
        );
        let (st, ct, body) = raw_http_request(addr, &req_ok);
        assert_eq!(st, 200);
        assert!(ct.starts_with("application/json"));
        let v: Value = serde_json::from_slice(&body).expect("dispatch echo json");
        assert_eq!(v["scope_id"], "fixture-tenant-a");
        assert_eq!(v["result"]["echo"], "hello-dev23");

        // 9. Unknown command -> 404 JSON (NEVER HTML SPA fallback!)
        let req_unknown = format!(
            "POST /v2/contracts/dev99.unknown.cmd.v1 HTTP/1.1\r\nHost: localhost\r\nX-Contract-Manifest: 2\r\nX-Functional-Session-Token: synthetic-dev23-adapter-tok\r\nContent-Length: {}\r\n\r\n{}",
            echo_body.len(),
            echo_body
        );
        let (st, ct, body) = raw_http_request(addr, &req_unknown);
        assert_eq!(st, 404);
        assert!(ct.starts_with("application/json"));
        let v: Value = serde_json::from_slice(&body).expect("unknown cmd json");
        assert_eq!(v["error"], "NOT_FOUND");

        // 10. Dynamic readiness flip -> 503 on both /health/ready and /v2/contracts/*
        {
            let mut guard = inputs.write().expect("write readiness inputs");
            guard.recovery.state = RecoveryMode::RestoreLocked;
            guard.recovery.cold_restore_ever_started = true;
        }
        let (st, _, body) = raw_http_request(addr, "GET /health/ready HTTP/1.1\r\nHost: localhost\r\n\r\n");
        assert_eq!(st, 503);
        let v: Value = serde_json::from_slice(&body).expect("not ready json");
        assert_eq!(v["status"], "NOT_READY");

        let (st, ct, body) = raw_http_request(addr, &req_ok);
        assert_eq!(st, 503);
        assert!(ct.starts_with("application/json"));
        let v: Value = serde_json::from_slice(&body).expect("not ready dispatch json");
        assert_eq!(v["error"], "NOT_READY");

        // Clean drain shutdown -> EXIT_OK
        shutdown.begin_drain();
        let outcome = handle.join().expect("join ingress server");
        assert_eq!(outcome.exit_code, EXIT_OK);
        assert!(!outcome.external_effects_enabled);
        assert!(outcome.requests_handled >= 10);

        let _ = fs::remove_dir_all(&release_dir);
    }

    #[test]
    fn worker_mode_disables_ingress_runs_no_effect_heartbeats_and_preserves_unknown() {
        let release_dir = make_temp_release_dir("worker");
        let inputs = Arc::new(RwLock::new(healthy_inputs()));
        let shutdown = Arc::new(ShutdownCoordinator::with_drain_budget(5));
        shutdown.record_unknown_effect("eff-dev23-unknown-01");

        let live_state = Arc::new(LiveReadinessState::new(
            ProcessMode::Worker,
            Arc::clone(&inputs),
            Arc::clone(&shutdown),
            None,
            None,
        ));

        let mut cfg = ServeRuntimeConfig::new(
            SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0),
            ProcessMode::Worker,
            release_dir.clone(),
            Arc::clone(&live_state),
        );
        cfg.install_signals = false;
        cfg.worker_heartbeat_interval = Duration::from_millis(10);

        let server = BoundHttpServer::bind(cfg).expect("bind worker server");
        let addr = server.local_addr();
        let handle = thread::spawn(move || server.run());

        // Wait briefly for at least one worker heartbeat.
        thread::sleep(Duration::from_millis(50));

        // /health/live and /health/ready work in Worker mode.
        let (st, _, body) = raw_http_request(addr, "GET /health/live HTTP/1.1\r\nHost: localhost\r\n\r\n");
        assert_eq!(st, 200);
        let v: Value = serde_json::from_slice(&body).expect("worker live json");
        assert_eq!(v["mode"], "worker");
        assert_eq!(v["external_effects_enabled"], false);

        // /app/ and /v2/contracts/* MUST return 404 INGRESS_DISABLED_IN_WORKER_MODE.
        let (st, ct, body) = raw_http_request(addr, "GET /app/ HTTP/1.1\r\nHost: localhost\r\n\r\n");
        assert_eq!(st, 404);
        assert!(ct.starts_with("application/json"));
        let v: Value = serde_json::from_slice(&body).expect("worker app disabled json");
        assert_eq!(v["error"], "INGRESS_DISABLED_IN_WORKER_MODE");

        let (st, ct, body) = raw_http_request(
            addr,
            "POST /v2/contracts/dev09.fixture.echo.v1 HTTP/1.1\r\nHost: localhost\r\nX-Contract-Manifest: 2\r\nContent-Length: 2\r\n\r\n{}",
        );
        assert_eq!(st, 404);
        assert!(ct.starts_with("application/json"));
        let v: Value = serde_json::from_slice(&body).expect("worker contract disabled json");
        assert_eq!(v["error"], "INGRESS_DISABLED_IN_WORKER_MODE");

        shutdown.begin_drain();
        let outcome = handle.join().expect("join worker server");
        assert_eq!(outcome.exit_code, EXIT_OK);
        assert_eq!(outcome.mode, ProcessMode::Worker);
        assert!(outcome.worker_heartbeats >= 1);
        assert!(!outcome.external_effects_enabled);
        assert_eq!(
            outcome.unknown_effects_preserved,
            vec!["eff-dev23-unknown-01".to_owned()]
        );

        let _ = fs::remove_dir_all(&release_dir);
    }

    #[test]
    fn rejects_non_loopback_bind_address() {
        let release_dir = make_temp_release_dir("nonloop");
        let inputs = Arc::new(RwLock::new(healthy_inputs()));
        let shutdown = Arc::new(ShutdownCoordinator::new());
        let live_state = Arc::new(LiveReadinessState::new(
            ProcessMode::Ingress,
            inputs,
            shutdown,
            None,
            None,
        ));
        let mut cfg = ServeRuntimeConfig::new(
            SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0),
            ProcessMode::Ingress,
            release_dir.clone(),
            live_state,
        );
        cfg.install_signals = false;

        assert!(matches!(
            BoundHttpServer::bind(cfg),
            Err(HttpServerError::InvalidListenAddr)
        ));
        let _ = fs::remove_dir_all(&release_dir);
    }
}

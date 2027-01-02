//! DEV-23/24 S4: Loopback HTTP/1.1 server (`/health/live`, `/health/ready`,
//! `/app/`, `/v2/contracts/{childID}` via real Registry/Dispatcher,
//! `/v2/op/entry`, `/v2/bootstrap/admit` via real DEV-10 `CoreBootstrapService`,
//! `/internal/worker/admit` via real durable DEV-16/17 `DurableWorkerService`)
//! and bounded no-effect worker heartbeat loop with SIGTERM/SIGINT graceful drain.
//!
//! B23-02: Authoritative recovery readiness strictly via
//! `restore_budget::verify_authoritative_recovery_state` + live DB readiness probe
//! (zero raw `RecoverySnapshot`/`RecoveryProjection` JSON fallback).
//! B23-04: Unified DOC-P04 readiness enforced consistently across
//! `ProductIngress`, `WorkerAdmission`, `OpEntry`, and `BootstrapAdmission`.
//! Zero `chrono::Utc::now()` / `Local::now()` usage (`std::time::SystemTime::now()` only).
#![allow(dead_code)]

use super::{
    authority_port::{AuthorityPortError, OpOperationalAction, verify_active_op_session},
    bootstrap_bridge::{BootstrapAdmitRequest, CoreBootstrapService},
    browser_session::{
        BrowserHttpOutcome, BrowserRequestMeta, BrowserSessionService, CSRF_COOKIE_NAME,
        SESSION_COOKIE_NAME, is_dev25_contract, parse_cookie_header,
    },
    readiness::{
        AdmissionSurface, DEFAULT_DRAIN_BUDGET_SECS, EXIT_CONFIG, EXIT_SOFTWARE, EXIT_TEMPFAIL,
        EXIT_UNAVAILABLE, EXIT_USAGE, ProcessMode, ReadinessInputs, ReadinessVerdict, RecoveryMode,
        RecoverySnapshot, ShutdownCoordinator, evaluate_readiness, install_shutdown_handlers,
    },
    restore_budget::{RecoveryProjection, RecoveryStateKind, verify_authoritative_recovery_state},
    worker_bridge::{DurableWorkerRequest, DurableWorkerService},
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
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const MAX_HEADER_BYTES: usize = 16 * 1024;
const MAX_HEADER_COUNT: usize = 64;
const MAX_REQUEST_BODY_BYTES: usize = 64 * 1024;
const MAX_ADAPTER_TOKEN_BYTES: usize = 4096;
const MAX_CONCURRENT_CONNECTIONS: usize = 64;
const SOCKET_IO_TIMEOUT: Duration = Duration::from_secs(5);
const ACCEPT_POLL_INTERVAL: Duration = Duration::from_millis(20);
// This heartbeat only records a successful diagnostic. It does not dispatch
// work or grant admission. FT checks the entire signed release on each beat.
#[cfg(feature = "ft-continuous")]
const DEFAULT_WORKER_HEARTBEAT_INTERVAL: Duration = Duration::from_secs(10);
#[cfg(not(feature = "ft-continuous"))]
const DEFAULT_WORKER_HEARTBEAT_INTERVAL: Duration = Duration::from_millis(50);
const MINI_APP_CSP: &str = "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; connect-src 'self'; img-src 'self' data:; object-src 'none'; base-uri 'none'; frame-ancestors 'self' https://web.telegram.org https://*.telegram.org";
// The SDK loader uses the fixed ?6 URL; CSP host-source paths cannot pin queries.
const BOOTSTRAP_ENTRY_CSP: &str = "default-src 'self'; script-src 'self' https://oauth.telegram.org/js/telegram-login.js; style-src 'self' 'unsafe-inline'; connect-src 'self'; img-src 'self' data:; object-src 'none'; base-uri 'none'; frame-ancestors 'self' https://web.telegram.org https://*.telegram.org";
const CACHE_CONTROL_NO_STORE: &str = "no-store";
const CACHE_CONTROL_IMMUTABLE: &str = "public, max-age=31536000, immutable";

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

fn current_os_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())
        .unwrap_or(0)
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

/// Live database readiness observation returned by `LiveReadinessState::live_db_probe`
/// on every readiness evaluation (`B23-02`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct LiveDbReadinessObservation {
    pub connected: bool,
    pub schema_compatible: bool,
    pub clock_skew_secs: i64,
    pub db_cold_restore_ever_started: bool,
}

pub type LiveDbProbe = Arc<dyn Fn() -> Result<LiveDbReadinessObservation, ()> + Send + Sync>;

fn recovery_projection_to_snapshot(proj: &RecoveryProjection) -> RecoverySnapshot {
    let state = match proj.state {
        RecoveryStateKind::Normal => RecoveryMode::Normal,
        RecoveryStateKind::RestoreLocked => RecoveryMode::RestoreLocked,
        RecoveryStateKind::ReopenPending => RecoveryMode::ReopenPending,
    };
    RecoverySnapshot {
        state,
        generation: proj.generation,
        fence: proj.fence,
        case_id: proj.case_id.clone(),
        lease_id: proj.lease_id.clone(),
        cold_restore_ever_started: proj.cold_restore_ever_started,
        all_mandatory_targets_verified: proj.all_mandatory_targets_verified,
        completed_case_stored: proj.completed_case_stored,
        final_receipt_fence_matches: proj.final_receipt_fence_matches,
        valid_recovery_ready_ack_generation: proj.valid_recovery_ready_ack_generation,
        privacy_and_unknown_barriers_clear: proj.privacy_and_unknown_barriers_clear,
    }
}

/// Shared live readiness and shutdown state evaluated dynamically on every
/// `/health/ready`, `/v2/contracts/*`, `/v2/op/entry`, `/v2/bootstrap/admit`,
/// `/internal/worker/admit`, and periodic worker tick.
/// Server-selected browser/Telegram transport configuration. No query/body can
/// select pilot capabilities. Test API overrides are explicit server parameters.
#[derive(Clone, Debug)]
pub struct BrowserHttpConfig {
    pub environment: String,
    pub public_origin: String,
    pub allowed_browser_origins: Vec<String>,
    pub webhook_route_id: String,
    pub telegram_api: super::telegram_bot_api::TelegramApiConfig,
}
impl BrowserHttpConfig {
    /// Process-owned isolated fixture input, never a browser request field.
    pub(crate) fn from_server_environment(
        config: &crate::config::StaticConfig,
    ) -> Result<Self, &'static str> {
        let value = match std::env::var("GENEZIS_ISOLATED_TELEGRAM_API_URL") {
            Ok(value) => Some(value),
            Err(std::env::VarError::NotPresent) => None,
            Err(_) => return Err("INVALID_ISOLATED_TELEGRAM_API_URL"),
        };
        let mut browser = Self::from_static(config);
        if let Some(value) = value {
            if !matches!(browser.environment.as_str(), "pilot" | "synthetic") {
                return Err("ISOLATED_TELEGRAM_API_PROFILE_DENIED");
            }
            browser.telegram_api.base_url = isolated_telegram_api_url(&value)?;
        }
        Ok(browser)
    }

    pub fn from_static(config: &crate::config::StaticConfig) -> Self {
        Self {
            environment: config.environment().into(),
            public_origin: config
                .value("public_origin")
                .and_then(Value::as_str)
                .unwrap_or("")
                .into(),
            allowed_browser_origins: config
                .value("allowed_browser_origins")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default(),
            webhook_route_id: "platform".into(),
            telegram_api: super::telegram_bot_api::TelegramApiConfig {
                base_url: "https://api.telegram.org".into(),
                ca_cert_path: None,
                timeout_secs: 10,
            },
        }
    }
}

fn isolated_telegram_api_url(value: &str) -> Result<String, &'static str> {
    const INVALID: &str = "INVALID_ISOLATED_TELEGRAM_API_URL";
    if value.trim() != value || value.chars().any(char::is_control) {
        return Err(INVALID);
    }
    let authority = value.strip_prefix("http://").ok_or(INVALID)?;
    let authority = authority.strip_suffix('/').unwrap_or(authority);
    // SocketAddr parsing requires a literal IP and explicit port. It rejects
    // DNS names, userinfo, paths, query and fragment without any DNS lookup.
    let address: std::net::SocketAddr = authority.parse().map_err(|_| INVALID)?;
    if !address.ip().is_loopback() || address.port() == 0 {
        return Err(INVALID);
    }
    Ok(format!("http://{address}"))
}

#[cfg(test)]
mod live01_isolated_api_tests {
    use super::isolated_telegram_api_url;

    #[test]
    fn live01_isolated_api_allows_only_loopback_fixture_origins() {
        for value in [
            "http://127.0.0.1:18080",
            "http://[::1]:18080/",
            "http://127.0.0.1:80",
        ] {
            assert!(isolated_telegram_api_url(value).is_ok());
        }
        for value in [
            "http://localhost:18080",
            "http://example.com:18080",
            "http://192.168.1.1:18080",
            "https://api.telegram.org",
            "http://127.0.0.1",
            "http://127.0.0.1:0",
            "http://user@127.0.0.1:18080",
            "http://127.0.0.1:18080/bot",
            "http://127.0.0.1:18080/?x=1",
            "http://127.0.0.1:18080/#x",
            " http://127.0.0.1:18080",
            "http://127.0.0.1:18080\n",
        ] {
            assert!(isolated_telegram_api_url(value).is_err(), "{value}");
        }
    }
}

pub struct LiveReadinessState {
    pub mode: ProcessMode,
    pub inputs: Arc<RwLock<ReadinessInputs>>,
    pub shutdown: Arc<ShutdownCoordinator>,
    pub session_adapter: Option<FunctionalSessionAdapter>,
    pub recovery_state_path: Option<PathBuf>,
    pub recovery_trust_path: Option<PathBuf>,
    pub op_authority_store_path: Option<PathBuf>,
    pub expected_deployment_id: Option<String>,
    pub live_db_probe: Option<LiveDbProbe>,
    pub browser_config: Option<BrowserHttpConfig>,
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
            recovery_trust_path: None,
            op_authority_store_path: None,
            expected_deployment_id: None,
            live_db_probe: None,
            browser_config: None,
        }
    }

    pub fn with_browser_config(mut self, config: BrowserHttpConfig) -> Self {
        self.browser_config = Some(config);
        self
    }

    pub fn with_authoritative_sources(
        mut self,
        recovery_trust_path: Option<PathBuf>,
        op_authority_store_path: Option<PathBuf>,
        expected_deployment_id: Option<String>,
        live_db_probe: Option<LiveDbProbe>,
    ) -> Self {
        self.recovery_trust_path = recovery_trust_path;
        self.op_authority_store_path = op_authority_store_path;
        self.expected_deployment_id = expected_deployment_id;
        self.live_db_probe = live_db_probe;
        self
    }

    /// Captures a consistent snapshot of current readiness inputs:
    /// - When `recovery_state_path` is configured, verifies the authoritative
    ///   `RecoveryControlStore` strictly against `recovery_trust_path` via
    ///   `restore_budget::verify_authoritative_recovery_state` (zero raw
    ///   `RecoverySnapshot`/`RecoveryProjection` JSON fallback; missing trust
    ///   or verification failure fails closed with `unverified_fail_closed()`).
    /// - When `live_db_probe` is configured, executes the live DB probe dynamically
    ///   and fails closed if DB shows `cold_restore_ever_started == true` while
    ///   file recovery claims Genesis!
    /// - Syncs POSIX shutdown drain state and forces `external_effects_enabled = false`.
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
                recovery: RecoverySnapshot::unverified_fail_closed(),
                external_effects_enabled: false,
            },
        };

        if let Some(ref state_path) = self.recovery_state_path {
            snapshot.recovery = match self.recovery_trust_path.as_deref() {
                Some(trust_path) => {
                    match verify_authoritative_recovery_state(state_path, trust_path) {
                        Ok(proj) => recovery_projection_to_snapshot(&proj),
                        Err(_) => RecoverySnapshot::unverified_fail_closed(),
                    }
                }
                None => RecoverySnapshot::unverified_fail_closed(),
            };
        }

        if let Some(ref probe) = self.live_db_probe {
            match probe() {
                Ok(obs) => {
                    snapshot.db_connected = obs.connected;
                    snapshot.schema_compatible = obs.schema_compatible;
                    snapshot.db_clock_skew_secs = obs.clock_skew_secs;
                    if obs.db_cold_restore_ever_started && snapshot.recovery.is_genesis() {
                        snapshot.recovery = RecoverySnapshot::unverified_fail_closed();
                    }
                }
                Err(()) => {
                    snapshot.db_connected = false;
                    snapshot.schema_compatible = false;
                }
            }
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
        if self
            .browser_config
            .as_ref()
            .is_some_and(|c| c.environment != "synthetic")
        {
            return false;
        }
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
    pub bootstrap_service: Option<Arc<CoreBootstrapService>>,
    pub worker_service: Option<Arc<DurableWorkerService>>,
    pub browser_service: Option<Arc<BrowserSessionService>>,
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
            bootstrap_service: None,
            worker_service: None,
            browser_service: None,
        }
    }

    pub fn with_b23_04_services(
        mut self,
        bootstrap_service: Option<Arc<CoreBootstrapService>>,
        worker_service: Option<Arc<DurableWorkerService>>,
    ) -> Self {
        self.bootstrap_service = bootstrap_service;
        self.worker_service = worker_service;
        self
    }

    pub fn with_dev25_browser_service(
        mut self,
        browser_service: Option<Arc<BrowserSessionService>>,
    ) -> Self {
        self.browser_service = browser_service;
        self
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
    cache_control: &'static str,
    csp: Option<&'static str>,
    coop: Option<&'static str>,
    set_cookies: Vec<String>,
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
            cache_control: CACHE_CONTROL_NO_STORE,
            csp: None,
            coop: None,
            set_cookies: Vec::new(),
            body,
            suppress_body: false,
        }
    }

    fn from_browser_outcome(outcome: BrowserHttpOutcome) -> Self {
        let body = serde_json::to_vec(&outcome.body).unwrap_or_else(|_| b"{}".to_vec());
        Self {
            status: outcome.status,
            reason: status_reason(outcome.status),
            content_type: "application/json",
            cache_control: CACHE_CONTROL_NO_STORE,
            csp: None,
            coop: None,
            set_cookies: outcome.set_cookies,
            body,
            suppress_body: false,
        }
    }

    fn raw(status: u16, content_type: &'static str, body: Vec<u8>, suppress_body: bool) -> Self {
        Self {
            status,
            reason: status_reason(status),
            content_type,
            cache_control: CACHE_CONTROL_NO_STORE,
            csp: None,
            coop: None,
            set_cookies: Vec::new(),
            body,
            suppress_body,
        }
    }

    fn with_cache_control(mut self, value: &'static str) -> Self {
        self.cache_control = value;
        self
    }

    fn with_csp(mut self, value: &'static str) -> Self {
        self.csp = Some(value);
        self
    }

    fn with_coop(mut self, value: &'static str) -> Self {
        self.coop = Some(value);
        self
    }

    fn write_to(&self, stream: &mut TcpStream) {
        let mut head = format!(
            "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: {}\r\nX-Content-Type-Options: nosniff\r\n",
            self.status,
            self.reason,
            self.content_type,
            self.body.len(),
            self.cache_control,
        );
        if self.content_type == "application/zip" {
            head.push_str("Content-Disposition: attachment; filename=\"genezis-export.zip\"\r\n");
        }
        if let Some(csp) = self.csp {
            head.push_str("Content-Security-Policy: ");
            head.push_str(csp);
            head.push_str("\r\n");
        }
        if let Some(coop) = self.coop {
            head.push_str("Cross-Origin-Opener-Policy: ");
            head.push_str(coop);
            head.push_str("\r\n");
        }
        for cookie in &self.set_cookies {
            head.push_str("Set-Cookie: ");
            head.push_str(cookie);
            head.push_str("\r\n");
        }
        head.push_str("\r\n");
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

    let mut headers: BTreeMap<String, String> = BTreeMap::new();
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
        if key == "cookie" {
            headers
                .entry(key)
                .and_modify(|existing: &mut String| {
                    existing.push_str("; ");
                    existing.push_str(value.trim());
                })
                .or_insert_with(|| value.trim().to_owned());
        } else {
            headers.insert(key, value.trim().to_owned());
        }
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

fn path_has_file_extension(rel_path: &str) -> bool {
    let trimmed = rel_path.trim_end_matches('/');
    let last_segment = trimmed.rsplit('/').next().unwrap_or(trimmed);
    !last_segment.is_empty() && last_segment.contains('.')
}

fn resolve_static_web_root(release_dir: &Path) -> Option<PathBuf> {
    let web_dir = release_dir.join("web");
    if let Ok(canon) = fs::canonicalize(&web_dir) {
        if canon.is_dir() {
            return Some(canon);
        }
    }
    let fallback_dir = release_dir.join("static").join("app");
    if let Ok(canon) = fs::canonicalize(&fallback_dir) {
        if canon.is_dir() {
            return Some(canon);
        }
    }
    None
}

fn serve_static_app_asset(release_dir: &Path, request_path: &str, head_only: bool) -> HttpResponse {
    let raw_rel = if request_path == "/app" || request_path == "/app/" {
        "index.html"
    } else if let Some(rest) = request_path.strip_prefix("/app/") {
        if rest.is_empty() { "index.html" } else { rest }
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

    let Some(canon_root) = resolve_static_web_root(release_dir) else {
        return HttpResponse::json(404, &json!({"error": "ASSET_NOT_FOUND"}));
    };

    // Extensionless SPA routes under `/app/*` serve `index.html` with strict CSP + `no-store`.
    // Asset paths with an extension MUST exist under `web/` (or `static/app/`) or return 404 JSON.
    let effective_rel = if path_has_file_extension(raw_rel) {
        raw_rel
    } else {
        "index.html"
    };

    let mut current = canon_root.clone();
    let mut component_count = 0usize;
    for comp in Path::new(effective_rel).components() {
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
            let resp = HttpResponse::raw(200, ct, bytes, head_only);
            if ct.starts_with("text/html") {
                let resp = resp.with_cache_control(CACHE_CONTROL_NO_STORE);
                if matches!(request_path, "/app" | "/app/" | "/app/entry") {
                    resp.with_csp(BOOTSTRAP_ENTRY_CSP)
                        .with_coop("same-origin-allow-popups")
                } else {
                    resp.with_csp(MINI_APP_CSP)
                }
            } else if effective_rel.starts_with("assets/") || effective_rel.starts_with("vendor/") {
                resp.with_cache_control(CACHE_CONTROL_IMMUTABLE)
            } else {
                resp.with_cache_control(CACHE_CONTROL_NO_STORE)
            }
        }
        Err(_) => HttpResponse::json(404, &json!({"error": "ASSET_NOT_FOUND"})),
    }
}

fn build_browser_request_meta(
    req: &ParsedHttpRequest,
    bound_addr: SocketAddr,
    live_state: &LiveReadinessState,
) -> BrowserRequestMeta {
    let cookies = parse_cookie_header(req.headers.get("cookie").map(String::as_str));
    BrowserRequestMeta {
        session_cookie: cookies.get(SESSION_COOKIE_NAME).cloned(),
        csrf_cookie: cookies.get(CSRF_COOKIE_NAME).cloned(),
        csrf_header: req.headers.get("x-csrf-token").cloned(),
        origin_header: req.headers.get("origin").cloned(),
        host_header: req.headers.get("host").cloned(),
        expected_origin: live_state
            .browser_config
            .as_ref()
            .map(|c| c.public_origin.clone())
            .unwrap_or_else(|| format!("http://{bound_addr}")),
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_contract_dispatch(
    req: &ParsedHttpRequest,
    child_id: &str,
    bound_addr: SocketAddr,
    live_state: &LiveReadinessState,
    dispatcher: &Dispatcher,
    browser_service: Option<&BrowserSessionService>,
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    worker_service: Option<&DurableWorkerService>,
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

    if child_id == "CR-02.bootstrap.session.establish.v1"
        && live_state
            .browser_config
            .as_ref()
            .is_some_and(|c| c.environment == "pilot")
    {
        let Some(config) = live_state.browser_config.as_ref() else {
            return HttpResponse::json(503, &json!({"error":"BOOTSTRAP_RUNTIME_UNAVAILABLE"}));
        };
        if !browser_boundary_allowed(req, config, true) {
            return HttpResponse::json(403, &json!({"error":"ORIGIN_OR_HOST_MISMATCH"}));
        }
        let Some(svc) = browser_service else {
            return HttpResponse::json(503, &json!({"error":"BROWSER_RUNTIME_UNAVAILABLE"}));
        };
        let cookies = parse_cookie_header(req.headers.get("cookie").map(String::as_str));
        let outcome = rt_handle.block_on(
            svc.handle_native_bootstrap_consume(
                &req.body,
                req.headers.get("origin").map(String::as_str).unwrap_or(""),
                cookies
                    .get("__Host-genezis_bootstrap_context")
                    .map(String::as_str),
                req.headers.get("x-csrf-token").map(String::as_str),
            ),
        );
        return match outcome {
            Ok(value) => HttpResponse::from_browser_outcome(value),
            Err(error) => HttpResponse::json(error.http_status(), &json!({"error":error.code()})),
        };
    }

    #[cfg(feature = "ft-provisioning")]
    if matches!(child_id, "FT.platform.admin.v1" | "FT.projects.v1" | "FT.commands.v1" | "FT.connection.v1" | "FT.session.idle.v1" | "FT.support.schedule.v1") {
        if manifest_hdr != "2" || req.headers.get("x-contract-version").map(String::as_str) != Some("1") {
            return HttpResponse::json(400, &json!({"error":"INVALID_CONTRACT_VERSION"}));
        }
        if !live_state.browser_config.as_ref().is_some_and(|c| browser_boundary_allowed(req,c,true)) {
            return HttpResponse::json(403, &json!({"error":"ORIGIN_OR_HOST_MISMATCH"}));
        }
    }
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    if super::browser_session::is_ft_export(child_id)
        || super::portal::profile_handle::deletion::handles(child_id)
    {
        if manifest_hdr != "2" || req.headers.get("x-contract-version").map(String::as_str) != Some("1") {
            return HttpResponse::json(400, &json!({"error":"INVALID_CONTRACT_VERSION"}));
        }
        if !live_state.browser_config.as_ref().is_some_and(|c| browser_boundary_allowed(req,c,true)) {
            return HttpResponse::json(403, &json!({"error":"ORIGIN_OR_HOST_MISMATCH"}));
        }
    }
    if is_dev25_contract(child_id) {
        let Some(svc) = browser_service else {
            return HttpResponse::json(
                503,
                &json!({
                    "code": "TEMPORARILY_UNAVAILABLE",
                    "correlation_id": "corr-browser-runtime-unavailable",
                    "retryable": true,
                }),
            );
        };
        let meta = build_browser_request_meta(req, bound_addr, live_state);
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        if child_id == "FT.commands.v1" && req.body.len() <= 8192 {
            if let Ok(review) = serde_json::from_slice::<super::worker_bridge::review_message::Request>(&req.body) {
                if super::browser_session::verify_browser_origin_and_csrf(&meta, true).is_err() {
                    return HttpResponse::json(403, &json!({"code":"FT_REQUEST_DENIED"}));
                }
                let Some(cookie) = meta.session_cookie.as_deref() else {
                    return HttpResponse::json(401, &json!({"code":"SESSION_COOKIE_REQUIRED"}));
                };
                let Some(worker) = worker_service else {
                    return HttpResponse::json(503, &json!({"code":"FT_WORKER_UNAVAILABLE"}));
                };
                return match rt_handle.block_on(worker.review_group_message(cookie, review)) {
                    Ok(result) => HttpResponse::json(200, &json!({
                        "result":result,
                        "correlation_id":super::browser_session::fresh_correlation_id()
                    })),
                    Err(e) => HttpResponse::json(e.http_status(), &json!({"code":e.code()})),
                };
            }
            #[derive(serde::Deserialize)]
            #[serde(tag = "op", deny_unknown_fields)]
            enum ApplicantCheck {
                #[serde(rename = "check_applicant_membership")]
                Check { project_id: String, submission_id: String, expected_version: u64 },
            }
            if let Ok(ApplicantCheck::Check { project_id, submission_id, expected_version }) =
                serde_json::from_slice::<ApplicantCheck>(&req.body)
            {
                if super::browser_session::verify_browser_origin_and_csrf(&meta, true).is_err() {
                    return HttpResponse::json(403, &json!({"code":"FT_REQUEST_DENIED"}));
                }
                let Some(cookie) = meta.session_cookie.as_deref() else {
                    return HttpResponse::json(401, &json!({"code":"SESSION_COOKIE_REQUIRED"}));
                };
                let Some(worker) = worker_service else {
                    return HttpResponse::json(503, &json!({"code":"FT_WORKER_UNAVAILABLE"}));
                };
                return match rt_handle.block_on(worker.check_applicant_membership(
                    cookie, &project_id, &submission_id, expected_version,
                )) {
                    Ok((status, checked_at)) => HttpResponse::json(200, &json!({
                        "result":{"status":status,"checked_at":checked_at},
                        "correlation_id":super::browser_session::fresh_correlation_id()
                    })),
                    Err(e) => HttpResponse::json(e.http_status(), &json!({"code":e.code()})),
                };
            }
            #[derive(serde::Deserialize)]
            #[serde(tag = "op", deny_unknown_fields)]
            enum PollPublishedWarning {
                #[serde(rename = "poll_published_warning")]
                Poll {
                    project_id: String,
                    resource_id: String,
                    rule_id: String,
                    rule_version: u64,
                },
            }
            if let Ok(PollPublishedWarning::Poll { project_id, resource_id, rule_id, rule_version }) =
                serde_json::from_slice::<PollPublishedWarning>(&req.body)
            {
                if super::browser_session::verify_browser_origin_and_csrf(&meta, true).is_err() {
                    return HttpResponse::json(403, &json!({"code":"FT_REQUEST_DENIED"}));
                }
                let Some(cookie) = meta.session_cookie.as_deref() else {
                    return HttpResponse::json(401, &json!({"code":"SESSION_COOKIE_REQUIRED"}));
                };
                let Some(worker) = worker_service else {
                    return HttpResponse::json(503, &json!({"code":"FT_WORKER_UNAVAILABLE"}));
                };
                return match rt_handle.block_on(worker.poll_published_warning(
                    cookie, &project_id, &resource_id, &rule_id, rule_version,
                )) {
                    Ok(status) => HttpResponse::json(200, &json!({
                        "result":{"status":status},
                        "correlation_id":super::browser_session::fresh_correlation_id()
                    })),
                    Err(e) => HttpResponse::json(e.http_status(), &json!({"code":e.code()})),
                };
            }
            #[derive(serde::Deserialize)]
            #[serde(deny_unknown_fields)]
            struct PollGroup {
                op: String,
                project_id: String,
                binding_id: String,
                resource_id: String,
            }
            if let Ok(group) = serde_json::from_slice::<PollGroup>(&req.body) {
                if group.op == "poll_membership_event" {
                    if super::browser_session::verify_browser_origin_and_csrf(&meta, true).is_err() {
                        return HttpResponse::json(403, &json!({"code":"FT_REQUEST_DENIED"}));
                    }
                    let Some(cookie) = meta.session_cookie.as_deref() else {
                        return HttpResponse::json(401, &json!({"code":"SESSION_COOKIE_REQUIRED"}));
                    };
                    let Some(worker) = worker_service else {
                        return HttpResponse::json(503, &json!({"code":"FT_WORKER_UNAVAILABLE"}));
                    };
                    return match rt_handle.block_on(worker.poll_ft_group(
                        cookie, &group.project_id, &group.binding_id, &group.resource_id,
                    )) {
                        Ok(status) => HttpResponse::json(200, &json!({
                            "result":{"status":status},
                            "correlation_id":super::browser_session::fresh_correlation_id()
                        })),
                        Err(e) => HttpResponse::json(e.http_status(), &json!({"code":e.code()})),
                    };
                }
            }
        }
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        let outcome = rt_handle.block_on(svc.dispatch_with_worker(child_id, &req.body, &meta, worker_service));
        #[cfg(not(all(feature = "ft-provisioning", target_os = "linux")))]
        let outcome = rt_handle.block_on(svc.dispatch_contract(child_id, &req.body, &meta));
        return HttpResponse::from_browser_outcome(outcome);
    }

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

fn handle_testing_endpoint(
    req: &ParsedHttpRequest,
    live_state: &LiveReadinessState,
    browser_service: Option<&BrowserSessionService>,
    rt_handle: &tokio::runtime::Handle,
) -> HttpResponse {
    if !live_state.mode.allows_ingress() {
        return HttpResponse::json(404, &json!({"error": "INGRESS_DISABLED_IN_WORKER_MODE"}));
    }
    if live_state.session_adapter.is_none()
        || live_state
            .browser_config
            .as_ref()
            .is_some_and(|c| c.environment != "synthetic")
    {
        return HttpResponse::json(404, &json!({"error": "ROUTE_NOT_FOUND"}));
    }
    if req.method != "POST" {
        return HttpResponse::json(405, &json!({"error": "METHOD_NOT_ALLOWED"}));
    }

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

    // Privileged test mutation endpoints strictly require `X-Functional-Session-Token`
    // (adapter secret only, NEVER accepting browser cookies).
    let requires_adapter_secret = matches!(
        req.path.as_str(),
        "/v2/testing/seed-home"
            | "/v2/testing/mutate-capability"
            | "/v2/testing/attribution-event"
            | "/v2/testing/entry-event"
    );
    if requires_adapter_secret {
        let tok = req
            .headers
            .get("x-functional-session-token")
            .map(String::as_str);
        if !live_state.verify_functional_token(tok) {
            return HttpResponse::json(
                401,
                &json!({
                    "error": "FUNCTIONAL_ADAPTER_TOKEN_REQUIRED",
                    "external_effects_enabled": false,
                }),
            );
        }
    }

    let Some(svc) = browser_service else {
        return HttpResponse::json(
            503,
            &json!({
                "error": "BROWSER_SESSION_RUNTIME_UNAVAILABLE",
                "external_effects_enabled": false,
            }),
        );
    };

    let result = match req.path.as_str() {
        "/v2/testing/synthetic-entry" => rt_handle.block_on(svc.handle_synthetic_entry(&req.body)),
        "/v2/testing/seed-home" => rt_handle.block_on(svc.handle_seed_home(&req.body)),
        "/v2/testing/mutate-capability" => {
            rt_handle.block_on(svc.handle_mutate_capability(&req.body))
        }
        "/v2/testing/attribution-event" => {
            rt_handle.block_on(svc.handle_attribution_event(&req.body))
        }
        "/v2/testing/entry-event" => rt_handle.block_on(svc.handle_entry_event(&req.body)),
        _ => return HttpResponse::json(404, &json!({"error": "ROUTE_NOT_FOUND"})),
    };

    match result {
        Ok(outcome) => HttpResponse::from_browser_outcome(outcome),
        Err(err) => HttpResponse::json(
            err.http_status(),
            &json!({
                "error": err.code(),
                "code": err.contract_code(),
                "external_effects_enabled": false,
            }),
        ),
    }
}

fn parse_op_action(raw: &str) -> Option<OpOperationalAction> {
    match raw {
        "ConfigRead" | "CONFIG_READ" => Some(OpOperationalAction::ConfigRead),
        "ConfigApply" | "CONFIG_APPLY" => Some(OpOperationalAction::ConfigApply),
        "ConfigActivate" | "CONFIG_ACTIVATE" => Some(OpOperationalAction::ConfigActivate),
        "ConfigMigrate" | "CONFIG_MIGRATE" => Some(OpOperationalAction::ConfigMigrate),
        "ReleaseSwitch" | "RELEASE_SWITCH" => Some(OpOperationalAction::ReleaseSwitch),
        _ => None,
    }
}

fn handle_op_entry(req: &ParsedHttpRequest, live_state: &LiveReadinessState) -> HttpResponse {
    if !live_state.mode.allows_ingress() {
        return HttpResponse::json(404, &json!({"error": "INGRESS_DISABLED_IN_WORKER_MODE"}));
    }
    if req.method != "POST" {
        return HttpResponse::json(405, &json!({"error": "METHOD_NOT_ALLOWED"}));
    }

    let verdict = live_state.evaluate(AdmissionSurface::OpEntry);
    if !verdict.ready {
        return HttpResponse::json(
            503,
            &json!({
                "error": "NOT_READY",
                "surface": "OpEntry",
                "codes": verdict.codes,
            }),
        );
    }

    let Some(_permit) = live_state.shutdown.try_admit_request_guard() else {
        return HttpResponse::json(
            503,
            &json!({
                "error": "NOT_READY",
                "surface": "OpEntry",
                "codes": ["SHUTTING_DOWN_DRAIN"],
            }),
        );
    };

    let body_json: Option<Value> = if req.body.is_empty() {
        None
    } else {
        match serde_json::from_slice::<Value>(&req.body) {
            Ok(v) if v.is_object() => Some(v),
            _ => return HttpResponse::json(400, &json!({"error": "INVALID_REQUEST"})),
        }
    };

    let session_id = body_json
        .as_ref()
        .and_then(|v| v.get("op_session_id").and_then(Value::as_str))
        .or_else(|| req.headers.get("x-op-session-id").map(String::as_str))
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let session_secret = body_json
        .as_ref()
        .and_then(|v| v.get("op_session_secret").and_then(Value::as_str))
        .or_else(|| req.headers.get("x-op-session-secret").map(String::as_str))
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let (Some(session_id), Some(session_secret)) = (session_id, session_secret) else {
        return HttpResponse::json(401, &json!({"error": "OP_SESSION_REQUIRED"}));
    };

    let expected_action = match body_json
        .as_ref()
        .and_then(|v| v.get("action").and_then(Value::as_str))
    {
        Some(raw) => match parse_op_action(raw) {
            Some(act) => act,
            None => return HttpResponse::json(400, &json!({"error": "INVALID_OP_ACTION"})),
        },
        None => OpOperationalAction::ConfigRead,
    };

    let Some(store_path) = live_state.op_authority_store_path.as_deref() else {
        return HttpResponse::json(401, &json!({"error": "OP_AUTHORITY_STORE_UNAVAILABLE"}));
    };

    let os_now = current_os_unix_secs();
    match verify_active_op_session(
        store_path,
        session_id,
        session_secret,
        expected_action,
        os_now,
    ) {
        Ok(verified) => {
            if let Some(ref expected_dep) = live_state.expected_deployment_id {
                if verified.deployment_id != *expected_dep {
                    return HttpResponse::json(403, &json!({"error": "OP_DEPLOYMENT_MISMATCH"}));
                }
            }
            HttpResponse::json(
                200,
                &json!({
                    "status": "OP_ENTRY_ALLOWED",
                    "surface": "OpEntry",
                    "deployment_id": verified.deployment_id,
                    "principal_id": verified.principal_id,
                    "session_id": verified.session_id,
                    "roster_id": verified.roster_id,
                    "allowed_actions": verified.allowed_actions,
                    "external_effects_enabled": false,
                }),
            )
        }
        Err(err) => {
            let status = match err {
                AuthorityPortError::Forbidden(_) => 403,
                _ => 401,
            };
            HttpResponse::json(status, &json!({"error": err.code()}))
        }
    }
}

fn handle_bootstrap_admit(
    req: &ParsedHttpRequest,
    live_state: &LiveReadinessState,
    bootstrap_service: Option<&CoreBootstrapService>,
    rt_handle: &tokio::runtime::Handle,
) -> HttpResponse {
    if !live_state.mode.allows_ingress() {
        return HttpResponse::json(404, &json!({"error": "INGRESS_DISABLED_IN_WORKER_MODE"}));
    }
    if req.method != "POST" {
        return HttpResponse::json(405, &json!({"error": "METHOD_NOT_ALLOWED"}));
    }

    let verdict = live_state.evaluate(AdmissionSurface::BootstrapAdmission);
    if !verdict.ready {
        return HttpResponse::json(
            503,
            &json!({
                "error": "NOT_READY",
                "surface": "BootstrapAdmission",
                "codes": verdict.codes,
            }),
        );
    }

    let Some(_permit) = live_state.shutdown.try_admit_request_guard() else {
        return HttpResponse::json(
            503,
            &json!({
                "error": "NOT_READY",
                "surface": "BootstrapAdmission",
                "codes": ["SHUTTING_DOWN_DRAIN"],
            }),
        );
    };

    let Some(svc) = bootstrap_service else {
        return HttpResponse::json(
            503,
            &json!({
                "error": "BOOTSTRAP_RUNTIME_UNAVAILABLE",
                "surface": "BootstrapAdmission",
                "external_effects_enabled": false,
            }),
        );
    };

    if req.body.is_empty() {
        return HttpResponse::json(
            400,
            &json!({
                "error": "INVALID_BOOTSTRAP_PAYLOAD",
                "surface": "BootstrapAdmission",
                "external_effects_enabled": false,
            }),
        );
    }
    let Ok(parsed) = serde_json::from_slice::<BootstrapAdmitRequest>(&req.body) else {
        return HttpResponse::json(
            400,
            &json!({
                "error": "INVALID_BOOTSTRAP_PAYLOAD",
                "surface": "BootstrapAdmission",
                "external_effects_enabled": false,
            }),
        );
    };

    match rt_handle.block_on(svc.admit_bootstrap(&parsed)) {
        Ok(outcome) => HttpResponse::json(
            200,
            &json!({
                "status": outcome.status,
                "surface": outcome.surface,
                "receipt_id": outcome.receipt_id,
                "session_id": outcome.session_id,
                "identity_id": outcome.identity_id,
                "version": outcome.version,
                "scope_kind": outcome.scope_kind,
                "purpose": outcome.purpose,
                "authority_class": outcome.authority_class,
                "tenant_authority_created": outcome.tenant_authority_created,
                "op_authority_created": outcome.op_authority_created,
                "post_cold": verdict.post_cold,
                "external_effects_enabled": false,
            }),
        ),
        Err(err) => HttpResponse::json(
            err.http_status(),
            &json!({
                "error": err.code(),
                "surface": "BootstrapAdmission",
                "external_effects_enabled": false,
            }),
        ),
    }
}

fn handle_worker_admit(
    req: &ParsedHttpRequest,
    live_state: &LiveReadinessState,
    worker_service: Option<&DurableWorkerService>,
    rt_handle: &tokio::runtime::Handle,
) -> HttpResponse {
    if !live_state.mode.allows_worker() {
        return HttpResponse::json(404, &json!({"error": "WORKER_DISABLED_IN_INGRESS_MODE"}));
    }
    if req.method != "POST" {
        return HttpResponse::json(405, &json!({"error": "METHOD_NOT_ALLOWED"}));
    }

    let verdict = live_state.evaluate(AdmissionSurface::WorkerAdmission);
    if !verdict.ready {
        return HttpResponse::json(
            503,
            &json!({
                "error": "NOT_READY",
                "surface": "WorkerAdmission",
                "codes": verdict.codes,
                "external_effects_enabled": false,
            }),
        );
    }

    let Some(_lease) = live_state.shutdown.try_acquire_lease_guard() else {
        return HttpResponse::json(
            503,
            &json!({
                "error": "NOT_READY",
                "surface": "WorkerAdmission",
                "codes": ["SHUTTING_DOWN_DRAIN"],
                "external_effects_enabled": false,
            }),
        );
    };

    // DEV-23/24 invariant: external effects remain strictly disabled.
    let _ = live_state.shutdown.try_start_external_call();

    let Some(svc) = worker_service else {
        return HttpResponse::json(
            503,
            &json!({
                "error": "WORKER_RUNTIME_UNAVAILABLE",
                "surface": "WorkerAdmission",
                "external_effects_enabled": false,
            }),
        );
    };

    let Some(session_cookie) = req
        .headers
        .get("x-worker-session-cookie")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    else {
        return HttpResponse::json(
            401,
            &json!({
                "error": "WORKER_SESSION_COOKIE_REQUIRED",
                "surface": "WorkerAdmission",
                "external_effects_enabled": false,
            }),
        );
    };

    let parsed: DurableWorkerRequest = if req.body.is_empty() {
        match serde_json::from_str("{}") {
            Ok(v) => v,
            Err(_) => {
                return HttpResponse::json(
                    400,
                    &json!({
                        "error": "INVALID_WORKER_PAYLOAD",
                        "surface": "WorkerAdmission",
                        "external_effects_enabled": false,
                    }),
                );
            }
        }
    } else {
        match serde_json::from_slice(&req.body) {
            Ok(v) => v,
            Err(_) => {
                return HttpResponse::json(
                    400,
                    &json!({
                        "error": "INVALID_WORKER_PAYLOAD",
                        "surface": "WorkerAdmission",
                        "external_effects_enabled": false,
                    }),
                );
            }
        }
    };

    match rt_handle.block_on(svc.execute(session_cookie, &parsed)) {
        Ok(outcome) => {
            if let Some(ref eff_id) = outcome.unknown_effect_id {
                live_state.shutdown.record_unknown_effect(eff_id.clone());
            }
            let body_val = serde_json::to_value(&outcome).unwrap_or_else(|_| {
                json!({
                    "status": "WORKER_EXECUTED",
                    "surface": "WorkerAdmission",
                    "external_effects_enabled": false,
                })
            });
            HttpResponse::json(200, &body_val)
        }
        Err(err) => HttpResponse::json(
            err.http_status(),
            &json!({
                "error": err.code(),
                "surface": "WorkerAdmission",
                "external_effects_enabled": false,
            }),
        ),
    }
}

fn browser_boundary_allowed(
    req: &ParsedHttpRequest,
    config: &BrowserHttpConfig,
    require_origin: bool,
) -> bool {
    let Ok(expected) = url::Url::parse(&config.public_origin) else {
        return false;
    };
    let Some(host) = req.headers.get("host") else {
        return false;
    };
    let Ok(host_url) = url::Url::parse(&format!("{}://{host}/", expected.scheme())) else {
        return false;
    };
    if host_url.origin() != expected.origin()
        || host_url.path() != "/"
        || !host_url.username().is_empty()
        || host_url.password().is_some()
        || host_url.query().is_some()
        || host_url.fragment().is_some()
    {
        return false;
    }
    match req.headers.get("origin") {
        Some(origin) => {
            let Ok(parsed) = url::Url::parse(origin) else {
                return false;
            };
            if parsed.path() != "/"
                || parsed.query().is_some()
                || parsed.fragment().is_some()
                || !parsed.username().is_empty()
                || parsed.password().is_some()
            {
                return false;
            }
            parsed.origin() == expected.origin()
                && config.allowed_browser_origins.iter().any(|allowed| {
                    url::Url::parse(allowed).is_ok_and(|u| u.origin() == parsed.origin())
                })
        }
        None => !require_origin,
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_native_first_owner_endpoint(
    req: &ParsedHttpRequest,
    bound_addr: SocketAddr,
    live_state: &LiveReadinessState,
    browser_service: Option<&BrowserSessionService>,
    rt_handle: &tokio::runtime::Handle,
) -> HttpResponse {
    if req.method != "POST" {
        return HttpResponse::json(405, &json!({"error":"METHOD_NOT_ALLOWED"}));
    }
    let Some(config) = live_state.browser_config.as_ref() else {
        return HttpResponse::json(503, &json!({"error":"BOOTSTRAP_RUNTIME_UNAVAILABLE"}));
    };
    if !live_state.mode.allows_ingress() || !browser_boundary_allowed(req, config, true) {
        return HttpResponse::json(403, &json!({"error":"ORIGIN_OR_HOST_MISMATCH"}));
    }
    let verdict = live_state.evaluate(AdmissionSurface::BootstrapAdmission);
    if !verdict.ready {
        return HttpResponse::json(503, &json!({"error":"NOT_READY","codes":verdict.codes}));
    }
    let Some(_guard) = live_state.shutdown.try_admit_request_guard() else {
        return HttpResponse::json(503, &json!({"error":"DRAINING"}));
    };
    let Some(service) = browser_service else {
        return HttpResponse::json(503, &json!({"error":"BROWSER_RUNTIME_UNAVAILABLE"}));
    };
    let meta = build_browser_request_meta(req, bound_addr, live_state);
    match rt_handle.block_on(service.handle_native_first_owner_http(&req.body, &meta)) {
        Ok(outcome) => HttpResponse::from_browser_outcome(outcome),
        Err(error) => HttpResponse::json(error.http_status(), &json!({"error":error.code()})),
    }
}

fn handle_bootstrap_begin_endpoint(
    req: &ParsedHttpRequest,
    live_state: &LiveReadinessState,
    browser_service: Option<&BrowserSessionService>,
    rt_handle: &tokio::runtime::Handle,
) -> HttpResponse {
    if !live_state.mode.allows_ingress() {
        return HttpResponse::json(404, &json!({"error":"ROUTE_NOT_FOUND"}));
    }
    if req.method != "POST" {
        return HttpResponse::json(405, &json!({"error":"METHOD_NOT_ALLOWED"}));
    }
    let Some(config) = live_state.browser_config.as_ref() else {
        return HttpResponse::json(503, &json!({"error":"BOOTSTRAP_RUNTIME_UNAVAILABLE"}));
    };
    if !browser_boundary_allowed(req, config, true) {
        return HttpResponse::json(403, &json!({"error":"ORIGIN_OR_HOST_MISMATCH"}));
    }
    let verdict = live_state.evaluate(AdmissionSurface::BootstrapAdmission);
    if !verdict.ready {
        return HttpResponse::json(503, &json!({"error":"NOT_READY", "codes":verdict.codes}));
    }
    let Some(_guard) = live_state.shutdown.try_admit_request_guard() else {
        return HttpResponse::json(503, &json!({"error":"DRAINING"}));
    };
    let Some(service) = browser_service else {
        return HttpResponse::json(503, &json!({"error":"BOOTSTRAP_RUNTIME_UNAVAILABLE"}));
    };
    let cookies = parse_cookie_header(req.headers.get("cookie").map(String::as_str));
    let origin = req.headers.get("origin").map(String::as_str).unwrap_or("");
    let cookie = cookies
        .get("__Host-genezis_bootstrap_context")
        .map(String::as_str);
    let action = req.path.rsplit('/').next().unwrap_or("");
    let result = if action == "begin" {
        rt_handle.block_on(service.handle_bootstrap_begin(&req.body, origin, cookie))
    } else {
        rt_handle.block_on(service.handle_bootstrap_protocol(
            action,
            &req.body,
            origin,
            cookie,
            req.headers.get("x-csrf-token").map(String::as_str),
        ))
    };
    match result {
        Ok(outcome) => HttpResponse::from_browser_outcome(outcome),
        Err(error) => HttpResponse::json(error.http_status(), &json!({"error":error.code()})),
    }
}

fn handle_telegram_endpoint(
    req: &ParsedHttpRequest,
    bound_addr: SocketAddr,
    live_state: &LiveReadinessState,
    browser_service: Option<&BrowserSessionService>,
    rt_handle: &tokio::runtime::Handle,
) -> HttpResponse {
    if !live_state.mode.allows_ingress() {
        return HttpResponse::json(404, &json!({"error":"ROUTE_NOT_FOUND"}));
    }
    let Some(config) = live_state.browser_config.as_ref() else {
        return HttpResponse::json(503, &json!({"error":"TELEGRAM_TRANSPORT_NOT_CONFIGURED"}));
    };
    if req.method != "POST" {
        return HttpResponse::json(405, &json!({"error":"METHOD_NOT_ALLOWED"}));
    }
    let webhook = req.path.starts_with("/v2/telegram/webhook/");
    if webhook {
        if req.path.strip_prefix("/v2/telegram/webhook/") != Some(config.webhook_route_id.as_str())
            || config.webhook_route_id.is_empty()
            || config.webhook_route_id.contains('/')
        {
            return HttpResponse::json(404, &json!({"error":"ROUTE_NOT_FOUND"}));
        }
    }
    if !browser_boundary_allowed(req, config, !webhook) {
        return HttpResponse::json(403, &json!({"error":"ORIGIN_OR_HOST_MISMATCH"}));
    }
    let verdict = live_state.evaluate(AdmissionSurface::ProductIngress);
    if !verdict.ready {
        return HttpResponse::json(503, &json!({"error":"NOT_READY","codes":verdict.codes}));
    }
    let Some(_guard) = live_state.shutdown.try_admit_request_guard() else {
        return HttpResponse::json(503, &json!({"error":"DRAINING"}));
    };
    let Some(svc) = browser_service else {
        return HttpResponse::json(503, &json!({"error":"BROWSER_RUNTIME_UNAVAILABLE"}));
    };
    if webhook {
        let bot = super::telegram_platform_bot::PlatformBotConfig {
            public_origin: config.public_origin.clone(),
            bot_username: "GenezisPlatformBot".into(),
            mini_app_path: "/app/".into(),
            api_config: config.telegram_api.clone(),
            allow_non_owner_uid_fallback: config.environment == "synthetic"
                && live_state.session_adapter.is_some()
                && svc.allow_host_secret_fallback(),
        };
        return match super::telegram_platform_bot::handle_webhook_with_copy(
            svc.secrets_dir(),
            &bot,
            req.headers
                .get("x-telegram-bot-api-secret-token")
                .map(String::as_str),
            &req.body,
            || {
                #[cfg(feature = "ft-provisioning")]
                if config.environment == "pilot" {
                    return rt_handle.block_on(svc.start_copy());
                }
                None
            },
        ) {
            Ok((status, body)) => HttpResponse::json(status, &body),
            Err(error) => HttpResponse::json(error.status_code, &json!({"error":error.code})),
        };
    }
    let meta = build_browser_request_meta(req, bound_addr, live_state);
    let outcome = match req.path.as_str() {
        "/v2/auth/telegram/webapp" => {
            rt_handle.block_on(svc.handle_telegram_webapp(&req.body, &meta))
        }
        "/v2/auth/telegram/owner-bootstrap" => {
            rt_handle.block_on(svc.handle_telegram_owner_bootstrap(&req.body, &meta))
        }
        _ => return HttpResponse::json(404, &json!({"error":"ROUTE_NOT_FOUND"})),
    };
    HttpResponse::from_browser_outcome(outcome)
}

#[allow(clippy::too_many_arguments)]
fn route_http_request(
    req: &ParsedHttpRequest,
    bound_addr: SocketAddr,
    release_dir: &Path,
    live_state: &LiveReadinessState,
    dispatcher: &Dispatcher,
    bootstrap_service: Option<&CoreBootstrapService>,
    worker_service: Option<&DurableWorkerService>,
    browser_service: Option<&BrowserSessionService>,
    rt_handle: &tokio::runtime::Handle,
) -> HttpResponse {
    let head_only = req.method == "HEAD";

    // This older endpoint is a FixtureAuthority bootstrap adapter, not live
    // Telegram owner admission; keep it absent outside the isolated profile.
    if req.path == "/v2/bootstrap/admit"
        && live_state
            .browser_config
            .as_ref()
            .is_some_and(|c| c.environment != "synthetic")
    {
        return HttpResponse::json(404, &json!({"error":"ROUTE_NOT_FOUND"}));
    }
    // Testing routes are absent in pilot, including unrecognized testing paths.
    if req.path.starts_with("/v2/testing/")
        && (live_state.session_adapter.is_none()
            || live_state
                .browser_config
                .as_ref()
                .is_some_and(|c| c.environment != "synthetic"))
    {
        return HttpResponse::json(404, &json!({"error":"ROUTE_NOT_FOUND"}));
    }
    // The non-default operator profile has its own one-time server assignment.
    // Public provisioning stays closed even if its protected access file is lost;
    // this DENIAL gate does not mint authority or replace admission checks.
    if cfg!(feature = "ft-provisioning")
        && live_state.browser_config.as_ref().is_some_and(|c| c.environment == "pilot")
        && std::env::var("GENEZIS_FT_PROFILE").as_deref() == Ok("operator-v1")
        && (matches!(req.path.as_str(),
                "/v2/auth/telegram/owner-bootstrap"
                | "/v2/identity/bootstrap/first-owner"
                | "/v2/contracts/CR-02.bootstrap.session.establish.v1")
            || req.path.starts_with("/v2/identity/bootstrap/telegram/"))
    {
        return HttpResponse::json(403, &json!({"error":"FT_PUBLIC_PROVISIONING_CLOSED"}));
    }
    if req.path == "/v2/identity/bootstrap/first-owner" {
        return handle_native_first_owner_endpoint(
            req,
            bound_addr,
            live_state,
            browser_service,
            rt_handle,
        );
    }
    if matches!(
        req.path.as_str(),
        "/v2/identity/bootstrap/telegram/begin"
            | "/v2/identity/bootstrap/telegram/verify"
            | "/v2/identity/bootstrap/telegram/nomination"
            | "/v2/identity/bootstrap/telegram/bind"
            | "/v2/identity/bootstrap/telegram/status"
    ) {
        return handle_bootstrap_begin_endpoint(req, live_state, browser_service, rt_handle);
    }
    if matches!(
        req.path.as_str(),
        "/v2/auth/telegram/webapp" | "/v2/auth/telegram/owner-bootstrap"
    ) || req.path.starts_with("/v2/telegram/webhook/")
    {
        return handle_telegram_endpoint(req, bound_addr, live_state, browser_service, rt_handle);
    }
    if req.path == "/v2/runtime" || req.path == "/v2/runtime/capabilities" {
        if req.method != "GET" || !live_state.mode.allows_ingress() {
            return HttpResponse::json(404, &json!({"error":"ROUTE_NOT_FOUND"}));
        }
        if let Some(config) = live_state.browser_config.as_ref() {
            if config.environment == "pilot" && !browser_boundary_allowed(req, config, false) {
                return HttpResponse::json(403, &json!({"error":"ORIGIN_OR_HOST_MISMATCH"}));
            }
        }
        let ft_operator_profile = match browser_service.map(|svc| svc.ft_operator_profile()).transpose() {
            Ok(value) => value.unwrap_or(false),
            Err(error) => return HttpResponse::json(503, &json!({"error":error.code()})),
        };
        let bootstrap_audience = match browser_service
            .map(|svc| svc.bootstrap_audience_metadata())
            .transpose()
        {
            Ok(value) => value.flatten(),
            Err(_) => {
                return HttpResponse::json(503, &json!({"error":"BOOTSTRAP_POLICY_UNAVAILABLE"}));
            }
        };
        let environment = live_state
            .browser_config
            .as_ref()
            .map(|c| c.environment.as_str())
            .unwrap_or("synthetic");
        return HttpResponse::json(
            200,
            &json!({"environment":environment,"ft_operator_profile":ft_operator_profile,"bootstrap_audience":bootstrap_audience,"capabilities":{"synthetic_personas":environment=="synthetic" && live_state.session_adapter.is_some(),"telegram_init_data_verification":true,"telegram_session_issuance":true,"telegram_webapp":true,"owner_bootstrap":true,"synthetic_entry":environment=="synthetic" && live_state.session_adapter.is_some()},"production_ready":false,"achieved_level":"NONE","TELEGRAM_LIVE_GUI_NOT_RUN":true,"billing_payments_enabled":false}),
        );
    }
    if req.path.starts_with("/v2/") {
        if let Some(config) = live_state.browser_config.as_ref() {
            if config.environment == "pilot"
                && !browser_boundary_allowed(req, config, req.method == "POST")
            {
                return HttpResponse::json(403, &json!({"error":"ORIGIN_OR_HOST_MISMATCH"}));
            }
        }
    }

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

    if req.path == "/internal/worker/admit" {
        return handle_worker_admit(req, live_state, worker_service, rt_handle);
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

    if req.path == "/v2/op/entry" {
        return handle_op_entry(req, live_state);
    }

    if req.path == "/v2/bootstrap/admit" {
        return handle_bootstrap_admit(req, live_state, bootstrap_service, rt_handle);
    }

    if matches!(
        req.path.as_str(),
        "/v2/testing/synthetic-entry"
            | "/v2/testing/seed-home"
            | "/v2/testing/mutate-capability"
            | "/v2/testing/attribution-event"
            | "/v2/testing/entry-event"
    ) {
        return handle_testing_endpoint(req, live_state, browser_service, rt_handle);
    }

    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    if req.path == super::portal::profile_handle::exports::DOWNLOAD {
        use super::portal::profile_handle::exports as ex;
        if !live_state.mode.allows_ingress() || req.method != "POST" {
            return HttpResponse::json(405, &json!({"error":"METHOD_NOT_ALLOWED"}));
        }
        if !live_state.evaluate(AdmissionSurface::ProductIngress).ready {
            return HttpResponse::json(503, &json!({"error":"NOT_READY"}));
        }
        if !live_state.browser_config.as_ref().is_some_and(|c| browser_boundary_allowed(req,c,true)) {
            return HttpResponse::json(403, &json!({"error":"ORIGIN_OR_HOST_MISMATCH"}));
        }
        let Some(svc) = browser_service else {
            return HttpResponse::json(503, &json!({"error":"FT_EXPORT_UNAVAILABLE"}));
        };
        let meta = build_browser_request_meta(req, bound_addr, live_state);
        let corr = super::browser_session::fresh_correlation_id();
        return match rt_handle.block_on(svc.ft_export(ex::Operation::Download(&req.body), &meta, &corr)) {
            Ok(ex::Reply::Zip(z)) => HttpResponse {
                status: 200, reason: "OK", content_type: z.content_type, cache_control: z.cache_control,
                csp: None, coop: None, set_cookies: vec![], body: z.zip_bytes, suppress_body: false,
            },
            Err(e) => HttpResponse::from_browser_outcome(e.to_outcome(&corr)),
            _ => HttpResponse::json(503, &json!({"error":"FT_EXPORT_UNAVAILABLE"})),
        };
    }
    if let Some(child_id) = req.path.strip_prefix("/v2/contracts/") {
        return handle_contract_dispatch(
            req,
            child_id,
            bound_addr,
            live_state,
            dispatcher,
            browser_service,
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            worker_service,
            rt_handle,
        );
    }

    if req.path == "/v2" || req.path.starts_with("/v2/") {
        if !live_state.mode.allows_ingress() {
            return HttpResponse::json(404, &json!({"error": "INGRESS_DISABLED_IN_WORKER_MODE"}));
        }
        return HttpResponse::json(404, &json!({"error": "ROUTE_NOT_FOUND"}));
    }

    HttpResponse::json(404, &json!({"error": "NOT_FOUND"}))
}

#[allow(clippy::too_many_arguments)]
fn handle_tcp_connection(
    mut stream: TcpStream,
    bound_addr: SocketAddr,
    release_dir: &Path,
    live_state: &LiveReadinessState,
    dispatcher: &Dispatcher,
    bootstrap_service: Option<&CoreBootstrapService>,
    worker_service: Option<&DurableWorkerService>,
    browser_service: Option<&BrowserSessionService>,
    rt_handle: &tokio::runtime::Handle,
) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(SOCKET_IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(SOCKET_IO_TIMEOUT));

    let response = match read_http_request(&stream) {
        Ok(req) => route_http_request(
            &req,
            bound_addr,
            release_dir,
            live_state,
            dispatcher,
            bootstrap_service,
            worker_service,
            browser_service,
            rt_handle,
        ),
        Err(err_resp) => err_resp,
    };
    response.write_to(&mut stream);
}

/// Bound loopback HTTP/1.1 + optional durable worker heartbeat runtime server.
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
            .enable_all()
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
        let bootstrap_service = config.bootstrap_service;
        let worker_service = config.worker_service;
        let browser_service = config.browser_service;
        let requests_handled = Arc::new(AtomicU64::new(0));
        let worker_heartbeats = Arc::new(AtomicU64::new(0));
        let active_connections = Arc::new(AtomicUsize::new(0));

        let worker_handle = if config.mode.allows_worker() {
            let state_clone = Arc::clone(&live_state);
            let beats_clone = Arc::clone(&worker_heartbeats);
            let worker_service_for_loop = worker_service.clone();
            let handle_clone = rt_handle.clone();
            let interval = config
                .worker_heartbeat_interval
                .max(Duration::from_millis(5));
            Some(thread::spawn(move || {
                while !state_clone.shutdown.sync_from_signal() {
                    let verdict = state_clone.evaluate(AdmissionSurface::WorkerAdmission);
                    if verdict.ready {
                        if let Some(_lease) = state_clone.shutdown.try_acquire_lease_guard() {
                            // DEV-23/24 invariant: external effects remain strictly disabled.
                            let _ = state_clone.shutdown.try_start_external_call();
                            let durable_ready = match worker_service_for_loop.as_ref() {
                                Some(svc) => handle_clone
                                    .block_on(svc.probe_durable_worker_ready())
                                    .is_ok(),
                                None => true,
                            };
                            if durable_ready {
                                beats_clone.fetch_add(1, Ordering::SeqCst);
                            }
                        }
                    }
                    if state_clone.shutdown.sync_from_signal() {
                        break;
                    }
                    // An unpark before park_timeout also leaves a wake token.
                    thread::park_timeout(interval);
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
                    let boot_svc = bootstrap_service.clone();
                    let work_svc = worker_service.clone();
                    let browser_svc = browser_service.clone();
                    let handle = rt_handle.clone();
                    let active_ctr = Arc::clone(&active_connections);

                    let jh = thread::spawn(move || {
                        handle_tcp_connection(
                            stream,
                            bound_addr,
                            &rel,
                            &state,
                            &disp,
                            boot_svc.as_deref(),
                            work_svc.as_deref(),
                            browser_svc.as_deref(),
                            &handle,
                        );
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
        if let Some(handle) = &worker_handle {
            handle.thread().unpark();
        }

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
    use super::super::{
        authority_port::{
            DEFAULT_REQUESTER_FINGERPRINT, DEFAULT_REQUESTER_ROSTER_ID, DEFAULT_REQUESTER_SUBJECT,
            establish_op_session, revoke_op_session, seed_synthetic_deployment_op_trust,
            write_cold_recovery_trust,
        },
        readiness::EXIT_OK,
        restore_budget::RecoveryControlStore,
    };
    use super::*;
    use base64::{Engine, engine::general_purpose::STANDARD};
    use ed25519_dalek::SigningKey;
    use std::net::{IpAddr, Ipv4Addr};
    use std::sync::atomic::AtomicBool;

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
        fs::write(assets.join("app.js"), b"console.log('dev23-app-ok');").expect("write app.js");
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
        let adapter =
            FunctionalSessionAdapter::load_from_file(&adapter_file).expect("load adapter");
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
        let (st, ct, body) =
            raw_http_request(addr, "GET /health/live HTTP/1.1\r\nHost: localhost\r\n\r\n");
        assert_eq!(st, 200);
        assert!(ct.starts_with("application/json"));
        let v: Value = serde_json::from_slice(&body).expect("live json");
        assert_eq!(v["status"], "LIVE");
        assert_eq!(v["mode"], "ingress");
        assert_eq!(v["external_effects_enabled"], false);

        // 2. /health/ready -> 200 READY
        let (st, _, body) = raw_http_request(
            addr,
            "GET /health/ready HTTP/1.1\r\nHost: localhost\r\n\r\n",
        );
        assert_eq!(st, 200);
        let v: Value = serde_json::from_slice(&body).expect("ready json");
        assert_eq!(v["status"], "READY");
        assert_eq!(v["surface"], "ProductIngress");
        assert_eq!(v["post_cold"], false);

        // 3. Static /app/ and /app/assets/app.js
        let (st, ct, body) =
            raw_http_request(addr, "GET /app/ HTTP/1.1\r\nHost: localhost\r\n\r\n");
        assert_eq!(st, 200);
        assert!(ct.starts_with("text/html"));
        assert!(String::from_utf8_lossy(&body).contains("GENEZIS_DEV23_APP"));

        let (st, ct, body) = raw_http_request(
            addr,
            "GET /app/assets/app.js HTTP/1.1\r\nHost: localhost\r\n\r\n",
        );
        assert_eq!(st, 200);
        assert!(ct.starts_with("application/javascript"));
        assert!(String::from_utf8_lossy(&body).contains("dev23-app-ok"));

        // 4. Missing asset -> 404 JSON (NO SPA fallback)
        let (st, ct, body) = raw_http_request(
            addr,
            "GET /app/assets/missing.js HTTP/1.1\r\nHost: localhost\r\n\r\n",
        );
        assert_eq!(st, 404);
        assert!(ct.starts_with("application/json"));
        let v: Value = serde_json::from_slice(&body).expect("missing asset json");
        assert_eq!(v["error"], "ASSET_NOT_FOUND");

        // 5. Path traversal rejected -> 400 JSON
        let (st, ct, body) = raw_http_request(
            addr,
            "GET /app/../adapter.json HTTP/1.1\r\nHost: localhost\r\n\r\n",
        );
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
        let (st, _, body) = raw_http_request(
            addr,
            "GET /health/ready HTTP/1.1\r\nHost: localhost\r\n\r\n",
        );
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
        let (st, _, body) =
            raw_http_request(addr, "GET /health/live HTTP/1.1\r\nHost: localhost\r\n\r\n");
        assert_eq!(st, 200);
        let v: Value = serde_json::from_slice(&body).expect("worker live json");
        assert_eq!(v["mode"], "worker");
        assert_eq!(v["external_effects_enabled"], false);

        // /app/, /v2/contracts/*, /v2/op/entry, /v2/bootstrap/admit MUST return 404 INGRESS_DISABLED_IN_WORKER_MODE.
        for raw_req in [
            "GET /app/ HTTP/1.1\r\nHost: localhost\r\n\r\n",
            "POST /v2/contracts/dev09.fixture.echo.v1 HTTP/1.1\r\nHost: localhost\r\nX-Contract-Manifest: 2\r\nContent-Length: 2\r\n\r\n{}",
            "POST /v2/op/entry HTTP/1.1\r\nHost: localhost\r\nContent-Length: 2\r\n\r\n{}",
            "POST /v2/bootstrap/admit HTTP/1.1\r\nHost: localhost\r\nContent-Length: 2\r\n\r\n{}",
        ] {
            let (st, ct, body) = raw_http_request(addr, raw_req);
            assert_eq!(st, 404);
            assert!(ct.starts_with("application/json"));
            let v: Value = serde_json::from_slice(&body).expect("worker disabled json");
            assert_eq!(v["error"], "INGRESS_DISABLED_IN_WORKER_MODE");
        }

        // /internal/worker/admit fails closed with 503 WORKER_RUNTIME_UNAVAILABLE when worker_service is None.
        let admit_body = r#"{"op":"receive_and_process","update_id":77,"provider_chat_id":"-100777","provider_user_id":"88801"}"#;
        let req_admit = format!(
            "POST /internal/worker/admit HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\n\r\n{}",
            admit_body.len(),
            admit_body
        );
        let (st, ct, body) = raw_http_request(addr, &req_admit);
        assert_eq!(st, 503);
        assert!(ct.starts_with("application/json"));
        let v: Value = serde_json::from_slice(&body).expect("worker unconfigured json");
        assert_eq!(v["error"], "WORKER_RUNTIME_UNAVAILABLE");
        assert_eq!(v["surface"], "WorkerAdmission");
        assert_eq!(v["external_effects_enabled"], false);

        // When barrier closes, /internal/worker/admit fails closed with 503 NOT_READY before touching runtime.
        {
            let mut guard = inputs.write().expect("lock inputs");
            guard.recovery.state = RecoveryMode::RestoreLocked;
            guard.recovery.cold_restore_ever_started = true;
        }
        let (st, _, body) = raw_http_request(addr, &req_admit);
        assert_eq!(st, 503);
        let v: Value = serde_json::from_slice(&body).expect("worker not ready json");
        assert_eq!(v["error"], "NOT_READY");
        assert_eq!(v["surface"], "WorkerAdmission");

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
    fn b23_02_raw_recovery_snapshot_and_missing_trust_fail_closed_and_db_postcold_blocks_genesis() {
        let release_dir = make_temp_release_dir("b23-02");
        let trust_path = release_dir.join("recovery-trust.json");
        let state_path = release_dir.join("recovery-state.json");

        let signing = SigningKey::from_bytes(&[7u8; 32]);
        let pub_b64 = STANDARD.encode(signing.verifying_key().to_bytes());
        write_cold_recovery_trust(&trust_path, "dep-dev23-r1", &pub_b64)
            .expect("write recovery trust");

        let inputs = Arc::new(RwLock::new(healthy_inputs()));
        let shutdown = Arc::new(ShutdownCoordinator::with_drain_budget(5));
        let db_cold_flag = Arc::new(AtomicBool::new(false));
        let db_cold_clone = Arc::clone(&db_cold_flag);

        // 1. Raw RecoverySnapshot JSON and raw RecoveryProjection JSON MUST stay NOT_READY!
        fs::write(
            &state_path,
            serde_json::to_vec(&RecoverySnapshot::genesis()).expect("serialize raw snapshot"),
        )
        .expect("write raw snapshot");

        let live_raw = LiveReadinessState::new(
            ProcessMode::Ingress,
            Arc::clone(&inputs),
            Arc::clone(&shutdown),
            None,
            Some(state_path.clone()),
        )
        .with_authoritative_sources(Some(trust_path.clone()), None, None, None);

        assert!(
            !live_raw.evaluate(AdmissionSurface::ProductIngress).ready,
            "raw RecoverySnapshot JSON must fail closed"
        );

        let raw_projection = RecoveryProjection {
            state: RecoveryStateKind::Normal,
            generation: 0,
            fence: 0,
            case_id: None,
            lease_id: None,
            cold_restore_ever_started: false,
            all_mandatory_targets_verified: false,
            completed_case_stored: false,
            final_receipt_fence_matches: false,
            valid_recovery_ready_ack_generation: None,
            privacy_and_unknown_barriers_clear: true,
        };
        fs::write(
            &state_path,
            serde_json::to_vec(&raw_projection).expect("serialize raw projection"),
        )
        .expect("write raw projection");
        assert!(
            !live_raw.evaluate(AdmissionSurface::ProductIngress).ready,
            "raw RecoveryProjection JSON must fail closed"
        );

        // 2. Real RecoveryControlStore::genesis() WITHOUT recovery_trust_path MUST fail closed!
        let _ = fs::remove_file(&state_path);
        RecoveryControlStore::genesis()
            .save(&state_path)
            .expect("save genesis RecoveryControlStore");

        let live_no_trust = LiveReadinessState::new(
            ProcessMode::Ingress,
            Arc::clone(&inputs),
            Arc::clone(&shutdown),
            None,
            Some(state_path.clone()),
        );
        assert!(
            !live_no_trust
                .evaluate(AdmissionSurface::ProductIngress)
                .ready,
            "missing recovery_trust_path must fail closed"
        );

        // 3. Real RecoveryControlStore::genesis() WITH valid trust + healthy live DB probe -> READY!
        let probe: LiveDbProbe = Arc::new(move || {
            Ok(LiveDbReadinessObservation {
                connected: true,
                schema_compatible: true,
                clock_skew_secs: 0,
                db_cold_restore_ever_started: db_cold_clone.load(Ordering::SeqCst),
            })
        });
        let live_auth = Arc::new(
            LiveReadinessState::new(
                ProcessMode::Ingress,
                Arc::clone(&inputs),
                Arc::clone(&shutdown),
                None,
                Some(state_path.clone()),
            )
            .with_authoritative_sources(
                Some(trust_path.clone()),
                None,
                None,
                Some(probe),
            ),
        );

        let mut cfg = ServeRuntimeConfig::new(
            SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0),
            ProcessMode::Ingress,
            release_dir.clone(),
            Arc::clone(&live_auth),
        );
        cfg.install_signals = false;

        let server = BoundHttpServer::bind(cfg).expect("bind b23-02 server");
        let addr = server.local_addr();
        let handle = thread::spawn(move || server.run());

        let (st, _, body) = raw_http_request(
            addr,
            "GET /health/ready HTTP/1.1\r\nHost: localhost\r\n\r\n",
        );
        assert_eq!(st, 200);
        let v: Value = serde_json::from_slice(&body).expect("genesis ready json");
        assert_eq!(v["status"], "READY");

        // 4. DB reports cold_restore_ever_started == true over Genesis file -> MUST fail closed 503!
        db_cold_flag.store(true, Ordering::SeqCst);
        let (st, _, body) = raw_http_request(
            addr,
            "GET /health/ready HTTP/1.1\r\nHost: localhost\r\n\r\n",
        );
        assert_eq!(st, 503);
        let v: Value = serde_json::from_slice(&body).expect("postcold mismatch json");
        assert_eq!(v["status"], "NOT_READY");

        shutdown.begin_drain();
        let outcome = handle.join().expect("join b23-02 server");
        assert_eq!(outcome.exit_code, EXIT_OK);
        let _ = fs::remove_dir_all(&release_dir);
    }

    #[test]
    fn b23_04_all_five_surfaces_open_and_close_consistently_with_real_op_session_and_worker_intake()
    {
        let release_dir = make_temp_release_dir("b23-04");
        let adapter_file = release_dir.join("adapter.json");
        fs::write(&adapter_file, r#"{"token":"synthetic-b23-04-tok"}"#).expect("write adapter");
        let adapter =
            FunctionalSessionAdapter::load_from_file(&adapter_file).expect("load adapter");

        let op_store_path = release_dir.join("op-authority.json");
        let now = current_os_unix_secs();
        seed_synthetic_deployment_op_trust(&op_store_path, "dep-b23-04", now)
            .expect("seed op trust");
        let op_sess = establish_op_session(
            &op_store_path,
            DEFAULT_REQUESTER_ROSTER_ID,
            DEFAULT_REQUESTER_SUBJECT,
            DEFAULT_REQUESTER_FINGERPRINT,
            "assert-op-entry-1",
            now,
        )
        .expect("establish op session");

        let inputs = Arc::new(RwLock::new(healthy_inputs()));
        let shutdown = Arc::new(ShutdownCoordinator::with_drain_budget(5));
        let live_state = Arc::new(
            LiveReadinessState::new(
                ProcessMode::All,
                Arc::clone(&inputs),
                Arc::clone(&shutdown),
                Some(adapter),
                None,
            )
            .with_authoritative_sources(
                None,
                Some(op_store_path.clone()),
                Some("dep-b23-04".to_owned()),
                None,
            ),
        );

        let mut cfg = ServeRuntimeConfig::new(
            SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0),
            ProcessMode::All,
            release_dir.clone(),
            Arc::clone(&live_state),
        );
        cfg.install_signals = false;
        cfg.worker_heartbeat_interval = Duration::from_millis(20);

        let server = BoundHttpServer::bind(cfg).expect("bind all-mode server");
        let addr = server.local_addr();
        let handle = thread::spawn(move || server.run());

        // Prepare valid requests for every surface.
        let echo_body =
            r#"{"request_id":"req-b23","scope_id":"fixture-tenant-a","input":{"text":"all5"}}"#;
        let req_contract = format!(
            "POST /v2/contracts/dev09.fixture.echo.v1 HTTP/1.1\r\nHost: localhost\r\nX-Contract-Manifest: 2\r\nX-Functional-Session-Token: synthetic-b23-04-tok\r\nContent-Length: {}\r\n\r\n{}",
            echo_body.len(),
            echo_body
        );
        let req_worker = "POST /internal/worker/admit HTTP/1.1\r\nHost: localhost\r\nContent-Length: 2\r\n\r\n{}";
        let op_body = json!({
            "op_session_id": op_sess.session_id,
            "op_session_secret": op_sess.session_secret,
            "action": "CONFIG_READ"
        })
        .to_string();
        let req_op_valid = format!(
            "POST /v2/op/entry HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\n\r\n{}",
            op_body.len(),
            op_body
        );
        let op_bad_body = json!({
            "op_session_id": op_sess.session_id,
            "op_session_secret": "forged-wrong-secret",
            "action": "CONFIG_READ"
        })
        .to_string();
        let req_op_forged = format!(
            "POST /v2/op/entry HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\n\r\n{}",
            op_bad_body.len(),
            op_bad_body
        );
        let boot_body = r#"{"request_id":"req-boot-1","idempotency_key":"idem-boot-1"}"#;
        let req_bootstrap = format!(
            "POST /v2/bootstrap/admit HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\n\r\n{}",
            boot_body.len(),
            boot_body
        );

        // OPEN state: /health/ready, /v2/contracts/*, and /v2/op/entry succeed;
        // forged OP session denied 401; unconfigured bootstrap & worker runtimes fail closed 503
        // (zero fake in-memory stubs).
        let (st, _, _) = raw_http_request(
            addr,
            "GET /health/ready HTTP/1.1\r\nHost: localhost\r\n\r\n",
        );
        assert_eq!(st, 200);
        let (st, _, _) = raw_http_request(addr, &req_contract);
        assert_eq!(st, 200);
        let (st, _, body) = raw_http_request(addr, req_worker);
        assert_eq!(st, 503);
        let v: Value = serde_json::from_slice(&body).expect("worker runtime unavailable json");
        assert_eq!(v["error"], "WORKER_RUNTIME_UNAVAILABLE");
        let (st, _, body) = raw_http_request(addr, &req_op_valid);
        assert_eq!(st, 200);
        let v: Value = serde_json::from_slice(&body).expect("op entry ok json");
        assert_eq!(v["status"], "OP_ENTRY_ALLOWED");
        assert_eq!(v["deployment_id"], "dep-b23-04");
        let (st, _, _) = raw_http_request(addr, &req_op_forged);
        assert_eq!(st, 401);
        let (st, _, body) = raw_http_request(addr, &req_bootstrap);
        assert_eq!(st, 503);
        let v: Value = serde_json::from_slice(&body).expect("bootstrap runtime unavailable json");
        assert_eq!(v["error"], "BOOTSTRAP_RUNTIME_UNAVAILABLE");

        // Revoking OP session immediately blocks /v2/op/entry with 401 even while READY!
        revoke_op_session(&op_store_path, &op_sess.session_id, now + 1).expect("revoke op session");
        let (st, _, _) = raw_http_request(addr, &req_op_valid);
        assert_eq!(st, 401);

        // CLOSED barrier: ALL surfaces fail closed with 503 NOT_READY!
        {
            let mut guard = inputs.write().expect("lock inputs");
            guard.recovery.state = RecoveryMode::RestoreLocked;
            guard.recovery.cold_restore_ever_started = true;
        }
        for raw_req in [
            "GET /health/ready HTTP/1.1\r\nHost: localhost\r\n\r\n",
            req_contract.as_str(),
            req_worker,
            req_op_valid.as_str(),
            req_bootstrap.as_str(),
        ] {
            let (st, ct, body) = raw_http_request(addr, raw_req);
            assert_eq!(st, 503, "expected 503 when barrier closed");
            assert!(ct.starts_with("application/json"));
            let v: Value = serde_json::from_slice(&body).expect("closed barrier json");
            assert!(
                v["status"] == "NOT_READY" || v["error"] == "NOT_READY",
                "expected NOT_READY payload, got {v}"
            );
        }

        shutdown.begin_drain();
        let outcome = handle.join().expect("join all-mode server");
        assert_eq!(outcome.exit_code, EXIT_OK);
        assert!(!outcome.external_effects_enabled);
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

    #[test]
    fn spa_routes_csp_immutable_assets_and_testing_gates() {
        let release_dir = make_temp_release_dir("dev25-spa");
        let web_root = release_dir.join("web");
        fs::create_dir_all(web_root.join("assets")).expect("create web/assets");
        fs::create_dir_all(web_root.join("vendor")).expect("create web/vendor");
        fs::write(
            web_root.join("index.html"),
            b"<!doctype html><div id='root'></div>",
        )
        .expect("write index");
        fs::write(web_root.join("assets/app.js"), b"console.log('ok');").expect("write js");
        fs::write(
            web_root.join("vendor/telegram-web-app.js"),
            b"window.Telegram={};",
        )
        .expect("write vendor");

        let inputs = Arc::new(RwLock::new(healthy_inputs()));
        let shutdown = Arc::new(ShutdownCoordinator::new());
        let adapter =
            FunctionalSessionAdapter::from_token("dev25-adapter-secret").expect("adapter");
        let live_state = Arc::new(LiveReadinessState::new(
            ProcessMode::Ingress,
            inputs,
            Arc::clone(&shutdown),
            Some(adapter),
            None,
        ));
        let mut cfg = ServeRuntimeConfig::new(
            SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0),
            ProcessMode::Ingress,
            release_dir.clone(),
            live_state,
        );
        cfg.install_signals = false;
        let server = BoundHttpServer::bind(cfg).expect("bind spa server");
        let addr = server.local_addr();
        let handle = thread::spawn(move || server.run());

        // Extensionless SPA route returns index.html with CSP & no-store.
        let mut stream = TcpStream::connect(addr).expect("connect");
        stream
            .write_all(b"GET /app/owner HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .expect("write");
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).expect("read");
        let text = String::from_utf8_lossy(&raw);
        assert!(text.starts_with("HTTP/1.1 200 OK"));
        assert!(text.contains("Content-Security-Policy: default-src 'self'"));
        assert!(text.contains("script-src 'self'; style-src 'self' 'unsafe-inline'"));
        assert!(text.contains("object-src 'none'; base-uri 'none'"));
        assert!(text.contains("Cache-Control: no-store"));
        assert!(text.contains("<div id='root'></div>"));

        // Immutable assets & vendor script caching.
        let mut stream = TcpStream::connect(addr).expect("connect");
        stream
            .write_all(b"GET /app/assets/app.js HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .expect("write");
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).expect("read");
        let text = String::from_utf8_lossy(&raw);
        assert!(text.starts_with("HTTP/1.1 200 OK"));
        assert!(text.contains("Cache-Control: public, max-age=31536000, immutable"));

        // Missing extension asset returns 404 JSON, NEVER HTML fallback.
        let (st, ct, body) = raw_http_request(
            addr,
            "GET /app/assets/missing.js HTTP/1.1\r\nHost: localhost\r\n\r\n",
        );
        assert_eq!(st, 404);
        assert!(ct.starts_with("application/json"));
        let v: Value = serde_json::from_slice(&body).expect("missing asset json");
        assert_eq!(v["error"], "ASSET_NOT_FOUND");

        // Privileged test mutation endpoint rejects requests without X-Functional-Session-Token.
        let (st, ct, body) = raw_http_request(
            addr,
            "POST /v2/testing/mutate-capability HTTP/1.1\r\nHost: localhost\r\nContent-Length: 2\r\n\r\n{}",
        );
        assert_eq!(st, 401);
        assert!(ct.starts_with("application/json"));
        let v: Value = serde_json::from_slice(&body).expect("unauth mutate json");
        assert_eq!(v["error"], "FUNCTIONAL_ADAPTER_TOKEN_REQUIRED");

        shutdown.begin_drain();
        let outcome = handle.join().expect("join spa server");
        assert_eq!(outcome.exit_code, EXIT_OK);
        let _ = fs::remove_dir_all(&release_dir);
    }
}

#[cfg(test)]
mod live01_route_tests {
    use super::*;
    #[test]
    fn live01_pilot_host_origin_and_server_capabilities() {
        let config = BrowserHttpConfig {
            environment: "pilot".into(),
            public_origin: "https://genezis.jcmir.ru".into(),
            allowed_browser_origins: vec!["https://genezis.jcmir.ru".into()],
            webhook_route_id: "platform".into(),
            telegram_api: super::super::telegram_bot_api::TelegramApiConfig {
                base_url: "https://api.telegram.org".into(),
                ca_cert_path: None,
                timeout_secs: 10,
            },
        };
        let mut req = ParsedHttpRequest {
            method: "POST".into(),
            path: "/v2/auth/telegram/webapp".into(),
            headers: BTreeMap::from([
                ("host".into(), "genezis.jcmir.ru".into()),
                ("origin".into(), "https://genezis.jcmir.ru".into()),
            ]),
            body: Vec::new(),
        };
        assert!(browser_boundary_allowed(&req, &config, true));
        req.headers.remove("origin");
        assert!(!browser_boundary_allowed(&req, &config, true));
        assert!(browser_boundary_allowed(&req, &config, false));
        req.headers.insert("host".into(), "attacker.invalid".into());
        req.headers
            .insert("origin".into(), "https://attacker.invalid".into());
        assert!(!browser_boundary_allowed(&req, &config, true));
        let state = LiveReadinessState::new(
            ProcessMode::All,
            Arc::new(RwLock::new(ReadinessInputs::fail_closed())),
            Arc::new(ShutdownCoordinator::new()),
            Some(FunctionalSessionAdapter {
                token: "synthetic-adapter-token".into(),
            }),
            None,
        )
        .with_browser_config(config);
        assert!(!state.verify_functional_token(Some("synthetic-adapter-token")));
        let dispatcher = build_core_ops_dispatcher().unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        for path in [
            "/v2/testing/synthetic-entry",
            "/v2/testing/unknown",
            "/v2/bootstrap/admit",
            "/v2/telegram/webhook/wrong-route",
        ] {
            req.path = path.into();
            let response = route_http_request(
                &req,
                "127.0.0.1:8080".parse().unwrap(),
                Path::new("/tmp/unused-live01"),
                &state,
                &dispatcher,
                None,
                None,
                None,
                runtime.handle(),
            );
            assert_eq!(response.status, 404);
        }
    }
}

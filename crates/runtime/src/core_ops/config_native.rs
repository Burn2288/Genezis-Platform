//! Native configuration controller (`CONFIG-NATIVE-V1`) over a service-owned
//! `0600` Unix domain socket and private request/auth/output FD contract.
//!
//! `DEV-23-CORRECTION-R1` (`B23-01` & `B23-04`):
//! - Every `CONFIG-NATIVE-V1` operation (`Read`, `Propose`, `Apply`, `Activate`,
//!   `Status`) MUST pass BOTH strict envelope/binding validation AND real DEV-21
//!   server-side OP authority verification via `core_ops::authority_port`
//!   (`OpSession` -> `OpCase` -> `JitGrant` -> independent `OpApproval` ->
//!   `OpMutationReceipt` -> single-use `OpProof`).
//! - Missing or unavailable `OpAuthorityStore` fails closed (exit `69`/`78`).
//! - `serve_bound_config_socket_with_gates` evaluates the unified `DOC-P04`
//!   `AdmissionSurface::OpEntry` gate before dispatching incoming socket requests.
//! - Uses authoritative DB UTC or `SystemTime::now()` only (no `chrono` clock calls).
#![allow(dead_code)]

use super::{
    authority_port::{
        self, AuthorityPortError, OpOperationalAction, OpOperationalCredentials,
        VerifiedOpAuthority,
    },
    install::build_pg_connect_options,
    readiness::{
        EXIT_CONFIG, EXIT_OK, EXIT_SOFTWARE, EXIT_TEMPFAIL, EXIT_UNAVAILABLE, EXIT_USAGE,
        ReadinessVerdict,
    },
};
use genezis_contracts::PositiveInteger;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::{Connection, PgPool, postgres::PgPoolOptions};
use std::{
    collections::BTreeSet,
    fmt,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    net::Shutdown,
    os::{
        raw::c_int,
        unix::{
            fs::{FileTypeExt, OpenOptionsExt, PermissionsExt},
            io::FromRawFd,
            net::{UnixListener, UnixStream},
        },
    },
    path::{Component, Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

/// Exclusive PostgreSQL session advisory lock key for `CONFIG-NATIVE-V1` mutations.
pub const CONFIG_NATIVE_ADVISORY_LOCK_KEY: i64 = 0x4745_4E45_5A49_5303;

/// Maximum byte size of the private `--auth-fd` envelope.
pub const MAX_NATIVE_AUTH_BYTES: usize = 8_192;
/// Maximum byte size of a metadata-only native request.
pub const MAX_NATIVE_REQUEST_BYTES: usize = 8_192;
/// Maximum byte size of a full candidate deployment configuration JSON.
pub const MAX_CANDIDATE_CONFIG_BYTES: usize = crate::config::MAX_CONFIG_BYTES;
/// Maximum byte size of a request carrying an embedded candidate configuration.
pub const MAX_WIRE_REQUEST_BYTES: usize = MAX_NATIVE_REQUEST_BYTES + MAX_CANDIDATE_CONFIG_BYTES;
/// Maximum byte size of a complete socket wire frame (request + auth + framing).
pub const MAX_WIRE_FRAME_BYTES: usize = MAX_WIRE_REQUEST_BYTES + MAX_NATIVE_AUTH_BYTES + 1_024;
/// Maximum byte size of a redacted native response written to `--out-fd`.
pub const MAX_NATIVE_RESPONSE_BYTES: usize = 16_384;
/// Maximum number of changed keys reported in a single proposal/apply.
pub const MAX_CHANGED_KEYS: usize = 256;
/// Maximum age in seconds for a fresh OP intent proof (`<= 120s`).
pub const INTENT_PROOF_MAX_AGE_SECS: i64 = 120;
/// Maximum permitted forward clock skew on intent proof timestamps.
pub const INTENT_PROOF_MAX_FUTURE_SKEW_SECS: i64 = 5;
/// Maximum length for opaque identifiers.
pub const MAX_OPAQUE_ID_LEN: usize = 128;
/// Maximum audit rows returned in redacted `Status` summaries.
pub const MAX_AUDIT_SUMMARY_ROWS: usize = 32;

const SOCKET_IO_TIMEOUT: Duration = Duration::from_secs(10);
const SOCKET_ACCEPT_POLL: Duration = Duration::from_millis(10);

/// Hot keys per `docs/d2/v2/BUILD_RUN_CONFIG.md` §9.
const HOT_KEYS: &[&str] = &[
    "queue_per_tenant",
    "worker_concurrency",
    "ingress_max_bytes",
    "log_level",
];

/// Fixed keys per `docs/d2/v2/BUILD_RUN_CONFIG.md` §9 (edits always rejected).
const FIXED_KEYS: &[&str] = &["audit_required", "operations_profile"];

/// Unified `DOC-P04` `AdmissionSurface::OpEntry` gate callback evaluated on every
/// incoming `CONFIG-NATIVE-V1` socket request.
pub type OpEntryGate = Arc<dyn Fn() -> ReadinessVerdict + Send + Sync>;

unsafe extern "C" {
    fn dup(oldfd: c_int) -> c_int;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum ConfigNativeOp {
    #[serde(alias = "READ", alias = "read")]
    Read,
    #[serde(alias = "PROPOSE", alias = "propose")]
    Propose,
    #[serde(alias = "APPLY", alias = "apply")]
    Apply,
    #[serde(alias = "ACTIVATE", alias = "activate")]
    Activate,
    #[serde(alias = "STATUS", alias = "status")]
    Status,
}

impl ConfigNativeOp {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Read => "Read",
            Self::Propose => "Propose",
            Self::Apply => "Apply",
            Self::Activate => "Activate",
            Self::Status => "Status",
        }
    }

    pub fn parse_bound_action(raw: &str) -> Option<Self> {
        match raw.trim() {
            "Read" | "READ" | "ConfigRead" => Some(Self::Read),
            "Propose" | "PROPOSE" | "ConfigPropose" => Some(Self::Propose),
            "Apply" | "APPLY" | "ConfigApply" => Some(Self::Apply),
            "Activate" | "ACTIVATE" | "ConfigActivate" => Some(Self::Activate),
            "Status" | "STATUS" | "ConfigStatus" => Some(Self::Status),
            _ => None,
        }
    }

    pub fn to_authority_action(self) -> (OpOperationalAction, bool) {
        match self {
            Self::Read | Self::Status | Self::Propose => (OpOperationalAction::ConfigRead, false),
            Self::Apply => (OpOperationalAction::ConfigApply, true),
            Self::Activate => (OpOperationalAction::ConfigActivate, true),
        }
    }
}

/// Private OP authentication envelope read ONLY from `--auth-fd` or a `0600` file.
/// NEVER accepted from CLI argv and NEVER echoed to stdout, stderr, or logs.
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeOpAuthEnvelope {
    pub principal_id: String,
    pub auth_kind: String,
    pub op_session_id: String,
    #[serde(default)]
    pub op_session_secret: String,
    pub op_case_id: String,
    pub jit_grant_id: String,
    pub independent_approval_id: String,
    #[serde(default)]
    pub approver_principal_id: Option<String>,
    #[serde(default)]
    pub proof_id: String,
    pub fresh_intent_proof_ts: i64,
    pub bound_action: String,
    pub bound_parent_version: u64,
    pub bound_candidate_digest: String,
    pub bound_target: String,
    pub original_request_receipt_id: String,
}

impl fmt::Debug for NativeOpAuthEnvelope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("NativeOpAuthEnvelope([REDACTED])")
    }
}

/// Bounded request payload for `CONFIG-NATIVE-V1`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfigNativeRequest {
    pub op: ConfigNativeOp,
    pub request_id: String,
    pub target: String,
    pub parent_version: u64,
    #[serde(default)]
    pub candidate_version: Option<u64>,
    #[serde(default)]
    pub candidate_config: Option<Value>,
    #[serde(default)]
    pub candidate_digest: Option<String>,
    #[serde(default)]
    pub apply_receipt_id: Option<String>,
    #[serde(default)]
    pub force_restart: Option<bool>,
}

/// Redacted summary of a `config_audit` row (never contains raw config or secrets).
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ConfigAuditSummary {
    pub audit_id: String,
    pub action: String,
    pub principal_id: String,
    pub op_case_id: Option<String>,
    pub target_version: Option<u64>,
    pub outcome: String,
    pub receipt_id: String,
    pub created_at_epoch: i64,
}

/// Redacted summary of a `process_config_application` row.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ProcessConfigSummary {
    pub process_id: String,
    pub process_mode: String,
    pub applied_version: u64,
    pub release_id: String,
    pub updated_at_epoch: i64,
}

/// Safe redacted result returned by `CONFIG-NATIVE-V1` operations.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ConfigNativeResponse {
    pub op: ConfigNativeOp,
    pub request_id: String,
    pub target: String,
    pub active_version: u64,
    pub active_digest: String,
    pub pending_version: Option<u64>,
    pub pending_digest: Option<String>,
    pub candidate_version: Option<u64>,
    pub candidate_digest: Option<String>,
    pub candidate_state: Option<String>,
    pub restart_required: bool,
    pub mutated: bool,
    pub changed_keys: Vec<String>,
    pub previous_active_version: Option<u64>,
    pub previous_active_state: Option<String>,
    pub audit_id: Option<String>,
    pub receipt_id: Option<String>,
    pub process_applications: Vec<ProcessConfigSummary>,
    pub audit_summaries: Vec<ConfigAuditSummary>,
}

/// Startup readback snapshot proving `PENDING_RESTART` is never auto-activated.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct StartupActiveConfig {
    pub active_version: u64,
    pub active_digest: String,
    pub pending_version: Option<u64>,
    pub pending_auto_activated: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ConfigNativeError {
    InvalidInput(&'static str),
    Unauthorized(&'static str),
    Forbidden(&'static str),
    ProofExpired(&'static str),
    BindingMismatch(&'static str),
    ConfigInvalid(&'static str),
    VersionConflict(&'static str),
    InvalidState(&'static str),
    ReceiptReplay(&'static str),
    LockBusy,
    NotReady(&'static str),
    DependencyUnavailable(&'static str),
    SocketPermissionError(&'static str),
    Internal(&'static str),
}

impl ConfigNativeError {
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::InvalidInput(_) => EXIT_USAGE,
            Self::NotReady(_) | Self::DependencyUnavailable(_) => EXIT_UNAVAILABLE,
            Self::Internal(_) => EXIT_SOFTWARE,
            Self::LockBusy => EXIT_TEMPFAIL,
            Self::Unauthorized(_)
            | Self::Forbidden(_)
            | Self::ProofExpired(_)
            | Self::BindingMismatch(_)
            | Self::ConfigInvalid(_)
            | Self::VersionConflict(_)
            | Self::InvalidState(_)
            | Self::ReceiptReplay(_)
            | Self::SocketPermissionError(_) => EXIT_CONFIG,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidInput(c)
            | Self::Unauthorized(c)
            | Self::Forbidden(c)
            | Self::ProofExpired(c)
            | Self::BindingMismatch(c)
            | Self::ConfigInvalid(c)
            | Self::VersionConflict(c)
            | Self::InvalidState(c)
            | Self::ReceiptReplay(c)
            | Self::NotReady(c)
            | Self::DependencyUnavailable(c)
            | Self::SocketPermissionError(c)
            | Self::Internal(c) => c,
            Self::LockBusy => "CONFIG_LOCK_BUSY",
        }
    }
}

impl fmt::Display for ConfigNativeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CONFIG_NATIVE_ERROR:{}", self.code())
    }
}

impl std::error::Error for ConfigNativeError {}

fn map_authority_port_err(err: AuthorityPortError) -> ConfigNativeError {
    match err {
        AuthorityPortError::StoreUnavailable(c) => ConfigNativeError::DependencyUnavailable(c),
        AuthorityPortError::InvalidInput(c) | AuthorityPortError::Unauthenticated(c) => {
            ConfigNativeError::Unauthorized(c)
        }
        AuthorityPortError::Forbidden(c)
        | AuthorityPortError::TrustInvalid(c)
        | AuthorityPortError::SignatureInvalid(c) => ConfigNativeError::Forbidden(c),
        AuthorityPortError::Expired(c) => ConfigNativeError::ProofExpired(c),
        AuthorityPortError::Consumed(c) => ConfigNativeError::ReceiptReplay(c),
        AuthorityPortError::Conflict(c) => ConfigNativeError::VersionConflict(c),
        AuthorityPortError::Internal(c) => ConfigNativeError::Internal(c),
    }
}

/// Source/sink selector for `--request-fd`, `--auth-fd`, and `--out-fd`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FdOrPath {
    Fd(i32),
    Path(PathBuf),
}

impl FdOrPath {
    pub fn parse(spec: &str) -> Result<Self, ConfigNativeError> {
        let trimmed = spec.trim();
        if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
            return Err(ConfigNativeError::InvalidInput("FD_OR_PATH_INVALID"));
        }
        if trimmed.bytes().all(|b| b.is_ascii_digit()) {
            let fd = trimmed
                .parse::<i32>()
                .map_err(|_| ConfigNativeError::InvalidInput("FD_NUMBER_INVALID"))?;
            if fd < 0 {
                return Err(ConfigNativeError::InvalidInput("FD_NEGATIVE"));
            }
            return Ok(Self::Fd(fd));
        }
        let path = PathBuf::from(trimmed);
        reject_parent_components(&path)?;
        Ok(Self::Path(path))
    }
}

/// Client invocation parameters for `execute_native_config_client`.
pub struct NativeClientParams<'a> {
    pub socket_path: Option<&'a Path>,
    pub request_source: &'a FdOrPath,
    pub auth_source: &'a FdOrPath,
    pub out_target: Option<&'a FdOrPath>,
    pub postgres_dsn: Option<&'a str>,
    pub sslrootcert: Option<&'a Path>,
    pub op_authority_store_path: Option<PathBuf>,
}

impl fmt::Debug for NativeClientParams<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("NativeClientParams([REDACTED])")
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfigNativeWireRequest {
    request: ConfigNativeRequest,
    auth: NativeOpAuthEnvelope,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfigNativeWireResponse {
    ok: bool,
    exit_code: i32,
    #[serde(default)]
    result: Option<ConfigNativeResponse>,
    #[serde(default)]
    error_code: Option<String>,
    #[serde(default)]
    readiness_codes: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ConfigChangeClassification {
    changed_keys: Vec<String>,
    restart_required: bool,
}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn sha256_hex(bytes: &[u8]) -> String {
    encode_hex(&Sha256::digest(bytes))
}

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

fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn validate_opaque_id(v: &str) -> bool {
    !v.is_empty()
        && v.len() <= MAX_OPAQUE_ID_LEN
        && v != "."
        && v != ".."
        && !v.contains("..")
        && v.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b':'))
}

fn reject_parent_components(path: &Path) -> Result<(), ConfigNativeError> {
    if path.as_os_str().is_empty() {
        return Err(ConfigNativeError::InvalidInput("PATH_EMPTY"));
    }
    for comp in path.components() {
        if matches!(comp, Component::ParentDir) {
            return Err(ConfigNativeError::InvalidInput("PATH_TRAVERSAL_REJECTED"));
        }
    }
    Ok(())
}

fn fresh_native_id(prefix: &str) -> Result<String, ConfigNativeError> {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes)
        .map_err(|_| ConfigNativeError::Internal("RANDOM_SOURCE_UNAVAILABLE"))?;
    Ok(format!("cfg-{prefix}-{}", encode_hex(&bytes)))
}

/// Evaluates the optional unified `DOC-P04` `AdmissionSurface::OpEntry` gate.
pub fn check_op_entry_gate(gate: Option<&OpEntryGate>) -> Result<(), ConfigNativeError> {
    if let Some(eval) = gate {
        let verdict = eval();
        if !verdict.ready {
            return Err(ConfigNativeError::NotReady("OP_ENTRY_NOT_READY"));
        }
    }
    Ok(())
}

/// Computes canonical RFC 8785 JSON string and SHA-256 digest of a configuration value.
pub fn canonicalize_config_json(value: &Value) -> Result<(String, String), ConfigNativeError> {
    if !value.is_object() {
        return Err(ConfigNativeError::ConfigInvalid("CONFIG_NOT_JSON_OBJECT"));
    }
    let canonical_bytes = serde_json_canonicalizer::to_vec(value)
        .map_err(|_| ConfigNativeError::ConfigInvalid("CONFIG_CANONICALIZATION_FAILED"))?;
    if canonical_bytes.len() > MAX_CANDIDATE_CONFIG_BYTES {
        return Err(ConfigNativeError::ConfigInvalid("CONFIG_TOO_LARGE"));
    }
    let digest = sha256_hex(&canonical_bytes);
    let canonical_str = String::from_utf8(canonical_bytes)
        .map_err(|_| ConfigNativeError::ConfigInvalid("CONFIG_CANONICAL_UTF8_INVALID"))?;
    Ok((canonical_str, digest))
}

fn classify_config_diff(
    current: &Value,
    candidate: &Value,
    force_restart: Option<bool>,
) -> Result<ConfigChangeClassification, ConfigNativeError> {
    let cur_obj = current
        .as_object()
        .ok_or(ConfigNativeError::Internal("ACTIVE_CONFIG_NOT_OBJECT"))?;
    let cand_obj = candidate
        .as_object()
        .ok_or(ConfigNativeError::ConfigInvalid("CANDIDATE_NOT_OBJECT"))?;

    let mut all_keys: BTreeSet<&str> = BTreeSet::new();
    for k in cur_obj.keys() {
        all_keys.insert(k.as_str());
    }
    for k in cand_obj.keys() {
        all_keys.insert(k.as_str());
    }

    let mut changed_keys = Vec::new();
    let mut has_static_change = false;
    let mut has_hot_change = false;

    for key in all_keys {
        if cur_obj.get(key) != cand_obj.get(key) {
            if FIXED_KEYS.contains(&key) {
                return Err(ConfigNativeError::ConfigInvalid("FIXED_KEY_IMMUTABLE"));
            }
            changed_keys.push(key.to_owned());
            if key == "config_version" {
                continue;
            }
            if HOT_KEYS.contains(&key) {
                has_hot_change = true;
            } else {
                has_static_change = true;
            }
        }
    }

    if changed_keys.len() > MAX_CHANGED_KEYS {
        return Err(ConfigNativeError::ConfigInvalid("CHANGED_KEYS_LIMIT_EXCEEDED"));
    }

    // Fail-closed: any static key change, explicit force_restart, or version-only bump
    // requires restart (`PENDING_RESTART`) rather than silent hot activation.
    let restart_required =
        has_static_change || force_restart.unwrap_or(false) || !has_hot_change;

    Ok(ConfigChangeClassification {
        changed_keys,
        restart_required,
    })
}

fn validate_candidate_config(
    candidate: &Value,
    expected_target: &str,
    expected_version: u64,
    active_body: &Value,
    force_restart: Option<bool>,
) -> Result<(String, String, ConfigChangeClassification), ConfigNativeError> {
    let (canonical_json, canonical_sha256) = canonicalize_config_json(candidate)?;
    let parsed = crate::config::from_bytes(canonical_json.as_bytes())
        .map_err(|_| ConfigNativeError::ConfigInvalid("CANDIDATE_STATIC_CONFIG_INVALID"))?;

    if parsed.deployment_id().as_str() != expected_target {
        return Err(ConfigNativeError::BindingMismatch(
            "CANDIDATE_DEPLOYMENT_MISMATCH",
        ));
    }

    let expected_ver_pi = expected_version
        .to_string()
        .parse::<PositiveInteger>()
        .map_err(|_| ConfigNativeError::ConfigInvalid("CANDIDATE_VERSION_INVALID"))?;
    if parsed.config_version() != &expected_ver_pi {
        return Err(ConfigNativeError::VersionConflict(
            "CANDIDATE_CONFIG_VERSION_MISMATCH",
        ));
    }

    let diff = classify_config_diff(active_body, candidate, force_restart)?;
    Ok((canonical_json, canonical_sha256, diff))
}

/// Validates OP auth envelope shape, independent approval separation, intent proof
/// freshness (`<= 120s`), and exact request bindings (`action`, `parent_version`,
/// `candidate_digest`, `target`, `proof_id`, `op_session_secret`).
///
/// NOTE: Shape/binding validation alone NEVER grants authority; every live operation
/// additionally verifies and (for mutations) consumes credentials against persisted
/// DEV-21 `OpAuthorityStore` via `verify_server_op_authority`.
pub fn verify_native_op_auth(
    auth: &NativeOpAuthEnvelope,
    req: &ConfigNativeRequest,
    expected_parent_version: u64,
    expected_candidate_digest: Option<&str>,
    now_secs: i64,
) -> Result<(), ConfigNativeError> {
    if !validate_opaque_id(&req.request_id) || !validate_opaque_id(&req.target) {
        return Err(ConfigNativeError::InvalidInput("REQUEST_ID_OR_TARGET_INVALID"));
    }

    let kind = auth.auth_kind.trim();
    if kind.eq_ignore_ascii_case("TENANT_SESSION") {
        return Err(ConfigNativeError::Forbidden("TENANT_SESSION_FORBIDDEN"));
    }
    if kind != "OP_SESSION" {
        return Err(ConfigNativeError::Unauthorized("OP_SESSION_REQUIRED"));
    }

    if !validate_opaque_id(&auth.principal_id)
        || !validate_opaque_id(&auth.op_session_id)
        || !validate_opaque_id(&auth.op_case_id)
        || !validate_opaque_id(&auth.jit_grant_id)
        || !validate_opaque_id(&auth.independent_approval_id)
        || !validate_opaque_id(&auth.bound_target)
    {
        return Err(ConfigNativeError::Unauthorized("OP_AUTH_FIELDS_INVALID"));
    }

    if auth.op_session_secret.trim().is_empty()
        || auth.op_session_secret.len() > MAX_OPAQUE_ID_LEN
        || auth.op_session_secret.chars().any(char::is_control)
    {
        return Err(ConfigNativeError::Unauthorized("OP_SESSION_SECRET_REQUIRED"));
    }

    if auth.principal_id.eq_ignore_ascii_case("INSTALLER") {
        return Err(ConfigNativeError::Forbidden("INSTALLER_NOT_OP_PRINCIPAL"));
    }

    // Principal must be strictly distinct from the independent approver.
    if auth.independent_approval_id == auth.principal_id {
        return Err(ConfigNativeError::Forbidden("SELF_APPROVAL_DENIED"));
    }
    if let Some(approver) = auth.approver_principal_id.as_deref() {
        if !validate_opaque_id(approver) {
            return Err(ConfigNativeError::Unauthorized("APPROVER_ID_INVALID"));
        }
        if approver == auth.principal_id {
            return Err(ConfigNativeError::Forbidden("SELF_APPROVAL_DENIED"));
        }
    }

    // Require non-empty valid `proof_id` on mutating ops (and validate if supplied on reads).
    match req.op {
        ConfigNativeOp::Apply | ConfigNativeOp::Activate => {
            if !validate_opaque_id(&auth.proof_id) {
                return Err(ConfigNativeError::Unauthorized("OP_PROOF_ID_REQUIRED"));
            }
        }
        ConfigNativeOp::Read | ConfigNativeOp::Propose | ConfigNativeOp::Status => {
            if !auth.proof_id.is_empty() && !validate_opaque_id(&auth.proof_id) {
                return Err(ConfigNativeError::Unauthorized("OP_PROOF_ID_INVALID"));
            }
        }
    }

    // Intent proof freshness: strictly within 120s of authoritative UTC now.
    if auth.fresh_intent_proof_ts <= 0 {
        return Err(ConfigNativeError::ProofExpired("PROOF_TIMESTAMP_INVALID"));
    }
    let proof_age = now_secs
        .checked_sub(auth.fresh_intent_proof_ts)
        .ok_or(ConfigNativeError::ProofExpired("PROOF_TIMESTAMP_OVERFLOW"))?;
    if proof_age > INTENT_PROOF_MAX_AGE_SECS {
        return Err(ConfigNativeError::ProofExpired("INTENT_PROOF_EXPIRED"));
    }
    if proof_age < -INTENT_PROOF_MAX_FUTURE_SKEW_SECS {
        return Err(ConfigNativeError::ProofExpired("INTENT_PROOF_FUTURE_SKEW"));
    }

    let bound_op = ConfigNativeOp::parse_bound_action(&auth.bound_action)
        .ok_or(ConfigNativeError::BindingMismatch("BOUND_ACTION_INVALID"))?;
    if bound_op != req.op {
        return Err(ConfigNativeError::BindingMismatch("BOUND_ACTION_MISMATCH"));
    }

    if auth.bound_target != req.target {
        return Err(ConfigNativeError::BindingMismatch("BOUND_TARGET_MISMATCH"));
    }

    if auth.bound_parent_version != expected_parent_version {
        return Err(ConfigNativeError::BindingMismatch(
            "BOUND_PARENT_VERSION_MISMATCH",
        ));
    }

    match req.op {
        ConfigNativeOp::Propose | ConfigNativeOp::Apply | ConfigNativeOp::Activate => {
            let expected_digest = expected_candidate_digest
                .ok_or(ConfigNativeError::BindingMismatch("CANDIDATE_DIGEST_MISSING"))?;
            if !is_sha256_hex(&auth.bound_candidate_digest)
                || !constant_time_eq(
                    auth.bound_candidate_digest.as_bytes(),
                    expected_digest.as_bytes(),
                )
            {
                return Err(ConfigNativeError::BindingMismatch(
                    "BOUND_CANDIDATE_DIGEST_MISMATCH",
                ));
            }
        }
        ConfigNativeOp::Read | ConfigNativeOp::Status => {
            if !auth.bound_candidate_digest.is_empty() {
                if !is_sha256_hex(&auth.bound_candidate_digest) {
                    return Err(ConfigNativeError::BindingMismatch(
                        "BOUND_DIGEST_FORMAT_INVALID",
                    ));
                }
                if let Some(expected_digest) = expected_candidate_digest {
                    if !constant_time_eq(
                        auth.bound_candidate_digest.as_bytes(),
                        expected_digest.as_bytes(),
                    ) {
                        return Err(ConfigNativeError::BindingMismatch(
                            "BOUND_ACTIVE_DIGEST_MISMATCH",
                        ));
                    }
                }
            }
        }
    }

    if !validate_opaque_id(&auth.original_request_receipt_id) {
        return Err(ConfigNativeError::Unauthorized("RECEIPT_ID_REQUIRED"));
    }

    Ok(())
}

/// Validates BOTH envelope bindings AND persisted DEV-21 server authority via
/// `authority_port::verify_and_consume_op_operation`. Fails closed if
/// `op_authority_store_path` is `None` or unreadable.
pub fn verify_server_op_authority(
    op_authority_store_path: Option<&Path>,
    req: &ConfigNativeRequest,
    auth: &NativeOpAuthEnvelope,
    expected_parent_version: u64,
    expected_digest: &str,
    authoritative_now_secs: i64,
) -> Result<VerifiedOpAuthority, ConfigNativeError> {
    verify_native_op_auth(
        auth,
        req,
        expected_parent_version,
        Some(expected_digest),
        authoritative_now_secs,
    )?;

    let store_path = op_authority_store_path.ok_or(ConfigNativeError::DependencyUnavailable(
        "OP_AUTHORITY_STORE_REQUIRED",
    ))?;

    let (action, consume_proof) = req.op.to_authority_action();
    let creds = OpOperationalCredentials {
        op_session_id: auth.op_session_id.clone(),
        op_session_secret: auth.op_session_secret.clone(),
        op_case_id: auth.op_case_id.clone(),
        jit_grant_id: auth.jit_grant_id.clone(),
        approval_id: auth.independent_approval_id.clone(),
        proof_id: auth.proof_id.clone(),
        original_request_receipt_id: auth.original_request_receipt_id.clone(),
    };

    let verified = authority_port::verify_and_consume_op_operation(
        store_path,
        action,
        &creds,
        Some(&req.target),
        &req.target,
        expected_parent_version,
        expected_digest,
        authoritative_now_secs,
        consume_proof,
    )
    .map_err(map_authority_port_err)?;

    if verified.principal_id != auth.principal_id {
        return Err(ConfigNativeError::BindingMismatch(
            "VERIFIED_PRINCIPAL_MISMATCH",
        ));
    }
    if let Some(approver) = auth.approver_principal_id.as_deref() {
        if verified.approver_principal_id != approver {
            return Err(ConfigNativeError::BindingMismatch(
                "VERIFIED_APPROVER_MISMATCH",
            ));
        }
    }

    Ok(verified)
}

async fn query_db_clock_secs(
    conn: &mut sqlx::PgConnection,
) -> Result<i64, ConfigNativeError> {
    sqlx::query_scalar::<_, i64>("SELECT EXTRACT(EPOCH FROM now())::BIGINT")
        .fetch_one(&mut *conn)
        .await
        .map_err(|_| ConfigNativeError::DependencyUnavailable("DB_CLOCK_QUERY_FAILED"))
}

async fn verify_bootstrap_for_config(
    conn: &mut sqlx::PgConnection,
    target: &str,
    mutating: bool,
) -> Result<(), ConfigNativeError> {
    let row: Option<(String, String)> = sqlx::query_as::<_, (String, String)>(
        "SELECT deployment_id, state FROM bootstrap_metadata WHERE singleton = TRUE",
    )
    .fetch_optional(&mut *conn)
    .await
    .map_err(|_| ConfigNativeError::DependencyUnavailable("BOOTSTRAP_LOOKUP_FAILED"))?;

    let (deployment_id, state) =
        row.ok_or(ConfigNativeError::InvalidState("BOOTSTRAP_METADATA_MISSING"))?;
    if deployment_id != target {
        return Err(ConfigNativeError::BindingMismatch(
            "DEPLOYMENT_TARGET_MISMATCH",
        ));
    }
    if state == "RESTORE_LOCKED" || state == "PHASE0_READY" {
        return Err(ConfigNativeError::InvalidState("DEPLOYMENT_NOT_OPERATIONAL"));
    }
    if mutating && state == "MIGRATING" {
        return Err(ConfigNativeError::InvalidState(
            "CONFIG_MUTATION_BLOCKED_DURING_MIGRATION",
        ));
    }
    Ok(())
}

async fn fetch_active_revision(
    conn: &mut sqlx::PgConnection,
    for_update: bool,
) -> Result<(u64, String, Value), ConfigNativeError> {
    let active_sql = if for_update {
        "SELECT version FROM active_config WHERE singleton = TRUE FOR UPDATE"
    } else {
        "SELECT version FROM active_config WHERE singleton = TRUE"
    };
    let active_ver_i64: i64 = sqlx::query_scalar::<_, i64>(active_sql)
        .fetch_optional(&mut *conn)
        .await
        .map_err(|_| ConfigNativeError::DependencyUnavailable("ACTIVE_CONFIG_QUERY_FAILED"))?
        .ok_or(ConfigNativeError::InvalidState("ACTIVE_CONFIG_MISSING"))?;

    let active_ver = u64::try_from(active_ver_i64)
        .map_err(|_| ConfigNativeError::Internal("ACTIVE_VERSION_INVALID"))?;

    let rev_row: Option<(String, String, String)> = sqlx::query_as::<_, (String, String, String)>(
        "SELECT state, canonical_sha256, body_json::TEXT FROM config_revision WHERE version = $1",
    )
    .bind(active_ver_i64)
    .fetch_optional(&mut *conn)
    .await
    .map_err(|_| ConfigNativeError::DependencyUnavailable("ACTIVE_REVISION_QUERY_FAILED"))?;

    let (state, sha256, body_text) =
        rev_row.ok_or(ConfigNativeError::Internal("ACTIVE_REVISION_MISSING"))?;
    if state != "ACTIVE" {
        return Err(ConfigNativeError::Internal("ACTIVE_REVISION_STATE_DRIFT"));
    }
    let body_json: Value = serde_json::from_str(&body_text)
        .map_err(|_| ConfigNativeError::Internal("ACTIVE_REVISION_JSON_CORRUPT"))?;
    Ok((active_ver, sha256, body_json))
}

async fn fetch_pending_revision(
    conn: &mut sqlx::PgConnection,
) -> Result<Option<(u64, String, Option<u64>, Option<String>)>, ConfigNativeError> {
    let row: Option<(i64, String, Option<i64>, Option<String>)> =
        sqlx::query_as::<_, (i64, String, Option<i64>, Option<String>)>(
            "SELECT version, canonical_sha256, parent_version, receipt_id \
             FROM config_revision WHERE state = 'PENDING_RESTART' \
             ORDER BY version DESC LIMIT 1",
        )
        .fetch_optional(&mut *conn)
        .await
        .map_err(|_| ConfigNativeError::DependencyUnavailable("PENDING_REVISION_QUERY_FAILED"))?;

    match row {
        None => Ok(None),
        Some((ver_i64, sha, parent_opt, receipt_opt)) => {
            let ver = u64::try_from(ver_i64)
                .map_err(|_| ConfigNativeError::Internal("PENDING_VERSION_INVALID"))?;
            let parent = match parent_opt {
                Some(p) => Some(
                    u64::try_from(p)
                        .map_err(|_| ConfigNativeError::Internal("PARENT_VERSION_INVALID"))?,
                ),
                None => None,
            };
            Ok(Some((ver, sha, parent, receipt_opt)))
        }
    }
}

async fn fetch_process_applications(
    conn: &mut sqlx::PgConnection,
) -> Result<Vec<ProcessConfigSummary>, ConfigNativeError> {
    let rows: Vec<(String, String, i64, String, i64)> =
        sqlx::query_as::<_, (String, String, i64, String, i64)>(
            "SELECT process_id, process_mode, applied_version, release_id, \
                    EXTRACT(EPOCH FROM updated_at)::BIGINT \
             FROM process_config_application \
             ORDER BY process_id ASC LIMIT 64",
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(|_| ConfigNativeError::DependencyUnavailable("PROCESS_CONFIG_QUERY_FAILED"))?;

    let mut out = Vec::with_capacity(rows.len());
    for (process_id, process_mode, ver_i64, release_id, updated_at_epoch) in rows {
        let applied_version = u64::try_from(ver_i64)
            .map_err(|_| ConfigNativeError::Internal("PROCESS_APPLIED_VERSION_INVALID"))?;
        out.push(ProcessConfigSummary {
            process_id,
            process_mode,
            applied_version,
            release_id,
            updated_at_epoch,
        });
    }
    Ok(out)
}

async fn fetch_audit_summaries(
    conn: &mut sqlx::PgConnection,
) -> Result<Vec<ConfigAuditSummary>, ConfigNativeError> {
    let limit = i64::try_from(MAX_AUDIT_SUMMARY_ROWS).unwrap_or(32);
    let rows: Vec<(
        String,
        String,
        String,
        Option<String>,
        Option<i64>,
        String,
        String,
        i64,
    )> = sqlx::query_as::<_, (
        String,
        String,
        String,
        Option<String>,
        Option<i64>,
        String,
        String,
        i64,
    )>(
        "SELECT audit_id, action, principal_id, op_case_id, target_version, outcome, receipt_id, \
                EXTRACT(EPOCH FROM created_at)::BIGINT \
         FROM config_audit \
         ORDER BY created_at DESC, audit_id DESC \
         LIMIT $1",
    )
    .bind(limit)
    .fetch_all(&mut *conn)
    .await
    .map_err(|_| ConfigNativeError::DependencyUnavailable("CONFIG_AUDIT_QUERY_FAILED"))?;

    let mut out = Vec::with_capacity(rows.len());
    for (
        audit_id,
        action,
        principal_id,
        op_case_id,
        target_ver_opt,
        outcome,
        receipt_id,
        created_at_epoch,
    ) in rows
    {
        let target_version = match target_ver_opt {
            Some(v) => Some(
                u64::try_from(v)
                    .map_err(|_| ConfigNativeError::Internal("AUDIT_TARGET_VERSION_INVALID"))?,
            ),
            None => None,
        };
        out.push(ConfigAuditSummary {
            audit_id,
            action,
            principal_id,
            op_case_id,
            target_version,
            outcome,
            receipt_id,
            created_at_epoch,
        });
    }
    Ok(out)
}

async fn config_revision_allows_superseded(
    conn: &mut sqlx::PgConnection,
) -> Result<bool, ConfigNativeError> {
    let blocked_by_phase0_check: bool = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS ( \
            SELECT 1 \
            FROM pg_constraint c \
            JOIN pg_class t ON c.conrelid = t.oid \
            JOIN pg_namespace n ON t.relnamespace = n.oid \
            WHERE n.nspname = current_schema() \
              AND t.relname = 'config_revision' \
              AND c.contype = 'c' \
              AND pg_get_constraintdef(c.oid) LIKE '%PENDING_RESTART%' \
              AND pg_get_constraintdef(c.oid) NOT LIKE '%SUPERSEDED%' \
        )",
    )
    .fetch_one(&mut *conn)
    .await
    .map_err(|_| ConfigNativeError::DependencyUnavailable("CONSTRAINT_INSPECT_FAILED"))?;
    Ok(!blocked_by_phase0_check)
}

/// Known read-only Phase0 profiles; mixed/unknown column sets never trigger fallback.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum StartupProfile {
    Legacy,
    Canonical,
}
pub(crate) async fn startup_profile(
    conn: &mut sqlx::PgConnection,
) -> Result<StartupProfile, ConfigNativeError> {
    let rows: Vec<(String,String)> = sqlx::query_as("SELECT c.relname::text,a.attname::text FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace JOIN pg_catalog.pg_attribute a ON a.attrelid=c.oid WHERE n.nspname='public' AND c.relkind='r' AND c.relname IN ('bootstrap_metadata','schema_migrations','active_config','config_revision') AND a.attnum>0 AND NOT a.attisdropped")
        .fetch_all(conn).await.map_err(|_|ConfigNativeError::DependencyUnavailable("STARTUP_PROFILE_QUERY_FAILED"))?;
    let actual: BTreeSet<_> = rows.into_iter().map(|(t, c)| format!("{t}.{c}")).collect();
    let shape = |tables: &[(&str, &str)]| -> BTreeSet<String> {
        tables
            .iter()
            .flat_map(|(t, cols)| cols.split(',').map(move |c| format!("{t}.{c}")))
            .collect()
    };
    let canonical = shape(&[
        (
            "bootstrap_metadata",
            "deployment_id,phase0_checksum,state,version,created_at",
        ),
        (
            "schema_migrations",
            "version,checksum,release_id,started_at,finished_at,status",
        ),
        ("active_config", "deployment_id,version,generation"),
        (
            "config_revision",
            "deployment_id,version,expected_parent,digest,normalized_config,case_id,actor_ref,installation_receipt_id,created_at,status",
        ),
    ]);
    let legacy = shape(&[
        (
            "bootstrap_metadata",
            "singleton,state,deployment_id,release_id,schema_version,db_role,installed_at",
        ),
        (
            "schema_migrations",
            "version,name,applied_at,checksum,transactional,applied_by_release",
        ),
        ("active_config", "singleton,version,updated_at"),
        (
            "config_revision",
            "version,state,canonical_sha256,body_json,parent_version,created_by_principal,op_case_id,receipt_id,created_at,activated_at",
        ),
    ]);
    if actual == canonical {
        Ok(StartupProfile::Canonical)
    } else if actual == legacy {
        Ok(StartupProfile::Legacy)
    } else {
        Err(ConfigNativeError::InvalidState(
            "UNKNOWN_OR_MIXED_STARTUP_PROFILE",
        ))
    }
}

/// Compare mathematical versions, never PositiveInteger's compact Display form
/// against decimal SQL formatting. SQL zero is not a valid config revision.
pub(crate) fn active_config_version_matches(
    configured: &PositiveInteger,
    sql_version: u64,
) -> Result<bool, ConfigNativeError> {
    let expected: PositiveInteger = sql_version.to_string().parse()
        .map_err(|_| ConfigNativeError::InvalidState("ACTIVE_VERSION_INVALID"))?;
    Ok(configured == &expected)
}

/// Startup readback helper: loads strictly the current `ACTIVE` configuration pointer
/// and reports any `PENDING_RESTART` candidate WITHOUT ever auto-activating it.
pub async fn load_active_config_for_startup(
    pool: &PgPool,
) -> Result<StartupActiveConfig, ConfigNativeError> {
    let mut conn = pool
        .acquire()
        .await
        .map_err(|_| ConfigNativeError::DependencyUnavailable("POSTGRES_ACQUIRE_FAILED"))?;
    if startup_profile(&mut conn).await? == StartupProfile::Canonical {
        let rows: Vec<(String,i64,String,String,String,i64)> = sqlx::query_as(
            "SELECT a.deployment_id,a.version,r.digest::text,r.normalized_config::text,r.status,a.generation FROM public.active_config a JOIN public.config_revision r ON r.deployment_id=a.deployment_id AND r.version=a.version")
            .fetch_all(&mut *conn).await.map_err(|_|ConfigNativeError::DependencyUnavailable("ACTIVE_CONFIG_QUERY_FAILED"))?;
        if rows.len() != 1 {
            return Err(ConfigNativeError::InvalidState(
                "ACTIVE_CONFIG_MISSING_OR_AMBIGUOUS",
            ));
        }
        let (deployment, version, digest, body, status, generation) = &rows[0];
        if status != "ACTIVE" || *version < 1 || *generation < 1 {
            return Err(ConfigNativeError::InvalidState(
                "ACTIVE_REVISION_STATE_DRIFT",
            ));
        }
        let value: Value = serde_json::from_str(body)
            .map_err(|_| ConfigNativeError::ConfigInvalid("ACTIVE_CONFIG_INVALID"))?;
        let (canonical, actual) = canonicalize_config_json(&value)?;
        let parsed = crate::config::from_bytes(canonical.as_bytes())
            .map_err(|_| ConfigNativeError::ConfigInvalid("ACTIVE_CONFIG_INVALID"))?;
        if &actual != digest
            || parsed.deployment_id().as_str() != deployment
            || !active_config_version_matches(
                parsed.config_version(),
                u64::try_from(*version)
                    .map_err(|_| ConfigNativeError::InvalidState("ACTIVE_VERSION_INVALID"))?,
            )?
        {
            return Err(ConfigNativeError::InvalidState(
                "ACTIVE_CONFIG_BINDING_DRIFT",
            ));
        }
        let pending:Option<i64>=sqlx::query_scalar("SELECT max(version) FROM public.config_revision WHERE deployment_id=$1 AND status='PENDING_RESTART'")
            .bind(deployment).fetch_one(&mut *conn).await.map_err(|_|ConfigNativeError::DependencyUnavailable("PENDING_REVISION_QUERY_FAILED"))?;
        return Ok(StartupActiveConfig {
            active_version: *version as u64,
            active_digest: digest.clone(),
            pending_version: pending.map(|v| v as u64),
            pending_auto_activated: false,
        });
    }
    let (active_version, active_digest, _) = fetch_active_revision(&mut *conn, false).await?;
    let pending = fetch_pending_revision(&mut *conn).await?;
    Ok(StartupActiveConfig {
        active_version,
        active_digest,
        pending_version: pending.map(|(v, _, _, _)| v),
        pending_auto_activated: false,
    })
}

/// Executes a single `CONFIG-NATIVE-V1` operation against PostgreSQL with mandatory
/// persisted DEV-21 server-side OP authority verification.
pub async fn handle_config_native_request_with_authority(
    pool: &PgPool,
    req: ConfigNativeRequest,
    auth: &NativeOpAuthEnvelope,
    op_authority_store_path: Option<&Path>,
) -> Result<ConfigNativeResponse, ConfigNativeError> {
    if !validate_opaque_id(&req.request_id) || !validate_opaque_id(&req.target) {
        return Err(ConfigNativeError::InvalidInput("REQUEST_ID_OR_TARGET_INVALID"));
    }

    match req.op {
        ConfigNativeOp::Read => handle_read(pool, &req, auth, op_authority_store_path).await,
        ConfigNativeOp::Propose => handle_propose(pool, &req, auth, op_authority_store_path).await,
        ConfigNativeOp::Status => handle_status(pool, &req, auth, op_authority_store_path).await,
        ConfigNativeOp::Apply => handle_apply(pool, &req, auth, op_authority_store_path).await,
        ConfigNativeOp::Activate => {
            handle_activate(pool, &req, auth, op_authority_store_path).await
        }
    }
}

/// Fail-closed compatibility wrapper: rejects execution because no `OpAuthorityStore`
/// was provided (server authority checks can never be bypassed).
pub async fn handle_config_native_request(
    pool: &PgPool,
    req: ConfigNativeRequest,
    auth: &NativeOpAuthEnvelope,
) -> Result<ConfigNativeResponse, ConfigNativeError> {
    handle_config_native_request_with_authority(pool, req, auth, None).await
}

async fn handle_read(
    pool: &PgPool,
    req: &ConfigNativeRequest,
    auth: &NativeOpAuthEnvelope,
    op_authority_store_path: Option<&Path>,
) -> Result<ConfigNativeResponse, ConfigNativeError> {
    let mut conn = pool
        .acquire()
        .await
        .map_err(|_| ConfigNativeError::DependencyUnavailable("POSTGRES_ACQUIRE_FAILED"))?;
    let now_secs = query_db_clock_secs(&mut *conn).await?;
    verify_bootstrap_for_config(&mut *conn, &req.target, false).await?;

    let (active_version, active_digest, _) = fetch_active_revision(&mut *conn, false).await?;
    if req.parent_version != active_version {
        return Err(ConfigNativeError::VersionConflict("PARENT_VERSION_MISMATCH"));
    }
    let _verified = verify_server_op_authority(
        op_authority_store_path,
        req,
        auth,
        active_version,
        &active_digest,
        now_secs,
    )?;

    let pending = fetch_pending_revision(&mut *conn).await?;
    let process_applications = fetch_process_applications(&mut *conn).await?;

    Ok(ConfigNativeResponse {
        op: ConfigNativeOp::Read,
        request_id: req.request_id.clone(),
        target: req.target.clone(),
        active_version,
        active_digest,
        pending_version: pending.as_ref().map(|(v, _, _, _)| *v),
        pending_digest: pending.as_ref().map(|(_, d, _, _)| d.clone()),
        candidate_version: None,
        candidate_digest: None,
        candidate_state: None,
        restart_required: pending.is_some(),
        mutated: false,
        changed_keys: Vec::new(),
        previous_active_version: None,
        previous_active_state: None,
        audit_id: None,
        receipt_id: None,
        process_applications,
        audit_summaries: Vec::new(),
    })
}

async fn handle_propose(
    pool: &PgPool,
    req: &ConfigNativeRequest,
    auth: &NativeOpAuthEnvelope,
    op_authority_store_path: Option<&Path>,
) -> Result<ConfigNativeResponse, ConfigNativeError> {
    let candidate = req
        .candidate_config
        .as_ref()
        .ok_or(ConfigNativeError::InvalidInput("CANDIDATE_CONFIG_REQUIRED"))?;

    let mut conn = pool
        .acquire()
        .await
        .map_err(|_| ConfigNativeError::DependencyUnavailable("POSTGRES_ACQUIRE_FAILED"))?;
    let now_secs = query_db_clock_secs(&mut *conn).await?;
    verify_bootstrap_for_config(&mut *conn, &req.target, false).await?;

    let (active_version, active_digest, active_body) =
        fetch_active_revision(&mut *conn, false).await?;
    if req.parent_version != active_version {
        return Err(ConfigNativeError::VersionConflict("PARENT_VERSION_MISMATCH"));
    }

    let next_version = active_version
        .checked_add(1)
        .ok_or(ConfigNativeError::VersionConflict("CONFIG_VERSION_OVERFLOW"))?;
    if let Some(requested_cand_ver) = req.candidate_version {
        if requested_cand_ver != next_version {
            return Err(ConfigNativeError::VersionConflict(
                "CANDIDATE_VERSION_MUST_BE_PARENT_PLUS_ONE",
            ));
        }
    }

    let (_canonical_json, candidate_digest, diff) = validate_candidate_config(
        candidate,
        &req.target,
        next_version,
        &active_body,
        req.force_restart,
    )?;

    if let Some(req_digest) = req.candidate_digest.as_deref() {
        if !constant_time_eq(req_digest.as_bytes(), candidate_digest.as_bytes()) {
            return Err(ConfigNativeError::BindingMismatch(
                "REQUEST_CANDIDATE_DIGEST_MISMATCH",
            ));
        }
    }

    let _verified = verify_server_op_authority(
        op_authority_store_path,
        req,
        auth,
        active_version,
        &candidate_digest,
        now_secs,
    )?;

    let pending = fetch_pending_revision(&mut *conn).await?;
    Ok(ConfigNativeResponse {
        op: ConfigNativeOp::Propose,
        request_id: req.request_id.clone(),
        target: req.target.clone(),
        active_version,
        active_digest,
        pending_version: pending.as_ref().map(|(v, _, _, _)| *v),
        pending_digest: pending.as_ref().map(|(_, d, _, _)| d.clone()),
        candidate_version: Some(next_version),
        candidate_digest: Some(candidate_digest),
        candidate_state: Some("VALIDATED".to_owned()),
        restart_required: diff.restart_required,
        mutated: false,
        changed_keys: diff.changed_keys,
        previous_active_version: None,
        previous_active_state: None,
        audit_id: None,
        receipt_id: None,
        process_applications: Vec::new(),
        audit_summaries: Vec::new(),
    })
}

async fn handle_status(
    pool: &PgPool,
    req: &ConfigNativeRequest,
    auth: &NativeOpAuthEnvelope,
    op_authority_store_path: Option<&Path>,
) -> Result<ConfigNativeResponse, ConfigNativeError> {
    let mut conn = pool
        .acquire()
        .await
        .map_err(|_| ConfigNativeError::DependencyUnavailable("POSTGRES_ACQUIRE_FAILED"))?;
    let now_secs = query_db_clock_secs(&mut *conn).await?;
    verify_bootstrap_for_config(&mut *conn, &req.target, false).await?;

    let (active_version, active_digest, _) = fetch_active_revision(&mut *conn, false).await?;
    let _verified = verify_server_op_authority(
        op_authority_store_path,
        req,
        auth,
        active_version,
        &active_digest,
        now_secs,
    )?;

    let pending = fetch_pending_revision(&mut *conn).await?;
    let process_applications = fetch_process_applications(&mut *conn).await?;
    let audit_summaries = fetch_audit_summaries(&mut *conn).await?;

    Ok(ConfigNativeResponse {
        op: ConfigNativeOp::Status,
        request_id: req.request_id.clone(),
        target: req.target.clone(),
        active_version,
        active_digest,
        pending_version: pending.as_ref().map(|(v, _, _, _)| *v),
        pending_digest: pending.as_ref().map(|(_, d, _, _)| d.clone()),
        candidate_version: None,
        candidate_digest: None,
        candidate_state: pending.as_ref().map(|_| "PENDING_RESTART".to_owned()),
        restart_required: pending.is_some(),
        mutated: false,
        changed_keys: Vec::new(),
        previous_active_version: None,
        previous_active_state: None,
        audit_id: None,
        receipt_id: None,
        process_applications,
        audit_summaries,
    })
}

async fn handle_apply(
    pool: &PgPool,
    req: &ConfigNativeRequest,
    auth: &NativeOpAuthEnvelope,
    op_authority_store_path: Option<&Path>,
) -> Result<ConfigNativeResponse, ConfigNativeError> {
    let candidate = req
        .candidate_config
        .as_ref()
        .ok_or(ConfigNativeError::InvalidInput("CANDIDATE_CONFIG_REQUIRED"))?;

    let mut conn = pool
        .acquire()
        .await
        .map_err(|_| ConfigNativeError::DependencyUnavailable("POSTGRES_ACQUIRE_FAILED"))?;

    let locked: bool = sqlx::query_scalar::<_, bool>("SELECT pg_try_advisory_lock($1)")
        .bind(CONFIG_NATIVE_ADVISORY_LOCK_KEY)
        .fetch_one(&mut *conn)
        .await
        .map_err(|_| ConfigNativeError::DependencyUnavailable("ADVISORY_LOCK_QUERY_FAILED"))?;
    if !locked {
        return Err(ConfigNativeError::LockBusy);
    }

    let op_result: Result<ConfigNativeResponse, ConfigNativeError> = async {
        let now_secs = query_db_clock_secs(&mut *conn).await?;
        verify_bootstrap_for_config(&mut *conn, &req.target, true).await?;

        let mut tx = Connection::begin(&mut *conn)
            .await
            .map_err(|_| ConfigNativeError::DependencyUnavailable("APPLY_TX_BEGIN_FAILED"))?;

        let (active_version, active_digest, active_body) =
            fetch_active_revision(&mut *tx, true).await?;
        if req.parent_version != active_version {
            return Err(ConfigNativeError::VersionConflict("PARENT_VERSION_MISMATCH"));
        }

        if fetch_pending_revision(&mut *tx).await?.is_some() {
            return Err(ConfigNativeError::InvalidState(
                "PENDING_RESTART_ALREADY_EXISTS",
            ));
        }

        let next_version = active_version
            .checked_add(1)
            .ok_or(ConfigNativeError::VersionConflict("CONFIG_VERSION_OVERFLOW"))?;
        if let Some(requested_cand_ver) = req.candidate_version {
            if requested_cand_ver != next_version {
                return Err(ConfigNativeError::VersionConflict(
                    "CANDIDATE_VERSION_MUST_BE_PARENT_PLUS_ONE",
                ));
            }
        }

        let (canonical_json, candidate_digest, diff) = validate_candidate_config(
            candidate,
            &req.target,
            next_version,
            &active_body,
            req.force_restart,
        )?;

        if let Some(req_digest) = req.candidate_digest.as_deref() {
            if !constant_time_eq(req_digest.as_bytes(), candidate_digest.as_bytes()) {
                return Err(ConfigNativeError::BindingMismatch(
                    "REQUEST_CANDIDATE_DIGEST_MISMATCH",
                ));
            }
        }

        // Check receipt uniqueness BEFORE consuming the OP proof so replay never burns a fresh proof.
        let receipt_already_used: bool = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS (SELECT 1 FROM config_audit WHERE receipt_id = $1) \
                 OR EXISTS (SELECT 1 FROM config_revision WHERE receipt_id = $1)",
        )
        .bind(&auth.original_request_receipt_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| ConfigNativeError::DependencyUnavailable("RECEIPT_CHECK_FAILED"))?;
        if receipt_already_used {
            return Err(ConfigNativeError::ReceiptReplay(
                "APPLY_RECEIPT_ALREADY_CONSUMED",
            ));
        }

        let verified = verify_server_op_authority(
            op_authority_store_path,
            req,
            auth,
            active_version,
            &candidate_digest,
            now_secs,
        )?;

        let next_ver_i64 = i64::try_from(next_version)
            .map_err(|_| ConfigNativeError::VersionConflict("NEXT_VERSION_OVERFLOW"))?;
        let active_ver_i64 = i64::try_from(active_version)
            .map_err(|_| ConfigNativeError::Internal("ACTIVE_VERSION_OVERFLOW"))?;
        let audit_id = fresh_native_id("audit")?;

        if diff.restart_required {
            sqlx::query(
                "INSERT INTO config_revision \
                 (version, state, canonical_sha256, body_json, parent_version, created_by_principal, op_case_id, receipt_id, activated_at) \
                 VALUES ($1, 'PENDING_RESTART', $2, $3::jsonb, $4, $5, $6, $7, NULL)",
            )
            .bind(next_ver_i64)
            .bind(&candidate_digest)
            .bind(&canonical_json)
            .bind(active_ver_i64)
            .bind(&verified.principal_id)
            .bind(&verified.case_id)
            .bind(&verified.original_request_receipt_id)
            .execute(&mut *tx)
            .await
            .map_err(|_| ConfigNativeError::Internal("CONFIG_REVISION_INSERT_FAILED"))?;

            sqlx::query(
                "INSERT INTO config_audit \
                 (audit_id, action, principal_id, op_case_id, target_version, outcome, receipt_id) \
                 VALUES ($1, 'APPLY', $2, $3, $4, 'PENDING_RESTART', $5)",
            )
            .bind(&audit_id)
            .bind(&verified.principal_id)
            .bind(&verified.case_id)
            .bind(next_ver_i64)
            .bind(&verified.original_request_receipt_id)
            .execute(&mut *tx)
            .await
            .map_err(|_| ConfigNativeError::Internal("CONFIG_AUDIT_INSERT_FAILED"))?;

            tx.commit()
                .await
                .map_err(|_| ConfigNativeError::Internal("APPLY_TX_COMMIT_FAILED"))?;

            Ok(ConfigNativeResponse {
                op: ConfigNativeOp::Apply,
                request_id: req.request_id.clone(),
                target: req.target.clone(),
                active_version,
                active_digest,
                pending_version: Some(next_version),
                pending_digest: Some(candidate_digest.clone()),
                candidate_version: Some(next_version),
                candidate_digest: Some(candidate_digest),
                candidate_state: Some("PENDING_RESTART".to_owned()),
                restart_required: true,
                mutated: true,
                changed_keys: diff.changed_keys,
                previous_active_version: None,
                previous_active_state: None,
                audit_id: Some(audit_id),
                receipt_id: Some(verified.original_request_receipt_id),
                process_applications: Vec::new(),
                audit_summaries: Vec::new(),
            })
        } else {
            let prev_state = if config_revision_allows_superseded(&mut *tx).await? {
                "SUPERSEDED"
            } else {
                "VALIDATED"
            };

            sqlx::query(
                "UPDATE config_revision SET state = $1 WHERE version = $2 AND state = 'ACTIVE'",
            )
            .bind(prev_state)
            .bind(active_ver_i64)
            .execute(&mut *tx)
            .await
            .map_err(|_| ConfigNativeError::Internal("PREV_ACTIVE_UPDATE_FAILED"))?;

            sqlx::query(
                "INSERT INTO config_revision \
                 (version, state, canonical_sha256, body_json, parent_version, created_by_principal, op_case_id, receipt_id, activated_at) \
                 VALUES ($1, 'ACTIVE', $2, $3::jsonb, $4, $5, $6, $7, now())",
            )
            .bind(next_ver_i64)
            .bind(&candidate_digest)
            .bind(&canonical_json)
            .bind(active_ver_i64)
            .bind(&verified.principal_id)
            .bind(&verified.case_id)
            .bind(&verified.original_request_receipt_id)
            .execute(&mut *tx)
            .await
            .map_err(|_| ConfigNativeError::Internal("HOT_REVISION_INSERT_FAILED"))?;

            sqlx::query(
                "UPDATE active_config SET version = $1, updated_at = now() WHERE singleton = TRUE",
            )
            .bind(next_ver_i64)
            .execute(&mut *tx)
            .await
            .map_err(|_| ConfigNativeError::Internal("ACTIVE_CONFIG_UPDATE_FAILED"))?;

            sqlx::query(
                "INSERT INTO config_audit \
                 (audit_id, action, principal_id, op_case_id, target_version, outcome, receipt_id) \
                 VALUES ($1, 'APPLY', $2, $3, $4, 'HOT_APPLIED', $5)",
            )
            .bind(&audit_id)
            .bind(&verified.principal_id)
            .bind(&verified.case_id)
            .bind(next_ver_i64)
            .bind(&verified.original_request_receipt_id)
            .execute(&mut *tx)
            .await
            .map_err(|_| ConfigNativeError::Internal("CONFIG_AUDIT_INSERT_FAILED"))?;

            tx.commit()
                .await
                .map_err(|_| ConfigNativeError::Internal("HOT_APPLY_TX_COMMIT_FAILED"))?;

            Ok(ConfigNativeResponse {
                op: ConfigNativeOp::Apply,
                request_id: req.request_id.clone(),
                target: req.target.clone(),
                active_version: next_version,
                active_digest: candidate_digest.clone(),
                pending_version: None,
                pending_digest: None,
                candidate_version: Some(next_version),
                candidate_digest: Some(candidate_digest),
                candidate_state: Some("ACTIVE".to_owned()),
                restart_required: false,
                mutated: true,
                changed_keys: diff.changed_keys,
                previous_active_version: Some(active_version),
                previous_active_state: Some(prev_state.to_owned()),
                audit_id: Some(audit_id),
                receipt_id: Some(verified.original_request_receipt_id),
                process_applications: Vec::new(),
                audit_summaries: Vec::new(),
            })
        }
    }
    .await;

    let _ = sqlx::query("SELECT pg_advisory_unlock($1)")
        .bind(CONFIG_NATIVE_ADVISORY_LOCK_KEY)
        .execute(&mut *conn)
        .await;

    op_result
}

async fn handle_activate(
    pool: &PgPool,
    req: &ConfigNativeRequest,
    auth: &NativeOpAuthEnvelope,
    op_authority_store_path: Option<&Path>,
) -> Result<ConfigNativeResponse, ConfigNativeError> {
    let mut conn = pool
        .acquire()
        .await
        .map_err(|_| ConfigNativeError::DependencyUnavailable("POSTGRES_ACQUIRE_FAILED"))?;

    let locked: bool = sqlx::query_scalar::<_, bool>("SELECT pg_try_advisory_lock($1)")
        .bind(CONFIG_NATIVE_ADVISORY_LOCK_KEY)
        .fetch_one(&mut *conn)
        .await
        .map_err(|_| ConfigNativeError::DependencyUnavailable("ADVISORY_LOCK_QUERY_FAILED"))?;
    if !locked {
        return Err(ConfigNativeError::LockBusy);
    }

    let op_result: Result<ConfigNativeResponse, ConfigNativeError> = async {
        let now_secs = query_db_clock_secs(&mut *conn).await?;
        verify_bootstrap_for_config(&mut *conn, &req.target, true).await?;

        let mut tx = Connection::begin(&mut *conn)
            .await
            .map_err(|_| ConfigNativeError::DependencyUnavailable("ACTIVATE_TX_BEGIN_FAILED"))?;

        let (active_version, _active_digest, _) = fetch_active_revision(&mut *tx, true).await?;
        if req.parent_version != active_version {
            return Err(ConfigNativeError::VersionConflict("PARENT_VERSION_MISMATCH"));
        }

        let candidate_version = req.candidate_version.unwrap_or(
            active_version
                .checked_add(1)
                .ok_or(ConfigNativeError::VersionConflict("CONFIG_VERSION_OVERFLOW"))?,
        );
        if candidate_version != active_version.saturating_add(1) {
            return Err(ConfigNativeError::VersionConflict(
                "CANDIDATE_VERSION_MUST_BE_PARENT_PLUS_ONE",
            ));
        }

        let cand_ver_i64 = i64::try_from(candidate_version)
            .map_err(|_| ConfigNativeError::VersionConflict("CANDIDATE_VERSION_OVERFLOW"))?;
        let active_ver_i64 = i64::try_from(active_version)
            .map_err(|_| ConfigNativeError::Internal("ACTIVE_VERSION_OVERFLOW"))?;

        let cand_row: Option<(String, String, Option<i64>, Option<String>)> =
            sqlx::query_as::<_, (String, String, Option<i64>, Option<String>)>(
                "SELECT state, canonical_sha256, parent_version, receipt_id \
                 FROM config_revision WHERE version = $1 FOR UPDATE",
            )
            .bind(cand_ver_i64)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|_| ConfigNativeError::DependencyUnavailable("CANDIDATE_LOOKUP_FAILED"))?;

        let (cand_state, cand_digest, cand_parent, apply_receipt_opt) =
            cand_row.ok_or(ConfigNativeError::InvalidState("PENDING_CANDIDATE_NOT_FOUND"))?;

        if cand_state != "PENDING_RESTART" {
            return Err(ConfigNativeError::InvalidState(
                "CANDIDATE_NOT_PENDING_RESTART",
            ));
        }
        if cand_parent != Some(active_ver_i64) {
            return Err(ConfigNativeError::VersionConflict(
                "CANDIDATE_PARENT_MISMATCH",
            ));
        }

        if let Some(req_digest) = req.candidate_digest.as_deref() {
            if !constant_time_eq(req_digest.as_bytes(), cand_digest.as_bytes()) {
                return Err(ConfigNativeError::BindingMismatch(
                    "REQUEST_CANDIDATE_DIGEST_MISMATCH",
                ));
            }
        }

        // Activate MUST use a fresh receipt strictly distinct from the Apply receipt and any prior audit receipt.
        let stored_apply_receipt = apply_receipt_opt
            .as_deref()
            .ok_or(ConfigNativeError::InvalidState("APPLY_RECEIPT_MISSING"))?;
        if let Some(expected_apply_receipt) = req.apply_receipt_id.as_deref() {
            if expected_apply_receipt != stored_apply_receipt {
                return Err(ConfigNativeError::BindingMismatch("APPLY_RECEIPT_MISMATCH"));
            }
        }
        if auth.original_request_receipt_id == stored_apply_receipt {
            return Err(ConfigNativeError::ReceiptReplay(
                "ACTIVATE_REQUIRES_FRESH_RECEIPT",
            ));
        }

        let receipt_already_used: bool = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS (SELECT 1 FROM config_audit WHERE receipt_id = $1)",
        )
        .bind(&auth.original_request_receipt_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| ConfigNativeError::DependencyUnavailable("RECEIPT_CHECK_FAILED"))?;
        if receipt_already_used {
            return Err(ConfigNativeError::ReceiptReplay(
                "ACTIVATE_RECEIPT_ALREADY_CONSUMED",
            ));
        }

        let verified = verify_server_op_authority(
            op_authority_store_path,
            req,
            auth,
            active_version,
            &cand_digest,
            now_secs,
        )?;

        let prev_state = if config_revision_allows_superseded(&mut *tx).await? {
            "SUPERSEDED"
        } else {
            "VALIDATED"
        };

        let demoted = sqlx::query(
            "UPDATE config_revision SET state = $1 WHERE version = $2 AND state = 'ACTIVE'",
        )
        .bind(prev_state)
        .bind(active_ver_i64)
        .execute(&mut *tx)
        .await
        .map_err(|_| ConfigNativeError::Internal("PREV_ACTIVE_DEMOTE_FAILED"))?;
        if demoted.rows_affected() != 1 {
            return Err(ConfigNativeError::VersionConflict(
                "ACTIVE_REVISION_CAS_FAILED",
            ));
        }

        let promoted = sqlx::query(
            "UPDATE config_revision \
             SET state = 'ACTIVE', activated_at = now() \
             WHERE version = $1 AND state = 'PENDING_RESTART'",
        )
        .bind(cand_ver_i64)
        .execute(&mut *tx)
        .await
        .map_err(|_| ConfigNativeError::Internal("CANDIDATE_PROMOTE_FAILED"))?;
        if promoted.rows_affected() != 1 {
            return Err(ConfigNativeError::VersionConflict(
                "PENDING_REVISION_CAS_FAILED",
            ));
        }

        sqlx::query(
            "UPDATE active_config SET version = $1, updated_at = now() WHERE singleton = TRUE",
        )
        .bind(cand_ver_i64)
        .execute(&mut *tx)
        .await
        .map_err(|_| ConfigNativeError::Internal("ACTIVE_CONFIG_UPDATE_FAILED"))?;

        let audit_id = fresh_native_id("audit")?;
        sqlx::query(
            "INSERT INTO config_audit \
             (audit_id, action, principal_id, op_case_id, target_version, outcome, receipt_id) \
             VALUES ($1, 'ACTIVATE', $2, $3, $4, 'ACTIVATED', $5)",
        )
        .bind(&audit_id)
        .bind(&verified.principal_id)
        .bind(&verified.case_id)
        .bind(cand_ver_i64)
        .bind(&verified.original_request_receipt_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| ConfigNativeError::Internal("CONFIG_AUDIT_INSERT_FAILED"))?;

        tx.commit()
            .await
            .map_err(|_| ConfigNativeError::Internal("ACTIVATE_TX_COMMIT_FAILED"))?;

        Ok(ConfigNativeResponse {
            op: ConfigNativeOp::Activate,
            request_id: req.request_id.clone(),
            target: req.target.clone(),
            active_version: candidate_version,
            active_digest: cand_digest.clone(),
            pending_version: None,
            pending_digest: None,
            candidate_version: Some(candidate_version),
            candidate_digest: Some(cand_digest),
            candidate_state: Some("ACTIVE".to_owned()),
            restart_required: false,
            mutated: true,
            changed_keys: Vec::new(),
            previous_active_version: Some(active_version),
            previous_active_state: Some(prev_state.to_owned()),
            audit_id: Some(audit_id),
            receipt_id: Some(verified.original_request_receipt_id),
            process_applications: Vec::new(),
            audit_summaries: Vec::new(),
        })
    }
    .await;

    let _ = sqlx::query("SELECT pg_advisory_unlock($1)")
        .bind(CONFIG_NATIVE_ADVISORY_LOCK_KEY)
        .execute(&mut *conn)
        .await;

    op_result
}

/// Binds a service-owned Unix domain socket with strict `0o600` permissions.
pub fn bind_config_socket(socket_path: &Path) -> Result<UnixListener, ConfigNativeError> {
    reject_parent_components(socket_path)?;
    let parent = socket_path
        .parent()
        .ok_or(ConfigNativeError::InvalidInput("SOCKET_PARENT_MISSING"))?;
    let parent_meta = fs::symlink_metadata(parent)
        .map_err(|_| ConfigNativeError::DependencyUnavailable("SOCKET_PARENT_UNAVAILABLE"))?;
    if parent_meta.file_type().is_symlink() || !parent_meta.file_type().is_dir() {
        return Err(ConfigNativeError::SocketPermissionError(
            "SOCKET_PARENT_NOT_REAL_DIR",
        ));
    }

    if let Ok(existing) = fs::symlink_metadata(socket_path) {
        if existing.file_type().is_symlink() || existing.file_type().is_dir() {
            return Err(ConfigNativeError::SocketPermissionError(
                "SOCKET_PATH_SYMLINK_OR_DIR",
            ));
        }
        fs::remove_file(socket_path)
            .map_err(|_| ConfigNativeError::DependencyUnavailable("STALE_SOCKET_REMOVE_FAILED"))?;
    }

    let listener = UnixListener::bind(socket_path)
        .map_err(|_| ConfigNativeError::DependencyUnavailable("SOCKET_BIND_FAILED"))?;
    fs::set_permissions(socket_path, fs::Permissions::from_mode(0o600))
        .map_err(|_| ConfigNativeError::SocketPermissionError("SOCKET_CHMOD_0600_FAILED"))?;

    let meta = fs::symlink_metadata(socket_path)
        .map_err(|_| ConfigNativeError::SocketPermissionError("SOCKET_STAT_FAILED"))?;
    if meta.file_type().is_symlink()
        || !meta.file_type().is_socket()
        || (meta.permissions().mode() & 0o777) != 0o600
    {
        let _ = fs::remove_file(socket_path);
        return Err(ConfigNativeError::SocketPermissionError(
            "SOCKET_MODE_NOT_0600",
        ));
    }

    listener
        .set_nonblocking(true)
        .map_err(|_| ConfigNativeError::Internal("SOCKET_NONBLOCK_FAILED"))?;
    Ok(listener)
}

/// Serves an already-bound `0600` Unix domain socket until `shutdown` becomes `true`,
/// enforcing the unified `OpEntry` readiness gate (`B23-04`) and server-side DEV-21
/// `OpAuthorityStore` verification (`B23-01`) on every incoming request.
pub async fn serve_bound_config_socket_with_gates(
    listener: UnixListener,
    pool: PgPool,
    shutdown: Arc<AtomicBool>,
    op_authority_store_path: Option<PathBuf>,
    op_entry_gate: Option<OpEntryGate>,
) -> Result<(), ConfigNativeError> {
    while !shutdown.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((mut stream, _addr)) => {
                let _ = stream.set_nonblocking(false);
                let _ = stream.set_read_timeout(Some(SOCKET_IO_TIMEOUT));
                let _ = stream.set_write_timeout(Some(SOCKET_IO_TIMEOUT));

                let mut raw = Vec::new();
                let read_res = (&mut stream)
                    .take((MAX_WIRE_FRAME_BYTES + 1) as u64)
                    .read_to_end(&mut raw);

                let wire_resp = match read_res {
                    Err(_) => ConfigNativeWireResponse {
                        ok: false,
                        exit_code: EXIT_UNAVAILABLE,
                        result: None,
                        error_code: Some("SOCKET_READ_FAILED".to_owned()),
                        readiness_codes: Vec::new(),
                    },
                    Ok(_) if raw.len() > MAX_WIRE_FRAME_BYTES => ConfigNativeWireResponse {
                        ok: false,
                        exit_code: EXIT_USAGE,
                        result: None,
                        error_code: Some("WIRE_FRAME_TOO_LARGE".to_owned()),
                        readiness_codes: Vec::new(),
                    },
                    Ok(_) => match serde_json::from_slice::<ConfigNativeWireRequest>(&raw) {
                        Err(_) => ConfigNativeWireResponse {
                            ok: false,
                            exit_code: EXIT_USAGE,
                            result: None,
                            error_code: Some("WIRE_REQUEST_JSON_INVALID".to_owned()),
                            readiness_codes: Vec::new(),
                        },
                        Ok(frame) => {
                            let gate_denial = op_entry_gate.as_ref().and_then(|gate| {
                                let verdict = gate();
                                if verdict.ready {
                                    None
                                } else {
                                    Some(verdict.codes)
                                }
                            });

                            if let Some(codes) = gate_denial {
                                ConfigNativeWireResponse {
                                    ok: false,
                                    exit_code: EXIT_UNAVAILABLE,
                                    result: None,
                                    error_code: Some("OP_ENTRY_NOT_READY".to_owned()),
                                    readiness_codes: codes,
                                }
                            } else {
                                match handle_config_native_request_with_authority(
                                    &pool,
                                    frame.request,
                                    &frame.auth,
                                    op_authority_store_path.as_deref(),
                                )
                                .await
                                {
                                    Ok(resp) => ConfigNativeWireResponse {
                                        ok: true,
                                        exit_code: EXIT_OK,
                                        result: Some(resp),
                                        error_code: None,
                                        readiness_codes: Vec::new(),
                                    },
                                    Err(err) => ConfigNativeWireResponse {
                                        ok: false,
                                        exit_code: err.exit_code(),
                                        result: None,
                                        error_code: Some(err.code().to_owned()),
                                        readiness_codes: Vec::new(),
                                    },
                                }
                            }
                        }
                    },
                };

                if let Ok(encoded) = serde_json::to_vec(&wire_resp) {
                    if encoded.len() <= MAX_NATIVE_RESPONSE_BYTES {
                        let _ = stream.write_all(&encoded);
                        let _ = stream.flush();
                    }
                }
                let _ = stream.shutdown(Shutdown::Both);
            }
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                tokio::time::sleep(SOCKET_ACCEPT_POLL).await;
            }
            Err(_) => {
                return Err(ConfigNativeError::DependencyUnavailable(
                    "SOCKET_ACCEPT_FAILED",
                ));
            }
        }
    }
    Ok(())
}

/// Fail-closed wrapper delegating to `serve_bound_config_socket_with_gates` without
/// an authority store (all incoming requests fail closed until an `OpAuthorityStore` is supplied).
pub async fn serve_bound_config_socket(
    listener: UnixListener,
    pool: PgPool,
    shutdown: Arc<AtomicBool>,
) -> Result<(), ConfigNativeError> {
    serve_bound_config_socket_with_gates(listener, pool, shutdown, None, None).await
}

/// Binds a `0600` Unix domain socket at `socket_path` and serves `CONFIG-NATIVE-V1`
/// requests with `OpAuthorityStore` + `OpEntry` gate enforcement until `shutdown` is set.
pub async fn serve_config_socket_with_gates(
    socket_path: &Path,
    pool: PgPool,
    shutdown: Arc<AtomicBool>,
    op_authority_store_path: Option<PathBuf>,
    op_entry_gate: Option<OpEntryGate>,
) -> Result<(), ConfigNativeError> {
    let listener = bind_config_socket(socket_path)?;
    let res = serve_bound_config_socket_with_gates(
        listener,
        pool,
        shutdown,
        op_authority_store_path,
        op_entry_gate,
    )
    .await;
    let _ = fs::remove_file(socket_path);
    res
}

/// Binds a `0600` Unix domain socket at `socket_path` and delegates fail-closed.
pub async fn serve_config_socket(
    socket_path: &Path,
    pool: PgPool,
    shutdown: Arc<AtomicBool>,
) -> Result<(), ConfigNativeError> {
    serve_config_socket_with_gates(socket_path, pool, shutdown, None, None).await
}

fn read_bounded_from_fd(
    fd: i32,
    max_bytes: usize,
    require_private_fd: bool,
) -> Result<Vec<u8>, ConfigNativeError> {
    if require_private_fd && fd < 3 {
        return Err(ConfigNativeError::Unauthorized("AUTH_FD_MUST_BE_PRIVATE"));
    }
    if fd < 0 {
        return Err(ConfigNativeError::InvalidInput("FD_NEGATIVE"));
    }
    // SAFETY: `dup(2)` duplicates an existing caller-supplied file descriptor so
    // dropping the `File` closes only the duplicate and never double-closes caller FDs.
    let dup_fd = unsafe { dup(fd as c_int) };
    if dup_fd < 0 {
        return Err(ConfigNativeError::DependencyUnavailable("FD_DUP_FAILED"));
    }
    let file = unsafe { File::from_raw_fd(dup_fd) };
    let mut buf = Vec::new();
    file.take((max_bytes + 1) as u64)
        .read_to_end(&mut buf)
        .map_err(|_| ConfigNativeError::DependencyUnavailable("FD_READ_FAILED"))?;
    if buf.len() > max_bytes {
        return Err(ConfigNativeError::InvalidInput("FD_PAYLOAD_TOO_LARGE"));
    }
    Ok(buf)
}

fn read_bounded_from_path(
    path: &Path,
    max_bytes: usize,
    require_private_0600: bool,
) -> Result<Vec<u8>, ConfigNativeError> {
    reject_parent_components(path)?;
    let meta = fs::symlink_metadata(path)
        .map_err(|_| ConfigNativeError::DependencyUnavailable("INPUT_FILE_UNAVAILABLE"))?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return Err(ConfigNativeError::SocketPermissionError(
            "INPUT_FILE_NOT_REGULAR",
        ));
    }
    if require_private_0600 && (meta.permissions().mode() & 0o077) != 0 {
        return Err(ConfigNativeError::SocketPermissionError(
            "AUTH_FILE_PERMISSIONS_TOO_OPEN",
        ));
    }
    if meta.len() > max_bytes as u64 {
        return Err(ConfigNativeError::InvalidInput("INPUT_FILE_TOO_LARGE"));
    }
    let file = File::open(path)
        .map_err(|_| ConfigNativeError::DependencyUnavailable("INPUT_FILE_OPEN_FAILED"))?;
    let mut buf = Vec::new();
    file.take((max_bytes + 1) as u64)
        .read_to_end(&mut buf)
        .map_err(|_| ConfigNativeError::DependencyUnavailable("INPUT_FILE_READ_FAILED"))?;
    if buf.len() > max_bytes {
        return Err(ConfigNativeError::InvalidInput("INPUT_FILE_TOO_LARGE"));
    }
    Ok(buf)
}

fn read_input_bytes(
    source: &FdOrPath,
    max_bytes: usize,
    is_auth: bool,
) -> Result<Vec<u8>, ConfigNativeError> {
    match source {
        FdOrPath::Fd(fd) => read_bounded_from_fd(*fd, max_bytes, is_auth),
        FdOrPath::Path(path) => read_bounded_from_path(path, max_bytes, is_auth),
    }
}

fn write_output_bytes(target: &FdOrPath, bytes: &[u8]) -> Result<(), ConfigNativeError> {
    if bytes.len() > MAX_NATIVE_RESPONSE_BYTES {
        return Err(ConfigNativeError::Internal("RESPONSE_EXCEEDS_WIRE_LIMIT"));
    }
    match target {
        FdOrPath::Fd(fd) => {
            if *fd < 1 {
                return Err(ConfigNativeError::InvalidInput("OUT_FD_INVALID"));
            }
            // SAFETY: `dup(2)` duplicates the caller's output descriptor cleanly.
            let dup_fd = unsafe { dup(*fd as c_int) };
            if dup_fd < 0 {
                return Err(ConfigNativeError::DependencyUnavailable("OUT_FD_DUP_FAILED"));
            }
            let mut file = unsafe { File::from_raw_fd(dup_fd) };
            file.write_all(bytes)
                .map_err(|_| ConfigNativeError::DependencyUnavailable("OUT_FD_WRITE_FAILED"))?;
            file.flush()
                .map_err(|_| ConfigNativeError::DependencyUnavailable("OUT_FD_FLUSH_FAILED"))?;
            Ok(())
        }
        FdOrPath::Path(path) => {
            reject_parent_components(path)?;
            if let Ok(meta) = fs::symlink_metadata(path) {
                if meta.file_type().is_symlink() || !meta.file_type().is_file() {
                    return Err(ConfigNativeError::SocketPermissionError(
                        "OUT_FILE_NOT_REGULAR",
                    ));
                }
            }
            let mut options = OpenOptions::new();
            options.write(true).create(true).truncate(true).mode(0o600);
            let mut file = options
                .open(path)
                .map_err(|_| ConfigNativeError::DependencyUnavailable("OUT_FILE_OPEN_FAILED"))?;
            file.write_all(bytes)
                .map_err(|_| ConfigNativeError::DependencyUnavailable("OUT_FILE_WRITE_FAILED"))?;
            file.flush()
                .map_err(|_| ConfigNativeError::DependencyUnavailable("OUT_FILE_FLUSH_FAILED"))?;
            fs::set_permissions(path, fs::Permissions::from_mode(0o600)).map_err(|_| {
                ConfigNativeError::SocketPermissionError("OUT_FILE_CHMOD_0600_FAILED")
            })?;
            Ok(())
        }
    }
}

fn assert_response_redacted(
    encoded_bytes: &[u8],
    auth: &NativeOpAuthEnvelope,
) -> Result<(), ConfigNativeError> {
    let text = std::str::from_utf8(encoded_bytes)
        .map_err(|_| ConfigNativeError::Internal("RESPONSE_NOT_UTF8"))?;
    for sensitive in [
        auth.op_session_id.as_str(),
        auth.op_session_secret.as_str(),
        auth.jit_grant_id.as_str(),
        auth.independent_approval_id.as_str(),
        auth.proof_id.as_str(),
    ] {
        if sensitive.len() >= 4 && text.contains(sensitive) {
            return Err(ConfigNativeError::Internal("AUTH_MATERIAL_LEAK_BLOCKED"));
        }
    }
    Ok(())
}

/// Client/FD runner helper for `CONFIG-NATIVE-V1`:
/// reads request + private OP auth envelope from FD or `0600` file, executes over
/// the service-owned `0600` Unix domain socket (or direct DB + `OpAuthorityStore`
/// fallback when socket is omitted), verifies zero auth-material leakage, and
/// writes redacted JSON to `--out-fd`.
pub async fn execute_native_config_client(
    params: NativeClientParams<'_>,
) -> Result<ConfigNativeResponse, ConfigNativeError> {
    let req_bytes = read_input_bytes(params.request_source, MAX_WIRE_REQUEST_BYTES, false)?;
    let auth_bytes = read_input_bytes(params.auth_source, MAX_NATIVE_AUTH_BYTES, true)?;

    let request: ConfigNativeRequest = serde_json::from_slice(&req_bytes)
        .map_err(|_| ConfigNativeError::InvalidInput("REQUEST_JSON_INVALID"))?;
    let auth: NativeOpAuthEnvelope = serde_json::from_slice(&auth_bytes)
        .map_err(|_| ConfigNativeError::Unauthorized("AUTH_ENVELOPE_JSON_INVALID"))?;

    let response = if let Some(sock_path) = params.socket_path {
        reject_parent_components(sock_path)?;
        let meta = fs::symlink_metadata(sock_path)
            .map_err(|_| ConfigNativeError::DependencyUnavailable("SOCKET_NOT_FOUND"))?;
        if meta.file_type().is_symlink() || !meta.file_type().is_socket() {
            return Err(ConfigNativeError::SocketPermissionError(
                "SOCKET_NOT_UNIX_SOCKET",
            ));
        }
        if (meta.permissions().mode() & 0o077) != 0 {
            return Err(ConfigNativeError::SocketPermissionError(
                "SOCKET_PERMISSIONS_TOO_OPEN",
            ));
        }

        let wire_req = ConfigNativeWireRequest {
            request,
            auth: auth.clone(),
        };
        let encoded_req = serde_json::to_vec(&wire_req)
            .map_err(|_| ConfigNativeError::InvalidInput("WIRE_REQUEST_ENCODE_FAILED"))?;
        if encoded_req.len() > MAX_WIRE_FRAME_BYTES {
            return Err(ConfigNativeError::InvalidInput("WIRE_REQUEST_TOO_LARGE"));
        }

        let sock_path_owned = sock_path.to_path_buf();
        let raw_resp = tokio::task::spawn_blocking(move || -> Result<Vec<u8>, ConfigNativeError> {
            let mut stream = UnixStream::connect(&sock_path_owned)
                .map_err(|_| ConfigNativeError::DependencyUnavailable("SOCKET_CONNECT_FAILED"))?;
            let _ = stream.set_read_timeout(Some(SOCKET_IO_TIMEOUT));
            let _ = stream.set_write_timeout(Some(SOCKET_IO_TIMEOUT));
            stream
                .write_all(&encoded_req)
                .map_err(|_| ConfigNativeError::DependencyUnavailable("SOCKET_WRITE_FAILED"))?;
            stream
                .flush()
                .map_err(|_| ConfigNativeError::DependencyUnavailable("SOCKET_FLUSH_FAILED"))?;
            stream
                .shutdown(Shutdown::Write)
                .map_err(|_| ConfigNativeError::DependencyUnavailable("SOCKET_SHUTDOWN_FAILED"))?;

            let mut out = Vec::new();
            stream
                .take((MAX_NATIVE_RESPONSE_BYTES + 1) as u64)
                .read_to_end(&mut out)
                .map_err(|_| ConfigNativeError::DependencyUnavailable("SOCKET_READ_FAILED"))?;
            if out.len() > MAX_NATIVE_RESPONSE_BYTES {
                return Err(ConfigNativeError::Internal("WIRE_RESPONSE_TOO_LARGE"));
            }
            Ok(out)
        })
        .await
        .map_err(|_| ConfigNativeError::Internal("SOCKET_CLIENT_JOIN_FAILED"))??;

        let wire_resp: ConfigNativeWireResponse = serde_json::from_slice(&raw_resp)
            .map_err(|_| ConfigNativeError::Internal("WIRE_RESPONSE_JSON_INVALID"))?;
        if !wire_resp.ok {
            if wire_resp.error_code.as_deref() == Some("OP_ENTRY_NOT_READY") {
                return Err(ConfigNativeError::NotReady("OP_ENTRY_NOT_READY"));
            }
            return Err(match wire_resp.exit_code {
                EXIT_USAGE => ConfigNativeError::InvalidInput("REMOTE_USAGE_ERROR"),
                EXIT_UNAVAILABLE => ConfigNativeError::DependencyUnavailable("REMOTE_UNAVAILABLE"),
                EXIT_TEMPFAIL => ConfigNativeError::LockBusy,
                EXIT_SOFTWARE => ConfigNativeError::Internal("REMOTE_INTERNAL_ERROR"),
                _ => ConfigNativeError::Forbidden("REMOTE_CONFIG_OR_AUTHORITY_REJECTED"),
            });
        }
        wire_resp
            .result
            .ok_or(ConfigNativeError::Internal("WIRE_RESPONSE_MISSING_RESULT"))?
    } else if let Some(dsn) = params.postgres_dsn {
        let store_path = params.op_authority_store_path.as_deref().ok_or(
            ConfigNativeError::DependencyUnavailable("OP_AUTHORITY_STORE_REQUIRED"),
        )?;
        let connect_options = build_pg_connect_options(dsn, params.sslrootcert)
            .map_err(|_| ConfigNativeError::ConfigInvalid("POSTGRES_DSN_INVALID"))?;
        let pool = PgPoolOptions::new()
            .max_connections(1)
            .acquire_timeout(Duration::from_secs(15))
            .connect_with(connect_options)
            .await
            .map_err(|_| ConfigNativeError::DependencyUnavailable("POSTGRES_CONNECT_FAILED"))?;
        let res =
            handle_config_native_request_with_authority(&pool, request, &auth, Some(store_path))
                .await;
        pool.close().await;
        res?
    } else {
        return Err(ConfigNativeError::InvalidInput("SOCKET_OR_DB_REQUIRED"));
    };

    let encoded_resp = serde_json::to_vec(&response)
        .map_err(|_| ConfigNativeError::Internal("RESPONSE_ENCODE_FAILED"))?;
    if encoded_resp.len() > MAX_NATIVE_RESPONSE_BYTES {
        return Err(ConfigNativeError::Internal("RESPONSE_EXCEEDS_WIRE_LIMIT"));
    }
    assert_response_redacted(&encoded_resp, &auth)?;

    if let Some(out_target) = params.out_target {
        write_output_bytes(out_target, &encoded_resp)?;
    }

    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_ops::readiness::{
        AdmissionSurface, ReadinessInputs, RecoverySnapshot, evaluate_readiness,
    };
    use serde_json::json;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn os_now_secs() -> i64 {
        i64::try_from(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        )
        .unwrap()
    }

    fn sample_auth(
        op: &str,
        parent: u64,
        digest: &str,
        proof_ts: i64,
    ) -> NativeOpAuthEnvelope {
        NativeOpAuthEnvelope {
            principal_id: "op-principal-01".to_owned(),
            auth_kind: "OP_SESSION".to_owned(),
            op_session_id: "op-sess-secret-01".to_owned(),
            op_session_secret: "op-sess-hmac-secret-material-01".to_owned(),
            op_case_id: "op-case-01".to_owned(),
            jit_grant_id: "op-jit-secret-01".to_owned(),
            independent_approval_id: "op-appr-secret-01".to_owned(),
            approver_principal_id: Some("op-authorizer-02".to_owned()),
            proof_id: "dev21.op_proof.01".to_owned(),
            fresh_intent_proof_ts: proof_ts,
            bound_action: op.to_owned(),
            bound_parent_version: parent,
            bound_candidate_digest: digest.to_owned(),
            bound_target: "dep-synth-01".to_owned(),
            original_request_receipt_id: "rcpt-01".to_owned(),
        }
    }

    fn sample_req(op: ConfigNativeOp, parent: u64) -> ConfigNativeRequest {
        ConfigNativeRequest {
            op,
            request_id: "req-01".to_owned(),
            target: "dep-synth-01".to_owned(),
            parent_version: parent,
            candidate_version: Some(parent + 1),
            candidate_config: None,
            candidate_digest: None,
            apply_receipt_id: None,
            force_restart: None,
        }
    }

    #[test]
    fn verify_auth_rejects_tenant_session_stale_proof_self_approval_and_wrong_bindings() {
        let now = 1_700_000_200i64;
        let digest = "a".repeat(64);
        let req = sample_req(ConfigNativeOp::Apply, 1);

        let valid = sample_auth("Apply", 1, &digest, now - 60);
        assert!(verify_native_op_auth(&valid, &req, 1, Some(&digest), now).is_ok());

        // Missing op_session_secret fails closed.
        let mut no_secret = valid.clone();
        no_secret.op_session_secret = String::new();
        assert_eq!(
            verify_native_op_auth(&no_secret, &req, 1, Some(&digest), now),
            Err(ConfigNativeError::Unauthorized("OP_SESSION_SECRET_REQUIRED"))
        );

        // Missing proof_id on Apply fails closed.
        let mut no_proof = valid.clone();
        no_proof.proof_id = String::new();
        assert_eq!(
            verify_native_op_auth(&no_proof, &req, 1, Some(&digest), now),
            Err(ConfigNativeError::Unauthorized("OP_PROOF_ID_REQUIRED"))
        );

        // TENANT_SESSION must fail closed.
        let mut tenant = valid.clone();
        tenant.auth_kind = "TENANT_SESSION".to_owned();
        assert_eq!(
            verify_native_op_auth(&tenant, &req, 1, Some(&digest), now),
            Err(ConfigNativeError::Forbidden("TENANT_SESSION_FORBIDDEN"))
        );

        // Empty auth_kind must fail closed.
        let mut empty_kind = valid.clone();
        empty_kind.auth_kind = String::new();
        assert_eq!(
            verify_native_op_auth(&empty_kind, &req, 1, Some(&digest), now),
            Err(ConfigNativeError::Unauthorized("OP_SESSION_REQUIRED"))
        );

        // Proof older than 120s must fail closed.
        let stale = sample_auth("Apply", 1, &digest, now - 121);
        assert_eq!(
            verify_native_op_auth(&stale, &req, 1, Some(&digest), now),
            Err(ConfigNativeError::ProofExpired("INTENT_PROOF_EXPIRED"))
        );

        // Self-approval must fail closed.
        let mut self_appr = valid.clone();
        self_appr.approver_principal_id = Some(self_appr.principal_id.clone());
        assert_eq!(
            verify_native_op_auth(&self_appr, &req, 1, Some(&digest), now),
            Err(ConfigNativeError::Forbidden("SELF_APPROVAL_DENIED"))
        );

        // Apply bound_action cannot authorize Activate.
        let activate_req = sample_req(ConfigNativeOp::Activate, 1);
        assert_eq!(
            verify_native_op_auth(&valid, &activate_req, 1, Some(&digest), now),
            Err(ConfigNativeError::BindingMismatch("BOUND_ACTION_MISMATCH"))
        );

        // Digest mismatch must fail closed.
        let other_digest = "b".repeat(64);
        assert_eq!(
            verify_native_op_auth(&valid, &req, 1, Some(&other_digest), now),
            Err(ConfigNativeError::BindingMismatch(
                "BOUND_CANDIDATE_DIGEST_MISMATCH"
            ))
        );

        // Debug output MUST redact all envelope fields.
        let dbg = format!("{valid:?}");
        assert!(!dbg.contains("op-sess-secret-01"));
        assert!(!dbg.contains("op-sess-hmac-secret-material-01"));
        assert!(!dbg.contains("op-jit-secret-01"));
        assert!(!dbg.contains("op-appr-secret-01"));
        assert!(!dbg.contains("dev21.op_proof.01"));
    }

    #[test]
    fn real_dev21_op_authority_store_positive_and_negative_denials() {
        let now = os_now_secs();
        let tmp_dir = std::env::temp_dir().join(format!(
            "genezis-cfg-native-auth-r1-{}",
            fresh_native_id("tmp").unwrap()
        ));
        fs::create_dir_all(&tmp_dir).unwrap();
        let store_path = tmp_dir.join("op_authority_store.json");

        let seeded =
            authority_port::seed_synthetic_deployment_op_trust(&store_path, "dep-synth-01", now)
                .unwrap();

        let req_sess = authority_port::establish_op_session(
            &store_path,
            &seeded.requester_roster_id,
            &seeded.requester_subject,
            &seeded.requester_fingerprint,
            "assert-req-login-1",
            now,
        )
        .unwrap();
        let auth_sess = authority_port::establish_op_session(
            &store_path,
            &seeded.authorizer_roster_id,
            &seeded.authorizer_subject,
            &seeded.authorizer_fingerprint,
            "assert-auth-login-1",
            now,
        )
        .unwrap();

        let jit = authority_port::open_and_approve_deployment_jit(
            &store_path,
            &req_sess.handle(),
            &auth_sess.handle(),
            &[
                OpOperationalAction::ConfigRead,
                OpOperationalAction::ConfigApply,
                OpOperationalAction::ConfigActivate,
            ],
            "DEV23_R1_CONFIG_TEST",
            900,
            now,
        )
        .unwrap();

        let cand_digest = "c".repeat(64);
        let apply_proof = authority_port::issue_operational_proof(
            &store_path,
            &req_sess.handle(),
            OpOperationalAction::ConfigApply,
            &jit.case_id,
            "dep-synth-01",
            1,
            &cand_digest,
            now,
        )
        .unwrap();

        let apply_req = sample_req(ConfigNativeOp::Apply, 1);
        let apply_auth = NativeOpAuthEnvelope {
            principal_id: req_sess.principal_id.clone(),
            auth_kind: "OP_SESSION".to_owned(),
            op_session_id: req_sess.session_id.clone(),
            op_session_secret: req_sess.session_secret.clone(),
            op_case_id: jit.case_id.clone(),
            jit_grant_id: jit.grant_id.clone(),
            independent_approval_id: jit.approval_id.clone(),
            approver_principal_id: Some(auth_sess.principal_id.clone()),
            proof_id: apply_proof.clone(),
            fresh_intent_proof_ts: now,
            bound_action: "Apply".to_owned(),
            bound_parent_version: 1,
            bound_candidate_digest: cand_digest.clone(),
            bound_target: "dep-synth-01".to_owned(),
            original_request_receipt_id: jit.request_receipt_id.clone(),
        };

        // Missing store path MUST fail closed (exit 69).
        let missing_err = verify_server_op_authority(
            None,
            &apply_req,
            &apply_auth,
            1,
            &cand_digest,
            now,
        )
        .unwrap_err();
        assert_eq!(missing_err.exit_code(), EXIT_UNAVAILABLE);

        // Positive Read succeeds without consuming proof.
        let read_req = sample_req(ConfigNativeOp::Read, 1);
        let mut read_auth = apply_auth.clone();
        read_auth.bound_action = "Read".to_owned();
        read_auth.proof_id = String::new();
        let verified_read = verify_server_op_authority(
            Some(&store_path),
            &read_req,
            &read_auth,
            1,
            &cand_digest,
            now,
        )
        .unwrap();
        assert_eq!(verified_read.principal_id, req_sess.principal_id);

        // Positive Apply succeeds and consumes the single-use OpProof.
        let verified_apply = verify_server_op_authority(
            Some(&store_path),
            &apply_req,
            &apply_auth,
            1,
            &cand_digest,
            now,
        )
        .unwrap();
        assert_eq!(verified_apply.principal_id, req_sess.principal_id);
        assert_eq!(verified_apply.approver_principal_id, auth_sess.principal_id);

        // Reusing the consumed Apply proof MUST fail closed.
        let replay_err = verify_server_op_authority(
            Some(&store_path),
            &apply_req,
            &apply_auth,
            1,
            &cand_digest,
            now,
        )
        .unwrap_err();
        assert_eq!(replay_err.exit_code(), EXIT_CONFIG);
        assert!(matches!(replay_err, ConfigNativeError::ReceiptReplay(_)));

        // Issue a fresh Activate proof, then revoke the JIT grant -> Activate MUST fail closed.
        let activate_proof = authority_port::issue_operational_proof(
            &store_path,
            &req_sess.handle(),
            OpOperationalAction::ConfigActivate,
            &jit.case_id,
            "dep-synth-01",
            1,
            &cand_digest,
            now,
        )
        .unwrap();
        authority_port::revoke_op_grant(&store_path, &auth_sess.handle(), &jit.grant_id, now)
            .unwrap();

        let activate_req = sample_req(ConfigNativeOp::Activate, 1);
        let mut activate_auth = apply_auth.clone();
        activate_auth.bound_action = "Activate".to_owned();
        activate_auth.proof_id = activate_proof;
        activate_auth.original_request_receipt_id = jit.decision_receipt_id.clone();

        let revoked_jit_err = verify_server_op_authority(
            Some(&store_path),
            &activate_req,
            &activate_auth,
            1,
            &cand_digest,
            now,
        )
        .unwrap_err();
        assert_eq!(revoked_jit_err.exit_code(), EXIT_CONFIG);

        // Revoking the OP session MUST also reject Read.
        authority_port::revoke_op_session(&store_path, &req_sess.session_id, now).unwrap();
        let revoked_sess_err = verify_server_op_authority(
            Some(&store_path),
            &read_req,
            &read_auth,
            1,
            &cand_digest,
            now,
        )
        .unwrap_err();
        assert_eq!(revoked_sess_err.exit_code(), EXIT_CONFIG);

        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn op_entry_gate_closes_when_restore_barrier_locked_and_opens_when_ready() {
        let closed_inputs = ReadinessInputs {
            config_valid: true,
            cli_mode_matches_config: true,
            release_verified: true,
            secrets_resolved: true,
            db_connected: true,
            schema_compatible: true,
            db_clock_skew_secs: 0,
            draining: false,
            recovery: RecoverySnapshot::unverified_fail_closed(),
            external_effects_enabled: false,
        };
        let closed_gate: OpEntryGate = Arc::new(move || {
            evaluate_readiness(&closed_inputs, AdmissionSurface::OpEntry)
        });
        assert_eq!(
            check_op_entry_gate(Some(&closed_gate)),
            Err(ConfigNativeError::NotReady("OP_ENTRY_NOT_READY"))
        );

        let open_inputs = ReadinessInputs {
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
        };
        let open_gate: OpEntryGate = Arc::new(move || {
            evaluate_readiness(&open_inputs, AdmissionSurface::OpEntry)
        });
        assert!(check_op_entry_gate(Some(&open_gate)).is_ok());
    }

    #[test]
    fn config_diff_classifies_hot_vs_static_and_rejects_fixed_key_edits() {
        let base = json!({
            "config_version": 1,
            "deployment_id": "dep-synth-01",
            "log_level": "info",
            "max_attempts": 5,
            "audit_required": true,
            "operations_profile": "OPS-DAILY-UTC-1"
        });

        let hot = json!({
            "config_version": 2,
            "deployment_id": "dep-synth-01",
            "log_level": "debug",
            "max_attempts": 5,
            "audit_required": true,
            "operations_profile": "OPS-DAILY-UTC-1"
        });
        let hot_cls = classify_config_diff(&base, &hot, None).unwrap();
        assert!(!hot_cls.restart_required);
        assert_eq!(hot_cls.changed_keys, vec!["config_version", "log_level"]);

        let stat = json!({
            "config_version": 2,
            "deployment_id": "dep-synth-01",
            "log_level": "info",
            "max_attempts": 7,
            "audit_required": true,
            "operations_profile": "OPS-DAILY-UTC-1"
        });
        let stat_cls = classify_config_diff(&base, &stat, None).unwrap();
        assert!(stat_cls.restart_required);
        assert_eq!(stat_cls.changed_keys, vec!["config_version", "max_attempts"]);

        let fixed = json!({
            "config_version": 2,
            "deployment_id": "dep-synth-01",
            "log_level": "info",
            "max_attempts": 5,
            "audit_required": false,
            "operations_profile": "OPS-DAILY-UTC-1"
        });
        assert_eq!(
            classify_config_diff(&base, &fixed, None),
            Err(ConfigNativeError::ConfigInvalid("FIXED_KEY_IMMUTABLE"))
        );
    }

    #[test]
    fn fd_or_path_and_0600_permissions_are_strictly_enforced() {
        assert_eq!(FdOrPath::parse("4").unwrap(), FdOrPath::Fd(4));
        assert!(FdOrPath::parse("../escape").is_err());
        assert!(read_bounded_from_fd(0, MAX_NATIVE_AUTH_BYTES, true).is_err());

        let tmp_dir = std::env::temp_dir().join(format!(
            "genezis-cfg-native-test-{}",
            fresh_native_id("tmp").unwrap()
        ));
        fs::create_dir_all(&tmp_dir).unwrap();
        fs::set_permissions(&tmp_dir, fs::Permissions::from_mode(0o700)).unwrap();

        let auth_file = tmp_dir.join("auth.json");
        fs::write(&auth_file, b"{}").unwrap();
        fs::set_permissions(&auth_file, fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(
            read_bounded_from_path(&auth_file, MAX_NATIVE_AUTH_BYTES, true),
            Err(ConfigNativeError::SocketPermissionError(
                "AUTH_FILE_PERMISSIONS_TOO_OPEN"
            ))
        );

        fs::set_permissions(&auth_file, fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(
            read_bounded_from_path(&auth_file, MAX_NATIVE_AUTH_BYTES, true).unwrap(),
            b"{}"
        );

        let sock_path = tmp_dir.join("config-native.sock");
        let listener = bind_config_socket(&sock_path).unwrap();
        let meta = fs::symlink_metadata(&sock_path).unwrap();
        assert!(meta.file_type().is_socket());
        assert_eq!(meta.permissions().mode() & 0o777, 0o600);
        drop(listener);

        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn redaction_blocks_leaked_auth_envelope_material() {
        let auth = sample_auth("Status", 1, &"a".repeat(64), 1_700_000_000);
        assert!(assert_response_redacted(b"{\"active_version\":1}", &auth).is_ok());
        assert_eq!(
            assert_response_redacted(b"{\"leak\":\"op-sess-secret-01\"}", &auth),
            Err(ConfigNativeError::Internal("AUTH_MATERIAL_LEAK_BLOCKED"))
        );
        assert_eq!(
            assert_response_redacted(b"{\"leak\":\"op-sess-hmac-secret-material-01\"}", &auth),
            Err(ConfigNativeError::Internal("AUTH_MATERIAL_LEAK_BLOCKED"))
        );
        assert_eq!(
            assert_response_redacted(b"{\"leak\":\"dev21.op_proof.01\"}", &auth),
            Err(ConfigNativeError::Internal("AUTH_MATERIAL_LEAK_BLOCKED"))
        );
    }
}

#[cfg(test)]
mod startup_version_regression {
    use super::active_config_version_matches;

    #[test]
    fn matching_sql_revision_uses_mathematical_equality() {
        // All three spellings must agree with the actual BIGINT revision 1.
        for input in ["1", "1.0", "1e0"] {
            let version = input.parse().unwrap();
            assert!(active_config_version_matches(&version, 1).unwrap());
            assert!(!active_config_version_matches(&version, 2).unwrap());
        }
    }

    #[test]
    fn zero_sql_revision_is_rejected() {
        let version = "1".parse().unwrap();
        assert!(active_config_version_matches(&version, 0).is_err());
    }
}

//! DEV-23 S7 (R1 B23-03): Bounded `RELEASE-SWITCH-V1` controller with live DEV-21
//! `OpAuthorityStore` verification, authoritative OS `SystemTime` freshness checks,
//! shared exclusive host lock, durable `HostSwitchJournal`
//! (`NOT_SWITCHED`/`CONFIRMED`/`ABORTED`/`UNKNOWN`), atomic `HostReleasePointer`
//! updates, and verified schema/rollback compatibility.
#![allow(dead_code)]

use super::{
    artifacts::{
        ArtifactOpsError, CompatibilityReport, VerifiedBundleSummary, check_release_compatibility,
        verify_release_bundle,
    },
    authority_port::{
        OpOperationalAction, OpOperationalCredentials, VerifiedOpAuthority,
        verify_and_consume_op_operation,
    },
    readiness::{EXIT_CONFIG, EXIT_SOFTWARE, EXIT_TEMPFAIL, EXIT_UNAVAILABLE},
};
use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use std::{
    error::Error,
    fmt,
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Component, Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const FORMAT_VERSION_V1: u64 = 1;
const REQUIRED_AUTH_KIND: &str = "OP_SESSION";
const MAX_OPAQUE_ID_LEN: usize = 128;
const MAX_SECRET_LEN: usize = 256;

/// Safe, fixed-variant error taxonomy for `RELEASE-SWITCH-V1`.
/// Never echoes raw filesystem paths, credentials, or auth envelopes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReleaseSwitchError {
    InvalidInput,
    PathOutsideAllowlist,
    SymlinkNotAllowed,
    AuthorityDenied,
    ArtifactVerificationFailed,
    IncompatibleSchema,
    IncompatibleRollback,
    LockBusy,
    JournalInvalid,
    JournalNotPrepared,
    OperationAlreadyConfirmed,
    OperationAlreadyAborted,
    OperationUnknownBlocked,
    PointerMismatch,
    IoUnavailable,
    InternalInvariant,
}

impl ReleaseSwitchError {
    pub fn code(self) -> &'static str {
        match self {
            Self::InvalidInput => "RELEASE_SWITCH_INVALID_INPUT",
            Self::PathOutsideAllowlist => "RELEASE_SWITCH_PATH_OUTSIDE_ALLOWLIST",
            Self::SymlinkNotAllowed => "RELEASE_SWITCH_SYMLINK_NOT_ALLOWED",
            Self::AuthorityDenied => "RELEASE_SWITCH_AUTHORITY_DENIED",
            Self::ArtifactVerificationFailed => "RELEASE_SWITCH_ARTIFACT_VERIFICATION_FAILED",
            Self::IncompatibleSchema => "RELEASE_SWITCH_INCOMPATIBLE_SCHEMA",
            Self::IncompatibleRollback => "RELEASE_SWITCH_INCOMPATIBLE_ROLLBACK",
            Self::LockBusy => "RELEASE_SWITCH_LOCK_BUSY",
            Self::JournalInvalid => "RELEASE_SWITCH_JOURNAL_INVALID",
            Self::JournalNotPrepared => "RELEASE_SWITCH_JOURNAL_NOT_PREPARED",
            Self::OperationAlreadyConfirmed => "RELEASE_SWITCH_ALREADY_CONFIRMED",
            Self::OperationAlreadyAborted => "RELEASE_SWITCH_ALREADY_ABORTED",
            Self::OperationUnknownBlocked => "RELEASE_SWITCH_UNKNOWN_BLOCKED",
            Self::PointerMismatch => "RELEASE_SWITCH_POINTER_MISMATCH",
            Self::IoUnavailable => "RELEASE_SWITCH_IO_UNAVAILABLE",
            Self::InternalInvariant => "RELEASE_SWITCH_INTERNAL_INVARIANT",
        }
    }

    pub fn exit_code(self) -> i32 {
        match self {
            Self::LockBusy => EXIT_TEMPFAIL,
            Self::IoUnavailable => EXIT_UNAVAILABLE,
            Self::InternalInvariant => EXIT_SOFTWARE,
            Self::InvalidInput
            | Self::PathOutsideAllowlist
            | Self::SymlinkNotAllowed
            | Self::AuthorityDenied
            | Self::ArtifactVerificationFailed
            | Self::IncompatibleSchema
            | Self::IncompatibleRollback
            | Self::JournalInvalid
            | Self::JournalNotPrepared
            | Self::OperationAlreadyConfirmed
            | Self::OperationAlreadyAborted
            | Self::OperationUnknownBlocked
            | Self::PointerMismatch => EXIT_CONFIG,
        }
    }
}

impl fmt::Display for ReleaseSwitchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl Error for ReleaseSwitchError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SwitchOutcomeState {
    NotSwitched,
    Confirmed,
    Aborted,
    Unknown,
}

impl SwitchOutcomeState {
    pub fn is_terminal_or_unknown(self) -> bool {
        !matches!(self, Self::NotSwitched)
    }
}

/// OP release-switch authorization envelope loaded strictly from private `--auth-fd`.
/// All authoritative session/JIT/approval/proof checks run live against `OpAuthorityStore`
/// using OS `SystemTime::now()`; optional `now_utc` is never trusted for expiry checks.
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReleaseSwitchAuth {
    pub principal_id: String,
    pub auth_kind: String,
    pub deployment_id: String,
    pub op_session_id: String,
    pub op_session_secret: String,
    pub op_case_id: String,
    pub jit_grant_id: String,
    #[serde(alias = "independent_approval_id")]
    pub approval_id: String,
    pub proof_id: String,
    #[serde(alias = "original_request_receipt_id")]
    pub request_receipt_id: String,
    #[serde(default)]
    pub approver_principal_id: Option<String>,
    pub bound_target_release: String,
    #[serde(default)]
    pub operation_id: Option<String>,
    /// Optional non-authoritative caller field; strictly ignored for expiry/freshness checks.
    #[serde(default)]
    pub now_utc: Option<String>,
    #[serde(default)]
    pub expires_at_utc: Option<String>,
}

impl ReleaseSwitchAuth {
    pub fn to_operational_credentials(&self) -> OpOperationalCredentials {
        OpOperationalCredentials {
            op_session_id: self.op_session_id.clone(),
            op_session_secret: self.op_session_secret.clone(),
            op_case_id: self.op_case_id.clone(),
            jit_grant_id: self.jit_grant_id.clone(),
            approval_id: self.approval_id.clone(),
            proof_id: self.proof_id.clone(),
            original_request_receipt_id: self.request_receipt_id.clone(),
        }
    }
}

impl fmt::Debug for ReleaseSwitchAuth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReleaseSwitchAuth")
            .field("principal_id", &"[REDACTED]")
            .field("auth_kind", &self.auth_kind)
            .field("deployment_id", &self.deployment_id)
            .field("op_session_id", &"[REDACTED]")
            .field("op_session_secret", &"[REDACTED]")
            .field("op_case_id", &"[REDACTED]")
            .field("jit_grant_id", &"[REDACTED]")
            .field("approval_id", &"[REDACTED]")
            .field("proof_id", &"[REDACTED]")
            .field("request_receipt_id", &"[REDACTED]")
            .field("bound_target_release", &self.bound_target_release)
            .finish()
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostReleasePointer {
    pub format_version: u64,
    pub generation: u64,
    pub release_id: String,
    pub release_dir: String,
    pub release_manifest_sha256: String,
    pub binary_sha256: String,
    pub schema_min: u64,
    pub schema_max: u64,
    pub target_schema: u64,
    pub updated_at_utc: String,
    pub last_operation_id: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostSwitchJournal {
    pub format_version: u64,
    pub operation_id: String,
    pub receipt_id: String,
    pub op_case_id: String,
    pub jit_grant_id: String,
    pub independent_approval_id: String,
    pub principal_id: String,
    pub from_release_id: Option<String>,
    pub from_generation: u64,
    pub target_release_id: String,
    pub target_release_manifest_sha256: String,
    pub target_binary_sha256: String,
    pub current_schema: u64,
    pub target_schema: u64,
    pub is_rollback: bool,
    pub prepared: bool,
    pub intent_written: bool,
    pub outcome: SwitchOutcomeState,
    pub admission_closed_on_unsafe_rollback: bool,
    pub last_error_code: Option<String>,
    pub prepared_at_utc: String,
    pub updated_at_utc: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ReleasePrepareReport {
    pub operation_id: String,
    pub receipt_id: String,
    pub state: String,
    pub outcome: SwitchOutcomeState,
    pub from_release_id: Option<String>,
    pub target_release_id: String,
    pub current_schema: u64,
    pub target_schema: u64,
    pub is_rollback: bool,
    pub compatible: bool,
    pub admission_closed_on_unsafe_rollback: bool,
    pub bundle: VerifiedBundleSummary,
    pub compatibility: CompatibilityReport,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ReleaseExecuteReport {
    pub operation_id: String,
    pub receipt_id: String,
    pub outcome: SwitchOutcomeState,
    pub pointer_generation: u64,
    pub active_release_id: String,
    pub from_release_id: Option<String>,
    pub is_rollback: bool,
    pub updated_at_utc: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ReleaseStatusReport {
    pub has_pointer: bool,
    pub pointer: Option<HostReleasePointer>,
    pub has_journal: bool,
    pub journal: Option<HostSwitchJournal>,
    pub outcome: Option<SwitchOutcomeState>,
    pub admission_closed_on_unsafe_rollback: bool,
}

/// Shared exclusive host-switch lockfile (`O_CREAT | O_EXCL`, mode `0600`).
/// Contention fails closed with `ReleaseSwitchError::LockBusy` (exit `75`).
/// Held only across bounded host controller operations; never spans SQL transactions.
pub struct HostControllerLock {
    path: PathBuf,
    _file: File,
}

impl HostControllerLock {
    pub fn acquire(lock_path: &Path) -> Result<Self, ReleaseSwitchError> {
        validate_host_file_path(lock_path)?;
        ensure_parent_dir_no_symlink(lock_path)?;
        reject_existing_symlink(lock_path)?;

        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(lock_path)
            .map_err(|err| match err.kind() {
                ErrorKind::AlreadyExists => ReleaseSwitchError::LockBusy,
                _ => ReleaseSwitchError::IoUnavailable,
            })?;

        let marker = format!("genezis-release-controller-lock pid={}\n", std::process::id());
        if file.write_all(marker.as_bytes()).is_err() || file.sync_all().is_err() {
            drop(file);
            let _ = fs::remove_file(lock_path);
            return Err(ReleaseSwitchError::IoUnavailable);
        }

        if let Some(parent) = lock_path.parent() {
            let _ = sync_directory(parent);
        }

        Ok(Self {
            path: lock_path.to_path_buf(),
            _file: file,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for HostControllerLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn authoritative_os_now_secs() -> Result<i64, ReleaseSwitchError> {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| ReleaseSwitchError::InternalInvariant)?;
    i64::try_from(dur.as_secs()).map_err(|_| ReleaseSwitchError::InternalInvariant)
}

fn format_utc_secs(ts: i64) -> Result<String, ReleaseSwitchError> {
    let dt = DateTime::<Utc>::from_timestamp(ts, 0).ok_or(ReleaseSwitchError::InternalInvariant)?;
    Ok(dt.to_rfc3339_opts(SecondsFormat::Secs, true))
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

fn fresh_id(prefix: &str) -> Result<String, ReleaseSwitchError> {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes).map_err(|_| ReleaseSwitchError::InternalInvariant)?;
    Ok(format!("{prefix}-{}", encode_hex(&bytes)))
}

fn is_valid_opaque_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_OPAQUE_ID_LEN
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b':'))
}

fn is_valid_secret(value: &str) -> bool {
    !value.is_empty() && value.len() <= MAX_SECRET_LEN && !value.chars().any(char::is_control)
}

fn is_valid_release_segment(release_id: &str) -> bool {
    !release_id.is_empty()
        && release_id.len() <= MAX_OPAQUE_ID_LEN
        && release_id != "."
        && release_id != ".."
        && !release_id.contains("..")
        && release_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

fn parse_utc(raw: &str) -> Result<DateTime<Utc>, ReleaseSwitchError> {
    if !raw.ends_with('Z') {
        return Err(ReleaseSwitchError::InvalidInput);
    }
    DateTime::parse_from_rfc3339(raw)
        .map(|dt| dt.with_timezone(&Utc))
        .map_err(|_| ReleaseSwitchError::InvalidInput)
}

fn reject_parent_components(path: &Path) -> Result<(), ReleaseSwitchError> {
    if path.as_os_str().is_empty() {
        return Err(ReleaseSwitchError::InvalidInput);
    }
    for component in path.components() {
        if matches!(component, Component::ParentDir) {
            return Err(ReleaseSwitchError::PathOutsideAllowlist);
        }
    }
    Ok(())
}

fn validate_host_file_path(path: &Path) -> Result<(), ReleaseSwitchError> {
    reject_parent_components(path)?;
    if path.file_name().is_none() {
        return Err(ReleaseSwitchError::InvalidInput);
    }
    Ok(())
}

fn reject_existing_symlink(path: &Path) -> Result<(), ReleaseSwitchError> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            if meta.file_type().is_symlink() {
                return Err(ReleaseSwitchError::SymlinkNotAllowed);
            }
            Ok(())
        }
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(()),
        Err(_) => Err(ReleaseSwitchError::IoUnavailable),
    }
}

fn ensure_parent_dir_no_symlink(path: &Path) -> Result<(), ReleaseSwitchError> {
    let Some(parent) = path.parent() else {
        return Err(ReleaseSwitchError::InvalidInput);
    };
    if parent.as_os_str().is_empty() {
        return Ok(());
    }
    match fs::symlink_metadata(parent) {
        Ok(meta) => {
            if meta.file_type().is_symlink() {
                return Err(ReleaseSwitchError::SymlinkNotAllowed);
            }
            if !meta.file_type().is_dir() {
                return Err(ReleaseSwitchError::InvalidInput);
            }
            Ok(())
        }
        Err(err) if err.kind() == ErrorKind::NotFound => {
            fs::create_dir_all(parent).map_err(|_| ReleaseSwitchError::IoUnavailable)?;
            let meta = fs::symlink_metadata(parent).map_err(|_| ReleaseSwitchError::IoUnavailable)?;
            if meta.file_type().is_symlink() || !meta.file_type().is_dir() {
                return Err(ReleaseSwitchError::SymlinkNotAllowed);
            }
            Ok(())
        }
        Err(_) => Err(ReleaseSwitchError::IoUnavailable),
    }
}

fn sync_directory(dir: &Path) -> Result<(), ReleaseSwitchError> {
    let handle = File::open(dir).map_err(|_| ReleaseSwitchError::IoUnavailable)?;
    handle
        .sync_all()
        .map_err(|_| ReleaseSwitchError::IoUnavailable)
}

fn create_once_file_fsync(path: &Path, bytes: &[u8]) -> Result<(), ReleaseSwitchError> {
    validate_host_file_path(path)?;
    ensure_parent_dir_no_symlink(path)?;
    reject_existing_symlink(path)?;

    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|err| match err.kind() {
            ErrorKind::AlreadyExists => ReleaseSwitchError::JournalInvalid,
            _ => ReleaseSwitchError::IoUnavailable,
        })?;

    if file.write_all(bytes).is_err() || file.sync_all().is_err() {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(ReleaseSwitchError::IoUnavailable);
    }
    drop(file);
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .map_err(|_| ReleaseSwitchError::IoUnavailable)?;
    if let Some(parent) = path.parent() {
        sync_directory(parent)?;
    }
    Ok(())
}

fn atomic_write_fsync(path: &Path, bytes: &[u8]) -> Result<(), ReleaseSwitchError> {
    validate_host_file_path(path)?;
    ensure_parent_dir_no_symlink(path)?;
    reject_existing_symlink(path)?;

    let parent = path.parent().ok_or(ReleaseSwitchError::InvalidInput)?;
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or(ReleaseSwitchError::InvalidInput)?;

    let mut rand_buf = [0u8; 8];
    getrandom::getrandom(&mut rand_buf).map_err(|_| ReleaseSwitchError::InternalInvariant)?;
    let tmp_path = parent.join(format!(".tmp-{file_name}-{}", encode_hex(&rand_buf)));

    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp_path)
        .map_err(|_| ReleaseSwitchError::IoUnavailable)?;

    let write_res = file
        .write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|_| ReleaseSwitchError::IoUnavailable);
    drop(file);

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    if fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o600)).is_err() {
        let _ = fs::remove_file(&tmp_path);
        return Err(ReleaseSwitchError::IoUnavailable);
    }

    if fs::rename(&tmp_path, path).is_err() {
        let _ = fs::remove_file(&tmp_path);
        return Err(ReleaseSwitchError::IoUnavailable);
    }

    sync_directory(parent)?;
    Ok(())
}

fn read_regular_json_optional<T: for<'de> Deserialize<'de>>(
    path: &Path,
    parse_err: ReleaseSwitchError,
) -> Result<Option<T>, ReleaseSwitchError> {
    validate_host_file_path(path)?;
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            if meta.file_type().is_symlink() {
                return Err(ReleaseSwitchError::SymlinkNotAllowed);
            }
            if !meta.file_type().is_file() {
                return Err(parse_err);
            }
        }
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(ReleaseSwitchError::IoUnavailable),
    }

    let bytes = fs::read(path).map_err(|_| ReleaseSwitchError::IoUnavailable)?;
    let value = serde_json::from_slice(&bytes).map_err(|_| parse_err)?;
    Ok(Some(value))
}

/// Loads `ReleaseSwitchAuth` strictly from a numeric FD (`/proc/self/fd/<n>`)
/// or a regular non-symlink private file path (never from CLI flags/argv values).
pub fn load_auth_from_fd_or_path(fd_or_path: &str) -> Result<ReleaseSwitchAuth, ReleaseSwitchError> {
    if fd_or_path.is_empty() {
        return Err(ReleaseSwitchError::AuthorityDenied);
    }

    let bytes = if fd_or_path.bytes().all(|b| b.is_ascii_digit()) {
        let fd: u32 = fd_or_path
            .parse()
            .map_err(|_| ReleaseSwitchError::AuthorityDenied)?;
        let proc_path = PathBuf::from(format!("/proc/self/fd/{fd}"));
        fs::read(&proc_path).map_err(|_| ReleaseSwitchError::AuthorityDenied)?
    } else {
        let path = Path::new(fd_or_path);
        validate_host_file_path(path)?;
        let meta = fs::symlink_metadata(path).map_err(|_| ReleaseSwitchError::AuthorityDenied)?;
        if meta.file_type().is_symlink() {
            return Err(ReleaseSwitchError::SymlinkNotAllowed);
        }
        if !meta.file_type().is_file() {
            return Err(ReleaseSwitchError::AuthorityDenied);
        }
        fs::read(path).map_err(|_| ReleaseSwitchError::AuthorityDenied)?
    };

    serde_json::from_slice(&bytes).map_err(|_| ReleaseSwitchError::AuthorityDenied)
}

/// Validates syntactic `ReleaseSwitchAuth` invariants against the authoritative OS clock.
/// Caller-supplied `auth.now_utc` is intentionally ignored for expiry validation.
pub fn validate_release_switch_auth(
    auth: &ReleaseSwitchAuth,
    target_release_id: &str,
    authoritative_now_secs: i64,
) -> Result<(), ReleaseSwitchError> {
    if auth.auth_kind != REQUIRED_AUTH_KIND {
        return Err(ReleaseSwitchError::AuthorityDenied);
    }
    if !is_valid_opaque_id(&auth.principal_id)
        || !is_valid_opaque_id(&auth.deployment_id)
        || !is_valid_opaque_id(&auth.op_session_id)
        || !is_valid_secret(&auth.op_session_secret)
        || !is_valid_opaque_id(&auth.op_case_id)
        || !is_valid_opaque_id(&auth.jit_grant_id)
        || !is_valid_opaque_id(&auth.approval_id)
        || !is_valid_opaque_id(&auth.proof_id)
        || !is_valid_opaque_id(&auth.request_receipt_id)
        || !is_valid_release_segment(&auth.bound_target_release)
    {
        return Err(ReleaseSwitchError::AuthorityDenied);
    }
    if auth.bound_target_release != target_release_id {
        return Err(ReleaseSwitchError::AuthorityDenied);
    }
    if let Some(ref approver) = auth.approver_principal_id {
        if !is_valid_opaque_id(approver) || approver == &auth.principal_id {
            return Err(ReleaseSwitchError::AuthorityDenied);
        }
    }
    if let Some(ref op_id) = auth.operation_id {
        if !is_valid_opaque_id(op_id) {
            return Err(ReleaseSwitchError::InvalidInput);
        }
    }

    if let Some(ref exp_raw) = auth.expires_at_utc {
        let exp_dt = parse_utc(exp_raw).map_err(|_| ReleaseSwitchError::AuthorityDenied)?;
        if authoritative_now_secs >= exp_dt.timestamp() {
            return Err(ReleaseSwitchError::AuthorityDenied);
        }
    }
    Ok(())
}

/// Resolves `<releases_root>/<target_release_id>` strictly inside `releases_root`,
/// rejecting `..` traversal, symlinks, and any path escaping the allowlist.
pub fn resolve_allowlisted_release_dir(
    releases_root: &Path,
    target_release_id: &str,
) -> Result<PathBuf, ReleaseSwitchError> {
    if !is_valid_release_segment(target_release_id) {
        return Err(ReleaseSwitchError::PathOutsideAllowlist);
    }
    reject_parent_components(releases_root)?;

    let root_meta =
        fs::symlink_metadata(releases_root).map_err(|_| ReleaseSwitchError::PathOutsideAllowlist)?;
    if root_meta.file_type().is_symlink() {
        return Err(ReleaseSwitchError::SymlinkNotAllowed);
    }
    if !root_meta.file_type().is_dir() {
        return Err(ReleaseSwitchError::PathOutsideAllowlist);
    }
    let canon_root =
        fs::canonicalize(releases_root).map_err(|_| ReleaseSwitchError::PathOutsideAllowlist)?;

    let candidate = releases_root.join(target_release_id);
    let cand_meta =
        fs::symlink_metadata(&candidate).map_err(|_| ReleaseSwitchError::PathOutsideAllowlist)?;
    if cand_meta.file_type().is_symlink() {
        return Err(ReleaseSwitchError::SymlinkNotAllowed);
    }
    if !cand_meta.file_type().is_dir() {
        return Err(ReleaseSwitchError::PathOutsideAllowlist);
    }
    let canon_candidate =
        fs::canonicalize(&candidate).map_err(|_| ReleaseSwitchError::PathOutsideAllowlist)?;

    if !canon_candidate.starts_with(&canon_root)
        || canon_candidate.parent() != Some(canon_root.as_path())
    {
        return Err(ReleaseSwitchError::PathOutsideAllowlist);
    }

    Ok(canon_candidate)
}

fn map_artifact_err(err: ArtifactOpsError) -> ReleaseSwitchError {
    match err {
        ArtifactOpsError::IoUnavailable => ReleaseSwitchError::IoUnavailable,
        ArtifactOpsError::IncompatibleSchema => ReleaseSwitchError::IncompatibleSchema,
        ArtifactOpsError::RollbackNotAllowed => ReleaseSwitchError::IncompatibleRollback,
        ArtifactOpsError::InternalInvariant => ReleaseSwitchError::InternalInvariant,
        ArtifactOpsError::InvalidInput
        | ArtifactOpsError::MissingFile
        | ArtifactOpsError::InvalidManifest
        | ArtifactOpsError::InvalidTrustRegistry
        | ArtifactOpsError::DigestMismatch
        | ArtifactOpsError::SignatureInvalid
        | ArtifactOpsError::AuthorizationInvalid
        | ArtifactOpsError::TrustedContextUnavailable
        | ArtifactOpsError::TrustedContextInvalid => ReleaseSwitchError::ArtifactVerificationFailed,
    }
}

#[allow(clippy::too_many_arguments)]
fn verify_op_authority_for_switch(
    op_authority_store_path: &Path,
    auth: &ReleaseSwitchAuth,
    bundle: &VerifiedBundleSummary,
    target_release_id: &str,
    current_schema: u64,
    authoritative_now_secs: i64,
    consume_proof: bool,
) -> Result<VerifiedOpAuthority, ReleaseSwitchError> {
    validate_host_file_path(op_authority_store_path)
        .map_err(|_| ReleaseSwitchError::AuthorityDenied)?;
    reject_existing_symlink(op_authority_store_path)
        .map_err(|_| ReleaseSwitchError::AuthorityDenied)?;

    if bundle.deployment_id != auth.deployment_id {
        return Err(ReleaseSwitchError::AuthorityDenied);
    }

    let creds = auth.to_operational_credentials();
    let verified = verify_and_consume_op_operation(
        op_authority_store_path,
        OpOperationalAction::ReleaseSwitch,
        &creds,
        Some(auth.deployment_id.as_str()),
        target_release_id,
        current_schema.max(1),
        &bundle.release_manifest_sha256,
        authoritative_now_secs,
        consume_proof,
    )
    .map_err(|_| ReleaseSwitchError::AuthorityDenied)?;

    if verified.principal_id != auth.principal_id {
        return Err(ReleaseSwitchError::AuthorityDenied);
    }
    if let Some(ref approver) = auth.approver_principal_id {
        if approver != &verified.approver_principal_id {
            return Err(ReleaseSwitchError::AuthorityDenied);
        }
    }

    Ok(verified)
}

fn persist_journal(
    journal_path: &Path,
    journal: &HostSwitchJournal,
    existed_before: bool,
) -> Result<(), ReleaseSwitchError> {
    let bytes =
        serde_json::to_vec_pretty(journal).map_err(|_| ReleaseSwitchError::InternalInvariant)?;
    if existed_before {
        atomic_write_fsync(journal_path, &bytes)
    } else {
        create_once_file_fsync(journal_path, &bytes)
    }
}

/// Seeds an initial verified `HostReleasePointer` (generation `1`) under the shared
/// exclusive controller lock. Fails closed if a pointer already exists.
pub fn seed_initial_host_pointer(
    releases_root: &Path,
    pointer_path: &Path,
    lock_path: &Path,
    release_id: &str,
    bundle: &VerifiedBundleSummary,
    now_utc: &str,
) -> Result<HostReleasePointer, ReleaseSwitchError> {
    let _ = parse_utc(now_utc)?;
    if bundle.release_id != release_id {
        return Err(ReleaseSwitchError::InvalidInput);
    }
    let _lock = HostControllerLock::acquire(lock_path)?;
    let _target_dir = resolve_allowlisted_release_dir(releases_root, release_id)?;

    if read_regular_json_optional::<HostReleasePointer>(
        pointer_path,
        ReleaseSwitchError::PointerMismatch,
    )?
    .is_some()
    {
        return Err(ReleaseSwitchError::PointerMismatch);
    }

    let pointer = HostReleasePointer {
        format_version: FORMAT_VERSION_V1,
        generation: 1,
        release_id: release_id.to_owned(),
        release_dir: release_id.to_owned(),
        release_manifest_sha256: bundle.release_manifest_sha256.clone(),
        binary_sha256: bundle.binary_sha256.clone(),
        schema_min: bundle.schema_min,
        schema_max: bundle.schema_max,
        target_schema: bundle.migration_target,
        updated_at_utc: now_utc.to_owned(),
        last_operation_id: "initial-install".to_owned(),
    };

    let bytes =
        serde_json::to_vec_pretty(&pointer).map_err(|_| ReleaseSwitchError::InternalInvariant)?;
    create_once_file_fsync(pointer_path, &bytes)?;
    Ok(pointer)
}

/// `RELEASE-SWITCH-V1` prepare phase: computes authoritative OS UTC time, verifies
/// allowlisted target release SHA-256 + Ed25519 signature, verifies live DEV-21 OP
/// authority (`OpSession`, `OpCase`, `JitGrant`, independent `OpApproval`, `OpProof`
/// bound to verified manifest digest without consuming it yet), acquires the shared
/// exclusive host lock, checks schema/rollback compatibility, and writes a durable
/// `PREPARED` (`NOT_SWITCHED`) `HostSwitchJournal`.
/// Incompatible rollbacks are denied (exit `78`) with pointer untouched and
/// `admission_closed_on_unsafe_rollback = true` recorded in the journal.
#[allow(clippy::too_many_arguments)]
pub fn prepare_release_switch(
    releases_root: &Path,
    pointer_path: &Path,
    journal_path: &Path,
    lock_path: &Path,
    op_authority_store_path: &Path,
    target_release_id: &str,
    current_schema: u64,
    auth: &ReleaseSwitchAuth,
    trust_override_path: Option<&Path>,
) -> Result<ReleasePrepareReport, ReleaseSwitchError> {
    let os_now_secs = authoritative_os_now_secs()?;
    let os_now_utc = format_utc_secs(os_now_secs)?;

    let target_dir = resolve_allowlisted_release_dir(releases_root, target_release_id)?;
    validate_release_switch_auth(auth, target_release_id, os_now_secs)?;
    if let Some(trust_path) = trust_override_path {
        validate_host_file_path(trust_path)?;
        reject_existing_symlink(trust_path)?;
    }

    let auth_path = target_dir.join("release-authorization.json");
    let default_trust_path = target_dir.join("release-trust.json");
    let trust_path = trust_override_path.unwrap_or(default_trust_path.as_path());
    let manifest_path = target_dir.join("release.json");

    let bundle = verify_release_bundle(&target_dir, &auth_path, trust_path, &os_now_utc)
        .map_err(map_artifact_err)?;
    if bundle.release_id != target_release_id {
        return Err(ReleaseSwitchError::ArtifactVerificationFailed);
    }

    let verified_op = verify_op_authority_for_switch(
        op_authority_store_path,
        auth,
        &bundle,
        target_release_id,
        current_schema,
        os_now_secs,
        false,
    )?;

    let _lock = HostControllerLock::acquire(lock_path)?;

    let operation_id = match auth.operation_id {
        Some(ref id) => id.clone(),
        None => fresh_id("relop")?,
    };
    let receipt_id = verified_op.original_request_receipt_id.clone();

    let existing_journal: Option<HostSwitchJournal> =
        read_regular_json_optional(journal_path, ReleaseSwitchError::JournalInvalid)?;
    if let Some(ref existing) = existing_journal {
        match existing.outcome {
            SwitchOutcomeState::Unknown => {
                return Err(ReleaseSwitchError::OperationUnknownBlocked);
            }
            SwitchOutcomeState::NotSwitched => {
                return Err(ReleaseSwitchError::JournalInvalid);
            }
            SwitchOutcomeState::Confirmed => {
                if existing.operation_id == operation_id {
                    return Err(ReleaseSwitchError::OperationAlreadyConfirmed);
                }
            }
            SwitchOutcomeState::Aborted => {
                if existing.operation_id == operation_id {
                    return Err(ReleaseSwitchError::OperationAlreadyAborted);
                }
            }
        }
    }

    let current_pointer: Option<HostReleasePointer> =
        read_regular_json_optional(pointer_path, ReleaseSwitchError::PointerMismatch)?;
    let from_release_id = current_pointer.as_ref().map(|p| p.release_id.clone());
    let from_generation = current_pointer.as_ref().map_or(0, |p| p.generation);

    let compatibility = match check_release_compatibility(
        current_schema,
        &manifest_path,
        from_release_id.as_deref(),
    ) {
        Ok(report) => report,
        Err(
            art_err @ (ArtifactOpsError::RollbackNotAllowed | ArtifactOpsError::IncompatibleSchema),
        ) => {
            let is_unsafe_rollback = art_err == ArtifactOpsError::RollbackNotAllowed
                || (current_schema > 0 && bundle.migration_target < current_schema)
                || (current_schema > bundle.schema_max);
            let mapped = if is_unsafe_rollback {
                ReleaseSwitchError::IncompatibleRollback
            } else {
                ReleaseSwitchError::IncompatibleSchema
            };

            let aborted_journal = HostSwitchJournal {
                format_version: FORMAT_VERSION_V1,
                operation_id,
                receipt_id,
                op_case_id: verified_op.case_id,
                jit_grant_id: verified_op.grant_id,
                independent_approval_id: verified_op.approval_id,
                principal_id: verified_op.principal_id,
                from_release_id,
                from_generation,
                target_release_id: target_release_id.to_owned(),
                target_release_manifest_sha256: bundle.release_manifest_sha256,
                target_binary_sha256: bundle.binary_sha256,
                current_schema,
                target_schema: bundle.migration_target,
                is_rollback: is_unsafe_rollback,
                prepared: false,
                intent_written: false,
                outcome: SwitchOutcomeState::Aborted,
                admission_closed_on_unsafe_rollback: is_unsafe_rollback,
                last_error_code: Some(mapped.code().to_owned()),
                prepared_at_utc: os_now_utc.clone(),
                updated_at_utc: os_now_utc,
            };
            persist_journal(journal_path, &aborted_journal, existing_journal.is_some())?;
            return Err(mapped);
        }
        Err(other) => return Err(map_artifact_err(other)),
    };

    let journal = HostSwitchJournal {
        format_version: FORMAT_VERSION_V1,
        operation_id: operation_id.clone(),
        receipt_id: receipt_id.clone(),
        op_case_id: verified_op.case_id,
        jit_grant_id: verified_op.grant_id,
        independent_approval_id: verified_op.approval_id,
        principal_id: verified_op.principal_id,
        from_release_id: from_release_id.clone(),
        from_generation,
        target_release_id: target_release_id.to_owned(),
        target_release_manifest_sha256: bundle.release_manifest_sha256.clone(),
        target_binary_sha256: bundle.binary_sha256.clone(),
        current_schema,
        target_schema: compatibility.target_schema,
        is_rollback: compatibility.is_rollback,
        prepared: true,
        intent_written: false,
        outcome: SwitchOutcomeState::NotSwitched,
        admission_closed_on_unsafe_rollback: false,
        last_error_code: None,
        prepared_at_utc: os_now_utc.clone(),
        updated_at_utc: os_now_utc,
    };
    persist_journal(journal_path, &journal, existing_journal.is_some())?;

    Ok(ReleasePrepareReport {
        operation_id,
        receipt_id,
        state: "PREPARED".to_owned(),
        outcome: SwitchOutcomeState::NotSwitched,
        from_release_id,
        target_release_id: target_release_id.to_owned(),
        current_schema,
        target_schema: compatibility.target_schema,
        is_rollback: compatibility.is_rollback,
        compatible: compatibility.compatible,
        admission_closed_on_unsafe_rollback: false,
        bundle,
        compatibility,
    })
}

#[allow(clippy::too_many_arguments)]
fn execute_release_switch_internal(
    releases_root: &Path,
    pointer_path: &Path,
    journal_path: &Path,
    lock_path: &Path,
    op_authority_store_path: &Path,
    target_release_id: &str,
    current_schema: u64,
    auth: &ReleaseSwitchAuth,
    trust_override_path: Option<&Path>,
    simulate_post_intent_crash: bool,
) -> Result<ReleaseExecuteReport, ReleaseSwitchError> {
    let os_now_secs = authoritative_os_now_secs()?;
    let os_now_utc = format_utc_secs(os_now_secs)?;

    let target_dir = resolve_allowlisted_release_dir(releases_root, target_release_id)?;
    validate_release_switch_auth(auth, target_release_id, os_now_secs)?;
    if let Some(trust_path) = trust_override_path {
        validate_host_file_path(trust_path)?;
        reject_existing_symlink(trust_path)?;
    }

    let auth_path = target_dir.join("release-authorization.json");
    let default_trust_path = target_dir.join("release-trust.json");
    let trust_path = trust_override_path.unwrap_or(default_trust_path.as_path());
    let manifest_path = target_dir.join("release.json");

    let bundle = verify_release_bundle(&target_dir, &auth_path, trust_path, &os_now_utc)
        .map_err(map_artifact_err)?;
    if bundle.release_id != target_release_id {
        return Err(ReleaseSwitchError::ArtifactVerificationFailed);
    }

    // Pre-lock live OP authority check (`consume_proof = false`):
    // fails closed on revoked/expired/missing authority without burning proof on LockBusy/Unknown.
    let pre_verified = verify_op_authority_for_switch(
        op_authority_store_path,
        auth,
        &bundle,
        target_release_id,
        current_schema,
        os_now_secs,
        false,
    )?;

    let _lock = HostControllerLock::acquire(lock_path)?;

    let mut journal: HostSwitchJournal =
        read_regular_json_optional(journal_path, ReleaseSwitchError::JournalInvalid)?
            .ok_or(ReleaseSwitchError::JournalNotPrepared)?;

    // Strictly reject terminal or UNKNOWN journals without mutating the host pointer.
    match journal.outcome {
        SwitchOutcomeState::Confirmed => {
            return Err(ReleaseSwitchError::OperationAlreadyConfirmed);
        }
        SwitchOutcomeState::Aborted => {
            return Err(ReleaseSwitchError::OperationAlreadyAborted);
        }
        SwitchOutcomeState::Unknown => {
            return Err(ReleaseSwitchError::OperationUnknownBlocked);
        }
        SwitchOutcomeState::NotSwitched => {}
    }

    if !journal.prepared {
        return Err(ReleaseSwitchError::JournalNotPrepared);
    }
    if journal.intent_written {
        journal.outcome = SwitchOutcomeState::Unknown;
        journal.last_error_code = Some(ReleaseSwitchError::OperationUnknownBlocked.code().to_owned());
        journal.updated_at_utc = os_now_utc;
        persist_journal(journal_path, &journal, true)?;
        return Err(ReleaseSwitchError::OperationUnknownBlocked);
    }

    // Re-check verified OP authority and target binding against the prepared journal under lock.
    if journal.target_release_id != target_release_id
        || journal.principal_id != pre_verified.principal_id
        || journal.op_case_id != pre_verified.case_id
        || journal.jit_grant_id != pre_verified.grant_id
        || journal.independent_approval_id != pre_verified.approval_id
        || journal.current_schema != current_schema
    {
        return Err(ReleaseSwitchError::AuthorityDenied);
    }

    // CAS check on current host release pointer before consuming proof or writing intent.
    let current_pointer: Option<HostReleasePointer> =
        read_regular_json_optional(pointer_path, ReleaseSwitchError::PointerMismatch)?;
    let observed_release = current_pointer.as_ref().map(|p| p.release_id.as_str());
    let observed_generation = current_pointer.as_ref().map_or(0, |p| p.generation);
    if observed_release != journal.from_release_id.as_deref()
        || observed_generation != journal.from_generation
    {
        return Err(ReleaseSwitchError::PointerMismatch);
    }

    // Re-verify target digests match prepared journal and compatibility still holds.
    if bundle.release_manifest_sha256 != journal.target_release_manifest_sha256
        || bundle.binary_sha256 != journal.target_binary_sha256
    {
        return Err(ReleaseSwitchError::ArtifactVerificationFailed);
    }

    let _compat = check_release_compatibility(
        current_schema,
        &manifest_path,
        journal.from_release_id.as_deref(),
    )
    .map_err(map_artifact_err)?;

    // Consume single-use `OpProof` (`consume_proof = true`) right before writing durable intent
    // + mutating host pointer so LockBusy/Unknown/CAS failures never burn a valid proof.
    let exec_now_secs = authoritative_os_now_secs()?;
    let exec_now_utc = format_utc_secs(exec_now_secs)?;
    let _consumed_op = verify_op_authority_for_switch(
        op_authority_store_path,
        auth,
        &bundle,
        target_release_id,
        current_schema,
        exec_now_secs,
        true,
    )?;

    // Step 1: Durably persist intent (`UNKNOWN`) + fsync BEFORE mutating the host pointer.
    // Any crash after this point leaves `UNKNOWN` on disk and blocks blind re-execution.
    journal.intent_written = true;
    journal.outcome = SwitchOutcomeState::Unknown;
    journal.last_error_code = Some(ReleaseSwitchError::OperationUnknownBlocked.code().to_owned());
    journal.updated_at_utc = exec_now_utc.clone();
    persist_journal(journal_path, &journal, true)?;

    if simulate_post_intent_crash {
        return Err(ReleaseSwitchError::OperationUnknownBlocked);
    }

    // Step 2: Atomically replace `HostReleasePointer` via temp + fsync + rename.
    let next_generation = journal
        .from_generation
        .checked_add(1)
        .ok_or(ReleaseSwitchError::InternalInvariant)?;
    let next_pointer = HostReleasePointer {
        format_version: FORMAT_VERSION_V1,
        generation: next_generation,
        release_id: target_release_id.to_owned(),
        release_dir: target_release_id.to_owned(),
        release_manifest_sha256: bundle.release_manifest_sha256,
        binary_sha256: bundle.binary_sha256,
        schema_min: bundle.schema_min,
        schema_max: bundle.schema_max,
        target_schema: bundle.migration_target,
        updated_at_utc: exec_now_utc.clone(),
        last_operation_id: journal.operation_id.clone(),
    };
    let pointer_bytes =
        serde_json::to_vec_pretty(&next_pointer).map_err(|_| ReleaseSwitchError::InternalInvariant)?;
    atomic_write_fsync(pointer_path, &pointer_bytes)?;

    // Step 3: Durably record `CONFIRMED` + fsync in `HostSwitchJournal`.
    journal.outcome = SwitchOutcomeState::Confirmed;
    journal.last_error_code = None;
    journal.updated_at_utc = exec_now_utc.clone();
    persist_journal(journal_path, &journal, true)?;

    Ok(ReleaseExecuteReport {
        operation_id: journal.operation_id,
        receipt_id: journal.receipt_id,
        outcome: SwitchOutcomeState::Confirmed,
        pointer_generation: next_generation,
        active_release_id: target_release_id.to_owned(),
        from_release_id: journal.from_release_id,
        is_rollback: journal.is_rollback,
        updated_at_utc: exec_now_utc,
    })
}

/// `RELEASE-SWITCH-V1` execute phase: verifies live DEV-21 OP authority against OS clock,
/// acquires the shared exclusive controller lock, re-checks `NOT_SWITCHED` + pointer CAS
/// + release verification, consumes single-use `OpProof`, writes durable intent + `fsync`,
/// atomically updates `HostReleasePointer`, and marks `HostSwitchJournal` `CONFIRMED` + `fsync`.
#[allow(clippy::too_many_arguments)]
pub fn execute_release_switch(
    releases_root: &Path,
    pointer_path: &Path,
    journal_path: &Path,
    lock_path: &Path,
    op_authority_store_path: &Path,
    target_release_id: &str,
    current_schema: u64,
    auth: &ReleaseSwitchAuth,
    trust_override_path: Option<&Path>,
) -> Result<ReleaseExecuteReport, ReleaseSwitchError> {
    execute_release_switch_internal(
        releases_root,
        pointer_path,
        journal_path,
        lock_path,
        op_authority_store_path,
        target_release_id,
        current_schema,
        auth,
        trust_override_path,
        false,
    )
}

/// Deterministic post-intent crash injector for functional/unit verification:
/// consumes live OP proof, writes durable `UNKNOWN` intent to `HostSwitchJournal` + `fsync`,
/// then aborts BEFORE touching `HostReleasePointer`, proving repeat execution is blocked.
#[allow(clippy::too_many_arguments)]
pub fn execute_release_switch_simulate_post_intent_crash(
    releases_root: &Path,
    pointer_path: &Path,
    journal_path: &Path,
    lock_path: &Path,
    op_authority_store_path: &Path,
    target_release_id: &str,
    current_schema: u64,
    auth: &ReleaseSwitchAuth,
    trust_override_path: Option<&Path>,
) -> Result<ReleaseExecuteReport, ReleaseSwitchError> {
    execute_release_switch_internal(
        releases_root,
        pointer_path,
        journal_path,
        lock_path,
        op_authority_store_path,
        target_release_id,
        current_schema,
        auth,
        trust_override_path,
        true,
    )
}

/// `RELEASE-SWITCH-V1` read-only status phase: acquires the SAME shared exclusive
/// host controller lock and returns current pointer and journal outcome safely
/// without ever initiating a host switch.
pub fn release_controller_status(
    journal_path: &Path,
    pointer_path: &Path,
    lock_path: &Path,
) -> Result<ReleaseStatusReport, ReleaseSwitchError> {
    let _lock = HostControllerLock::acquire(lock_path)?;
    let pointer: Option<HostReleasePointer> =
        read_regular_json_optional(pointer_path, ReleaseSwitchError::PointerMismatch)?;
    let journal: Option<HostSwitchJournal> =
        read_regular_json_optional(journal_path, ReleaseSwitchError::JournalInvalid)?;
    let outcome = journal.as_ref().map(|j| j.outcome);
    let admission_closed_on_unsafe_rollback = journal
        .as_ref()
        .is_some_and(|j| j.admission_closed_on_unsafe_rollback);

    Ok(ReleaseStatusReport {
        has_pointer: pointer.is_some(),
        pointer,
        has_journal: journal.is_some(),
        journal,
        outcome,
        admission_closed_on_unsafe_rollback,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_ops::{
        artifacts::create_signed_test_release,
        authority_port::{
            ApprovedOpJitBundle, EstablishedOpSession, establish_op_session,
            issue_operational_proof, open_and_approve_deployment_jit, revoke_op_grant,
            revoke_op_session, seed_synthetic_deployment_op_trust,
        },
    };

    const TEST_DEP_ID: &str = "dep-dev23";
    const TEST_SEED: [u8; 32] = [0x42u8; 32];

    struct TestOpFixture {
        store_path: PathBuf,
        req_session: EstablishedOpSession,
        auth_session: EstablishedOpSession,
        jit: ApprovedOpJitBundle,
    }

    fn temp_workspace(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "genezis-dev23-s7-r1-{tag}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn write_dummy_bin(root: &Path) -> PathBuf {
        let bin = root.join("dummy-genezis-core");
        fs::write(&bin, b"#!/bin/sh\necho dev23-s7-r1-test-binary\n").expect("write dummy bin");
        bin
    }

    fn seed_op_fixture(state_dir: &Path, now_secs: i64) -> TestOpFixture {
        let store_path = state_dir.join("op-authority.json");
        let seeded = seed_synthetic_deployment_op_trust(&store_path, TEST_DEP_ID, now_secs)
            .expect("seed op deployment trust");
        let req_session = establish_op_session(
            &store_path,
            &seeded.requester_roster_id,
            &seeded.requester_subject,
            &seeded.requester_fingerprint,
            "assert-req-login-1",
            now_secs,
        )
        .expect("establish requester session");
        let auth_session = establish_op_session(
            &store_path,
            &seeded.authorizer_roster_id,
            &seeded.authorizer_subject,
            &seeded.authorizer_fingerprint,
            "assert-auth-login-1",
            now_secs,
        )
        .expect("establish authorizer session");
        let jit = open_and_approve_deployment_jit(
            &store_path,
            &req_session.handle(),
            &auth_session.handle(),
            &[OpOperationalAction::ReleaseSwitch],
            "DEV23_RELEASE_SWITCH",
            900,
            now_secs,
        )
        .expect("approve release switch jit");
        TestOpFixture {
            store_path,
            req_session,
            auth_session,
            jit,
        }
    }

    fn make_live_auth(
        fixture: &TestOpFixture,
        target: &str,
        current_schema: u64,
        manifest_sha256: &str,
        op_id: &str,
        proof_now_secs: i64,
    ) -> ReleaseSwitchAuth {
        let proof_id = issue_operational_proof(
            &fixture.store_path,
            &fixture.req_session.handle(),
            OpOperationalAction::ReleaseSwitch,
            &fixture.jit.case_id,
            target,
            current_schema.max(1),
            manifest_sha256,
            proof_now_secs,
        )
        .expect("issue operational release switch proof");

        ReleaseSwitchAuth {
            principal_id: fixture.req_session.principal_id.clone(),
            auth_kind: "OP_SESSION".to_owned(),
            deployment_id: TEST_DEP_ID.to_owned(),
            op_session_id: fixture.req_session.session_id.clone(),
            op_session_secret: fixture.req_session.session_secret.clone(),
            op_case_id: fixture.jit.case_id.clone(),
            jit_grant_id: fixture.jit.grant_id.clone(),
            approval_id: fixture.jit.approval_id.clone(),
            proof_id,
            request_receipt_id: fixture.jit.request_receipt_id.clone(),
            approver_principal_id: Some(fixture.jit.approver_principal_id.clone()),
            bound_target_release: target.to_owned(),
            operation_id: Some(op_id.to_owned()),
            now_utc: None,
            expires_at_utc: Some(format_utc_secs(proof_now_secs + 600).expect("exp utc")),
        }
    }

    #[test]
    fn prepare_execute_upgrade_and_compatible_rollback_with_status() {
        let now_secs = authoritative_os_now_secs().expect("os now");
        let now_utc = format_utc_secs(now_secs).expect("os now utc");
        let ws = temp_workspace("upgrade-rollback");
        let releases_root = ws.join("releases");
        let state_dir = ws.join("state");
        fs::create_dir_all(&releases_root).expect("releases root");
        fs::create_dir_all(&state_dir).expect("state dir");
        let dummy_bin = write_dummy_bin(&ws);
        let op = seed_op_fixture(&state_dir, now_secs);

        let b1 = create_signed_test_release(
            &releases_root.join("rel-v1"),
            &dummy_bin,
            "rel-v1",
            TEST_DEP_ID,
            "functional",
            1,
            &["rel-v2"],
            1,
            2,
            TEST_SEED,
            &now_utc,
        )
        .expect("create rel-v1");
        let b2 = create_signed_test_release(
            &releases_root.join("rel-v2"),
            &dummy_bin,
            "rel-v2",
            TEST_DEP_ID,
            "functional",
            2,
            &[],
            1,
            2,
            TEST_SEED,
            &now_utc,
        )
        .expect("create rel-v2");

        let v1_summary = verify_release_bundle(
            &b1.release_dir,
            &b1.authorization_path,
            &b1.release_trust_path,
            &now_utc,
        )
        .expect("verify rel-v1");
        let v2_summary = verify_release_bundle(
            &b2.release_dir,
            &b2.authorization_path,
            &b2.release_trust_path,
            &now_utc,
        )
        .expect("verify rel-v2");

        let pointer_path = state_dir.join("host-pointer.json");
        let lock_path = state_dir.join("controller.lock");
        let journal_upgrade = state_dir.join("journal-upgrade.json");
        let journal_rollback = state_dir.join("journal-rollback.json");

        let initial_ptr = seed_initial_host_pointer(
            &releases_root,
            &pointer_path,
            &lock_path,
            "rel-v1",
            &v1_summary,
            &now_utc,
        )
        .expect("seed initial pointer");
        assert_eq!(initial_ptr.generation, 1);
        assert_eq!(initial_ptr.release_id, "rel-v1");

        let auth_up = make_live_auth(
            &op,
            "rel-v2",
            2,
            &v2_summary.release_manifest_sha256,
            "op-upgrade-v2",
            now_secs,
        );
        // Debug formatting must never leak op_session_secret.
        assert!(!format!("{auth_up:?}").contains(&auth_up.op_session_secret));

        let prep = prepare_release_switch(
            &releases_root,
            &pointer_path,
            &journal_upgrade,
            &lock_path,
            &op.store_path,
            "rel-v2",
            2,
            &auth_up,
            None,
        )
        .expect("prepare rel-v2");
        assert_eq!(prep.state, "PREPARED");
        assert_eq!(prep.outcome, SwitchOutcomeState::NotSwitched);
        assert!(!prep.is_rollback);

        let exec = execute_release_switch(
            &releases_root,
            &pointer_path,
            &journal_upgrade,
            &lock_path,
            &op.store_path,
            "rel-v2",
            2,
            &auth_up,
            None,
        )
        .expect("execute rel-v2");
        assert_eq!(exec.outcome, SwitchOutcomeState::Confirmed);
        assert_eq!(exec.pointer_generation, 2);
        assert_eq!(exec.active_release_id, "rel-v2");

        // Reused proof on CONFIRMED journal MUST fail closed (AuthorityDenied, exit 78).
        let reused_err = execute_release_switch(
            &releases_root,
            &pointer_path,
            &journal_upgrade,
            &lock_path,
            &op.store_path,
            "rel-v2",
            2,
            &auth_up,
            None,
        )
        .expect_err("reused proof must fail");
        assert_eq!(reused_err, ReleaseSwitchError::AuthorityDenied);
        assert_eq!(reused_err.exit_code(), EXIT_CONFIG);

        // Even with a fresh proof, repeat execute on CONFIRMED journal MUST fail closed without touching pointer.
        let auth_up_fresh = make_live_auth(
            &op,
            "rel-v2",
            2,
            &v2_summary.release_manifest_sha256,
            "op-upgrade-v2",
            now_secs,
        );
        let repeat_err = execute_release_switch(
            &releases_root,
            &pointer_path,
            &journal_upgrade,
            &lock_path,
            &op.store_path,
            "rel-v2",
            2,
            &auth_up_fresh,
            None,
        )
        .expect_err("repeat confirmed execute must fail");
        assert_eq!(repeat_err, ReleaseSwitchError::OperationAlreadyConfirmed);
        assert_eq!(repeat_err.exit_code(), EXIT_CONFIG);

        // Compatible rollback rel-v2 -> rel-v1 (schema 2 within rel-v1 [1, 2] & allowlisted).
        let auth_rb = make_live_auth(
            &op,
            "rel-v1",
            2,
            &v1_summary.release_manifest_sha256,
            "op-rollback-v1",
            now_secs,
        );
        let prep_rb = prepare_release_switch(
            &releases_root,
            &pointer_path,
            &journal_rollback,
            &lock_path,
            &op.store_path,
            "rel-v1",
            2,
            &auth_rb,
            None,
        )
        .expect("prepare compatible rollback");
        assert!(prep_rb.is_rollback);
        assert!(prep_rb.compatible);
        assert!(!prep_rb.admission_closed_on_unsafe_rollback);

        let exec_rb = execute_release_switch(
            &releases_root,
            &pointer_path,
            &journal_rollback,
            &lock_path,
            &op.store_path,
            "rel-v1",
            2,
            &auth_rb,
            None,
        )
        .expect("execute compatible rollback");
        assert_eq!(exec_rb.outcome, SwitchOutcomeState::Confirmed);
        assert_eq!(exec_rb.pointer_generation, 3);
        assert_eq!(exec_rb.active_release_id, "rel-v1");
        assert!(exec_rb.is_rollback);

        let status = release_controller_status(&journal_rollback, &pointer_path, &lock_path)
            .expect("read status");
        assert_eq!(status.outcome, Some(SwitchOutcomeState::Confirmed));
        assert_eq!(
            status
                .pointer
                .as_ref()
                .map(|p| (p.release_id.as_str(), p.generation)),
            Some(("rel-v1", 3))
        );
        assert!(!status.admission_closed_on_unsafe_rollback);

        let _ = fs::remove_dir_all(&ws);
    }

    #[test]
    fn revocation_between_prepare_and_execute_blocks_execute() {
        let now_secs = authoritative_os_now_secs().expect("os now");
        let now_utc = format_utc_secs(now_secs).expect("os now utc");
        let ws = temp_workspace("revoke-mid-switch");
        let releases_root = ws.join("releases");
        let state_dir = ws.join("state");
        fs::create_dir_all(&releases_root).expect("releases root");
        fs::create_dir_all(&state_dir).expect("state dir");
        let dummy_bin = write_dummy_bin(&ws);
        let op = seed_op_fixture(&state_dir, now_secs);

        let b1 = create_signed_test_release(
            &releases_root.join("rel-v1"),
            &dummy_bin,
            "rel-v1",
            TEST_DEP_ID,
            "functional",
            1,
            &[],
            1,
            2,
            TEST_SEED,
            &now_utc,
        )
        .expect("create rel-v1");
        let b2 = create_signed_test_release(
            &releases_root.join("rel-v2"),
            &dummy_bin,
            "rel-v2",
            TEST_DEP_ID,
            "functional",
            2,
            &[],
            1,
            2,
            TEST_SEED,
            &now_utc,
        )
        .expect("create rel-v2");
        let v1_summary = verify_release_bundle(
            &b1.release_dir,
            &b1.authorization_path,
            &b1.release_trust_path,
            &now_utc,
        )
        .expect("verify rel-v1");
        let v2_summary = verify_release_bundle(
            &b2.release_dir,
            &b2.authorization_path,
            &b2.release_trust_path,
            &now_utc,
        )
        .expect("verify rel-v2");

        let pointer_path = state_dir.join("host-pointer.json");
        let lock_path = state_dir.join("controller.lock");
        let journal_path = state_dir.join("journal-revoke.json");

        seed_initial_host_pointer(
            &releases_root,
            &pointer_path,
            &lock_path,
            "rel-v1",
            &v1_summary,
            &now_utc,
        )
        .expect("seed pointer");

        let auth = make_live_auth(
            &op,
            "rel-v2",
            2,
            &v2_summary.release_manifest_sha256,
            "op-revoke-test",
            now_secs,
        );
        prepare_release_switch(
            &releases_root,
            &pointer_path,
            &journal_path,
            &lock_path,
            &op.store_path,
            "rel-v2",
            2,
            &auth,
            None,
        )
        .expect("prepare succeeds before revocation");

        // Revoke JIT grant live between prepare and execute.
        revoke_op_grant(
            &op.store_path,
            &op.auth_session.handle(),
            &op.jit.grant_id,
            now_secs,
        )
        .expect("revoke jit grant");

        let err = execute_release_switch(
            &releases_root,
            &pointer_path,
            &journal_path,
            &lock_path,
            &op.store_path,
            "rel-v2",
            2,
            &auth,
            None,
        )
        .expect_err("revoked jit must block execute");
        assert_eq!(err, ReleaseSwitchError::AuthorityDenied);
        assert_eq!(err.exit_code(), EXIT_CONFIG);

        // Pointer must remain untouched at rel-v1 generation 1.
        let status =
            release_controller_status(&journal_path, &pointer_path, &lock_path).expect("status");
        assert_eq!(
            status
                .pointer
                .as_ref()
                .map(|p| (p.release_id.as_str(), p.generation)),
            Some(("rel-v1", 1))
        );
        assert_eq!(status.outcome, Some(SwitchOutcomeState::NotSwitched));

        // Session revocation between prepare and execute also blocks execute.
        let state_dir_sess = ws.join("state-sess");
        fs::create_dir_all(&state_dir_sess).expect("state dir sess");
        let op2 = seed_op_fixture(&state_dir_sess, now_secs);
        let pointer2 = state_dir_sess.join("host-pointer.json");
        let lock2 = state_dir_sess.join("controller.lock");
        let journal2 = state_dir_sess.join("journal-sess-revoke.json");
        seed_initial_host_pointer(
            &releases_root,
            &pointer2,
            &lock2,
            "rel-v1",
            &v1_summary,
            &now_utc,
        )
        .expect("seed pointer2");
        let auth2 = make_live_auth(
            &op2,
            "rel-v2",
            2,
            &v2_summary.release_manifest_sha256,
            "op-sess-revoke",
            now_secs,
        );
        prepare_release_switch(
            &releases_root,
            &pointer2,
            &journal2,
            &lock2,
            &op2.store_path,
            "rel-v2",
            2,
            &auth2,
            None,
        )
        .expect("prepare2");
        revoke_op_session(&op2.store_path, &op2.req_session.session_id, now_secs)
            .expect("revoke op session");
        let sess_err = execute_release_switch(
            &releases_root,
            &pointer2,
            &journal2,
            &lock2,
            &op2.store_path,
            "rel-v2",
            2,
            &auth2,
            None,
        )
        .expect_err("revoked session must block execute");
        assert_eq!(sess_err, ReleaseSwitchError::AuthorityDenied);
        assert_eq!(sess_err.exit_code(), EXIT_CONFIG);

        let _ = fs::remove_dir_all(&ws);
    }

    #[test]
    fn expired_op_proof_and_session_rejected_against_os_clock_even_with_forged_now_utc() {
        let now_secs = authoritative_os_now_secs().expect("os now");
        let now_utc = format_utc_secs(now_secs).expect("os now utc");
        let ws = temp_workspace("expired-os-clock");
        let releases_root = ws.join("releases");
        let state_dir = ws.join("state");
        fs::create_dir_all(&releases_root).expect("releases root");
        fs::create_dir_all(&state_dir).expect("state dir");
        let dummy_bin = write_dummy_bin(&ws);

        let b2 = create_signed_test_release(
            &releases_root.join("rel-v2"),
            &dummy_bin,
            "rel-v2",
            TEST_DEP_ID,
            "functional",
            2,
            &[],
            1,
            2,
            TEST_SEED,
            &now_utc,
        )
        .expect("create rel-v2");
        let v2_summary = verify_release_bundle(
            &b2.release_dir,
            &b2.authorization_path,
            &b2.release_trust_path,
            &now_utc,
        )
        .expect("verify rel-v2");

        // Case A: Proof issued 300s ago (> 120s TTL), caller payload claims now_utc = past + 10s.
        let past_proof_secs = now_secs - 300;
        let op_expired_proof = seed_op_fixture(&state_dir, past_proof_secs);
        let mut auth_expired_proof = make_live_auth(
            &op_expired_proof,
            "rel-v2",
            2,
            &v2_summary.release_manifest_sha256,
            "op-expired-proof",
            past_proof_secs,
        );
        auth_expired_proof.now_utc = Some(format_utc_secs(past_proof_secs + 10).expect("forged"));
        auth_expired_proof.expires_at_utc = Some(format_utc_secs(now_secs + 600).expect("exp"));

        let pointer_path = state_dir.join("host-pointer.json");
        let lock_path = state_dir.join("controller.lock");
        let journal_path = state_dir.join("journal-expired.json");

        let proof_err = prepare_release_switch(
            &releases_root,
            &pointer_path,
            &journal_path,
            &lock_path,
            &op_expired_proof.store_path,
            "rel-v2",
            2,
            &auth_expired_proof,
            None,
        )
        .expect_err("expired proof must fail against OS clock");
        assert_eq!(proof_err, ReleaseSwitchError::AuthorityDenied);
        assert_eq!(proof_err.exit_code(), EXIT_CONFIG);

        // Case B: Session idle-expired (2400s ago > 1800s idle TTL) with forged earlier now_utc.
        let state_dir_old = ws.join("state-old-sess");
        fs::create_dir_all(&state_dir_old).expect("state old");
        let past_sess_secs = now_secs - 2400;
        let op_expired_sess = seed_op_fixture(&state_dir_old, past_sess_secs);
        let mut auth_expired_sess = make_live_auth(
            &op_expired_sess,
            "rel-v2",
            2,
            &v2_summary.release_manifest_sha256,
            "op-expired-sess",
            past_sess_secs,
        );
        auth_expired_sess.now_utc = Some(format_utc_secs(past_sess_secs + 5).expect("forged"));
        auth_expired_sess.expires_at_utc = Some(format_utc_secs(now_secs + 600).expect("exp"));

        let sess_err = prepare_release_switch(
            &releases_root,
            &pointer_path,
            &journal_path,
            &lock_path,
            &op_expired_sess.store_path,
            "rel-v2",
            2,
            &auth_expired_sess,
            None,
        )
        .expect_err("expired session must fail against OS clock");
        assert_eq!(sess_err, ReleaseSwitchError::AuthorityDenied);
        assert_eq!(sess_err.exit_code(), EXIT_CONFIG);

        // Case C: Missing op_authority_store_path fails closed with AuthorityDenied (exit 78).
        let fresh_state = ws.join("state-fresh");
        fs::create_dir_all(&fresh_state).expect("fresh state");
        let op_fresh = seed_op_fixture(&fresh_state, now_secs);
        let auth_fresh = make_live_auth(
            &op_fresh,
            "rel-v2",
            2,
            &v2_summary.release_manifest_sha256,
            "op-missing-store",
            now_secs,
        );
        let missing_err = prepare_release_switch(
            &releases_root,
            &pointer_path,
            &journal_path,
            &lock_path,
            &fresh_state.join("does-not-exist.json"),
            "rel-v2",
            2,
            &auth_fresh,
            None,
        )
        .expect_err("missing op authority store must fail");
        assert_eq!(missing_err, ReleaseSwitchError::AuthorityDenied);
        assert_eq!(missing_err.exit_code(), EXIT_CONFIG);

        // Case D: Proof bound to wrong manifest digest fails closed with AuthorityDenied (exit 78).
        let auth_wrong_digest = make_live_auth(
            &op_fresh,
            "rel-v2",
            2,
            &"0".repeat(64),
            "op-wrong-digest",
            now_secs,
        );
        let digest_err = prepare_release_switch(
            &releases_root,
            &pointer_path,
            &journal_path,
            &lock_path,
            &op_fresh.store_path,
            "rel-v2",
            2,
            &auth_wrong_digest,
            None,
        )
        .expect_err("wrong manifest digest proof must fail");
        assert_eq!(digest_err, ReleaseSwitchError::AuthorityDenied);
        assert_eq!(digest_err.exit_code(), EXIT_CONFIG);

        let _ = fs::remove_dir_all(&ws);
    }

    #[test]
    fn denies_incompatible_rollback_and_preserves_pointer_with_admission_closed() {
        let now_secs = authoritative_os_now_secs().expect("os now");
        let now_utc = format_utc_secs(now_secs).expect("os now utc");
        let ws = temp_workspace("unsafe-rollback");
        let releases_root = ws.join("releases");
        let state_dir = ws.join("state");
        fs::create_dir_all(&releases_root).expect("releases root");
        fs::create_dir_all(&state_dir).expect("state dir");
        let dummy_bin = write_dummy_bin(&ws);
        let op = seed_op_fixture(&state_dir, now_secs);

        let b1 = create_signed_test_release(
            &releases_root.join("rel-v1"),
            &dummy_bin,
            "rel-v1",
            TEST_DEP_ID,
            "functional",
            1,
            &[],
            1,
            1,
            TEST_SEED,
            &now_utc,
        )
        .expect("create rel-v1");
        let b3 = create_signed_test_release(
            &releases_root.join("rel-v3"),
            &dummy_bin,
            "rel-v3",
            TEST_DEP_ID,
            "functional",
            3,
            &[],
            2,
            3,
            TEST_SEED,
            &now_utc,
        )
        .expect("create rel-v3");
        let v1_summary = verify_release_bundle(
            &b1.release_dir,
            &b1.authorization_path,
            &b1.release_trust_path,
            &now_utc,
        )
        .expect("verify rel-v1");
        let v3_summary = verify_release_bundle(
            &b3.release_dir,
            &b3.authorization_path,
            &b3.release_trust_path,
            &now_utc,
        )
        .expect("verify rel-v3");

        let pointer_path = state_dir.join("host-pointer.json");
        let lock_path = state_dir.join("controller.lock");
        let journal_path = state_dir.join("journal-unsafe-rb.json");

        seed_initial_host_pointer(
            &releases_root,
            &pointer_path,
            &lock_path,
            "rel-v3",
            &v3_summary,
            &now_utc,
        )
        .expect("seed pointer v3");

        let auth_rb = make_live_auth(
            &op,
            "rel-v1",
            3,
            &v1_summary.release_manifest_sha256,
            "op-unsafe-rb-1",
            now_secs,
        );
        let err = prepare_release_switch(
            &releases_root,
            &pointer_path,
            &journal_path,
            &lock_path,
            &op.store_path,
            "rel-v1",
            3,
            &auth_rb,
            None,
        )
        .expect_err("incompatible rollback must fail");
        assert_eq!(err, ReleaseSwitchError::IncompatibleRollback);
        assert_eq!(err.exit_code(), EXIT_CONFIG);

        let status =
            release_controller_status(&journal_path, &pointer_path, &lock_path).expect("status");
        assert_eq!(status.outcome, Some(SwitchOutcomeState::Aborted));
        assert!(status.admission_closed_on_unsafe_rollback);
        assert_eq!(
            status
                .pointer
                .as_ref()
                .map(|p| (p.release_id.as_str(), p.generation)),
            Some(("rel-v3", 1))
        );

        let exec_err = execute_release_switch(
            &releases_root,
            &pointer_path,
            &journal_path,
            &lock_path,
            &op.store_path,
            "rel-v1",
            3,
            &auth_rb,
            None,
        )
        .expect_err("aborted journal cannot execute");
        assert_eq!(exec_err, ReleaseSwitchError::OperationAlreadyAborted);
        assert_eq!(exec_err.exit_code(), EXIT_CONFIG);

        let _ = fs::remove_dir_all(&ws);
    }

    #[test]
    fn post_intent_crash_records_unknown_and_blocks_repeat_switch() {
        let now_secs = authoritative_os_now_secs().expect("os now");
        let now_utc = format_utc_secs(now_secs).expect("os now utc");
        let ws = temp_workspace("unknown-crash");
        let releases_root = ws.join("releases");
        let state_dir = ws.join("state");
        fs::create_dir_all(&releases_root).expect("releases root");
        fs::create_dir_all(&state_dir).expect("state dir");
        let dummy_bin = write_dummy_bin(&ws);
        let op = seed_op_fixture(&state_dir, now_secs);

        let b1 = create_signed_test_release(
            &releases_root.join("rel-v1"),
            &dummy_bin,
            "rel-v1",
            TEST_DEP_ID,
            "functional",
            1,
            &[],
            1,
            2,
            TEST_SEED,
            &now_utc,
        )
        .expect("create rel-v1");
        let b2 = create_signed_test_release(
            &releases_root.join("rel-v2"),
            &dummy_bin,
            "rel-v2",
            TEST_DEP_ID,
            "functional",
            2,
            &[],
            1,
            2,
            TEST_SEED,
            &now_utc,
        )
        .expect("create rel-v2");
        let v1_summary = verify_release_bundle(
            &b1.release_dir,
            &b1.authorization_path,
            &b1.release_trust_path,
            &now_utc,
        )
        .expect("verify rel-v1");
        let v2_summary = verify_release_bundle(
            &b2.release_dir,
            &b2.authorization_path,
            &b2.release_trust_path,
            &now_utc,
        )
        .expect("verify rel-v2");

        let pointer_path = state_dir.join("host-pointer.json");
        let lock_path = state_dir.join("controller.lock");
        let journal_path = state_dir.join("journal-crash.json");

        seed_initial_host_pointer(
            &releases_root,
            &pointer_path,
            &lock_path,
            "rel-v1",
            &v1_summary,
            &now_utc,
        )
        .expect("seed pointer v1");

        let auth = make_live_auth(
            &op,
            "rel-v2",
            2,
            &v2_summary.release_manifest_sha256,
            "op-crash-1",
            now_secs,
        );
        prepare_release_switch(
            &releases_root,
            &pointer_path,
            &journal_path,
            &lock_path,
            &op.store_path,
            "rel-v2",
            2,
            &auth,
            None,
        )
        .expect("prepare");

        let crash_err = execute_release_switch_simulate_post_intent_crash(
            &releases_root,
            &pointer_path,
            &journal_path,
            &lock_path,
            &op.store_path,
            "rel-v2",
            2,
            &auth,
            None,
        )
        .expect_err("simulated crash must yield UNKNOWN");
        assert_eq!(crash_err, ReleaseSwitchError::OperationUnknownBlocked);

        let status =
            release_controller_status(&journal_path, &pointer_path, &lock_path).expect("status");
        assert_eq!(status.outcome, Some(SwitchOutcomeState::Unknown));
        assert_eq!(
            status
                .pointer
                .as_ref()
                .map(|p| (p.release_id.as_str(), p.generation)),
            Some(("rel-v1", 1))
        );

        // Repeat execute with fresh proof AND new prepare over UNKNOWN journal MUST be blocked.
        let fresh_auth = make_live_auth(
            &op,
            "rel-v2",
            2,
            &v2_summary.release_manifest_sha256,
            "op-crash-2",
            now_secs,
        );
        assert_eq!(
            execute_release_switch(
                &releases_root,
                &pointer_path,
                &journal_path,
                &lock_path,
                &op.store_path,
                "rel-v2",
                2,
                &fresh_auth,
                None,
            ),
            Err(ReleaseSwitchError::OperationUnknownBlocked)
        );
        assert_eq!(
            prepare_release_switch(
                &releases_root,
                &pointer_path,
                &journal_path,
                &lock_path,
                &op.store_path,
                "rel-v2",
                2,
                &fresh_auth,
                None,
            ),
            Err(ReleaseSwitchError::OperationUnknownBlocked)
        );

        let _ = fs::remove_dir_all(&ws);
    }

    #[test]
    fn rejects_traversal_bad_auth_tampered_artifact_and_lock_contention() {
        let now_secs = authoritative_os_now_secs().expect("os now");
        let now_utc = format_utc_secs(now_secs).expect("os now utc");
        let ws = temp_workspace("guards-and-lock");
        let releases_root = ws.join("releases");
        let state_dir = ws.join("state");
        fs::create_dir_all(&releases_root).expect("releases root");
        fs::create_dir_all(&state_dir).expect("state dir");
        let dummy_bin = write_dummy_bin(&ws);
        let op = seed_op_fixture(&state_dir, now_secs);

        let b2 = create_signed_test_release(
            &releases_root.join("rel-v2"),
            &dummy_bin,
            "rel-v2",
            TEST_DEP_ID,
            "functional",
            2,
            &[],
            1,
            2,
            TEST_SEED,
            &now_utc,
        )
        .expect("create rel-v2");
        let v2_summary = verify_release_bundle(
            &b2.release_dir,
            &b2.authorization_path,
            &b2.release_trust_path,
            &now_utc,
        )
        .expect("verify rel-v2");

        let pointer_path = state_dir.join("host-pointer.json");
        let lock_path = state_dir.join("controller.lock");
        let journal_path = state_dir.join("journal-guards.json");

        let ok_auth = make_live_auth(
            &op,
            "rel-v2",
            2,
            &v2_summary.release_manifest_sha256,
            "op-guards",
            now_secs,
        );

        // Path traversal rejected.
        let mut auth_trav = ok_auth.clone();
        auth_trav.bound_target_release = "../outside".to_owned();
        assert_eq!(
            prepare_release_switch(
                &releases_root,
                &pointer_path,
                &journal_path,
                &lock_path,
                &op.store_path,
                "../outside",
                2,
                &auth_trav,
                None,
            ),
            Err(ReleaseSwitchError::PathOutsideAllowlist)
        );

        // Tenant session rejected.
        let mut bad_auth = ok_auth.clone();
        bad_auth.auth_kind = "TENANT_SESSION".to_owned();
        assert_eq!(
            prepare_release_switch(
                &releases_root,
                &pointer_path,
                &journal_path,
                &lock_path,
                &op.store_path,
                "rel-v2",
                2,
                &bad_auth,
                None,
            ),
            Err(ReleaseSwitchError::AuthorityDenied)
        );

        // Self-approval rejected.
        let mut self_appr = ok_auth.clone();
        self_appr.approver_principal_id = Some(self_appr.principal_id.clone());
        assert_eq!(
            prepare_release_switch(
                &releases_root,
                &pointer_path,
                &journal_path,
                &lock_path,
                &op.store_path,
                "rel-v2",
                2,
                &self_appr,
                None,
            ),
            Err(ReleaseSwitchError::AuthorityDenied)
        );

        // Lock contention returns LockBusy (exit 75) on both prepare and status WITHOUT burning proof.
        let held_lock = HostControllerLock::acquire(&lock_path).expect("acquire lock");
        let busy_prepare = prepare_release_switch(
            &releases_root,
            &pointer_path,
            &journal_path,
            &lock_path,
            &op.store_path,
            "rel-v2",
            2,
            &ok_auth,
            None,
        )
        .expect_err("lock contention on prepare");
        assert_eq!(busy_prepare, ReleaseSwitchError::LockBusy);
        assert_eq!(busy_prepare.exit_code(), EXIT_TEMPFAIL);

        let busy_status = release_controller_status(&journal_path, &pointer_path, &lock_path)
            .expect_err("lock contention on status");
        assert_eq!(busy_status, ReleaseSwitchError::LockBusy);
        assert_eq!(busy_status.exit_code(), EXIT_TEMPFAIL);
        drop(held_lock);

        // Proof remained unconsumed across LockBusy: prepare + execute now succeed cleanly.
        prepare_release_switch(
            &releases_root,
            &pointer_path,
            &journal_path,
            &lock_path,
            &op.store_path,
            "rel-v2",
            2,
            &ok_auth,
            None,
        )
        .expect("prepare succeeds after lock drop");
        execute_release_switch(
            &releases_root,
            &pointer_path,
            &journal_path,
            &lock_path,
            &op.store_path,
            "rel-v2",
            2,
            &ok_auth,
            None,
        )
        .expect("execute succeeds with preserved proof");

        // Tampered binary rejected cleanly.
        fs::write(b2.release_dir.join("bin/genezis-core"), b"tampered-binary").expect("tamper bin");
        let auth_tamper = make_live_auth(
            &op,
            "rel-v2",
            2,
            &v2_summary.release_manifest_sha256,
            "op-tamper",
            now_secs,
        );
        let tamper_err = prepare_release_switch(
            &releases_root,
            &pointer_path,
            &state_dir.join("journal-tamper.json"),
            &lock_path,
            &op.store_path,
            "rel-v2",
            2,
            &auth_tamper,
            None,
        )
        .expect_err("tampered binary must fail");
        assert_eq!(tamper_err, ReleaseSwitchError::ArtifactVerificationFailed);
        assert_eq!(tamper_err.exit_code(), EXIT_CONFIG);

        let _ = fs::remove_dir_all(&ws);
    }
}

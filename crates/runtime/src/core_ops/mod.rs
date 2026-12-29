//! DEV-23 Core Runtime & Operational Commands (`core_ops`).
//!
//! Exposes all 9 operational submodules, bridges `restore_budget::RecoveryProjection`
//! to `readiness::RecoverySnapshot`, provides TLS PostgreSQL pool construction from
//! `--db-ref-env` (never reading DSNs from CLI argv), and supplies safe redacted CLI
//! entry points for `genezis-core`.

pub mod access_queue;
pub mod artifacts;
pub mod authority_port;
pub mod bootstrap_bridge;
pub mod browser_session;
pub mod ft_access;
#[cfg(feature = "ft-provisioning")]
pub mod ft_base;
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub mod ft_active;
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub mod ft_recovery;
pub mod config_native;
pub mod detectors;
pub mod entry;
pub mod home_projection;
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) mod ft_projects;
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) mod ft_connection;
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) mod ft_commands;
pub mod http_server;
pub mod install;
pub mod management_ops;
pub mod migrate;
pub mod migration;
pub mod moderation;
pub mod onboarding;
pub mod portal;
pub mod preferences;
pub mod readiness;
pub mod release_controller;
pub mod restore_budget;
pub mod rule_editor;
pub mod spaces;
pub mod worker_bridge;
pub mod telegram_auth;
pub mod telegram_bot_api;
pub mod telegram_platform_bot;
pub mod telegram_live_adapter;

use chrono::{DateTime, SecondsFormat, Utc};
impl worker_bridge::PilotWorkerPorts for browser_session::BrowserSessionService {
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    fn control_provider(&self) -> Option<&crate::byob::resources::LiveResourceProvider> { self.live_control_provider() }
    fn authenticate<'a>(
        &'a self,
        _config: &'a worker_bridge::DurableWorkerRuntimeConfig,
        session_cookie: &'a str,
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<
                    Output = Result<
                        (
                            crate::identity::store::IdentityUnitOfWork,
                            crate::mfa::shared::VerifiedActor,
                        ),
                        worker_bridge::WorkerBridgeError,
                    >,
                > + 'a,
        >,
    > {
        Box::pin(async move {
            self.begin_pilot_worker_actor(session_cookie)
                .await
                .map_err(|err| match err {
                    browser_session::BrowserSessionError::Unavailable(_) => {
                        worker_bridge::WorkerBridgeError::Unavailable(err.code())
                    }
                    _ => worker_bridge::WorkerBridgeError::Unauthenticated(err.code()),
                })
        })
    }
}

use serde_json::{Value, json};
use sqlx::{PgPool, postgres::PgPoolOptions};
use std::{
    fs::{self, File},
    io::Read,
    net::SocketAddr,
    os::raw::c_int,
    os::unix::{fs::PermissionsExt, io::FromRawFd},
    path::{Component, Path, PathBuf},
    sync::{
        Arc, Mutex, RwLock,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread::{self, JoinHandle},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const MAX_ENV_VAR_NAME_LEN: usize = 64;
const MAX_CLI_AUX_FILE_BYTES: u64 = 1_048_576;
const MAX_CLI_AUTH_BYTES: usize = 8_192;

unsafe extern "C" {
    fn dup(oldfd: c_int) -> c_int;
}

/// Structured CLI execution output with explicit exit code and safe stdout/stderr text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CliCommandOutput {
    pub exit_code: u8,
    pub stdout: String,
    pub stderr: String,
}

impl CliCommandOutput {
    pub fn ok_json(value: &impl serde::Serialize) -> Result<Self, (u8, &'static str)> {
        let text = serde_json::to_string_pretty(value)
            .map_err(|_| (readiness::EXIT_SOFTWARE as u8, "JSON_ENCODE_FAILED"))?;
        Ok(Self {
            exit_code: readiness::EXIT_OK as u8,
            stdout: format!("{text}\n"),
            stderr: String::new(),
        })
    }

    pub fn json_with_exit(
        exit_code: u8,
        value: &impl serde::Serialize,
    ) -> Result<Self, (u8, &'static str)> {
        let text = serde_json::to_string_pretty(value)
            .map_err(|_| (readiness::EXIT_SOFTWARE as u8, "JSON_ENCODE_FAILED"))?;
        Ok(Self {
            exit_code,
            stdout: format!("{text}\n"),
            stderr: String::new(),
        })
    }

    pub fn err(exit_code: u8, code: &str) -> Self {
        Self {
            exit_code,
            stdout: String::new(),
            stderr: format!("genezis-core: {code}\n"),
        }
    }
}

/// Converts a `restore_budget::RecoveryProjection` into a `readiness::RecoverySnapshot`.
pub fn recovery_projection_to_snapshot(
    projection: &restore_budget::RecoveryProjection,
) -> readiness::RecoverySnapshot {
    let state = match projection.state {
        restore_budget::RecoveryStateKind::Normal => readiness::RecoveryMode::Normal,
        restore_budget::RecoveryStateKind::RestoreLocked => readiness::RecoveryMode::RestoreLocked,
        restore_budget::RecoveryStateKind::ReopenPending => readiness::RecoveryMode::ReopenPending,
    };
    readiness::RecoverySnapshot {
        state,
        generation: projection.generation,
        fence: projection.fence,
        case_id: projection.case_id.clone(),
        lease_id: projection.lease_id.clone(),
        cold_restore_ever_started: projection.cold_restore_ever_started,
        all_mandatory_targets_verified: projection.all_mandatory_targets_verified,
        completed_case_stored: projection.completed_case_stored,
        final_receipt_fence_matches: projection.final_receipt_fence_matches,
        valid_recovery_ready_ack_generation: projection.valid_recovery_ready_ack_generation,
        privacy_and_unknown_barriers_clear: projection.privacy_and_unknown_barriers_clear,
    }
}

impl From<restore_budget::RecoveryProjection> for readiness::RecoverySnapshot {
    fn from(projection: restore_budget::RecoveryProjection) -> Self {
        recovery_projection_to_snapshot(&projection)
    }
}

fn validate_env_var_name(name: &str) -> Result<(), (u8, &'static str)> {
    if name.is_empty()
        || name.len() > MAX_ENV_VAR_NAME_LEN
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        || name.as_bytes()[0].is_ascii_digit()
    {
        return Err((readiness::EXIT_USAGE as u8, "DB_REF_ENV_NAME_INVALID"));
    }
    Ok(())
}

/// Reads the PostgreSQL DSN strictly from the environment variable named by `--db-ref-env`.
/// Never accepts a raw DSN directly in CLI argv and never echoes the DSN value.
pub fn resolve_dsn_from_env(env_var_name: &str) -> Result<String, (u8, &'static str)> {
    validate_env_var_name(env_var_name)?;
    let raw = std::env::var(env_var_name)
        .map_err(|_| (readiness::EXIT_UNAVAILABLE as u8, "DB_REF_ENV_MISSING"))?;
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return Err((readiness::EXIT_UNAVAILABLE as u8, "DB_REF_ENV_EMPTY"));
    }
    Ok(trimmed.to_owned())
}

/// Builds a TLS PostgreSQL connection pool from `--db-ref-env` and optional `--sslrootcert`.
/// Enforces `PgSslMode::VerifyFull` whenever `sslrootcert` is supplied.
pub async fn connect_pg_pool_from_env(
    env_var_name: &str,
    sslrootcert: Option<&Path>,
    max_connections: u32,
) -> Result<PgPool, (u8, &'static str)> {
    let dsn = resolve_dsn_from_env(env_var_name)?;
    let options = install::build_pg_connect_options(&dsn, sslrootcert)
        .map_err(|e| (e.exit_code(), e.code()))?;
    PgPoolOptions::new()
        .max_connections(max_connections.max(1))
        .acquire_timeout(Duration::from_secs(15))
        .connect_with(options)
        .await
        .map_err(|_| (readiness::EXIT_UNAVAILABLE as u8, "POSTGRES_CONNECT_FAILED"))
}

fn check_safe_path(path: &Path) -> Result<(), (u8, &'static str)> {
    if path.as_os_str().is_empty() {
        return Err((readiness::EXIT_USAGE as u8, "EMPTY_PATH"));
    }
    for comp in path.components() {
        if matches!(comp, Component::ParentDir) {
            return Err((readiness::EXIT_USAGE as u8, "PATH_TRAVERSAL_REJECTED"));
        }
    }
    Ok(())
}

fn read_regular_file(
    path: &Path,
    max_bytes: u64,
    err_exit: u8,
    err_code: &'static str,
) -> Result<Vec<u8>, (u8, &'static str)> {
    check_safe_path(path)?;
    let meta = fs::symlink_metadata(path).map_err(|_| (err_exit, err_code))?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() || meta.len() > max_bytes {
        return Err((err_exit, err_code));
    }
    fs::read(path).map_err(|_| (err_exit, err_code))
}

fn read_private_auth_fd_or_path(spec: &str) -> Result<Vec<u8>, (u8, &'static str)> {
    let parsed =
        config_native::FdOrPath::parse(spec).map_err(|e| (e.exit_code() as u8, e.code()))?;
    match parsed {
        config_native::FdOrPath::Fd(fd) => {
            if fd < 3 {
                return Err((readiness::EXIT_CONFIG as u8, "AUTH_FD_MUST_BE_PRIVATE"));
            }
            // SAFETY: `dup(2)` duplicates caller FD so dropping `File` never closes caller's FD.
            let dup_fd = unsafe { dup(fd as c_int) };
            if dup_fd < 0 {
                return Err((readiness::EXIT_UNAVAILABLE as u8, "AUTH_FD_UNAVAILABLE"));
            }
            let file = unsafe { File::from_raw_fd(dup_fd) };
            let mut buf = Vec::new();
            file.take((MAX_CLI_AUTH_BYTES + 1) as u64)
                .read_to_end(&mut buf)
                .map_err(|_| (readiness::EXIT_UNAVAILABLE as u8, "AUTH_FD_READ_FAILED"))?;
            if buf.len() > MAX_CLI_AUTH_BYTES {
                return Err((readiness::EXIT_USAGE as u8, "AUTH_FD_PAYLOAD_TOO_LARGE"));
            }
            Ok(buf)
        }
        config_native::FdOrPath::Path(path) => {
            check_safe_path(&path)?;
            let meta = fs::symlink_metadata(&path)
                .map_err(|_| (readiness::EXIT_UNAVAILABLE as u8, "AUTH_FILE_UNAVAILABLE"))?;
            if meta.file_type().is_symlink() || !meta.file_type().is_file() {
                return Err((readiness::EXIT_CONFIG as u8, "AUTH_FILE_NOT_REGULAR"));
            }
            if (meta.permissions().mode() & 0o077) != 0 {
                return Err((
                    readiness::EXIT_CONFIG as u8,
                    "AUTH_FILE_PERMISSIONS_TOO_OPEN",
                ));
            }
            if meta.len() > MAX_CLI_AUTH_BYTES as u64 {
                return Err((readiness::EXIT_USAGE as u8, "AUTH_FILE_TOO_LARGE"));
            }
            fs::read(&path)
                .map_err(|_| (readiness::EXIT_UNAVAILABLE as u8, "AUTH_FILE_READ_FAILED"))
        }
    }
}

fn current_utc_rfc3339() -> String {
    DateTime::<Utc>::from(SystemTime::now()).to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn current_unix_secs() -> Result<i64, (u8, &'static str)> {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| (readiness::EXIT_SOFTWARE as u8, "SYSTEM_CLOCK_INVALID"))?;
    i64::try_from(dur.as_secs())
        .map_err(|_| (readiness::EXIT_SOFTWARE as u8, "SYSTEM_CLOCK_OVERFLOW"))
}

fn read_release_manifest_meta(release_dir: &Path) -> Option<(String, u64)> {
    let manifest_path = release_dir.join("release.json");
    let bytes = read_regular_file(
        &manifest_path,
        MAX_CLI_AUX_FILE_BYTES,
        readiness::EXIT_CONFIG as u8,
        "RELEASE_MANIFEST_INVALID",
    )
    .ok()?;
    let val: Value = serde_json::from_slice(&bytes).ok()?;
    let obj = val.as_object()?;
    let release_id = obj.get("release_id")?.as_str()?.to_owned();
    let target = obj
        .get("migration_target")
        .or_else(|| obj.get("schema_version"))
        .and_then(|v| {
            v.as_u64()
                .or_else(|| v.as_str().and_then(|s| s.parse::<u64>().ok()))
        })?;
    Some((release_id, target))
}

/// CLI handler for `genezis-core artifact verify ... --release-root ABS_DIR`.
pub fn cli_artifact_verify_bundle(
    release_root: &Path,
    auth_path: &Path,
    trust_path: &Path,
) -> CliCommandOutput {
    let now_utc = current_utc_rfc3339();
    match artifacts::verify_release_bundle(release_root, auth_path, trust_path, &now_utc) {
        Ok(summary) => CliCommandOutput::ok_json(&summary)
            .unwrap_or_else(|(c, m)| CliCommandOutput::err(c, m)),
        Err(err) => CliCommandOutput::err(err.exit_code() as u8, err.code()),
    }
}

/// CLI handler for `genezis-core artifact compatibility`.
pub fn cli_artifact_compatibility(
    release_dir_or_manifest: &Path,
    current_schema: u64,
    from_release: Option<&str>,
) -> CliCommandOutput {
    if let Err((code, msg)) = check_safe_path(release_dir_or_manifest) {
        return CliCommandOutput::err(code, msg);
    }
    let manifest_path = if release_dir_or_manifest.join("release.json").is_file() {
        release_dir_or_manifest.join("release.json")
    } else {
        release_dir_or_manifest.to_path_buf()
    };
    match artifacts::check_release_compatibility(current_schema, &manifest_path, from_release) {
        Ok(report) => CliCommandOutput::ok_json(&report)
            .unwrap_or_else(|(c, m)| CliCommandOutput::err(c, m)),
        Err(err) => CliCommandOutput::err(err.exit_code() as u8, err.code()),
    }
}

/// CLI handler for `genezis-core config install`.
pub async fn cli_config_install(
    config_path: &Path,
    release_dir: &Path,
    auth_path: &Path,
    trust_path: &Path,
    permit_path: &Path,
    db_ref_env: &str,
    sslrootcert: Option<&Path>,
) -> CliCommandOutput {
    let permit_json = match read_regular_file(
        permit_path,
        MAX_CLI_AUX_FILE_BYTES,
        readiness::EXIT_CONFIG as u8,
        "PERMIT_FILE_UNAVAILABLE",
    ) {
        Ok(bytes) => bytes,
        Err((c, m)) => return CliCommandOutput::err(c, m),
    };
    let dsn = match resolve_dsn_from_env(db_ref_env) {
        Ok(d) => d,
        Err((c, m)) => return CliCommandOutput::err(c, m),
    };
    let params = install::InstallParams {
        config_path,
        release_dir,
        auth_path,
        trust_path,
        permit_json: &permit_json,
        postgres_dsn: &dsn,
        sslrootcert,
    };
    match install::execute_blank_db_install(params).await {
        Ok(outcome) => CliCommandOutput::ok_json(&outcome)
            .unwrap_or_else(|(c, m)| CliCommandOutput::err(c, m)),
        Err(err) => CliCommandOutput::err(err.exit_code(), err.code()),
    }
}

/// CLI handler for `genezis-core config read|status|propose|apply|activate`.
#[allow(clippy::too_many_arguments)]
pub async fn cli_config_native(
    op_verb: &str,
    socket: Option<&Path>,
    request_fd: &str,
    auth_fd: &str,
    out_fd: Option<&str>,
    db_ref_env: Option<&str>,
    sslrootcert: Option<&Path>,
    op_authority_store: Option<&Path>,
) -> CliCommandOutput {
    let op_matches = |actual: config_native::ConfigNativeOp| -> bool {
        match op_verb {
            "read" => actual == config_native::ConfigNativeOp::Read,
            "status" => matches!(
                actual,
                config_native::ConfigNativeOp::Status | config_native::ConfigNativeOp::Read
            ),
            "propose" => actual == config_native::ConfigNativeOp::Propose,
            "apply" => actual == config_native::ConfigNativeOp::Apply,
            "activate" => actual == config_native::ConfigNativeOp::Activate,
            _ => false,
        }
    };
    if !matches!(op_verb, "read" | "status" | "propose" | "apply" | "activate") {
        return CliCommandOutput::err(readiness::EXIT_USAGE as u8, "UNSUPPORTED_CONFIG_OP");
    }
    if let Some(store_path) = op_authority_store {
        if let Err((c, m)) = check_safe_path(store_path) {
            return CliCommandOutput::err(c, m);
        }
    }
    let request_source = match config_native::FdOrPath::parse(request_fd) {
        Ok(v) => v,
        Err(e) => return CliCommandOutput::err(e.exit_code() as u8, e.code()),
    };
    let auth_source = match config_native::FdOrPath::parse(auth_fd) {
        Ok(v) => v,
        Err(e) => return CliCommandOutput::err(e.exit_code() as u8, e.code()),
    };
    let out_target = match out_fd {
        Some(spec) => match config_native::FdOrPath::parse(spec) {
            Ok(v) => Some(v),
            Err(e) => return CliCommandOutput::err(e.exit_code() as u8, e.code()),
        },
        None => None,
    };
    let resolved_dsn = match db_ref_env {
        Some(env_name) => match resolve_dsn_from_env(env_name) {
            Ok(dsn) => Some(dsn),
            Err((c, m)) => return CliCommandOutput::err(c, m),
        },
        None => None,
    };
    if socket.is_none() && resolved_dsn.is_none() {
        return CliCommandOutput::err(
            readiness::EXIT_USAGE as u8,
            "CONFIG_SOCKET_OR_DB_REF_REQUIRED",
        );
    }
    if socket.is_none() && op_authority_store.is_none() {
        return CliCommandOutput::err(
            readiness::EXIT_UNAVAILABLE as u8,
            "OP_AUTHORITY_STORE_REQUIRED",
        );
    }

    let params = config_native::NativeClientParams {
        socket_path: socket,
        request_source: &request_source,
        auth_source: &auth_source,
        out_target: out_target.as_ref(),
        postgres_dsn: resolved_dsn.as_deref(),
        sslrootcert,
        op_authority_store_path: op_authority_store.map(Path::to_path_buf),
    };
    match config_native::execute_native_config_client(params).await {
        Ok(resp) => {
            if !op_matches(resp.op) {
                return CliCommandOutput::err(
                    readiness::EXIT_CONFIG as u8,
                    "CONFIG_OP_VERB_MISMATCH",
                );
            }
            if matches!(out_target, Some(config_native::FdOrPath::Fd(1))) {
                CliCommandOutput {
                    exit_code: readiness::EXIT_OK as u8,
                    stdout: String::new(),
                    stderr: String::new(),
                }
            } else {
                CliCommandOutput::ok_json(&resp)
                    .unwrap_or_else(|(c, m)| CliCommandOutput::err(c, m))
            }
        }
        Err(err) => CliCommandOutput::err(err.exit_code() as u8, err.code()),
    }
}

/// CLI handler for `genezis-core migrate plan|apply|status`.
#[allow(clippy::too_many_arguments)]
pub async fn cli_migrate(
    subcmd: &str,
    release_dir: &Path,
    db_ref_env: &str,
    auth_fd: Option<&str>,
    target_schema: Option<u64>,
    sslrootcert: Option<&Path>,
    op_authority_store: Option<&Path>,
) -> CliCommandOutput {
    if let Err((c, m)) = check_safe_path(release_dir) {
        return CliCommandOutput::err(c, m);
    }
    if !matches!(subcmd, "plan" | "apply" | "status") {
        return CliCommandOutput::err(readiness::EXIT_USAGE as u8, "UNSUPPORTED_MIGRATE_SUBCOMMAND");
    }
    if let Some(store_path) = op_authority_store {
        if let Err((c, m)) = check_safe_path(store_path) {
            return CliCommandOutput::err(c, m);
        }
    }

    let apply_inputs = if subcmd == "apply" {
        let Some(auth_spec) = auth_fd else {
            return CliCommandOutput::err(
                readiness::EXIT_CONFIG as u8,
                "MIGRATE_AUTH_FD_REQUIRED",
            );
        };
        let Some(store_path) = op_authority_store else {
            return CliCommandOutput::err(
                readiness::EXIT_CONFIG as u8,
                "OP_AUTHORITY_STORE_REQUIRED",
            );
        };
        let auth_bytes = match read_private_auth_fd_or_path(auth_spec) {
            Ok(b) => b,
            Err((c, m)) => return CliCommandOutput::err(c, m),
        };
        let auth = match migrate::parse_migrate_auth_json(&auth_bytes) {
            Ok(a) => a,
            Err(err) => return CliCommandOutput::err(err.exit_code(), err.code()),
        };
        Some((auth, store_path))
    } else {
        None
    };

    let meta = read_release_manifest_meta(release_dir);
    let target = match target_schema.or_else(|| meta.as_ref().map(|(_, t)| *t)) {
        Some(v) if v > 0 => v,
        _ => {
            return CliCommandOutput::err(
                readiness::EXIT_CONFIG as u8,
                "TARGET_SCHEMA_UNRESOLVED",
            );
        }
    };
    let release_id = meta
        .as_ref()
        .map(|(r, _)| r.clone())
        .unwrap_or_else(|| "release-local".to_owned());
    let migrations_dir = release_dir.join("migrations");

    let pool = match connect_pg_pool_from_env(db_ref_env, sslrootcert, 2).await {
        Ok(p) => p,
        Err((c, m)) => return CliCommandOutput::err(c, m),
    };

    let output = match subcmd {
        "plan" => match migrate::migrate_plan(&pool, &migrations_dir, target).await {
            Ok(report) => CliCommandOutput::ok_json(&report)
                .unwrap_or_else(|(c, m)| CliCommandOutput::err(c, m)),
            Err(err) => CliCommandOutput::err(err.exit_code(), err.code()),
        },
        "status" => match migrate::migrate_status(&pool, target).await {
            Ok(report) => CliCommandOutput::ok_json(&report)
                .unwrap_or_else(|(c, m)| CliCommandOutput::err(c, m)),
            Err(err) => CliCommandOutput::err(err.exit_code(), err.code()),
        },
        "apply" => {
            let Some((auth, store_path)) = apply_inputs else {
                pool.close().await;
                return CliCommandOutput::err(
                    readiness::EXIT_SOFTWARE as u8,
                    "MIGRATE_APPLY_INPUTS_MISSING",
                );
            };
            match migrate::migrate_apply(
                &pool,
                &auth,
                store_path,
                &migrations_dir,
                &release_id,
                target,
            )
            .await
            {
                Ok(report) => CliCommandOutput::ok_json(&report)
                    .unwrap_or_else(|(c, m)| CliCommandOutput::err(c, m)),
                Err(err) => CliCommandOutput::err(err.exit_code(), err.code()),
            }
        }
        _ => CliCommandOutput::err(readiness::EXIT_USAGE as u8, "UNSUPPORTED_MIGRATE_SUBCOMMAND"),
    };

    pool.close().await;
    output
}

/// Parameters for DEV-23 operational `genezis-core serve`.
pub struct CliServeParams<'a> {
    pub mode_str: &'a str,
    pub config_path: &'a Path,
    pub release_dir: &'a Path,
    pub authorization_path: &'a Path,
    pub release_trust_path: &'a Path,
    pub listen_addr: Option<&'a str>,
    pub db_ref_env: Option<&'a str>,
    pub sslrootcert: Option<&'a Path>,
    pub recovery_state_path: Option<&'a Path>,
    pub recovery_trust_path: Option<&'a Path>,
    pub op_authority_store_path: Option<&'a Path>,
    pub deployment_id: Option<&'a str>,
    pub functional_session_adapter: Option<&'a Path>,
    pub config_socket: Option<&'a Path>,
    pub bootstrap_secrets_dir: Option<&'a Path>,
    pub byob_custody_root: Option<&'a Path>,
}

async fn load_recovery_snapshot_from_db(pool: &PgPool) -> readiness::RecoverySnapshot {
    let row_res: Result<Option<(String, i64, i64, Option<String>, Option<String>, bool)>, _> =
        sqlx::query_as(
            "SELECT state::TEXT, generation, fence, case_id, lease_id, cold_restore_ever_started \
             FROM recovery_control WHERE singleton = TRUE",
        )
        .fetch_optional(pool)
        .await;

    let Ok(Some((state_str, gen_i64, fence_i64, case_id, lease_id, cold_started))) = row_res else {
        return readiness::RecoverySnapshot::unverified_fail_closed();
    };
    let (Ok(generation), Ok(fence)) = (u64::try_from(gen_i64), u64::try_from(fence_i64)) else {
        return readiness::RecoverySnapshot::unverified_fail_closed();
    };
    let state = match state_str.as_str() {
        "NORMAL" => readiness::RecoveryMode::Normal,
        "RESTORE_LOCKED" => readiness::RecoveryMode::RestoreLocked,
        "REOPEN_PENDING" => readiness::RecoveryMode::ReopenPending,
        _ => return readiness::RecoverySnapshot::unverified_fail_closed(),
    };

    if state == readiness::RecoveryMode::Normal
        && generation == 0
        && fence == 0
        && case_id.is_none()
        && lease_id.is_none()
        && !cold_started
    {
        readiness::RecoverySnapshot::genesis()
    } else {
        readiness::RecoverySnapshot {
            state,
            generation,
            fence,
            case_id,
            lease_id,
            cold_restore_ever_started: cold_started,
            all_mandatory_targets_verified: false,
            completed_case_stored: false,
            final_receipt_fence_matches: false,
            valid_recovery_ready_ack_generation: None,
            privacy_and_unknown_barriers_clear: false,
        }
    }
}

/// Authoritative B23-02 recovery state loader: strictly verifies `RecoveryControlStore`
/// against `--recovery-trust` via `restore_budget::verify_authoritative_recovery_state`.
/// Zero raw `RecoverySnapshot`/`RecoveryProjection` JSON fallback; fails closed on any
/// error or missing recovery trust file.
fn load_authoritative_recovery_snapshot(
    state_path: &Path,
    recovery_trust_path: Option<&Path>,
) -> readiness::RecoverySnapshot {
    let Some(trust_path) = recovery_trust_path else {
        return readiness::RecoverySnapshot::unverified_fail_closed();
    };
    match restore_budget::verify_authoritative_recovery_state(state_path, trust_path) {
        Ok(projection) => recovery_projection_to_snapshot(&projection),
        Err(_) => readiness::RecoverySnapshot::unverified_fail_closed(),
    }
}

#[derive(Clone)]
struct StartupReadBinding {
    authorization: std::path::PathBuf,
    trust: std::path::PathBuf,
    deployment: String,
    recovery_state: Option<std::path::PathBuf>,
    recovery_trust: Option<std::path::PathBuf>,
}

async fn probe_live_db_readiness(
    pool: &PgPool,
    expected_schema: u64,
    binding: &StartupReadBinding,
) -> Result<http_server::LiveDbReadinessObservation, ()> {
    let outcome = tokio::time::timeout(Duration::from_secs(2), async {
        let canonical = migrate::verify_startup_history(
            pool,
            &binding.authorization,
            &binding.trust,
            &binding.deployment,
        )
        .await
        .map_err(|_| ())?;
        let mig_status = migrate::migrate_status(pool, expected_schema)
            .await
            .map_err(|_| ())?;
        let db_now: i64 =
            sqlx::query_scalar::<_, i64>("SELECT EXTRACT(EPOCH FROM now())::BIGINT")
                .fetch_one(pool)
                .await
                .map_err(|_| ())?;
        let local_now = current_unix_secs().map_err(|_| ())?;
        let clock_skew_secs = local_now.saturating_sub(db_now);
        let db_cold_restore_ever_started: bool = if canonical {
            let path = binding.recovery_state.as_deref().ok_or(())?;
            // Canonical Phase0 has no recovery_control table. Only the existing
            // independently verified recovery store can supply this observation.
            let recovery =
                load_authoritative_recovery_snapshot(path, binding.recovery_trust.as_deref());
            if recovery.state != readiness::RecoveryMode::Normal {
                return Err(());
            }
            recovery.cold_restore_ever_started
        } else {
            sqlx::query_scalar::<_, bool>(
                "SELECT cold_restore_ever_started FROM recovery_control WHERE singleton = TRUE",
            )
            .fetch_optional(pool)
            .await
            .map_err(|_| ())?
            .unwrap_or(true)
        };
        Ok::<http_server::LiveDbReadinessObservation, ()>(http_server::LiveDbReadinessObservation {
            connected: true,
            schema_compatible: mig_status.compatible,
            clock_skew_secs,
            db_cold_restore_ever_started,
        })
    })
    .await;
    match outcome {
        Ok(inner) => inner,
        Err(_) => Err(()),
    }
}

enum DbProbeCmd {
    Check(mpsc::Sender<Result<http_server::LiveDbReadinessObservation, ()>>),
    Shutdown,
}

struct DbProbeWorker {
    tx: Arc<Mutex<mpsc::Sender<DbProbeCmd>>>,
    handle: Option<JoinHandle<()>>,
}

impl DbProbeWorker {
    fn spawn(
        rt: tokio::runtime::Runtime,
        pool: PgPool,
        expected_schema: u64,
        binding: StartupReadBinding,
    ) -> (Self, http_server::LiveDbProbe) {
        let (tx, rx) = mpsc::channel::<DbProbeCmd>();
        let tx_shared = Arc::new(Mutex::new(tx));
        let handle = thread::spawn(move || {
            while let Ok(cmd) = rx.recv() {
                match cmd {
                    DbProbeCmd::Check(reply_tx) => {
                        let obs =
                            rt.block_on(probe_live_db_readiness(&pool, expected_schema, &binding));
                        let _ = reply_tx.send(obs);
                    }
                    DbProbeCmd::Shutdown => break,
                }
            }
            rt.block_on(pool.close());
        });

        let tx_for_probe = Arc::clone(&tx_shared);
        let probe: http_server::LiveDbProbe = Arc::new(move || {
            let (reply_tx, reply_rx) = mpsc::channel();
            {
                let guard = tx_for_probe.lock().map_err(|_| ())?;
                guard.send(DbProbeCmd::Check(reply_tx)).map_err(|_| ())?;
            }
            reply_rx
                .recv_timeout(Duration::from_secs(3))
                .map_err(|_| ())?
        });

        (
            Self {
                tx: tx_shared,
                handle: Some(handle),
            },
            probe,
        )
    }

    fn shutdown(&mut self) {
        if let Some(handle) = self.handle.take() {
            if let Ok(guard) = self.tx.lock() {
                let _ = guard.send(DbProbeCmd::Shutdown);
            }
            let _ = handle.join();
        }
    }
}

impl Drop for DbProbeWorker {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Ordered synchronous CLI handler for DEV-23 `genezis-core serve`.
/// Runs outside any outer Tokio runtime so `http_server::BoundHttpServer` owns its
/// runtime cleanly, live DB readiness probing runs on a dedicated probe worker thread,
/// and optional `--config-socket` runs on its own thread with `OpEntry` gating.
pub fn cli_serve(params: CliServeParams<'_>) -> CliCommandOutput {
    let Some(mode) = readiness::ProcessMode::parse_cli(params.mode_str) else {
        return CliCommandOutput::err(readiness::EXIT_USAGE as u8, "INVALID_PROCESS_MODE");
    };

    if let Some(p) = params.recovery_state_path {
        if let Err((c, m)) = check_safe_path(p) {
            return CliCommandOutput::err(c, m);
        }
    }
    if let Some(p) = params.recovery_trust_path {
        if let Err((c, m)) = check_safe_path(p) {
            return CliCommandOutput::err(c, m);
        }
    }
    if let Some(p) = params.op_authority_store_path {
        if let Err((c, m)) = check_safe_path(p) {
            return CliCommandOutput::err(c, m);
        }
    }
    if let Some(p) = params.bootstrap_secrets_dir {
        if let Err((c, m)) = check_safe_path(p) {
            return CliCommandOutput::err(c, m);
        }
    }
    if let Some(p) = params.byob_custody_root {
        if let Err((c, m)) = check_safe_path(p) {
            return CliCommandOutput::err(c, m);
        }
    }

    // Step 1: Parse and validate StaticConfig.
    let cfg_bytes = match read_regular_file(
        params.config_path,
        crate::config::MAX_CONFIG_BYTES as u64,
        readiness::EXIT_CONFIG as u8,
        "CONFIG_INVALID",
    ) {
        Ok(b) => b,
        Err((c, m)) => return CliCommandOutput::err(c, m),
    };
    let static_config = match crate::config::from_bytes(&cfg_bytes) {
        Ok(cfg) => cfg,
        Err(_) => return CliCommandOutput::err(readiness::EXIT_CONFIG as u8, "CONFIG_INVALID"),
    };

    let browser_http_config = match http_server::BrowserHttpConfig::from_server_environment(&static_config) {
        Ok(config) => config,
        Err(code) => return CliCommandOutput::err(readiness::EXIT_CONFIG as u8, code),
    };

    // Step 2: Match process mode; synthetic retains the DEV-23 effects ban.
    // Pilot uses only the validated server configuration flag.
    if static_config.assert_process_mode(params.mode_str).is_err() {
        return CliCommandOutput::err(readiness::EXIT_CONFIG as u8, "PROCESS_MODE_MISMATCH");
    }
    if static_config.environment() == "synthetic" && static_config.external_effects_enabled() {
        return CliCommandOutput::err(
            readiness::EXIT_CONFIG as u8,
            "EXTERNAL_EFFECTS_FORBIDDEN_IN_DEV23",
        );
    }

    // Step 3: Verify release bundle (SHA-256 digests + Ed25519 ReleaseAuthorization + trust).
    let release_dir = if params.release_dir.is_file()
        && params.release_dir.file_name().and_then(|n| n.to_str()) == Some("release.json")
    {
        params.release_dir.parent().unwrap_or(params.release_dir)
    } else {
        params.release_dir
    };
    let now_utc = current_utc_rfc3339();
    let verified_bundle = match artifacts::verify_release_bundle(
        release_dir,
        params.authorization_path,
        params.release_trust_path,
        &now_utc,
    ) {
        Ok(v) => v,
        Err(err) => return CliCommandOutput::err(err.exit_code() as u8, err.code()),
    };

    let expected_deployment_id = match params.deployment_id {
        Some(dep) => {
            if dep != static_config.deployment_id().as_str()
                || dep != verified_bundle.deployment_id
            {
                return CliCommandOutput::err(
                    readiness::EXIT_CONFIG as u8,
                    "DEPLOYMENT_ID_MISMATCH",
                );
            }
            dep.to_owned()
        }
        None => verified_bundle.deployment_id.clone(),
    };

    // Step 4: Parse listen address (loopback-only enforced by BoundHttpServer::bind).
    let listen_str = params.listen_addr.unwrap_or_else(|| {
        if mode == readiness::ProcessMode::Worker {
            static_config.health_bind()
        } else {
            static_config.ingress_bind()
        }
    });
    let listen_addr: SocketAddr = match listen_str.parse() {
        Ok(addr) => addr,
        Err(_) => return CliCommandOutput::err(readiness::EXIT_USAGE as u8, "INVALID_LISTEN_ADDR"),
    };

    // Step 5: Load optional synthetic session adapter token file.
    let session_adapter = match params.functional_session_adapter {
        Some(path) => match http_server::FunctionalSessionAdapter::load_from_file(path) {
            Ok(a) => Some(a),
            Err(err) => return CliCommandOutput::err(err.exit_code() as u8, err.code()),
        },
        None => None,
    };

    // Steps 6-9: Resolve DB ref, connect TLS PostgreSQL, verify schema compatibility,
    // DB clock skew <= 2s, active_config (never auto-activating PENDING_RESTART),
    // and authoritative initial recovery snapshot.
    let db_env_name = match params.db_ref_env {
        Some(name) => name,
        None => {
            return CliCommandOutput::err(
                readiness::EXIT_UNAVAILABLE as u8,
                "DB_REF_ENV_REQUIRED",
            );
        }
    };

    let init_rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(_) => {
            return CliCommandOutput::err(readiness::EXIT_SOFTWARE as u8, "RUNTIME_INIT_FAILED");
        }
    };

    let startup_binding = StartupReadBinding {
        authorization: params.authorization_path.to_owned(),
        trust: params.release_trust_path.to_owned(),
        deployment: expected_deployment_id.clone(),
        recovery_state: params.recovery_state_path.map(Path::to_owned),
        recovery_trust: params.recovery_trust_path.map(Path::to_owned),
    };
    let startup_res = init_rt.block_on(async {
        let pool = connect_pg_pool_from_env(db_env_name, params.sslrootcert, 2).await?;

        let canonical = migrate::verify_startup_history(
            &pool,
            params.authorization_path,
            params.release_trust_path,
            &expected_deployment_id,
        )
        .await
        .map_err(|e| (e.exit_code(), e.code()))?;
        let mig_status = migrate::migrate_status(&pool, verified_bundle.migration_target)
            .await
            .map_err(|e| (e.exit_code(), e.code()))?;

        let db_now: i64 =
            sqlx::query_scalar::<_, i64>("SELECT EXTRACT(EPOCH FROM now())::BIGINT")
                .fetch_one(&pool)
                .await
                .map_err(|_| (readiness::EXIT_UNAVAILABLE as u8, "DB_CLOCK_QUERY_FAILED"))?;
        let local_now = current_unix_secs()?;
        let db_clock_skew_secs = local_now.saturating_sub(db_now);

        // Load active_config strictly without auto-activating PENDING_RESTART.
        let startup_cfg = config_native::load_active_config_for_startup(&pool)
            .await
            .map_err(|e| (e.exit_code() as u8, e.code()))?;
        if canonical {
            let raw: serde_json::Value = serde_json::from_slice(&cfg_bytes)
                .map_err(|_| (readiness::EXIT_CONFIG as u8, "CONFIG_INVALID"))?;
            let (_, digest) = config_native::canonicalize_config_json(&raw)
                .map_err(|_| (readiness::EXIT_CONFIG as u8, "CONFIG_INVALID"))?;
            if digest != startup_cfg.active_digest
                || !config_native::active_config_version_matches(
                    static_config.config_version(), startup_cfg.active_version,
                ).map_err(|e| (e.exit_code() as u8, e.code()))?
            {
                return Err((
                    readiness::EXIT_CONFIG as u8,
                    "ACTIVE_CONFIG_STARTUP_BINDING_DRIFT",
                ));
            }
        }
        if startup_cfg.pending_auto_activated {
            return Err((
                readiness::EXIT_SOFTWARE as u8,
                "PENDING_CONFIG_AUTO_ACTIVATED",
            ));
        }

        let recovery = match params.recovery_state_path {
            Some(path) => load_authoritative_recovery_snapshot(path, params.recovery_trust_path),
            None => load_recovery_snapshot_from_db(&pool).await,
        };

        Ok::<(PgPool, bool, i64, readiness::RecoverySnapshot), (u8, &'static str)>((
            pool,
            mig_status.compatible,
            db_clock_skew_secs,
            recovery,
        ))
    });

    let (probe_pool, schema_compatible, db_clock_skew_secs, recovery) = match startup_res {
        Ok(tuple) => tuple,
        Err((c, m)) => {
            drop(init_rt);
            return CliCommandOutput::err(c, m);
        }
    };

    // Spawn dedicated live DB probe worker owning `init_rt` + `probe_pool` so
    // dynamic readiness evaluations work safely from both HTTP/worker OS threads
    // and async `--config-socket` `OpEntry` gates without nested Tokio `block_on`.
    let (mut db_probe_worker, live_db_probe) = DbProbeWorker::spawn(
        init_rt,
        probe_pool,
        verified_bundle.migration_target,
        startup_binding,
    );

    // Step 10: Build unified LiveReadinessState with authoritative recovery trust,
    // OP authority store, deployment ID, and live DB probe; evaluate ProductStartup.
    let inputs = readiness::ReadinessInputs {
        config_valid: true,
        cli_mode_matches_config: true,
        release_verified: true,
        secrets_resolved: true,
        db_connected: true,
        schema_compatible,
        db_clock_skew_secs,
        draining: false,
        recovery,
        external_effects_enabled: static_config.external_effects_enabled(),
    };

    let shutdown = Arc::new(readiness::ShutdownCoordinator::new());
    let live_state = Arc::new(
        http_server::LiveReadinessState::new(
            mode,
            Arc::new(RwLock::new(inputs)),
            shutdown,
            session_adapter,
            params.recovery_state_path.map(Path::to_path_buf),
        )
        .with_browser_config(browser_http_config.clone())
        .with_authoritative_sources(
            params.recovery_trust_path.map(Path::to_path_buf),
            params.op_authority_store_path.map(Path::to_path_buf),
            Some(expected_deployment_id.clone()),
            Some(live_db_probe),
        ),
    );
    let startup_verdict = live_state.evaluate(readiness::AdmissionSurface::ProductStartup);

    // Step 10b: Construct optional B23-04 BootstrapAdmission, durable WorkerAdmission,
    // and DEV-25 BrowserSessionService runtimes.
    let bootstrap_service = match params.bootstrap_secrets_dir {
        Some(secrets_dir) => {
            let cfg = bootstrap_bridge::BootstrapRuntimeConfig {
                db_dsn_env: db_env_name.to_owned(),
                sslrootcert: params.sslrootcert.map(Path::to_path_buf),
                secrets_dir: secrets_dir.to_path_buf(),
                deployment_id: expected_deployment_id.clone(),
            };
            match bootstrap_bridge::CoreBootstrapService::new(cfg) {
                Ok(svc) => Some(Arc::new(svc)),
                Err(err) => {
                    drop(live_state);
                    db_probe_worker.shutdown();
                    return CliCommandOutput::err(readiness::EXIT_CONFIG as u8, err.code());
                }
            }
        }
        None => None,
    };
    let browser_service = match params.bootstrap_secrets_dir {
        Some(secrets_dir) => {
            let cfg = browser_session::BrowserSessionRuntimeConfig {
                db_dsn_env: db_env_name.to_owned(),
                sslrootcert: params.sslrootcert.map(Path::to_path_buf),
                secrets_dir: secrets_dir.to_path_buf(),
                deployment_id: expected_deployment_id,
                allow_synthetic_host_secrets: live_state.session_adapter.is_some()
                    && static_config.value("environment").and_then(Value::as_str)
                        == Some("synthetic"),
            };
            match browser_session::BrowserSessionService::new(cfg)
                .map(|svc| svc.with_static_config(&static_config))
                .and_then(|svc| svc.with_bootstrap_runtime(&static_config))
                .map(|svc| svc.with_bootstrap_readiness(live_state.clone()))
                .and_then(|svc| {
                    if static_config.environment() == "pilot" {
                        let root = params.byob_custody_root.ok_or(
                            browser_session::BrowserSessionError::Unavailable(
                                "BYOB_CUSTODY_ROOT_REQUIRED",
                            ),
                        )?;
                        svc.with_live_management(
                            root,
                            browser_http_config.telegram_api.clone(),
                        )
                    } else {
                        Ok(svc)
                    }
                })
            {
                Ok(svc) => Some(Arc::new(svc)),
                Err(err) => {
                    drop(live_state);
                    db_probe_worker.shutdown();
                    return CliCommandOutput::err(readiness::EXIT_CONFIG as u8, err.code());
                }
            }
        }
        None => None,
    };
    let worker_service = match (params.bootstrap_secrets_dir, params.byob_custody_root) {
        (Some(secrets_dir), Some(custody_root)) => {
            let cfg = worker_bridge::DurableWorkerRuntimeConfig {
                db_dsn_env: db_env_name.to_owned(),
                sslrootcert: params.sslrootcert.map(Path::to_path_buf),
                secrets_dir: secrets_dir.to_path_buf(),
                byob_custody_root: custody_root.to_path_buf(),
            };
            let environment = static_config.environment();
            let database_ref = browser_service
                .as_ref()
                .map(|svc| svc.database_ref())
                .or_else(|| static_config.value("database_ref").and_then(Value::as_str))
                .unwrap_or(if environment == "pilot" {
                    "file:///database_dsn?version=1"
                } else {
                    "file:///database?version=1"
                });
            let service = worker_bridge::DurableWorkerService::new_with_profile(
                cfg,
                environment,
                static_config.external_effects_enabled(),
                browser_http_config.telegram_api.clone(),
            )
            .and_then(|svc| svc.with_database_ref(database_ref))
            .and_then(|svc| {
                if environment == "pilot" {
                    let ports = browser_service.clone().ok_or(
                        worker_bridge::WorkerBridgeError::Unavailable(
                            "PILOT_AUTH_PORT_UNAVAILABLE",
                        ),
                    )?;
                    svc.with_pilot_ports(ports)
                } else {
                    Ok(svc)
                }
            });
            match service {
                Ok(svc) => Some(Arc::new(svc)),
                Err(err) => {
                    drop(live_state);
                    db_probe_worker.shutdown();
                    let exit_code = match err {
                        worker_bridge::WorkerBridgeError::Unavailable(_) => {
                            readiness::EXIT_UNAVAILABLE as u8
                        }
                        worker_bridge::WorkerBridgeError::InvalidRequest(_)
                        | worker_bridge::WorkerBridgeError::Unauthenticated(_)
                        | worker_bridge::WorkerBridgeError::Forbidden(_)
                        | worker_bridge::WorkerBridgeError::Conflict(_) => {
                            readiness::EXIT_CONFIG as u8
                        }
                    };
                    return CliCommandOutput::err(exit_code, err.code());
                }
            }
        }
        _ => None,
    };

    // Step 11: Optional service-owned 0600 Unix config socket on dedicated OS thread
    // enforcing both DEV-21 `OpAuthorityStore` and `AdmissionSurface::OpEntry`.
    let config_socket_shutdown = Arc::new(AtomicBool::new(false));
    let config_socket_thread = if let Some(sock_path) = params.config_socket {
        let cfg_rt = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(rt) => rt,
            Err(_) => {
                drop(live_state);
                db_probe_worker.shutdown();
                return CliCommandOutput::err(
                    readiness::EXIT_SOFTWARE as u8,
                    "RUNTIME_INIT_FAILED",
                );
            }
        };
        let cfg_pool = match cfg_rt.block_on(connect_pg_pool_from_env(
            db_env_name,
            params.sslrootcert,
            2,
        )) {
            Ok(p) => p,
            Err((c, m)) => {
                drop(cfg_rt);
                drop(live_state);
                db_probe_worker.shutdown();
                return CliCommandOutput::err(c, m);
            }
        };
        let listener = match config_native::bind_config_socket(sock_path) {
            Ok(l) => l,
            Err(err) => {
                cfg_rt.block_on(cfg_pool.close());
                drop(cfg_rt);
                drop(live_state);
                db_probe_worker.shutdown();
                return CliCommandOutput::err(err.exit_code() as u8, err.code());
            }
        };
        let sock_owned = sock_path.to_path_buf();
        let shutdown_flag = Arc::clone(&config_socket_shutdown);
        let op_store_owned = params.op_authority_store_path.map(Path::to_path_buf);
        let op_entry_state = Arc::clone(&live_state);
        let op_entry_gate: config_native::OpEntryGate =
            Arc::new(move || op_entry_state.evaluate(readiness::AdmissionSurface::OpEntry));
        let handle = thread::spawn(move || {
            let _ = cfg_rt.block_on(config_native::serve_bound_config_socket_with_gates(
                listener,
                cfg_pool.clone(),
                shutdown_flag,
                op_store_owned,
                Some(op_entry_gate),
            ));
            let _ = fs::remove_file(&sock_owned);
            cfg_rt.block_on(cfg_pool.close());
        });
        Some(handle)
    } else {
        None
    };

    // Step 12: Install SIGTERM/SIGINT handlers and run HTTP/worker server.
    let serve_cfg = http_server::ServeRuntimeConfig::new(
        listen_addr,
        mode,
        release_dir.to_path_buf(),
        Arc::clone(&live_state),
    )
    .with_b23_04_services(bootstrap_service, worker_service)
    .with_dev25_browser_service(browser_service);

    let serve_res = http_server::run_serve(serve_cfg);

    config_socket_shutdown.store(true, Ordering::SeqCst);
    if let Some(handle) = config_socket_thread {
        let _ = handle.join();
    }
    drop(live_state);
    db_probe_worker.shutdown();

    match serve_res {
        Ok(outcome) => {
            let payload = json!({
                "exit_code": outcome.exit_code,
                "bound_addr": outcome.bound_addr,
                "mode": outcome.mode.as_str(),
                "requests_handled": outcome.requests_handled,
                "worker_heartbeats": outcome.worker_heartbeats,
                "external_effects_enabled": outcome.external_effects_enabled,
                "unknown_effects_preserved": outcome.unknown_effects_preserved,
                "startup_readiness": startup_verdict,
            });
            CliCommandOutput::json_with_exit(outcome.exit_code as u8, &payload)
                .unwrap_or_else(|(c, m)| CliCommandOutput::err(c, m))
        }
        Err(err) => CliCommandOutput::err(err.exit_code() as u8, err.code()),
    }
}

/// CLI handler for `genezis-core release switch`.
#[allow(clippy::too_many_arguments)]
pub fn cli_release_switch(
    action: &str,
    releases_root: &Path,
    pointer_path: &Path,
    journal_path: &Path,
    lock_path: &Path,
    target_release: &str,
    current_schema: u64,
    auth_fd: &str,
    trust_override: Option<&Path>,
    operation_id: Option<&str>,
    simulate_crash: bool,
    op_authority_store: Option<&Path>,
) -> CliCommandOutput {
    let Some(store_path) = op_authority_store else {
        return CliCommandOutput::err(
            readiness::EXIT_CONFIG as u8,
            "OP_AUTHORITY_STORE_REQUIRED",
        );
    };
    if let Err((c, m)) = check_safe_path(store_path) {
        return CliCommandOutput::err(c, m);
    }

    let mut auth = match release_controller::load_auth_from_fd_or_path(auth_fd) {
        Ok(a) => a,
        Err(err) => return CliCommandOutput::err(err.exit_code() as u8, err.code()),
    };
    if let Some(op_id) = operation_id {
        if let Some(existing) = auth.operation_id.as_deref() {
            if existing != op_id {
                return CliCommandOutput::err(
                    readiness::EXIT_CONFIG as u8,
                    "OPERATION_ID_MISMATCH",
                );
            }
        } else {
            auth.operation_id = Some(op_id.to_owned());
        }
    }

    match action {
        "prepare" => match release_controller::prepare_release_switch(
            releases_root,
            pointer_path,
            journal_path,
            lock_path,
            store_path,
            target_release,
            current_schema,
            &auth,
            trust_override,
        ) {
            Ok(report) => CliCommandOutput::ok_json(&report)
                .unwrap_or_else(|(c, m)| CliCommandOutput::err(c, m)),
            Err(err) => CliCommandOutput::err(err.exit_code() as u8, err.code()),
        },
        "execute" => {
            let res = if simulate_crash {
                release_controller::execute_release_switch_simulate_post_intent_crash(
                    releases_root,
                    pointer_path,
                    journal_path,
                    lock_path,
                    store_path,
                    target_release,
                    current_schema,
                    &auth,
                    trust_override,
                )
            } else {
                release_controller::execute_release_switch(
                    releases_root,
                    pointer_path,
                    journal_path,
                    lock_path,
                    store_path,
                    target_release,
                    current_schema,
                    &auth,
                    trust_override,
                )
            };
            match res {
                Ok(report) => CliCommandOutput::ok_json(&report)
                    .unwrap_or_else(|(c, m)| CliCommandOutput::err(c, m)),
                Err(err) => CliCommandOutput::err(err.exit_code() as u8, err.code()),
            }
        }
        _ => CliCommandOutput::err(readiness::EXIT_USAGE as u8, "UNSUPPORTED_RELEASE_ACTION"),
    }
}

/// CLI handler for `genezis-core release status`.
pub fn cli_release_status(
    journal_path: &Path,
    pointer_path: &Path,
    lock_path: &Path,
) -> CliCommandOutput {
    match release_controller::release_controller_status(journal_path, pointer_path, lock_path) {
        Ok(report) => CliCommandOutput::ok_json(&report)
            .unwrap_or_else(|(c, m)| CliCommandOutput::err(c, m)),
        Err(err) => CliCommandOutput::err(err.exit_code() as u8, err.code()),
    }
}

fn infer_storage_root(
    ext_control: Option<&Path>,
    snapshot: Option<&Path>,
    store_root: Option<&str>,
) -> Option<PathBuf> {
    if let Some(p) = ext_control {
        if p.is_dir() {
            return Some(p.to_path_buf());
        }
        if let Some(parent) = p.parent() {
            if parent.file_name().and_then(|n| n.to_str()) == Some("control") {
                if let Some(root) = parent.parent() {
                    return Some(root.to_path_buf());
                }
            }
            return Some(parent.to_path_buf());
        }
    }
    if let Some(p) = snapshot {
        if let Some(parent) = p.parent() {
            if parent.file_name().and_then(|n| n.to_str()) == Some("snapshots") {
                if let Some(root) = parent.parent() {
                    return Some(root.to_path_buf());
                }
            }
            return Some(parent.to_path_buf());
        }
    }
    store_root.map(PathBuf::from)
}

fn authorize_cold_recovery_operation(
    recovery_auth_fd: Option<&str>,
    recovery_trust_path: &Path,
    expected_operation: &str,
    expected_deployment_id: Option<&str>,
    expected_target_binding: Option<&str>,
    now_ts: i64,
) -> Result<
    (
        authority_port::VerifiedRecoveryAuth,
        restore_budget::RecoveryAuthorityKind,
    ),
    (u8, &'static str),
> {
    let Some(auth_spec) = recovery_auth_fd else {
        return Err((readiness::EXIT_CONFIG as u8, "RECOVERY_AUTH_DENIED"));
    };
    let auth_bytes = read_private_auth_fd_or_path(auth_spec)
        .map_err(|_| (readiness::EXIT_CONFIG as u8, "RECOVERY_AUTH_DENIED"))?;
    let verified = authority_port::verify_recovery_operation_auth(
        &auth_bytes,
        recovery_trust_path,
        expected_operation,
        expected_deployment_id,
        expected_target_binding,
        now_ts,
    )
    .map_err(|_| (readiness::EXIT_CONFIG as u8, "RECOVERY_AUTH_DENIED"))?;
    Ok((
        verified,
        restore_budget::RecoveryAuthorityKind::ColdRestoreController,
    ))
}

/// CLI handler for `genezis-core recovery restore|reopen|status`.
///
/// B23-02 & B23-03:
/// - Requires independent `--recovery-trust <ABS_FILE>` for all subcommands.
/// - `status` verifies authoritative `RecoveryControlStore` via
///   `restore_budget::verify_authoritative_recovery_state` (zero unverified projection).
/// - `restore` and `reopen` require signed Ed25519 Cold Recovery control-plane
///   authorization via `--recovery-auth-fd` verified against `--recovery-trust`
///   at OS UTC time (zero hardcoded self-grant; Installation/Tenant/OP tokens rejected).
#[allow(clippy::too_many_arguments)]
pub fn cli_recovery(
    subcmd: &str,
    state_path: &Path,
    snapshot_path: Option<&Path>,
    ack_path: Option<&Path>,
    ext_control_path: Option<&Path>,
    recovery_trust_path: Option<&Path>,
    recovery_auth_fd: Option<&str>,
    deployment_id: Option<&str>,
    reset_to_genesis: bool,
) -> CliCommandOutput {
    if let Err((c, m)) = check_safe_path(state_path) {
        return CliCommandOutput::err(c, m);
    }
    if !matches!(subcmd, "restore" | "reopen" | "status") {
        return CliCommandOutput::err(readiness::EXIT_USAGE as u8, "UNSUPPORTED_RECOVERY_SUBCOMMAND");
    }

    if reset_to_genesis {
        if let Ok(mut store) = restore_budget::RecoveryControlStore::load(state_path) {
            let _ = store.attempt_reset_to_genesis();
        }
        return CliCommandOutput::err(readiness::EXIT_CONFIG as u8, "GENESIS_RESET_FORBIDDEN");
    }

    let Some(trust_path) = recovery_trust_path else {
        return CliCommandOutput::err(readiness::EXIT_CONFIG as u8, "RECOVERY_TRUST_REQUIRED");
    };
    if let Err((c, m)) = check_safe_path(trust_path) {
        return CliCommandOutput::err(c, m);
    }
    let trust_registry = match authority_port::load_cold_recovery_trust(trust_path) {
        Ok(reg) => reg,
        Err(_) => {
            return CliCommandOutput::err(readiness::EXIT_CONFIG as u8, "RECOVERY_TRUST_REQUIRED");
        }
    };
    if let Some(expected_dep) = deployment_id {
        if trust_registry.deployment_id != expected_dep {
            return CliCommandOutput::err(readiness::EXIT_CONFIG as u8, "RECOVERY_AUTH_DENIED");
        }
    }

    let now_ts = match current_unix_secs() {
        Ok(ts) => ts,
        Err((c, m)) => return CliCommandOutput::err(c, m),
    };

    match subcmd {
        "status" => {
            let projection =
                match restore_budget::verify_authoritative_recovery_state(state_path, trust_path) {
                    Ok(p) => p,
                    Err(_) => {
                        return CliCommandOutput::err(
                            readiness::EXIT_CONFIG as u8,
                            "RECOVERY_STATE_UNVERIFIED",
                        );
                    }
                };
            let store = match restore_budget::RecoveryControlStore::load(state_path) {
                Ok(s) => s,
                Err(_) => {
                    return CliCommandOutput::err(
                        readiness::EXIT_CONFIG as u8,
                        "RECOVERY_STATE_UNVERIFIED",
                    );
                }
            };
            let snapshot: readiness::RecoverySnapshot = projection.clone().into();
            let invariants = store.inspect_restored_invariants();
            let payload = json!({
                "projection": projection,
                "snapshot": snapshot,
                "invariants": invariants,
            });
            CliCommandOutput::ok_json(&payload)
                .unwrap_or_else(|(c, m)| CliCommandOutput::err(c, m))
        }
        "restore" => {
            let Some(snap_path) = snapshot_path else {
                return CliCommandOutput::err(readiness::EXIT_USAGE as u8, "SNAPSHOT_REQUIRED");
            };
            if let Err((c, m)) = check_safe_path(snap_path) {
                return CliCommandOutput::err(c, m);
            }
            let Some(snapshot_id) = snap_path.file_stem().and_then(|s| s.to_str()) else {
                return CliCommandOutput::err(readiness::EXIT_USAGE as u8, "SNAPSHOT_ID_INVALID");
            };
            let (verified_auth, authority_kind) = match authorize_cold_recovery_operation(
                recovery_auth_fd,
                trust_path,
                "restore",
                deployment_id,
                Some(snapshot_id),
                now_ts,
            ) {
                Ok(v) => v,
                Err((c, m)) => return CliCommandOutput::err(c, m),
            };
            let mut store = match restore_budget::RecoveryControlStore::load(state_path) {
                Ok(s) => s,
                Err(err) => {
                    return CliCommandOutput::err(err.exit_code() as u8, "RECOVERY_STATE_INVALID");
                }
            };
            let Some(storage_root) = infer_storage_root(
                ext_control_path,
                Some(snap_path),
                store.privacy_storage_root.as_deref(),
            ) else {
                return CliCommandOutput::err(
                    readiness::EXIT_CONFIG as u8,
                    "STORAGE_ROOT_UNRESOLVED",
                );
            };
            match store.execute_postcold_restore(
                &storage_root,
                snapshot_id,
                &verified_auth.case_id,
                &verified_auth.lease_id,
                authority_kind,
                Some(trust_registry.public_key_b64.clone()),
                now_ts,
            ) {
                Ok(val) => {
                    if let Err(err) = store.save(state_path) {
                        return CliCommandOutput::err(
                            err.exit_code() as u8,
                            "RECOVERY_STATE_SAVE_FAILED",
                        );
                    }
                    CliCommandOutput::ok_json(&val)
                        .unwrap_or_else(|(c, m)| CliCommandOutput::err(c, m))
                }
                Err(err) => {
                    let _ = store.save(state_path);
                    CliCommandOutput::err(err.exit_code() as u8, "POSTCOLD_RESTORE_FAILED")
                }
            }
        }
        "reopen" => {
            let (verified_auth, authority_kind) = match authorize_cold_recovery_operation(
                recovery_auth_fd,
                trust_path,
                "reopen",
                deployment_id,
                None,
                now_ts,
            ) {
                Ok(v) => v,
                Err((c, m)) => return CliCommandOutput::err(c, m),
            };
            let mut store = match restore_budget::RecoveryControlStore::load(state_path) {
                Ok(s) => s,
                Err(err) => {
                    return CliCommandOutput::err(err.exit_code() as u8, "RECOVERY_STATE_INVALID");
                }
            };
            if store.case_id.as_deref() != Some(verified_auth.case_id.as_str())
                || store.lease_id.as_deref() != Some(verified_auth.lease_id.as_str())
            {
                return CliCommandOutput::err(readiness::EXIT_CONFIG as u8, "RECOVERY_AUTH_DENIED");
            }
            let target_matches = store
                .target_set_sha256
                .as_deref()
                .is_some_and(|sha| verified_auth.target_binding == sha)
                || store
                    .active_snapshot_id
                    .as_deref()
                    .is_some_and(|snap| verified_auth.target_binding == snap);
            if !target_matches {
                return CliCommandOutput::err(readiness::EXIT_CONFIG as u8, "RECOVERY_AUTH_DENIED");
            }
            let Some(storage_root) = infer_storage_root(
                ext_control_path,
                snapshot_path,
                store.privacy_storage_root.as_deref(),
            ) else {
                return CliCommandOutput::err(
                    readiness::EXIT_CONFIG as u8,
                    "STORAGE_ROOT_UNRESOLVED",
                );
            };
            // Always pin ACK public key strictly to the independent `--recovery-trust` file.
            store.pinned_ack_public_key_b64 = Some(trust_registry.public_key_b64.clone());
            let res = if let Some(ack_file) = ack_path {
                let ack_bytes = match read_regular_file(
                    ack_file,
                    MAX_CLI_AUX_FILE_BYTES,
                    readiness::EXIT_CONFIG as u8,
                    "RECOVERY_ACK_UNREADABLE",
                ) {
                    Ok(b) => b,
                    Err((c, m)) => return CliCommandOutput::err(c, m),
                };
                let ack: restore_budget::SignedRecoveryReadyAck =
                    match serde_json::from_slice(&ack_bytes) {
                        Ok(a) => a,
                        Err(_) => {
                            return CliCommandOutput::err(
                                readiness::EXIT_CONFIG as u8,
                                "RECOVERY_ACK_JSON_INVALID",
                            );
                        }
                    };
                store.complete_postcold_reopen(
                    &storage_root,
                    ack,
                    authority_kind,
                    None,
                    now_ts,
                )
            } else {
                store.advance_to_reopen_pending(&storage_root, None, now_ts)
            };

            match res {
                Ok(val) => {
                    if let Err(err) = store.save(state_path) {
                        return CliCommandOutput::err(
                            err.exit_code() as u8,
                            "RECOVERY_STATE_SAVE_FAILED",
                        );
                    }
                    CliCommandOutput::ok_json(&val)
                        .unwrap_or_else(|(c, m)| CliCommandOutput::err(c, m))
                }
                Err(err) => {
                    let _ = store.save(state_path);
                    CliCommandOutput::err(err.exit_code() as u8, "POSTCOLD_REOPEN_DENIED")
                }
            }
        }
        _ => CliCommandOutput::err(readiness::EXIT_USAGE as u8, "UNSUPPORTED_RECOVERY_SUBCOMMAND"),
    }
}

/// CLI handler for `genezis-core ops budget --input ABS_JSON`.
pub fn cli_ops_budget(input_path: &Path) -> CliCommandOutput {
    let bytes = match read_regular_file(
        input_path,
        MAX_CLI_AUX_FILE_BYTES,
        readiness::EXIT_CONFIG as u8,
        "BUDGET_INPUT_UNREADABLE",
    ) {
        Ok(b) => b,
        Err((c, m)) => return CliCommandOutput::err(c, m),
    };
    match restore_budget::evaluate_budget_json(&bytes) {
        Ok(report) => {
            let exit = if report.within_cap {
                readiness::EXIT_OK as u8
            } else {
                readiness::EXIT_CONFIG as u8
            };
            CliCommandOutput::json_with_exit(exit, &report)
                .unwrap_or_else(|(c, m)| CliCommandOutput::err(c, m))
        }
        Err(err) => CliCommandOutput::err(err.exit_code() as u8, "BUDGET_INPUT_INVALID"),
    }
}

/// CLI handler for `genezis-core ops launch-gates --input ABS_JSON`.
pub fn cli_ops_launch_gates(input_path: &Path) -> CliCommandOutput {
    let bytes = match read_regular_file(
        input_path,
        MAX_CLI_AUX_FILE_BYTES,
        readiness::EXIT_CONFIG as u8,
        "LAUNCH_GATES_INPUT_UNREADABLE",
    ) {
        Ok(b) => b,
        Err((c, m)) => return CliCommandOutput::err(c, m),
    };
    match restore_budget::evaluate_launch_gates_json(&bytes) {
        Ok(report) => CliCommandOutput::ok_json(&report)
            .unwrap_or_else(|(c, m)| CliCommandOutput::err(c, m)),
        Err(err) => CliCommandOutput::err(err.exit_code() as u8, "LAUNCH_GATES_INPUT_INVALID"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use ed25519_dalek::SigningKey;
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;

    fn temp_mod_dir(tag: &str) -> PathBuf {
        let mut rand = [0u8; 8];
        getrandom::getrandom(&mut rand).expect("random");
        let hex: String = rand.iter().map(|b| format!("{b:02x}")).collect();
        let dir = std::env::temp_dir().join(format!("genezis-coreops-mod-{tag}-{hex}"));
        fs::create_dir_all(&dir).expect("mkdir");
        dir
    }

    fn write_private_0600(path: &Path, bytes: &[u8]) {
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)
            .expect("open 0600");
        f.write_all(bytes).expect("write");
        fs::set_permissions(path, fs::Permissions::from_mode(0o600)).expect("chmod");
    }

    #[test]
    fn authoritative_recovery_loader_rejects_raw_dto_json_and_missing_trust() {
        let dir = temp_mod_dir("b23-02");
        let raw_snap_path = dir.join("forged_snapshot.json");
        let genesis_store_path = dir.join("genesis_store.json");
        let trust_path = dir.join("recovery_trust.json");

        let seed = [0x44u8; 32];
        let sk = SigningKey::from_bytes(&seed);
        let pk_b64 = STANDARD.encode(sk.verifying_key().to_bytes());
        authority_port::write_cold_recovery_trust(&trust_path, "dep-mod-01", &pk_b64)
            .expect("write trust");

        // Raw RecoverySnapshot JSON MUST NEVER be accepted.
        let forged = serde_json::to_vec(&readiness::RecoverySnapshot::genesis()).expect("json");
        fs::write(&raw_snap_path, &forged).expect("write forged");
        let snap_forged = load_authoritative_recovery_snapshot(&raw_snap_path, Some(&trust_path));
        assert!(snap_forged.is_unverified_fail_closed());

        // Real Genesis RecoveryControlStore fails closed without trust, passes with trust.
        let store = restore_budget::RecoveryControlStore::genesis();
        store.save(&genesis_store_path).expect("save genesis");
        let snap_no_trust = load_authoritative_recovery_snapshot(&genesis_store_path, None);
        assert!(snap_no_trust.is_unverified_fail_closed());
        let snap_verified =
            load_authoritative_recovery_snapshot(&genesis_store_path, Some(&trust_path));
        assert!(snap_verified.is_genesis());

        // `cli_recovery status` fails closed on forged raw JSON and missing trust.
        let status_no_trust = cli_recovery(
            "status",
            &genesis_store_path,
            None,
            None,
            None,
            None,
            None,
            None,
            false,
        );
        assert_eq!(status_no_trust.exit_code, readiness::EXIT_CONFIG as u8);
        assert!(status_no_trust.stderr.contains("RECOVERY_TRUST_REQUIRED"));

        let status_forged = cli_recovery(
            "status",
            &raw_snap_path,
            None,
            None,
            None,
            Some(&trust_path),
            None,
            None,
            false,
        );
        assert_eq!(status_forged.exit_code, readiness::EXIT_CONFIG as u8);
        assert!(status_forged.stderr.contains("RECOVERY_STATE_UNVERIFIED"));

        let status_ok = cli_recovery(
            "status",
            &genesis_store_path,
            None,
            None,
            None,
            Some(&trust_path),
            None,
            Some("dep-mod-01"),
            false,
        );
        assert_eq!(status_ok.exit_code, readiness::EXIT_OK as u8);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cli_recovery_and_release_switch_enforce_independent_authority_fail_closed() {
        let dir = temp_mod_dir("b23-03");
        let state_path = dir.join("recovery_state.json");
        let trust_path = dir.join("recovery_trust.json");
        let snap_path = dir.join("snap-001.json");
        let fake_auth_path = dir.join("fake_auth.json");

        let seed = [0x55u8; 32];
        let sk = SigningKey::from_bytes(&seed);
        let pk_b64 = STANDARD.encode(sk.verifying_key().to_bytes());
        authority_port::write_cold_recovery_trust(&trust_path, "dep-mod-02", &pk_b64)
            .expect("write trust");
        restore_budget::RecoveryControlStore::genesis()
            .save(&state_path)
            .expect("save state");
        fs::write(&snap_path, b"{}").expect("write snap");

        // Missing --recovery-auth-fd MUST fail closed with exit 78.
        let no_auth = cli_recovery(
            "restore",
            &state_path,
            Some(&snap_path),
            None,
            None,
            Some(&trust_path),
            None,
            Some("dep-mod-02"),
            false,
        );
        assert_eq!(no_auth.exit_code, readiness::EXIT_CONFIG as u8);
        assert!(no_auth.stderr.contains("RECOVERY_AUTH_DENIED"));

        // Forged OP / Tenant / Installation tokens MUST fail closed with exit 78.
        for payload in [
            br#"{"auth_kind":"OP_SESSION","op_session_id":"s1","op_session_secret":"sec"}"#.as_slice(),
            br#"{"session_id":"t1","tenant_id":"ten1","role":"OWNER"}"#.as_slice(),
            br#"{"permit_id":"p1","deployment_id":"dep-mod-02","config_version":1}"#.as_slice(),
        ] {
            write_private_0600(&fake_auth_path, payload);
            let denied = cli_recovery(
                "restore",
                &state_path,
                Some(&snap_path),
                None,
                None,
                Some(&trust_path),
                fake_auth_path.to_str(),
                Some("dep-mod-02"),
                false,
            );
            assert_eq!(denied.exit_code, readiness::EXIT_CONFIG as u8);
            assert!(denied.stderr.contains("RECOVERY_AUTH_DENIED"));
        }

        // Release switch without --op-authority-store MUST fail closed with exit 78.
        let sw_no_store = cli_release_switch(
            "prepare",
            &dir,
            &dir.join("pointer.json"),
            &dir.join("journal.json"),
            &dir.join("switch.lock"),
            "rel-1",
            1,
            fake_auth_path.to_str().expect("utf8"),
            None,
            None,
            false,
            None,
        );
        assert_eq!(sw_no_store.exit_code, readiness::EXIT_CONFIG as u8);
        assert!(sw_no_store.stderr.contains("OP_AUTHORITY_STORE_REQUIRED"));

        let _ = fs::remove_dir_all(&dir);
    }
}

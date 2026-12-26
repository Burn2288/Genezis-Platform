use std::env;
use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::ExitCode;

const EX_USAGE: u8 = 64;
const EX_UNAVAILABLE: u8 = 69;
const EX_SOFTWARE: u8 = 70;
const EX_INVALID: u8 = 78;

const HELP: &str = "genezis-core — core runtime and operational CLI\n\n\
Usage: genezis-core --help | --version\n\
       genezis-core artifact verify --manifest release.json --authorization AUTH_FILE --release-trust ABS_FILE [--release-root ABS_DIR]\n\
       genezis-core artifact compatibility --release ABS_DIR --current-schema N [--from-release ID]\n\
       genezis-core config install --config ABS_CFG --release ABS_DIR --authorization AUTH_FILE --release-trust ABS_TRUST --permit ABS_FILE --db-ref-env ENV_NAME [--sslrootcert ABS_FILE]\n\
       genezis-core config read|status|propose|apply|activate [--socket ABS_SOCK] --request-fd FD_OR_FILE --auth-fd FD_OR_FILE [--out-fd FD_OR_FILE] [--db-ref-env ENV_NAME] [--sslrootcert ABS_FILE] [--op-authority-store ABS_FILE]\n\
       genezis-core migrate plan|apply|status --release ABS_DIR --db-ref-env ENV_NAME [--auth-fd FD_OR_FILE] [--target-schema N] [--sslrootcert ABS_FILE] [--op-authority-store ABS_FILE]\n\
       genezis-core serve --mode ingress|worker|all --config ABS_PATH --release ABS_PATH --release-authorization AUTH_FILE --release-trust ABS_FILE [--listen 127.0.0.1:PORT] [--db-ref-env ENV_NAME] [--sslrootcert ABS_FILE] [--recovery-state ABS_FILE] [--recovery-trust ABS_FILE] [--op-authority-store ABS_FILE] [--deployment-id ID] [--functional-session-adapter ABS_FILE] [--config-socket ABS_SOCK] [--bootstrap-secrets-dir ABS_DIR] [--byob-custody-root ABS_DIR]\n\
       genezis-core release switch --action prepare|execute --releases-root ABS_DIR --pointer ABS_FILE --journal ABS_FILE --lock ABS_FILE --target-release ID --current-schema N --auth-fd FD_OR_FILE [--op-authority-store ABS_FILE] [--trust ABS_TRUST] [--operation-id ID] [--simulate-crash]\n\
       genezis-core release status --journal ABS_FILE --pointer ABS_FILE --lock ABS_FILE\n\
       genezis-core recovery restore|reopen|status --state ABS_FILE [--snapshot ABS_FILE] [--ack ABS_FILE] [--ext-control ABS_FILE] [--recovery-trust ABS_FILE] [--recovery-auth-fd FD_OR_FILE] [--deployment-id ID] [--reset-to-genesis]\n\
       genezis-core ops budget --input ABS_JSON\n\
       genezis-core ops launch-gates --input ABS_JSON\n\n\
Options:\n  -h, --help     Show this help\n  -V, --version  Show the package version\n\n\
Verification uses independently provisioned installed context and current trust.\n\
Note: standalone listeners, application admission and readiness are not implemented without verified provisioning.\n";

const USAGE_ERROR: &str = "genezis-core: unsupported arguments; see genezis-core --help.\n\
No startup was performed.\n";
const INVALID: &str = "genezis-core: RELEASE_INVALID\n";

fn normalized_path(path: &str) -> bool {
    !path.is_empty()
        && !path.contains('\\')
        && !path.chars().any(char::is_control)
        && path
            .strip_prefix('/')
            .unwrap_or(path)
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

fn strict_absolute(path: &str) -> bool {
    path.starts_with('/') && normalized_path(path)
}

fn valid_env_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && !value.as_bytes()[0].is_ascii_digit()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn valid_opaque_arg(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && !value.starts_with('-')
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b':'))
}

fn valid_fd_or_path(value: &str) -> bool {
    if value.is_empty() || value.starts_with('-') || value.chars().any(char::is_control) {
        return false;
    }
    if value.bytes().all(|b| b.is_ascii_digit()) {
        return value.parse::<i32>().is_ok_and(|fd| fd >= 0);
    }
    normalized_path(value)
}

fn valid_listen_addr(value: &str) -> bool {
    !value.is_empty()
        && !value.starts_with('-')
        && !value.chars().any(char::is_control)
        && value.parse::<std::net::SocketAddr>().is_ok()
}

fn next_flag_value<'a>(args: &'a [OsString], idx: &mut usize) -> Option<&'a str> {
    let val = args.get(*idx + 1)?.to_str()?;
    if val.is_empty() || val.starts_with('-') || val.chars().any(char::is_control) {
        return None;
    }
    *idx += 2;
    Some(val)
}

struct VerifyArgs<'a> {
    authorization: &'a Path,
    release_trust: &'a Path,
    release_root: Option<&'a Path>,
}

fn parse_verify(args: &[OsString]) -> Option<VerifyArgs<'_>> {
    if (args.len() != 8 && args.len() != 10) || args[0] != "artifact" || args[1] != "verify" {
        return None;
    }
    let mut manifest = false;
    let mut authorization = None;
    let mut release_trust = None;
    let mut release_root = None;
    for pair in args[2..].chunks_exact(2) {
        let flag = pair[0].to_str()?;
        let value = pair[1].to_str()?;
        if value.is_empty() || value.starts_with('-') || value.chars().any(char::is_control) {
            return None;
        }
        match flag {
            "--manifest" if !manifest && value == "release.json" => manifest = true,
            "--authorization" if authorization.is_none() && normalized_path(value) => {
                authorization = Some(Path::new(value));
            }
            "--release-trust" if release_trust.is_none() && strict_absolute(value) => {
                release_trust = Some(Path::new(value));
            }
            "--release-root" if release_root.is_none() && strict_absolute(value) => {
                release_root = Some(Path::new(value));
            }
            _ => return None,
        }
    }
    if args.len() == 10 && release_root.is_none() {
        return None;
    }
    manifest.then_some(VerifyArgs {
        authorization: authorization?,
        release_trust: release_trust?,
        release_root,
    })
}

fn verify_installed(args: &VerifyArgs<'_>) -> bool {
    #[cfg(target_os = "linux")]
    {
        genezis_runtime::installed_release_verifier::verify_installed_release(
            args.authorization,
            args.release_trust,
        )
        .is_ok()
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = args;
        false
    }
}

struct ArtifactCompatArgs<'a> {
    release: &'a Path,
    current_schema: u64,
    from_release: Option<&'a str>,
}

fn parse_artifact_compat(args: &[OsString]) -> Option<ArtifactCompatArgs<'_>> {
    if args.len() < 6 || args[0] != "artifact" || args[1] != "compatibility" {
        return None;
    }
    if (args.len() - 2) % 2 != 0 {
        return None;
    }
    let mut release = None;
    let mut current_schema = None;
    let mut from_release = None;
    for pair in args[2..].chunks_exact(2) {
        let flag = pair[0].to_str()?;
        let value = pair[1].to_str()?;
        if value.is_empty() || value.starts_with('-') || value.chars().any(char::is_control) {
            return None;
        }
        match flag {
            "--release" if release.is_none() && strict_absolute(value) => {
                release = Some(Path::new(value));
            }
            "--current-schema" if current_schema.is_none() => {
                let parsed = value.parse::<u64>().ok()?;
                if parsed == 0 {
                    return None;
                }
                current_schema = Some(parsed);
            }
            "--from-release" if from_release.is_none() && valid_opaque_arg(value) => {
                from_release = Some(value);
            }
            _ => return None,
        }
    }
    Some(ArtifactCompatArgs {
        release: release?,
        current_schema: current_schema?,
        from_release,
    })
}

struct ConfigInstallArgs<'a> {
    config: &'a Path,
    release: &'a Path,
    authorization: &'a Path,
    release_trust: &'a Path,
    permit: &'a Path,
    db_ref_env: &'a str,
    sslrootcert: Option<&'a Path>,
}

fn parse_config_install(args: &[OsString]) -> Option<ConfigInstallArgs<'_>> {
    if args.len() < 14 || args[0] != "config" || args[1] != "install" {
        return None;
    }
    if (args.len() - 2) % 2 != 0 {
        return None;
    }
    let mut config = None;
    let mut release = None;
    let mut authorization = None;
    let mut release_trust = None;
    let mut permit = None;
    let mut db_ref_env = None;
    let mut sslrootcert = None;
    for pair in args[2..].chunks_exact(2) {
        let flag = pair[0].to_str()?;
        let value = pair[1].to_str()?;
        if value.is_empty() || value.starts_with('-') || value.chars().any(char::is_control) {
            return None;
        }
        match flag {
            "--config" if config.is_none() && strict_absolute(value) => {
                config = Some(Path::new(value));
            }
            "--release" if release.is_none() && strict_absolute(value) => {
                release = Some(Path::new(value));
            }
            "--authorization" if authorization.is_none() && normalized_path(value) => {
                authorization = Some(Path::new(value));
            }
            "--release-trust" if release_trust.is_none() && strict_absolute(value) => {
                release_trust = Some(Path::new(value));
            }
            "--permit" if permit.is_none() && strict_absolute(value) => {
                permit = Some(Path::new(value));
            }
            "--db-ref-env" if db_ref_env.is_none() && valid_env_name(value) => {
                db_ref_env = Some(value);
            }
            "--sslrootcert" if sslrootcert.is_none() && strict_absolute(value) => {
                sslrootcert = Some(Path::new(value));
            }
            _ => return None,
        }
    }
    Some(ConfigInstallArgs {
        config: config?,
        release: release?,
        authorization: authorization?,
        release_trust: release_trust?,
        permit: permit?,
        db_ref_env: db_ref_env?,
        sslrootcert,
    })
}

struct ConfigNativeArgs<'a> {
    op_verb: &'a str,
    socket: Option<&'a Path>,
    request_fd: &'a str,
    auth_fd: &'a str,
    out_fd: Option<&'a str>,
    db_ref_env: Option<&'a str>,
    sslrootcert: Option<&'a Path>,
    op_authority_store: Option<&'a Path>,
}

fn parse_config_native(args: &[OsString]) -> Option<ConfigNativeArgs<'_>> {
    if args.len() < 8 || args[0] != "config" {
        return None;
    }
    let op_verb = args[1].to_str()?;
    if !matches!(op_verb, "read" | "status" | "propose" | "apply" | "activate") {
        return None;
    }
    if (args.len() - 2) % 2 != 0 {
        return None;
    }
    let mut socket = None;
    let mut request_fd = None;
    let mut auth_fd = None;
    let mut out_fd = None;
    let mut db_ref_env = None;
    let mut sslrootcert = None;
    let mut op_authority_store = None;
    for pair in args[2..].chunks_exact(2) {
        let flag = pair[0].to_str()?;
        let value = pair[1].to_str()?;
        if value.is_empty() || value.starts_with('-') || value.chars().any(char::is_control) {
            return None;
        }
        match flag {
            "--socket" if socket.is_none() && strict_absolute(value) => {
                socket = Some(Path::new(value));
            }
            "--request-fd" if request_fd.is_none() && valid_fd_or_path(value) => {
                request_fd = Some(value);
            }
            "--auth-fd" if auth_fd.is_none() && valid_fd_or_path(value) => {
                auth_fd = Some(value);
            }
            "--out-fd" if out_fd.is_none() && valid_fd_or_path(value) => {
                out_fd = Some(value);
            }
            "--db-ref-env" if db_ref_env.is_none() && valid_env_name(value) => {
                db_ref_env = Some(value);
            }
            "--sslrootcert" if sslrootcert.is_none() && strict_absolute(value) => {
                sslrootcert = Some(Path::new(value));
            }
            "--op-authority-store"
                if op_authority_store.is_none() && strict_absolute(value) =>
            {
                op_authority_store = Some(Path::new(value));
            }
            _ => return None,
        }
    }
    if socket.is_none() && db_ref_env.is_none() {
        return None;
    }
    Some(ConfigNativeArgs {
        op_verb,
        socket,
        request_fd: request_fd?,
        auth_fd: auth_fd?,
        out_fd,
        db_ref_env,
        sslrootcert,
        op_authority_store,
    })
}

struct MigrateArgs<'a> {
    subcmd: &'a str,
    release: &'a Path,
    db_ref_env: &'a str,
    auth_fd: Option<&'a str>,
    target_schema: Option<u64>,
    sslrootcert: Option<&'a Path>,
    op_authority_store: Option<&'a Path>,
}

fn parse_migrate(args: &[OsString]) -> Option<MigrateArgs<'_>> {
    if args.len() < 6 || args[0] != "migrate" {
        return None;
    }
    let subcmd = args[1].to_str()?;
    if !matches!(subcmd, "plan" | "apply" | "status") {
        return None;
    }
    if (args.len() - 2) % 2 != 0 {
        return None;
    }
    let mut release = None;
    let mut db_ref_env = None;
    let mut auth_fd = None;
    let mut target_schema = None;
    let mut sslrootcert = None;
    let mut op_authority_store = None;
    for pair in args[2..].chunks_exact(2) {
        let flag = pair[0].to_str()?;
        let value = pair[1].to_str()?;
        if value.is_empty() || value.starts_with('-') || value.chars().any(char::is_control) {
            return None;
        }
        match flag {
            "--release" if release.is_none() && strict_absolute(value) => {
                release = Some(Path::new(value));
            }
            "--db-ref-env" if db_ref_env.is_none() && valid_env_name(value) => {
                db_ref_env = Some(value);
            }
            "--auth-fd" if auth_fd.is_none() && valid_fd_or_path(value) => {
                auth_fd = Some(value);
            }
            "--target-schema" if target_schema.is_none() => {
                let parsed = value.parse::<u64>().ok()?;
                if parsed == 0 {
                    return None;
                }
                target_schema = Some(parsed);
            }
            "--sslrootcert" if sslrootcert.is_none() && strict_absolute(value) => {
                sslrootcert = Some(Path::new(value));
            }
            "--op-authority-store"
                if op_authority_store.is_none() && strict_absolute(value) =>
            {
                op_authority_store = Some(Path::new(value));
            }
            _ => return None,
        }
    }
    Some(MigrateArgs {
        subcmd,
        release: release?,
        db_ref_env: db_ref_env?,
        auth_fd,
        target_schema,
        sslrootcert,
        op_authority_store,
    })
}

struct ServeArgs<'a> {
    mode: &'a str,
    config: &'a Path,
    manifest: &'a Path,
    authorization: &'a Path,
    release_trust: &'a Path,
    listen: Option<&'a str>,
    db_ref_env: Option<&'a str>,
    sslrootcert: Option<&'a Path>,
    recovery_state: Option<&'a Path>,
    recovery_trust: Option<&'a Path>,
    op_authority_store: Option<&'a Path>,
    deployment_id: Option<&'a str>,
    functional_session_adapter: Option<&'a Path>,
    config_socket: Option<&'a Path>,
    bootstrap_secrets_dir: Option<&'a Path>,
    byob_custody_root: Option<&'a Path>,
}

impl ServeArgs<'_> {
    fn has_dev23_runtime_flags(&self) -> bool {
        self.listen.is_some()
            || self.db_ref_env.is_some()
            || self.sslrootcert.is_some()
            || self.recovery_state.is_some()
            || self.recovery_trust.is_some()
            || self.op_authority_store.is_some()
            || self.deployment_id.is_some()
            || self.functional_session_adapter.is_some()
            || self.config_socket.is_some()
            || self.bootstrap_secrets_dir.is_some()
            || self.byob_custody_root.is_some()
    }
}

fn parse_serve(args: &[OsString]) -> Option<ServeArgs<'_>> {
    if args.len() < 11 || args[0] != "serve" {
        return None;
    }
    if (args.len() - 1) % 2 != 0 {
        return None;
    }
    let (mut mode, mut config, mut manifest, mut authorization, mut release_trust) =
        (None, None, None, None, None);
    let (
        mut listen,
        mut db_ref_env,
        mut sslrootcert,
        mut recovery_state,
        mut recovery_trust,
        mut op_authority_store,
        mut deployment_id,
        mut functional_session_adapter,
        mut config_socket,
        mut bootstrap_secrets_dir,
        mut byob_custody_root,
    ) = (None, None, None, None, None, None, None, None, None, None, None);

    for pair in args[1..].chunks_exact(2) {
        let flag = pair[0].to_str()?;
        let value = pair[1].to_str()?;
        if value.is_empty() || value.starts_with('-') || value.chars().any(char::is_control) {
            return None;
        }
        match flag {
            "--mode" if mode.is_none() && matches!(value, "ingress" | "worker" | "all") => {
                mode = Some(value)
            }
            "--config" if config.is_none() && strict_absolute(value) => {
                config = Some(Path::new(value))
            }
            "--release" if manifest.is_none() && strict_absolute(value) => {
                manifest = Some(Path::new(value))
            }
            "--release-authorization" if authorization.is_none() && normalized_path(value) => {
                authorization = Some(Path::new(value))
            }
            "--release-trust" if release_trust.is_none() && strict_absolute(value) => {
                release_trust = Some(Path::new(value))
            }
            "--listen" if listen.is_none() && valid_listen_addr(value) => {
                listen = Some(value);
            }
            "--db-ref-env" if db_ref_env.is_none() && valid_env_name(value) => {
                db_ref_env = Some(value);
            }
            "--sslrootcert" if sslrootcert.is_none() && strict_absolute(value) => {
                sslrootcert = Some(Path::new(value));
            }
            "--recovery-state" if recovery_state.is_none() && strict_absolute(value) => {
                recovery_state = Some(Path::new(value));
            }
            "--recovery-trust" if recovery_trust.is_none() && strict_absolute(value) => {
                recovery_trust = Some(Path::new(value));
            }
            "--op-authority-store"
                if op_authority_store.is_none() && strict_absolute(value) =>
            {
                op_authority_store = Some(Path::new(value));
            }
            "--deployment-id" if deployment_id.is_none() && valid_opaque_arg(value) => {
                deployment_id = Some(value);
            }
            "--functional-session-adapter"
                if functional_session_adapter.is_none() && strict_absolute(value) =>
            {
                functional_session_adapter = Some(Path::new(value));
            }
            "--config-socket" if config_socket.is_none() && strict_absolute(value) => {
                config_socket = Some(Path::new(value));
            }
            "--bootstrap-secrets-dir"
                if bootstrap_secrets_dir.is_none() && strict_absolute(value) =>
            {
                bootstrap_secrets_dir = Some(Path::new(value));
            }
            "--byob-custody-root" if byob_custody_root.is_none() && strict_absolute(value) => {
                byob_custody_root = Some(Path::new(value));
            }
            _ => return None,
        }
    }
    Some(ServeArgs {
        mode: mode?,
        config: config?,
        manifest: manifest?,
        authorization: authorization?,
        release_trust: release_trust?,
        listen,
        db_ref_env,
        sslrootcert,
        recovery_state,
        recovery_trust,
        op_authority_store,
        deployment_id,
        functional_session_adapter,
        config_socket,
        bootstrap_secrets_dir,
        byob_custody_root,
    })
}

struct ReleaseSwitchArgs<'a> {
    action: &'a str,
    releases_root: &'a Path,
    pointer: &'a Path,
    journal: &'a Path,
    lock: &'a Path,
    target_release: &'a str,
    current_schema: u64,
    auth_fd: &'a str,
    op_authority_store: Option<&'a Path>,
    trust: Option<&'a Path>,
    operation_id: Option<&'a str>,
    simulate_crash: bool,
}

fn parse_release_switch(args: &[OsString]) -> Option<ReleaseSwitchArgs<'_>> {
    if args.len() < 18 || args[0] != "release" || args[1] != "switch" {
        return None;
    }
    let mut action = None;
    let mut releases_root = None;
    let mut pointer = None;
    let mut journal = None;
    let mut lock = None;
    let mut target_release = None;
    let mut current_schema = None;
    let mut auth_fd = None;
    let mut op_authority_store = None;
    let mut trust = None;
    let mut operation_id = None;
    let mut simulate_crash = false;

    let mut idx = 2;
    while idx < args.len() {
        let flag = args[idx].to_str()?;
        match flag {
            "--simulate-crash" if !simulate_crash => {
                simulate_crash = true;
                idx += 1;
            }
            "--action" if action.is_none() => {
                let value = next_flag_value(args, &mut idx)?;
                if !matches!(value, "prepare" | "execute") {
                    return None;
                }
                action = Some(value);
            }
            "--releases-root" if releases_root.is_none() => {
                let value = next_flag_value(args, &mut idx)?;
                if !strict_absolute(value) {
                    return None;
                }
                releases_root = Some(Path::new(value));
            }
            "--pointer" if pointer.is_none() => {
                let value = next_flag_value(args, &mut idx)?;
                if !strict_absolute(value) {
                    return None;
                }
                pointer = Some(Path::new(value));
            }
            "--journal" if journal.is_none() => {
                let value = next_flag_value(args, &mut idx)?;
                if !strict_absolute(value) {
                    return None;
                }
                journal = Some(Path::new(value));
            }
            "--lock" if lock.is_none() => {
                let value = next_flag_value(args, &mut idx)?;
                if !strict_absolute(value) {
                    return None;
                }
                lock = Some(Path::new(value));
            }
            "--target-release" if target_release.is_none() => {
                let value = next_flag_value(args, &mut idx)?;
                if !valid_opaque_arg(value) {
                    return None;
                }
                target_release = Some(value);
            }
            "--current-schema" if current_schema.is_none() => {
                let value = next_flag_value(args, &mut idx)?;
                let parsed = value.parse::<u64>().ok()?;
                if parsed == 0 {
                    return None;
                }
                current_schema = Some(parsed);
            }
            "--auth-fd" if auth_fd.is_none() => {
                let value = next_flag_value(args, &mut idx)?;
                if !valid_fd_or_path(value) {
                    return None;
                }
                auth_fd = Some(value);
            }
            "--op-authority-store" if op_authority_store.is_none() => {
                let value = next_flag_value(args, &mut idx)?;
                if !strict_absolute(value) {
                    return None;
                }
                op_authority_store = Some(Path::new(value));
            }
            "--trust" if trust.is_none() => {
                let value = next_flag_value(args, &mut idx)?;
                if !strict_absolute(value) {
                    return None;
                }
                trust = Some(Path::new(value));
            }
            "--operation-id" if operation_id.is_none() => {
                let value = next_flag_value(args, &mut idx)?;
                if !valid_opaque_arg(value) {
                    return None;
                }
                operation_id = Some(value);
            }
            _ => return None,
        }
    }

    Some(ReleaseSwitchArgs {
        action: action?,
        releases_root: releases_root?,
        pointer: pointer?,
        journal: journal?,
        lock: lock?,
        target_release: target_release?,
        current_schema: current_schema?,
        auth_fd: auth_fd?,
        op_authority_store,
        trust,
        operation_id,
        simulate_crash,
    })
}

struct ReleaseStatusArgs<'a> {
    journal: &'a Path,
    pointer: &'a Path,
    lock: &'a Path,
}

fn parse_release_status(args: &[OsString]) -> Option<ReleaseStatusArgs<'_>> {
    if args.len() != 8 || args[0] != "release" || args[1] != "status" {
        return None;
    }
    let mut journal = None;
    let mut pointer = None;
    let mut lock = None;
    for pair in args[2..].chunks_exact(2) {
        let flag = pair[0].to_str()?;
        let value = pair[1].to_str()?;
        if value.is_empty() || value.starts_with('-') || value.chars().any(char::is_control) {
            return None;
        }
        match flag {
            "--journal" if journal.is_none() && strict_absolute(value) => {
                journal = Some(Path::new(value));
            }
            "--pointer" if pointer.is_none() && strict_absolute(value) => {
                pointer = Some(Path::new(value));
            }
            "--lock" if lock.is_none() && strict_absolute(value) => {
                lock = Some(Path::new(value));
            }
            _ => return None,
        }
    }
    Some(ReleaseStatusArgs {
        journal: journal?,
        pointer: pointer?,
        lock: lock?,
    })
}

struct RecoveryArgs<'a> {
    subcmd: &'a str,
    state: &'a Path,
    snapshot: Option<&'a Path>,
    ack: Option<&'a Path>,
    ext_control: Option<&'a Path>,
    recovery_trust: Option<&'a Path>,
    recovery_auth_fd: Option<&'a str>,
    deployment_id: Option<&'a str>,
    reset_to_genesis: bool,
}

fn parse_recovery(args: &[OsString]) -> Option<RecoveryArgs<'_>> {
    if args.len() < 4 || args[0] != "recovery" {
        return None;
    }
    let subcmd = args[1].to_str()?;
    if !matches!(subcmd, "restore" | "reopen" | "status") {
        return None;
    }
    let mut state = None;
    let mut snapshot = None;
    let mut ack = None;
    let mut ext_control = None;
    let mut recovery_trust = None;
    let mut recovery_auth_fd = None;
    let mut deployment_id = None;
    let mut reset_to_genesis = false;

    let mut idx = 2;
    while idx < args.len() {
        let flag = args[idx].to_str()?;
        match flag {
            "--reset-to-genesis" if !reset_to_genesis => {
                reset_to_genesis = true;
                idx += 1;
            }
            "--state" if state.is_none() => {
                let value = next_flag_value(args, &mut idx)?;
                if !strict_absolute(value) {
                    return None;
                }
                state = Some(Path::new(value));
            }
            "--snapshot" if snapshot.is_none() => {
                let value = next_flag_value(args, &mut idx)?;
                if !strict_absolute(value) {
                    return None;
                }
                snapshot = Some(Path::new(value));
            }
            "--ack" if ack.is_none() => {
                let value = next_flag_value(args, &mut idx)?;
                if !strict_absolute(value) {
                    return None;
                }
                ack = Some(Path::new(value));
            }
            "--ext-control" if ext_control.is_none() => {
                let value = next_flag_value(args, &mut idx)?;
                if !strict_absolute(value) {
                    return None;
                }
                ext_control = Some(Path::new(value));
            }
            "--recovery-trust" if recovery_trust.is_none() => {
                let value = next_flag_value(args, &mut idx)?;
                if !strict_absolute(value) {
                    return None;
                }
                recovery_trust = Some(Path::new(value));
            }
            "--recovery-auth-fd" if recovery_auth_fd.is_none() => {
                let value = next_flag_value(args, &mut idx)?;
                if !valid_fd_or_path(value) {
                    return None;
                }
                recovery_auth_fd = Some(value);
            }
            "--deployment-id" if deployment_id.is_none() => {
                let value = next_flag_value(args, &mut idx)?;
                if !valid_opaque_arg(value) {
                    return None;
                }
                deployment_id = Some(value);
            }
            _ => return None,
        }
    }

    Some(RecoveryArgs {
        subcmd,
        state: state?,
        snapshot,
        ack,
        ext_control,
        recovery_trust,
        recovery_auth_fd,
        deployment_id,
        reset_to_genesis,
    })
}

struct OpsInputArgs<'a> {
    subcmd: &'a str,
    input: &'a Path,
}

fn parse_ops(args: &[OsString]) -> Option<OpsInputArgs<'_>> {
    if args.len() != 4 || args[0] != "ops" {
        return None;
    }
    let subcmd = args[1].to_str()?;
    if !matches!(subcmd, "budget" | "launch-gates") {
        return None;
    }
    let flag = args[2].to_str()?;
    let value = args[3].to_str()?;
    if flag != "--input" || !strict_absolute(value) {
        return None;
    }
    Some(OpsInputArgs {
        subcmd,
        input: Path::new(value),
    })
}

#[cfg(target_os = "linux")]
fn emit_cli_output(out: genezis_runtime::core_ops::CliCommandOutput) -> ExitCode {
    if !out.stdout.is_empty() {
        let _ = io::stdout().lock().write_all(out.stdout.as_bytes());
    }
    if !out.stderr.is_empty() {
        let _ = io::stderr().lock().write_all(out.stderr.as_bytes());
    }
    ExitCode::from(out.exit_code)
}

#[cfg(not(target_os = "linux"))]
fn linux_only_unavailable() -> ExitCode {
    let _ = io::stderr()
        .lock()
        .write_all(b"genezis-core: LINUX_RUNTIME_REQUIRED\n");
    ExitCode::from(EX_UNAVAILABLE)
}

#[cfg(target_os = "linux")]
fn run_async<F: std::future::Future<Output = genezis_runtime::core_ops::CliCommandOutput>>(
    fut: F,
) -> ExitCode {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(_) => {
            let _ = io::stderr()
                .lock()
                .write_all(b"genezis-core: RUNTIME_UNAVAILABLE\n");
            return ExitCode::from(EX_SOFTWARE);
        }
    };
    emit_cli_output(runtime.block_on(fut))
}

fn serve_legacy_dev07(args: &ServeArgs<'_>) -> ExitCode {
    use genezis_runtime::config_snapshot::{ReleasePort, SecretPort, prepare_startup_postgres};
    use genezis_runtime::postgres::startup::DatabaseProgress;
    let mut config = Vec::new();
    let read = std::fs::File::open(args.config).and_then(|file| {
        file.take((genezis_runtime::config::MAX_CONFIG_BYTES + 1) as u64)
            .read_to_end(&mut config)
    });
    if read.is_err() {
        let _ = io::stderr()
            .lock()
            .write_all(b"genezis-core: CONFIG_INVALID\n");
        return ExitCode::from(EX_INVALID);
    }
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(_) => {
            let _ = io::stderr()
                .lock()
                .write_all(b"genezis-core: NOT_READY:RUNTIME_UNAVAILABLE\n");
            return ExitCode::from(EX_SOFTWARE);
        }
    };
    let release = ReleasePort::SelectedInstalled {
        manifest: args.manifest,
        authorization: args.authorization,
        release_trust: args.release_trust,
    };
    let mut secrets = SecretPort::unavailable();
    let result = runtime.block_on(prepare_startup_postgres(
        &config,
        Some(args.mode),
        &release,
        &mut secrets,
        None,
    ));
    match result {
        Err(error) => {
            let progress = match error.database_progress() {
                DatabaseProgress::NotConnected => "DB_NOT_CONNECTED",
                DatabaseProgress::Connected => "DB_CONNECTED",
                DatabaseProgress::PrerequisitesVerified => "DB_PREREQUISITES_VERIFIED",
            };
            let _ = writeln!(
                io::stderr().lock(),
                "genezis-core: {progress}\ngenezis-core: NOT_READY:{error}"
            );
            ExitCode::from(error.exit_code())
        }
        Ok(_) => {
            let _ = io::stderr()
                .lock()
                .write_all(b"genezis-core: NOT_READY:FURTHER_AUTHORITY_UNAVAILABLE\n");
            ExitCode::from(EX_UNAVAILABLE)
        }
    }
}

fn uses_operational_server(args: &ServeArgs<'_>, environment: &str) -> bool {
    environment == "pilot" || args.has_dev23_runtime_flags()
}

fn serve(args: ServeArgs<'_>) -> ExitCode {
    // Pilot is selected by validated server configuration, never by the
    // presence of the isolated synthetic session adapter flag.
    let config = match std::fs::File::open(args.config)
        .ok()
        .and_then(|file| genezis_runtime::config::from_reader(file).ok())
    {
        Some(config) => config,
        None => {
            let _ = io::stderr()
                .lock()
                .write_all(b"genezis-core: CONFIG_INVALID\n");
            return ExitCode::from(EX_INVALID);
        }
    };
    if args.functional_session_adapter.is_some() && config.environment() != "synthetic" {
        let _ = io::stderr()
            .lock()
            .write_all(b"genezis-core: SYNTHETIC_SESSION_ADAPTER_FORBIDDEN\n");
        return ExitCode::from(EX_INVALID);
    }
    if !uses_operational_server(&args, config.environment()) {
        return serve_legacy_dev07(&args);
    }
    #[cfg(target_os = "linux")]
    {
        use genezis_runtime::core_ops::{CliServeParams, cli_serve};
        let out = cli_serve(CliServeParams {
            mode_str: args.mode,
            config_path: args.config,
            release_dir: args.manifest,
            authorization_path: args.authorization,
            release_trust_path: args.release_trust,
            listen_addr: args.listen,
            db_ref_env: args.db_ref_env,
            sslrootcert: args.sslrootcert,
            recovery_state_path: args.recovery_state,
            recovery_trust_path: args.recovery_trust,
            op_authority_store_path: args.op_authority_store,
            deployment_id: args.deployment_id,
            functional_session_adapter: args.functional_session_adapter,
            config_socket: args.config_socket,
            bootstrap_secrets_dir: args.bootstrap_secrets_dir,
            byob_custody_root: args.byob_custody_root,
        });
        emit_cli_output(out)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = args;
        linux_only_unavailable()
    }
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();

    match args.as_slice() {
        #[cfg(all(feature = "ft-continuous", target_os = "linux"))]
        [cmd, cf, config, tf, ca, sf, secrets, pf, parent]
            if cmd == "ft-privacy-init" && cf == "--config" && tf == "--sslrootcert"
                && sf == "--bootstrap-secrets-dir" && pf == "--fresh-private-parent" =>
        {
            return run_async(genezis_runtime::core_ops::browser_session::privacy_setup::run(
                Path::new(config), Path::new(ca), Path::new(secrets), Path::new(parent),
            ));
        }
        [arg] if arg == "--help" || arg == "-h" => {
            return match io::stdout().lock().write_all(HELP.as_bytes()) {
                Ok(()) => ExitCode::SUCCESS,
                Err(_) => ExitCode::FAILURE,
            };
        }
        [arg] if arg == "--version" || arg == "-V" => {
            let ver = concat!("genezis-core ", env!("CARGO_PKG_VERSION"), "\n");
            return match io::stdout().lock().write_all(ver.as_bytes()) {
                Ok(()) => ExitCode::SUCCESS,
                Err(_) => ExitCode::FAILURE,
            };
        }
        _ => {}
    }

    if let Some(parsed) = parse_serve(&args) {
        return serve(parsed);
    }

    if let Some(parsed) = parse_verify(&args) {
        if let Some(release_root) = parsed.release_root {
            #[cfg(target_os = "linux")]
            {
                return emit_cli_output(genezis_runtime::core_ops::cli_artifact_verify_bundle(
                    release_root,
                    parsed.authorization,
                    parsed.release_trust,
                ));
            }
            #[cfg(not(target_os = "linux"))]
            {
                let _ = release_root;
                return linux_only_unavailable();
            }
        }
        return if verify_installed(&parsed) {
            match io::stdout().lock().write_all(b"RELEASE_VALID\n") {
                Ok(()) => ExitCode::SUCCESS,
                Err(_) => ExitCode::FAILURE,
            }
        } else {
            let _ = io::stderr().lock().write_all(INVALID.as_bytes());
            ExitCode::from(EX_INVALID)
        };
    }

    if let Some(parsed) = parse_artifact_compat(&args) {
        #[cfg(target_os = "linux")]
        {
            return emit_cli_output(genezis_runtime::core_ops::cli_artifact_compatibility(
                parsed.release,
                parsed.current_schema,
                parsed.from_release,
            ));
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = parsed;
            return linux_only_unavailable();
        }
    }

    if let Some(parsed) = parse_config_install(&args) {
        #[cfg(target_os = "linux")]
        {
            return run_async(genezis_runtime::core_ops::cli_config_install(
                parsed.config,
                parsed.release,
                parsed.authorization,
                parsed.release_trust,
                parsed.permit,
                parsed.db_ref_env,
                parsed.sslrootcert,
            ));
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = parsed;
            return linux_only_unavailable();
        }
    }

    if let Some(parsed) = parse_config_native(&args) {
        #[cfg(target_os = "linux")]
        {
            return run_async(genezis_runtime::core_ops::cli_config_native(
                parsed.op_verb,
                parsed.socket,
                parsed.request_fd,
                parsed.auth_fd,
                parsed.out_fd,
                parsed.db_ref_env,
                parsed.sslrootcert,
                parsed.op_authority_store,
            ));
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = parsed;
            return linux_only_unavailable();
        }
    }

    if let Some(parsed) = parse_migrate(&args) {
        #[cfg(target_os = "linux")]
        {
            return run_async(genezis_runtime::core_ops::cli_migrate(
                parsed.subcmd,
                parsed.release,
                parsed.db_ref_env,
                parsed.auth_fd,
                parsed.target_schema,
                parsed.sslrootcert,
                parsed.op_authority_store,
            ));
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = parsed;
            return linux_only_unavailable();
        }
    }

    if let Some(parsed) = parse_release_switch(&args) {
        #[cfg(target_os = "linux")]
        {
            return emit_cli_output(genezis_runtime::core_ops::cli_release_switch(
                parsed.action,
                parsed.releases_root,
                parsed.pointer,
                parsed.journal,
                parsed.lock,
                parsed.target_release,
                parsed.current_schema,
                parsed.auth_fd,
                parsed.trust,
                parsed.operation_id,
                parsed.simulate_crash,
                parsed.op_authority_store,
            ));
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = parsed;
            return linux_only_unavailable();
        }
    }

    if let Some(parsed) = parse_release_status(&args) {
        #[cfg(target_os = "linux")]
        {
            return emit_cli_output(genezis_runtime::core_ops::cli_release_status(
                parsed.journal,
                parsed.pointer,
                parsed.lock,
            ));
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = parsed;
            return linux_only_unavailable();
        }
    }

    if let Some(parsed) = parse_recovery(&args) {
        #[cfg(target_os = "linux")]
        {
            return emit_cli_output(genezis_runtime::core_ops::cli_recovery(
                parsed.subcmd,
                parsed.state,
                parsed.snapshot,
                parsed.ack,
                parsed.ext_control,
                parsed.recovery_trust,
                parsed.recovery_auth_fd,
                parsed.deployment_id,
                parsed.reset_to_genesis,
            ));
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = parsed;
            return linux_only_unavailable();
        }
    }

    if let Some(parsed) = parse_ops(&args) {
        #[cfg(target_os = "linux")]
        {
            let out = match parsed.subcmd {
                "budget" => genezis_runtime::core_ops::cli_ops_budget(parsed.input),
                "launch-gates" => genezis_runtime::core_ops::cli_ops_launch_gates(parsed.input),
                _ => genezis_runtime::core_ops::CliCommandOutput::err(EX_USAGE, "UNSUPPORTED_OPS"),
            };
            return emit_cli_output(out);
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = parsed;
            return linux_only_unavailable();
        }
    }

    // Never echo caller-selected paths, arbitrary arguments or OS errors.
    let _ = io::stderr().lock().write_all(USAGE_ERROR.as_bytes());
    ExitCode::from(EX_USAGE)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn args(values: &[&str]) -> Vec<OsString> {
        values.iter().map(OsString::from).collect()
    }
    #[test]
    fn verify_flags_are_exact_unique_and_order_independent() {
        let pairs = [
            ["--manifest", "release.json"],
            ["--authorization", "synthetic-auth.json"],
            ["--release-trust", "/synthetic/trust.json"],
        ];
        for order in [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ] {
            let mut v = vec!["artifact", "verify"];
            for i in order {
                v.extend(pairs[i]);
            }
            let v = args(&v);
            let parsed = parse_verify(&v).unwrap();
            assert_eq!(parsed.authorization, Path::new("synthetic-auth.json"));
            assert_eq!(parsed.release_trust, Path::new("/synthetic/trust.json"));
            assert!(parsed.release_root.is_none());
        }
    }
    #[test]
    fn strict_trust_paths_and_literal_manifest_cannot_select_other_inputs() {
        for manifest in [
            "./release.json",
            "/release.json",
            "other.json",
            "RELEASE.JSON",
        ] {
            assert!(
                parse_verify(&args(&[
                    "artifact",
                    "verify",
                    "--manifest",
                    manifest,
                    "--authorization",
                    "auth",
                    "--release-trust",
                    "/synthetic/trust"
                ]))
                .is_none()
            );
        }
        for trust in [
            "trust",
            "/",
            "//trust",
            "/a//trust",
            "/a/./trust",
            "/a/../trust",
            "/a/trust/",
            "/a\\trust",
            "/a\ntrust",
        ] {
            assert!(
                parse_verify(&args(&[
                    "artifact",
                    "verify",
                    "--manifest",
                    "release.json",
                    "--authorization",
                    "auth",
                    "--release-trust",
                    trust
                ]))
                .is_none()
            );
        }
        for flags in [
            [
                "--manifest",
                "release.json",
                "--manifest",
                "release.json",
                "--release-trust",
                "/trust",
            ],
            [
                "--manifest",
                "release.json",
                "--authorization",
                "auth",
                "--authorization",
                "auth",
            ],
            [
                "--release-trust",
                "/trust",
                "--authorization",
                "auth",
                "--release-trust",
                "/trust",
            ],
            [
                "--manifest",
                "release.json",
                "--authorization",
                "auth",
                "--unknown",
                "/trust",
            ],
        ] {
            let mut v = vec!["artifact", "verify"];
            v.extend(flags);
            assert!(parse_verify(&args(&v)).is_none());
        }
    }
    #[test]
    fn authorization_components_reuse_normalized_path_and_preserve_spaces() {
        for path in [
            "",
            "/",
            "//auth",
            "a//auth",
            "a/./auth",
            "a/../auth",
            "./auth",
            "../auth",
            "auth/",
            "a\\auth",
            "a\nauth",
            "a\0auth",
        ] {
            assert!(
                parse_verify(&args(&[
                    "artifact",
                    "verify",
                    "--manifest",
                    "release.json",
                    "--authorization",
                    path,
                    "--release-trust",
                    "/synthetic/trust"
                ]))
                .is_none()
            );
        }
        for path in [
            "auth",
            "dir/auth",
            "/dir/auth",
            "dir with space/auth file",
            "/dir with space/auth file",
        ] {
            let input = args(&[
                "artifact",
                "verify",
                "--manifest",
                "release.json",
                "--authorization",
                path,
                "--release-trust",
                "/synthetic/trust",
            ]);
            assert_eq!(parse_verify(&input).unwrap().authorization, Path::new(path));
        }
    }
}

#[cfg(test)]
mod dev07_serve_tests {
    use super::*;
    fn input() -> Vec<OsString> {
        [
            "serve",
            "--mode",
            "all",
            "--config",
            "/synthetic/config",
            "--release",
            "/synthetic/release.json",
            "--release-authorization",
            "synthetic-auth",
            "--release-trust",
            "/synthetic/trust",
        ]
        .into_iter()
        .map(OsString::from)
        .collect()
    }
    #[test]
    fn serve_exact_flags_validate_before_any_startup_effect() {
        assert!(parse_serve(&input()).is_some());
        for (index, bad) in [
            (0, "migrate"),
            (1, "--unknown"),
            (3, "--mode"),
            (2, "op-auth"),
            (4, "relative-config"),
            (6, "/synthetic/../release.json"),
            (8, "./auth"),
            (10, "/synthetic/trust/"),
        ] {
            let mut args = input();
            args[index] = bad.into();
            assert!(parse_serve(&args).is_none());
        }
        let mut args = input();
        args.push("--unknown".into());
        assert!(parse_serve(&args).is_none());
        assert!(parse_serve(&["serve".into()]).is_none());
        let args = input();
        let mut reversed = vec!["serve".into()];
        for pair in args[1..].chunks_exact(2).rev() {
            reversed.extend_from_slice(pair);
        }
        assert!(parse_serve(&reversed).is_some());
        assert!(parse_verify(&input()).is_none());
    }
}

#[cfg(test)]
mod dev23_cli_tests {
    use super::*;
    fn args(values: &[&str]) -> Vec<OsString> {
        values.iter().map(OsString::from).collect()
    }

    #[test]
    fn dev23_operational_parsers_accept_valid_and_reject_unsafe_inputs() {
        let v_bundle_args = args(&[
            "artifact",
            "verify",
            "--manifest",
            "release.json",
            "--authorization",
            "/tmp/rel/release-authorization.json",
            "--release-trust",
            "/tmp/rel/release-trust.json",
            "--release-root",
            "/tmp/rel",
        ]);
        let v_bundle = parse_verify(&v_bundle_args).expect("verify bundle");
        assert_eq!(v_bundle.release_root, Some(Path::new("/tmp/rel")));

        assert!(
            parse_artifact_compat(&args(&[
                "artifact",
                "compatibility",
                "--release",
                "/tmp/rel",
                "--current-schema",
                "1",
                "--from-release",
                "rel-1",
            ]))
            .is_some()
        );

        assert!(
            parse_config_install(&args(&[
                "config",
                "install",
                "--config",
                "/tmp/cfg.json",
                "--release",
                "/tmp/rel",
                "--authorization",
                "/tmp/rel/release-authorization.json",
                "--release-trust",
                "/tmp/rel/release-trust.json",
                "--permit",
                "/tmp/permit.json",
                "--db-ref-env",
                "DEV23_INSTALL_DSN",
            ]))
            .is_some()
        );
        // Raw DSN in --db-ref-env must fail usage parsing.
        assert!(
            parse_config_install(&args(&[
                "config",
                "install",
                "--config",
                "/tmp/cfg.json",
                "--release",
                "/tmp/rel",
                "--authorization",
                "/tmp/rel/release-authorization.json",
                "--release-trust",
                "/tmp/rel/release-trust.json",
                "--permit",
                "/tmp/permit.json",
                "--db-ref-env",
                "postgresql://u:p@h/db",
            ]))
            .is_none()
        );

        assert!(
            parse_config_native(&args(&[
                "config",
                "apply",
                "--socket",
                "/tmp/config.sock",
                "--request-fd",
                "/tmp/req.json",
                "--auth-fd",
                "/tmp/auth.json",
                "--out-fd",
                "/tmp/out.json",
            ]))
            .is_some()
        );
        assert!(parse_config_native(&args(&["config", "check"])).is_none());

        assert!(
            parse_migrate(&args(&[
                "migrate",
                "apply",
                "--release",
                "/tmp/rel",
                "--db-ref-env",
                "DEV23_MAINT_DSN",
                "--auth-fd",
                "/tmp/mig-auth.json",
                "--target-schema",
                "2",
            ]))
            .is_some()
        );

        let srv_args = args(&[
            "serve",
            "--mode",
            "all",
            "--config",
            "/tmp/cfg.json",
            "--release",
            "/tmp/rel",
            "--release-authorization",
            "/tmp/rel/release-authorization.json",
            "--release-trust",
            "/tmp/rel/release-trust.json",
            "--listen",
            "127.0.0.1:18080",
            "--db-ref-env",
            "DEV23_RUNTIME_DSN",
            "--config-socket",
            "/tmp/cfg.sock",
        ]);
        let srv = parse_serve(&srv_args).expect("dev23 serve");
        assert!(srv.has_dev23_runtime_flags());

        let sw_args = args(&[
            "release",
            "switch",
            "--action",
            "execute",
            "--releases-root",
            "/tmp/releases",
            "--pointer",
            "/tmp/pointer.json",
            "--journal",
            "/tmp/journal.json",
            "--lock",
            "/tmp/switch.lock",
            "--target-release",
            "rel-2",
            "--current-schema",
            "2",
            "--auth-fd",
            "/tmp/rel-auth.json",
            "--simulate-crash",
        ]);
        let sw = parse_release_switch(&sw_args).expect("release switch");
        assert!(sw.simulate_crash);

        assert!(
            parse_release_status(&args(&[
                "release",
                "status",
                "--journal",
                "/tmp/journal.json",
                "--pointer",
                "/tmp/pointer.json",
                "--lock",
                "/tmp/switch.lock",
            ]))
            .is_some()
        );

        let rec_args = args(&[
            "recovery",
            "status",
            "--state",
            "/tmp/recovery.json",
            "--reset-to-genesis",
        ]);
        let rec = parse_recovery(&rec_args).expect("recovery");
        assert!(rec.reset_to_genesis);

        assert!(
            parse_ops(&args(&["ops", "budget", "--input", "/tmp/budget.json"])).is_some()
        );
        assert!(
            parse_ops(&args(&[
                "ops",
                "launch-gates",
                "--input",
                "/tmp/gates.json"
            ]))
            .is_some()
        );
    }

    #[test]
    fn dev23_r1_authority_and_recovery_flags_validate_order_uniqueness_and_paths() {
        let cfg_args = args(&[
            "config",
            "apply",
            "--op-authority-store",
            "/tmp/op_store.json",
            "--db-ref-env",
            "DEV23_DB_DSN",
            "--request-fd",
            "/tmp/req.json",
            "--auth-fd",
            "/tmp/auth.json",
        ]);
        let cfg = parse_config_native(&cfg_args).expect("config with op store");
        assert_eq!(
            cfg.op_authority_store,
            Some(Path::new("/tmp/op_store.json"))
        );
        // Reject relative/traversal and duplicate --op-authority-store.
        let cfg_rel = args(&[
            "config",
            "apply",
            "--op-authority-store",
            "relative/op_store.json",
            "--db-ref-env",
            "DEV23_DB_DSN",
            "--request-fd",
            "/tmp/req.json",
            "--auth-fd",
            "/tmp/auth.json",
        ]);
        assert!(parse_config_native(&cfg_rel).is_none());
        let cfg_dup = args(&[
            "config",
            "apply",
            "--op-authority-store",
            "/tmp/a.json",
            "--op-authority-store",
            "/tmp/b.json",
            "--db-ref-env",
            "DEV23_DB_DSN",
            "--request-fd",
            "/tmp/req.json",
            "--auth-fd",
            "/tmp/auth.json",
        ]);
        assert!(parse_config_native(&cfg_dup).is_none());

        let mig_args = args(&[
            "migrate",
            "apply",
            "--op-authority-store",
            "/tmp/op_store.json",
            "--release",
            "/tmp/rel",
            "--db-ref-env",
            "DEV23_MAINT_DSN",
            "--auth-fd",
            "3",
        ]);
        let mig = parse_migrate(&mig_args).expect("migrate with op store");
        assert_eq!(
            mig.op_authority_store,
            Some(Path::new("/tmp/op_store.json"))
        );
        let mig_bad = args(&[
            "migrate",
            "apply",
            "--op-authority-store",
            "/tmp/../op_store.json",
            "--release",
            "/tmp/rel",
            "--db-ref-env",
            "DEV23_MAINT_DSN",
        ]);
        assert!(parse_migrate(&mig_bad).is_none());

        let srv_args = args(&[
            "serve",
            "--op-authority-store",
            "/tmp/op_store.json",
            "--recovery-trust",
            "/tmp/rec_trust.json",
            "--deployment-id",
            "dep-dev23-func",
            "--mode",
            "all",
            "--config",
            "/tmp/cfg.json",
            "--release",
            "/tmp/rel",
            "--release-authorization",
            "/tmp/rel/release-authorization.json",
            "--release-trust",
            "/tmp/rel/release-trust.json",
        ]);
        let srv = parse_serve(&srv_args).expect("serve with r1 flags");
        assert!(srv.has_dev23_runtime_flags());
        assert_eq!(
            srv.op_authority_store,
            Some(Path::new("/tmp/op_store.json"))
        );
        assert_eq!(srv.recovery_trust, Some(Path::new("/tmp/rec_trust.json")));
        assert_eq!(srv.deployment_id, Some("dep-dev23-func"));
        let srv_dup = args(&[
            "serve",
            "--recovery-trust",
            "/tmp/a.json",
            "--recovery-trust",
            "/tmp/b.json",
            "--mode",
            "all",
            "--config",
            "/tmp/cfg.json",
            "--release",
            "/tmp/rel",
            "--release-authorization",
            "/tmp/rel/release-authorization.json",
            "--release-trust",
            "/tmp/rel/release-trust.json",
        ]);
        assert!(parse_serve(&srv_dup).is_none());

        let sw_args = args(&[
            "release",
            "switch",
            "--op-authority-store",
            "/tmp/op_store.json",
            "--action",
            "prepare",
            "--releases-root",
            "/tmp/releases",
            "--pointer",
            "/tmp/pointer.json",
            "--journal",
            "/tmp/journal.json",
            "--lock",
            "/tmp/switch.lock",
            "--target-release",
            "rel-2",
            "--current-schema",
            "2",
            "--auth-fd",
            "/tmp/rel-auth.json",
        ]);
        let sw = parse_release_switch(&sw_args).expect("release switch with op store");
        assert_eq!(
            sw.op_authority_store,
            Some(Path::new("/tmp/op_store.json"))
        );

        let rec_restore_args = args(&[
            "recovery",
            "restore",
            "--recovery-trust",
            "/tmp/rec_trust.json",
            "--recovery-auth-fd",
            "/tmp/rec_auth.json",
            "--deployment-id",
            "dep-dev23-func",
            "--state",
            "/tmp/recovery.json",
            "--snapshot",
            "/tmp/snapshots/snap-1.json",
        ]);
        let rec_restore = parse_recovery(&rec_restore_args).expect("recovery restore r1");
        assert_eq!(
            rec_restore.recovery_trust,
            Some(Path::new("/tmp/rec_trust.json"))
        );
        assert_eq!(rec_restore.recovery_auth_fd, Some("/tmp/rec_auth.json"));
        assert_eq!(rec_restore.deployment_id, Some("dep-dev23-func"));

        let rec_fd_args = args(&[
            "recovery",
            "reopen",
            "--state",
            "/tmp/recovery.json",
            "--recovery-trust",
            "/tmp/rec_trust.json",
            "--recovery-auth-fd",
            "4",
        ]);
        let rec_fd = parse_recovery(&rec_fd_args).expect("recovery reopen numeric fd");
        assert_eq!(rec_fd.recovery_auth_fd, Some("4"));

        let rec_bad_trust = args(&[
            "recovery",
            "status",
            "--state",
            "/tmp/recovery.json",
            "--recovery-trust",
            "relative/trust.json",
        ]);
        assert!(parse_recovery(&rec_bad_trust).is_none());

        let rec_dup_auth = args(&[
            "recovery",
            "restore",
            "--state",
            "/tmp/recovery.json",
            "--recovery-auth-fd",
            "3",
            "--recovery-auth-fd",
            "4",
        ]);
        assert!(parse_recovery(&rec_dup_auth).is_none());
    }

    #[test]
    fn serve_b23_04_bootstrap_and_worker_flags_parsed_and_validated() {
        let valid_args = args(&[
            "serve",
            "--mode",
            "all",
            "--config",
            "/tmp/cfg.json",
            "--release",
            "/tmp/rel",
            "--release-authorization",
            "/tmp/rel/release-authorization.json",
            "--release-trust",
            "/tmp/rel/release-trust.json",
            "--bootstrap-secrets-dir",
            "/run/dev10-secrets",
            "--byob-custody-root",
            "/private/byob",
        ]);
        let parsed = parse_serve(&valid_args).expect("serve with b23-04 flags");
        assert!(parsed.has_dev23_runtime_flags());
        assert_eq!(
            parsed.bootstrap_secrets_dir,
            Some(Path::new("/run/dev10-secrets"))
        );
        assert_eq!(parsed.byob_custody_root, Some(Path::new("/private/byob")));

        // Relative paths must be rejected.
        let rel_secrets = args(&[
            "serve",
            "--mode",
            "all",
            "--config",
            "/tmp/cfg.json",
            "--release",
            "/tmp/rel",
            "--release-authorization",
            "/tmp/rel/release-authorization.json",
            "--release-trust",
            "/tmp/rel/release-trust.json",
            "--bootstrap-secrets-dir",
            "relative/secrets",
        ]);
        assert!(parse_serve(&rel_secrets).is_none());

        let rel_custody = args(&[
            "serve",
            "--mode",
            "all",
            "--config",
            "/tmp/cfg.json",
            "--release",
            "/tmp/rel",
            "--release-authorization",
            "/tmp/rel/release-authorization.json",
            "--release-trust",
            "/tmp/rel/release-trust.json",
            "--byob-custody-root",
            "relative/byob",
        ]);
        assert!(parse_serve(&rel_custody).is_none());

        // Duplicate flags must be rejected.
        let dup_secrets = args(&[
            "serve",
            "--mode",
            "all",
            "--config",
            "/tmp/cfg.json",
            "--release",
            "/tmp/rel",
            "--release-authorization",
            "/tmp/rel/release-authorization.json",
            "--release-trust",
            "/tmp/rel/release-trust.json",
            "--bootstrap-secrets-dir",
            "/run/dev10-secrets",
            "--bootstrap-secrets-dir",
            "/run/dev10-secrets-2",
        ]);
        assert!(parse_serve(&dup_secrets).is_none());

        let dup_custody = args(&[
            "serve",
            "--mode",
            "all",
            "--config",
            "/tmp/cfg.json",
            "--release",
            "/tmp/rel",
            "--release-authorization",
            "/tmp/rel/release-authorization.json",
            "--release-trust",
            "/tmp/rel/release-trust.json",
            "--byob-custody-root",
            "/private/byob",
            "--byob-custody-root",
            "/private/byob-2",
        ]);
        assert!(parse_serve(&dup_custody).is_none());
    }
}

#[cfg(test)]
mod live_activation_cli_tests {
    use super::*;

    #[test]
    fn pilot_uses_existing_server_without_synthetic_session_adapter() {
        let args: Vec<OsString> = [
            "serve",
            "--mode",
            "all",
            "--config",
            "/isolated/config.json",
            "--release",
            "/isolated/release",
            "--release-authorization",
            "/isolated/authorization",
            "--release-trust",
            "/isolated/trust",
        ]
        .into_iter()
        .map(OsString::from)
        .collect();
        let parsed = parse_serve(&args).unwrap();
        assert!(parsed.functional_session_adapter.is_none());
        assert!(!parsed.has_dev23_runtime_flags());
        assert!(uses_operational_server(&parsed, "pilot"));
        assert!(!uses_operational_server(&parsed, "synthetic"));
    }
}

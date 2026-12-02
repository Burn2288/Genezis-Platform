use std::env;
use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::ExitCode;

const EX_USAGE: u8 = 64;
const EX_INVALID: u8 = 78;
const HELP: &str = "genezis-core — installed release verification\n\n\
Usage: genezis-core --help | --version\n\
       genezis-core artifact verify --manifest release.json --authorization AUTH_FILE --release-trust ABS_FILE\n\
       genezis-core serve --mode ingress|worker|all --config ABS_PATH --release ABS_PATH --release-authorization AUTH_FILE --release-trust ABS_FILE\n\n\
Options:\n  -h, --help     Show this help\n  -V, --version  Show the package version\n\n\
Verification uses independently provisioned installed context and current trust.\n\
Static configuration validation is available to the Rust harness only.\n\
Serve performs ordered prerequisites only; unavailable provisioning keeps application NOT_READY.\n\
Listeners, application admission and readiness are not implemented.\n";
const USAGE_ERROR: &str = "genezis-core: unsupported arguments; see genezis-core --help.\n\
No startup was performed.\n";
const INVALID: &str = "genezis-core: RELEASE_INVALID\n";

struct VerifyArgs<'a> {
    authorization: &'a Path,
    release_trust: &'a Path,
}
fn normalized_path(path: &str) -> bool {
    !path.contains('\\')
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
fn parse_verify(args: &[OsString]) -> Option<VerifyArgs<'_>> {
    if args.len() != 8 || args[0] != "artifact" || args[1] != "verify" {
        return None;
    }
    let mut manifest = false;
    let mut authorization = None;
    let mut release_trust = None;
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
            _ => return None,
        }
    }
    manifest.then_some(VerifyArgs {
        authorization: authorization?,
        release_trust: release_trust?,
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
struct ServeArgs<'a> {
    mode: &'a str,
    config: &'a Path,
    manifest: &'a Path,
    authorization: &'a Path,
    release_trust: &'a Path,
}
fn parse_serve(args: &[OsString]) -> Option<ServeArgs<'_>> {
    if args.len() != 11 || args[0] != "serve" {
        return None;
    }
    let (mut mode, mut config, mut manifest, mut authorization, mut release_trust) =
        (None, None, None, None, None);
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
            _ => return None,
        }
    }
    Some(ServeArgs {
        mode: mode?,
        config: config?,
        manifest: manifest?,
        authorization: authorization?,
        release_trust: release_trust?,
    })
}
fn serve(args: ServeArgs<'_>) -> ExitCode {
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
            return ExitCode::from(70);
        }
    };
    let release = ReleasePort::SelectedInstalled {
        manifest: args.manifest,
        authorization: args.authorization,
        release_trust: args.release_trust,
    };
    // There is no accepted protected provisioning source for current secret
    // epoch or DB target/CA policy. CLI/env/config must not manufacture either.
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
            // Even a future source-authorized DB preparation is not serve authority.
            let _ = io::stderr()
                .lock()
                .write_all(b"genezis-core: NOT_READY:FURTHER_AUTHORITY_UNAVAILABLE\n");
            ExitCode::from(69)
        }
    }
}
fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if let Some(parsed) = parse_serve(&args) {
        return serve(parsed);
    }
    let output = match args.as_slice() {
        [arg] if arg == "--help" || arg == "-h" => HELP,
        [arg] if arg == "--version" || arg == "-V" => {
            concat!("genezis-core ", env!("CARGO_PKG_VERSION"), "\n")
        }
        _ => match parse_verify(&args) {
            Some(parsed) if verify_installed(&parsed) => "RELEASE_VALID\n",
            Some(_) => {
                let _ = io::stderr().lock().write_all(INVALID.as_bytes());
                return ExitCode::from(EX_INVALID);
            }
            None => {
                // Never echo caller-selected paths, arbitrary arguments or OS errors.
                let _ = io::stderr().lock().write_all(USAGE_ERROR.as_bytes());
                return ExitCode::from(EX_USAGE);
            }
        },
    };
    match io::stdout().lock().write_all(output.as_bytes()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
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
        // Existing artifact command parsing remains a separate exact CLI verb.
        assert!(parse_verify(&input()).is_none());
    }
}

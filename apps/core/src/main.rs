use std::env;
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

const EX_USAGE: u8 = 64;
const EX_INVALID: u8 = 78;
const HELP: &str = "genezis-core — installed release verification\n\n\
Usage: genezis-core --help | --version\n\
       genezis-core artifact verify --manifest release.json --authorization AUTH_FILE --release-trust ABS_FILE\n\n\
Options:\n  -h, --help     Show this help\n  -V, --version  Show the package version\n\n\
Verification uses independently provisioned installed context and current trust.\n\
Static configuration validation is available to the Rust harness only.\n\
Serving, startup, listeners, database access and readiness are not implemented.\n";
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
fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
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

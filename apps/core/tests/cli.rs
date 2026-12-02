use std::process::Command;

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_genezis-core"))
        .args(args)
        .output()
        .expect("execute built genezis-core")
}

#[test]
fn help_and_version_are_information_only() {
    for flag in ["--help", "-h"] {
        let output = run(&[flag]);
        assert!(output.status.success());
        assert!(output.stderr.is_empty());
        let help = String::from_utf8(output.stdout).unwrap();
        assert!(help.contains("Usage: genezis-core --help | --version"));
        assert!(help.contains("readiness are not implemented"));
    }
    for flag in ["--version", "-V"] {
        let output = run(&[flag]);
        assert!(output.status.success());
        assert!(output.stderr.is_empty());
        assert_eq!(
            output.stdout,
            concat!("genezis-core ", env!("CARGO_PKG_VERSION"), "\n").as_bytes()
        );
    }
}

#[test]
fn unsupported_invocations_fail_with_usage_without_echoing_arguments() {
    for args in [
        vec![],
        vec!["serve"],
        vec!["serve", "--help"],
        vec!["--help", "serve"],
        vec!["--version", "extra"],
        vec!["--help", "--version"],
        vec!["config", "check"],
        vec!["--config", "/synthetic/not-read.json"],
        vec!["--unknown=synthetic-sensitive-value"],
    ] {
        let output = run(&args);
        assert_eq!(output.status.code(), Some(64), "{args:?}");
        assert!(output.stdout.is_empty());
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(error.contains("unsupported arguments"));
        assert!(error.contains("No startup was performed"));
        assert!(!error.contains("synthetic-sensitive-value"));
    }
}

#[cfg(unix)]
#[test]
fn non_utf8_argument_is_usage_error_not_panic() {
    use std::os::unix::ffi::OsStringExt;
    let output = Command::new(env!("CARGO_BIN_EXE_genezis-core"))
        .arg(std::ffi::OsString::from_vec(vec![0xff]))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(64));
    assert!(output.stdout.is_empty());
}

#[test]
fn malformed_artifact_verify_is_usage_error_and_never_echoes_paths() {
    for args in [
        vec!["artifact", "verify"],
        vec!["artifact", "verify", "--help"],
        vec!["artifact", "verify", "--manifest", "release.json"],
        vec![
            "artifact",
            "verify",
            "--manifest",
            "./release.json",
            "--authorization",
            "synthetic-sensitive-auth",
            "--release-trust",
            "/synthetic/trust",
        ],
        vec![
            "artifact",
            "verify",
            "--manifest",
            "release.json",
            "--authorization",
            "synthetic-sensitive-auth",
            "--release-trust",
            "relative-trust",
        ],
        vec![
            "artifact",
            "verify",
            "--manifest",
            "release.json",
            "--authorization",
            "synthetic-sensitive-auth",
            "--authorization",
            "duplicate",
        ],
    ] {
        let output = run(&args);
        assert_eq!(output.status.code(), Some(64));
        assert!(output.stdout.is_empty());
        assert_eq!(output.stderr, b"genezis-core: unsupported arguments; see genezis-core --help.\nNo startup was performed.\n");
    }
}

#[test]
fn malformed_authorization_paths_are_usage_errors() {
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
    ] {
        let output = run(&[
            "artifact",
            "verify",
            "--manifest",
            "release.json",
            "--authorization",
            path,
            "--release-trust",
            "/synthetic/trust",
        ]);
        assert_eq!(output.status.code(), Some(64));
        assert!(output.stdout.is_empty());
        assert_eq!(output.stderr, b"genezis-core: unsupported arguments; see genezis-core --help.\nNo startup was performed.\n");
    }
}

#[cfg(unix)]
#[test]
fn non_utf8_authorization_path_is_usage_error_not_panic() {
    use std::os::unix::ffi::OsStringExt;
    let output = Command::new(env!("CARGO_BIN_EXE_genezis-core"))
        .args([
            "artifact",
            "verify",
            "--manifest",
            "release.json",
            "--authorization",
        ])
        .arg(std::ffi::OsString::from_vec(vec![0xff]))
        .args(["--release-trust", "/synthetic/trust"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(64));
    assert!(output.stdout.is_empty());
}

#[test]
fn normalized_missing_authorization_with_spaces_is_release_invalid() {
    let missing = std::env::temp_dir().join(format!(
        "genezis-s4-missing-{}-authorization file",
        std::process::id()
    ));
    assert!(!missing.exists());
    let output = Command::new(env!("CARGO_BIN_EXE_genezis-core"))
        .args([
            "artifact",
            "verify",
            "--manifest",
            "release.json",
            "--authorization",
        ])
        .arg(missing)
        .args(["--release-trust", "/synthetic/trust"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(78));
    assert!(output.stdout.is_empty());
    assert_eq!(output.stderr, b"genezis-core: RELEASE_INVALID\n");
}

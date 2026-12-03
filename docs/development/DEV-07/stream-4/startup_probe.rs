//! External native probe: production runtime rlib, actual installed verification,
//! actual mounted secrets and S1/S2/S3 PG checks. No cfg(test) success port.
use genezis_runtime::{
    config_snapshot::{
        ReleasePort, SecretPort, SnapshotError, prepare_startup, prepare_startup_postgres,
    },
    postgres::startup::{ConnectionPolicy, DatabaseProgress, StartupBlocker},
    postgres::{PrimaryTarget, TlsPolicy},
};
use std::path::Path;
fn main() {
    let case = std::env::args().nth(1).expect("case");
    let config_path = match case.as_str() {
        "mismatch" => "/inputs/mismatch.json",
        "bad_credential" => "/inputs/bad.json",
        "unavailable" => "/inputs/unavailable.json",
        _ => "/inputs/config.json",
    };
    let bytes = std::fs::read(config_path).unwrap();
    let auth = if case == "expired" {
        "/inputs/expired.json"
    } else {
        "/inputs/authorization.json"
    };
    let manifest = if case == "wrong_manifest" {
        "/untrusted/release.json"
    } else {
        "/opt/genezis/release/release.json"
    };
    let release = ReleasePort::SelectedInstalled {
        manifest: Path::new(manifest),
        authorization: Path::new(auth),
        release_trust: Path::new("/etc/genezis/release-trust/registry.json"),
    };
    let target = PrimaryTarget::new(
        "dev07-pg",
        if case == "unavailable" { 6543 } else { 5432 },
        "synthetic",
    )
    .unwrap();
    let tls = TlsPolicy::verify_full(&std::fs::read("/inputs/ca.pem").unwrap()).unwrap();
    let policy = ConnectionPolicy::new(target, tls, "synthetic", &["public"]).unwrap();
    let mut secrets = SecretPort::mounted("1".parse().unwrap());
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let selected_policy = if case == "no_policy" {
        None
    } else {
        Some(&policy)
    };
    let error = rt
        .block_on(prepare_startup_postgres(
            &bytes,
            None,
            &release,
            &mut secrets,
            selected_policy,
        ))
        .err()
        .expect("NOT_READY required");
    let (progress, blocker) = match case.as_str() {
        "mismatch" | "wrong_manifest" | "expired" => (
            DatabaseProgress::NotConnected,
            StartupBlocker::Snapshot(SnapshotError::ReleaseInvalid),
        ),
        "bad_credential" | "unavailable" => (
            DatabaseProgress::NotConnected,
            StartupBlocker::DatabaseUnavailable,
        ),
        "compatible" => (
            DatabaseProgress::PrerequisitesVerified,
            StartupBlocker::DatabaseAuthorityUnavailable,
        ),
        "in_progress" => (
            DatabaseProgress::Connected,
            StartupBlocker::MigrationInProgress,
        ),
        "checksum_drift" => (
            DatabaseProgress::Connected,
            StartupBlocker::MigrationInvalid,
        ),
        "no_policy" => (
            DatabaseProgress::NotConnected,
            StartupBlocker::DatabaseAuthorityUnavailable,
        ),
        _ => (
            DatabaseProgress::Connected,
            StartupBlocker::SchemaIncompatible,
        ),
    };
    eprintln!(
        "observed_progress={:?};observed_blocker={:?}",
        error.database_progress(),
        error.blocker()
    );
    assert_eq!(error.database_progress(), progress);
    assert_eq!(error.blocker(), blocker);
    if case == "root_history" {
        secrets
            .revoke(&"1".parse().unwrap(), "2".parse().unwrap())
            .unwrap();
        let changed = String::from_utf8(bytes.clone())
            .unwrap()
            .replace("/run/genezis-s5/secrets", "/nonexistent/s4-other-root");
        for value in [
            changed.clone(),
            changed.replace("file:///database?version=1", "file:///database?version=999"),
        ] {
            assert!(matches!(
                prepare_startup(value.as_bytes(), None, &release, &mut secrets),
                Err(SnapshotError::RestartRequired)
            ));
            assert_eq!(
                secrets.revoke(&"2".parse().unwrap(), "1".parse().unwrap()),
                Err(SnapshotError::SecretUnavailable)
            );
        }
        let again = rt
            .block_on(prepare_startup_postgres(
                &bytes,
                None,
                &release,
                &mut secrets,
                Some(&policy),
            ))
            .err()
            .unwrap();
        assert_eq!(again.database_progress(), DatabaseProgress::Connected);
        assert_eq!(again.blocker(), StartupBlocker::SchemaIncompatible);
        secrets
            .revoke(&"2".parse().unwrap(), "3".parse().unwrap())
            .unwrap();
        assert_eq!(
            secrets.revoke(&"3".parse().unwrap(), "1".parse().unwrap()),
            Err(SnapshotError::SecretUnavailable)
        );
    }
    println!("case={case};progress={progress:?};blocker={blocker:?};ready=false");
}

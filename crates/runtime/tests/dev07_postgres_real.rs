//! Actual PG16.8 qualification. Only debug feature harness; no product authority.
#![cfg(all(
    target_os = "linux",
    feature = "dev07-isolated-harness",
    debug_assertions
))]
use genezis_contracts::{OpaqueId, PositiveInteger};
use genezis_runtime::{
    config_snapshot::{ReleasePort, SecretPort, prepare_startup_postgres},
    postgres::{
        ConnectionParameters, DbError, PostgresConnection, PrimaryTarget, TlsPolicy,
        inspection::{InspectionRequest, PermissionProfile, inspect_database},
        migration::{MigrationError, MigrationState, isolated},
        startup::{ConnectionPolicy, DatabaseProgress, StartupBlocker},
    },
    secret_resolver::{SecretRef, SecretResolver},
};
use serde::Deserialize;
use std::{
    path::Path,
    str::FromStr,
    time::{Duration, Instant},
};
#[derive(Deserialize)]
struct Case {
    id: String,
    kind: String,
    phase0: String,
    #[serde(default)]
    expected: String,
    #[serde(default)]
    version: u64,
    #[serde(default)]
    compatible: bool,
}
fn epoch() -> PositiveInteger {
    "1".parse().unwrap()
}
fn credential(name: &str) -> genezis_runtime::secret_resolver::SecretValue {
    let mut r =
        SecretResolver::open(Path::new("/run/dev07/secrets"), epoch()).expect("isolated root");
    r.resolve(
        &SecretRef::parse(&format!("file:///{name}?version=1")).unwrap(),
        &epoch(),
    )
    .expect("isolated credential")
}
fn policy(name: &str, port: u16, ca: &str) -> (PrimaryTarget, TlsPolicy) {
    (
        PrimaryTarget::new(name, port, "synthetic").unwrap(),
        TlsPolicy::verify_full(&std::fs::read(ca).unwrap()).unwrap(),
    )
}
async fn connect() -> PostgresConnection {
    let (t, p) = policy("dev07-s1-db", 5432, "/inputs/ca.pem");
    PostgresConnection::connect(
        ConnectionParameters::from_resolved(&credential("database"), &t, &p).unwrap(),
    )
    .await
    .expect("isolated TLS connection")
}
fn release() -> isolated::FixtureRelease {
    let probe = genezis_runtime::installed_release_verifier::verify_installed_release(
        Path::new("/inputs/authorization.json"),
        Path::new("/etc/genezis/release-trust/registry.json"),
    );
    if let Err(error) = probe {
        println!("DEV07_RELEASE_REFUSAL {error:?}");
    }
    isolated::verify_fixture_release(
        Path::new("/inputs/authorization.json"),
        Path::new("/etc/genezis/release-trust/registry.json"),
    )
    .expect("actual installed signed release")
}
#[tokio::test]
#[ignore = "requires exact PG16.8 TLS isolated signed installed release and real UID10001 files"]
async fn dev07_real_postgresql_matrix() {
    let case: Case = serde_json::from_slice(&std::fs::read("/inputs/case.json").unwrap()).unwrap();
    match case.kind.as_str() {
        "diagnostics" => {
            let (t, p) = policy("dev07-s1-db", 5432, "/inputs/ca.pem");
            let secret = credential("database");
            let params = ConnectionParameters::from_resolved(&secret, &t, &p).unwrap();
            for text in [
                format!("{t:?}"),
                format!("{p:?}"),
                format!("{params:?}"),
                format!(
                    "{} {:?}",
                    DbError::ConnectionFailed,
                    DbError::InvalidCredential
                ),
            ] {
                secret.expose(|raw| {
                    assert!(!text.contains(raw));
                    let u = url::Url::parse(raw).unwrap();
                    assert!(!text.contains(u.password().unwrap()));
                });
            }
            let c = PostgresConnection::connect(params).await.unwrap();
            c.close().await.unwrap();
        }
        "connect" | "ambient" => {
            if case.kind == "ambient" {
                assert!(
                    std::env::var("DEV07_AMBIENT_CHALLENGE").ok().as_deref() == Some("present"),
                    "AMBIENT_CHALLENGE_ABSENT"
                );
                for key in [
                    "PGHOST",
                    "PGPORT",
                    "PGUSER",
                    "PGPASSWORD",
                    "PGDATABASE",
                    "PGSSLROOTCERT",
                    "PGSSLCERT",
                    "PGSSLKEY",
                    "PGSSLMODE",
                    "PGAPPNAME",
                    "PGOPTIONS",
                    "PGSERVICE",
                    "PGSERVICEFILE",
                    "PGPASSFILE",
                ] {
                    assert!(
                        std::env::var(key).ok().as_deref() == Some("UNTRUSTED_AMBIENT_VALUE"),
                        "AMBIENT_CHALLENGE_INCOMPLETE"
                    );
                }
                assert!(
                    std::env::var("HOME").ok().as_deref() == Some("/inputs/untrusted-home"),
                    "AMBIENT_HOME_ABSENT"
                );
                assert!(Path::new("/inputs/untrusted-home/.pgpass").is_file());
                println!("DEV07_AMBIENT_CHALLENGE_PRESENT true");
            }
            let c = connect().await;
            c.close().await.expect("close");
        }
        "wrong_password" | "wrong_ca" | "wrong_name" | "unavailable" | "expired" | "no_tls" => {
            let name = if case.kind == "wrong_name" {
                "wrong-name"
            } else {
                "dev07-s1-db"
            };
            let port = if case.kind == "unavailable" { 1 } else { 5432 };
            let ca = if case.kind == "wrong_ca" {
                "/inputs/wrong-ca.pem"
            } else {
                "/inputs/ca.pem"
            };
            let (t, p) = policy(name, port, ca);
            let secret = credential(if case.kind == "wrong_password" {
                "bad_database"
            } else if case.kind == "wrong_name" {
                "wrong_name_database"
            } else if case.kind == "unavailable" {
                "unavailable_database"
            } else {
                "database"
            });
            let params =
                ConnectionParameters::from_resolved(&secret, &t, &p).expect("typed parameters");
            assert!(
                matches!(
                    PostgresConnection::connect(params).await,
                    Err(DbError::ConnectionFailed)
                ),
                "TLS/credential/availability rejection"
            );
        }
        "query_options" => {
            let (t, p) = policy("dev07-s1-db", 5432, "/inputs/ca.pem");
            assert!(matches!(
                ConnectionParameters::from_resolved(&credential("query_database"), &t, &p),
                Err(DbError::InvalidCredential)
            ));
        }
        "inspection_mismatch" => {
            use genezis_runtime::postgres::inspection::{ObservationMatch, ProductionAdmission};
            let mut c = connect().await;
            let d = OpaqueId::try_from(
                if case.expected == "deployment" {
                    "other-deployment"
                } else {
                    "S5-dev05-synthetic"
                }
                .to_owned(),
            )
            .unwrap();
            let checksum = if case.expected == "phase0" {
                "b".repeat(64)
            } else {
                case.phase0.clone()
            };
            let request = InspectionRequest::new(
                if case.expected == "database" {
                    "other_database"
                } else {
                    "synthetic"
                },
                &d,
                &checksum,
                PermissionProfile::Runtime,
                &["public"],
            )
            .unwrap();
            let x = inspect_database(&mut c, &request).await.unwrap();
            assert!(match case.expected.as_str() {
                "database" => x.database_name_match() == ObservationMatch::Mismatch,
                "deployment" => x.deployment_match() == ObservationMatch::Mismatch,
                "phase0" => x.phase0_checksum_match() == ObservationMatch::Mismatch,
                _ => false,
            });
            assert!(
                x.production_admission() == ProductionAdmission::DescriptorAuthorityUnavailable
            );
            c.close().await.unwrap();
        }
        "inspection" => {
            use genezis_runtime::postgres::inspection::{PrivilegeAssessment, ProductionAdmission};
            let mut c = connect().await;
            let profile = match case.expected.split(':').next().unwrap() {
                "install" => PermissionProfile::InstallPhase0,
                "maintenance" => PermissionProfile::MaintenanceMigrate,
                _ => PermissionProfile::Runtime,
            };
            let config: serde_json::Value =
                serde_json::from_slice(&std::fs::read("/inputs/config.json").unwrap()).unwrap();
            let deployment =
                OpaqueId::try_from(config["deployment_id"].as_str().unwrap().to_owned()).unwrap();
            let r = InspectionRequest::new(
                "synthetic",
                &deployment,
                &case.phase0,
                profile,
                &["public"],
            )
            .unwrap();
            let observed = inspect_database(&mut c, &r)
                .await
                .expect("read-only inspection");
            if case.expected.ends_with(":denied") {
                assert!(
                    observed.privileges() == PrivilegeAssessment::Denied,
                    "excess privilege denied"
                );
            } else {
                assert!(
                    format!("{:?}", observed.state()) == case.expected.split(':').nth(1).unwrap(),
                    "database state"
                );
                assert!(
                    observed.privileges() == PrivilegeAssessment::WithinObservedProfile,
                    "actual profile"
                );
            }
            assert!(
                observed.production_admission()
                    == ProductionAdmission::DescriptorAuthorityUnavailable
            );
            c.close().await.unwrap();
        }
        "schema" => {
            let mut c = connect().await;
            let r = release();
            let observed = isolated::inspect_fixture(&mut c, &r).await;
            match &observed {
                Ok(x) => println!(
                    "DEV07_SCHEMA_OBSERVATION version={} state={:?} compatible={}",
                    x.current_version(),
                    x.state(),
                    x.require_serve_compatible().is_ok()
                ),
                Err(e) => println!("DEV07_SCHEMA_REFUSAL {e:?}"),
            };
            if case.expected.starts_with("error:") {
                assert!(
                    observed
                        .err()
                        .is_some_and(|e| format!("{e:?}") == case.expected[6..]),
                    "ledger error classification"
                );
            } else {
                let observed = observed.expect("ledger observation");
                assert!(observed.current_version() == case.version);
                assert!(format!("{:?}", observed.state()) == case.expected);
                assert!(observed.require_serve_compatible().is_ok() == case.compatible);
            }
            c.close().await.unwrap();
        }
        "release_denied" => {
            assert!(
                isolated::verify_fixture_release(
                    Path::new("/inputs/authorization.json"),
                    Path::new("/etc/genezis/release-trust/registry.json")
                )
                .is_err()
            );
        }
        "live_lock" => {
            let mut c1 = connect().await;
            let mut c2 = connect().await;
            let r = release();
            let lock = isolated::acquire_fixture_lock(&mut c1, &r).await.unwrap();
            let x = isolated::inspect_fixture(&mut c2, &r).await.unwrap();
            assert!(x.state() == MigrationState::InProgress);
            assert!(matches!(
                x.require_serve_compatible(),
                Err(MigrationError::InProgress)
            ));
            lock.release().await.unwrap();
            c1.close().await.unwrap();
            c2.close().await.unwrap();
        }
        "production_denial" => {
            let mut c = connect().await;
            assert!(matches!(
                isolated::production_denial_fixture(&mut c, &release()).await,
                Err(MigrationError::AuthorityUnavailable)
            ));
            c.close().await.unwrap();
        }
        "migration" => {
            let mut c = connect().await;
            let r = release();
            let observed = isolated::apply_next_fixture(&mut c, &r).await;
            if case.expected == "Applied" {
                let x = observed.expect("atomic migration");
                assert!(
                    x.current_version() == (if case.version == 0 { 1 } else { case.version })
                        && x.state() == MigrationState::Applied
                );
            } else {
                assert!(
                    observed
                        .err()
                        .is_some_and(|e| format!("{e:?}") == case.expected),
                    "restricted operation error"
                );
            }
            c.close().await.unwrap();
        }
        "lock" => {
            let mut first = connect().await;
            let mut second = connect().await;
            let r = release();
            let held = isolated::acquire_fixture_lock(&mut first, &r)
                .await
                .expect("first real lock");
            let now = Instant::now();
            let second_lock = isolated::acquire_fixture_lock(&mut second, &r).await;
            assert!(matches!(second_lock, Err(MigrationError::LockTimeout)));
            drop(second_lock);
            assert!(
                now.elapsed() >= Duration::from_secs(29) && now.elapsed() < Duration::from_secs(38),
                "actual30s lock timeout"
            );
            held.release().await.unwrap();
            isolated::acquire_fixture_lock(&mut second, &r)
                .await
                .expect("lock released")
                .release()
                .await
                .unwrap();
            first.close().await.unwrap();
            second.close().await.unwrap();
        }
        "startup" | "startup_dbdown" | "startup_mismatch" | "phase0_tamper" => {
            let bytes = std::fs::read("/inputs/config.json").unwrap();
            let rp = ReleasePort::Installed {
                authorization: Path::new("/inputs/authorization.json"),
                release_trust: Path::new("/etc/genezis/release-trust/registry.json"),
            };
            let mut secrets = SecretPort::mounted(epoch());
            let (t, p) = policy(
                "dev07-s1-db",
                if case.kind == "startup_dbdown" {
                    1
                } else {
                    5432
                },
                "/inputs/ca.pem",
            );
            let cp = ConnectionPolicy::new(t, p, "synthetic", &["public"]).unwrap();
            let outcome =
                prepare_startup_postgres(&bytes, None, &rp, &mut secrets, Some(&cp)).await;
            let e = match outcome {
                Err(e) => e,
                Ok(_) => panic!("unexpected startup admission"),
            };
            if !matches!(case.kind.as_str(), "startup" | "startup_dbdown") {
                assert!(matches!(
                    e.blocker(),
                    StartupBlocker::Snapshot(
                        genezis_runtime::config_snapshot::SnapshotError::ReleaseInvalid
                    )
                ));
                assert!(e.database_progress() == DatabaseProgress::NotConnected);
            } else {
                assert!(
                    format!("{:?}", e.blocker()) == case.expected,
                    "startup stage"
                );
            }
        }
        _ => panic!("unknown finite qualification case"),
    }
    println!("DEV07_CASE_PASS {}", case.id);
}

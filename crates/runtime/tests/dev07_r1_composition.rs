//! Corrected same-database signed-executor/startup composition; real PG only.
#![cfg(all(
    target_os = "linux",
    feature = "dev07-isolated-harness",
    debug_assertions
))]
use genezis_contracts::OpaqueId;
use genezis_runtime::{
    config_snapshot::{ReleasePort, SecretPort, prepare_startup_postgres},
    postgres::{
        ConnectionParameters, PostgresConnection, PrimaryTarget, TlsPolicy,
        inspection::{
            DatabaseState, InspectionIssue, InspectionRequest, ObservationMatch, PermissionProfile,
            PrivilegeAssessment, ProductionAdmission, inspect_database,
        },
        migration::{MigrationState, isolated},
        startup::{ConnectionPolicy, DatabaseProgress, StartupBlocker},
    },
    secret_resolver::{SecretRef, SecretResolver},
};
use std::path::Path;
fn credential(key: &str) -> genezis_runtime::secret_resolver::SecretValue {
    let epoch = "1".parse().unwrap();
    SecretResolver::open(Path::new("/run/dev07/secrets"), epoch)
        .unwrap()
        .resolve(
            &SecretRef::parse(&format!("file:///{key}?version=1")).unwrap(),
            &"1".parse().unwrap(),
        )
        .unwrap()
}
fn policy() -> (PrimaryTarget, TlsPolicy) {
    (
        PrimaryTarget::new("dev07-s1-db", 5432, "synthetic").unwrap(),
        TlsPolicy::verify_full(&std::fs::read("/inputs/ca.pem").unwrap()).unwrap(),
    )
}
async fn connect(key: &str) -> PostgresConnection {
    let (target, tls) = policy();
    PostgresConnection::connect(
        ConnectionParameters::from_resolved(&credential(key), &target, &tls).unwrap(),
    )
    .await
    .unwrap()
}
fn release() -> isolated::FixtureRelease {
    isolated::verify_fixture_release(
        Path::new("/inputs/authorization.json"),
        Path::new("/etc/genezis/release-trust/registry.json"),
    )
    .expect("actual installed signed verification chain")
}
#[test]
#[ignore = "requires actual corrected source disposable PG16.8 signed installed release and separate runtime/migration credentials"]
fn dev07_r1_composition() {
    tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async {
        let stage: serde_json::Value=serde_json::from_slice(&std::fs::read("/tools/r1-stage.json").unwrap()).unwrap();
        let stage=stage["stage"].as_str().unwrap();
        let public: serde_json::Value=serde_json::from_slice(&std::fs::read("/tools/r1-public.json").unwrap()).unwrap();
        let config=std::fs::read("/inputs/config.json").unwrap();
        let value: serde_json::Value=serde_json::from_slice(&config).unwrap();
        let deployment=OpaqueId::try_from(value["deployment_id"].as_str().unwrap().to_owned()).unwrap();
        let request=InspectionRequest::new("synthetic",&deployment,public["phase0_sha256"].as_str().unwrap(),PermissionProfile::Runtime,&["public"]).unwrap();
        match stage {
            "baseline" => {
                let mut connection=connect("database").await;
                let observed=inspect_database(&mut connection,&request).await.unwrap();
                assert_eq!(observed.state(),DatabaseState::Phase0Ready);
                assert_eq!(observed.database_name_match(),ObservationMatch::Matches);
                assert_eq!(observed.deployment_match(),ObservationMatch::Matches);
                assert_eq!(observed.phase0_checksum_match(),ObservationMatch::Matches);
                assert_eq!(observed.privileges(),PrivilegeAssessment::WithinObservedProfile);
                assert!(observed.issues().is_empty());
                println!("R1_BASELINE phase0=Phase0Ready runtime_privileges=WithinObservedProfile issues=none");
                connection.close().await.unwrap();
            }
            "migration" => {
                let verified=release();
                println!("R1_REAL_SIGNED_INSTALLED_VERIFICATION true");
                let mut connection=connect("migration_database").await;
                let result=isolated::apply_next_fixture(&mut connection,&verified).await.expect("existing signed isolated executor commits");
                assert_eq!(result.current_version(),1);assert_eq!(result.state(),MigrationState::Applied);result.require_serve_compatible().unwrap();
                println!("R1_REAL_EXECUTOR_COMMITTED version=1 state=Applied compatible=true");
                connection.close().await.unwrap();
            }
            "r2-admission" => {
                let spec:serde_json::Value=serde_json::from_slice(&std::fs::read("/tools/spec.json").unwrap()).unwrap();
                let verified=release();
                let mut connection=connect("migration_database").await;
                let result=isolated::apply_next_fixture(&mut connection,&verified).await;
                if spec["accept"].as_bool().unwrap() {
                    let observed=result.expect("representable signed SQL commits");
                    assert_eq!(observed.current_version(),1);assert_eq!(observed.state(),MigrationState::Applied);observed.require_serve_compatible().unwrap();
                    println!("R2_ADMISSION outcome=Applied release_verified=true version=1");
                } else {
                    assert!(matches!(result,Err(genezis_runtime::postgres::migration::MigrationError::UnsupportedSql)),"unrepresentable signed SQL rejected before execution");
                    println!("R2_ADMISSION outcome=UnsupportedSql release_verified=true");
                }
                connection.close().await.unwrap();
                println!("R2_ADMISSION_CASE_PASS {}",spec["id"].as_str().unwrap());
            }
            "startup" | "cancel" | "after-release" => {
                let spec: serde_json::Value=serde_json::from_slice(&std::fs::read("/tools/spec.json").unwrap()).unwrap();
                let (target,tls)=policy();let cp=ConnectionPolicy::new(target,tls,"synthetic",&["public"]).unwrap();
                let rp=ReleasePort::Installed{authorization:Path::new("/inputs/authorization.json"),release_trust:Path::new("/etc/genezis/release-trust/registry.json")};
                let mut secrets=SecretPort::mounted("1".parse().unwrap());
                let now=std::time::Instant::now();
                let future=prepare_startup_postgres(&config,None,&rp,&mut secrets,Some(&cp));
                if stage=="cancel" {
                    assert!(tokio::time::timeout(std::time::Duration::from_secs(5),future).await.is_err(),"real blocked startup must be cancelled");
                    println!("R1_ACTUAL_CANCELLATION elapsed_ms={} ready=false",now.elapsed().as_millis());
                } else {
                    let error=match future.await {Err(error)=>error,Ok(_)=>panic!("unexpected authority/admission")};
                    let expected=spec["expected_blocker"].as_str().unwrap();
                    assert_eq!(format!("{:?}",error.blocker()),expected,"exact startup blocker");
                    let prerequisites=error.database_progress()==DatabaseProgress::PrerequisitesVerified;
                    assert_eq!(prerequisites,spec["expected_prerequisites"].as_bool().unwrap(),"exact database progress");
                    if spec["kind"]=="deadline" {assert!(now.elapsed()>=std::time::Duration::from_secs(29)&&now.elapsed()<std::time::Duration::from_secs(34),"one absolute30s deadline including cleanup");}
                    let manager=genezis_runtime::config_snapshot::SnapshotManager::new();assert!(manager.load().is_err());
                    println!("R1_STARTUP_OBSERVATION blocker={:?} progress={:?} exit={} elapsed_ms={} ready=false snapshot_published=false",error.blocker(),error.database_progress(),error.exit_code(),now.elapsed().as_millis());
                }
                println!("R1_CASE_PASS {}",spec["id"].as_str().unwrap());
            }
            _ => panic!("unrecognized historical probe stage"),
        }
        println!("R1_STAGE_PASS {stage}");
    });
}

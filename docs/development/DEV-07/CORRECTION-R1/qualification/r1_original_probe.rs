//! Separately compiled historical probe. Never part of corrected Cargo discovery.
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
#[ignore = "requires separately pinned historical product and disposable PG16.8 signed fixture"]
fn r1_original_probe() {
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
            "startup" => {
                let mut connection=connect("database").await;
                let observed=inspect_database(&mut connection,&request).await.unwrap();
                assert_eq!(observed.state(),DatabaseState::UnexpectedNonempty);
                assert_eq!(observed.privileges(),PrivilegeAssessment::Incomplete);
                assert_eq!(observed.issues(),&[InspectionIssue::UnexpectedObjects,InspectionIssue::IncompletePrivilegeCoverage]);
                assert_eq!(observed.production_admission(),ProductionAdmission::DescriptorAuthorityUnavailable);
                println!("R1_OLD_CATALOG state=UnexpectedNonempty privileges=Incomplete issues=UnexpectedObjects,IncompletePrivilegeCoverage no_privilege_denial=true");
                let schema=isolated::inspect_fixture(&mut connection,&release()).await.unwrap();
                assert_eq!(schema.current_version(),1);assert_eq!(schema.state(),MigrationState::Applied);schema.require_serve_compatible().unwrap();
                println!("R1_SAME_DB_ACTUAL_LEDGER version=1 state=Applied compatible=true");
                connection.close().await.unwrap();
                let (target,tls)=policy();let cp=ConnectionPolicy::new(target,tls,"synthetic",&["public"]).unwrap();
                let rp=ReleasePort::Installed{authorization:Path::new("/inputs/authorization.json"),release_trust:Path::new("/etc/genezis/release-trust/registry.json")};
                let mut secrets=SecretPort::mounted("1".parse().unwrap());
                let failure=match prepare_startup_postgres(&config,None,&rp,&mut secrets,Some(&cp)).await {
                    Err(error)=>error,Ok(_)=>panic!("historical startup unexpectedly confirmed prerequisites"),
                };
                assert_eq!(failure.database_progress(),DatabaseProgress::Connected);assert_eq!(failure.blocker(),StartupBlocker::DatabaseInvalid);
                println!("R1_ORIGINAL_STARTUP_REFUSAL progress=Connected blocker=DatabaseInvalid exit={} ready=false",failure.exit_code());
            }
            _ => panic!("unrecognized historical probe stage"),
        }
        println!("R1_STAGE_PASS {stage}");
    });
}

use super::lifecycle::*;
use super::*;
use serde_json::{Value, json};

fn fixture() -> Value {
    let mut value = json!({"deployment_id":"s4-dev06-synthetic","region_id":"s4-region","config_version":1,
        "environment":"synthetic","process_mode":"all","secrets_root":"/nonexistent/s4-dev06-secrets",
        "public_origin":"http://127.0.0.1:8080","assets_dir":"/nonexistent/s4-assets","migration_dir":"/nonexistent/s4-migrations",
        "allowed_browser_origins":["http://127.0.0.1:8080"],"webauthn_rp_id":"127.0.0.1",
        "op_public_origin":"https://s4-op.example.invalid","op_bind":"127.0.0.1:8443",
        "op_session_hash_key_version":1,"session_credential_hash_key_version":1});
    for typed in crate::effective_config::Field::ALL {
        let field = typed.as_str();
        if field.ends_with("_ref") {
            value[field] = json!("file:///s4_synthetic_ref?version=1");
        }
        if field.ends_with("_sha256") {
            value[field] = json!("a".repeat(64));
        }
    }
    value
}
fn prepare(value: &Value) -> StartupPreparation {
    prepare_startup(
        &serde_json::to_vec(value).unwrap(),
        Some("all"),
        &ReleasePort::Synthetic(true),
        &mut SecretPort::synthetic(true),
    )
    .unwrap()
}
#[test]
fn full_effective_changes_require_exact_increase_and_static_restart() {
    let first = fixture();
    let prior = prepare(&first);
    let mut next = first.clone();
    next["config_version"] = json!(2);
    next["worker_concurrency"] = json!(5);
    let prepared = prepare(&next);
    assert_eq!(
        classify_changes(prior.snapshot().config(), prepared.snapshot().config())
            .unwrap()
            .fields(),
        &["worker_concurrency"]
    );
    assert_eq!(
        classify_changes(prior.snapshot().config(), prior.snapshot().config()).unwrap_err(),
        SnapshotError::VersionNotIncreasing
    );
    next["secrets_root"] = json!("/nonexistent/other-root");
    assert_eq!(
        classify_changes(
            prior.snapshot().config(),
            prepare(&next).snapshot().config()
        )
        .unwrap_err(),
        SnapshotError::RestartRequired
    );
    next = first.clone();
    next["config_version"] = json!(2);
    next["external_effects_enabled"] = json!(true);
    assert!(matches!(
        prepare_startup(
            &serde_json::to_vec(&next).unwrap(),
            None,
            &ReleasePort::Synthetic(true),
            &mut SecretPort::synthetic(true)
        ),
        Err(SnapshotError::InvalidConfig)
    ));
    let mut explicit = first.clone();
    explicit["config_version"] = json!(2);
    explicit["worker_concurrency"] = json!(4);
    explicit["log_level"] = json!("INFO");
    assert!(
        classify_changes(
            prior.snapshot().config(),
            prepare(&explicit).snapshot().config()
        )
        .unwrap()
        .fields()
        .is_empty()
    );
}
#[test]
fn startup_stages_fail_in_order_without_ready_or_value_echo() {
    let wire = serde_json::to_vec(&fixture()).unwrap();
    assert!(matches!(
        prepare_startup(
            b"s4 invalid synthetic value",
            None,
            &ReleasePort::Unavailable,
            &mut SecretPort::unavailable()
        ),
        Err(SnapshotError::InvalidConfig)
    ));
    assert!(matches!(
        prepare_startup(
            &wire,
            Some("worker"),
            &ReleasePort::Unavailable,
            &mut SecretPort::unavailable()
        ),
        Err(SnapshotError::InvalidConfig)
    ));
    assert!(matches!(
        prepare_startup(
            &wire,
            None,
            &ReleasePort::Unavailable,
            &mut SecretPort::unavailable()
        ),
        Err(SnapshotError::ReleaseUnavailable)
    ));
    assert!(matches!(
        prepare_startup(
            &wire,
            None,
            &ReleasePort::Synthetic(false),
            &mut SecretPort::unavailable()
        ),
        Err(SnapshotError::ReleaseInvalid)
    ));
    assert!(matches!(
        prepare_startup(
            &wire,
            None,
            &ReleasePort::Synthetic(true),
            &mut SecretPort::unavailable()
        ),
        Err(SnapshotError::SecretUnavailable)
    ));
    let prepared = prepare(&fixture());
    assert!(
        prepared
            .remaining_ports()
            .iter()
            .all(|(_, state)| *state == PortState::Unavailable)
    );
    assert_eq!(
        prepared.complete_startup(),
        Err(SnapshotError::DependencyUnavailable)
    );
    assert_eq!(
        format!("{:?}", prepared.snapshot()),
        "ConfigSnapshot([redacted])"
    );
    assert_eq!(
        SnapshotError::SecretUnavailable.to_string(),
        "SECRET_UNAVAILABLE"
    );
}
#[test]
fn snapshot_activation_reload_and_rejection_preserve_old_readers() {
    let store = SnapshotManager::new();
    assert!(matches!(
        store.load(),
        Err(SnapshotError::SnapshotUnavailable)
    ));
    assert_eq!(
        store.activate_initial(prepare(&fixture()), &AuthorityPorts::unavailable()),
        Err(SnapshotError::AuthorityUnavailable)
    );
    assert!(matches!(
        store.load(),
        Err(SnapshotError::SnapshotUnavailable)
    ));
    store
        .activate_initial(prepare(&fixture()), &AuthorityPorts::synthetic())
        .unwrap();
    let old = store.load().unwrap();
    let mut next = fixture();
    next["config_version"] = json!(2);
    next["worker_concurrency"] = json!(5);
    next["queue_per_tenant"] = json!(777);
    assert_eq!(
        store.reload(prepare(&next), &AuthorityPorts::unavailable()),
        Err(SnapshotError::AuthorityUnavailable)
    );
    assert!(std::sync::Arc::ptr_eq(&old, &store.load().unwrap()));
    store
        .reload(prepare(&next), &AuthorityPorts::synthetic())
        .unwrap();
    assert_eq!(old.config().static_config().worker_concurrency(), 4);
    assert_eq!(
        store
            .load()
            .unwrap()
            .config()
            .static_config()
            .worker_concurrency(),
        5
    );
    assert_eq!(
        store
            .load()
            .unwrap()
            .config()
            .static_config()
            .queue_per_tenant(),
        777
    );
    assert_eq!(
        store.reload(prepare(&fixture()), &AuthorityPorts::synthetic()),
        Err(SnapshotError::VersionNotIncreasing)
    );
    next["config_version"] = json!(3);
    next["assets_dir"] = json!("/nonexistent/restart");
    assert_eq!(
        store.reload(prepare(&next), &AuthorityPorts::synthetic()),
        Err(SnapshotError::RestartRequired)
    );
    assert_eq!(
        store
            .load()
            .unwrap()
            .config()
            .static_config()
            .worker_concurrency(),
        5
    );
}
#[test]
fn literal_policy_agrees_with_s2_for_every_field() {
    use crate::effective_config::{Field, FieldClass as C};
    let schema: Value = serde_json::from_str(include_str!(
        "../../../../docs/d2/v2/schemas/deployment-config.schema.json"
    ))
    .unwrap();
    let schema_fields: std::collections::BTreeSet<_> = schema["properties"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    let typed_fields: std::collections::BTreeSet<_> =
        Field::ALL.iter().map(|f| f.as_str()).collect();
    assert_eq!(typed_fields, schema_fields);
    for field in Field::ALL {
        let want = match field.classification() {
            C::Hot => FieldClass::Hot,
            C::Static => FieldClass::Static,
            C::Fixed => FieldClass::Fixed,
            C::Cas => FieldClass::Cas,
        };
        assert_eq!(field_class(field.as_str()), Some(want));
    }
}

#[test]
fn exact_versions_flow_through_effective_config_without_bounded_conversion() {
    fn with_version(token: &str) -> StartupPreparation {
        let wire = serde_json::to_string(&fixture()).unwrap().replacen(
            "\"config_version\":1",
            &format!("\"config_version\":{token}"),
            1,
        );
        prepare_startup(
            wire.as_bytes(),
            None,
            &ReleasePort::Synthetic(true),
            &mut SecretPort::synthetic(true),
        )
        .unwrap()
    }
    let previous = with_version("18446744073709551615");
    let candidate = with_version("18446744073709551616");
    assert!(
        classify_changes(previous.snapshot().config(), candidate.snapshot().config())
            .unwrap()
            .fields()
            .is_empty()
    );
    let equivalent = with_version("184467440737095516160e-1");
    assert_eq!(
        classify_changes(
            candidate.snapshot().config(),
            equivalent.snapshot().config()
        )
        .unwrap_err(),
        SnapshotError::VersionNotIncreasing
    );
    let huge = with_version("1e1000000000");
    assert!(classify_changes(candidate.snapshot().config(), huge.snapshot().config()).is_ok());
    assert_eq!(
        classify_changes(huge.snapshot().config(), candidate.snapshot().config()).unwrap_err(),
        SnapshotError::VersionNotIncreasing
    );
}

#[test]
fn installed_release_and_actual_mounted_secret_ports_fail_closed() {
    let wire = serde_json::to_vec(&fixture()).unwrap();
    let installed = ReleasePort::Installed {
        authorization: std::path::Path::new("/nonexistent/s4-authorization"),
        release_trust: std::path::Path::new("/nonexistent/s4-trust"),
    };
    assert!(matches!(
        prepare_startup(&wire, None, &installed, &mut SecretPort::unavailable()),
        Err(SnapshotError::ReleaseInvalid) | Err(SnapshotError::ReleaseUnavailable)
    ));
    let mut secrets = SecretPort::mounted("1".parse().unwrap());
    assert!(matches!(
        prepare_startup(&wire, None, &ReleasePort::Synthetic(false), &mut secrets),
        Err(SnapshotError::ReleaseInvalid)
    ));
    assert!(matches!(
        prepare_startup(&wire, None, &ReleasePort::Synthetic(true), &mut secrets),
        Err(SnapshotError::SecretUnavailable)
    ));
}

#[test]
fn verified_deployment_binding_is_exact_and_precedes_secret_resolution() {
    // These synthetic release ports exercise lifecycle ordering only. Actual
    // protected-context/signature custody is covered by external R2 acceptance.
    for id in [" s4 opaque deployment ", "s4-é", "s4-e\u{301}"] {
        let mut value = fixture();
        value["deployment_id"] = json!(id);
        let wire = serde_json::to_vec(&value).unwrap();
        assert!(
            prepare_startup(
                &wire,
                None,
                &ReleasePort::SyntheticDeployment(id),
                &mut SecretPort::synthetic(true),
            )
            .is_ok()
        );
        assert!(matches!(
            prepare_startup(
                &wire,
                None,
                &ReleasePort::SyntheticDeployment("different synthetic deployment"),
                &mut SecretPort::unavailable(),
            ),
            Err(SnapshotError::ReleaseInvalid)
        ));
    }
    let mut value = fixture();
    value["deployment_id"] = json!(" s4 opaque deployment ");
    let wire = serde_json::to_vec(&value).unwrap();
    assert!(matches!(
        prepare_startup(
            &wire,
            None,
            &ReleasePort::SyntheticDeployment("s4 opaque deployment"),
            &mut SecretPort::synthetic(true),
        ),
        Err(SnapshotError::ReleaseInvalid)
    ));
    value["deployment_id"] = json!("s4-é");
    assert!(matches!(
        prepare_startup(
            &serde_json::to_vec(&value).unwrap(),
            None,
            &ReleasePort::SyntheticDeployment("s4-e\u{301}"),
            &mut SecretPort::synthetic(true),
        ),
        Err(SnapshotError::ReleaseInvalid)
    ));
    assert_eq!(SnapshotError::ReleaseInvalid.to_string(), "RELEASE_INVALID");
    assert_eq!(
        format!("{:?}", SnapshotError::ReleaseInvalid),
        "ReleaseInvalid"
    );
}

#[test]
#[cfg(target_os = "linux")]
fn pinned_root_guard_rejects_changes_without_rebinding_or_value_echo() {
    use std::path::Path;
    // Exercise the production guard without relying on host-specific UID maps.
    // Actual root acquisition, successful reads and epoch retention are external
    // S3 acceptance cases; these assertions do not claim to execute those cases.
    let pinned = Path::new("/synthetic-s4-r2/root-a");
    for next in [
        "/synthetic-s4-r2/root-b",
        "/nonexistent/s4-r2-missing-secret-root",
    ] {
        let error = require_same_root(pinned, Path::new(next)).unwrap_err();
        assert_eq!(error, SnapshotError::RestartRequired);
        assert_eq!(error.to_string(), "CONFIG_RELOAD_REJECTED");
        assert_eq!(format!("{error:?}"), "RestartRequired");
        assert_eq!(require_same_root(pinned, pinned), Ok(()));
    }
}

#[path = "../../../../docs/development/DEV-03/fixtures/payloads.rs"]
mod dev07_payloads;
pub(crate) fn dev07_verified_fixture(id: &str) -> crate::release_verification::VerifiedRelease {
    use crate::{
        release_authorization::{TrustedIssuerRegistry, TrustedTime},
        release_integrity::{EntryKind, SnapshotEntry},
        release_verification::{ExpectedSnapshot, verify_release},
    };
    let cases: Value = serde_json::from_str(include_str!(
        "../../../../docs/development/DEV-03/fixtures/cases.json"
    ))
    .unwrap();
    let variant = &cases
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == id)
        .unwrap()["variants"][0];
    let expected = &variant["expected"];
    let selected = ExpectedSnapshot {
        deployment_id: expected["deployment_id"].as_str().unwrap(),
        channel: expected["channel"].as_str().unwrap(),
        release_id: expected["release_id"].as_str().unwrap(),
        source_commit: expected["source_commit"].as_str().unwrap(),
        source_tree: expected["source_tree"].as_str().unwrap(),
        from_schema: expected["from_schema"].as_u64().unwrap(),
    };
    let entries: Vec<_> = variant["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| SnapshotEntry {
            path: e["path"].as_str().unwrap(),
            bytes: dev07_payloads::get(e["blob"].as_str().unwrap()),
            kind: EntryKind::File,
            migration_transactional: e["migration_transactional"].as_bool(),
        })
        .collect();
    let registry = TrustedIssuerRegistry::from_trusted_json(include_bytes!(
        "../../../../docs/development/DEV-03/fixtures/registry.json"
    ))
    .unwrap();
    verify_release(
        &entries,
        dev07_payloads::get(variant["authorization_blob"].as_str().unwrap()),
        Some(&registry),
        Some(&selected),
        TrustedTime::KnownUtc(
            include_str!("../../../../docs/development/DEV-03/fixtures/time.txt").trim(),
        ),
    )
    .unwrap()
}
#[test]
fn dev07_verified_metadata_retains_full_prefix_even_when_plan_suffix_is_empty() {
    use sha2::{Digest, Sha256};
    for id in ["P01_initial", "P02_upgrade", "P03_noop"] {
        let proof = dev07_verified_fixture(id);
        let data = proof.integrity();
        let cases: Value = serde_json::from_str(include_str!(
            "../../../../docs/development/DEV-03/fixtures/cases.json"
        ))
        .unwrap();
        let variant = &cases
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == id)
            .unwrap()["variants"][0];
        assert_eq!(
            genezis_contracts::release_manifest::canonical_plan(data.migration_plan()).unwrap(),
            dev07_payloads::get(variant["canonical_plan_blob"].as_str().unwrap())
        );
        let inventory = data.migrations();
        assert_eq!(
            inventory.iter().map(|m| m.sequence()).collect::<Vec<_>>(),
            if id == "P02_upgrade" {
                vec![1, 2, 3]
            } else {
                vec![1, 2]
            }
        );
        for row in inventory {
            let original = variant["entries"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["path"] == row.path())
                .unwrap();
            assert_eq!(
                row.sql(),
                dev07_payloads::get(original["blob"].as_str().unwrap())
            );
            assert!(row.transactional());
            assert!(row.path().starts_with("migrations/"));
            assert_eq!(format!("{:x}", Sha256::digest(row.sql())), row.sha256());
        }
        assert_eq!(
            format!("{:x}", Sha256::digest(data.phase0_bytes())),
            data.phase0_checksum()
        );
        let plan = data.migration_plan();
        assert_eq!(
            format!(
                "{:x}",
                Sha256::digest(genezis_contracts::release_manifest::canonical_plan(plan).unwrap())
            ),
            data.migration_plan_sha256()
        );
        if id == "P03_noop" {
            assert!(plan.migrations.is_empty());
            assert_eq!(inventory.len(), 2);
        }
        assert_eq!(
            data.schema_min().compare_u64(0),
            std::cmp::Ordering::Greater
        );
        assert_eq!(format!("{proof:?}"), "VerifiedRelease { _private: () }");
    }
}
#[test]
fn dev07_retained_schema_bounds_compare_unbounded_values_exactly() {
    use genezis_contracts::release_manifest::ReleaseManifest;
    let cases: Value = serde_json::from_str(include_str!(
        "../../../../docs/development/DEV-03/fixtures/cases.json"
    ))
    .unwrap();
    let variant = &cases.as_array().unwrap()[0]["variants"][0];
    let mut manifest: Value = serde_json::from_slice(dev07_payloads::get(
        variant["canonical_manifest_blob"].as_str().unwrap(),
    ))
    .unwrap();
    manifest["schema_max"] = json!(1e20);
    let parsed = ReleaseManifest::parse(&serde_json::to_vec(&manifest).unwrap()).unwrap();
    assert_eq!(parsed.schema_max().as_u64(), None);
    assert_eq!(
        parsed.schema_max().compare_u64(u64::MAX),
        std::cmp::Ordering::Greater
    );
    assert_eq!(
        parsed.schema_min().compare_u64(0),
        std::cmp::Ordering::Greater
    );
    let min = parsed.schema_min().as_u64().unwrap();
    assert_eq!(
        parsed.schema_min().compare_u64(min),
        std::cmp::Ordering::Equal
    );
}
#[test]
fn dev07_async_continuation_preserves_stage_order_and_never_grants_ready() {
    use crate::postgres::startup::{DatabaseProgress, StartupBlocker};
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let wire = serde_json::to_vec(&fixture()).unwrap();
    let failure = rt
        .block_on(prepare_startup_postgres(
            b"invalid-synthetic",
            None,
            &ReleasePort::Unavailable,
            &mut SecretPort::unavailable(),
            None,
        ))
        .err()
        .unwrap();
    assert_eq!(
        failure.blocker(),
        StartupBlocker::Snapshot(SnapshotError::InvalidConfig)
    );
    let failure = rt
        .block_on(prepare_startup_postgres(
            &wire,
            None,
            &ReleasePort::SyntheticDeployment("mismatch"),
            &mut SecretPort::unavailable(),
            None,
        ))
        .err()
        .unwrap();
    assert_eq!(
        failure.blocker(),
        StartupBlocker::Snapshot(SnapshotError::ReleaseInvalid)
    );
    let failure = rt
        .block_on(prepare_startup_postgres(
            &wire,
            None,
            &ReleasePort::Synthetic(true),
            &mut SecretPort::unavailable(),
            None,
        ))
        .err()
        .unwrap();
    assert_eq!(
        failure.blocker(),
        StartupBlocker::Snapshot(SnapshotError::SecretUnavailable)
    );
    let failure = rt
        .block_on(prepare_startup_postgres(
            &wire,
            None,
            &ReleasePort::Synthetic(true),
            &mut SecretPort::synthetic(true),
            None,
        ))
        .err()
        .unwrap();
    assert_eq!(
        failure.blocker(),
        StartupBlocker::DatabaseAuthorityUnavailable
    );
    assert_eq!(failure.database_progress(), DatabaseProgress::NotConnected);
    assert_eq!(failure.exit_code(), 69);
    assert_eq!(
        failure.to_string(),
        "NOT_READY:DATABASE_AUTHORITY_UNAVAILABLE"
    );
    let prepared = prepare(&fixture());
    assert_eq!(prepared.database_progress(), DatabaseProgress::NotConnected);
    assert_eq!(
        prepared.complete_startup(),
        Err(SnapshotError::DependencyUnavailable)
    );
}

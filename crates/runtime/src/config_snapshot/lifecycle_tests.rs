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

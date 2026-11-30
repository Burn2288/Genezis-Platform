use super::*;
use serde_json::{Value, json};
use std::collections::BTreeSet;

// Independently authored synthetic data. No loader-private fixture or real path.
fn fixture() -> Value {
    json!({
        "deployment_id":"s2-dev06-deployment", "region_id":"s2-dev06-region",
        "config_version":1, "environment":"synthetic", "process_mode":"all",
        "database_ref":"file:///s2_database?version=1", "secrets_root":"/nonexistent/s2-dev06-secrets",
        "public_origin":"http://127.0.0.1:8080", "assets_dir":"/nonexistent/s2-assets", "migration_dir":"/nonexistent/s2-migrations",
        "allowed_browser_origins":["http://127.0.0.1:8080"], "webauthn_rp_id":"127.0.0.1",
        "trusted_issuer_registry_ref":"file:///s2_issuer?version=1", "trusted_reviewer_registry_ref":"file:///s2_reviewer?version=1",
        "custody_connection_descriptor_ref":"file:///s2_custody?version=1", "op_public_origin":"https://s2-op.example.invalid", "op_bind":"127.0.0.1:8443",
        "op_tls_certificate_ref":"file:///s2_op_cert?version=1", "op_tls_key_ref":"file:///s2_op_key?version=1",
        "op_trust_bundle_ref":"file:///s2_op_bundle?version=1", "op_trust_anchors_ref":"file:///s2_op_anchors?version=1",
        "op_provider_client_ref":"file:///s2_op_client?version=1", "op_broker_signing_key_ref":"file:///s2_op_broker?version=1",
        "op_session_hash_key_ref":"file:///s2_op_session?version=1", "op_session_hash_key_version":1,
        "recovery_profile_ref":"file:///s2_recovery_profile?version=1", "recovery_policy_ref":"file:///s2_recovery_policy?version=1",
        "entitlement_policy_ref":"file:///s2_entitlement?version=1", "entitlement_policy_sha256":"a".repeat(64),
        "trusted_reviewer_registry_sha256":"b".repeat(64), "session_credential_hash_key_ref":"file:///s2_credential?version=1",
        "session_credential_hash_key_version":1, "bootstrap_telegram_policy_ref":"file:///s2_bootstrap?version=1",
        "bootstrap_telegram_policy_sha256":"c".repeat(64)
    })
}
fn load(value: Value, mode: Option<ProcessMode>) -> Result<EffectiveConfig, EffectiveConfigError> {
    load_effective(value.to_string().as_bytes(), mode)
}

#[test]
fn immutable_shared_source_and_all_default_origins_are_retained() {
    let source = Arc::new(config::from_bytes(fixture().to_string().as_bytes()).unwrap());
    let effective = EffectiveConfig::from_static(source.clone(), Some(ProcessMode::All)).unwrap();
    let clone = effective.clone();
    assert!(Arc::ptr_eq(&source, effective.static_config()));
    assert!(Arc::ptr_eq(
        effective.static_config(),
        clone.static_config()
    ));
    assert_eq!(effective.process_mode(), ProcessMode::All);
    assert_eq!(effective.environment(), Environment::Synthetic);
    assert_eq!(effective.version(), &"1".parse().unwrap());
    assert_eq!(effective.deployment_id().as_str(), "s2-dev06-deployment");
    assert_eq!(effective.region_id().as_str(), "s2-dev06-region");
    assert_eq!(
        effective.provenance(Field::ProcessMode),
        Some(Provenance::CliAssertion)
    );
    assert_eq!(
        effective.file_provenance(Field::ProcessMode),
        Some(Provenance::File)
    );
    let schema: Value = serde_json::from_str(include_str!(
        "../../../../docs/d2/v2/schemas/deployment-config.schema.json"
    ))
    .unwrap();
    for (name, spec) in schema["properties"].as_object().unwrap() {
        let field = Field::from_name(name).unwrap();
        if spec.get("default").is_some() {
            assert_eq!(
                effective.provenance(field),
                Some(Provenance::Default),
                "{name}"
            );
            assert_eq!(
                effective.static_config().value(name),
                spec.get("default"),
                "{name}"
            );
        }
    }
    let mut explicit = fixture();
    explicit["worker_concurrency"] = json!(4);
    let explicit = load(explicit, None).unwrap();
    assert_eq!(
        explicit.provenance(Field::WorkerConcurrency),
        Some(Provenance::File)
    );
    assert!(effective.changed_fields(&explicit).is_empty());
    assert_eq!(effective.queue_per_tenant(), 1000);
    assert_eq!(effective.worker_concurrency(), 4);
    assert_eq!(effective.ingress_max_bytes(), 65536);
    assert_eq!(effective.max_attempts(), 5);
    assert_eq!(effective.log_level(), LogLevel::Info);
    assert_eq!(effective.operations_profile(), OperationsProfile::DailyUtc1);
    assert_eq!(effective.retry_profile(), RetryProfile::Indexed1);
    assert_eq!(effective.retry_seconds(), [1, 5, 30, 120, 600]);
    assert!(effective.audit_required());
    assert!(!effective.external_effects_enabled());
}

#[test]
fn field_classification_is_exhaustive_for_frozen_schema() {
    let schema: Value = serde_json::from_str(include_str!(
        "../../../../docs/d2/v2/schemas/deployment-config.schema.json"
    ))
    .unwrap();
    let actual: BTreeSet<_> = Field::ALL.iter().map(|f| f.as_str()).collect();
    let expected: BTreeSet<_> = schema["properties"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(actual, expected);
    assert_eq!(actual.len(), Field::ALL.len());
    assert_eq!(actual.len(), 52);
    let hot: BTreeSet<_> = Field::ALL
        .iter()
        .filter(|f| f.classification() == FieldClass::Hot)
        .map(|f| f.as_str())
        .collect();
    assert_eq!(
        hot,
        BTreeSet::from([
            "queue_per_tenant",
            "worker_concurrency",
            "ingress_max_bytes",
            "log_level"
        ])
    );
    for field in Field::ALL {
        let expected = match field.as_str() {
            "queue_per_tenant" | "worker_concurrency" | "ingress_max_bytes" | "log_level" => {
                FieldClass::Hot
            }
            "audit_required" | "operations_profile" => FieldClass::Fixed,
            "config_version" => FieldClass::Cas,
            _ => FieldClass::Static,
        };
        assert_eq!(EffectiveConfig::classification(*field), expected);
    }
    assert!(Field::from_name("support_profile").is_none());
    assert!(Field::from_name("backup_profile").is_none());
}

#[test]
fn mode_assertion_and_product_listener_plan_cannot_enable_hidden_roles() {
    for mode in [ProcessMode::Ingress, ProcessMode::Worker, ProcessMode::All] {
        let mut v = fixture();
        v["process_mode"] = json!(mode.as_str());
        let effective = load(v.clone(), Some(mode)).unwrap();
        let plan = effective.listener_plan();
        assert_eq!(plan.health, "127.0.0.1:8081");
        assert_eq!(
            plan.ingress,
            if mode == ProcessMode::Worker {
                None
            } else {
                Some("127.0.0.1:8080")
            }
        );
        assert_eq!(plan.worker_enabled, mode != ProcessMode::Ingress);
        assert_eq!(effective.op_bind(), "127.0.0.1:8443");
        for other in [ProcessMode::Ingress, ProcessMode::Worker, ProcessMode::All] {
            if mode != other {
                assert_eq!(
                    load(v.clone(), Some(other)).unwrap_err(),
                    EffectiveConfigError::ModeMismatch
                );
            }
        }
    }
    let mut v = fixture();
    v["process_mode"] = json!("op-auth");
    assert!(load(v, None).is_err()); // OP mode is not a new product config enum.
    let mut v = fixture();
    v["health_bind"] = json!("0.0.0.0:8081");
    assert!(load(v, None).is_err());
}

#[test]
fn complete_pilot_shape_is_validation_only_and_requires_existing_pairs() {
    let mut pilot = fixture();
    pilot["environment"] = json!("pilot");
    pilot["public_origin"] = json!("https://s2-product.example.invalid");
    pilot["allowed_browser_origins"] = json!(["https://s2-product.example.invalid"]);
    pilot["webauthn_rp_id"] = json!("s2-product.example.invalid");
    for (field, value) in [
        ("provider_id", "s2-provider"),
        ("operator_id", "s2-operator"),
        ("tls_certificate_ref", "file:///s2_cert?version=1"),
        ("tls_key_ref", "file:///s2_key?version=1"),
    ] {
        pilot[field] = json!(value);
    }
    let effective = load(pilot.clone(), None).unwrap();
    assert_eq!(effective.environment(), Environment::Pilot);
    assert_eq!(effective.provider_id().unwrap().as_str(), "s2-provider");
    assert_eq!(effective.operator_id().unwrap().as_str(), "s2-operator");
    assert!(effective.tls_certificate_ref().is_some());
    assert!(effective.tls_key_ref().is_some());
    for field in [
        "provider_id",
        "operator_id",
        "tls_certificate_ref",
        "tls_key_ref",
    ] {
        let mut missing = pilot.clone();
        missing.as_object_mut().unwrap().remove(field);
        assert!(load(missing, None).is_err());
    }
    let mut effects = fixture();
    effects["external_effects_enabled"] = json!(true);
    assert!(load(effects, None).is_err());
    let mut pair = fixture();
    pair["campaign_mapping_ref"] = json!("file:///s2_campaign?version=1");
    assert!(load(pair.clone(), None).is_err());
    pair["campaign_mapping_sha256"] = json!("d".repeat(64));
    assert!(load(pair, None).unwrap().campaign_mapping_ref().is_some());
    let mut alias = pilot;
    alias["op_public_origin"] = alias["public_origin"].clone();
    assert!(load(alias, None).is_err());
}

#[test]
fn dependencies_cover_every_reference_including_nested_recovery_and_optional_pairs() {
    let mut value = fixture();
    value["recovery_profile_ref"] = json!("file:///recovery/profiles/s2?version=1");
    value["recovery_policy_ref"] = json!("file:///recovery/policies/s2?version=9999999999999999");
    value["campaign_mapping_ref"] = json!("file:///s2_campaign?version=1");
    value["campaign_mapping_sha256"] = json!("d".repeat(64));
    let config = load(value.clone(), None).unwrap();
    let expected: BTreeSet<_> = value
        .as_object()
        .unwrap()
        .keys()
        .filter(|k| k.ends_with("_ref"))
        .map(String::as_str)
        .collect();
    let actual: BTreeSet<_> = config
        .dependency_refs()
        .iter()
        .map(|d| d.field().as_str())
        .collect();
    assert_eq!(expected, actual);
    assert!(matches!(
        config.dependency_ref(Field::DatabaseRef),
        Some(DependencyReference::Secret(_))
    ));
    assert!(matches!(
        config.dependency_ref(Field::RecoveryProfileRef),
        Some(DependencyReference::Recovery(_))
    ));
    assert_eq!(
        config.recovery_policy_ref().version(),
        &"9999999999999999".parse().unwrap()
    );
    assert_eq!(config.database_ref().version(), &"1".parse().unwrap());
    assert_eq!(
        config
            .dependency_refs()
            .iter()
            .find(|d| d.field() == Field::RecoveryPolicyRef)
            .unwrap()
            .reference()
            .version(),
        config.recovery_policy_ref().version()
    );
    assert!(config.dependency_ref(Field::ProcessMode).is_none());
    assert_eq!(
        format!("{:?}", config.dependency_refs()[0]),
        "DependencyRef([redacted])"
    );
}

#[test]
fn changed_fields_compare_exact_versions_and_materialised_whole_snapshot() {
    let before = load(fixture(), None).unwrap();
    let mut value = fixture();
    value["log_level"] = json!("WARN");
    value["queue_per_tenant"] = json!(2);
    value["assets_dir"] = json!("/nonexistent/changed");
    value["config_version"] = json!(2);
    let after = load(value, None).unwrap();
    let changed = before.changed_fields(&after);
    assert_eq!(
        changed,
        [
            Field::AssetsDir,
            Field::ConfigVersion,
            Field::LogLevel,
            Field::QueuePerTenant
        ]
    );
    assert_eq!(before.queue_per_tenant(), 1000);
    assert_eq!(before.log_level(), LogLevel::Info);
    let raw = fixture().to_string().replace(
        "\"config_version\":1",
        "\"config_version\":184467440737095516160.0e-1",
    );
    let max = load_effective(raw.as_bytes(), None).unwrap();
    assert_eq!(max.version(), &"18446744073709551616".parse().unwrap());
    let raw_equivalent = raw.replace("184467440737095516160.0e-1", "18446744073709551616");
    let equivalent = load_effective(raw_equivalent.as_bytes(), None).unwrap();
    assert!(max.changed_fields(&equivalent).is_empty());
    let raw_huge = raw.replace(
        "184467440737095516160.0e-1",
        &format!("1e{}", "9".repeat(10_000)),
    );
    let huge = load_effective(raw_huge.as_bytes(), None).unwrap();
    assert!(huge.version() > max.version());
}

#[test]
fn forwarding_loader_preserves_strict_boundaries_and_redacts_all_errors() {
    let fixture = fixture().to_string();
    for raw in [
        fixture.replace("\"config_version\":1", "\"config_version\":0"),
        fixture.replace(
            "\"config_version\":1",
            "\"config_version\":1,\"config_vers\\u0069on\":2",
        ),
        fixture.replace(
            "\"secrets_root\":",
            "\"unknown-sensitive-key\":true,\"secrets_root\":",
        ),
        fixture.replace(
            "\"database_ref\":\"file:///s2_database?version=1\"",
            "\"database_ref\":\"${S2_SECRET}\"",
        ),
        fixture.replace("/nonexistent/s2-assets", "relative-sensitive-path"),
    ] {
        let error = load_effective(raw.as_bytes(), None).unwrap_err();
        let display = error.to_string();
        let debug = format!("{error:?}");
        for secret in [
            "unknown-sensitive-key",
            "relative-sensitive-path",
            "${S2_SECRET}",
            "s2_database",
        ] {
            assert!(!display.contains(secret));
            assert!(!debug.contains(secret));
        }
    }
    let mut padded = fixture.clone();
    padded.push_str(&" ".repeat(config::MAX_CONFIG_BYTES - padded.len()));
    assert!(load_effective(padded.as_bytes(), None).is_ok());
    padded.push(' ');
    assert!(load_effective(padded.as_bytes(), None).is_err());
    assert!(load_effective(&[0xff][..], None).is_err());
    struct Broken;
    impl Read for Broken {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("sensitive-io-message"))
        }
    }
    let error = load_effective(Broken, None).unwrap_err();
    assert!(!format!("{error:?} {error}").contains("sensitive-io-message"));
    let effective = load_effective(fixture.as_bytes(), None).unwrap();
    assert_eq!(format!("{effective:?}"), "EffectiveConfig([redacted])");
    assert_eq!(
        format!("{:?}", effective.listener_plan()),
        "ListenerPlan([redacted])"
    );
}

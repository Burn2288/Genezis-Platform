use super::*;
use serde_json::{Value, json};
use std::io::{self, Read};
const VALID: &[u8] = include_bytes!("fixtures/synthetic.json");
fn fixture() -> Value {
    serde_json::from_slice(VALID).unwrap()
}
fn load(value: Value) -> Result<StaticConfig, ConfigError> {
    from_bytes(&serde_json::to_vec(&value).unwrap())
}
fn reject(value: Value) {
    assert!(load(value).is_err());
}

#[test]
fn defaults_and_reader_port_are_real_static_results() {
    let c = from_reader(VALID).unwrap();
    assert_eq!(c.config_version(), 1);
    assert_eq!(c.environment(), "synthetic");
    assert_eq!(c.process_mode(), "all");
    assert_eq!(c.ingress_bind(), "127.0.0.1:8080");
    assert_eq!(c.health_bind(), "127.0.0.1:8081");
    assert!(!c.external_effects_enabled());
    assert!(c.audit_required());
    assert_eq!(c.queue_per_tenant(), 1000);
    assert_eq!(c.worker_concurrency(), 4);
    assert_eq!(c.ingress_max_bytes(), 65536);
    assert_eq!(c.max_attempts(), 5);
    assert_eq!(c.log_level(), "INFO");
    assert_eq!(c.operations_profile(), "OPS-DAILY-UTC-1");
    assert_eq!(c.retry_profile(), "RETRY-INDEXED-1");
    assert_eq!(c.retry_seconds(), [1, 5, 30, 120, 600]);
    assert_eq!(c.provenance("queue_per_tenant"), Some(Provenance::Default));
    assert_eq!(c.provenance("deployment_id"), Some(Provenance::File));
    assert_eq!(c.provenance("unknown"), None);
    assert!(!format!("{c:?}").contains("synthetic_ref"));
}
#[test]
fn reader_stops_after_one_byte_over_limit() {
    struct Infinite {
        read: usize,
    }
    impl Read for Infinite {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
            b.fill(b' ');
            self.read += b.len();
            Ok(b.len())
        }
    }
    let mut r = Infinite { read: 0 };
    assert_eq!(
        from_reader(&mut r).unwrap_err().code,
        ConfigErrorCode::TooLarge
    );
    assert_eq!(r.read, MAX_CONFIG_BYTES + 1);
    let mut exact = VALID.to_vec();
    exact.resize(MAX_CONFIG_BYTES, b' ');
    assert!(from_bytes(&exact).is_ok());
    exact.push(b' ');
    assert_eq!(
        from_bytes(&exact).unwrap_err().code,
        ConfigErrorCode::TooLarge
    );
}
#[test]
fn io_and_utf8_fail_without_retaining_errors() {
    struct Broken;
    impl Read for Broken {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::other("PRIVATE_SENTINEL"))
        }
    }
    let e = from_reader(Broken).unwrap_err();
    assert_eq!(e.code, ConfigErrorCode::Io);
    assert!(!format!("{e:?}{e}").contains("PRIVATE_SENTINEL"));
    assert_eq!(
        from_bytes(&[0xff]).unwrap_err().code,
        ConfigErrorCode::InvalidUtf8
    );
}
#[test]
fn duplicate_decoded_keys_nested_duplicates_and_trailing_documents_rejected() {
    for suffix in [
        r#", "deployment_id":"other"}"#,
        r#", "deployment_\u0069d":"other"}"#,
    ] {
        let mut s = std::str::from_utf8(VALID)
            .unwrap()
            .trim_end()
            .trim_end_matches('}')
            .to_owned();
        s.push_str(suffix);
        assert_eq!(
            from_bytes(s.as_bytes()).unwrap_err().code,
            ConfigErrorCode::DuplicateKey
        );
    }
    assert_eq!(
        from_bytes(br#"{"unknown":{"x":1,"x":2}}"#)
            .unwrap_err()
            .code,
        ConfigErrorCode::DuplicateKey
    );
    let mut s = VALID.to_vec();
    s.extend_from_slice(b" {}");
    assert_eq!(
        from_bytes(&s).unwrap_err().code,
        ConfigErrorCode::InvalidJson
    );
    for bad in [b"null".as_slice(), b"[]", b"true", b"/*comment*/{}"] {
        assert!(from_bytes(bad).is_err());
    }
}
#[test]
fn closed_required_surface_and_all_schema_defaults() {
    let schema: Value = serde_json::from_str(include_str!(
        "../../../../docs/d2/v2/schemas/deployment-config.schema.json"
    ))
    .unwrap();
    for key in schema["required"].as_array().unwrap() {
        let key = key.as_str().unwrap();
        let mut v = fixture();
        v.as_object_mut().unwrap().remove(key);
        assert!(load(v).is_err(), "{key}");
    }
    let c = from_bytes(VALID).unwrap();
    for (key, rule) in schema["properties"].as_object().unwrap() {
        if let Some(value) = rule.get("default") {
            assert_eq!(&c.values[key], value, "{key}");
        }
    }
    let mut v = fixture();
    v["direct_password"] = json!("PRIVATE_SENTINEL");
    let e = load(v).unwrap_err();
    assert_eq!(e.code, ConfigErrorCode::UnknownField);
    assert!(!format!("{e:?}{e}").contains("PRIVATE_SENTINEL"));
}
#[test]
fn json_schema_integer_semantics_do_not_round_through_f64() {
    let base = String::from_utf8(VALID.to_vec()).unwrap();
    for literal in ["1.0", "10e-1", "1000e-3", "1e0", "18446744073709551615"] {
        let s = base.replace(
            "\"config_version\": 1,",
            &format!("\"config_version\": {literal},"),
        );
        assert!(from_bytes(s.as_bytes()).is_ok(), "{literal}");
    }
    for literal in [
        "0",
        "-1",
        "1.00000000000000000001",
        "1e-400",
        "18446744073709551616",
        "18446744073709551615.1",
        "1e400",
    ] {
        let s = base.replace(
            "\"config_version\": 1,",
            &format!("\"config_version\": {literal},"),
        );
        assert!(from_bytes(s.as_bytes()).is_err(), "{literal}");
    }
    let s = base.replace(
        "\"config_version\": 1,",
        "\"config_version\": 9007199254740993.0,",
    );
    assert_eq!(
        from_bytes(s.as_bytes()).unwrap().config_version(),
        9007199254740993
    );
}
#[test]
fn property_types_bounds_enums_and_optionals_are_checked() {
    let schema: Value = serde_json::from_str(include_str!(
        "../../../../docs/d2/v2/schemas/deployment-config.schema.json"
    ))
    .unwrap();
    for key in schema["properties"].as_object().unwrap().keys() {
        let mut v = fixture();
        v[key] = Value::Null;
        assert!(load(v).is_err(), "null {key}");
    }
    for (key, min, max) in [
        ("queue_per_tenant", 1, 100000),
        ("worker_concurrency", 1, 16),
        ("ingress_max_bytes", 1024, 65536),
        ("max_attempts", 1, 10),
    ] {
        for value in [
            json!(min - 1),
            json!(max + 1),
            json!(min.to_string()),
            json!(true),
        ] {
            let mut v = fixture();
            v[key] = value;
            reject(v);
        }
        for value in [min, max] {
            let mut v = fixture();
            v[key] = json!(value);
            assert!(load(v).is_ok(), "{key}");
        }
    }
    for (key, value) in [
        ("environment", json!("production")),
        ("process_mode", json!("op-auth")),
        ("log_level", json!("DEBUG")),
        ("audit_required", json!(false)),
        ("retry_seconds", json!([1, 5, 30, 120, 601])),
        ("operations_profile", json!("OTHER")),
        ("provider_id", json!("")),
        ("operator_id", json!("x".repeat(129))),
    ] {
        let mut v = fixture();
        v[key] = value;
        reject(v);
    }
}
#[test]
fn references_paths_hashes_and_origins_do_not_resolve_files() {
    for value in [
        "file:///../escape?version=1",
        "file:///key?version=0",
        "file:///key?version=01",
        "file:///key",
        "https://example.invalid/secret",
        "file:///key?version=1#fragment",
        "file:///key%2fescape?version=1",
    ] {
        let mut v = fixture();
        v["database_ref"] = json!(value);
        reject(v);
    }
    for key in ["secrets_root", "assets_dir", "migration_dir"] {
        let mut v = fixture();
        v[key] = json!("relative");
        reject(v);
    }
    for value in ["A".repeat(64), "a".repeat(63), "g".repeat(64)] {
        let mut v = fixture();
        v["entitlement_policy_sha256"] = json!(value);
        reject(v);
    }
    for value in [
        json!([]),
        json!(["http://example.invalid/path"]),
        json!(["http://synthetic@localhost"]),
        json!(["http://example.invalid", "http://example.invalid"]),
        json!(["http://example.invalid/%ZZ"]),
    ] {
        let mut v = fixture();
        v["allowed_browser_origins"] = value;
        reject(v);
    }
    let mut v = fixture();
    v["allowed_browser_origins"] = json!(["http://[::1]:8080"]);
    assert!(load(v).is_ok());
    let mut v = fixture();
    v["recovery_profile_ref"] = json!("file:///profiles/synthetic?version=1");
    assert!(load(v).is_ok());
    let mut v = fixture();
    v["recovery_profile_ref"] = json!("file:////escape?version=1");
    reject(v);
}
#[test]
fn static_profile_pair_and_separate_op_origin_constraints() {
    let mut v = fixture();
    v["external_effects_enabled"] = json!(true);
    reject(v);
    let mut v = fixture();
    v["campaign_mapping_ref"] = json!("file:///mapping?version=1");
    reject(v);
    let mut v = fixture();
    v["campaign_mapping_sha256"] = json!("a".repeat(64));
    reject(v);
    let mut v = fixture();
    v["environment"] = json!("pilot");
    v["public_origin"] = json!("https://tenant.example.invalid");
    v["allowed_browser_origins"] = json!(["https://tenant.example.invalid"]);
    reject(v.clone());
    for key in ["provider_id", "operator_id"] {
        v[key] = json!("synthetic-fixture");
    }
    for key in ["tls_certificate_ref", "tls_key_ref"] {
        v[key] = json!("file:///synthetic_tls?version=1");
    }
    assert!(load(v.clone()).is_ok()); // static shape only, not a launch/possession claim
    v["op_public_origin"] = json!("https://TENANT.example.invalid:443");
    reject(v);
}

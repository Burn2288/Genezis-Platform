use genezis_contracts::installed_release_context::{InstalledReleaseContext, ProvisionedMigration};
use serde_json::{Value, json};

fn fixture() -> Value {
    json!({
        "release_root":"/opt/genezis/release", "release_root_dev":1, "release_root_ino":2,
        "registry_path":"/etc/genezis/trust/issuers.json", "registry_sha256":"a".repeat(64), "registry_version":1,
        "deployment_id":"synthetic-deployment", "release_id":"synthetic-release", "channel":"test",
        "source_commit":"b".repeat(40), "source_tree":"c".repeat(40), "from_schema":0,
        "migrations":[{"path":"migrations/1_init.sql","transactional":true}],
        "authoritative_utc":"2026-11-30T12:00:00.123456789012345Z",
        "authoritative_until_utc":"2026-11-30T12:00:10.123456789012345Z"
    })
}
fn parse(v: Value) -> Result<InstalledReleaseContext, serde_json::Error> {
    serde_json::from_value(v)
}

#[test]
fn exact_api_retains_declared_identity_paths_and_subnanosecond_time() {
    let context = parse(fixture()).unwrap();
    assert_eq!(context.release_root, "/opt/genezis/release");
    assert_eq!((context.release_root_dev, context.release_root_ino), (1, 2));
    assert_eq!(context.registry_version, 1);
    assert_eq!(context.from_schema, 0);
    assert_eq!(context.migrations[0].path, "migrations/1_init.sql");
    assert!(context.migrations[0].transactional);
    assert_eq!(
        context.authoritative_utc,
        "2026-11-30T12:00:00.123456789012345Z"
    );
    assert_eq!(
        format!("{context:?}"),
        "InstalledReleaseContext([redacted])"
    );
    assert_eq!(
        format!("{:?}", context.migrations[0]),
        "ProvisionedMigration([redacted])"
    );
}

#[test]
fn every_field_is_required_and_root_and_entries_are_closed() {
    for key in fixture().as_object().unwrap().keys() {
        let mut v = fixture();
        v.as_object_mut().unwrap().remove(key);
        assert!(parse(v).is_err(), "missing {key}");
    }
    let mut v = fixture();
    v["private-path-secret"] = json!("/secret/private-value");
    let error = parse(v).unwrap_err().to_string();
    assert!(!error.contains("private-path-secret"));
    assert!(!error.contains("/secret/private-value"));
    let mut v = fixture();
    v["migrations"][0]["unknown"] = json!(true);
    assert!(parse(v).is_err());
    let mut v = fixture();
    v["migrations"][0]
        .as_object_mut()
        .unwrap()
        .remove("transactional");
    assert!(parse(v).is_err());
    for v in [json!([]), json!(null), json!(true), json!(1)] {
        assert!(parse(v).is_err());
    }
}

#[test]
fn duplicate_decoded_keys_are_rejected_at_both_levels() {
    let root = fixture().to_string().replacen(
        "\"release_id\":",
        "\"release_\\u0069d\":\"other\",\"release_id\":",
        1,
    );
    assert!(serde_json::from_str::<InstalledReleaseContext>(&root).is_err());
    let nested = fixture().to_string().replacen(
        "\"transactional\":true",
        "\"transactional\":true,\"transact\\u0069onal\":false",
        1,
    );
    assert!(serde_json::from_str::<InstalledReleaseContext>(&nested).is_err());
    let migration =
        r#"{"path":"migrations/1_init.sql","path":"migrations/2_other.sql","transactional":true}"#;
    assert!(serde_json::from_str::<ProvisionedMigration>(migration).is_err());
}

#[test]
fn exact_integer_types_and_version_bounds_cannot_be_bypassed() {
    for field in [
        "release_root_dev",
        "release_root_ino",
        "registry_version",
        "from_schema",
    ] {
        for wrong in [
            json!(-1),
            json!(1.5),
            json!(1.0),
            json!("1"),
            json!(true),
            json!(null),
        ] {
            let mut v = fixture();
            v[field] = wrong;
            assert!(parse(v).is_err(), "{field}");
        }
    }
    let mut v = fixture();
    v["registry_version"] = json!(0);
    assert!(parse(v).is_err());
    let mut v = fixture();
    v["registry_version"] = json!(u64::MAX);
    v["release_root_dev"] = json!(u64::MAX);
    v["release_root_ino"] = json!(u64::MAX);
    assert!(parse(v).is_ok());
    let mut v = fixture();
    v["from_schema"] = json!(9_007_199_254_740_991u64);
    assert!(parse(v).is_ok());
    let mut v = fixture();
    v["from_schema"] = json!(9_007_199_254_740_992u64);
    assert!(parse(v).is_err());
}

#[test]
fn identity_length_and_lowercase_hex_constraints_are_exact() {
    for field in ["deployment_id", "release_id", "channel"] {
        for invalid in [String::new(), "a".repeat(129)] {
            let mut v = fixture();
            v[field] = json!(invalid);
            assert!(parse(v).is_err());
        }
        let mut v = fixture();
        v[field] = json!("🦀".repeat(128));
        assert!(parse(v).is_ok());
    }
    for (field, length) in [
        ("source_commit", 40),
        ("source_tree", 40),
        ("registry_sha256", 64),
    ] {
        for invalid in [
            "A".repeat(length),
            "g".repeat(length),
            "a".repeat(length - 1),
        ] {
            let mut v = fixture();
            v[field] = json!(invalid);
            assert!(parse(v).is_err());
        }
    }
}

#[test]
fn paths_are_lexically_normalized_but_not_opened_or_resolved() {
    for field in ["release_root", "registry_path"] {
        for invalid in [
            "relative", "", "/a//b", "/a/../b", "/a/./b", "/a/", "/a\\b", "/a\0b", "/a\nb",
        ] {
            let mut v = fixture();
            v[field] = json!(invalid);
            assert!(parse(v).is_err());
        }
        let mut v = fixture();
        v[field] = json!("/does-not-need-to-exist/Δ");
        assert!(parse(v).is_ok());
    }
    for invalid in [
        "/migrations/1_init.sql",
        "migrations/../1_init.sql",
        "migrations//1_init.sql",
    ] {
        let mut v = fixture();
        v["migrations"][0]["path"] = json!(invalid);
        assert!(parse(v).is_err());
    }
    let mut v = fixture();
    let duplicate = v["migrations"][0].clone();
    v["migrations"].as_array_mut().unwrap().push(duplicate);
    assert!(parse(v).is_err());
    let mut v = fixture();
    v["migrations"][0]["transactional"] = json!(false);
    assert!(parse(v).is_ok());
}

#[test]
fn utc_strings_use_the_existing_calendar_leap_and_exact_fraction_policy() {
    for field in ["authoritative_utc", "authoritative_until_utc"] {
        for invalid in [
            "2026-11-30T12:00:00+00:00",
            "2026-02-30T12:00:00Z",
            "2026-11-30T12:00:60Z",
            "",
            "2026-11-30T12:00:00",
        ] {
            let mut v = fixture();
            v[field] = json!(invalid);
            assert!(parse(v).is_err());
        }
        let mut v = fixture();
        v[field] = json!("1990-12-31T23:59:60.123456789012345Z");
        assert!(parse(v).is_ok());
    }
    // Syntax alone is not the runtime freshness/ordering/custody proof.
    let mut v = fixture();
    v["authoritative_until_utc"] = json!("2000-01-01T00:00:00Z");
    assert!(parse(v).is_ok());
}

#[test]
fn rejected_values_never_appear_in_contract_errors() {
    let mut v = fixture();
    v["release_root_dev"] = json!("/sensitive-provisioning-value");
    let error = parse(v).unwrap_err().to_string();
    assert!(!error.contains("/sensitive-provisioning-value"));
    let error = serde_json::from_str::<ProvisionedMigration>(
        r#"{"path":"/sensitive-provisioning-value","transactional":true}"#,
    )
    .unwrap_err()
    .to_string();
    assert!(!error.contains("/sensitive-provisioning-value"));
}

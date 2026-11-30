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
    assert_eq!(context.registry_version, "1".parse().unwrap());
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
    for field in ["release_root_dev", "release_root_ino", "from_schema"] {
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

fn with_version(token: &str) -> Result<InstalledReleaseContext, serde_json::Error> {
    let raw = fixture().to_string().replace(
        "\"registry_version\":1",
        &format!("\"registry_version\":{token}"),
    );
    serde_json::from_slice(raw.as_bytes())
}

#[test]
fn registry_revision_uses_exact_raw_mathematical_integer() {
    for (token, expected) in [
        ("18446744073709551615", "18446744073709551615"),
        ("18446744073709551616", "18446744073709551616"),
        ("18446744073709551616.000", "18446744073709551616"),
        ("184467440737095516160e-1", "18446744073709551616"),
        ("1.8446744073709551616e19", "18446744073709551616"),
        ("1.0", "1"),
        ("100e-2", "1"),
    ] {
        assert_eq!(
            with_version(token).unwrap().registry_version,
            expected.parse().unwrap(),
            "{token}"
        );
    }
    assert_ne!(
        with_version("18446744073709551615")
            .unwrap()
            .registry_version,
        with_version("18446744073709551616")
            .unwrap()
            .registry_version
    );
    let exponent = "9".repeat(10_000);
    let token = format!("1e{exponent}");
    let version = with_version(&token).unwrap().registry_version;
    assert_eq!(version, token.parse().unwrap());
    assert_eq!(version.to_string(), token);
    assert!(version.is_at_least_u64(u64::MAX));
}

#[test]
fn invalid_registry_numeric_tokens_and_wrong_kinds_are_rejected() {
    for token in [
        "0",
        "-0",
        "-1",
        "0.0",
        "1.5",
        "1e-1",
        "18446744073709551616.1",
        "\"1\"",
        "true",
        "null",
        "[]",
        "{}",
        "01",
        "+1",
        "1.",
        ".1",
        "1e",
        "1e+",
        "NaN",
        "Infinity",
    ] {
        assert!(with_version(token).is_err(), "{token}");
    }
    for field in ["release_root_dev", "release_root_ino", "from_schema"] {
        let raw = fixture().to_string().replace(
            &format!("\"{field}\":{}", fixture()[field]),
            &format!("\"{field}\":18446744073709551616"),
        );
        assert!(serde_json::from_str::<InstalledReleaseContext>(&raw).is_err());
    }
    let raw = fixture().to_string().replace(
        "\"registry_version\":1",
        "\"registry_version\":1,\"registry_vers\\u0069on\":2",
    );
    assert!(serde_json::from_str::<InstalledReleaseContext>(&raw).is_err());
}

#[test]
fn complete_positional_arrays_are_rejected_and_equivalent_objects_accept() {
    let object = fixture();
    assert!(parse(object.clone()).is_ok());
    assert!(
        serde_json::from_slice::<InstalledReleaseContext>(object.to_string().as_bytes()).is_ok()
    );
    let keys = [
        "release_root",
        "release_root_dev",
        "release_root_ino",
        "registry_path",
        "registry_sha256",
        "registry_version",
        "deployment_id",
        "release_id",
        "channel",
        "source_commit",
        "source_tree",
        "from_schema",
        "migrations",
        "authoritative_utc",
        "authoritative_until_utc",
    ];
    let array: Vec<_> = keys.iter().map(|k| object[*k].clone()).collect();
    let array = json!(array);
    assert!(
        serde_json::from_slice::<InstalledReleaseContext>(array.to_string().as_bytes()).is_err()
    );
    assert!(parse(array).is_err());
    let mut nested = object.clone();
    nested["migrations"] = json!([["migrations/1_init.sql", true]]);
    assert!(
        serde_json::from_slice::<InstalledReleaseContext>(nested.to_string().as_bytes()).is_err()
    );
    assert!(parse(nested).is_err());
    assert!(
        serde_json::from_str::<ProvisionedMigration>(r#"["migrations/1_init.sql",true]"#).is_err()
    );
    assert!(
        serde_json::from_value::<ProvisionedMigration>(object["migrations"][0].clone()).is_ok()
    );
}

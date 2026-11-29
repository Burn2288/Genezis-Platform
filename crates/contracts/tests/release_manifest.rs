use genezis_contracts::release_manifest::{
    ManifestError, MigrationPlan, MigrationStep, ReleaseManifest, canonical_plan,
};
use serde_json::{Value, json};

fn fixture() -> Value {
    json!({
        "release_id":"synthetic-release", "source_commit":"a".repeat(40), "source_tree":"b".repeat(40),
        "backend_lock_sha256":"c".repeat(64), "frontend_lock_sha256":"d".repeat(64),
        "assets_sha256":"e".repeat(64), "schema_min":1, "schema_max":1, "migration_target":1,
        "target":"x86_64-unknown-linux-gnu", "toolchain_revision":"BUILD-STACK-1",
        "built_at":"2026-11-30T12:00:00.123456789012345+02:00",
        "vendor_lock_sha256":"f".repeat(64), "phase0_checksum":"0".repeat(64),
        "op_auth_schema_version":1, "recovery_schema_version":1,
        "files":[
            {"path":"bin/genezis-core","sha256":"1".repeat(64),"bytes":0},
            {"path":"web/index.html","sha256":"2".repeat(64),"bytes":0},
            {"path":"migrations/phase0.sql","sha256":"3".repeat(64),"bytes":0},
            {"path":"sbom.json","sha256":"4".repeat(64),"bytes":0}
        ]
    })
}
fn text() -> String {
    fixture().to_string()
}
fn error(input: &[u8]) -> ManifestError {
    ReleaseManifest::parse(input).err().expect("rejection")
}
fn number(token: &str) -> Result<ReleaseManifest, ManifestError> {
    ReleaseManifest::parse(
        text()
            .replace("\"bytes\":0", &format!("\"bytes\":{token}"))
            .as_bytes(),
    )
}

#[test]
fn closed_manifest_exposes_checked_fields_and_full_canonical_document() {
    let parsed = ReleaseManifest::parse(text().as_bytes()).unwrap();
    assert_eq!(parsed.release_id.as_str(), "synthetic-release");
    assert!(parsed.migration_target.equals_u64(1));
    assert_eq!(parsed.files[0].bytes.as_u64(), Some(0));
    assert_eq!(
        parsed.canonical_bytes(),
        serde_json_canonicalizer::to_vec(&fixture()).unwrap()
    );
    let canonical: Value = serde_json::from_slice(parsed.canonical_bytes()).unwrap();
    assert_eq!(
        canonical["backend_lock_sha256"],
        fixture()["backend_lock_sha256"]
    );
    assert_eq!(canonical["built_at"], fixture()["built_at"]);
    assert_eq!(canonical["files"][0]["path"], "bin/genezis-core");
}

#[test]
fn root_and_file_decoded_duplicate_keys_are_rejected() {
    let root = text().replacen(
        "\"release_id\":",
        "\"release_id\":\"other\",\"release_\\u0069d\":",
        1,
    );
    assert_eq!(error(root.as_bytes()), ManifestError::DuplicateKey);
    let entry = text().replacen(
        "\"path\":\"bin/genezis-core\"",
        "\"path\":\"a\",\"pa\\u0074h\":\"bin/genezis-core\"",
        1,
    );
    assert_eq!(error(entry.as_bytes()), ManifestError::DuplicateKey);
}

#[test]
fn schema_and_json_failures_are_distinct_and_do_not_echo_input() {
    for raw in [b"{".as_slice(), b"{} trailing", &[0xff]] {
        assert_eq!(error(raw), ManifestError::InvalidJson);
    }
    for raw in ["[]", "null", "1", "\"synthetic-secret\""] {
        assert_eq!(error(raw.as_bytes()), ManifestError::Schema);
    }
    let mut missing = fixture();
    missing
        .as_object_mut()
        .unwrap()
        .remove("backend_lock_sha256");
    assert_eq!(error(missing.to_string().as_bytes()), ManifestError::Schema);
    let mut unknown = fixture();
    unknown["unexpected"] = json!(1);
    assert_eq!(error(unknown.to_string().as_bytes()), ManifestError::Schema);
    let mut entry = fixture();
    entry["files"][0]["unknown"] = json!(true);
    assert_eq!(error(entry.to_string().as_bytes()), ManifestError::Schema);
    assert!(
        !ManifestError::Schema
            .to_string()
            .contains("synthetic-secret")
    );
}

#[test]
fn mathematical_integer_forms_preserve_exact_value_and_zero() {
    for token in ["0", "-0", "0.0e9999", "100.0", "1.00e2", "0.01e4"] {
        let parsed = number(token).unwrap();
        let expected = if token.starts_with('0') && !token.starts_with("0.01") || token == "-0" {
            0
        } else {
            100
        };
        assert!(parsed.files[0].bytes.equals_u64(expected), "{token}");
    }
    let scaled = format!("1{}e-400", "0".repeat(400));
    let fraction = format!("0.{}1e400", "0".repeat(399));
    assert!(number(&scaled).unwrap().files[0].bytes.equals_u64(1));
    assert!(number(&fraction).unwrap().files[0].bytes.equals_u64(1));
}

#[test]
fn schema_integer_rejection_precedes_canonicalization_and_marker_objects() {
    for token in [
        "-1",
        "0.5",
        "1.00000000000000000001",
        "\"1\"",
        "true",
        "{\"$serde_json::private::Number\":\"1\"}",
    ] {
        assert_eq!(number(token).err(), Some(ManifestError::Schema), "{token}");
    }
    assert_eq!(number("01").err(), Some(ManifestError::InvalidJson));
    assert_eq!(number("1e").err(), Some(ManifestError::InvalidJson));
}

#[test]
fn no_safe_integer_or_u64_blanket_limit_but_rounding_is_explicit() {
    let exact = number("9007199254740992").unwrap();
    assert_eq!(exact.files[0].bytes.as_u64(), Some(9_007_199_254_740_992));
    let huge = number("1e20").unwrap();
    assert_eq!(huge.files[0].bytes.as_u64(), None);
    assert!(!huge.files[0].bytes.equals_u64(u64::MAX));
    assert_eq!(
        number("9007199254740993").err(),
        Some(ManifestError::InexactNumber)
    );
    assert_eq!(
        number("18446744073709551615").err(),
        Some(ManifestError::InexactNumber)
    );
    assert_eq!(number("1e400").err(), Some(ManifestError::Canonicalization));
    let raw = text()
        .replace("\"schema_max\":1", "\"schema_max\":1e20")
        .replace("\"migration_target\":1", "\"migration_target\":1e20");
    assert!(
        ReleaseManifest::parse(raw.as_bytes())
            .unwrap()
            .migration_target
            .as_u64()
            .is_none()
    );
}

#[test]
fn dates_validate_rfc3339_offsets_calendar_and_exact_fraction_text() {
    for valid in [
        "2026-11-30T12:00:00Z",
        "2026-11-30t12:00:00z",
        "1991-01-01T00:59:60.123456789012345+01:00",
    ] {
        let mut v = fixture();
        v["built_at"] = json!(valid);
        let parsed = ReleaseManifest::parse(v.to_string().as_bytes()).unwrap();
        let canonical: Value = serde_json::from_slice(parsed.canonical_bytes()).unwrap();
        assert_eq!(canonical["built_at"], valid);
    }
    for invalid in [
        "2026-02-30T00:00:00Z",
        "2026-11-30 12:00:00Z",
        "2026-11-30T12:00:00",
        "2026-11-30T12:00:00+24:00",
        "2026-11-30T12:00:00.Z",
        "2026-11-30T12:00:60Z",
    ] {
        let mut v = fixture();
        v["built_at"] = json!(invalid);
        assert_eq!(
            error(v.to_string().as_bytes()),
            ManifestError::Schema,
            "{invalid}"
        );
    }
}

#[test]
fn fields_const_hex_file_shape_and_schema_range_are_checked() {
    for (key, value) in [
        ("source_commit", json!("A".repeat(40))),
        ("phase0_checksum", json!("g".repeat(64))),
        ("target", json!("other")),
        ("op_auth_schema_version", json!(2)),
        ("release_id", json!("")),
    ] {
        let mut v = fixture();
        v[key] = value;
        assert_eq!(error(v.to_string().as_bytes()), ManifestError::Schema);
    }
    let mut v = fixture();
    v["files"].as_array_mut().unwrap().pop();
    assert_eq!(error(v.to_string().as_bytes()), ManifestError::Schema);
    for path in ["elsewhere/a", "web/", "web/a\\b"] {
        let mut v = fixture();
        v["files"][0]["path"] = json!(path);
        assert_eq!(error(v.to_string().as_bytes()), ManifestError::Schema);
    }
    let mut v = fixture();
    v["schema_min"] = json!(2);
    assert_eq!(error(v.to_string().as_bytes()), ManifestError::Schema);
    let mut v = fixture();
    v["migration_target"] = json!(2);
    assert_eq!(error(v.to_string().as_bytes()), ManifestError::Schema);
}

#[test]
fn manifest_has_no_implicit_config_size_cap_and_preserves_array_order() {
    let mut v = fixture();
    v["files"][0]["path"] = json!(format!("web/{}", "a".repeat(70_000)));
    let parsed = ReleaseManifest::parse(v.to_string().as_bytes()).unwrap();
    assert!(parsed.canonical_bytes().len() > 65_536);
    assert_eq!(parsed.files[1].path, "web/index.html");
}

#[test]
fn canonical_plan_matches_exact_normative_object_and_empty_current_plan() {
    let plan = MigrationPlan {
        version: 1,
        from_schema: 0,
        migration_target: 1,
        migrations: vec![MigrationStep {
            sequence: 1,
            path: "migrations/1_init.sql".into(),
            sha256: "a".repeat(64),
            transactional: true,
        }],
    };
    let expected = format!(
        "{{\"from_schema\":0,\"migration_target\":1,\"migrations\":[{{\"path\":\"migrations/1_init.sql\",\"sequence\":1,\"sha256\":\"{}\",\"transactional\":true}}],\"version\":1}}",
        "a".repeat(64)
    );
    assert_eq!(canonical_plan(&plan).unwrap(), expected.as_bytes());
    assert!(
        canonical_plan(&MigrationPlan {
            version: 1,
            from_schema: 1,
            migration_target: 1,
            migrations: vec![]
        })
        .is_ok()
    );
}

#[test]
fn plan_rejects_gap_order_wrong_version_unsigned_bounds_and_nontransactional() {
    let base = MigrationPlan {
        version: 1,
        from_schema: 0,
        migration_target: 1,
        migrations: vec![MigrationStep {
            sequence: 1,
            path: "migrations/1_init.sql".into(),
            sha256: "a".repeat(64),
            transactional: true,
        }],
    };
    let mut bad = base.clone();
    bad.version = 2;
    assert_eq!(canonical_plan(&bad), Err(ManifestError::Schema));
    let mut bad = base.clone();
    bad.migrations[0].sequence = 2;
    assert_eq!(canonical_plan(&bad), Err(ManifestError::Schema));
    let mut bad = base.clone();
    bad.migrations[0].transactional = false;
    assert_eq!(canonical_plan(&bad), Err(ManifestError::Schema));
    let mut bad = base.clone();
    bad.from_schema = 2;
    assert_eq!(canonical_plan(&bad), Err(ManifestError::Schema));
    let bad = MigrationPlan {
        version: 1,
        from_schema: u64::MAX,
        migration_target: u64::MAX,
        migrations: vec![],
    };
    assert_eq!(canonical_plan(&bad), Err(ManifestError::Schema));
}

#[test]
fn constant_numbers_are_mathematical_and_unbounded_ranges_compare_exactly() {
    let raw = text()
        .replace(
            "\"op_auth_schema_version\":1",
            "\"op_auth_schema_version\":1.000e0",
        )
        .replace("\"schema_min\":1", "\"schema_min\":1e20")
        .replace("\"schema_max\":1", "\"schema_max\":1e21")
        .replace("\"migration_target\":1", "\"migration_target\":1e20");
    assert!(ReleaseManifest::parse(raw.as_bytes()).is_ok());
    let reversed = raw.replace("\"schema_min\":1e20", "\"schema_min\":2e21");
    assert_eq!(error(reversed.as_bytes()), ManifestError::Schema);
    let smaller = raw.replace("\"migration_target\":1e20", "\"migration_target\":9e19");
    assert_eq!(error(smaller.as_bytes()), ManifestError::Schema);
}

#[test]
fn canonical_plan_accepts_safe_max_empty_history_without_range_iteration() {
    let max = 9_007_199_254_740_991;
    let plan = MigrationPlan {
        version: 1,
        from_schema: max,
        migration_target: max,
        migrations: vec![],
    };
    assert!(canonical_plan(&plan).is_ok());
    let plan = MigrationPlan {
        version: 1,
        from_schema: 0,
        migration_target: max,
        migrations: vec![],
    };
    assert_eq!(canonical_plan(&plan), Err(ManifestError::Schema));
}

#[test]
fn binary64_integer_and_jcs_spelling_must_both_equal_original() {
    for token in [
        "1000000000000000100",
        "1000000000000000128",
        "9007199254740993",
    ] {
        assert_eq!(
            number(token).err(),
            Some(ManifestError::InexactNumber),
            "{token}"
        );
    }
    assert!(number("9007199254740992").is_ok());
    assert!(number("1e20").is_ok());
}

#[test]
fn structural_nesting_is_schema_bounded_before_raw_decoding() {
    let deep = format!("{}0{}", "[".repeat(20_000), "]".repeat(20_000));
    for input in [
        deep.clone(),
        format!("{{\"unknown\":{deep}}}"),
        text().replace("\"bytes\":0", &format!("\"bytes\":{deep}")),
        text().replace("\"bytes\":0", "\"bytes\":{}"),
        text().replace("\"files\":[", "\"files\":[["),
    ] {
        assert_eq!(error(input.as_bytes()), ManifestError::Schema);
    }
    // Structural-looking content in a valid string is not nesting.
    let mut v = fixture();
    v["files"][0]["path"] = json!(format!("web/{}", "[{\"a\":\"b\"}]".repeat(1000)));
    assert!(ReleaseManifest::parse(v.to_string().as_bytes()).is_ok());
}

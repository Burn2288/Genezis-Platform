//! Independent S5 vectors. Only synthetic in-memory detached authorization.
use genezis_runtime::release_authorization::{
    ExpectedRelease, TrustedIssuerRegistry, TrustedTime, verify,
};
use serde_json::Value;

const VECTOR_DATA: &str = include_str!("../../../docs/development/DEV-02/fixtures/vectors.json");
const AUTH: &[u8] = include_bytes!("../../../docs/development/DEV-02/fixtures/authorization.json");
const REGISTRY: &[u8] = include_bytes!("../../../docs/development/DEV-02/fixtures/registry.json");
const CONTEXT: &str = include_str!("../../../docs/development/DEV-02/fixtures/expected.json");

fn expected(v: &Value) -> ExpectedRelease<'_> {
    ExpectedRelease {
        deployment_id: v["deployment_id"].as_str().unwrap(),
        channel: v["channel"].as_str().unwrap(),
        release_id: v["release_id"].as_str().unwrap(),
        source_commit: v["source_commit"].as_str().unwrap(),
        source_tree: v["source_tree"].as_str().unwrap(),
        release_manifest_sha256: v["release_manifest_sha256"].as_str().unwrap(),
        migration_plan_sha256: v["migration_plan_sha256"].as_str().unwrap(),
        phase0_checksum: v["phase0_checksum"].as_str().unwrap(),
        migration_from: v["migration_from"].as_u64().unwrap(),
        migration_target: v["migration_target"].as_u64().unwrap(),
    }
}
fn accepted(case: &Value) -> bool {
    let registry = if let Some(raw) = case["registry"].as_str() {
        match TrustedIssuerRegistry::from_trusted_json(raw.as_bytes()) {
            Ok(v) => Some(v),
            Err(_) => return false,
        }
    } else {
        None
    };
    let context = if case["expected"].is_null() {
        None
    } else {
        Some(expected(&case["expected"]))
    };
    let time = match case["now"].as_str() {
        Some(value) => TrustedTime::KnownUtc(value),
        None => TrustedTime::Uncertain,
    };
    verify(
        case["document"].as_str().unwrap().as_bytes(),
        registry.as_ref(),
        context.as_ref(),
        time,
    )
    .is_ok()
}
fn group(name: &str, minimum: usize) {
    let cases: Value = serde_json::from_str(VECTOR_DATA).unwrap();
    let mut count = 0;
    for case in cases
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["group"] == name)
    {
        assert_eq!(
            accepted(case),
            case["should_accept"].as_bool().unwrap(),
            "S5 vector {}",
            case["id"]
        );
        count += 1;
    }
    assert!(count >= minimum, "missing mandatory vector group {name}");
}

#[test]
fn independently_signed_python_rfc8785_openssl_vector_accepts() {
    let registry = match TrustedIssuerRegistry::from_trusted_json(REGISTRY) {
        Ok(v) => v,
        Err(_) => panic!("independent synthetic registry must parse"),
    };
    let context: Value = serde_json::from_str(CONTEXT).unwrap();
    assert!(
        verify(
            AUTH,
            Some(&registry),
            Some(&expected(&context)),
            TrustedTime::KnownUtc("2026-11-29T12:00:00Z")
        )
        .is_ok()
    );
    group("positive", 1);
}
#[test]
fn binds_each_of_the_ten_expected_release_fields() {
    group("expected", 10);
}
#[test]
fn absent_trust_context_and_uncertain_clock_fail_closed() {
    group("missing", 3);
}
#[test]
fn closed_authorization_requires_every_field_and_rejects_extras() {
    group("closed_document", 29);
}
#[test]
fn rfc8785_is_independent_of_wire_order_whitespace_and_unicode_escapes() {
    group("canonical", 1);
}
#[test]
fn signed_numbers_require_canonical_unsigned_safe_integer_tokens() {
    group("numbers", 14);
}
#[test]
fn registry_revision_uses_exact_positive_integer_without_machine_exponent_limit() {
    group("registry_number", 4);
}
#[test]
fn registry_schema_uniqueness_and_decoded_json_duplicates_are_closed() {
    group("registry_invalid", 30);
}
#[test]
fn registry_limits_accept_exact_boundary_and_reject_one_over() {
    group("registry_boundary", 4);
}
#[test]
fn current_issuer_key_scope_revocation_and_raw_utf8_hashes_are_required() {
    group("trust", 12);
}
#[test]
fn duplicate_decoded_document_keys_and_malformed_json_are_rejected() {
    group("json", 6);
}
#[test]
fn strict_ed25519_rejects_tampering_other_key_weak_points_and_bad_base64() {
    group("signature", 10);
}
#[test]
fn exact_utc_intervals_subnanoseconds_and_seven_day_limit_are_enforced() {
    group("time", 19);
}
#[test]
fn no_unapproved_64k_cap_is_inherited_from_deployment_config() {
    group("no_cap", 2);
}
#[test]
fn registry_constructor_rejects_invalid_provisioning_input_itself() {
    let cases: Value = serde_json::from_str(VECTOR_DATA).unwrap();
    for case in cases
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["group"] == "registry_invalid")
    {
        assert!(
            TrustedIssuerRegistry::from_trusted_json(case["registry"].as_str().unwrap().as_bytes())
                .is_err(),
            "registry {}",
            case["id"]
        );
    }
}
#[test]
fn fixed_errors_do_not_echo_untrusted_marker_or_document() {
    let registry = match TrustedIssuerRegistry::from_trusted_json(REGISTRY) {
        Ok(v) => v,
        Err(_) => panic!("registry"),
    };
    let context: Value = serde_json::from_str(CONTEXT).unwrap();
    let document = br#"{"S5_PRIVATE_SENTINEL":"S5_PRIVATE_SENTINEL"}"#;
    assert!(
        verify(
            &[0xff],
            Some(&registry),
            Some(&expected(&context)),
            TrustedTime::KnownUtc("2026-11-29T12:00:00Z")
        )
        .is_err()
    );
    assert!(TrustedIssuerRegistry::from_trusted_json(&[0xff]).is_err());
    match verify(
        document,
        Some(&registry),
        Some(&expected(&context)),
        TrustedTime::KnownUtc("2026-11-29T12:00:00Z"),
    ) {
        Ok(_) => panic!("malformed authorization accepted"),
        Err(e) => assert!(!format!("{e:?}").contains("S5_PRIVATE_SENTINEL")),
    }
    match TrustedIssuerRegistry::from_trusted_json(document) {
        Ok(_) => panic!("malformed registry accepted"),
        Err(e) => assert!(!format!("{e:?}").contains("S5_PRIVATE_SENTINEL")),
    }
}

#[test]
fn registry_issuer_and_key_ids_are_each_independently_unique() {
    let cases: Value = serde_json::from_str(VECTOR_DATA).unwrap();
    let mut accepted_duplicates = Vec::new();
    for id in [
        "registry_duplicate_issuer_id_independent",
        "registry_duplicate_key_id_independent",
    ] {
        let case = cases
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == id)
            .expect("mandatory distinct uniqueness vector");
        if TrustedIssuerRegistry::from_trusted_json(case["registry"].as_str().unwrap().as_bytes())
            .is_ok()
        {
            accepted_duplicates.push(id);
        }
    }
    assert!(
        accepted_duplicates.is_empty(),
        "independently accepted duplicate IDs: {accepted_duplicates:?}"
    );
}

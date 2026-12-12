use super::*;
use ed25519_dalek::{Signer, SigningKey};
use serde_json::{Value, json};

const NOW: &str = "2026-11-29T12:00:00Z";
fn expected<'a>() -> ExpectedRelease<'a> {
    ExpectedRelease {
        deployment_id: "synthetic-deployment",
        channel: "synthetic",
        release_id: "synthetic-release",
        source_commit: "1111111111111111111111111111111111111111",
        source_tree: "2222222222222222222222222222222222222222",
        release_manifest_sha256: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        migration_plan_sha256: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        phase0_checksum: "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
        migration_from: 0,
        migration_target: 1,
    }
}
// Publicly synthetic deterministic test seed. Never a deployment key/provisioning claim.
fn signer() -> SigningKey {
    SigningKey::from_bytes(&[0x42; 32])
}
fn registry_value() -> Value {
    let e = expected();
    json!({"version":1,"issuers":[{"issuer_id":"test-issuer","key_id":"test-key","algorithm":"Ed25519",
        "public_key":URL_SAFE_NO_PAD.encode(signer().verifying_key().to_bytes()),
        "scopes":["ReleaseSigner",format!("deployment-sha256:{:x}",Sha256::digest(e.deployment_id.as_bytes())),format!("release-channel-sha256:{:x}",Sha256::digest(e.channel.as_bytes()))],
        "not_before":"2026-11-01T00:00:00Z","expires_at":"2027-01-01T00:00:00Z","revoked":false}]})
}
fn registry(v: &Value) -> TrustedIssuerRegistry {
    TrustedIssuerRegistry::from_trusted_json(&serde_json::to_vec(v).unwrap()).unwrap()
}
fn document() -> Value {
    let e = expected();
    json!({"version":1,"issuer_id":"test-issuer","key_id":"test-key","trust_registry_version":1,
        "deployment_id":e.deployment_id,"release_id":e.release_id,"channel":e.channel,"source_commit":e.source_commit,"source_tree":e.source_tree,
        "release_manifest_sha256":e.release_manifest_sha256,"migration_from":e.migration_from,"migration_target":e.migration_target,
        "migration_plan_sha256":e.migration_plan_sha256,"phase0_checksum":e.phase0_checksum,"issued_at":"2026-11-29T11:00:00Z","expires_at":"2026-11-30T11:00:00Z",
        "record_type":"ReleaseAuthorization","authorization_id":"test-authorization","signature":""})
}
fn signed(v: &Value) -> Vec<u8> {
    let mut payload = v.clone();
    payload.as_object_mut().unwrap().remove("signature");
    let canonical = serde_json_canonicalizer::to_vec(&payload).unwrap();
    let mut v = v.clone();
    v["signature"] = json!(URL_SAFE_NO_PAD.encode(signer().sign(&canonical).to_bytes()));
    serde_json::to_vec(&v).unwrap()
}
fn check(
    v: &Value,
    r: &Value,
    now: &str,
) -> Result<VerifiedReleaseAuthorization, VerificationError> {
    verify(
        &signed(v),
        Some(&registry(r)),
        Some(&expected()),
        TrustedTime::KnownUtc(now),
    )
}

#[test]
fn valid_detached_signature_current_trust_exact_context_and_no_size_ceiling() {
    let mut bytes = signed(&document());
    bytes.extend(std::iter::repeat(b' ').take(70_000));
    let mut r = serde_json::to_vec(&registry_value()).unwrap();
    r.extend(std::iter::repeat(b' ').take(70_000));
    assert!(
        verify(
            &bytes,
            Some(&TrustedIssuerRegistry::from_trusted_json(&r).unwrap()),
            Some(&expected()),
            TrustedTime::KnownUtc(NOW)
        )
        .is_ok()
    );
    let missing = verify(&bytes, None, Some(&expected()), TrustedTime::KnownUtc(NOW)).unwrap_err();
    assert_eq!(missing, VerificationError::MissingRegistry);
    assert_eq!(
        verify(
            &bytes,
            Some(&registry(&registry_value())),
            None,
            TrustedTime::KnownUtc(NOW)
        )
        .unwrap_err(),
        VerificationError::MissingExpected
    );
    assert_eq!(
        verify(
            &bytes,
            Some(&registry(&registry_value())),
            Some(&expected()),
            TrustedTime::Uncertain
        )
        .unwrap_err(),
        VerificationError::UncertainTime
    );
}
#[test]
fn registry_is_closed_unique_typed_and_independent_of_signed_document() {
    let good = registry_value();
    for field in ["version", "issuers"] {
        let mut r = good.clone();
        r.as_object_mut().unwrap().remove(field);
        assert!(
            TrustedIssuerRegistry::from_trusted_json(&serde_json::to_vec(&r).unwrap()).is_err()
        );
    }
    let mut r = good.clone();
    r["client_approved"] = json!(true);
    assert!(TrustedIssuerRegistry::from_trusted_json(&serde_json::to_vec(&r).unwrap()).is_err());
    let mut r = good.clone();
    r["issuers"][0]["arbitrary"] = json!("PRIVATE_SENTINEL");
    assert!(TrustedIssuerRegistry::from_trusted_json(&serde_json::to_vec(&r).unwrap()).is_err());
    let mut r = good.clone();
    r["issuers"]
        .as_array_mut()
        .unwrap()
        .push(good["issuers"][0].clone());
    assert!(TrustedIssuerRegistry::from_trusted_json(&serde_json::to_vec(&r).unwrap()).is_err());
    for field in [
        "issuer_id",
        "key_id",
        "algorithm",
        "public_key",
        "scopes",
        "not_before",
        "expires_at",
        "revoked",
    ] {
        let mut r = good.clone();
        r["issuers"][0].as_object_mut().unwrap().remove(field);
        assert!(
            TrustedIssuerRegistry::from_trusted_json(&serde_json::to_vec(&r).unwrap()).is_err(),
            "{field}"
        );
    }
    for (field, value) in [
        ("issuer_id", json!("")),
        ("key_id", json!("x".repeat(129))),
        ("algorithm", json!("RSA")),
        ("scopes", json!([])),
        ("scopes", json!(["ReleaseSigner", "ReleaseSigner"])),
        ("revoked", json!("false")),
        ("not_before", json!("2026-11-01T00:00:00+00:00")),
        ("expires_at", json!("2026-10-01T00:00:00Z")),
    ] {
        let mut r = good.clone();
        r["issuers"][0][field] = value;
        assert!(
            TrustedIssuerRegistry::from_trusted_json(&serde_json::to_vec(&r).unwrap()).is_err(),
            "{field}"
        );
    }
    let mut v = document();
    v["registry"] = good;
    assert_eq!(
        check(&v, &registry_value(), NOW).unwrap_err(),
        VerificationError::InvalidDocument
    );
}
#[test]
fn release_fields_are_closed_required_and_signature_binds_non_context_metadata() {
    let good = document();
    for field in good.as_object().unwrap().keys() {
        let mut v = good.clone();
        v.as_object_mut().unwrap().remove(field);
        let bytes = serde_json::to_vec(&v).unwrap();
        assert!(
            verify(
                &bytes,
                Some(&registry(&registry_value())),
                Some(&expected()),
                TrustedTime::KnownUtc(NOW)
            )
            .is_err(),
            "{field}"
        );
    }
    let bytes = signed(&good);
    let text = String::from_utf8(bytes.clone()).unwrap();
    for extra in [r#", "version":1}"#, r#", "ver\u0073ion":1}"#] {
        let duplicate = text.trim_end_matches('}').to_owned() + extra;
        assert_eq!(
            verify(
                duplicate.as_bytes(),
                Some(&registry(&registry_value())),
                Some(&expected()),
                TrustedTime::KnownUtc(NOW)
            )
            .unwrap_err(),
            VerificationError::InvalidDocument
        );
    }
    let mut v: Value = serde_json::from_slice(&bytes).unwrap();
    v["authorization_id"] = json!("changed-but-schema-valid");
    assert_eq!(
        verify(
            &serde_json::to_vec(&v).unwrap(),
            Some(&registry(&registry_value())),
            Some(&expected()),
            TrustedTime::KnownUtc(NOW)
        )
        .unwrap_err(),
        VerificationError::InvalidSignature
    );
    let mut v = document();
    v["record_type"] = json!("InstallationPermit");
    assert_eq!(
        check(&v, &registry_value(), NOW).unwrap_err(),
        VerificationError::InvalidDocument
    );
}
#[test]
fn every_expected_field_is_compared_without_normalization() {
    let good = document();
    for (field, value) in [
        ("deployment_id", json!("SYNTHETIC-deployment")),
        ("channel", json!("synthetic ")),
        ("release_id", json!("other")),
        ("source_commit", json!("3".repeat(40))),
        ("source_tree", json!("3".repeat(40))),
        ("release_manifest_sha256", json!("3".repeat(64))),
        ("migration_plan_sha256", json!("3".repeat(64))),
        ("phase0_checksum", json!("3".repeat(64))),
        ("migration_from", json!(1)),
        ("migration_target", json!(2)),
    ] {
        let mut v = good.clone();
        v[field] = value;
        assert_eq!(
            check(&v, &registry_value(), NOW).unwrap_err(),
            VerificationError::ContextMismatch,
            "{field}"
        );
    }
}
#[test]
fn current_key_registry_version_revocation_and_exact_scope_hashes() {
    let d = document();
    let base = registry_value();
    for field in ["issuer_id", "key_id"] {
        let mut v = d.clone();
        v[field] = json!("not-provisioned");
        assert_eq!(
            check(&v, &base, NOW).unwrap_err(),
            VerificationError::UnknownIssuer
        );
    }
    for (field, value) in [
        ("revoked", json!(true)),
        ("not_before", json!("2026-11-29T12:00:00.000000000001Z")),
        ("expires_at", json!(NOW)),
    ] {
        let mut r = base.clone();
        r["issuers"][0][field] = value;
        assert_eq!(
            check(&d, &r, NOW).unwrap_err(),
            VerificationError::KeyNotCurrent
        );
    }
    for i in 0..3 {
        let mut r = base.clone();
        r["issuers"][0]["scopes"].as_array_mut().unwrap().remove(i);
        assert_eq!(
            check(&d, &r, NOW).unwrap_err(),
            VerificationError::ScopeMismatch
        );
    }
    let mut r = base.clone();
    r["issuers"][0]["scopes"][1] = json!(format!(
        "deployment-sha256:{:X}",
        Sha256::digest(expected().deployment_id.as_bytes())
    ));
    assert_eq!(
        check(&d, &r, NOW).unwrap_err(),
        VerificationError::ScopeMismatch
    );
    let mut v = d.clone();
    v["trust_registry_version"] = json!(2);
    assert_eq!(
        check(&v, &base, NOW).unwrap_err(),
        VerificationError::RegistryVersionTooOld
    );
    for number in ["1.0", "10e-1", "1e400", "9007199254740991"] {
        let raw = String::from_utf8(serde_json::to_vec(&base).unwrap())
            .unwrap()
            .replace("\"version\":1", &format!("\"version\":{number}"));
        let r = TrustedIssuerRegistry::from_trusted_json(raw.as_bytes()).unwrap();
        assert!(
            verify(
                &signed(&d),
                Some(&r),
                Some(&expected()),
                TrustedTime::KnownUtc(NOW)
            )
            .is_ok()
        );
    }
}
#[test]
fn signed_numbers_are_canonical_and_interoperable_not_rounded() {
    let bytes = String::from_utf8(signed(&document())).unwrap();
    let r = registry(&registry_value());
    for field in ["version", "trust_registry_version", "migration_target"] {
        for raw in [
            "1.0",
            "1e0",
            "10e-1",
            "true",
            "\"1\"",
            "-1",
            "0",
            "9007199254740992",
        ] {
            let altered = bytes.replace(&format!("\"{field}\":1"), &format!("\"{field}\":{raw}"));
            assert_eq!(
                verify(
                    altered.as_bytes(),
                    Some(&r),
                    Some(&expected()),
                    TrustedTime::KnownUtc(NOW)
                )
                .unwrap_err(),
                VerificationError::InvalidDocument,
                "{field}: {raw}"
            );
        }
    }
    for raw in ["-0", "0.0", "0e0"] {
        let altered = bytes.replace("\"migration_from\":0", &format!("\"migration_from\":{raw}"));
        assert_eq!(
            verify(
                altered.as_bytes(),
                Some(&r),
                Some(&expected()),
                TrustedTime::KnownUtc(NOW)
            )
            .unwrap_err(),
            VerificationError::InvalidDocument
        );
    }
}
#[test]
fn utc_fraction_edges_lifetime_half_open_and_calendar() {
    let base = document();
    let r = registry_value();
    for (issued, expires, now, ok) in [
        (NOW, "2026-12-06T12:00:00Z", NOW, true),
        (NOW, "2026-12-06T12:00:00.000000000001Z", NOW, false),
        (NOW, NOW, NOW, false),
        (
            "2026-11-29T12:00:00.000000000001Z",
            "2026-11-29T12:00:00.000000000003Z",
            "2026-11-29T12:00:00.000000000002Z",
            true,
        ),
        (
            "2026-11-29T12:00:00.000000000001Z",
            "2026-11-29T12:00:00.000000000003Z",
            NOW,
            false,
        ),
        (
            "2026-11-29T12:00:00.000000000001Z",
            "2026-11-29T12:00:00.000000000003Z",
            "2026-11-29T12:00:00.000000000003Z",
            false,
        ),
    ] {
        let mut v = base.clone();
        v["issued_at"] = json!(issued);
        v["expires_at"] = json!(expires);
        assert_eq!(check(&v, &r, now).is_ok(), ok, "{issued} {expires} {now}");
    }
    for invalid in [
        "2026-02-29T12:00:00Z",
        "2026-11-29T24:00:00Z",
        "2026-11-29T12:00:00.Z",
        "2026-11-29T12:00:00+00:00",
        "2026-11-29T12:00:00z",
    ] {
        let mut v = base.clone();
        v["issued_at"] = json!(invalid);
        assert!(check(&v, &r, NOW).is_err(), "{invalid}");
    }
}
#[test]
fn strict_crypto_and_canonical_base64url_and_redacted_failures() {
    let bytes = signed(&document());
    let r = registry(&registry_value());
    let mut v: Value = serde_json::from_slice(&bytes).unwrap();
    for signature in [
        "A".repeat(86),
        format!("{}=", v["signature"].as_str().unwrap()),
        "!".repeat(86),
    ] {
        v["signature"] = json!(signature);
        assert_eq!(
            verify(
                &serde_json::to_vec(&v).unwrap(),
                Some(&r),
                Some(&expected()),
                TrustedTime::KnownUtc(NOW)
            )
            .unwrap_err(),
            VerificationError::InvalidSignature
        );
    }
    let mut rjson = registry_value();
    rjson["issuers"][0]["public_key"] = json!(URL_SAFE_NO_PAD.encode([0; 32]));
    assert!(
        TrustedIssuerRegistry::from_trusted_json(&serde_json::to_vec(&rjson).unwrap()).is_err()
    );
    let err = verify(
        b"PRIVATE_SENTINEL",
        Some(&r),
        Some(&expected()),
        TrustedTime::KnownUtc(NOW),
    )
    .unwrap_err();
    assert!(!format!("{err:?}{err}").contains("PRIVATE_SENTINEL"));
    assert!(!format!("{r:?}").contains("test-issuer"));
}

#[test]
fn rfc8785_layout_unicode_escapes_and_scope_utf8_are_exact() {
    let mut d = document();
    d["authorization_id"] = json!("authorization-é-😀");
    let bytes = signed(&d);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    let pretty = serde_json::to_vec_pretty(&v).unwrap();
    assert!(
        verify(
            &pretty,
            Some(&registry(&registry_value())),
            Some(&expected()),
            TrustedTime::KnownUtc(NOW)
        )
        .is_ok()
    );
    let escaped = String::from_utf8(bytes)
        .unwrap()
        .replace('é', "\\u00e9")
        .replace('😀', "\\ud83d\\ude00");
    assert!(
        verify(
            escaped.as_bytes(),
            Some(&registry(&registry_value())),
            Some(&expected()),
            TrustedTime::KnownUtc(NOW)
        )
        .is_ok()
    );
    let mut e = expected();
    e.deployment_id = "deployment-e\u{301}";
    e.channel = "channel-e\u{301}";
    d["deployment_id"] = json!(e.deployment_id);
    d["channel"] = json!(e.channel);
    let mut r = registry_value();
    r["issuers"][0]["scopes"][1] = json!(format!(
        "deployment-sha256:{:x}",
        Sha256::digest(e.deployment_id.as_bytes())
    ));
    r["issuers"][0]["scopes"][2] = json!(format!(
        "release-channel-sha256:{:x}",
        Sha256::digest(e.channel.as_bytes())
    ));
    assert!(
        verify(
            &signed(&d),
            Some(&registry(&r)),
            Some(&e),
            TrustedTime::KnownUtc(NOW)
        )
        .is_ok()
    );
    r["issuers"][0]["scopes"][1] = json!(format!(
        "deployment-sha256:{:x}",
        Sha256::digest("deployment-é".as_bytes())
    ));
    assert_eq!(
        verify(
            &signed(&d),
            Some(&registry(&r)),
            Some(&e),
            TrustedTime::KnownUtc(NOW)
        )
        .unwrap_err(),
        VerificationError::ScopeMismatch
    );
}
#[test]
fn canonical_unused_base64_bits_and_noncanonical_scalar_are_rejected() {
    let key = URL_SAFE_NO_PAD.encode(signer().verifying_key().to_bytes());
    let sig = signer().sign(b"synthetic message");
    let encoded = URL_SAFE_NO_PAD.encode(sig.to_bytes());
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let change_bits = |s: &str| {
        let mut bytes = s.as_bytes().to_vec();
        let last = bytes.len() - 1;
        let i = alphabet.iter().position(|c| *c == bytes[last]).unwrap();
        bytes[last] = alphabet[i + 1];
        String::from_utf8(bytes).unwrap()
    };
    assert!(decode::<32>(&change_bits(&key)).is_none());
    assert!(decode::<64>(&change_bits(&encoded)).is_none());
    let mut r = registry_value();
    r["issuers"][0]["public_key"] = json!(change_bits(&key));
    assert!(TrustedIssuerRegistry::from_trusted_json(&serde_json::to_vec(&r).unwrap()).is_err());
    let bytes = signed(&document());
    let mut d: Value = serde_json::from_slice(&bytes).unwrap();
    let mut sigbytes = decode::<64>(d["signature"].as_str().unwrap()).unwrap();
    sigbytes[63] |= 0xf0;
    d["signature"] = json!(URL_SAFE_NO_PAD.encode(sigbytes));
    assert_eq!(
        verify(
            &serde_json::to_vec(&d).unwrap(),
            Some(&registry(&registry_value())),
            Some(&expected()),
            TrustedTime::KnownUtc(NOW)
        )
        .unwrap_err(),
        VerificationError::InvalidSignature
    );
}
#[test]
fn registry_duplicate_fields_cardinality_and_utc_subnanosecond_key_boundaries() {
    let raw = serde_json::to_string(&registry_value()).unwrap();
    let dup = raw.trim_end_matches('}').to_owned() + ",\"version\":1}";
    assert!(TrustedIssuerRegistry::from_trusted_json(dup.as_bytes()).is_err());
    for version in [
        "0",
        "-1",
        "1.1",
        "true",
        "\"1\"",
        "{\"$serde_json::private::Number\":\"1e400\"}",
    ] {
        let r = raw.replace("\"version\":1", &format!("\"version\":{version}"));
        assert!(TrustedIssuerRegistry::from_trusted_json(r.as_bytes()).is_err());
    }
    let mut r = registry_value();
    r["issuers"][0]["scopes"] = json!(vec!["scope"; 65]);
    assert!(TrustedIssuerRegistry::from_trusted_json(&serde_json::to_vec(&r).unwrap()).is_err());
    let mut r = registry_value();
    r["issuers"] = json!([]);
    assert!(TrustedIssuerRegistry::from_trusted_json(&serde_json::to_vec(&r).unwrap()).is_err());
    let mut r = registry_value();
    r["issuers"][0]["not_before"] = json!("2026-11-29T12:00:00.000000000001Z");
    r["issuers"][0]["expires_at"] = json!("2026-11-29T12:00:00.000000000003Z");
    assert!(check(&document(), &r, "2026-11-29T12:00:00.000000000002Z").is_ok());
    assert_eq!(
        check(&document(), &r, "2026-11-29T12:00:00.000000000003Z").unwrap_err(),
        VerificationError::KeyNotCurrent
    );
}

#[test]
fn schema_objects_cannot_be_supplied_as_positional_arrays() {
    let r = registry_value();
    assert!(
        TrustedIssuerRegistry::from_trusted_json(
            &serde_json::to_vec(&json!([1, r["issuers"]])).unwrap()
        )
        .is_err()
    );
    let key = &r["issuers"][0];
    let mut positional = r.clone();
    positional["issuers"][0] = json!([
        key["issuer_id"],
        key["key_id"],
        key["algorithm"],
        key["public_key"],
        key["scopes"],
        key["not_before"],
        key["expires_at"],
        key["revoked"]
    ]);
    assert!(
        TrustedIssuerRegistry::from_trusted_json(&serde_json::to_vec(&positional).unwrap())
            .is_err()
    );
}

#[test]
fn registry_ids_are_individually_unique_and_lookup_retains_the_pair() {
    for changed_field in ["issuer_id", "key_id"] {
        let mut r = registry_value();
        let mut second = r["issuers"][0].clone();
        second[changed_field] = json!("second-synthetic-id");
        r["issuers"].as_array_mut().unwrap().push(second);
        assert_eq!(
            TrustedIssuerRegistry::from_trusted_json(&serde_json::to_vec(&r).unwrap()).unwrap_err(),
            VerificationError::InvalidRegistry
        );
    }

    let mut r = registry_value();
    let mut second = r["issuers"][0].clone();
    second["issuer_id"] = json!("second-issuer");
    second["key_id"] = json!("second-key");
    r["issuers"].as_array_mut().unwrap().push(second);
    assert!(check(&document(), &r, NOW).is_ok());
    let mut d = document();
    d["issuer_id"] = json!("second-issuer");
    assert_eq!(
        check(&d, &r, NOW).unwrap_err(),
        VerificationError::UnknownIssuer
    );
    d["key_id"] = json!("second-key");
    assert!(check(&d, &r, NOW).is_ok());
    d["issuer_id"] = json!("test-issuer");
    assert_eq!(
        check(&d, &r, NOW).unwrap_err(),
        VerificationError::UnknownIssuer
    );
}

#[test]
fn invalid_leap_seconds_fail_in_all_five_time_inputs() {
    for (field, value) in [
        ("issued_at", "2026-11-29T11:00:60Z"),
        ("expires_at", "2026-11-30T11:00:60Z"),
    ] {
        let mut d = document();
        d[field] = json!(value);
        assert_eq!(
            check(&d, &registry_value(), NOW).unwrap_err(),
            VerificationError::InvalidDocument
        );
    }
    assert_eq!(
        check(&document(), &registry_value(), "2026-11-29T12:00:60Z").unwrap_err(),
        VerificationError::InvalidTime
    );
    for (field, value) in [
        ("not_before", "2026-11-01T00:00:60Z"),
        ("expires_at", "2026-12-31T12:00:60Z"),
    ] {
        let mut r = registry_value();
        r["issuers"][0][field] = json!(value);
        assert_eq!(
            TrustedIssuerRegistry::from_trusted_json(&serde_json::to_vec(&r).unwrap()).unwrap_err(),
            VerificationError::InvalidRegistry
        );
    }
}

#[test]
fn known_leap_second_counts_toward_exact_elapsed_lifetime() {
    let mut r = registry_value();
    r["issuers"][0]["not_before"] = json!("1990-01-01T00:00:00Z");
    r["issuers"][0]["expires_at"] = json!("1992-01-01T00:00:00Z");
    let mut d = document();
    d["issued_at"] = json!("1990-12-25T00:00:00Z");
    d["expires_at"] = json!("1990-12-31T23:59:60Z");
    assert!(check(&d, &r, "1990-12-25T00:00:01Z").is_ok());
    for expiry in ["1990-12-31T23:59:60.0000000001Z", "1991-01-01T00:00:00Z"] {
        d["expires_at"] = json!(expiry);
        assert_eq!(
            check(&d, &r, "1990-12-25T00:00:01Z").unwrap_err(),
            VerificationError::InvalidDocument
        );
    }
    d["issued_at"] = json!("1990-12-31T23:59:60Z");
    d["expires_at"] = json!("1991-01-01T00:00:01Z");
    assert!(check(&d, &r, "1991-01-01T00:00:00Z").is_ok());
    assert!(check(&d, &r, "1990-12-31T23:59:60.0000000001Z").is_ok());
    assert_eq!(
        check(&d, &r, "1991-01-01T00:00:01Z").unwrap_err(),
        VerificationError::AuthorizationNotCurrent
    );
}

#[test]
fn leap_elapsed_arithmetic_and_decimal_padding_are_exact() {
    let parse = |s| time::UtcTime::parse(s).unwrap();
    let before = parse("1990-12-31T23:59:59.12345678901Z");
    let leap = parse("1990-12-31T23:59:60.1234567890100Z");
    let midnight = parse("1991-01-01T00:00:00.12345678901Z");
    assert!(before < leap && leap < midnight);
    assert!(before.plus_seconds(1).unwrap() == leap);
    assert!(leap.plus_seconds(1).unwrap() == midnight);
    assert!(before.plus_seconds(2).unwrap() == midnight);
    assert!(time::UtcTime::parse("1990-12-30T23:59:60Z").is_none());
    assert!(time::UtcTime::parse("2030-12-31T23:59:60Z").is_none());
}

#[test]
fn verified_intervals_recheck_exact_key_expiry_and_not_before() {
    let mut r = registry_value();
    r["issuers"][0]["not_before"] = json!(NOW);
    r["issuers"][0]["expires_at"] = json!("2026-11-29T12:00:00.0000000002Z");
    let proof = check(&document(), &r, NOW).unwrap();
    for now in [
        NOW,
        "2026-11-29T12:00:00.0000000001Z",
        "2026-11-29T12:00:00.00000000010000Z",
    ] {
        assert_eq!(proof.recheck_at(TrustedTime::KnownUtc(now)), Ok(()));
    }
    for now in [
        "2026-11-29T11:59:59.999999999999Z",
        "2026-11-29T12:00:00.0000000002Z",
        "2026-11-29T12:00:00.0000000003Z",
    ] {
        assert_eq!(
            proof.recheck_at(TrustedTime::KnownUtc(now)),
            Err(VerificationError::KeyNotCurrent)
        );
    }
    r["issuers"][0]["revoked"] = json!(true);
    assert_eq!(
        check(&document(), &r, NOW).unwrap_err(),
        VerificationError::KeyNotCurrent
    );
}

#[test]
fn verified_intervals_recheck_exact_authorization_and_safe_clock() {
    let r = registry_value();
    let mut d = document();
    d["issued_at"] = json!("2026-11-29T11:00:00.0000000001Z");
    d["expires_at"] = json!("2026-11-29T12:00:00.0000000002Z");
    let proof = check(&d, &r, NOW).unwrap();
    assert_eq!(
        proof.recheck_at(TrustedTime::KnownUtc("2026-11-29T11:00:00.000000000100Z")),
        Ok(())
    );
    assert_eq!(
        proof.recheck_at(TrustedTime::KnownUtc("2026-11-29T11:00:00Z")),
        Err(VerificationError::AuthorizationNotCurrent)
    );
    assert_eq!(
        proof.recheck_at(TrustedTime::KnownUtc("2026-11-29T12:00:00.0000000002Z")),
        Err(VerificationError::AuthorizationNotCurrent)
    );
    assert_eq!(
        proof.recheck_at(TrustedTime::Uncertain),
        Err(VerificationError::UncertainTime)
    );
    assert_eq!(
        proof.recheck_at(TrustedTime::KnownUtc("2026-11-29T12:00:60Z")),
        Err(VerificationError::InvalidTime)
    );
    assert_eq!(
        format!("{proof:?}"),
        "VerifiedReleaseAuthorization { _private: () }"
    );
}

#[test]
fn registry_revision_accessor_preserves_exact_unbounded_positive_integer() {
    for token in [
        "18446744073709551615",
        "18446744073709551616",
        "184467440737095516160e-1",
        "1e1000000000",
    ] {
        let wire = serde_json::to_string(&registry_value()).unwrap().replacen(
            "\"version\":1",
            &format!("\"version\":{token}"),
            1,
        );
        let registry = TrustedIssuerRegistry::from_trusted_json(wire.as_bytes()).unwrap();
        assert_eq!(
            registry.version(),
            &token.parse::<PositiveInteger>().unwrap()
        );
    }
}

#[test]
fn verified_key_recheck_retains_real_leap_second_and_full_fraction() {
    let mut r = registry_value();
    r["issuers"][0]["not_before"] = json!("1990-01-01T00:00:00Z");
    r["issuers"][0]["expires_at"] = json!("1990-12-31T23:59:60.0000000002Z");
    let mut d = document();
    d["issued_at"] = json!("1990-12-31T23:59:59Z");
    d["expires_at"] = json!("1991-01-01T00:00:01Z");
    let proof = check(&d, &r, "1990-12-31T23:59:60Z").unwrap();
    assert_eq!(
        proof.recheck_at(TrustedTime::KnownUtc("1990-12-31T23:59:60.0000000001Z")),
        Ok(())
    );
    for now in ["1990-12-31T23:59:60.000000000200Z", "1991-01-01T00:00:00Z"] {
        assert_eq!(
            proof.recheck_at(TrustedTime::KnownUtc(now)),
            Err(VerificationError::KeyNotCurrent)
        );
    }
}

#[test]
fn success_debug_preserves_legacy_compact_and_pretty_formats() {
    let proof = check(&document(), &registry_value(), NOW).unwrap();
    assert_eq!(
        format!("{proof:?}"),
        "VerifiedReleaseAuthorization { _private: () }"
    );
    assert_eq!(
        format!("{proof:#?}"),
        "VerifiedReleaseAuthorization {\n    _private: (),\n}"
    );
    assert_eq!(proof.recheck_at(TrustedTime::KnownUtc(NOW)), Ok(()));
}

#[cfg(feature = "ft-continuous")]
#[test]
fn continuous_signed_window_boundaries() {
    let mut e = expected();
    e.channel = "ft-operator-v1";
    let mut r = registry_value();
    let mut v = document();
    v["channel"] = json!(e.channel);
    v["authorization_id"] = json!("ft-operator-continuous-v1");
    v["issuer_id"] = json!("ft-operator-release");
    v["expires_at"] = json!("2026-12-29T11:00:00Z");
    r["issuers"][0]["issuer_id"] = v["issuer_id"].clone();
    r["issuers"][0]["scopes"][2] = json!(format!("release-channel-sha256:{:x}", Sha256::digest(e.channel.as_bytes())));
    r["issuers"][0]["not_before"] = v["issued_at"].clone();
    r["issuers"][0]["expires_at"] = v["expires_at"].clone();
    let valid = |doc: &Value, reg: &Value, now: &str| {
        verify(&signed(doc), Some(&registry(reg)), Some(&e), TrustedTime::KnownUtc(now)).is_ok()
    };
    let enabled = std::env::var("GENEZIS_FT_PROFILE").as_deref() == Ok("operator-v1");
    assert_eq!(valid(&v, &r, NOW), enabled);
    assert!(!valid(&v, &r, "2026-12-29T11:00:00Z"));
    let mut bad = v.clone();
    bad["expires_at"] = json!("2026-12-29T11:00:01Z");
    assert!(!valid(&bad, &r, NOW));
    bad = v.clone();
    bad["authorization_id"] = json!("ft-operator-install");
    assert!(!valid(&bad, &r, NOW));
    r["issuers"][0]["revoked"] = json!(true);
    assert!(!valid(&v, &r, NOW));
    r["issuers"][0]["revoked"] = json!(false);
    r["issuers"][0]["expires_at"] = json!("2026-12-29T11:00:01Z");
    assert!(!valid(&v, &r, NOW));
}

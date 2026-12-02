use super::*;
use crate::release_integrity::EntryKind;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::{Signer, SigningKey};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const NOW: &str = "2026-11-29T12:00:00Z";
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
// Public synthetic seed only, never deployment credentials.
fn signer() -> SigningKey {
    SigningKey::from_bytes(&[0x43; 32])
}
fn selected() -> ExpectedSnapshot<'static> {
    ExpectedSnapshot {
        deployment_id: "synthetic-deployment",
        channel: "synthetic",
        release_id: "synthetic-release",
        source_commit: "1111111111111111111111111111111111111111",
        source_tree: "2222222222222222222222222222222222222222",
        from_schema: 0,
    }
}
fn fixture() -> Vec<(String, Vec<u8>)> {
    let mut files: Vec<(String, Vec<u8>)> = [
        ("bin/genezis-core", "synthetic non-executable bytes"),
        ("web/index.html", "synthetic index"),
        ("web/assets/test.js", "synthetic asset"),
        ("web/vendor/telegram-web-app.js", "synthetic vendor"),
        ("migrations/phase0.sql", "synthetic phase0; not executed"),
        (
            "migrations/1_initial.sql",
            "synthetic migration; not executed",
        ),
        ("LICENSES/test.txt", "synthetic license"),
        ("sbom.json", "{}"),
    ]
    .into_iter()
    .map(|(p, b)| (p.to_owned(), b.as_bytes().to_vec()))
    .collect();
    let list: Vec<Value> = files
        .iter()
        .map(|(p, b)| json!({"path":p,"sha256":digest(b),"bytes":b.len()}))
        .collect();
    let assets = format!("assets/test.js\0{}\n", digest(b"synthetic asset"));
    let vendor = b"{}";
    let e = selected();
    let manifest = json!({"release_id":e.release_id,"source_commit":e.source_commit,"source_tree":e.source_tree,
        "backend_lock_sha256":"a".repeat(64),"frontend_lock_sha256":"b".repeat(64),
        "assets_sha256":digest(assets.as_bytes()),"schema_min":1,"schema_max":1,"migration_target":1,
        "target":"x86_64-unknown-linux-gnu","toolchain_revision":"BUILD-STACK-1","built_at":"2026-11-29T00:00:00Z",
        "files":list,"vendor_lock_sha256":digest(vendor),"phase0_checksum":digest(b"synthetic phase0; not executed"),
        "op_auth_schema_version":1,"recovery_schema_version":1});
    files.push(("vendor-lock.json".into(), vendor.to_vec()));
    files.push((
        "release.json".into(),
        serde_json::to_vec(&manifest).unwrap(),
    ));
    files
}
fn entries(files: &[(String, Vec<u8>)]) -> Vec<SnapshotEntry<'_>> {
    files
        .iter()
        .map(|(path, bytes)| SnapshotEntry {
            path,
            bytes,
            kind: EntryKind::File,
            migration_transactional: if path == "migrations/1_initial.sql" {
                Some(true)
            } else {
                None
            },
        })
        .collect()
}
fn registry_value() -> Value {
    let e = selected();
    let v = json!({"version":1,"issuers":[{"issuer_id":"synthetic-issuer","key_id":"synthetic-key","algorithm":"Ed25519",
        "public_key":URL_SAFE_NO_PAD.encode(signer().verifying_key().to_bytes()),"revoked":false,
        "not_before":"2026-11-01T00:00:00Z","expires_at":"2027-01-01T00:00:00Z",
        "scopes":["ReleaseSigner",format!("deployment-sha256:{}",digest(e.deployment_id.as_bytes())),format!("release-channel-sha256:{}",digest(e.channel.as_bytes()))]}]});
    v
}
fn registry() -> TrustedIssuerRegistry {
    TrustedIssuerRegistry::from_trusted_json(&serde_json::to_vec(&registry_value()).unwrap())
        .unwrap()
}
fn authorization(files: &[(String, Vec<u8>)]) -> Value {
    let i = verify_integrity(&entries(files), 0).unwrap();
    let e = selected();
    json!({"version":1,"record_type":"ReleaseAuthorization","authorization_id":"synthetic-authorization",
        "issuer_id":"synthetic-issuer","key_id":"synthetic-key","trust_registry_version":1,
        "deployment_id":e.deployment_id,"channel":e.channel,"release_id":i.release_id(),"source_commit":i.source_commit(),"source_tree":i.source_tree(),
        "release_manifest_sha256":i.release_manifest_sha256(),"migration_plan_sha256":i.migration_plan_sha256(),"phase0_checksum":i.phase0_checksum(),
        "migration_from":0,"migration_target":i.migration_target(),"issued_at":"2026-11-29T11:00:00Z","expires_at":"2026-11-30T11:00:00Z"})
}
fn sign(mut v: Value) -> Vec<u8> {
    let canonical = serde_json_canonicalizer::to_vec(&v).unwrap();
    v["signature"] = json!(URL_SAFE_NO_PAD.encode(signer().sign(&canonical).to_bytes()));
    serde_json::to_vec(&v).unwrap()
}
#[test]
fn exact_snapshot_and_current_external_authority_are_required() {
    let files = fixture();
    let a = sign(authorization(&files));
    let r = registry();
    let e = selected();
    assert!(
        verify_release(
            &entries(&files),
            &a,
            Some(&r),
            Some(&e),
            TrustedTime::KnownUtc(NOW)
        )
        .is_ok()
    );
    assert_eq!(
        verify_release(
            &entries(&files),
            &a,
            Some(&r),
            None,
            TrustedTime::KnownUtc(NOW)
        )
        .unwrap_err(),
        VerificationError::MissingExpected
    );
    assert_eq!(
        verify_release(
            &entries(&files),
            &a,
            None,
            Some(&e),
            TrustedTime::KnownUtc(NOW)
        )
        .unwrap_err(),
        VerificationError::Authorization(release_authorization::VerificationError::MissingRegistry)
    );
    assert_eq!(
        verify_release(
            &entries(&files),
            &a,
            Some(&r),
            Some(&e),
            TrustedTime::Uncertain
        )
        .unwrap_err(),
        VerificationError::Authorization(release_authorization::VerificationError::UncertainTime)
    );
    assert_eq!(
        verify_release(
            &entries(&files),
            &a,
            Some(&r),
            Some(&e),
            TrustedTime::KnownUtc("2026-11-30T11:00:00Z")
        )
        .unwrap_err(),
        VerificationError::Authorization(
            release_authorization::VerificationError::AuthorizationNotCurrent
        )
    );
}
#[test]
fn correctly_signed_unselected_release_cannot_replace_selection() {
    let files = fixture();
    let a = sign(authorization(&files));
    let r = registry();
    for field in 0..3 {
        let mut e = selected();
        match field {
            0 => e.release_id = "other",
            1 => e.source_commit = "3333333333333333333333333333333333333333",
            _ => e.source_tree = "4444444444444444444444444444444444444444",
        }
        assert_eq!(
            verify_release(
                &entries(&files),
                &a,
                Some(&r),
                Some(&e),
                TrustedTime::KnownUtc(NOW)
            )
            .unwrap_err(),
            VerificationError::ContextMismatch
        );
    }
}
#[test]
fn signed_context_cannot_substitute_computed_digests_or_selected_facts() {
    let files = fixture();
    let r = registry();
    let e = selected();
    let good = authorization(&files);
    for (field, value) in [
        ("release_manifest_sha256", json!("f".repeat(64))),
        ("migration_plan_sha256", json!("e".repeat(64))),
        ("phase0_checksum", json!("d".repeat(64))),
        ("migration_from", json!(1)),
        ("migration_target", json!(2)),
        ("deployment_id", json!("other")),
        ("channel", json!("other")),
    ] {
        let mut v = good.clone();
        v[field] = value;
        assert_eq!(
            verify_release(
                &entries(&files),
                &sign(v),
                Some(&r),
                Some(&e),
                TrustedTime::KnownUtc(NOW)
            )
            .unwrap_err(),
            VerificationError::Authorization(
                release_authorization::VerificationError::ContextMismatch
            )
        );
    }
    let mut changed = files.clone();
    changed[0].1.push(0);
    assert_eq!(
        verify_release(
            &entries(&changed),
            &sign(good),
            Some(&r),
            Some(&e),
            TrustedTime::KnownUtc(NOW)
        )
        .unwrap_err(),
        VerificationError::InvalidIntegrity
    );
}

#[test]
fn verified_release_retains_checked_authorization_for_final_time_admission() {
    let files = fixture();
    let mut auth = authorization(&files);
    auth["expires_at"] = json!("2026-11-29T12:00:00.0000000002Z");
    let proof = verify_release(
        &entries(&files),
        &sign(auth),
        Some(&registry()),
        Some(&selected()),
        TrustedTime::KnownUtc(NOW),
    )
    .unwrap();
    assert_eq!(
        proof.recheck_at(TrustedTime::KnownUtc("2026-11-29T12:00:00.0000000001Z")),
        Ok(())
    );
    assert_eq!(
        proof.recheck_at(TrustedTime::KnownUtc("2026-11-29T12:00:00.0000000002Z")),
        Err(VerificationError::Authorization(
            release_authorization::VerificationError::AuthorizationNotCurrent
        ))
    );
    assert_eq!(
        proof.recheck_at(TrustedTime::Uncertain),
        Err(VerificationError::Authorization(
            release_authorization::VerificationError::UncertainTime
        ))
    );
}

#[test]
fn verified_release_rechecks_selected_key_not_just_authorization_expiry() {
    let files = fixture();
    let auth = sign(authorization(&files));
    let mut wire = registry_value();
    wire["issuers"][0]["expires_at"] = json!("2026-11-29T12:00:00.0000000002Z");
    let r = TrustedIssuerRegistry::from_trusted_json(&serde_json::to_vec(&wire).unwrap()).unwrap();
    let proof = verify_release(
        &entries(&files),
        &auth,
        Some(&r),
        Some(&selected()),
        TrustedTime::KnownUtc(NOW),
    )
    .unwrap();
    assert_eq!(
        proof.recheck_at(TrustedTime::KnownUtc("2026-11-29T12:00:00.0000000001Z")),
        Ok(())
    );
    assert_eq!(
        proof.recheck_at(TrustedTime::KnownUtc("2026-11-29T12:00:00.0000000002Z")),
        Err(VerificationError::Authorization(
            release_authorization::VerificationError::KeyNotCurrent
        ))
    );
    assert_eq!(
        proof.recheck_at(TrustedTime::KnownUtc("2026-11-29T12:00:01Z")),
        Err(VerificationError::Authorization(
            release_authorization::VerificationError::KeyNotCurrent
        ))
    );
    wire["issuers"][0]["revoked"] = json!(true);
    let revoked =
        TrustedIssuerRegistry::from_trusted_json(&serde_json::to_vec(&wire).unwrap()).unwrap();
    assert_eq!(
        verify_release(
            &entries(&files),
            &auth,
            Some(&revoked),
            Some(&selected()),
            TrustedTime::KnownUtc(NOW)
        )
        .unwrap_err(),
        VerificationError::Authorization(release_authorization::VerificationError::KeyNotCurrent)
    );
}

#[test]
fn success_debug_preserves_legacy_compact_and_pretty_formats() {
    let files = fixture();
    let proof = verify_release(
        &entries(&files),
        &sign(authorization(&files)),
        Some(&registry()),
        Some(&selected()),
        TrustedTime::KnownUtc(NOW),
    )
    .unwrap();
    assert_eq!(format!("{proof:?}"), "VerifiedRelease { _private: () }");
    assert_eq!(
        format!("{proof:#?}"),
        "VerifiedRelease {\n    _private: (),\n}"
    );
    assert_eq!(proof.recheck_at(TrustedTime::KnownUtc(NOW)), Ok(()));
}

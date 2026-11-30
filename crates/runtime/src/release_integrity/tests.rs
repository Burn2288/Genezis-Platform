use super::*;
use serde_json::{Value, json};

type Payload = (String, Vec<u8>, Option<bool>);
fn fixture() -> Vec<Payload> {
    [
        ("bin/genezis-core", "synthetic executable", None),
        ("web/index.html", "synthetic html", None),
        ("web/assets/a.js", "asset a", None),
        ("web/assets/z.js", "asset z", None),
        ("web/vendor/telegram-web-app.js", "synthetic vendor", None),
        ("migrations/phase0.sql", "synthetic phase0", None),
        ("migrations/1_first.sql", "synthetic migration", Some(true)),
        ("LICENSES/synthetic.txt", "synthetic license", None),
        ("sbom.json", "{}", None),
        ("vendor-lock.json", "synthetic lock", None),
    ]
    .into_iter()
    .map(|(p, b, t)| (p.to_owned(), b.as_bytes().to_vec(), t))
    .collect()
}
fn manifest(payload: &[Payload], target: u64) -> Value {
    let rows: Vec<_> = payload
        .iter()
        .filter(|(p, _, _)| p != "vendor-lock.json")
        .map(|(p, b, _)| json!({"path":p,"sha256":digest(b),"bytes":b.len()}))
        .collect();
    let bytes = |path: &str| payload.iter().find(|x| x.0 == path).unwrap().1.as_slice();
    // Explicit two-asset control, independent of snapshot enumeration order.
    let assets = format!(
        "assets/a.js\0{}\nassets/z.js\0{}\n",
        digest(bytes("web/assets/a.js")),
        digest(bytes("web/assets/z.js"))
    );
    json!({"release_id":"synthetic-release","source_commit":"a".repeat(40),"source_tree":"b".repeat(40),"backend_lock_sha256":"c".repeat(64),"frontend_lock_sha256":"d".repeat(64),"assets_sha256":digest(assets.as_bytes()),"schema_min":1,"schema_max":10,"migration_target":target,"target":"x86_64-unknown-linux-gnu","toolchain_revision":"BUILD-STACK-1","built_at":"2026-11-30T00:00:00Z","files":rows,"vendor_lock_sha256":digest(bytes("vendor-lock.json")),"phase0_checksum":digest(bytes("migrations/phase0.sql")),"op_auth_schema_version":1,"recovery_schema_version":1})
}
fn snapshot<'a>(p: &'a [Payload], manifest: &'a [u8]) -> Vec<SnapshotEntry<'a>> {
    let mut out: Vec<_> = p
        .iter()
        .map(|(path, bytes, t)| SnapshotEntry {
            path,
            bytes,
            kind: EntryKind::File,
            migration_transactional: *t,
        })
        .collect();
    out.push(SnapshotEntry {
        path: "release.json",
        bytes: manifest,
        kind: EntryKind::File,
        migration_transactional: None,
    });
    out
}
fn bytes(v: &Value) -> Vec<u8> {
    serde_json::to_vec(v).unwrap()
}
fn reject(entries: &[SnapshotEntry<'_>], from: u64, expected: IntegrityError) {
    assert_eq!(verify_integrity(entries, from).err(), Some(expected));
}

#[test]
fn valid_snapshot_plan_and_canonical_manifest_bind_actual_bytes() {
    let p = fixture();
    let m = manifest(&p, 1);
    let raw = bytes(&m);
    let mut entries = snapshot(&p, &raw);
    entries.reverse();
    let result = verify_integrity(&entries, 0).unwrap();
    assert_eq!(result.release_id(), "synthetic-release");
    assert_eq!(result.source_commit(), "a".repeat(40));
    assert_eq!(result.source_tree(), "b".repeat(40));
    assert_eq!(result.migration_target(), 1);
    assert_eq!(
        result.release_manifest_sha256(),
        digest(ReleaseManifest::parse(&raw).unwrap().canonical_bytes())
    );
    assert_eq!(result.phase0_checksum(), digest(b"synthetic phase0"));
    let plan = MigrationPlan {
        version: 1,
        from_schema: 0,
        migration_target: 1,
        migrations: vec![MigrationStep {
            sequence: 1,
            path: "migrations/1_first.sql".into(),
            sha256: digest(b"synthetic migration"),
            transactional: true,
        }],
    };
    assert_eq!(
        result.migration_plan_sha256(),
        digest(&canonical_plan(&plan).unwrap())
    );
    let pretty = serde_json::to_vec_pretty(&m).unwrap();
    assert_eq!(
        verify_integrity(&snapshot(&p, &pretty), 0)
            .unwrap()
            .release_manifest_sha256(),
        result.release_manifest_sha256()
    );
}
#[test]
fn normalized_paths_duplicates_prefixes_and_entry_kinds_are_closed() {
    let p = fixture();
    let raw = bytes(&manifest(&p, 1));
    for bad in [
        "",
        "/absolute",
        "./dot",
        "a/../b",
        "a//b",
        "a/",
        "a\\b",
        "a\nb",
        "a\0b",
        "a\u{85}b",
    ] {
        let mut e = snapshot(&p, &raw);
        e.push(SnapshotEntry {
            path: bad,
            bytes: b"x",
            kind: EntryKind::File,
            migration_transactional: None,
        });
        reject(&e, 0, IntegrityError::InvalidPath);
    }
    let mut e = snapshot(&p, &raw);
    e.push(e[0]);
    reject(&e, 0, IntegrityError::DuplicatePath);
    let mut e = snapshot(&p, &raw);
    e.push(SnapshotEntry {
        path: "web",
        bytes: b"x",
        kind: EntryKind::File,
        migration_transactional: None,
    });
    reject(&e, 0, IntegrityError::PrefixCollision);
    for kind in [EntryKind::Symlink, EntryKind::Special] {
        let mut e = snapshot(&p, &raw);
        e[0].kind = kind;
        reject(&e, 0, IntegrityError::UnsupportedEntry);
    }
}
#[test]
fn manifest_coverage_layout_and_payload_are_exact() {
    let p = fixture();
    let m = manifest(&p, 1);
    let raw = bytes(&m);
    let mut e = snapshot(&p, &raw);
    e.retain(|x| x.path != "release.json");
    reject(&e, 0, IntegrityError::MissingManifest);
    let mut e = snapshot(&p, &raw);
    e[0].bytes = b"tamper";
    reject(&e, 0, IntegrityError::SizeMismatch);
    let mut e = snapshot(&p, &raw);
    e[0].bytes = b"synthetic executablX";
    reject(&e, 0, IntegrityError::DigestMismatch);
    let mut e = snapshot(&p, &raw);
    e.retain(|x| x.path != "bin/genezis-core");
    reject(&e, 0, IntegrityError::MissingPayload);
    let mut e = snapshot(&p, &raw);
    e.push(SnapshotEntry {
        path: "unlisted",
        bytes: b"x",
        kind: EntryKind::File,
        migration_transactional: None,
    });
    reject(&e, 0, IntegrityError::UnexpectedPayload);
    for required in [
        "bin/genezis-core",
        "web/index.html",
        "web/vendor/telegram-web-app.js",
        "migrations/phase0.sql",
        "sbom.json",
        "LICENSES/synthetic.txt",
    ] {
        let mut m = m.clone();
        m["files"]
            .as_array_mut()
            .unwrap()
            .retain(|r| r["path"] != required);
        let raw = bytes(&m);
        reject(&snapshot(&p, &raw), 0, IntegrityError::MissingLayout);
    }
    let mut m = m.clone();
    let first = m["files"][0].clone();
    m["files"].as_array_mut().unwrap().push(first);
    let raw = bytes(&m);
    assert!(verify_integrity(&snapshot(&p, &raw), 0).is_err());
}
#[test]
fn independently_bound_vendor_phase0_and_assets_fail_when_rehashed_payloads_pass() {
    let p = fixture();
    let m = manifest(&p, 1);
    for (field, error) in [
        ("vendor_lock_sha256", IntegrityError::VendorLockMismatch),
        ("phase0_checksum", IntegrityError::Phase0Mismatch),
        ("assets_sha256", IntegrityError::AssetsMismatch),
    ] {
        let mut m = m.clone();
        m[field] = json!("0".repeat(64));
        let raw = bytes(&m);
        reject(&snapshot(&p, &raw), 0, error);
    }
    let raw = bytes(&m);
    let mut e = snapshot(&p, &raw);
    e.retain(|x| x.path != "vendor-lock.json");
    reject(&e, 0, IntegrityError::MissingLayout);
}
#[test]
fn migration_contiguity_numeric_order_history_and_empty_plan() {
    let mut p = fixture();
    p.push((
        "migrations/2_second.sql".into(),
        b"second".to_vec(),
        Some(true),
    ));
    let raw = bytes(&manifest(&p, 2));
    assert!(verify_integrity(&snapshot(&p, &raw), 0).is_ok());
    assert!(verify_integrity(&snapshot(&p, &raw), 1).is_ok());
    let r = verify_integrity(&snapshot(&p, &raw), 2).unwrap();
    let empty = MigrationPlan {
        version: 1,
        from_schema: 2,
        migration_target: 2,
        migrations: vec![],
    };
    assert_eq!(
        r.migration_plan_sha256(),
        digest(&canonical_plan(&empty).unwrap())
    );
    reject(&snapshot(&p, &raw), 3, IntegrityError::InvalidSchemaRange);
    let mut g = p.clone();
    g.retain(|r| r.0 != "migrations/1_first.sql");
    let raw = bytes(&manifest(&g, 2));
    reject(&snapshot(&g, &raw), 0, IntegrityError::MigrationGap);
    let raw = bytes(&manifest(&p, 1));
    reject(&snapshot(&p, &raw), 0, IntegrityError::InvalidMigration);
}
#[test]
fn migration_sequence_aliases_invalid_names_and_transaction_flag_are_rejected() {
    let p = fixture();
    for name in [
        "migrations/0_zero.sql",
        "migrations/2_over.sql",
        "migrations/1_.sql",
        "migrations/x_name.sql",
        "migrations/1_nested/name.sql",
        "migrations/18446744073709551616_huge.sql",
    ] {
        let mut p = p.clone();
        p.push((name.into(), b"x".to_vec(), Some(true)));
        let raw = bytes(&manifest(&p, 1));
        reject(&snapshot(&p, &raw), 0, IntegrityError::InvalidMigration);
    }
    let mut p = p.clone();
    p.push(("migrations/01_alias.sql".into(), b"x".to_vec(), Some(true)));
    let raw = bytes(&manifest(&p, 1));
    reject(&snapshot(&p, &raw), 1, IntegrityError::DuplicateMigration);
    for flag in [None, Some(false)] {
        let mut p = fixture();
        p.iter_mut()
            .find(|r| r.0 == "migrations/1_first.sql")
            .unwrap()
            .2 = flag;
        let raw = bytes(&manifest(&p, 1));
        reject(
            &snapshot(&p, &raw),
            1,
            IntegrityError::NonTransactionalMigration,
        );
    }
}
#[test]
fn missing_large_untrusted_range_does_not_expand_work() {
    let p = fixture();
    let mut m = manifest(&p, 1);
    m["schema_max"] = json!(MAX_SIGNED_INTEGER);
    m["migration_target"] = json!(MAX_SIGNED_INTEGER);
    let raw = bytes(&m);
    reject(&snapshot(&p, &raw), 0, IntegrityError::MigrationGap);
    m["schema_max"] = json!(MAX_SIGNED_INTEGER + 1);
    m["migration_target"] = json!(MAX_SIGNED_INTEGER + 1);
    let raw = bytes(&m);
    assert!(verify_integrity(&snapshot(&p, &raw), 0).is_err());
}

#[test]
fn numeric_sequence_ten_sorts_after_two_and_retained_history_may_be_absent() {
    let mut p = fixture();
    for i in 2..=10 {
        p.push((
            format!("migrations/{i}_step.sql"),
            vec![i as u8],
            Some(true),
        ));
    }
    p.reverse();
    let raw = bytes(&manifest(&p, 10));
    let verified = verify_integrity(&snapshot(&p, &raw), 0).unwrap();
    let steps = (1..=10)
        .map(|i| {
            let file = p
                .iter()
                .find(|r| r.0.starts_with(&format!("migrations/{i}_")))
                .unwrap();
            MigrationStep {
                sequence: i,
                path: file.0.clone(),
                sha256: digest(&file.1),
                transactional: true,
            }
        })
        .collect();
    let plan = MigrationPlan {
        version: 1,
        from_schema: 0,
        migration_target: 10,
        migrations: steps,
    };
    assert_eq!(
        verified.migration_plan_sha256(),
        digest(&canonical_plan(&plan).unwrap())
    );
    p.retain(|r| !r.0.starts_with("migrations/") || r.0 == "migrations/phase0.sql");
    let raw = bytes(&manifest(&p, 10));
    assert!(verify_integrity(&snapshot(&p, &raw), 10).is_ok());
}

#[test]
fn asset_encoding_uses_utf8_not_jcs_utf16_order_and_terminal_newlines() {
    let mut p = fixture();
    p.push(("web/assets/\u{e000}.js".into(), b"bmp".to_vec(), None));
    p.push(("web/assets/\u{10000}.js".into(), b"astral".to_vec(), None));
    let mut m = manifest(&p, 1);
    let first = format!(
        "assets/a.js\0{}\nassets/z.js\0{}\n",
        digest(b"asset a"),
        digest(b"asset z")
    );
    let bmp = format!("assets/\u{e000}.js\0{}\n", digest(b"bmp"));
    let astral = format!("assets/\u{10000}.js\0{}\n", digest(b"astral"));
    let correct = format!("{first}{bmp}{astral}");
    m["assets_sha256"] = json!(digest(correct.as_bytes()));
    let raw = bytes(&m);
    assert!(verify_integrity(&snapshot(&p, &raw), 0).is_ok());
    m["assets_sha256"] = json!(digest(format!("{first}{astral}{bmp}").as_bytes()));
    let raw = bytes(&m);
    reject(&snapshot(&p, &raw), 0, IntegrityError::AssetsMismatch);
    m["assets_sha256"] = json!(digest(correct.trim_end_matches('\n').as_bytes()));
    let raw = bytes(&m);
    reject(&snapshot(&p, &raw), 0, IntegrityError::AssetsMismatch);
}

#[test]
fn r1_exact_auditor_payload_paths_are_excluded_before_digest_or_authority() {
    use crate::release_authorization::TrustedTime;
    use crate::release_verification::{VerificationError, verify_release};
    for (path, body) in [
        ("web/.env", b"SYNTHETIC_ONLY=1\n".as_slice()),
        (
            "web/node_modules/example.js",
            b"// SYNTHETIC ONLY\n".as_slice(),
        ),
    ] {
        let mut p = fixture();
        p.push((path.to_owned(), body.to_vec(), None));
        let raw = bytes(&manifest(&p, 1));
        let entries = snapshot(&p, &raw);
        reject(&entries, 0, IntegrityError::ExcludedPath);
        // A selected context is needed for the wrapper's earlier selection guard.
        let expected = crate::release_verification::ExpectedSnapshot {
            deployment_id: "synthetic",
            channel: "synthetic",
            release_id: "synthetic-release",
            source_commit: &"a".repeat(40),
            source_tree: &"b".repeat(40),
            from_schema: 0,
        };
        let result = verify_release(
            &entries,
            b"not reached",
            None,
            Some(&expected),
            TrustedTime::Uncertain,
        );
        assert_eq!(result.err(), Some(VerificationError::InvalidIntegrity));
    }
}

#[test]
fn r1_reserved_components_apply_to_snapshot_and_manifest_at_every_depth() {
    for literal in [".env", "node_modules", "fixtures", "credentials"] {
        let p = fixture();
        let raw = bytes(&manifest(&p, 1));
        for path in [
            literal.to_owned(),
            format!("web/{literal}"),
            format!("web/deep/{literal}/file.txt"),
        ] {
            let mut e = snapshot(&p, &raw);
            e.push(SnapshotEntry {
                path: &path,
                bytes: b"synthetic",
                kind: EntryKind::File,
                migration_transactional: None,
            });
            reject(&e, 0, IntegrityError::ExcludedPath);
        }
        // Schema-valid manifest-only rows must deny before MissingPayload.
        for path in [
            format!("web/{literal}"),
            format!("web/deep/{literal}/file.txt"),
        ] {
            let mut m = manifest(&p, 1);
            m["files"]
                .as_array_mut()
                .unwrap()
                .push(json!({"path":path,"sha256":digest(b"synthetic"),"bytes":9}));
            let raw = bytes(&m);
            reject(&snapshot(&p, &raw), 0, IntegrityError::ExcludedPath);
        }
    }
}

#[test]
fn r1_similar_names_case_and_unclassified_extensions_remain_legal() {
    for name in [
        ".env.example",
        "node_modules-guide.js",
        "fixtures-guide.txt",
        "credentials-policy.md",
        ".ENV",
        "Node_modules",
        "Fixtures",
        "Credentials",
        "credentiаls",
        "nоde_modules",
        "data.dump",
        "data.sql",
        "data.json",
    ] {
        let mut p = fixture();
        p.push((format!("web/deep/{name}"), b"synthetic only".to_vec(), None));
        let raw = bytes(&manifest(&p, 1));
        assert!(verify_integrity(&snapshot(&p, &raw), 0).is_ok(), "{name}");
    }
}

#[test]
fn r1_structural_diagnostics_still_precede_semantic_exclusions() {
    assert_eq!(
        check_paths(["web/.env/../file"]),
        Err(IntegrityError::InvalidPath)
    );
    assert_eq!(
        check_paths(["web/fixtures", "web/fixtures"]),
        Err(IntegrityError::DuplicatePath)
    );
    assert_eq!(
        check_paths(["web/credentials", "web/credentials/file"]),
        Err(IntegrityError::PrefixCollision)
    );
}

//! Real Linux trees containing synthetic, independently signed DEV03 material.
#![cfg(target_os = "linux")]
use genezis_runtime::release_authorization::{TrustedIssuerRegistry, TrustedTime};
use genezis_runtime::release_filesystem::{MigrationDeclaration, read_snapshot};
use genezis_runtime::release_filesystem_verification::verify_filesystem_release;
use genezis_runtime::release_verification::ExpectedSnapshot;
use serde_json::Value;
use std::{
    fs::{self, File},
    os::{
        fd::AsFd,
        unix::{ffi::OsStringExt, fs::symlink, net::UnixListener},
    },
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
#[path = "../../../docs/development/DEV-03/fixtures/payloads.rs"]
mod payloads;
static SERIAL: AtomicU64 = AtomicU64::new(0);
struct Tree(PathBuf);
impl Tree {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "genezis-dev04-{}-{}",
            std::process::id(),
            SERIAL.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
    fn put(&self, p: &str, b: &[u8]) {
        let p = self.0.join(p);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, b).unwrap();
    }
    fn root(&self) -> File {
        File::open(&self.0).unwrap()
    }
}
impl Drop for Tree {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
fn cases() -> Value {
    serde_json::from_str(include_str!(
        "../../../docs/development/DEV-03/fixtures/cases.json"
    ))
    .unwrap()
}
fn initial() -> Value {
    cases()[0]["variants"][0].clone()
}
fn material(v: &Value) -> Tree {
    let t = Tree::new();
    for e in v["entries"].as_array().unwrap() {
        assert_eq!(e["kind"], "File");
        let p = e["path"].as_str().unwrap();
        assert!(
            Path::new(p)
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)))
        );
        t.put(p, payloads::get(e["blob"].as_str().unwrap()));
    }
    t
}
fn declarations(v: &Value) -> Vec<MigrationDeclaration<'_>> {
    v["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| {
            e["migration_transactional"]
                .as_bool()
                .map(|transactional| MigrationDeclaration {
                    path: e["path"].as_str().unwrap(),
                    transactional,
                })
        })
        .collect()
}
fn expected(v: &Value) -> ExpectedSnapshot<'_> {
    let e = &v["expected"];
    ExpectedSnapshot {
        deployment_id: e["deployment_id"].as_str().unwrap(),
        channel: e["channel"].as_str().unwrap(),
        release_id: e["release_id"].as_str().unwrap(),
        source_commit: e["source_commit"].as_str().unwrap(),
        source_tree: e["source_tree"].as_str().unwrap(),
        from_schema: e["from_schema"].as_u64().unwrap(),
    }
}
fn accepts(t: &Tree, v: &Value) -> bool {
    let root = t.root();
    let d = declarations(v);
    let registry = TrustedIssuerRegistry::from_trusted_json(include_bytes!(
        "../../../docs/development/DEV-03/fixtures/registry.json"
    ))
    .unwrap();
    verify_filesystem_release(
        root.as_fd(),
        &d,
        payloads::get(v["authorization_blob"].as_str().unwrap()),
        Some(&registry),
        Some(&expected(v)),
        TrustedTime::KnownUtc(include_str!(
            "../../../docs/development/DEV-03/fixtures/time.txt"
        )),
    )
    .is_ok()
}
#[test]
fn dev04_material_signed_positive_and_negative_variants() {
    // Structural in-memory-only counterexamples have separate real-tree tests below.
    let excluded = [
        "N18_unsafe_paths",
        "N19_duplicate_snapshot_path",
        "N20_prefix_collision",
        "N21_symlink",
        "N22_special",
    ];
    let mut count = 0;
    for c in cases().as_array().unwrap() {
        if excluded.contains(&c["id"].as_str().unwrap()) {
            continue;
        }
        for v in c["variants"].as_array().unwrap() {
            let t = material(v);
            assert_eq!(
                accepts(&t, v),
                v["release_accept"].as_bool().unwrap(),
                "{}",
                c["id"]
            );
            count += 1;
        }
    }
    assert_eq!(count, 53);
}
#[test]
fn dev04_owned_snapshot_bytes_survive_disk_change_and_unlink() {
    let v = initial();
    let t = material(&v);
    let root = t.root();
    let d = declarations(&v);
    let snapshot = read_snapshot(root.as_fd(), &d).unwrap();
    t.put("web/index.html", b"changed after return");
    fs::remove_file(t.0.join("release.json")).unwrap();
    let entries = snapshot.entries();
    for e in v["entries"].as_array().unwrap() {
        let actual = entries
            .iter()
            .find(|r| r.path == e["path"].as_str().unwrap())
            .unwrap();
        assert_eq!(actual.bytes, payloads::get(e["blob"].as_str().unwrap()));
    }
    assert!(!accepts(&t, &v));
}
#[test]
fn dev04_rejects_file_and_directory_symlinks_and_escape() {
    for (path, target) in [
        ("web/index.html", "assets/main.js"),
        ("web", "outside"),
        ("web/index.html", "/etc/passwd"),
        ("web/index.html", "../../outside"),
    ] {
        let v = initial();
        let t = material(&v);
        let p = t.0.join(path);
        if p.is_dir() {
            fs::remove_dir_all(&p).unwrap()
        } else {
            fs::remove_file(&p).unwrap()
        };
        symlink(target, &p).unwrap();
        assert!(!accepts(&t, &v), "{path} -> {target}");
    }
}
#[test]
fn dev04_rejects_fifo_without_opening_for_data() {
    let v = initial();
    let t = material(&v);
    let p = t.0.join("web/index.html");
    fs::remove_file(&p).unwrap();
    assert!(
        std::process::Command::new("mkfifo")
            .arg(&p)
            .status()
            .unwrap()
            .success()
    );
    assert!(!accepts(&t, &v));
}
#[test]
fn dev04_rejects_unix_socket_and_invalid_utf8() {
    let v = initial();
    let t = material(&v);
    let _socket = UnixListener::bind(t.0.join("socket")).unwrap();
    assert!(!accepts(&t, &v));
    let t = material(&v);
    fs::write(
        t.0.join(std::ffi::OsString::from_vec(vec![0xff])),
        b"invalid filename",
    )
    .unwrap();
    assert!(!accepts(&t, &v));
}
#[test]
fn dev04_rejects_regular_file_as_root_and_directory_as_payload() {
    let v = initial();
    let t = material(&v);
    let f = File::open(t.0.join("release.json")).unwrap();
    assert!(read_snapshot(f.as_fd(), &declarations(&v)).is_err());
    let p = t.0.join("web/index.html");
    fs::remove_file(&p).unwrap();
    fs::create_dir(&p).unwrap();
    assert!(!accepts(&t, &v));
}
#[test]
fn dev04_migration_declarations_cannot_replace_bytes_or_authority() {
    let v = initial();
    let t = material(&v);
    let root = t.root();
    let registry = TrustedIssuerRegistry::from_trusted_json(include_bytes!(
        "../../../docs/development/DEV-03/fixtures/registry.json"
    ))
    .unwrap();
    for d in [
        vec![],
        vec![MigrationDeclaration {
            path: "../escape.sql",
            transactional: true,
        }],
        vec![MigrationDeclaration {
            path: "/absolute.sql",
            transactional: true,
        }],
        vec![MigrationDeclaration {
            path: "migrations/1_synthetic.sql",
            transactional: false,
        }],
        vec![
            MigrationDeclaration {
                path: "migrations/1_synthetic.sql",
                transactional: true,
            },
            MigrationDeclaration {
                path: "migrations/1_synthetic.sql",
                transactional: true,
            },
        ],
    ] {
        assert!(
            verify_filesystem_release(
                root.as_fd(),
                &d,
                payloads::get(v["authorization_blob"].as_str().unwrap()),
                Some(&registry),
                Some(&expected(&v)),
                TrustedTime::KnownUtc(include_str!(
                    "../../../docs/development/DEV-03/fixtures/time.txt"
                ))
            )
            .is_err()
        );
    }
    let d = declarations(&v);
    let auth = payloads::get(v["authorization_blob"].as_str().unwrap());
    let ctx = expected(&v);
    let time = include_str!("../../../docs/development/DEV-03/fixtures/time.txt");
    assert!(
        verify_filesystem_release(
            root.as_fd(),
            &d,
            auth,
            None,
            Some(&ctx),
            TrustedTime::KnownUtc(time)
        )
        .is_err()
    );
    assert!(
        verify_filesystem_release(
            root.as_fd(),
            &d,
            auth,
            Some(&registry),
            None,
            TrustedTime::KnownUtc(time)
        )
        .is_err()
    );
    assert!(
        verify_filesystem_release(
            root.as_fd(),
            &d,
            b"{}",
            Some(&registry),
            Some(&ctx),
            TrustedTime::KnownUtc(time)
        )
        .is_err()
    );
}
#[test]
fn dev04_actual_large_bytes_are_not_replaced_with_manifest_claims() {
    let v = initial();
    let t = material(&v);
    let body = vec![0x5a; 17 * 1024 * 1024];
    t.put("web/assets/large.js", &body);
    let root = t.root();
    let snapshot = read_snapshot(root.as_fd(), &declarations(&v)).unwrap();
    assert_eq!(
        snapshot
            .entries()
            .iter()
            .find(|e| e.path == "web/assets/large.js")
            .unwrap()
            .bytes,
        body
    );
    assert!(!accepts(&t, &v));
}
#[test]
fn dev04_all_35_signed_reserved_and_near_name_controls_on_disk() {
    let raw = concat!(
        include_str!("../../../docs/development/DEV-03/CORRECTION-R1/fixtures/audit_cases.jsonl"),
        "\n",
        include_str!(
            "../../../docs/development/DEV-03/CORRECTION-R1/fixtures/controls/cases.jsonl"
        )
    );
    let mut count = 0;
    for line in raw.lines().filter(|s| !s.is_empty()) {
        let c: Value = serde_json::from_str(line).unwrap();
        let t = Tree::new();
        for e in c["entries"].as_array().unwrap() {
            let hex = e["bytes_hex"].as_str().unwrap();
            let bytes: Vec<u8> = (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                .collect();
            t.put(e["path"].as_str().unwrap(), &bytes);
        }
        let d = declarations(&c);
        let root = t.root();
        let registry =
            TrustedIssuerRegistry::from_trusted_json(c["registry"].as_str().unwrap().as_bytes())
                .unwrap();
        let result = verify_filesystem_release(
            root.as_fd(),
            &d,
            c["authorization"].as_str().unwrap().as_bytes(),
            Some(&registry),
            Some(&expected(&c)),
            TrustedTime::KnownUtc(c["now"].as_str().unwrap()),
        );
        assert_eq!(
            result.is_ok(),
            c["expected_combined"].as_bool().unwrap(),
            "{}",
            c["id"]
        );
        count += 1;
    }
    assert_eq!(count, 35);
}

#[test]
fn dev04_denies_unreadable_file_and_unsearchable_directory() {
    use std::os::unix::fs::PermissionsExt;
    assert_ne!(
        std::process::Command::new("id")
            .arg("-u")
            .output()
            .unwrap()
            .stdout,
        b"0\n",
        "permission probes require nonroot execution"
    );
    for p in ["web/index.html", "web/assets"] {
        let v = initial();
        let t = material(&v);
        let path = t.0.join(p);
        let old = fs::metadata(&path).unwrap().permissions();
        fs::set_permissions(&path, fs::Permissions::from_mode(0)).unwrap();
        let accepted = accepts(&t, &v);
        fs::set_permissions(&path, old).unwrap();
        assert!(!accepted, "{p}");
    }
}

#[test]
fn dev04_root_descriptor_remains_anchor_after_root_rename() {
    let v = initial();
    let mut t = material(&v);
    let root = t.root();
    let renamed = t.0.with_extension("renamed");
    fs::rename(&t.0, &renamed).unwrap();
    t.0 = renamed;
    let snapshot = read_snapshot(root.as_fd(), &declarations(&v)).unwrap();
    assert_eq!(
        snapshot.entries().len(),
        v["entries"].as_array().unwrap().len()
    );
}

use super::*;
use serde_json::Value;
use std::{
    fs,
    os::{fd::AsFd, unix::fs::symlink},
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
#[path = "../../../../docs/development/DEV-03/fixtures/payloads.rs"]
mod payloads;
const CASES: &str = include_str!("../../../../docs/development/DEV-03/fixtures/cases.json");
const REGISTRY: &[u8] =
    include_bytes!("../../../../docs/development/DEV-03/fixtures/registry.json");
const TIME: &str = include_str!("../../../../docs/development/DEV-03/fixtures/time.txt");
static NEXT: AtomicU64 = AtomicU64::new(0);
struct Fixture {
    path: PathBuf,
    variant: Value,
}
impl Fixture {
    fn new() -> Self {
        let cases: Value = serde_json::from_str(CASES).unwrap();
        let case = cases
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["id"] == "P01_initial")
            .unwrap();
        let variant = case["variants"][0].clone();
        let path = std::env::temp_dir().join(format!(
            "genezis-s4-dev04-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        for entry in variant["entries"].as_array().unwrap() {
            assert_eq!(entry["kind"], "File");
            let file = path.join(entry["path"].as_str().unwrap());
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, payloads::get(entry["blob"].as_str().unwrap())).unwrap();
        }
        Self { path, variant }
    }
    fn expected(&self) -> ExpectedSnapshot<'_> {
        let v = &self.variant["expected"];
        ExpectedSnapshot {
            deployment_id: v["deployment_id"].as_str().unwrap(),
            channel: v["channel"].as_str().unwrap(),
            release_id: v["release_id"].as_str().unwrap(),
            source_commit: v["source_commit"].as_str().unwrap(),
            source_tree: v["source_tree"].as_str().unwrap(),
            from_schema: v["from_schema"].as_u64().unwrap(),
        }
    }
    fn declarations(&self) -> Vec<MigrationDeclaration<'_>> {
        self.variant["entries"]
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
    fn authorization(&self) -> &'static [u8] {
        payloads::get(self.variant["authorization_blob"].as_str().unwrap())
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.path).unwrap();
    }
}
#[test]
fn actual_filesystem_snapshot_preserves_selected_authority_checks() {
    let f = Fixture::new();
    let root = fs::File::open(&f.path).unwrap();
    let registry = TrustedIssuerRegistry::from_trusted_json(REGISTRY).unwrap();
    let expected = f.expected();
    let declarations = f.declarations();
    assert!(
        verify_filesystem_release(
            root.as_fd(),
            &declarations,
            f.authorization(),
            Some(&registry),
            Some(&expected),
            TrustedTime::KnownUtc(TIME.trim())
        )
        .is_ok()
    );
    assert_eq!(
        verify_filesystem_release(
            root.as_fd(),
            &declarations,
            f.authorization(),
            None,
            Some(&expected),
            TrustedTime::KnownUtc(TIME.trim())
        )
        .unwrap_err(),
        FilesystemVerificationError::Verification(
            release_verification::VerificationError::Authorization(
                crate::release_authorization::VerificationError::MissingRegistry
            )
        )
    );
    assert_eq!(
        verify_filesystem_release(
            root.as_fd(),
            &declarations,
            f.authorization(),
            Some(&registry),
            None,
            TrustedTime::KnownUtc(TIME.trim())
        )
        .unwrap_err(),
        FilesystemVerificationError::Verification(
            release_verification::VerificationError::MissingExpected
        )
    );
    assert_eq!(
        verify_filesystem_release(
            root.as_fd(),
            &declarations,
            f.authorization(),
            Some(&registry),
            Some(&expected),
            TrustedTime::Uncertain
        )
        .unwrap_err(),
        FilesystemVerificationError::Verification(
            release_verification::VerificationError::Authorization(
                crate::release_authorization::VerificationError::UncertainTime
            )
        )
    );
}
#[test]
fn filesystem_symlink_error_is_fixed_and_not_echoed() {
    let f = Fixture::new();
    let root = fs::File::open(&f.path).unwrap();
    fs::remove_file(f.path.join("bin/genezis-core")).unwrap();
    symlink("../web/index.html", f.path.join("bin/genezis-core")).unwrap();
    let error = verify_filesystem_release(
        root.as_fd(),
        &f.declarations(),
        b"untrusted authorization",
        None,
        Some(&f.expected()),
        TrustedTime::Uncertain,
    )
    .unwrap_err();
    assert_eq!(error, FilesystemVerificationError::InvalidFilesystem);
    assert_eq!(error.to_string(), "RELEASE_INVALID:InvalidFilesystem");
}
#[test]
fn changed_regular_file_reaches_accepted_integrity_gate() {
    let f = Fixture::new();
    let root = fs::File::open(&f.path).unwrap();
    fs::write(f.path.join("bin/genezis-core"), b"synthetic changed bytes").unwrap();
    assert_eq!(
        verify_filesystem_release(
            root.as_fd(),
            &f.declarations(),
            f.authorization(),
            None,
            Some(&f.expected()),
            TrustedTime::Uncertain
        )
        .unwrap_err(),
        FilesystemVerificationError::Verification(
            release_verification::VerificationError::InvalidIntegrity
        )
    );
}

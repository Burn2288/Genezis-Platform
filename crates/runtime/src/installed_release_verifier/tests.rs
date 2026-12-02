use super::*;
use std::str::FromStr;
use std::{
    fs as host,
    os::unix::{ffi::OsStringExt, fs::symlink},
    sync::atomic::{AtomicU64, Ordering},
};
static SERIAL: AtomicU64 = AtomicU64::new(0);
struct Temp(std::path::PathBuf);
impl Temp {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "genezis-dev05-s3-{}-{}",
            std::process::id(),
            SERIAL.fetch_add(1, Ordering::Relaxed)
        ));
        host::create_dir(&p).unwrap();
        Self(p)
    }
    fn root(&self) -> OwnedFd {
        fs::open(
            self.0.to_str().unwrap(),
            OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .unwrap()
    }
    fn put(&self, p: &str, b: &[u8]) {
        let path = self.0.join(p);
        host::create_dir_all(path.parent().unwrap()).unwrap();
        host::write(path, b).unwrap();
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = host::remove_dir_all(&self.0);
    }
}
fn pin(root: BorrowedFd<'_>, p: &str) -> Pin {
    let fd = select(root, p, RESOLVE).unwrap();
    let before = stat(fd.as_fd()).unwrap();
    Pin {
        path: p.into(),
        fd,
        before,
    }
}
#[test]
fn exact_custody_metadata_policy_is_root_owned_and_closed() {
    let t = Temp::new();
    t.put("file", b"x");
    let fd = t.root();
    let mut s = stat(fd.as_fd()).unwrap();
    s.st_uid = 0;
    s.st_mode = FileType::Directory.as_raw_mode() | 0o755;
    assert!(directory_trusted(&s));
    for mode in [0o777, 0o775, 0o757] {
        s.st_mode = FileType::Directory.as_raw_mode() | mode;
        assert!(!directory_trusted(&s));
    }
    s.st_mode = FileType::Directory.as_raw_mode() | 0o755;
    s.st_uid = 1000;
    assert!(!directory_trusted(&s));
    let p = pin(fd.as_fd(), "file");
    let mut s = p.before;
    s.st_uid = 0;
    s.st_mode = FileType::RegularFile.as_raw_mode() | 0o600;
    assert!(file_trusted(&s));
    for mode in [0o400, 0o640, 0o644, 0o660, 0o1600, 0o4600] {
        s.st_mode = FileType::RegularFile.as_raw_mode() | mode;
        assert!(!file_trusted(&s));
    }
    s.st_mode = FileType::RegularFile.as_raw_mode() | 0o600;
    s.st_uid = 1000;
    assert!(!file_trusted(&s));
}
#[test]
fn unprivileged_directory_cannot_be_custody_and_errors_never_echo() {
    let t = Temp::new();
    t.put("sensitive-name", b"not a real secret");
    let sys = fs::open("/", OFlags::PATH | OFlags::DIRECTORY, Mode::empty()).unwrap();
    assert_eq!(
        custody(sys.as_fd(), t.0.join("sensitive-name").to_str().unwrap())
            .err()
            .map(|e| e.to_string()),
        Some("Custody".into())
    );
    assert!(!format!("{:?}", InstalledVerifierError::Context).contains("sensitive"));
}
#[test]
fn symlink_final_and_intermediate_are_not_read() {
    let t = Temp::new();
    t.put("dir/file", b"value");
    symlink("dir", t.0.join("alias")).unwrap();
    symlink("dir/file", t.0.join("file-alias")).unwrap();
    let root = t.root();
    assert!(select(root.as_fd(), "alias/file", RESOLVE).is_err());
    let p = pin(root.as_fd(), "file-alias");
    assert!(read_file(proc_fd().unwrap().as_fd(), &p).is_err());
}
#[test]
fn authorization_size_bound_is_explicit_without_echo_or_special_file_data_open() {
    let t = Temp::new();
    let original = include_bytes!(
        "../../../../docs/development/DEV-03/fixtures/blobs/fe6edb26acb1d2614103eff0af61139d3264997ebe52fed9b55db22b4538676b.bytes"
    );
    let root = t.root();
    let proc = proc_fd().unwrap();
    // Historical runner name retained: the bound is actual pinned stat size,
    // never a policy cap. All three formerly audited sizes must be readable.
    for size in [65536, 65537, 131072] {
        let mut bytes = original.to_vec();
        bytes.resize(size, b' ');
        t.put("large", &bytes);
        assert_eq!(
            read_file(proc.as_fd(), &pin(root.as_fd(), "large")).unwrap(),
            bytes
        );
    }
    let p = pin(root.as_fd(), "large");
    t.put("large", b"shortened");
    assert!(read_file(proc.as_fd(), &p).is_err());
    assert!(read_file(proc.as_fd(), &pin(root.as_fd(), ".")).is_err());
    let dev = fs::open("/dev", OFlags::PATH | OFlags::DIRECTORY, Mode::empty()).unwrap();
    assert!(read_file(proc.as_fd(), &pin(dev.as_fd(), "null")).is_err());
    fs::mknodat(
        root.as_fd(),
        "fifo",
        FileType::Fifo,
        Mode::RUSR | Mode::WUSR,
        0,
    )
    .unwrap();
    assert!(read_file(proc.as_fd(), &pin(root.as_fd(), "fifo")).is_err());
}
#[test]
fn regular_file_io_failure_is_closed_without_echo() {
    // Linux exposes mem as regular, but an offset-zero read is EIO. Classification
    // alone must never turn a failed read into an accepted empty object.
    let proc = proc_fd().unwrap();
    let process = fs::open(
        format!("/proc/{}", std::process::id()).as_str(),
        OFlags::PATH | OFlags::DIRECTORY,
        Mode::empty(),
    )
    .unwrap();
    let p = pin(process.as_fd(), "mem");
    assert_eq!(
        FileType::from_raw_mode(p.before.st_mode),
        FileType::RegularFile
    );
    assert_eq!(
        read_file(proc.as_fd(), &p).err(),
        Some(InstalledVerifierError::Custody)
    );
}
#[test]
fn writable_mount_is_not_immutable_registry() {
    let t = Temp::new();
    t.put("registry", b"{} ");
    let root = t.root();
    assert_eq!(
        readonly(pin(root.as_fd(), "registry").fd.as_fd()),
        Err(InstalledVerifierError::Registry)
    );
}
#[test]
fn root_identity_and_registry_hardlink_alias_are_real_inode_checks() {
    let t = Temp::new();
    let outside = Temp::new();
    outside.put("registry", b"synthetic registry");
    let ext = outside.root();
    let registry = pin(ext.as_fd(), "registry");
    let root = t.root();
    // SAFETY: root is held for both synchronous adapter calls.
    let std_root = unsafe { StdBorrowedFd::borrow_raw(root.as_raw_fd()) };
    let forbidden = [object_identity(&registry.before).unwrap()];
    assert!(crate::release_filesystem::read_snapshot_rejecting(std_root, &[], &forbidden).is_ok());
    host::hard_link(outside.0.join("registry"), t.0.join("aliased-registry")).unwrap();
    assert_eq!(
        crate::release_filesystem::read_snapshot_rejecting(std_root, &[], &forbidden).err(),
        Some(crate::release_filesystem::FilesystemError::InvalidPath)
    );
}
#[test]
fn retained_pin_rejects_replacement_and_invalid_names() {
    let t = Temp::new();
    t.put("file", b"original");
    let root = t.root();
    let p = pin(root.as_fd(), "file");
    host::rename(t.0.join("file"), t.0.join("old")).unwrap();
    t.put("file", b"other");
    assert_eq!(
        check_pins(root.as_fd(), &[p], RESOLVE),
        Err(InstalledVerifierError::Changed)
    );
    assert!(!absolute("/a/../b"));
    assert!(!absolute("/a//b"));
    assert!(!absolute("relative"));
    assert!(!normal("a\\b"));
    host::write(t.0.join(std::ffi::OsString::from_vec(vec![0xff])), b"x").unwrap();
    assert_eq!(
        authorization(
            &t.0.join(std::ffi::OsString::from_vec(vec![0xff])),
            proc_fd().unwrap().as_fd()
        )
        .err()
        .map(|e| e.to_string()),
        Some("AuthorizationInput".into())
    );
}
#[test]
fn versions_compare_mathematically_and_pin_exact_revision() {
    let registry = |token: &str| {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../docs/development/DEV-03/fixtures/registry.json"
        ))
        .unwrap();
        let raw = format!(r#"{{"version":{token},"issuers":{}}}"#, fixture["issuers"]);
        TrustedIssuerRegistry::from_trusted_json(raw.as_bytes()).unwrap()
    };
    for (actual, expected) in [
        ("1.0", "10e-1"),
        ("18446744073709551615", "18446744073709551615"),
        ("18446744073709551616", "184467440737095516160e-1"),
        ("1e1000000000000000000000", "10e999999999999999999999"),
    ] {
        assert!(
            version(
                &registry(actual),
                &PositiveInteger::from_str(expected).unwrap()
            )
            .is_ok()
        );
    }
    assert_eq!(
        version(
            &registry("18446744073709551616"),
            &PositiveInteger::from_str("18446744073709551615").unwrap()
        ),
        Err(InstalledVerifierError::Registry)
    );
}
#[test]
fn containment_is_component_based_without_normalization() {
    assert!(within("/root/registry", "/root"));
    assert!(within("/root", "/root"));
    assert!(!within("/root-other/registry", "/root"));
    assert!(!within("/ROOT/registry", "/root"));
}

#[test]
fn final_release_root_path_replacement_cannot_hide_behind_the_held_fd() {
    let t = Temp::new();
    host::create_dir(t.0.join("selected")).unwrap();
    let anchor = t.root();
    let root = select(anchor.as_fd(), "selected", RESOLVE).unwrap();
    let before = stat(root.as_fd()).unwrap();
    assert_eq!(
        root_unchanged(anchor.as_fd(), "selected", root.as_fd(), &before),
        Ok(())
    );
    host::rename(t.0.join("selected"), t.0.join("old")).unwrap();
    host::create_dir(t.0.join("selected")).unwrap();
    assert_eq!(
        root_unchanged(anchor.as_fd(), "selected", root.as_fd(), &before),
        Err(InstalledVerifierError::Changed)
    );
}

#[test]
fn strings_escaped_in_valid_signed_authorization_preserve_final_time_check() {
    use crate::{
        release_integrity::{EntryKind, SnapshotEntry},
        release_verification::verify_release,
    };
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/development/DEV-03/fixtures");
    let cases: serde_json::Value =
        serde_json::from_slice(&host::read(base.join("cases.json")).unwrap()).unwrap();
    let v = &cases[0]["variants"][0];
    let e = &v["expected"];
    let expected = ExpectedSnapshot {
        deployment_id: e["deployment_id"].as_str().unwrap(),
        channel: e["channel"].as_str().unwrap(),
        release_id: e["release_id"].as_str().unwrap(),
        source_commit: e["source_commit"].as_str().unwrap(),
        source_tree: e["source_tree"].as_str().unwrap(),
        from_schema: 0,
    };
    let blob = |name: &str| host::read(base.join("blobs").join(format!("{name}.bytes"))).unwrap();
    let raw = v["entries"].as_array().unwrap();
    let bytes: Vec<_> = raw
        .iter()
        .map(|x| blob(x["blob"].as_str().unwrap()))
        .collect();
    let entries: Vec<_> = raw
        .iter()
        .zip(&bytes)
        .map(|(x, b)| SnapshotEntry {
            path: x["path"].as_str().unwrap(),
            bytes: b,
            kind: EntryKind::File,
            migration_transactional: x["migration_transactional"].as_bool(),
        })
        .collect();
    let registry =
        TrustedIssuerRegistry::from_trusted_json(&host::read(base.join("registry.json")).unwrap())
            .unwrap();
    let original = String::from_utf8(blob(v["authorization_blob"].as_str().unwrap())).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&original).unwrap();
    let mut escaped = original.clone();
    for field in ["issued_at", "expires_at"] {
        let raw = parsed[field].as_str().unwrap();
        escaped = escaped.replace(
            &serde_json::to_string(raw).unwrap(),
            &format!("\"{}\"", raw.replace('T', r"\u0054")),
        );
    }
    let mut expiring: serde_json::Value =
        serde_json::from_slice(&host::read(base.join("registry.json")).unwrap()).unwrap();
    for issuer in expiring["issuers"].as_array_mut().unwrap() {
        issuer["expires_at"] = serde_json::Value::String("2026-11-30T12:00:01.0000000001Z".into());
    }
    let expiring =
        TrustedIssuerRegistry::from_trusted_json(&serde_json::to_vec(&expiring).unwrap()).unwrap();
    let admitted = verify_release(
        &entries,
        original.as_bytes(),
        Some(&expiring),
        Some(&expected),
        TrustedTime::KnownUtc("2026-11-30T12:00:00Z"),
    )
    .unwrap();
    assert!(
        admitted
            .recheck_at(TrustedTime::KnownUtc("2026-11-30T12:00:01Z"))
            .is_ok()
    );
    assert!(
        admitted
            .recheck_at(TrustedTime::KnownUtc("2026-11-30T12:00:01.0000000001Z"))
            .is_err()
    );
    assert!(
        admitted
            .recheck_at(TrustedTime::KnownUtc("2026-11-30T12:00:02Z"))
            .is_err()
    );
    assert!(
        verify_release(
            &entries,
            original.as_bytes(),
            Some(&expiring),
            Some(&expected),
            TrustedTime::KnownUtc("2026-11-30T12:00:02Z")
        )
        .is_err()
    );
    for auth in [original, escaped] {
        let mut padded = auth.into_bytes();
        padded.resize(131072, b' ');
        let verified = verify_release(
            &entries,
            &padded,
            Some(&registry),
            Some(&expected),
            TrustedTime::KnownUtc("2026-11-30T12:00:00Z"),
        )
        .unwrap();
        assert!(
            verified
                .recheck_at(TrustedTime::KnownUtc("2026-11-30T12:00:00Z"))
                .is_ok()
        );
        assert!(
            verified
                .recheck_at(TrustedTime::KnownUtc(
                    parsed["expires_at"].as_str().unwrap()
                ))
                .is_err()
        );
        let mut invalid: serde_json::Value = serde_json::from_slice(&padded).unwrap();
        invalid["signature"] = serde_json::Value::String("A".repeat(86));
        let mut bad = serde_json::to_vec(&invalid).unwrap();
        bad.resize(131072, b' ');
        assert!(
            verify_release(
                &entries,
                &bad,
                Some(&registry),
                Some(&expected),
                TrustedTime::KnownUtc("2026-11-30T12:00:00Z")
            )
            .is_err()
        );
    }
}

#[test]
fn verified_identity_is_exact_internal_and_debug_is_redacted() {
    // Private fixture checks representation only, never grants installed trust.
    let identity = VerifiedInstalledRelease {
        deployment_id: "synthetic-deployment-Ж".to_owned(),
        release: crate::config_snapshot::lifecycle_tests::dev07_verified_fixture("P01_initial"),
        selected_manifest: Path::new("/synthetic-private-release/release.json").to_owned(),
    };
    assert!(identity.deployment_id() == "synthetic-deployment-Ж");
    assert!(format!("{identity:?}") == "VerifiedInstalledRelease([redacted])");
    assert!(format!("{identity:#?}") == "VerifiedInstalledRelease([redacted])");
    let _: fn(&Path, &Path) -> Result<()> = verify_installed_release;
    let _: fn(&Path, &Path) -> Result<VerifiedInstalledRelease> =
        verify_installed_release_identity;
}

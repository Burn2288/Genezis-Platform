use super::*;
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
    assert!(read_file(proc_fd().unwrap().as_fd(), &p, Some(AUTH_MAX)).is_err());
}
#[test]
fn authorization_size_bound_is_explicit_without_echo_or_special_file_data_open() {
    let t = Temp::new();
    t.put("ok", &vec![b'x'; AUTH_MAX]);
    t.put("large", &vec![b'x'; AUTH_MAX + 1]);
    let root = t.root();
    let proc = proc_fd().unwrap();
    assert_eq!(
        read_file(proc.as_fd(), &pin(root.as_fd(), "ok"), Some(AUTH_MAX))
            .unwrap()
            .len(),
        AUTH_MAX
    );
    assert_eq!(
        read_file(proc.as_fd(), &pin(root.as_fd(), "large"), Some(AUTH_MAX)).err(),
        Some(InstalledVerifierError::AuthorizationInput)
    );
    fs::mknodat(
        root.as_fd(),
        "fifo",
        FileType::Fifo,
        Mode::RUSR | Mode::WUSR,
        0,
    )
    .unwrap();
    assert!(read_file(proc.as_fd(), &pin(root.as_fd(), "fifo"), Some(AUTH_MAX)).is_err());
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
        Some(crate::release_filesystem::FilesystemError::ForbiddenIdentity)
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
    for token in ["1", "1.0", "10e-1"] {
        let raw = format!("{{\"version\":{token}}}");
        assert!(version(raw.as_bytes(), 1).is_ok());
    }
    for token in ["2", "1e1000000000000000000000", "0", "1.5", "\"1\""] {
        let raw = format!("{{\"version\":{token}}}");
        assert_eq!(
            version(raw.as_bytes(), 1),
            Err(InstalledVerifierError::Registry)
        );
    }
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

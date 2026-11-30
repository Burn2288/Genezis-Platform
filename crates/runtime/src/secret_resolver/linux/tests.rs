use super::*;
use std::{
    fs as host,
    os::unix::fs::symlink,
    str::FromStr,
    sync::atomic::{AtomicU64, Ordering},
};
static SERIAL: AtomicU64 = AtomicU64::new(0);
struct Temp(std::path::PathBuf);
impl Temp {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "genezis-dev06-s3-{}-{}",
            std::process::id(),
            SERIAL.fetch_add(1, Ordering::Relaxed)
        ));
        host::create_dir(&p).unwrap();
        Self(p)
    }
    fn root(&self) -> OwnedFd {
        fs::open(
            self.0.to_str().unwrap(),
            OFlags::PATH | OFlags::DIRECTORY,
            Mode::empty(),
        )
        .unwrap()
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = host::remove_dir_all(&self.0);
    }
}
fn epoch(n: &str) -> PositiveInteger {
    PositiveInteger::from_str(n).unwrap()
}
#[test]
fn utf8_bytes_limit_and_exactly_one_optional_lf() {
    for (raw, want) in [
        (b"".as_slice(), ""),
        (b"synthetic", "synthetic"),
        (b"synthetic\n", "synthetic"),
        (b"synthetic\n\n", "synthetic\n"),
        (b"synthetic\r\n", "synthetic\r"),
    ] {
        assert_eq!(decode(raw.to_vec()).unwrap().expose(str::to_owned), want);
    }
    assert!(decode(vec![b'x'; 8192]).is_ok());
    assert!(decode(vec![b'\n'; 8193]).is_err());
    assert!(decode(vec![0xff]).is_err());
    assert_eq!(
        decode("synthetic Ж\n".as_bytes().to_vec())
            .unwrap()
            .expose(str::to_owned),
        "synthetic Ж"
    );
}
#[test]
fn actual_opath_selection_rejects_symlink_and_classifies_specials() {
    let t = Temp::new();
    let root = t.root();
    host::create_dir(t.0.join("key")).unwrap();
    host::write(t.0.join("key/1"), b"synthetic").unwrap();
    symlink("key", t.0.join("alias")).unwrap();
    symlink("1", t.0.join("key/alias")).unwrap();
    assert!(select(root.as_fd(), "alias/1").is_err());
    let key = select(root.as_fd(), "key").unwrap();
    let alias = select(key.as_fd(), "alias").unwrap();
    assert!(!regular(&stat(alias.as_fd()).unwrap()));
    fs::mknodat(
        key.as_fd(),
        "fifo",
        FileType::Fifo,
        Mode::RUSR | Mode::WUSR,
        0,
    )
    .unwrap();
    let fifo = select(key.as_fd(), "fifo").unwrap();
    assert!(!regular(&stat(fifo.as_fd()).unwrap()));
    let dev = fs::open("/dev", OFlags::PATH | OFlags::DIRECTORY, Mode::empty()).unwrap();
    let null = fs::openat(
        dev.as_fd(),
        "null",
        OFlags::PATH | OFlags::NOFOLLOW,
        Mode::empty(),
    )
    .unwrap();
    assert!(!regular(&stat(null.as_fd()).unwrap()));
    assert!(select(root.as_fd(), "../escape").is_err());
}
#[test]
fn exact_service_custody_and_metadata_policy() {
    let t = Temp::new();
    use std::os::unix::fs::PermissionsExt;
    host::set_permissions(&t.0, host::Permissions::from_mode(0o700)).unwrap();
    let root = t.root();
    let mut s = stat(root.as_fd()).unwrap();
    // Synthetic Stat fields test policy, not a real UID10001 positive resolve.
    s.st_uid = 10001;
    s.st_mode = FileType::RegularFile.as_raw_mode() | 0o600;
    assert!(regular(&s));
    for mode in [0o400, 0o640, 0o644, 0o660, 0o1600, 0o4600] {
        s.st_mode = FileType::RegularFile.as_raw_mode() | mode;
        assert!(!regular(&s));
    }
    s.st_mode = FileType::RegularFile.as_raw_mode() | 0o600;
    s.st_uid = 0;
    assert!(!regular(&s));
    s.st_uid = 10001;
    s.st_mode = FileType::Directory.as_raw_mode() | 0o700;
    assert!(directory(&s));
    assert!(!regular(&s));
    s.st_mode |= 0o020;
    assert!(!directory(&s));
    let before = stat(root.as_fd()).unwrap();
    assert_eq!(before.st_mode & 0o7777, 0o700);
    assert!(same(&before, &stat(root.as_fd()).unwrap()));
    host::set_permissions(&t.0, host::Permissions::from_mode(0o750)).unwrap();
    let after = stat(root.as_fd()).unwrap();
    assert_eq!(after.st_mode & 0o7777, 0o750);
    assert_ne!(before.st_mode, after.st_mode);
    assert!(!same(&before, &after));
    host::set_permissions(&t.0, host::Permissions::from_mode(0o700)).unwrap();
}
#[test]
fn monotonic_ttl_reference_version_and_explicit_authority_revocation() {
    let t = Temp::new();
    let root = t.root();
    let root_meta = stat(root.as_fd()).unwrap();
    // This cache-only private fixture is deliberately not a UID10001 filesystem
    // success; production new still rejects this unprivileged root.
    let proc = fs::open(
        "/proc/self/fd",
        OFlags::PATH | OFlags::DIRECTORY,
        Mode::empty(),
    )
    .unwrap();
    let mut r = SecretResolver {
        root,
        root_meta,
        proc,
        epoch: epoch("18446744073709551616"),
        retired: Vec::new(),
        cache: Vec::new(),
    };
    let reference = SecretRef::parse("file:///synthetic_secret?version=1").unwrap();
    let now = Instant::now();
    // Private cache fixture: no production alternate root/UID/clock or read success.
    r.cache.push(Cached {
        reference: Reference::Secret(reference.clone()),
        value: SecretValue("synthetic".into()),
        loaded: now,
    });
    assert_eq!(
        r.resolve(&reference, &epoch("18446744073709551616"))
            .unwrap()
            .expose(str::to_owned),
        "synthetic"
    );
    assert!(
        r.resolve(
            &SecretRef::parse("file:///synthetic_secret?version=2").unwrap(),
            &epoch("18446744073709551616")
        )
        .is_err()
    );
    assert!(r.resolve(&reference, &epoch("1")).is_err());
    assert!(r.revoke(&epoch("1"), epoch("2")).is_err());
    r.revoke(
        &epoch("18446744073709551616"),
        epoch("18446744073709551617"),
    )
    .unwrap();
    assert!(r.cache.is_empty());
    assert!(
        r.resolve(&reference, &epoch("18446744073709551616"))
            .is_err()
    );
    assert!(
        r.revoke(
            &epoch("18446744073709551617"),
            epoch("18446744073709551616")
        )
        .is_err()
    );
    assert!(
        r.revoke(
            &epoch("18446744073709551617"),
            epoch("18446744073709551617")
        )
        .is_err()
    );
    assert!(fresh(now, now + Duration::from_secs(59)));
    assert!(!fresh(now, now + Duration::from_secs(60)));
    assert!(!fresh(now + Duration::from_secs(1), now));
}

#[test]
fn actual_reads_are_exact_bounded_and_fail_closed_on_io() {
    let t = Temp::new();
    host::write(t.0.join("bytes"), vec![b'x'; 8192]).unwrap();
    let open = || {
        fs::open(
            t.0.join("bytes").to_str().unwrap(),
            OFlags::RDONLY,
            Mode::empty(),
        )
        .unwrap()
    };
    assert_eq!(read_bytes(open().as_fd(), 8192).unwrap().len(), 8192);
    assert_eq!(read_bytes(open().as_fd(), 8191).unwrap_err(), E::Changed);
    assert_eq!(
        read_bytes(open().as_fd(), 8193).unwrap_err(),
        E::InvalidValue
    );
    host::write(t.0.join("bytes"), b"short").unwrap();
    assert_eq!(read_bytes(open().as_fd(), 6).unwrap_err(), E::Changed);
    let mem = fs::open("/proc/self/mem", OFlags::RDONLY, Mode::empty()).unwrap();
    assert_eq!(read_bytes(mem.as_fd(), 0).unwrap_err(), E::Io);
}
#[test]
fn constructor_refuses_untrusted_root_without_uid_override() {
    use std::os::fd::AsFd;
    let t = Temp::new();
    let root = host::File::open(&t.0).unwrap();
    assert_eq!(
        SecretResolver::new(root.as_fd(), epoch("1")).unwrap_err(),
        E::Custody
    );
    host::write(t.0.join("regular"), b"synthetic").unwrap();
    let file = host::File::open(t.0.join("regular")).unwrap();
    assert!(SecretResolver::new(file.as_fd(), epoch("1")).is_err());
}

#[test]
fn configured_root_path_is_absolute_normal_and_never_url_decoded() {
    use std::path::Path;
    for raw in ["/", "/run/secrets/genezis", "/synthetic-root/Ж"] {
        assert_eq!(root_path(Path::new(raw)).unwrap(), raw);
    }
    for raw in [
        "",
        "relative",
        "//run",
        "/run/",
        "/run//secrets",
        "/run/./secrets",
        "/run/../secrets",
        "/run\\secrets",
        "/run/secret\n",
    ] {
        assert_eq!(root_path(Path::new(raw)).unwrap_err(), E::Custody);
        assert_eq!(
            SecretResolver::open(Path::new(raw), epoch("1")).unwrap_err(),
            E::Custody
        );
    }
}
#[test]
fn recovery_cache_is_typed_versioned_and_revocation_applies_before_cache() {
    let t = Temp::new();
    let root = t.root();
    let root_meta = stat(root.as_fd()).unwrap();
    let proc = fs::open(
        "/proc/self/fd",
        OFlags::PATH | OFlags::DIRECTORY,
        Mode::empty(),
    )
    .unwrap();
    let mut r = SecretResolver {
        root,
        root_meta,
        proc,
        epoch: epoch("1"),
        retired: Vec::new(),
        cache: Vec::new(),
    };
    let reference = RecoveryRef::parse("file:///profiles/main?version=1").unwrap();
    let now = Instant::now();
    r.cache.push(Cached {
        reference: Reference::Recovery(reference.clone()),
        value: SecretValue("synthetic-recovery".into()),
        loaded: now,
    });
    assert_eq!(
        r.resolve_recovery(&reference, &epoch("1"))
            .unwrap()
            .expose(str::to_owned),
        "synthetic-recovery"
    );
    assert!(
        r.resolve_recovery(
            &RecoveryRef::parse("file:///profiles/main?version=2").unwrap(),
            &epoch("1")
        )
        .is_err()
    );
    // Even identical single-level spelling is separated by the dependency type.
    let simple = RecoveryRef::parse("file:///simple?version=1").unwrap();
    r.cache.push(Cached {
        reference: Reference::Recovery(simple),
        value: SecretValue("synthetic".into()),
        loaded: now,
    });
    assert!(
        r.resolve(
            &SecretRef::parse("file:///simple?version=1").unwrap(),
            &epoch("1")
        )
        .is_err()
    );
    r.revoke(&epoch("1"), epoch("2")).unwrap();
    assert!(r.cache.is_empty());
    assert_eq!(
        r.resolve_recovery(&reference, &epoch("1")).unwrap_err(),
        E::Authority
    );
    r.cache.push(Cached {
        reference: Reference::Recovery(reference.clone()),
        value: SecretValue("synthetic-stale".into()),
        loaded: Instant::now() - TTL,
    });
    assert!(r.resolve_recovery(&reference, &epoch("2")).is_err());
    assert!(r.cache.is_empty());
}
#[test]
fn nested_selection_refuses_intermediate_symlink_and_mount_escape() {
    let t = Temp::new();
    host::create_dir_all(t.0.join("profiles/nested")).unwrap();
    host::write(t.0.join("profiles/nested/1"), b"synthetic").unwrap();
    symlink("nested", t.0.join("profiles/alias")).unwrap();
    let root = t.root();
    assert!(select(root.as_fd(), "profiles/nested/1").is_ok());
    assert!(select(root.as_fd(), "profiles/alias/1").is_err());
    let sys = fs::open("/", OFlags::PATH | OFlags::DIRECTORY, Mode::empty()).unwrap();
    assert!(select(sys.as_fd(), "proc/version").is_err());
}

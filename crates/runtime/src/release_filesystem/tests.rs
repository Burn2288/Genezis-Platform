use super::*;
use std::{
    fs as stdfs,
    os::unix::{
        ffi::OsStringExt,
        fs::{PermissionsExt, symlink},
        net::UnixListener,
    },
    sync::{
        Arc,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
};
static COUNTER: AtomicU64 = AtomicU64::new(0);
struct Temp(std::path::PathBuf);
impl Temp {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "genezis-dev04-s3-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        stdfs::create_dir(&p).unwrap();
        stdfs::set_permissions(&p, stdfs::Permissions::from_mode(0o700)).unwrap();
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
        let full = self.0.join(p);
        stdfs::create_dir_all(full.parent().unwrap()).unwrap();
        stdfs::write(full, b).unwrap();
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = stdfs::remove_dir_all(&self.0);
    }
}
fn call(
    root: BorrowedFd<'_>,
    declarations: &[MigrationDeclaration<'_>],
) -> Result<OwnedSnapshot, FilesystemError> {
    // SAFETY: test caller retains the rustix borrowed FD for the synchronous API.
    let root = unsafe { StdBorrowedFd::borrow_raw(root.as_raw_fd()) };
    read_snapshot(root, declarations)
}
fn error(result: Result<OwnedSnapshot, FilesystemError>) -> FilesystemError {
    result.err().expect("must fail closed")
}
#[test]
fn actual_tree_is_materialized_with_immutable_bytes_and_explicit_declarations() {
    let t = Temp::new();
    t.put("release.json", b"synthetic manifest");
    t.put("web/assets/\u{e000}.js", &[0, 255, 1]);
    t.put("migrations/1_one.sql", b"never executed");
    stdfs::create_dir(t.0.join("empty-directory")).unwrap();
    let root = t.root();
    let out = call(
        root.as_fd(),
        &[MigrationDeclaration {
            path: "migrations/1_one.sql",
            transactional: true,
        }],
    )
    .unwrap();
    let entries = out.entries();
    assert_eq!(entries.len(), 3);
    assert!(entries.iter().all(|e| e.kind == EntryKind::File));
    assert_eq!(entries[0].migration_transactional, Some(true));
    assert_eq!(entries[2].bytes, &[0, 255, 1]);
    stdfs::write(t.0.join("release.json"), b"later change").unwrap();
    assert_eq!(out.entries()[1].bytes, b"synthetic manifest");
}
#[test]
fn empty_tree_and_invalid_root() {
    let t = Temp::new();
    assert!(call(t.root().as_fd(), &[]).unwrap().entries().is_empty());
    t.put("file", b"x");
    let fd = fs::open(
        t.0.join("file").to_str().unwrap(),
        OFlags::PATH,
        Mode::empty(),
    )
    .unwrap();
    assert_eq!(error(call(fd.as_fd(), &[])), FilesystemError::InvalidRoot);
}
#[test]
fn final_and_intermediate_symlinks_are_never_followed() {
    for intermediate in [false, true] {
        let t = Temp::new();
        let outside = Temp::new();
        outside.put("secret", b"not selected");
        symlink(
            if intermediate {
                outside.0.clone()
            } else {
                outside.0.join("secret")
            },
            t.0.join("escape"),
        )
        .unwrap();
        assert!(call(t.root().as_fd(), &[]).is_err());
    }
}
#[test]
fn fifo_socket_and_device_are_classified_without_data_open() {
    let t = Temp::new();
    let root = t.root();
    fs::mknodat(
        root.as_fd(),
        "fifo",
        FileType::Fifo,
        Mode::RUSR | Mode::WUSR,
        0,
    )
    .unwrap();
    assert_eq!(
        error(call(root.as_fd(), &[])),
        FilesystemError::UnsupportedEntry
    );
    stdfs::remove_file(t.0.join("fifo")).unwrap();
    let _socket = UnixListener::bind(t.0.join("socket")).unwrap();
    assert_eq!(
        error(call(root.as_fd(), &[])),
        FilesystemError::UnsupportedEntry
    );
    // Metadata-only fixture: /dev/null may itself be a container bind mount,
    // so selecting it from /dev with NO_XDEV can correctly deny first.
    let null = fs::open(
        "/dev/null",
        OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .unwrap();
    let meta = stat(null.as_fd()).unwrap();
    assert_eq!(
        FileType::from_raw_mode(meta.st_mode),
        FileType::CharacterDevice
    );
    assert_eq!(
        reopen(proc_fd().unwrap().as_fd(), null.as_fd(), &meta).err(),
        Some(FilesystemError::UnsupportedEntry)
    );
}
#[test]
fn invalid_utf8_or_non_normalized_names_fail_without_lossy_conversion() {
    for bytes in [vec![0xff], b"a\\b".to_vec(), b"a\nb".to_vec()] {
        let t = Temp::new();
        stdfs::write(t.0.join(std::ffi::OsString::from_vec(bytes)), b"x").unwrap();
        assert_eq!(
            error(call(t.root().as_fd(), &[])),
            FilesystemError::InvalidPath
        );
    }
}
#[test]
fn declarations_are_exact_unique_and_must_name_a_present_numbered_file() {
    let t = Temp::new();
    t.put("migrations/1_one.sql", b"sql");
    let root = t.root();
    for p in [
        "../migrations/1_one.sql",
        "migrations/phase0.sql",
        "web/1_one.sql",
        "migrations/0_zero.sql",
        "migrations/2_missing.sql",
    ] {
        assert_eq!(
            error(call(
                root.as_fd(),
                &[MigrationDeclaration {
                    path: p,
                    transactional: true
                }]
            )),
            FilesystemError::InvalidDeclarations
        );
    }
    let declarations = [MigrationDeclaration {
        path: "migrations/1_one.sql",
        transactional: true,
    }; 2];
    assert_eq!(
        error(call(root.as_fd(), &declarations)),
        FilesystemError::InvalidDeclarations
    );
    assert_eq!(
        call(root.as_fd(), &[]).unwrap().entries()[0].migration_transactional,
        None
    );
    assert_eq!(
        call(
            root.as_fd(),
            &[MigrationDeclaration {
                path: "migrations/1_one.sql",
                transactional: false
            }]
        )
        .unwrap()
        .entries()[0]
            .migration_transactional,
        Some(false)
    );
}
#[test]
fn openat2_is_beneath_and_forbids_submounts_no_fallback() {
    let t = Temp::new();
    let root = t.root();
    assert!(select(root.as_fd(), "../").is_err());
    assert!(select(root.as_fd(), "/etc/passwd").is_err());
    let slash = fs::open("/", OFlags::PATH | OFlags::DIRECTORY, Mode::empty()).unwrap();
    assert!(select(slash.as_fd(), "proc/version").is_err());
}
#[test]
fn deterministic_replacement_by_fifo_after_selection_never_opens_it() {
    let t = Temp::new();
    t.put("file", b"original");
    let root = t.root();
    let dir = t.0.clone();
    let reads = Arc::new(AtomicUsize::new(0));
    let count = reads.clone();
    let mut ctx = ReadContext {
        hook: Some(Box::new(move |stage, path, _fd| {
            if stage == Stage::Selected && path == "file" {
                stdfs::rename(dir.join("file"), dir.join("old")).unwrap();
                let fd = fs::open(
                    dir.to_str().unwrap(),
                    OFlags::PATH | OFlags::DIRECTORY,
                    Mode::empty(),
                )
                .unwrap();
                fs::mknodat(fd, "file", FileType::Fifo, Mode::RUSR | Mode::WUSR, 0).unwrap();
            }
            if stage == Stage::BeforeRead {
                count.fetch_add(1, Ordering::Relaxed);
            }
        })),
        ..Default::default()
    };
    assert_eq!(
        error(read_impl(root.as_fd(), &[], &mut ctx)),
        FilesystemError::Changed
    );
    assert_eq!(reads.load(Ordering::Relaxed), 0);
}
#[test]
fn deterministic_content_size_change_after_data_read_is_rejected() {
    let t = Temp::new();
    t.put("file", b"original");
    let dir = t.0.clone();
    let mut ctx = ReadContext {
        hook: Some(Box::new(move |stage, path, _| {
            if stage == Stage::AfterRead && path == "file" {
                stdfs::write(dir.join("file"), b"different length").unwrap();
            }
        })),
        ..Default::default()
    };
    assert_eq!(
        error(read_impl(t.root().as_fd(), &[], &mut ctx)),
        FilesystemError::Changed
    );
}
#[test]
fn deterministic_parent_replacement_is_rejected() {
    let t = Temp::new();
    t.put("sub/file", b"original");
    let dir = t.0.clone();
    let mut ctx = ReadContext {
        hook: Some(Box::new(move |stage, path, _| {
            if stage == Stage::Selected && path == "sub" {
                stdfs::rename(dir.join("sub"), dir.join("old")).unwrap();
                stdfs::create_dir(dir.join("sub")).unwrap();
            }
        })),
        ..Default::default()
    };
    assert_eq!(
        error(read_impl(t.root().as_fd(), &[], &mut ctx)),
        FilesystemError::Changed
    );
}
#[test]
fn deterministic_final_root_metadata_change_is_rejected() {
    let t = Temp::new();
    let dir = t.0.clone();
    let mut ctx = ReadContext {
        hook: Some(Box::new(move |stage, _, _| {
            if stage == Stage::BeforeFinal {
                stdfs::create_dir(dir.join("late")).unwrap();
                let f = stdfs::File::open(&dir).unwrap();
                f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(123))
                    .unwrap();
            }
        })),
        ..Default::default()
    };
    assert_eq!(
        error(read_impl(t.root().as_fd(), &[], &mut ctx)),
        FilesystemError::Changed
    );
}
#[test]
fn deterministic_read_error_has_no_partial_success() {
    let t = Temp::new();
    t.put("file", b"data");
    let dir = fs::open(
        t.0.to_str().unwrap(),
        OFlags::RDONLY | OFlags::DIRECTORY,
        Mode::empty(),
    )
    .unwrap();
    assert_eq!(rustix::io::read(&dir, &mut [0u8; 1]), Err(Errno::ISDIR));
    let mut ctx = ReadContext {
        read_error_fd: Some(dir),
        ..Default::default()
    };
    assert_eq!(
        error(read_impl(t.root().as_fd(), &[], &mut ctx)),
        FilesystemError::DataRead
    );
}
#[test]
fn fake_proc_directory_is_not_accepted_as_kernel_procfs() {
    let t = Temp::new();
    let fd = t.root();
    assert_eq!(require_proc(fd.as_fd()), Err(FilesystemError::Procfs));
}

#[test]
fn internal_symlinks_loops_and_proc_magiclinks_are_not_data_sources() {
    let t = Temp::new();
    t.put("payload", b"selected bytes");
    symlink("payload", t.0.join("internal-link")).unwrap();
    assert_eq!(
        error(call(t.root().as_fd(), &[])),
        FilesystemError::UnsupportedEntry
    );
    stdfs::remove_file(t.0.join("internal-link")).unwrap();
    symlink("loop", t.0.join("loop")).unwrap();
    assert_eq!(
        error(call(t.root().as_fd(), &[])),
        FilesystemError::UnsupportedEntry
    );
    let proc = proc_fd().unwrap();
    assert_eq!(require_proc(proc.as_fd()), Ok(()));
    let name = proc.as_raw_fd().to_string();
    let pin = select(proc.as_fd(), &name).unwrap();
    let meta = stat(pin.as_fd()).unwrap();
    assert_eq!(FileType::from_raw_mode(meta.st_mode), FileType::Symlink);
    assert_eq!(
        reopen(proc.as_fd(), pin.as_fd(), &meta).err(),
        Some(FilesystemError::UnsupportedEntry)
    );
}

#[test]
fn regular_payload_over_64k_is_read_to_eof_without_an_artificial_limit() {
    let t = Temp::new();
    let bytes: Vec<u8> = (0..(2 * 65536 + 17)).map(|i| (i % 251) as u8).collect();
    t.put("large.bin", &bytes);
    let snapshot = call(t.root().as_fd(), &[]).unwrap();
    assert_eq!(snapshot.entries().len(), 1);
    assert_eq!(snapshot.entries()[0].bytes, bytes);
}

#[test]
fn r1_literal_exclusions_apply_to_discovered_files_and_empty_directories() {
    for literal in [".env", "node_modules", "fixtures", "credentials"] {
        for prefix in ["", "web/", "web/deep/"] {
            let path = format!("{prefix}{literal}");
            for directory in [false, true] {
                let t = Temp::new();
                if directory {
                    stdfs::create_dir_all(t.0.join(&path)).unwrap();
                } else {
                    t.put(&path, b"synthetic only");
                }
                assert_eq!(
                    error(call(t.root().as_fd(), &[])),
                    FilesystemError::InvalidPath
                );
            }
            let t = Temp::new();
            stdfs::create_dir_all(t.0.join(format!("{path}/empty/deeper"))).unwrap();
            assert_eq!(
                error(call(t.root().as_fd(), &[])),
                FilesystemError::InvalidPath
            );
        }
    }
}

#[test]
fn r1_empty_legal_and_similar_directories_remain_flattened_and_owned() {
    for name in [
        "ordinary",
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
    ] {
        let t = Temp::new();
        t.put("web/payload", b"owned original");
        stdfs::create_dir_all(t.0.join(format!("web/deep/{name}/empty/deeper"))).unwrap();
        let owned = call(t.root().as_fd(), &[]).unwrap();
        assert_eq!(owned.entries().len(), 1, "{name}");
        assert_eq!(owned.entries()[0].path, "web/payload");
        stdfs::write(t.0.join("web/payload"), b"later source").unwrap();
        assert_eq!(owned.entries()[0].bytes, b"owned original");
    }
}

#[test]
fn r1_literal_policy_is_equivalent_to_accepted_integrity_policy() {
    use crate::release_integrity::{IntegrityError, verify_integrity};
    for name in [
        ".env",
        "node_modules",
        "fixtures",
        "credentials",
        "ordinary",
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
    ] {
        for path in [
            name.to_owned(),
            format!("web/{name}"),
            format!("web/deep/{name}/leaf"),
        ] {
            let entry = SnapshotEntry {
                path: &path,
                bytes: b"synthetic",
                kind: EntryKind::File,
                migration_transactional: None,
            };
            let integrity = verify_integrity(&[entry], 0).err();
            assert_eq!(
                excluded_path(&path),
                integrity == Some(IntegrityError::ExcludedPath),
                "{path}"
            );
            if !excluded_path(&path) {
                assert_eq!(integrity, Some(IntegrityError::MissingManifest));
            }
        }
    }
}

#[test]
fn crate_private_forbidden_identity_covers_root_directories_and_hardlinks_before_data() {
    let t = Temp::new();
    t.put("sub/file", b"synthetic");
    let root = t.root();
    for path in [".", "sub", "sub/file"] {
        let selected = select(root.as_fd(), path).unwrap();
        let meta = stat(selected.as_fd()).unwrap();
        let forbidden = [ObjectIdentity {
            device: meta.st_dev as u64,
            inode: meta.st_ino as u64,
        }];
        let reads = Arc::new(AtomicUsize::new(0));
        let observed = reads.clone();
        let mut ctx = ReadContext {
            hook: Some(Box::new(move |stage, _, _| {
                if stage == Stage::BeforeRead {
                    observed.fetch_add(1, Ordering::Relaxed);
                }
            })),
            ..Default::default()
        };
        assert_eq!(
            error(read_impl_rejecting(root.as_fd(), &[], &mut ctx, &forbidden)),
            FilesystemError::ForbiddenIdentity
        );
        assert_eq!(reads.load(Ordering::Relaxed), 0);
    }
    let outside = Temp::new();
    outside.put("registry", b"pinned registry");
    let ext = outside.root();
    let selected = select(ext.as_fd(), "registry").unwrap();
    let meta = stat(selected.as_fd()).unwrap();
    let forbidden = [ObjectIdentity {
        device: meta.st_dev as u64,
        inode: meta.st_ino as u64,
    }];
    stdfs::hard_link(outside.0.join("registry"), t.0.join("alias")).unwrap();
    assert_eq!(
        error(read_impl_rejecting(
            root.as_fd(),
            &[],
            &mut ReadContext::default(),
            &forbidden
        )),
        FilesystemError::ForbiddenIdentity
    );
}

#[test]
fn empty_forbidden_list_preserves_public_snapshot_and_combined_refusal_is_fixed() {
    use crate::release_authorization::TrustedTime;
    use crate::release_filesystem_verification::{
        FilesystemVerificationError, verify_filesystem_release_rejecting,
    };
    let t = Temp::new();
    t.put("payload", b"owned bytes");
    let root = t.root();
    // SAFETY: root remains owned/live through the synchronous adapter calls.
    let borrowed = unsafe { StdBorrowedFd::borrow_raw(root.as_raw_fd()) };
    let public = read_snapshot(borrowed, &[]).unwrap();
    let internal = read_snapshot_rejecting(borrowed, &[], &[]).unwrap();
    assert_eq!(public.entries()[0].path, internal.entries()[0].path);
    assert_eq!(public.entries()[0].bytes, internal.entries()[0].bytes);
    let s = stat(root.as_fd()).unwrap();
    let forbidden = [ObjectIdentity {
        device: s.st_dev as u64,
        inode: s.st_ino as u64,
    }];
    let result = verify_filesystem_release_rejecting(
        borrowed,
        &[],
        b"unused",
        None,
        None,
        TrustedTime::Uncertain,
        &forbidden,
    );
    assert_eq!(
        result.err(),
        Some(FilesystemVerificationError::InvalidFilesystem)
    );
}

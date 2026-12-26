//! Deterministic helpers and safe isolated filesystem stores for DEV-22 privacy.
//! Enforces non-symlink paths, traversal rejection, 0700/0600 POSIX modes, and atomic writes.
#![allow(dead_code)]

use super::model::{
    ConsumerMember, ExternalPrivacyControlState, MAX_PRIVACY_ID_LEN, PrivacyError, PrivacyScope,
    PrivacyState,
};
use chrono::{DateTime, SecondsFormat, Utc};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, OpenOptions},
    io::{ErrorKind, Write},
    path::{Component, Path, PathBuf},
};

#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

const MANIFEST_DIGEST_DOMAIN: &[u8] = b"DEV22_PRIVACY_MANIFEST_V1\0";
const CONTROL_SUBDIR: &str = "control";
const CONTROL_FILENAME: &str = "external_control.json";
const EXPORTS_SUBDIR: &str = "exports";
const SNAPSHOTS_SUBDIR: &str = "snapshots";

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.is_empty() || a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub(crate) fn validate_opaque_id(v: &str) -> Result<(), PrivacyError> {
    if v.is_empty()
        || v.len() > MAX_PRIVACY_ID_LEN
        || v == "."
        || v == ".."
        || v.contains("..")
        || !v
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b':'))
    {
        return Err(PrivacyError::InvalidRequest);
    }
    Ok(())
}

pub(crate) fn now_secs(clock_override: Option<i64>, db_now: i64) -> i64 {
    clock_override.unwrap_or(db_now)
}

pub(crate) fn format_rfc3339_utc(ts: i64) -> String {
    DateTime::<Utc>::from_timestamp(ts, 0)
        .unwrap_or(DateTime::<Utc>::UNIX_EPOCH)
        .to_rfc3339_opts(SecondsFormat::Secs, true)
}

pub(crate) fn parse_rfc3339_utc(s: &str) -> Result<i64, PrivacyError> {
    DateTime::parse_from_rfc3339(s)
        .map(|dt| dt.timestamp())
        .map_err(|_| PrivacyError::InvalidRequest)
}

pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    encode_hex(&digest)
}

pub(crate) fn fresh_id(prefix: &str) -> Result<String, PrivacyError> {
    if prefix.is_empty()
        || prefix.len() > 32
        || !prefix
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    {
        return Err(PrivacyError::InvalidRequest);
    }
    let mut bytes = [0u8; 24];
    getrandom::getrandom(&mut bytes).map_err(|_| PrivacyError::StorageUnavailable)?;
    Ok(format!("{prefix}-{}", encode_hex(&bytes)))
}

pub(crate) fn compute_manifest_digest(
    scope: &PrivacyScope,
    target_kind: &str,
    target_id: &str,
    watermark_rev: u64,
    target_rev: u64,
    members: &[ConsumerMember],
) -> Result<String, PrivacyError> {
    if target_kind.is_empty() || target_id.is_empty() {
        return Err(PrivacyError::InvalidRequest);
    }

    #[derive(Serialize)]
    struct ManifestDigestPayload<'a> {
        scope: &'a PrivacyScope,
        target_kind: &'a str,
        target_id: &'a str,
        watermark_rev: u64,
        target_rev: u64,
        members: &'a [ConsumerMember],
    }

    let mut sorted_members = members.to_vec();
    sorted_members.sort();

    let canonical = serde_json_canonicalizer::to_vec(&ManifestDigestPayload {
        scope,
        target_kind,
        target_id,
        watermark_rev,
        target_rev,
        members: &sorted_members,
    })
    .map_err(|_| PrivacyError::InvalidRequest)?;

    let mut hasher = Sha256::new();
    hasher.update(MANIFEST_DIGEST_DOMAIN);
    hasher.update(&canonical);
    Ok(encode_hex(&hasher.finalize()))
}

pub(crate) fn next_seq(state: &mut PrivacyState) -> u64 {
    state.next_seq = state.next_seq.saturating_add(1);
    state.next_seq
}

pub(crate) fn scope_epoch(state: &PrivacyState, scope: &PrivacyScope) -> u64 {
    state
        .privacy_epochs_by_scope
        .get(&scope.scope_key())
        .copied()
        .unwrap_or(1)
}

pub(crate) fn bump_scope_epoch(state: &mut PrivacyState, scope: &PrivacyScope) -> u64 {
    let key = scope.scope_key();
    let next = state
        .privacy_epochs_by_scope
        .get(&key)
        .copied()
        .unwrap_or(1)
        .saturating_add(1);
    state.privacy_epochs_by_scope.insert(key, next);
    next
}

fn idempotency_composite_key(scope_tag: &str, key: &str) -> String {
    format!("{}:{scope_tag}:{}:{key}", scope_tag.len(), key.len())
}

pub(crate) fn check_idempotency(
    state: &PrivacyState,
    scope_tag: &str,
    key: &str,
    digest: &str,
) -> Result<Option<String>, PrivacyError> {
    if scope_tag.is_empty() || key.is_empty() || digest.is_empty() {
        return Err(PrivacyError::InvalidRequest);
    }
    let composite = idempotency_composite_key(scope_tag, key);
    match state.idempotency_cache.get(&composite) {
        None => Ok(None),
        Some((stored_digest, stored_json)) => {
            if stored_digest == digest {
                Ok(Some(stored_json.clone()))
            } else {
                Err(PrivacyError::IdempotencyConflict)
            }
        }
    }
}

pub(crate) fn record_idempotency(
    state: &mut PrivacyState,
    scope_tag: &str,
    key: &str,
    digest: &str,
    json: &str,
) {
    let composite = idempotency_composite_key(scope_tag, key);
    state
        .idempotency_cache
        .insert(composite, (digest.to_owned(), json.to_owned()));
}

pub(crate) fn default_storage_root() -> PathBuf {
    if let Ok(raw) = std::env::var("DEV22_PRIVATE_STORAGE_DIR") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    PathBuf::from(format!("/tmp/dev22-private-{}", std::process::id()))
}

/// FT never initializes or repairs a missing privacy store. Both existing
/// DEV-22 settings must designate the same root when supplied together.
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn pilot_storage_root() -> Result<PathBuf, PrivacyError> {
    let explicit = std::env::var_os("DEV22_PRIVATE_STORAGE_DIR").map(PathBuf::from);
    let harness = std::env::var_os("DEV22_PRIVACY_STORAGE_ROOT").map(PathBuf::from);
    configured_root(explicit, harness)
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn configured_root(
    primary: Option<PathBuf>,
    alternate: Option<PathBuf>,
) -> Result<PathBuf, PrivacyError> {
    let root = match (primary, alternate) {
        (Some(a), Some(b)) if a == b => a,
        (Some(a), None) | (None, Some(a)) => a,
        _ => return Err(PrivacyError::StorageUnavailable),
    };
    if !root.is_absolute() || root.parent().is_none() {
        return Err(PrivacyError::StorageUnavailable);
    }
    Ok(root)
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn check_pilot_storage(root: &Path) -> Result<(u64, u64), PrivacyError> {
    use std::os::unix::fs::MetadataExt;
    let unavailable = PrivacyError::StorageUnavailable;
    reject_parent_components(root)?;
    if !root.is_absolute()
        || root.parent().is_none()
        || root.canonicalize().map_err(|_| unavailable)? != root
    {
        return Err(unavailable);
    }
    let uid = fs::metadata("/proc/self").map_err(|_| unavailable)?.uid();
    let private = |path: &Path, directory: bool| {
        let m = fs::symlink_metadata(path).map_err(|_| unavailable)?;
        let expected = if directory { 0o700 } else { 0o600 };
        if m.uid() != uid
            || m.mode() & 0o7777 != expected
            || (directory && !m.is_dir())
            || (!directory && (!m.is_file() || m.nlink() != 1))
        {
            return Err(unavailable);
        }
        Ok(m)
    };
    let dir = private(root, true)?;
    private(&root.join(CONTROL_SUBDIR), true)?;
    private(&root.join(CONTROL_SUBDIR).join(CONTROL_FILENAME), false)?;
    let exports = root.join(EXPORTS_SUBDIR);
    if verify_existing_dir_no_symlink(&exports)? {
        private(&exports, true)?;
    }
    Ok((dir.dev(), dir.ino()))
}

/// Explicit operator initialization only, after the caller verifies a fresh DB.
/// A failed initialization leaves its directory in place. Never repair or retry in it.
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn create_fresh_pilot_root(root: &Path) -> Result<(), PrivacyError> {
    use rustix::fd::AsRawFd;
    use rustix::fs::{CWD, Mode, OFlags, ResolveFlags, fstat, mkdirat, openat2};
    use std::os::unix::{ffi::OsStrExt, fs::MetadataExt};

    let unavailable = PrivacyError::StorageUnavailable;
    reject_parent_components(root)?;
    let parent = root.parent().ok_or(PrivacyError::InvalidRequest)?;
    let name = root.file_name().ok_or(PrivacyError::InvalidRequest)?;
    if !root.is_absolute()
        || parent.canonicalize().map_err(|_| unavailable)?.join(name).as_os_str() != root.as_os_str()
    {
        return Err(PrivacyError::InvalidRequest);
    }
    let flags = OFlags::DIRECTORY | OFlags::RDONLY | OFlags::CLOEXEC;
    let resolve = ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_MAGICLINKS;
    let dir = openat2(CWD, parent.as_os_str().as_bytes(), flags, Mode::empty(), resolve)
        .map_err(|_| unavailable)?;
    let uid = fs::metadata("/proc/self").map_err(|_| unavailable)?.uid();
    let owner = fstat(&dir).map_err(|_| unavailable)?;
    if owner.st_uid != uid || owner.st_mode & 0o7777 != 0o700 {
        return Err(unavailable);
    }

    // mkdirat is the exclusive claim, including against existing empty roots.
    mkdirat(&dir, name.as_bytes(), Mode::RWXU).map_err(|_| unavailable)?;
    let child = openat2(&dir, name.as_bytes(), flags, Mode::empty(), resolve)
        .map_err(|_| unavailable)?;
    // Anchor path-based journal writes to the open directory even if an
    // ancestor is renamed. The final dot designates the directory itself.
    let pinned = PathBuf::from(format!("/proc/self/fd/{}/.", child.as_raw_fd()));
    let meta = fs::symlink_metadata(&pinned).map_err(|_| unavailable)?;
    if !meta.is_dir() || meta.uid() != uid || meta.mode() & 0o7777 != 0o700
        || fs::read_dir(&pinned).map_err(|_| unavailable)?.next().is_some()
    {
        return Err(unavailable);
    }
    let initial = ExternalControlStore::load_or_init(&pinned, 1)?;
    let expected = ExternalPrivacyControlState {
        control_epoch: 1,
        current_restore_generation: 1,
        ..Default::default()
    };
    if initial != expected || check_pilot_storage(root)? != (meta.dev(), meta.ino())
        || ExternalControlStore::load_strict(root)? != expected
    {
        return Err(PrivacyError::ControlUnavailable);
    }
    Ok(())
}

#[cfg(all(test, feature = "ft-provisioning", target_os = "linux"))]
#[test]
fn fresh_pilot_root_is_create_only() {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, symlink};

    let parent = std::env::temp_dir().canonicalize().unwrap().join(fresh_id("dev22").unwrap());
    fs::DirBuilder::new().mode(0o700).create(&parent).unwrap();
    let root = parent.join("private");
    let alias = parent.join("alias");
    symlink(&parent, &alias).unwrap();
    assert!(create_fresh_pilot_root(&alias.join("private")).is_err());
    assert!(!root.exists());
    create_fresh_pilot_root(&root).unwrap();
    let mut state = ExternalControlStore::load_strict(&root).unwrap();
    assert_eq!((state.control_epoch, state.current_restore_generation), (1, 1));
    state.control_epoch += 1;
    state.revoked_session_ids.insert("fixture".into());
    ExternalControlStore::save(&root, &state).unwrap();
    let journal = root.join(CONTROL_SUBDIR).join(CONTROL_FILENAME);
    let before = fs::read(&journal).unwrap();
    let inode = fs::metadata(&journal).unwrap().ino();
    assert!(create_fresh_pilot_root(&root).is_err());
    assert_eq!(fs::metadata(&journal).unwrap().ino(), inode);
    assert_eq!(fs::read(&journal).unwrap(), before);
    assert_eq!(ExternalControlStore::load_strict(&root).unwrap(), state);
    fs::remove_dir_all(parent).unwrap();
}

fn reject_parent_components(path: &Path) -> Result<(), PrivacyError> {
    if path.as_os_str().is_empty() {
        return Err(PrivacyError::InvalidRequest);
    }
    for component in path.components() {
        if matches!(component, Component::ParentDir) {
            return Err(PrivacyError::InvalidRequest);
        }
    }
    Ok(())
}

fn validate_safe_segment(segment: &str) -> Result<(), PrivacyError> {
    validate_opaque_id(segment)?;
    if segment.contains('/') || segment.contains('\\') || segment.contains('\0') {
        return Err(PrivacyError::InvalidRequest);
    }
    Ok(())
}

#[cfg(unix)]
fn set_dir_mode_0700(path: &Path) -> Result<(), PrivacyError> {
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
        .map_err(|_| PrivacyError::StorageUnavailable)
}

#[cfg(not(unix))]
fn set_dir_mode_0700(_path: &Path) -> Result<(), PrivacyError> {
    Ok(())
}

#[cfg(unix)]
fn set_file_mode_0600(path: &Path) -> Result<(), PrivacyError> {
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .map_err(|_| PrivacyError::StorageUnavailable)
}

#[cfg(not(unix))]
fn set_file_mode_0600(_path: &Path) -> Result<(), PrivacyError> {
    Ok(())
}

fn verify_existing_dir_no_symlink(path: &Path) -> Result<bool, PrivacyError> {
    reject_parent_components(path)?;
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            let ft = meta.file_type();
            if ft.is_symlink() || !ft.is_dir() {
                return Err(PrivacyError::StorageUnavailable);
            }
            Ok(true)
        }
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(false),
        Err(_) => Err(PrivacyError::StorageUnavailable),
    }
}

fn ensure_private_dir(root: &Path, subdir: &str) -> Result<PathBuf, PrivacyError> {
    validate_safe_segment(subdir)?;
    if !verify_existing_dir_no_symlink(root)? {
        fs::create_dir_all(root).map_err(|_| PrivacyError::StorageUnavailable)?;
        if !verify_existing_dir_no_symlink(root)? {
            return Err(PrivacyError::StorageUnavailable);
        }
    }
    set_dir_mode_0700(root)?;

    let child = root.join(subdir);
    if !verify_existing_dir_no_symlink(&child)? {
        fs::create_dir(&child).map_err(|_| PrivacyError::StorageUnavailable)?;
        if !verify_existing_dir_no_symlink(&child)? {
            return Err(PrivacyError::StorageUnavailable);
        }
    }
    set_dir_mode_0700(&child)?;
    Ok(child)
}

fn verify_regular_file_no_symlink(path: &Path) -> Result<bool, PrivacyError> {
    reject_parent_components(path)?;
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            let ft = meta.file_type();
            if ft.is_symlink() || !ft.is_file() {
                return Err(PrivacyError::StorageUnavailable);
            }
            Ok(true)
        }
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(false),
        Err(_) => Err(PrivacyError::StorageUnavailable),
    }
}

fn atomic_write_private(dir: &Path, file_name: &str, bytes: &[u8]) -> Result<(), PrivacyError> {
    validate_safe_segment(file_name)?;
    let target = dir.join(file_name);
    let _ = verify_regular_file_no_symlink(&target)?;

    let mut rand_buf = [0u8; 8];
    getrandom::getrandom(&mut rand_buf).map_err(|_| PrivacyError::StorageUnavailable)?;
    let tmp_name = format!(".tmp-{file_name}-{}", encode_hex(&rand_buf));
    let tmp_path = dir.join(tmp_name);

    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);

    let mut file = options
        .open(&tmp_path)
        .map_err(|_| PrivacyError::StorageUnavailable)?;

    let write_res = (|| -> Result<(), PrivacyError> {
        file.write_all(bytes)
            .map_err(|_| PrivacyError::StorageUnavailable)?;
        file.sync_all()
            .map_err(|_| PrivacyError::StorageUnavailable)?;
        Ok(())
    })();
    drop(file);

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    if let Err(err) = set_file_mode_0600(&tmp_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    if fs::rename(&tmp_path, &target).is_err() {
        let _ = fs::remove_file(&tmp_path);
        return Err(PrivacyError::StorageUnavailable);
    }

    let _ = verify_regular_file_no_symlink(&target)?;
    Ok(())
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn pilot_configured() -> bool {
    std::env::var_os("DEV22_PRIVATE_STORAGE_DIR").is_some()
        || std::env::var_os("DEV22_PRIVACY_STORAGE_ROOT").is_some()
}

// All control mutations take LOCK_EX. Export transactions can nest shared
// locks for immutable artifacts and strict reads, never a control update.
#[cfg(target_os = "linux")]
fn lock_control(root: &Path, exclusive: bool) -> Result<rustix::fd::OwnedFd, PrivacyError> {
    use rustix::fs::FlockOperation::*;
    let mode = if exclusive {
        NonBlockingLockExclusive
    } else {
        NonBlockingLockShared
    };
    let path = root.join(CONTROL_SUBDIR);
    if !verify_existing_dir_no_symlink(root)? || !verify_existing_dir_no_symlink(&path)? {
        return Err(PrivacyError::ControlUnavailable);
    }
    use rustix::fs::{Mode, OFlags};
    let name = std::ffi::CString::new(path.as_os_str().as_encoded_bytes())
        .map_err(|_| PrivacyError::StorageUnavailable)?;
    let dir = rustix::fs::open(
        name.as_c_str(),
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|_| PrivacyError::StorageUnavailable)?;
    rustix::fs::flock(&dir, mode).map_err(|_| PrivacyError::StorageUnavailable)?;

    match fs::symlink_metadata(path.join(".profile-deletion.pending")) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(dir),
        _ => Err(PrivacyError::RestoreLocked),
    }
}

#[cfg(target_os = "linux")]
pub(crate) fn lock_exports(root: &Path) -> Result<rustix::fd::OwnedFd, PrivacyError> {
    lock_control(root, false)
}

// Lock the directory because DEV-22 replaces the JSON inode on each save.
// All external writers must participate in this same advisory lock.
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) struct LockedJournal {
    root: PathBuf,
    identity: (u64, u64),
    dir: rustix::fd::OwnedFd,
    pending: PathBuf,
}
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
impl LockedJournal {
    pub(crate) fn acquire(root: PathBuf) -> Result<Self, PrivacyError> {
        let identity = check_pilot_storage(&root)?;
        let path = root.join("control");
        let dir = lock_control(&root, true)?;
        let this = Self {
            root,
            identity,
            dir,
            pending: path.join(".profile-deletion.pending"),
        };
        this.check()?;
        Ok(this)
    }
    fn check(&self) -> Result<(), PrivacyError> {
        use std::os::unix::fs::MetadataExt;
        let m = rustix::fs::fstat(&self.dir).map_err(|_| PrivacyError::StorageUnavailable)?;
        let n = fs::symlink_metadata(self.root.join("control"))
            .map_err(|_| PrivacyError::StorageUnavailable)?;
        if check_pilot_storage(&self.root)? != self.identity
            || (m.st_dev, m.st_ino) != (n.dev(), n.ino())
        {
            return Err(PrivacyError::StorageUnavailable);
        }
        Ok(())
    }
    pub(crate) fn load(&self) -> Result<ExternalPrivacyControlState, PrivacyError> {
        self.check()?;
        ExternalControlStore::load_locked(&self.root)
    }
    pub(crate) fn publish(
        &self,
        old: &ExternalPrivacyControlState,
        new: &ExternalPrivacyControlState,
    ) -> Result<(), PrivacyError> {
        if old == new || &self.load()? != old {
            return Err(PrivacyError::StorageUnavailable);
        }
        let marker = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&self.pending)
            .map_err(|_| PrivacyError::RestoreLocked)?;
        marker
            .sync_all()
            .and_then(|_| rustix::fs::fsync(&self.dir).map_err(|_| std::io::Error::other("sync")))
            .map_err(|_| PrivacyError::RestoreLocked)?;
        ExternalControlStore::save_locked(&self.root, new)
            .map_err(|_| PrivacyError::RestoreLocked)?;
        rustix::fs::fsync(&self.dir)
            .map_err(|_| std::io::Error::other("sync"))
            .map_err(|_| PrivacyError::RestoreLocked)?;
        if &self.load().map_err(|_| PrivacyError::RestoreLocked)? != new {
            return Err(PrivacyError::RestoreLocked);
        }
        Ok(())
    }
    pub(crate) fn finish(self) -> Result<(), PrivacyError> {
        self.check().map_err(|_| PrivacyError::RestoreLocked)?;
        fs::remove_file(&self.pending)
            .and_then(|_| rustix::fs::fsync(&self.dir).map_err(|_| std::io::Error::other("sync")))
            .map_err(|_| PrivacyError::RestoreLocked)
    }
}

pub(crate) struct ExternalControlStore;

impl ExternalControlStore {
    pub(crate) fn load_or_init(
        root: &Path,
        default_epoch: u64,
    ) -> Result<ExternalPrivacyControlState, PrivacyError> {
        let dir = ensure_private_dir(root, CONTROL_SUBDIR)?;
        #[cfg(target_os = "linux")]
        let _guard = lock_control(root, true)?;
        let path = dir.join(CONTROL_FILENAME);
        if verify_regular_file_no_symlink(&path)? {
            let bytes = fs::read(&path).map_err(|_| PrivacyError::ControlUnavailable)?;
            return serde_json::from_slice(&bytes).map_err(|_| PrivacyError::ControlUnavailable);
        }

        let initial = ExternalPrivacyControlState {
            control_epoch: default_epoch,
            current_restore_generation: 1,
            ..ExternalPrivacyControlState::default()
        };
        Self::save_locked(root, &initial)?;
        Ok(initial)
    }

    pub(crate) fn load_strict(root: &Path) -> Result<ExternalPrivacyControlState, PrivacyError> {
        #[cfg(target_os = "linux")]
        let _guard = lock_control(root, false)?;
        Self::load_locked(root)
    }
    fn load_locked(root: &Path) -> Result<ExternalPrivacyControlState, PrivacyError> {
        if !verify_existing_dir_no_symlink(root)? {
            return Err(PrivacyError::ControlUnavailable);
        }
        let dir = root.join(CONTROL_SUBDIR);
        if !verify_existing_dir_no_symlink(&dir)? {
            return Err(PrivacyError::ControlUnavailable);
        }
        let path = dir.join(CONTROL_FILENAME);
        if !verify_regular_file_no_symlink(&path)? {
            return Err(PrivacyError::ControlUnavailable);
        }
        let bytes = fs::read(&path).map_err(|_| PrivacyError::ControlUnavailable)?;
        serde_json::from_slice(&bytes).map_err(|_| PrivacyError::ControlUnavailable)
    }

    pub(crate) fn save(
        root: &Path,
        state: &ExternalPrivacyControlState,
    ) -> Result<(), PrivacyError> {
        #[cfg(target_os = "linux")]
        let _guard = {
            ensure_private_dir(root, CONTROL_SUBDIR)?;
            let guard = lock_control(root, true)?;
            if verify_regular_file_no_symlink(&root.join(CONTROL_SUBDIR).join(CONTROL_FILENAME))? {
                let current = Self::load_locked(root)?;
                // Reject a stale snapshot captured before a committed deletion.
                if current.control_epoch > state.control_epoch
                    || current.current_restore_generation > state.current_restore_generation
                    || current
                        .tombstones
                        .iter()
                        .any(|t| !state.tombstones.contains(t))
                    || current
                        .watermarks
                        .iter()
                        .any(|w| !state.watermarks.iter().any(|n| n.id == w.id))
                {
                    return Err(PrivacyError::StaleGeneration);
                }
            }
            guard
        };
        Self::save_locked(root, state)
    }
    fn save_locked(root: &Path, state: &ExternalPrivacyControlState) -> Result<(), PrivacyError> {
        let dir = ensure_private_dir(root, CONTROL_SUBDIR)?;
        let bytes = serde_json::to_vec_pretty(state).map_err(|_| PrivacyError::InvalidRequest)?;
        atomic_write_private(&dir, CONTROL_FILENAME, &bytes)
    }

    pub(crate) fn delete_for_negative_test(root: &Path) -> Result<(), PrivacyError> {
        if !verify_existing_dir_no_symlink(root)? {
            return Ok(());
        }
        let dir = root.join(CONTROL_SUBDIR);
        if !verify_existing_dir_no_symlink(&dir)? {
            return Ok(());
        }
        #[cfg(target_os = "linux")]
        let _guard = lock_control(root, true)?;
        let path = dir.join(CONTROL_FILENAME);
        if verify_regular_file_no_symlink(&path)? {
            fs::remove_file(&path).map_err(|_| PrivacyError::StorageUnavailable)?;
        }
        Ok(())
    }
}

pub(crate) struct ExportArtifactStore;

impl ExportArtifactStore {
    pub(crate) fn write_artifact(
        root: &Path,
        export_id: &str,
        bytes: &[u8],
    ) -> Result<(String, String), PrivacyError> {
        validate_safe_segment(export_id)?;
        let file_name = format!("{export_id}.zip");
        validate_safe_segment(&file_name)?;
        #[cfg(target_os = "linux")]
        let _guard = lock_control(root, false)?;
        let dir = ensure_private_dir(root, EXPORTS_SUBDIR)?;
        atomic_write_private(&dir, &file_name, bytes)?;
        let rel_path = format!("{EXPORTS_SUBDIR}/{file_name}");
        let digest = sha256_hex(bytes);
        Ok((rel_path, digest))
    }

    pub(crate) fn read_artifact(
        root: &Path,
        rel_path: &str,
        expected_sha256: &str,
    ) -> Result<Vec<u8>, PrivacyError> {
        let Some(file_name) = rel_path.strip_prefix("exports/") else {
            return Err(PrivacyError::InvalidRequest);
        };
        if !file_name.ends_with(".zip") {
            return Err(PrivacyError::InvalidRequest);
        }
        validate_safe_segment(file_name)?;
        if expected_sha256.len() != 64
            || !expected_sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(PrivacyError::InvalidRequest);
        }

        if !verify_existing_dir_no_symlink(root)? {
            return Err(PrivacyError::NotFound);
        }
        let dir = root.join(EXPORTS_SUBDIR);
        if !verify_existing_dir_no_symlink(&dir)? {
            return Err(PrivacyError::NotFound);
        }
        let path = dir.join(file_name);
        if !verify_regular_file_no_symlink(&path)? {
            return Err(PrivacyError::NotFound);
        }

        let bytes = fs::read(&path).map_err(|_| PrivacyError::StorageUnavailable)?;
        let actual_sha256 = sha256_hex(&bytes);
        if !constant_time_eq(actual_sha256.as_bytes(), expected_sha256.as_bytes()) {
            return Err(PrivacyError::StorageUnavailable);
        }
        Ok(bytes)
    }
}

pub(crate) struct SnapshotStore;

impl SnapshotStore {
    pub(crate) fn write_snapshot(
        root: &Path,
        snapshot_id: &str,
        state_json_bytes: &[u8],
    ) -> Result<(), PrivacyError> {
        validate_safe_segment(snapshot_id)?;
        let file_name = format!("{snapshot_id}.json");
        validate_safe_segment(&file_name)?;
        #[cfg(target_os = "linux")]
        let _guard = lock_control(root, true)?;
        let dir = ensure_private_dir(root, SNAPSHOTS_SUBDIR)?;
        atomic_write_private(&dir, &file_name, state_json_bytes)
    }

    pub(crate) fn read_snapshot(root: &Path, snapshot_id: &str) -> Result<Vec<u8>, PrivacyError> {
        validate_safe_segment(snapshot_id)?;
        let file_name = format!("{snapshot_id}.json");
        validate_safe_segment(&file_name)?;

        if !verify_existing_dir_no_symlink(root)? {
            return Err(PrivacyError::NotFound);
        }
        let dir = root.join(SNAPSHOTS_SUBDIR);
        if !verify_existing_dir_no_symlink(&dir)? {
            return Err(PrivacyError::NotFound);
        }
        let path = dir.join(file_name);
        if !verify_regular_file_no_symlink(&path)? {
            return Err(PrivacyError::NotFound);
        }
        fs::read(&path).map_err(|_| PrivacyError::StorageUnavailable)
    }
}

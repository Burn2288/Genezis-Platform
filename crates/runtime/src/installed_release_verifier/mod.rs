//! Installed, provisioned custody boundary. No production context/clock override.
mod time;
use crate::{
    release_authorization::{TrustedIssuerRegistry, TrustedTime},
    release_filesystem::MigrationDeclaration,
    release_filesystem_verification::verify_filesystem_release,
    release_verification::ExpectedSnapshot,
};
use genezis_contracts::{PositiveInteger, installed_release_context::InstalledReleaseContext};
use rustix::{
    fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd},
    fs::{self, FileType, Mode, OFlags, RawDir, ResolveFlags, Stat, StatVfsMountFlags},
    io::Errno,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    error::Error,
    fmt,
    os::{fd::BorrowedFd as StdBorrowedFd, unix::ffi::OsStrExt},
    path::Path,
    str::FromStr,
    time::{Instant, SystemTime},
};

pub const CONTEXT_PATH: &str = "/etc/genezis/release-verifier/context.json";
const AUTH_MAX: usize = 65536;
const RESOLVE: ResolveFlags = ResolveFlags::BENEATH
    .union(ResolveFlags::NO_SYMLINKS)
    .union(ResolveFlags::NO_MAGICLINKS);
const ROOT_RESOLVE: ResolveFlags = RESOLVE.union(ResolveFlags::NO_XDEV);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstalledVerifierError {
    Context,
    Custody,
    Root,
    Registry,
    TrustPath,
    Separation,
    AuthorizationInput,
    Time,
    Changed,
    Verification,
}
impl fmt::Display for InstalledVerifierError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl Error for InstalledVerifierError {}
type Result<T> = std::result::Result<T, InstalledVerifierError>;
struct Pin {
    path: String,
    fd: OwnedFd,
    before: Stat,
}
struct Custody {
    pins: Vec<Pin>,
}
fn stat(fd: BorrowedFd<'_>) -> Result<Stat> {
    fs::fstat(fd).map_err(|_| InstalledVerifierError::Custody)
}
fn same(a: &Stat, b: &Stat) -> bool {
    a.st_dev == b.st_dev
        && a.st_ino == b.st_ino
        && a.st_mode == b.st_mode
        && a.st_nlink == b.st_nlink
        && a.st_uid == b.st_uid
        && a.st_gid == b.st_gid
        && a.st_rdev == b.st_rdev
        && a.st_size == b.st_size
        && a.st_mtime == b.st_mtime
        && a.st_mtime_nsec == b.st_mtime_nsec
        && a.st_ctime == b.st_ctime
        && a.st_ctime_nsec == b.st_ctime_nsec
}
fn identity(a: &Stat, b: &Stat) -> bool {
    a.st_dev == b.st_dev && a.st_ino == b.st_ino
}
fn absolute(path: &str) -> bool {
    path.starts_with('/') && path.len() > 1 && normal(&path[1..])
}
fn normal(path: &str) -> bool {
    !path.is_empty()
        && !path.contains('\\')
        && !path.chars().any(char::is_control)
        && path
            .split('/')
            .all(|c| !c.is_empty() && c != "." && c != "..")
}
fn directory_trusted(s: &Stat) -> bool {
    FileType::from_raw_mode(s.st_mode) == FileType::Directory
        && s.st_uid == 0
        && (s.st_mode & 0o022) == 0
}
fn file_trusted(s: &Stat) -> bool {
    FileType::from_raw_mode(s.st_mode) == FileType::RegularFile
        && s.st_uid == 0
        && (s.st_mode & 0o7777) == 0o600
}
fn select(root: BorrowedFd<'_>, path: &str, flags: ResolveFlags) -> Result<OwnedFd> {
    fs::openat2(
        root,
        path,
        OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
        flags,
    )
    .map_err(|_| InstalledVerifierError::Custody)
}
fn check_pins(root: BorrowedFd<'_>, pins: &[Pin], flags: ResolveFlags) -> Result<()> {
    for p in pins {
        let current = select(root, &p.path, flags).map_err(|_| InstalledVerifierError::Changed)?;
        if !same(&p.before, &stat(p.fd.as_fd())?) || !same(&p.before, &stat(current.as_fd())?) {
            return Err(InstalledVerifierError::Changed);
        }
    }
    Ok(())
}
fn custody(root: BorrowedFd<'_>, path: &str) -> Result<Custody> {
    if !absolute(path) {
        return Err(InstalledVerifierError::Custody);
    }
    let first = select(root, ".", RESOLVE)?;
    let s = stat(first.as_fd())?;
    if !directory_trusted(&s) {
        return Err(InstalledVerifierError::Custody);
    }
    let mut pins = vec![Pin {
        path: ".".into(),
        fd: first,
        before: s,
    }];
    let mut relative = String::new();
    let parts: Vec<_> = path[1..].split('/').collect();
    for (i, part) in parts.iter().enumerate() {
        if !relative.is_empty() {
            relative.push('/')
        }
        relative.push_str(part);
        let fd = select(root, &relative, RESOLVE)?;
        let before = stat(fd.as_fd())?;
        if if i + 1 == parts.len() {
            !file_trusted(&before)
        } else {
            !directory_trusted(&before)
        } {
            return Err(InstalledVerifierError::Custody);
        }
        pins.push(Pin {
            path: relative.clone(),
            fd,
            before,
        });
    }
    check_pins(root, &pins, RESOLVE)?;
    Ok(Custody { pins })
}
fn proc_fd() -> Result<OwnedFd> {
    let fd = fs::open(
        "/proc/self/fd",
        OFlags::PATH | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|_| InstalledVerifierError::Custody)?;
    if fs::fstatfs(&fd)
        .map_err(|_| InstalledVerifierError::Custody)?
        .f_type
        != fs::PROC_SUPER_MAGIC
    {
        return Err(InstalledVerifierError::Custody);
    }
    Ok(fd)
}
fn reopen(proc: BorrowedFd<'_>, pin: &Pin) -> Result<OwnedFd> {
    let kind = FileType::from_raw_mode(pin.before.st_mode);
    if !matches!(kind, FileType::RegularFile | FileType::Directory) {
        return Err(InstalledVerifierError::Custody);
    }
    let number = pin.fd.as_raw_fd().to_string();
    let flags = OFlags::RDONLY
        | OFlags::CLOEXEC
        | OFlags::NONBLOCK
        | if kind == FileType::Directory {
            OFlags::DIRECTORY
        } else {
            OFlags::empty()
        };
    let fd = fs::openat(proc, number.as_str(), flags, Mode::empty())
        .map_err(|_| InstalledVerifierError::Custody)?;
    if !same(&pin.before, &stat(fd.as_fd())?) {
        return Err(InstalledVerifierError::Changed);
    }
    Ok(fd)
}
fn readonly(fd: BorrowedFd<'_>) -> Result<()> {
    if !fs::fstatvfs(fd)
        .map_err(|_| InstalledVerifierError::Registry)?
        .f_flag
        .contains(StatVfsMountFlags::RDONLY)
    {
        return Err(InstalledVerifierError::Registry);
    }
    Ok(())
}
fn read_file(proc: BorrowedFd<'_>, pin: &Pin, limit: Option<usize>) -> Result<Vec<u8>> {
    if FileType::from_raw_mode(pin.before.st_mode) != FileType::RegularFile {
        return Err(InstalledVerifierError::Custody);
    }
    if limit.is_some_and(|n| {
        pin.before.st_size < 0
            || u64::try_from(pin.before.st_size)
                .ok()
                .is_none_or(|s| s > n as u64)
    }) {
        return Err(InstalledVerifierError::AuthorizationInput);
    }
    let fd = reopen(proc, pin)?;
    let mut bytes = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        let capacity = limit.map_or(buf.len(), |n| {
            buf.len()
                .min(n.saturating_sub(bytes.len()).saturating_add(1))
        });
        let count = match rustix::io::read(&fd, &mut buf[..capacity]) {
            Ok(n) => n,
            Err(Errno::INTR) => continue,
            Err(_) => return Err(InstalledVerifierError::Custody),
        };
        if count == 0 {
            break;
        }
        bytes
            .try_reserve(count)
            .map_err(|_| InstalledVerifierError::Custody)?;
        bytes.extend_from_slice(&buf[..count]);
        if limit.is_some_and(|n| bytes.len() > n) {
            return Err(InstalledVerifierError::AuthorizationInput);
        }
    }
    if !same(&pin.before, &stat(fd.as_fd())?)
        || u64::try_from(pin.before.st_size).ok() != u64::try_from(bytes.len()).ok()
    {
        return Err(InstalledVerifierError::Changed);
    }
    Ok(bytes)
}
fn digest(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn version(bytes: &[u8], expected: u64) -> Result<()> {
    #[derive(Deserialize)]
    struct V<'a> {
        #[serde(borrow)]
        version: &'a serde_json::value::RawValue,
    }
    let v: V<'_> = serde_json::from_slice(bytes).map_err(|_| InstalledVerifierError::Registry)?;
    let actual =
        PositiveInteger::from_str(v.version.get()).map_err(|_| InstalledVerifierError::Registry)?;
    let expected = PositiveInteger::from_str(&expected.to_string())
        .map_err(|_| InstalledVerifierError::Registry)?;
    if actual != expected {
        return Err(InstalledVerifierError::Registry);
    }
    Ok(())
}
fn within(path: &str, root: &str) -> bool {
    path == root
        || path
            .strip_prefix(root)
            .is_some_and(|tail| tail.starts_with('/'))
}
fn names(fd: BorrowedFd<'_>) -> Result<Vec<String>> {
    let mut buffer = Vec::<u8>::new();
    buffer
        .try_reserve_exact(8192)
        .map_err(|_| InstalledVerifierError::Root)?;
    let mut names = Vec::new();
    loop {
        let mut grow = false;
        {
            let mut dir = RawDir::new(fd, buffer.spare_capacity_mut());
            while let Some(e) = dir.next() {
                let e = match e {
                    Ok(e) => e,
                    Err(Errno::INTR) => continue,
                    Err(Errno::INVAL) => {
                        grow = true;
                        break;
                    }
                    Err(_) => return Err(InstalledVerifierError::Root),
                };
                let raw = e.file_name().to_bytes();
                if raw == b"." || raw == b".." {
                    continue;
                }
                let name = std::str::from_utf8(raw).map_err(|_| InstalledVerifierError::Root)?;
                if !normal(name) || name.contains('/') {
                    return Err(InstalledVerifierError::Root);
                }
                names.push(name.to_owned());
            }
        }
        if !grow {
            return Ok(names);
        }
        let capacity = buffer
            .capacity()
            .checked_mul(2)
            .ok_or(InstalledVerifierError::Root)?;
        buffer
            .try_reserve_exact(capacity)
            .map_err(|_| InstalledVerifierError::Root)?;
    }
}
// Metadata-only root scan detects hardlink and bind-alias objects before trust
// data is used. All pins are retained and rechecked after release verification.
fn no_alias(root: BorrowedFd<'_>, proc: BorrowedFd<'_>, forbidden: &[&Stat]) -> Result<Vec<Pin>> {
    let fd = select(root, ".", ROOT_RESOLVE)?;
    let before = stat(fd.as_fd())?;
    let mut pins = vec![Pin {
        path: ".".into(),
        fd,
        before,
    }];
    let mut dirs = vec![0];
    let mut seen = BTreeSet::new();
    while let Some(i) = dirs.pop() {
        let dir = reopen(proc, &pins[i])?;
        for name in names(dir.as_fd())? {
            let path = if pins[i].path == "." {
                name
            } else {
                format!("{}/{name}", pins[i].path)
            };
            if !seen.insert(path.clone()) {
                return Err(InstalledVerifierError::Changed);
            }
            let fd = select(root, &path, ROOT_RESOLVE)?;
            let before = stat(fd.as_fd())?;
            if forbidden.iter().any(|s| identity(s, &before)) {
                return Err(InstalledVerifierError::Separation);
            }
            let kind = FileType::from_raw_mode(before.st_mode);
            if !matches!(kind, FileType::Directory | FileType::RegularFile) {
                return Err(InstalledVerifierError::Root);
            }
            if kind == FileType::Directory {
                dirs.push(pins.len())
            }
            pins.push(Pin { path, fd, before });
        }
        if !same(&pins[i].before, &stat(dir.as_fd())?) {
            return Err(InstalledVerifierError::Changed);
        }
    }
    check_pins(root, &pins, ROOT_RESOLVE)?;
    Ok(pins)
}
fn authorization(path: &Path, proc: BorrowedFd<'_>) -> Result<(OwnedFd, Pin, Vec<u8>)> {
    let raw = path
        .to_str()
        .ok_or(InstalledVerifierError::AuthorizationInput)?;
    let absolute = raw.starts_with('/');
    let relative = if absolute { &raw[1..] } else { raw };
    if !normal(relative) {
        return Err(InstalledVerifierError::AuthorizationInput);
    }
    let base = fs::open(
        if absolute { "/" } else { "." },
        OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|_| InstalledVerifierError::AuthorizationInput)?;
    let fd = select(base.as_fd(), relative, RESOLVE)
        .map_err(|_| InstalledVerifierError::AuthorizationInput)?;
    let before = stat(fd.as_fd())?;
    let pin = Pin {
        path: relative.into(),
        fd,
        before,
    };
    let bytes = read_file(proc, &pin, Some(AUTH_MAX))
        .map_err(|_| InstalledVerifierError::AuthorizationInput)?;
    check_pins(base.as_fd(), std::slice::from_ref(&pin), RESOLVE)?;
    Ok((base, pin, bytes))
}

/// The only production entry point: fixed context, actual OS time, no override.
pub fn verify_installed_release(
    authorization_path: &Path,
    release_trust_path: &Path,
) -> Result<()> {
    let wall_start = SystemTime::now();
    let monotonic = Instant::now();
    let sysroot = fs::open(
        "/",
        OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|_| InstalledVerifierError::Context)?;
    let proc = proc_fd()?;
    let context =
        custody(sysroot.as_fd(), CONTEXT_PATH).map_err(|_| InstalledVerifierError::Context)?;
    let context_pin = context.pins.last().ok_or(InstalledVerifierError::Context)?;
    let context_bytes =
        read_file(proc.as_fd(), context_pin, None).map_err(|_| InstalledVerifierError::Context)?;
    let c: InstalledReleaseContext =
        serde_json::from_slice(&context_bytes).map_err(|_| InstalledVerifierError::Context)?;
    let window = time::Window::parse(&c.authoritative_utc, &c.authoritative_until_utc)?;
    window.check(wall_start)?;
    if release_trust_path.as_os_str().as_bytes() != c.registry_path.as_bytes() {
        return Err(InstalledVerifierError::TrustPath);
    }
    if !absolute(&c.release_root)
        || !absolute(&c.registry_path)
        || within(&c.registry_path, &c.release_root)
        || within(CONTEXT_PATH, &c.release_root)
    {
        return Err(InstalledVerifierError::Separation);
    }
    let root_fd = select(sysroot.as_fd(), &c.release_root[1..], RESOLVE)
        .map_err(|_| InstalledVerifierError::Root)?;
    let root_meta = stat(root_fd.as_fd())?;
    if FileType::from_raw_mode(root_meta.st_mode) != FileType::Directory
        || u64::try_from(root_meta.st_dev).ok() != Some(c.release_root_dev)
        || u64::try_from(root_meta.st_ino).ok() != Some(c.release_root_ino)
    {
        return Err(InstalledVerifierError::Root);
    }
    let registry =
        custody(sysroot.as_fd(), &c.registry_path).map_err(|_| InstalledVerifierError::Registry)?;
    let registry_pin = registry
        .pins
        .last()
        .ok_or(InstalledVerifierError::Registry)?;
    if identity(&registry_pin.before, &context_pin.before)
        || context
            .pins
            .iter()
            .chain(&registry.pins)
            .any(|p| identity(&p.before, &root_meta))
    {
        return Err(InstalledVerifierError::Separation);
    }
    readonly(registry_pin.fd.as_fd())?;
    let root_pins = no_alias(
        root_fd.as_fd(),
        proc.as_fd(),
        &[&context_pin.before, &registry_pin.before],
    )?;
    let registry_bytes = read_file(proc.as_fd(), registry_pin, None)
        .map_err(|_| InstalledVerifierError::Registry)?;
    if digest(&registry_bytes) != c.registry_sha256 {
        return Err(InstalledVerifierError::Registry);
    }
    let trusted = TrustedIssuerRegistry::from_trusted_json(&registry_bytes)
        .map_err(|_| InstalledVerifierError::Registry)?;
    version(&registry_bytes, c.registry_version)?;
    let (auth_base, auth_pin, auth_bytes) = authorization(authorization_path, proc.as_fd())?;
    let now = SystemTime::now();
    let now_string = window.check(now)?;
    let expected = ExpectedSnapshot {
        deployment_id: &c.deployment_id,
        channel: &c.channel,
        release_id: &c.release_id,
        source_commit: &c.source_commit,
        source_tree: &c.source_tree,
        from_schema: c.from_schema,
    };
    let declarations: Vec<_> = c
        .migrations
        .iter()
        .map(|m| MigrationDeclaration {
            path: &m.path,
            transactional: m.transactional,
        })
        .collect();
    // SAFETY: root_fd owns the live descriptor for this entire synchronous call.
    // The borrowed std handle never owns/closes it and cannot escape into success.
    let root = unsafe { StdBorrowedFd::borrow_raw(root_fd.as_raw_fd()) };
    verify_filesystem_release(
        root,
        &declarations,
        &auth_bytes,
        Some(&trusted),
        Some(&expected),
        TrustedTime::KnownUtc(&now_string),
    )
    .map_err(|_| InstalledVerifierError::Verification)?;
    check_pins(sysroot.as_fd(), &context.pins, RESOLVE)?;
    check_pins(sysroot.as_fd(), &registry.pins, RESOLVE)?;
    readonly(registry_pin.fd.as_fd())?;
    check_pins(root_fd.as_fd(), &root_pins, ROOT_RESOLVE)?;
    check_pins(auth_base.as_fd(), std::slice::from_ref(&auth_pin), RESOLVE)?;
    let end = SystemTime::now();
    window.check(end)?;
    time::elapsed(wall_start, end, monotonic.elapsed())?;
    time::authorization_current(&auth_bytes, end)?;
    Ok(())
}
#[cfg(test)]
mod tests;

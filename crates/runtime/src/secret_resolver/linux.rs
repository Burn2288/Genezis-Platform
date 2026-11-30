use super::{PositiveInteger, RecoveryRef, SecretError as E, SecretRef, SecretValue};
use rustix::{
    fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd},
    fs::{self, FileType, Mode, OFlags, ResolveFlags, Stat},
    io::Errno,
};
use std::{
    os::fd::{AsRawFd as _, BorrowedFd as StdFd},
    time::{Duration, Instant},
};
const RESOLVE: ResolveFlags = ResolveFlags::BENEATH
    .union(ResolveFlags::NO_SYMLINKS)
    .union(ResolveFlags::NO_MAGICLINKS)
    .union(ResolveFlags::NO_XDEV);
const TTL: Duration = Duration::from_secs(60);
const MAX: usize = 8192;
type Result<T> = std::result::Result<T, E>;
#[derive(Clone, PartialEq, Eq)]
enum Reference {
    Secret(SecretRef),
    Recovery(RecoveryRef),
}
impl Reference {
    fn parts(&self) -> (&str, &str) {
        match self {
            Self::Secret(r) => (&r.key, &r.version_path),
            Self::Recovery(r) => (&r.key, &r.version_path),
        }
    }
}
fn root_path(raw: &std::path::Path) -> Result<&str> {
    let raw = raw.to_str().ok_or(E::Custody)?;
    if raw == "/" {
        return Ok(raw);
    }
    if !raw.starts_with('/')
        || !raw[1..]
            .split('/')
            .all(|c| !c.is_empty() && c != "." && c != "..")
        || raw.contains('\\')
        || raw.chars().any(char::is_control)
    {
        return Err(E::Custody);
    }
    Ok(raw)
}
struct Cached {
    reference: Reference,
    value: SecretValue,
    loaded: Instant,
}
/// The epoch comes from the caller's trusted authority, never from secret bytes.
/// Revocation advances the whole resolver authority and invalidates every cache.
pub struct SecretResolver {
    root: OwnedFd,
    root_meta: Stat,
    proc: OwnedFd,
    epoch: PositiveInteger,
    retired: Vec<PositiveInteger>,
    cache: Vec<Cached>,
}
impl std::fmt::Debug for SecretResolver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SecretResolver([REDACTED])")
    }
}
fn stat(fd: BorrowedFd<'_>) -> Result<Stat> {
    fs::fstat(fd).map_err(|_| E::Io)
}
fn same(a: &Stat, b: &Stat) -> bool {
    a.st_dev == b.st_dev
        && a.st_ino == b.st_ino
        && a.st_mode == b.st_mode
        && a.st_uid == b.st_uid
        && a.st_gid == b.st_gid
        && a.st_nlink == b.st_nlink
        && a.st_rdev == b.st_rdev
        && a.st_size == b.st_size
        && a.st_mtime == b.st_mtime
        && a.st_mtime_nsec == b.st_mtime_nsec
        && a.st_ctime == b.st_ctime
        && a.st_ctime_nsec == b.st_ctime_nsec
}
fn directory(s: &Stat) -> bool {
    FileType::from_raw_mode(s.st_mode) == FileType::Directory
        && matches!(s.st_uid, 0 | 10001)
        && s.st_mode & 0o022 == 0
}
fn regular(s: &Stat) -> bool {
    FileType::from_raw_mode(s.st_mode) == FileType::RegularFile
        && s.st_uid == 10001
        && s.st_mode & 0o7777 == 0o600
}
fn select(fd: BorrowedFd<'_>, path: &str) -> Result<OwnedFd> {
    fs::openat2(
        fd,
        path,
        OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
        RESOLVE,
    )
    .map_err(|_| E::Custody)
}
fn decode(mut bytes: Vec<u8>) -> Result<SecretValue> {
    if bytes.len() > MAX {
        return Err(E::InvalidValue);
    }
    if bytes.last() == Some(&b'\n') {
        bytes.pop();
    }
    String::from_utf8(bytes)
        .map(SecretValue)
        .map_err(|_| E::InvalidValue)
}
fn fresh(loaded: Instant, now: Instant) -> bool {
    now.checked_duration_since(loaded).is_some_and(|d| d < TTL)
}
fn read_bytes(data: BorrowedFd<'_>, size: usize) -> Result<Vec<u8>> {
    if size > MAX {
        return Err(E::InvalidValue);
    }
    let mut bytes = Vec::new();
    let mut buffer = [0; 1024];
    loop {
        let capacity = buffer.len().min(size.saturating_sub(bytes.len()) + 1);
        let count = match rustix::io::read(data, &mut buffer[..capacity]) {
            Ok(n) => n,
            Err(Errno::INTR) => continue,
            Err(_) => return Err(E::Io),
        };
        if count == 0 {
            break;
        }
        if count > size.saturating_sub(bytes.len()) {
            return Err(E::Changed);
        }
        bytes.try_reserve(count).map_err(|_| E::Io)?;
        bytes.extend_from_slice(&buffer[..count]);
    }
    if bytes.len() != size {
        return Err(E::Changed);
    }
    Ok(bytes)
}

impl SecretResolver {
    /// Open an absolute configured root, without symlink/normalization fallback.
    /// Root ancestry may cross the deliberately mounted secrets filesystem;
    /// once pinned, every reference component remains strictly NO_XDEV.
    pub fn open(path: &std::path::Path, authority_epoch: PositiveInteger) -> Result<Self> {
        let path = root_path(path)?;
        let anchor = fs::open(
            "/",
            OFlags::PATH | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(|_| E::Custody)?;
        let flags = ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_MAGICLINKS;
        let mut pins = Vec::new();
        let mut prefix = String::new();
        pins.push((
            ".".to_owned(),
            fs::openat2(
                anchor.as_fd(),
                ".",
                OFlags::PATH | OFlags::CLOEXEC,
                Mode::empty(),
                flags,
            )
            .map_err(|_| E::Custody)?,
        ));
        if path != "/" {
            for part in path[1..].split('/') {
                if !prefix.is_empty() {
                    prefix.push('/');
                }
                prefix.push_str(part);
                let fd = fs::openat2(
                    anchor.as_fd(),
                    prefix.as_str(),
                    OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                    Mode::empty(),
                    flags,
                )
                .map_err(|_| E::Custody)?;
                pins.try_reserve(1).map_err(|_| E::Io)?;
                pins.push((prefix.clone(), fd));
            }
        }
        let mut metadata = Vec::new();
        for (_, fd) in &pins {
            let s = stat(fd.as_fd())?;
            if !directory(&s) {
                return Err(E::Custody);
            }
            metadata.try_reserve(1).map_err(|_| E::Io)?;
            metadata.push(s);
        }
        let fd = &pins.last().ok_or(E::Custody)?.1;
        // SAFETY: fd is held until new has pinned its own root descriptor.
        let borrowed = unsafe { StdFd::borrow_raw(fd.as_raw_fd()) };
        let resolver = Self::new(borrowed, authority_epoch)?;
        for ((path, fd), before) in pins.iter().zip(&metadata) {
            let selected = fs::openat2(
                anchor.as_fd(),
                path.as_str(),
                OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                Mode::empty(),
                flags,
            )
            .map_err(|_| E::Changed)?;
            if !same(before, &stat(fd.as_fd())?) || !same(before, &stat(selected.as_fd())?) {
                return Err(E::Changed);
            }
        }
        if !same(metadata.last().ok_or(E::Custody)?, &resolver.root_meta) {
            return Err(E::Changed);
        }
        Ok(resolver)
    }
    /// Caller anchors an independently configured absolute secrets_root. The
    /// supplied FD must already identify that directory, never a secret-selected root.
    pub fn new(root: StdFd<'_>, authority_epoch: PositiveInteger) -> Result<Self> {
        // SAFETY: this borrowed bridge lives only within this synchronous call.
        let borrowed = unsafe { BorrowedFd::borrow_raw(root.as_raw_fd()) };
        let root = select(borrowed, ".")?;
        let root_meta = stat(root.as_fd())?;
        if !directory(&root_meta) {
            return Err(E::Custody);
        }
        let proc = fs::open(
            "/proc/self/fd",
            OFlags::PATH | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(|_| E::Custody)?;
        if fs::fstatfs(&proc).map_err(|_| E::Custody)?.f_type != fs::PROC_SUPER_MAGIC {
            return Err(E::Custody);
        }
        Ok(Self {
            root,
            root_meta,
            proc,
            epoch: authority_epoch,
            retired: Vec::new(),
            cache: Vec::new(),
        })
    }
    /// Trusted authority supplies a distinct new epoch; all earlier epochs remain
    /// denied for this resolver's lifetime. No local counter or clock makes epochs.
    pub fn revoke(
        &mut self,
        expected_epoch: &PositiveInteger,
        next_epoch: PositiveInteger,
    ) -> Result<()> {
        if expected_epoch != &self.epoch
            || next_epoch == self.epoch
            || self.retired.contains(&next_epoch)
        {
            return Err(E::Authority);
        }
        self.retired.try_reserve(1).map_err(|_| E::Io)?;
        self.cache.clear();
        self.retired.push(self.epoch.clone());
        self.epoch = next_epoch;
        Ok(())
    }
    pub fn resolve(
        &mut self,
        reference: &SecretRef,
        authority_epoch: &PositiveInteger,
    ) -> Result<SecretValue> {
        self.resolve_reference(Reference::Secret(reference.clone()), authority_epoch)
    }
    pub fn resolve_recovery(
        &mut self,
        reference: &RecoveryRef,
        authority_epoch: &PositiveInteger,
    ) -> Result<SecretValue> {
        self.resolve_reference(Reference::Recovery(reference.clone()), authority_epoch)
    }
    fn resolve_reference(
        &mut self,
        reference: Reference,
        authority_epoch: &PositiveInteger,
    ) -> Result<SecretValue> {
        if authority_epoch != &self.epoch {
            return Err(E::Authority);
        }
        let now = Instant::now();
        self.cache.retain(|c| fresh(c.loaded, now));
        if let Some(c) = self.cache.iter().find(|c| c.reference == reference) {
            return Ok(c.value.clone());
        }
        let (key, version) = reference.parts();
        let value = self.read(key, version)?;
        self.cache.try_reserve(1).map_err(|_| E::Io)?;
        // TTL starts before IO, never extends a slow read by another 60 seconds.
        if now.elapsed() >= TTL {
            return Err(E::Changed);
        }
        self.cache.push(Cached {
            reference: reference.clone(),
            value: value.clone(),
            loaded: now,
        });
        Ok(value)
    }
    fn read(&self, key_path: &str, version_path: &str) -> Result<SecretValue> {
        if !same(&self.root_meta, &stat(self.root.as_fd())?) {
            return Err(E::Changed);
        }
        let mut pins = Vec::new();
        let mut prefix = String::new();
        for component in key_path.split('/') {
            if !prefix.is_empty() {
                prefix.push('/');
            }
            prefix.push_str(component);
            let fd = select(self.root.as_fd(), &prefix)?;
            let before = stat(fd.as_fd())?;
            if !directory(&before) {
                return Err(E::Custody);
            }
            pins.try_reserve(1).map_err(|_| E::Io)?;
            pins.push((prefix.clone(), fd, before));
        }
        let key = &pins.last().ok_or(E::Custody)?.1;
        let file = select(key.as_fd(), version_path)?;
        let before = stat(file.as_fd())?;
        if !regular(&before) {
            return Err(E::Custody);
        }
        let size = usize::try_from(before.st_size).map_err(|_| E::InvalidValue)?;
        if size > MAX {
            return Err(E::InvalidValue);
        }
        // Only a classified regular FD is reopened for data; caller-controlled
        // names never enter procfs. FIFO/device sockets never reach this open.
        let data = fs::openat(
            self.proc.as_fd(),
            file.as_raw_fd().to_string().as_str(),
            OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK,
            Mode::empty(),
        )
        .map_err(|_| E::Io)?;
        if !same(&before, &stat(data.as_fd())?) {
            return Err(E::Changed);
        }
        let bytes = read_bytes(data.as_fd(), size)?;
        for (path, fd, before) in &pins {
            let selected = select(self.root.as_fd(), path)?;
            if !same(before, &stat(fd.as_fd())?) || !same(before, &stat(selected.as_fd())?) {
                return Err(E::Changed);
            }
        }
        let selected_file = select(self.root.as_fd(), &format!("{key_path}/{version_path}"))?;
        if bytes.len() != size
            || !same(&before, &stat(data.as_fd())?)
            || !same(&before, &stat(file.as_fd())?)
            || !same(&before, &stat(selected_file.as_fd())?)
            || !same(&self.root_meta, &stat(self.root.as_fd())?)
        {
            return Err(E::Changed);
        }
        decode(bytes)
    }
}

#[cfg(test)]
mod tests;

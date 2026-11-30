//! Linux FD-anchored materialization, without filesystem-derived authority.
use crate::release_integrity::{EntryKind, SnapshotEntry};
use rustix::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd};
use rustix::{
    fs::{self, FileType, Mode, OFlags, RawDir, ResolveFlags, Stat},
    io::Errno,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
    os::fd::{AsRawFd as StdAsRawFd, BorrowedFd as StdBorrowedFd},
};

#[derive(Clone, Copy)]
pub struct MigrationDeclaration<'a> {
    pub path: &'a str,
    pub transactional: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilesystemError {
    InvalidRoot,
    InvalidPath,
    InvalidDeclarations,
    Open,
    UnsupportedEntry,
    Procfs,
    Enumeration,
    DataRead,
    Changed,
    ForbiddenIdentity,
}
impl fmt::Display for FilesystemError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl Error for FilesystemError {}

/// Independently pinned objects that must never be candidate snapshot inputs.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct ObjectIdentity {
    pub(crate) device: u64,
    pub(crate) inode: u64,
}
fn reject_identity(meta: &Stat, forbidden: &[ObjectIdentity]) -> Result<(), FilesystemError> {
    if forbidden.iter().any(|id| {
        u64::try_from(meta.st_dev).ok() == Some(id.device)
            && u64::try_from(meta.st_ino).ok() == Some(id.inode)
    }) {
        return Err(FilesystemError::ForbiddenIdentity);
    }
    Ok(())
}
struct Entry {
    path: String,
    bytes: Vec<u8>,
    transactional: Option<bool>,
}
/// Immutable owned material bytes, not a signature, authority or atomic snapshot.
pub struct OwnedSnapshot {
    entries: Vec<Entry>,
}
impl OwnedSnapshot {
    pub fn entries(&self) -> Vec<SnapshotEntry<'_>> {
        self.entries
            .iter()
            .map(|e| SnapshotEntry {
                path: &e.path,
                bytes: &e.bytes,
                kind: EntryKind::File,
                migration_transactional: e.transactional,
            })
            .collect()
    }
}
const RESOLVE: ResolveFlags = ResolveFlags::BENEATH
    .union(ResolveFlags::NO_SYMLINKS)
    .union(ResolveFlags::NO_MAGICLINKS)
    .union(ResolveFlags::NO_XDEV);
fn select(root: BorrowedFd<'_>, path: &str) -> Result<OwnedFd, FilesystemError> {
    fs::openat2(
        root,
        path,
        OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
        RESOLVE,
    )
    .map_err(|_| FilesystemError::Open)
}
fn stat(fd: BorrowedFd<'_>) -> Result<Stat, FilesystemError> {
    fs::fstat(fd).map_err(|_| FilesystemError::Open)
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
// Keep the DEV-03/R1 literal Linux-component policy at traversal time too:
// empty directories never enter the flattened integrity snapshot.
fn excluded_path(p: &str) -> bool {
    p.split('/')
        .any(|part| matches!(part, ".env" | "node_modules" | "fixtures" | "credentials"))
}
fn path_valid(p: &str) -> bool {
    !p.is_empty()
        && !p.contains('\\')
        && !p.chars().any(char::is_control)
        && p.split('/').all(|c| !c.is_empty() && c != "." && c != "..")
        && !excluded_path(p)
}
fn numbered(p: &str) -> bool {
    let Some(name) = p.strip_prefix("migrations/") else {
        return false;
    };
    let Some((digits, suffix)) = name.split_once('_') else {
        return false;
    };
    !digits.is_empty()
        && digits.bytes().all(|c| c.is_ascii_digit())
        && digits.bytes().any(|c| c != b'0')
        && !suffix.contains('/')
        && suffix.ends_with(".sql")
        && suffix.len() > 4
}
fn require_proc(fd: BorrowedFd<'_>) -> Result<(), FilesystemError> {
    if fs::fstatfs(fd).map_err(|_| FilesystemError::Procfs)?.f_type != fs::PROC_SUPER_MAGIC {
        return Err(FilesystemError::Procfs);
    }
    Ok(())
}
fn proc_fd() -> Result<OwnedFd, FilesystemError> {
    // This fixed kernel location is never derived from a release path or caller text.
    let fd = fs::open(
        "/proc/self/fd",
        OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC | OFlags::NOFOLLOW,
        Mode::empty(),
    )
    .map_err(|_| FilesystemError::Procfs)?;
    require_proc(fd.as_fd())?;
    Ok(fd)
}

fn reopen(
    proc: BorrowedFd<'_>,
    pin: BorrowedFd<'_>,
    before: &Stat,
) -> Result<OwnedFd, FilesystemError> {
    let kind = FileType::from_raw_mode(before.st_mode);
    if !matches!(kind, FileType::RegularFile | FileType::Directory) {
        return Err(FilesystemError::UnsupportedEntry);
    }
    let flags = OFlags::RDONLY
        | OFlags::CLOEXEC
        | OFlags::NONBLOCK
        | if kind == FileType::Directory {
            OFlags::DIRECTORY
        } else {
            OFlags::empty()
        };
    // Only a numeric FD kept alive by our own OwnedFd is followed through procfs.
    let number = pin.as_raw_fd().to_string();
    let fd = fs::openat(proc, number.as_str(), flags, Mode::empty())
        .map_err(|_| FilesystemError::Procfs)?;
    if !same(before, &stat(fd.as_fd())?) {
        return Err(FilesystemError::Changed);
    }
    Ok(fd)
}
fn directory_names(fd: BorrowedFd<'_>) -> Result<Vec<String>, FilesystemError> {
    // fs-only RawDir: no rustix std/alloc feature and no pathname reopening.
    let mut buffer = Vec::<u8>::new();
    buffer
        .try_reserve_exact(8192)
        .map_err(|_| FilesystemError::Enumeration)?;
    let mut names = Vec::new();
    loop {
        let mut grow = false;
        {
            let mut dir = RawDir::new(fd, buffer.spare_capacity_mut());
            while let Some(result) = dir.next() {
                let item = match result {
                    Ok(item) => item,
                    Err(Errno::INTR) => continue,
                    Err(Errno::INVAL) => {
                        grow = true;
                        break;
                    }
                    Err(_) => return Err(FilesystemError::Enumeration),
                };
                let raw = item.file_name().to_bytes();
                if raw == b"." || raw == b".." {
                    continue;
                }
                let name = std::str::from_utf8(raw).map_err(|_| FilesystemError::InvalidPath)?;
                names.push(name.to_owned());
            }
        }
        if !grow {
            return Ok(names);
        }
        let capacity = buffer
            .capacity()
            .checked_mul(2)
            .ok_or(FilesystemError::Enumeration)?;
        buffer
            .try_reserve_exact(capacity)
            .map_err(|_| FilesystemError::Enumeration)?;
    }
}

struct Pin {
    path: String,
    fd: OwnedFd,
    before: Stat,
}
fn check_pin(root: BorrowedFd<'_>, pin: &Pin) -> Result<(), FilesystemError> {
    if !same(&pin.before, &stat(pin.fd.as_fd())?) {
        return Err(FilesystemError::Changed);
    }
    let selected = select(root, &pin.path).map_err(|_| FilesystemError::Changed)?;
    if !same(&pin.before, &stat(selected.as_fd())?) {
        return Err(FilesystemError::Changed);
    }
    Ok(())
}
#[derive(Default)]
struct ReadContext {
    #[cfg(test)]
    hook: Option<Box<dyn for<'a> FnMut(Stage, &str, BorrowedFd<'a>)>>,
    #[cfg(test)]
    read_error_fd: Option<OwnedFd>,
}
#[cfg(test)]
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Selected,
    BeforeRead,
    AfterRead,
    BeforeFinal,
}
impl ReadContext {
    #[cfg(test)]
    fn stage(&mut self, stage: Stage, path: &str, fd: BorrowedFd<'_>) {
        if let Some(h) = self.hook.as_mut() {
            h(stage, path, fd)
        }
    }
    fn read(&mut self, fd: BorrowedFd<'_>, buf: &mut [u8]) -> rustix::io::Result<usize> {
        #[cfg(test)]
        if let Some(fd) = &self.read_error_fd {
            // Test-only kernel read failure; this branch is absent in production.
            return rustix::io::read(fd, buf);
        }
        rustix::io::read(fd, buf)
    }
}

pub fn read_snapshot(
    root: StdBorrowedFd<'_>,
    declarations: &[MigrationDeclaration<'_>],
) -> Result<OwnedSnapshot, FilesystemError> {
    read_snapshot_rejecting(root, declarations, &[])
}

pub(crate) fn read_snapshot_rejecting(
    root: StdBorrowedFd<'_>,
    declarations: &[MigrationDeclaration<'_>],
    forbidden: &[ObjectIdentity],
) -> Result<OwnedSnapshot, FilesystemError> {
    // SAFETY: caller's standard BorrowedFd guarantees a live descriptor for this
    // synchronous call. The rustix no_std borrowed handle never owns/closes it,
    // never escapes this function and the returned snapshot contains no FDs.
    let root = unsafe { BorrowedFd::borrow_raw(root.as_raw_fd()) };
    read_impl_rejecting(root, declarations, &mut ReadContext::default(), forbidden)
}
#[cfg(test)]
fn read_impl(
    root: BorrowedFd<'_>,
    declarations: &[MigrationDeclaration<'_>],
    ctx: &mut ReadContext,
) -> Result<OwnedSnapshot, FilesystemError> {
    read_impl_rejecting(root, declarations, ctx, &[])
}
fn read_impl_rejecting(
    root: BorrowedFd<'_>,
    declarations: &[MigrationDeclaration<'_>],
    ctx: &mut ReadContext,
    forbidden: &[ObjectIdentity],
) -> Result<OwnedSnapshot, FilesystemError> {
    if FileType::from_raw_mode(stat(root)?.st_mode) != FileType::Directory {
        return Err(FilesystemError::InvalidRoot);
    }
    let mut declared = BTreeMap::new();
    for d in declarations {
        if !path_valid(d.path)
            || !numbered(d.path)
            || declared.insert(d.path, d.transactional).is_some()
        {
            return Err(FilesystemError::InvalidDeclarations);
        }
    }
    let proc = proc_fd()?;
    // Even an empty snapshot must exercise the exact mandatory openat2 policy.
    let fd = select(root, ".")?;
    let before = stat(fd.as_fd())?;
    reject_identity(&before, forbidden)?;
    let mut pins = vec![Pin {
        path: ".".into(),
        fd,
        before,
    }];
    let mut dirs = vec![0usize];
    let mut entries = Vec::new();
    let mut seen = BTreeSet::new();
    while let Some(index) = dirs.pop() {
        check_pin(root, &pins[index])?;
        let readable = reopen(proc.as_fd(), pins[index].fd.as_fd(), &pins[index].before)?;
        for name in directory_names(readable.as_fd())? {
            let path = if pins[index].path == "." {
                name.to_owned()
            } else {
                format!("{}/{name}", pins[index].path)
            };
            if !path_valid(&path) {
                return Err(FilesystemError::InvalidPath);
            }
            if !seen.insert(path.clone()) {
                return Err(FilesystemError::Changed);
            }
            let fd = select(root, &path)?;
            let before = stat(fd.as_fd())?;
            reject_identity(&before, forbidden)?;
            let kind = FileType::from_raw_mode(before.st_mode);
            if !matches!(kind, FileType::RegularFile | FileType::Directory) {
                return Err(FilesystemError::UnsupportedEntry);
            }
            #[cfg(test)]
            ctx.stage(Stage::Selected, &path, fd.as_fd());
            let pin = Pin { path, fd, before };
            check_pin(root, &pin)?;
            if kind == FileType::Directory {
                dirs.push(pins.len());
                pins.push(pin);
                continue;
            }
            let readable = reopen(proc.as_fd(), pin.fd.as_fd(), &pin.before)?;
            #[cfg(test)]
            ctx.stage(Stage::BeforeRead, &pin.path, readable.as_fd());
            if !same(&pin.before, &stat(readable.as_fd())?) {
                return Err(FilesystemError::Changed);
            }
            let mut bytes = Vec::new();
            let mut buf = [0u8; 65536];
            loop {
                match ctx.read(readable.as_fd(), &mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        bytes
                            .try_reserve(n)
                            .map_err(|_| FilesystemError::DataRead)?;
                        bytes.extend_from_slice(&buf[..n]);
                    }
                    Err(Errno::INTR) => continue,
                    Err(_) => return Err(FilesystemError::DataRead),
                }
            }
            #[cfg(test)]
            ctx.stage(Stage::AfterRead, &pin.path, readable.as_fd());
            if u64::try_from(pin.before.st_size).ok() != u64::try_from(bytes.len()).ok()
                || !same(&pin.before, &stat(readable.as_fd())?)
            {
                return Err(FilesystemError::Changed);
            }
            check_pin(root, &pin)?;
            let transactional = declared.remove(pin.path.as_str());
            entries.push(Entry {
                path: pin.path.clone(),
                bytes,
                transactional,
            });
            pins.push(pin);
        }
        if !same(&pins[index].before, &stat(readable.as_fd())?) {
            return Err(FilesystemError::Changed);
        }
        check_pin(root, &pins[index])?;
    }
    if !declared.is_empty() {
        return Err(FilesystemError::InvalidDeclarations);
    }
    #[cfg(test)]
    ctx.stage(Stage::BeforeFinal, ".", root);
    for pin in &pins {
        check_pin(root, pin)?
    }
    entries.sort_by(|a, b| a.path.as_bytes().cmp(b.path.as_bytes()));
    Ok(OwnedSnapshot { entries })
}
#[cfg(test)]
mod tests;

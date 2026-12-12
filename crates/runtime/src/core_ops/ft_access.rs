//! Explicit non-default FUNCTIONAL_TEST admission. Never a role/authority source.
use std::{collections::BTreeSet, io::Read, os::{fd::FromRawFd, unix::{ffi::OsStrExt, fs::MetadataExt}}, path::Path};
use rustix::{fd::{AsFd, IntoRawFd}, fs::{self, Mode, OFlags, ResolveFlags}};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FtAccessError { Profile, Policy, Denied }
impl FtAccessError {
    pub fn code(self) -> &'static str { match self {
        Self::Profile => "FT_PROFILE_INVALID", Self::Policy => "FT_ACCESS_POLICY_UNAVAILABLE",
        Self::Denied => "FT_ACCESS_DENIED",
    } }
}
/// Protected operator input snapshot. IDs do not authorize owner assignment.
pub struct FtAccessPolicy { owner: u64, allowed: BTreeSet<u64> }
impl FtAccessPolicy {
    pub fn owner_id(&self) -> u64 { self.owner }
    pub fn authorize(&self, id: u64) -> Result<(), FtAccessError> {
        if id > 0 && self.allowed.contains(&id) { Ok(()) } else { Err(FtAccessError::Denied) }
    }
}
fn decimal(value: &str) -> Result<u64, FtAccessError> {
    value.parse::<u64>().ok().filter(|id| *id > 0 && id.to_string() == value)
        .ok_or(FtAccessError::Policy)
}
/// Reload on EVERY use. Missing/invalid profile/policy fails closed. No fallback
/// for builds without the feature, other environments, or unrecognized env values.
pub fn load(root: &Path, environment: &str) -> Result<Option<FtAccessPolicy>, FtAccessError> {
    match std::env::var("GENEZIS_FT_PROFILE") {
        Err(std::env::VarError::NotPresent) => return Ok(None),
        Ok(value) if value == "operator-v1" && cfg!(feature = "ft-provisioning") && environment == "pilot" => {},
        _ => return Err(FtAccessError::Profile),
    }
    // Reuse existing strict owner SecretResolver path, NEVER host-UID fallback.
    let owner = super::telegram_auth::read_runtime_secret(root, "owner_telegram_user_id/1", false)
        .map_err(|_| FtAccessError::Policy)?;
    let owner = decimal(&owner)?;
    if !root.is_absolute() { return Err(FtAccessError::Policy); }
    let dir = fs::openat2(fs::CWD, root.as_os_str().as_bytes(), OFlags::PATH|OFlags::DIRECTORY|OFlags::CLOEXEC,
        Mode::empty(), ResolveFlags::NO_SYMLINKS|ResolveFlags::NO_MAGICLINKS)
        .map_err(|_| FtAccessError::Policy)?;
    let dm=fs::fstat(dir.as_fd()).map_err(|_|FtAccessError::Policy)?;
    if dm.st_uid != 10001 || dm.st_mode & 0o7777 != 0o700 { return Err(FtAccessError::Policy); }
    let fd=fs::openat2(dir.as_fd(), "ft_allowlist", OFlags::RDONLY|OFlags::CLOEXEC|OFlags::NONBLOCK,
        Mode::empty(), ResolveFlags::BENEATH|ResolveFlags::NO_SYMLINKS|ResolveFlags::NO_MAGICLINKS)
        .map_err(|_|FtAccessError::Policy)?;
    // Transfer the sole owned descriptor across rustix no_std/std FD types.
    // SAFETY: into_raw_fd relinquishes ownership; File closes this FD exactly once.
    let mut file=unsafe { std::fs::File::from_raw_fd(fd.into_raw_fd()) };
    let before=file.metadata().map_err(|_|FtAccessError::Policy)?;
    if !before.is_file() || before.uid()!=10001 || before.mode()&0o7777!=0o600
        || before.nlink()!=1 || before.len()>65536 { return Err(FtAccessError::Policy); }
    let mut text=String::new();
    file.by_ref().take(65537).read_to_string(&mut text).map_err(|_|FtAccessError::Policy)?;
    let after=file.metadata().map_err(|_|FtAccessError::Policy)?;
    if before.dev()!=after.dev() || before.ino()!=after.ino() || before.len()!=after.len()
        || before.mode()!=after.mode() || before.uid()!=after.uid()
        || before.mtime()!=after.mtime() || before.mtime_nsec()!=after.mtime_nsec()
        || before.ctime()!=after.ctime() || before.ctime_nsec()!=after.ctime_nsec()
        || text.len()>65536 { return Err(FtAccessError::Policy); }
    let mut allowed=BTreeSet::new();
    for line in text.lines() {
        let line=line.strip_suffix('\r').unwrap_or(line);
        if line.is_empty() { continue; }
        if !allowed.insert(decimal(line)?) { return Err(FtAccessError::Policy); }
    }
    Ok(Some(FtAccessPolicy { owner, allowed }))
}

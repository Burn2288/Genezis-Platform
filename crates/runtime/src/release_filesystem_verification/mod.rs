//! Linux filesystem snapshot acquisition followed by accepted release verification.
//! No trust provisioning, clock acquisition, candidate execution or startup.
use crate::{
    release_authorization::{TrustedIssuerRegistry, TrustedTime},
    release_filesystem::{MigrationDeclaration, ObjectIdentity, read_snapshot_rejecting},
    release_verification::{self, ExpectedSnapshot, VerifiedRelease, verify_release},
};
use std::{fmt, os::fd::BorrowedFd};

/// Fixed diagnostics; never carries paths, OS error text or input bytes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FilesystemVerificationError {
    InvalidFilesystem,
    Verification(release_verification::VerificationError),
}
impl fmt::Display for FilesystemVerificationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "RELEASE_INVALID:{self:?}")
    }
}
impl std::error::Error for FilesystemVerificationError {}

/// Read stable owned bytes before invoking the unchanged selected-release verifier.
/// The caller independently establishes root provenance and external trust/time.
pub fn verify_filesystem_release(
    root: BorrowedFd<'_>,
    declarations: &[MigrationDeclaration<'_>],
    authorization: &[u8],
    registry: Option<&TrustedIssuerRegistry>,
    expected: Option<&ExpectedSnapshot<'_>>,
    time: TrustedTime<'_>,
) -> Result<VerifiedRelease, FilesystemVerificationError> {
    verify_filesystem_release_rejecting(
        root,
        declarations,
        authorization,
        registry,
        expected,
        time,
        &[],
    )
}

pub(crate) fn verify_filesystem_release_rejecting(
    root: BorrowedFd<'_>,
    declarations: &[MigrationDeclaration<'_>],
    authorization: &[u8],
    registry: Option<&TrustedIssuerRegistry>,
    expected: Option<&ExpectedSnapshot<'_>>,
    time: TrustedTime<'_>,
    forbidden: &[ObjectIdentity],
) -> Result<VerifiedRelease, FilesystemVerificationError> {
    let snapshot = read_snapshot_rejecting(root, declarations, forbidden)
        .map_err(|_| FilesystemVerificationError::InvalidFilesystem)?;
    // Borrow only from this one owned snapshot; no path is reopened here.
    let entries = snapshot.entries();
    verify_release(&entries, authorization, registry, expected, time)
        .map_err(FilesystemVerificationError::Verification)
}

#[cfg(test)]
mod tests;

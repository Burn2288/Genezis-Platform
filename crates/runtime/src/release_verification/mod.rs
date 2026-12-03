//! Verification over one caller-supplied immutable snapshot and external trust.
//! No filesystem adapter, clock acquisition, SQL, provisioning or startup.
use crate::{
    release_authorization::{self, ExpectedRelease, TrustedIssuerRegistry, TrustedTime},
    release_integrity::{SnapshotEntry, VerifiedIntegrity, verify_integrity},
};
use std::fmt;

/// Independently selected facts, never taken from the authorization document.
#[derive(Clone, Copy)]
pub struct ExpectedSnapshot<'a> {
    pub deployment_id: &'a str,
    pub channel: &'a str,
    pub release_id: &'a str,
    pub source_commit: &'a str,
    pub source_tree: &'a str,
    pub from_schema: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VerificationError {
    MissingExpected,
    InvalidIntegrity,
    ContextMismatch,
    Authorization(release_authorization::VerificationError),
}
impl fmt::Display for VerificationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "RELEASE_INVALID:{self:?}")
    }
}
impl std::error::Error for VerificationError {}

/// Local success only: no public construction, serialization or bearer payload.
pub struct VerifiedRelease {
    integrity: VerifiedIntegrity,
    authorization: release_authorization::VerifiedReleaseAuthorization,
}
impl fmt::Debug for VerifiedRelease {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VerifiedRelease")
            .field("_private", &())
            .finish()
    }
}
impl VerifiedRelease {
    pub(crate) fn integrity(&self) -> &VerifiedIntegrity {
        &self.integrity
    }

    /// Final time admission over the same successfully verified authority.
    pub(crate) fn recheck_at(&self, time: TrustedTime<'_>) -> Result<(), VerificationError> {
        self.authorization
            .recheck_at(time)
            .map_err(VerificationError::Authorization)
    }
}

pub fn verify_release(
    entries: &[SnapshotEntry<'_>],
    authorization: &[u8],
    registry: Option<&TrustedIssuerRegistry>,
    expected: Option<&ExpectedSnapshot<'_>>,
    time: TrustedTime<'_>,
) -> Result<VerifiedRelease, VerificationError> {
    let selected = expected.ok_or(VerificationError::MissingExpected)?;
    let integrity = verify_integrity(entries, selected.from_schema)
        .map_err(|_| VerificationError::InvalidIntegrity)?;
    if integrity.release_id() != selected.release_id
        || integrity.source_commit() != selected.source_commit
        || integrity.source_tree() != selected.source_tree
    {
        return Err(VerificationError::ContextMismatch);
    }
    // Selection is checked against the snapshot before constructing context.
    // Every digest and the target come from integrity, never from the signature.
    let context = ExpectedRelease {
        deployment_id: selected.deployment_id,
        channel: selected.channel,
        release_id: selected.release_id,
        source_commit: selected.source_commit,
        source_tree: selected.source_tree,
        release_manifest_sha256: integrity.release_manifest_sha256(),
        migration_plan_sha256: integrity.migration_plan_sha256(),
        phase0_checksum: integrity.phase0_checksum(),
        migration_from: selected.from_schema,
        migration_target: integrity.migration_target(),
    };
    let authorization =
        release_authorization::verify(authorization, registry, Some(&context), time)
            .map_err(VerificationError::Authorization)?;
    Ok(VerifiedRelease {
        authorization,
        integrity,
    })
}

#[cfg(test)]
mod tests;

//! Read-only PostgreSQL continuation of the accepted startup lifecycle.
//! Observations are never source/epoch/installation authority or READY.
use super::{ConnectionParameters, DbError, PostgresConnection, PrimaryTarget, TlsPolicy};
use crate::{
    config_snapshot::SnapshotError, effective_config::EffectiveConfig, secret_resolver::SecretValue,
};
use std::{fmt, time::Duration};

pub struct ConnectionPolicy {
    primary: PrimaryTarget,
    tls: TlsPolicy,
    expected_database: String,
    schemas: Vec<String>,
}
impl ConnectionPolicy {
    /// Independent provisioning is connection policy, not signed DB authority.
    pub fn new(
        primary: PrimaryTarget,
        tls: TlsPolicy,
        expected_database: &str,
        schemas: &[&str],
    ) -> Result<Self, DbError> {
        if expected_database.is_empty()
            || expected_database.chars().count() > 128
            || schemas.is_empty()
            || schemas.len() > 32
        {
            return Err(DbError::InvalidParameters);
        }
        Ok(Self {
            primary,
            tls,
            expected_database: expected_database.to_owned(),
            schemas: schemas.iter().map(|s| (*s).to_owned()).collect(),
        })
    }
}
impl fmt::Debug for ConnectionPolicy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ConnectionPolicy([redacted])")
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DatabaseProgress {
    NotConnected,
    Connected,
    PrerequisitesVerified,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StartupBlocker {
    Snapshot(SnapshotError),
    DatabaseUnavailable,
    DatabaseInvalid,
    SchemaIncompatible,
    MigrationInProgress,
    MigrationInvalid,
    DatabaseAuthorityUnavailable,
    FurtherAuthorityUnavailable,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StartupFailure {
    progress: DatabaseProgress,
    blocker: StartupBlocker,
}
impl StartupFailure {
    pub(crate) fn new(progress: DatabaseProgress, blocker: StartupBlocker) -> Self {
        Self { progress, blocker }
    }
    pub fn database_progress(&self) -> DatabaseProgress {
        self.progress
    }
    pub fn blocker(&self) -> StartupBlocker {
        self.blocker
    }
    pub fn exit_code(&self) -> u8 {
        match self.blocker {
            StartupBlocker::Snapshot(
                SnapshotError::SecretUnavailable
                | SnapshotError::DependencyUnavailable
                | SnapshotError::AuthorityUnavailable,
            )
            | StartupBlocker::DatabaseUnavailable
            | StartupBlocker::MigrationInProgress
            | StartupBlocker::DatabaseAuthorityUnavailable
            | StartupBlocker::FurtherAuthorityUnavailable => 69,
            _ => 78,
        }
    }
}
impl fmt::Display for StartupFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let code = match self.blocker {
            StartupBlocker::Snapshot(error) => return write!(f, "{error}"),
            StartupBlocker::DatabaseUnavailable => "DB_UNAVAILABLE",
            StartupBlocker::DatabaseInvalid => "DB_INVALID",
            StartupBlocker::SchemaIncompatible => "SCHEMA_INCOMPATIBLE",
            StartupBlocker::MigrationInProgress => "MIGRATION_IN_PROGRESS",
            StartupBlocker::MigrationInvalid => "MIGRATION_INVALID",
            StartupBlocker::DatabaseAuthorityUnavailable => {
                "NOT_READY:DATABASE_AUTHORITY_UNAVAILABLE"
            }
            StartupBlocker::FurtherAuthorityUnavailable => {
                "NOT_READY:FURTHER_AUTHORITY_UNAVAILABLE"
            }
        };
        f.write_str(code)
    }
}
impl std::error::Error for StartupFailure {}
fn db_error(error: DbError) -> StartupBlocker {
    match error {
        DbError::InvalidParameters | DbError::InvalidCredential | DbError::InvalidTrust => {
            StartupBlocker::DatabaseInvalid
        }
        _ => StartupBlocker::DatabaseUnavailable,
    }
}

#[cfg(target_os = "linux")]
pub(crate) async fn verify_prerequisites(
    config: &EffectiveConfig,
    release: &crate::installed_release_verifier::VerifiedInstalledRelease,
    credential: &SecretValue,
    policy: &ConnectionPolicy,
) -> Result<(), StartupFailure> {
    use super::{
        inspection::{
            self, DatabaseState, InspectionRequest, ObservationMatch, PermissionProfile,
            PrivilegeAssessment,
        },
        migration::{self, MigrationError},
    };
    let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
    let parameters = ConnectionParameters::from_resolved(credential, &policy.primary, &policy.tls)
        .map_err(|e| StartupFailure::new(DatabaseProgress::NotConnected, db_error(e)))?;
    let mut connection = tokio::time::timeout_at(deadline, PostgresConnection::connect(parameters))
        .await
        .map_err(|_| {
            StartupFailure::new(
                DatabaseProgress::NotConnected,
                StartupBlocker::DatabaseUnavailable,
            )
        })?
        .map_err(|e| StartupFailure::new(DatabaseProgress::NotConnected, db_error(e)))?;
    let mut progress = DatabaseProgress::Connected;
    let outcome = tokio::time::timeout_at(deadline, async {
        let schemas: Vec<_> = policy.schemas.iter().map(String::as_str).collect();
        let request = InspectionRequest::new(
            &policy.expected_database,
            config.deployment_id(),
            release.release().integrity().phase0_checksum(),
            PermissionProfile::Runtime,
            &schemas,
        )
        .map_err(|_| StartupBlocker::DatabaseInvalid)?;
        let observed = inspection::inspect_database(&mut connection, &request)
            .await
            .map_err(|_| StartupBlocker::DatabaseUnavailable)?;
        if observed.database_name_match() != ObservationMatch::Matches
            || observed.privileges() != PrivilegeAssessment::WithinObservedProfile
            || observed.state() == DatabaseState::UnexpectedNonempty
            || observed.state() == DatabaseState::RestoreLocked
        {
            return Err(StartupBlocker::DatabaseInvalid);
        }
        // Blank database must reach the schema0 rejection; it has no marker yet.
        if observed.state() != DatabaseState::Blank
            && (observed.deployment_match() != ObservationMatch::Matches
                || observed.phase0_checksum_match() != ObservationMatch::Matches
                || !observed.issues().is_empty())
        {
            return Err(StartupBlocker::DatabaseInvalid);
        }
        let schema = migration::inspect_schema(&mut connection, release)
            .await
            .map_err(|error| match error {
                MigrationError::StorageUnavailable => StartupBlocker::DatabaseUnavailable,
                MigrationError::InProgress | MigrationError::StaleNeedsInspection => {
                    StartupBlocker::MigrationInProgress
                }
                MigrationError::IncompatibleSchema => StartupBlocker::SchemaIncompatible,
                _ => StartupBlocker::MigrationInvalid,
            })?;
        schema
            .require_serve_compatible()
            .map_err(|error| match error {
                MigrationError::InProgress | MigrationError::StaleNeedsInspection => {
                    StartupBlocker::MigrationInProgress
                }
                MigrationError::IncompatibleSchema => StartupBlocker::SchemaIncompatible,
                _ => StartupBlocker::MigrationInvalid,
            })?;
        progress = DatabaseProgress::PrerequisitesVerified;
        // S2 explicitly reports DescriptorAuthorityUnavailable. No caller-
        // constructible policy or DB observation may turn it into admission.
        let _authority_gap = observed.production_admission();
        Err(StartupBlocker::DatabaseAuthorityUnavailable)
    })
    .await
    .unwrap_or(Err(StartupBlocker::DatabaseUnavailable));
    // All ordinary paths explicitly close; timeout cancellation drops the owned
    // driver as fallback. Close shares the SAME deadline, never a fresh budget.
    let closed = tokio::time::timeout_at(deadline, connection.close()).await;
    match outcome {
        Err(reason) => Err(StartupFailure::new(progress, reason)),
        Ok(()) => match closed {
            Ok(Ok(())) => Err(StartupFailure::new(
                progress,
                StartupBlocker::FurtherAuthorityUnavailable,
            )),
            _ => Err(StartupFailure::new(
                progress,
                StartupBlocker::DatabaseUnavailable,
            )),
        },
    }
}

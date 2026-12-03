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
        migration,
    };
    let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
    let parameters = ConnectionParameters::from_resolved(credential, &policy.primary, &policy.tls)
        .map_err(|e| StartupFailure::new(DatabaseProgress::NotConnected, db_error(e)))?;
    let connection = tokio::time::timeout_at(deadline, PostgresConnection::connect(parameters))
        .await
        .map_err(|_| {
            StartupFailure::new(
                DatabaseProgress::NotConnected,
                StartupBlocker::DatabaseUnavailable,
            )
        })?
        .map_err(|e| StartupFailure::new(DatabaseProgress::NotConnected, db_error(e)))?;
    // This future owns the connection before the first fence await. Cancelling
    // the shared deadline destroys the session rather than returning it to reuse.
    let outcome = tokio::time::timeout_at(deadline, async move {
        let mut scope = migration::SchemaObservation::begin(connection, release, deadline)
            .await
            .map_err(migration_blocker)?;
        let assessment = async {
            let schemas: Vec<_> = policy.schemas.iter().map(String::as_str).collect();
            let request = InspectionRequest::new(
                &policy.expected_database,
                config.deployment_id(),
                release.release().integrity().phase0_checksum(),
                PermissionProfile::Runtime,
                &schemas,
            )
            .map_err(|_| StartupBlocker::DatabaseInvalid)?;
            let catalog = inspection::observe_in_scope(&mut scope, &request)
                .await
                .map_err(|_| StartupBlocker::DatabaseUnavailable)?;
            let base = catalog.base_inspection();
            if base.database_name_match() != ObservationMatch::Matches
                || base.privileges() != PrivilegeAssessment::WithinObservedProfile
                || base.state() == DatabaseState::UnexpectedNonempty
                || base.state() == DatabaseState::RestoreLocked
            {
                return Err(StartupBlocker::DatabaseInvalid);
            }
            // Preserve schema0 refusal without reading a nonexistent/invalid ledger.
            if catalog.is_blank() {
                return Err(StartupBlocker::SchemaIncompatible);
            }
            if !catalog.phase0_exact()
                || base.deployment_match() != ObservationMatch::Matches
                || base.phase0_checksum_match() != ObservationMatch::Matches
                || !base.issues().is_empty()
            {
                return Err(StartupBlocker::DatabaseInvalid);
            }
            scope
                .verify_applied_prefix()
                .await
                .map_err(migration_blocker)?;
            let observed = inspection::validate_applied_catalog(&scope, catalog)
                .map_err(|_| StartupBlocker::DatabaseUnavailable)?;
            if observed.database_name_match() != ObservationMatch::Matches
                || observed.privileges() != PrivilegeAssessment::WithinObservedProfile
                || observed.state() == DatabaseState::UnexpectedNonempty
                || observed.state() == DatabaseState::RestoreLocked
                || observed.deployment_match() != ObservationMatch::Matches
                || observed.phase0_checksum_match() != ObservationMatch::Matches
                || !observed.issues().is_empty()
            {
                return Err(StartupBlocker::DatabaseInvalid);
            }
            scope
                .applied_prefix()
                .map_err(migration_blocker)?
                .schema()
                .require_serve_compatible()
                .map_err(migration_blocker)?;
            // Observation cannot confer production admission authority.
            let _authority_gap = observed.production_admission();
            Ok::<(), StartupBlocker>(())
        }
        .await;
        // Close is required on both successful and failed assessments. Cleanup
        // failure overrides a denial and can never promote prerequisite progress.
        scope.close().await.map_err(migration_blocker)?;
        assessment
    })
    .await
    .unwrap_or(Err(StartupBlocker::DatabaseUnavailable));
    match outcome {
        Ok(()) => Err(StartupFailure::new(
            DatabaseProgress::PrerequisitesVerified,
            StartupBlocker::DatabaseAuthorityUnavailable,
        )),
        Err(reason) => Err(StartupFailure::new(DatabaseProgress::Connected, reason)),
    }
}

#[cfg(target_os = "linux")]
fn migration_blocker(error: super::migration::MigrationError) -> StartupBlocker {
    use super::migration::MigrationError;
    match error {
        MigrationError::StorageUnavailable => StartupBlocker::DatabaseUnavailable,
        MigrationError::InProgress | MigrationError::StaleNeedsInspection => {
            StartupBlocker::MigrationInProgress
        }
        MigrationError::IncompatibleSchema => StartupBlocker::SchemaIncompatible,
        _ => StartupBlocker::MigrationInvalid,
    }
}

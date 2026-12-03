use super::{
    SnapshotError,
    cell::{AuthorityPorts, CellError, SnapshotCell},
    classify_changes,
};
use crate::effective_config::{self, EffectiveConfig, ProcessMode};
use genezis_contracts::PositiveInteger;
use std::{fmt, path::Path, sync::Arc};

/// Release selection comes from installed custody, not from config or snapshot.
pub enum ReleasePort<'a> {
    SelectedInstalled {
        manifest: &'a Path,
        authorization: &'a Path,
        release_trust: &'a Path,
    },
    Installed {
        authorization: &'a Path,
        release_trust: &'a Path,
    },
    Unavailable,
    #[cfg(test)]
    Synthetic(bool),
    #[cfg(test)]
    SyntheticDeployment(&'a str),
}
struct ReleaseVerification {
    #[cfg(target_os = "linux")]
    installed: Option<crate::installed_release_verifier::VerifiedInstalledRelease>,
}
#[cfg(test)]
impl ReleaseVerification {
    fn synthetic() -> Self {
        Self {
            #[cfg(target_os = "linux")]
            installed: None,
        }
    }
}
impl ReleasePort<'_> {
    fn verify(&self, deployment_id: &str) -> Result<ReleaseVerification, SnapshotError> {
        match self {
            Self::Unavailable => Err(SnapshotError::ReleaseUnavailable),
            #[cfg(test)]
            Self::Synthetic(ok) => {
                if *ok {
                    Ok(ReleaseVerification::synthetic())
                } else {
                    Err(SnapshotError::ReleaseInvalid)
                }
            }
            #[cfg(test)]
            Self::SyntheticDeployment(verified) => {
                verify_deployment(verified, deployment_id)?;
                Ok(ReleaseVerification::synthetic())
            }
            Self::Installed {
                authorization,
                release_trust,
            }
            | Self::SelectedInstalled {
                authorization,
                release_trust,
                ..
            } => {
                #[cfg(target_os = "linux")]
                {
                    let verified =
                        crate::installed_release_verifier::verify_installed_release_identity(
                            authorization,
                            release_trust,
                        )
                        .map_err(|_| SnapshotError::ReleaseInvalid)?;
                    if let Self::SelectedInstalled { manifest, .. } = self {
                        if verified.selected_manifest_path() != *manifest {
                            return Err(SnapshotError::ReleaseInvalid);
                        }
                    }
                    verify_deployment(verified.deployment_id(), deployment_id)?;
                    Ok(ReleaseVerification {
                        installed: Some(verified),
                    })
                }
                #[cfg(not(target_os = "linux"))]
                {
                    let _ = (authorization, release_trust, deployment_id);
                    Err(SnapshotError::ReleaseUnavailable)
                }
            }
        }
    }
}

fn verify_deployment(verified: &str, configured: &str) -> Result<(), SnapshotError> {
    if verified == configured {
        Ok(())
    } else {
        Err(SnapshotError::ReleaseInvalid)
    }
}

#[cfg(target_os = "linux")]
pub(super) fn require_same_root(pinned: &Path, configured: &Path) -> Result<(), SnapshotError> {
    if pinned == configured {
        Ok(())
    } else {
        Err(SnapshotError::RestartRequired)
    }
}

/// Owns the resolver pinned to the first successfully opened effective secrets_root.
/// Later preparations must reuse that root and resolver, including after failure.
/// A different root requires STATIC restart and is rejected before opening it.
pub struct SecretPort {
    epoch: Option<PositiveInteger>,
    #[cfg(target_os = "linux")]
    resolver: Option<(std::path::PathBuf, crate::secret_resolver::SecretResolver)>,
    #[cfg(test)]
    synthetic: Option<bool>,
}
impl SecretPort {
    pub fn unavailable() -> Self {
        Self {
            epoch: None,
            #[cfg(target_os = "linux")]
            resolver: None,
            #[cfg(test)]
            synthetic: None,
        }
    }
    /// Epoch provisioning is external. This does not grant application authority.
    pub fn mounted(epoch: PositiveInteger) -> Self {
        Self {
            epoch: Some(epoch),
            #[cfg(target_os = "linux")]
            resolver: None,
            #[cfg(test)]
            synthetic: None,
        }
    }
    #[cfg(test)]
    pub(super) fn synthetic(ok: bool) -> Self {
        Self {
            synthetic: Some(ok),
            ..Self::unavailable()
        }
    }
    #[cfg(target_os = "linux")]
    pub fn revoke(
        &mut self,
        expected: &PositiveInteger,
        next: PositiveInteger,
    ) -> Result<(), SnapshotError> {
        if self.epoch.as_ref() != Some(expected) {
            return Err(SnapshotError::SecretUnavailable);
        }
        let (_, resolver) = self
            .resolver
            .as_mut()
            .ok_or(SnapshotError::SecretUnavailable)?;
        resolver
            .revoke(expected, next.clone())
            .map_err(|_| SnapshotError::SecretUnavailable)?;
        self.epoch = Some(next);
        Ok(())
    }
    fn resolve_required(
        &mut self,
        config: &EffectiveConfig,
    ) -> Result<Vec<ResolvedSecret>, SnapshotError> {
        #[cfg(test)]
        if let Some(ok) = self.synthetic {
            return if ok {
                Ok(Vec::new())
            } else {
                Err(SnapshotError::SecretUnavailable)
            };
        }
        let epoch = self
            .epoch
            .as_ref()
            .ok_or(SnapshotError::SecretUnavailable)?;
        #[cfg(target_os = "linux")]
        {
            let root = config.secrets_root();
            if let Some((path, _)) = &self.resolver {
                require_same_root(path, root)?;
            } else {
                let resolver = crate::secret_resolver::SecretResolver::open(root, epoch.clone())
                    .map_err(|_| SnapshotError::SecretUnavailable)?;
                self.resolver = Some((root.to_owned(), resolver));
            }
            let (_, resolver) = self
                .resolver
                .as_mut()
                .ok_or(SnapshotError::SecretUnavailable)?;
            let mut values = Vec::new();
            for dependency in config.dependency_refs() {
                let value = match dependency.reference() {
                    crate::effective_config::DependencyReference::Secret(reference) => {
                        resolver.resolve(reference, epoch)
                    }
                    crate::effective_config::DependencyReference::Recovery(reference) => {
                        resolver.resolve_recovery(reference, epoch)
                    }
                }
                .map_err(|_| SnapshotError::SecretUnavailable)?;
                values.push(ResolvedSecret {
                    field: dependency.field(),
                    value,
                });
            }
            Ok(values)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (epoch, config);
            Err(SnapshotError::SecretUnavailable)
        }
    }
}

struct ResolvedSecret {
    field: crate::effective_config::Field,
    value: crate::secret_resolver::SecretValue,
}

/// Prepared immutable bytes/config, not active ConfigRevision, authority or READY.
pub struct ConfigSnapshot {
    config: Arc<EffectiveConfig>,
    _secrets: Vec<ResolvedSecret>,
}
impl ConfigSnapshot {
    pub fn config(&self) -> &EffectiveConfig {
        &self.config
    }
}
impl fmt::Debug for ConfigSnapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ConfigSnapshot([redacted])")
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Dependency {
    StorageTls,
    SchemaAndMigration,
    EpochsPrivacyRestore,
    RegistryDescriptors,
    Modules,
    Listeners,
    AuthoritativeCas,
    MandatoryAudit,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PortState {
    Unavailable,
}
pub struct StartupPreparation {
    snapshot: Arc<ConfigSnapshot>,
    database_progress: crate::postgres::startup::DatabaseProgress,
    #[cfg(target_os = "linux")]
    installed: Option<crate::installed_release_verifier::VerifiedInstalledRelease>,
}
impl StartupPreparation {
    pub fn snapshot(&self) -> &Arc<ConfigSnapshot> {
        &self.snapshot
    }
    pub fn remaining_ports(&self) -> [(Dependency, PortState); 8] {
        [
            Dependency::StorageTls,
            Dependency::SchemaAndMigration,
            Dependency::EpochsPrivacyRestore,
            Dependency::RegistryDescriptors,
            Dependency::Modules,
            Dependency::Listeners,
            Dependency::AuthoritativeCas,
            Dependency::MandatoryAudit,
        ]
        .map(|d| (d, PortState::Unavailable))
    }
    pub fn complete_startup(&self) -> Result<(), SnapshotError> {
        Err(SnapshotError::DependencyUnavailable)
    }
}
/// Each stage is sequential. Failure never reaches later effects; this function
/// performs no DB, Registry, listener or readiness admission.
pub fn prepare_startup(
    bytes: &[u8],
    cli_mode: Option<&str>,
    release: &ReleasePort<'_>,
    secrets: &mut SecretPort,
) -> Result<StartupPreparation, SnapshotError> {
    let mode = match cli_mode {
        None => None,
        Some("ingress") => Some(ProcessMode::Ingress),
        Some("worker") => Some(ProcessMode::Worker),
        Some("all") => Some(ProcessMode::All),
        Some(_) => return Err(SnapshotError::InvalidConfig),
    };
    let config =
        effective_config::load_effective(bytes, mode).map_err(|_| SnapshotError::InvalidConfig)?;
    let verified = release.verify(config.deployment_id().as_str())?;
    let resolved = secrets.resolve_required(&config)?;
    Ok(StartupPreparation {
        database_progress: crate::postgres::startup::DatabaseProgress::NotConnected,
        #[cfg(target_os = "linux")]
        installed: verified.installed,
        snapshot: Arc::new(ConfigSnapshot {
            config: Arc::new(config),
            _secrets: resolved,
        }),
    })
}

impl StartupPreparation {
    /// A pre-DB preparation is retained for compatibility; it grants no DB admission.
    pub fn database_progress(&self) -> crate::postgres::startup::DatabaseProgress {
        self.database_progress
    }
    pub async fn verify_postgres(
        mut self,
        policy: &crate::postgres::startup::ConnectionPolicy,
    ) -> Result<Self, crate::postgres::startup::StartupFailure> {
        use crate::postgres::startup::{DatabaseProgress, StartupBlocker, StartupFailure};
        #[cfg(target_os = "linux")]
        {
            let release = self.installed.as_ref().ok_or_else(|| {
                StartupFailure::new(
                    DatabaseProgress::NotConnected,
                    StartupBlocker::Snapshot(SnapshotError::ReleaseInvalid),
                )
            })?;
            let credential = self
                .snapshot
                ._secrets
                .iter()
                .find(|value| value.field == crate::effective_config::Field::DatabaseRef)
                .ok_or_else(|| {
                    StartupFailure::new(
                        DatabaseProgress::NotConnected,
                        StartupBlocker::Snapshot(SnapshotError::SecretUnavailable),
                    )
                })?;
            crate::postgres::startup::verify_prerequisites(
                self.snapshot.config(),
                release,
                &credential.value,
                policy,
            )
            .await?;
            self.database_progress = DatabaseProgress::PrerequisitesVerified;
            // No current implementation can reach this without a separately
            // implemented DB source authority. It is not a READY constructor.
            Ok(self)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = policy;
            Err(StartupFailure::new(
                DatabaseProgress::NotConnected,
                StartupBlocker::DatabaseAuthorityUnavailable,
            ))
        }
    }
}

/// Continue the SAME ordered preparation, never a parallel parser or verifier.
pub async fn prepare_startup_postgres(
    bytes: &[u8],
    cli_mode: Option<&str>,
    release: &ReleasePort<'_>,
    secrets: &mut SecretPort,
    policy: Option<&crate::postgres::startup::ConnectionPolicy>,
) -> Result<StartupPreparation, crate::postgres::startup::StartupFailure> {
    use crate::postgres::startup::{DatabaseProgress, StartupBlocker, StartupFailure};
    let prepared = prepare_startup(bytes, cli_mode, release, secrets).map_err(|error| {
        StartupFailure::new(
            DatabaseProgress::NotConnected,
            StartupBlocker::Snapshot(error),
        )
    })?;
    let policy = policy.ok_or_else(|| {
        StartupFailure::new(
            DatabaseProgress::NotConnected,
            StartupBlocker::DatabaseAuthorityUnavailable,
        )
    })?;
    prepared.verify_postgres(policy).await
}

pub struct SnapshotManager {
    cell: SnapshotCell<ConfigSnapshot>,
}
impl Default for SnapshotManager {
    fn default() -> Self {
        Self::new()
    }
}
impl SnapshotManager {
    pub fn new() -> Self {
        Self {
            cell: SnapshotCell::new(),
        }
    }
    pub fn load(&self) -> Result<Arc<ConfigSnapshot>, SnapshotError> {
        self.cell.load().map_err(cell_error)
    }
    pub fn activate_initial(
        &self,
        prepared: StartupPreparation,
        authority: &AuthorityPorts,
    ) -> Result<(), SnapshotError> {
        self.cell
            .initialize(prepared.snapshot, authority)
            .map_err(cell_error)
    }
    pub fn reload(
        &self,
        prepared: StartupPreparation,
        authority: &AuthorityPorts,
    ) -> Result<(), SnapshotError> {
        let previous = self.load()?;
        classify_changes(previous.config(), prepared.snapshot.config())?;
        self.cell
            .replace(&previous, prepared.snapshot, authority)
            .map_err(cell_error)
    }
}
fn cell_error(error: CellError) -> SnapshotError {
    match error {
        CellError::Unavailable => SnapshotError::SnapshotUnavailable,
        CellError::Stale => SnapshotError::StaleSnapshot,
        CellError::AuthorityUnavailable => SnapshotError::AuthorityUnavailable,
    }
}

//! Immutable typed runtime view of the existing validated configuration.
//! This layer neither resolves secrets nor proves authority, CAS or readiness.
use std::{fmt, io::Read, path::Path, sync::Arc};

use crate::{
    config::{self, ConfigError, StaticConfig},
    secret_resolver::{RecoveryRef, SecretRef},
};
use genezis_contracts::{OpaqueId, PositiveInteger};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProcessMode {
    Ingress,
    Worker,
    All,
}
impl ProcessMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ingress => "ingress",
            Self::Worker => "worker",
            Self::All => "all",
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Environment {
    Synthetic,
    Pilot,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LogLevel {
    Info,
    Warn,
    Error,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OperationsProfile {
    DailyUtc1,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RetryProfile {
    Indexed1,
}

/// D2 BUILD_RUN_CONFIG §9. FIXED and CAS are deliberately distinct from STATIC.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FieldClass {
    Hot,
    Static,
    Fixed,
    Cas,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Provenance {
    File,
    Default,
    CliAssertion,
}

/// Only normative field names can enter classification and change diagnostics.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Field {
    DeploymentId,
    RegionId,
    ConfigVersion,
    Environment,
    ProcessMode,
    DatabaseRef,
    SecretsRoot,
    PublicOrigin,
    AssetsDir,
    MigrationDir,
    IngressBind,
    HealthBind,
    ExternalEffectsEnabled,
    AuditRequired,
    QueuePerTenant,
    WorkerConcurrency,
    IngressMaxBytes,
    MaxAttempts,
    LogLevel,
    OperationsProfile,
    ProviderId,
    OperatorId,
    TlsCertificateRef,
    TlsKeyRef,
    AllowedBrowserOrigins,
    WebauthnRpId,
    TrustedIssuerRegistryRef,
    TrustedReviewerRegistryRef,
    RetryProfile,
    RetrySeconds,
    CustodyConnectionDescriptorRef,
    OpPublicOrigin,
    OpBind,
    OpTlsCertificateRef,
    OpTlsKeyRef,
    OpTrustBundleRef,
    OpTrustAnchorsRef,
    OpProviderClientRef,
    OpBrokerSigningKeyRef,
    OpSessionHashKeyRef,
    OpSessionHashKeyVersion,
    RecoveryProfileRef,
    RecoveryPolicyRef,
    EntitlementPolicyRef,
    EntitlementPolicySha256,
    TrustedReviewerRegistrySha256,
    SessionCredentialHashKeyRef,
    SessionCredentialHashKeyVersion,
    CampaignMappingRef,
    CampaignMappingSha256,
    BootstrapTelegramPolicyRef,
    BootstrapTelegramPolicySha256,
}
impl Field {
    pub const ALL: &'static [Self] = &[
        Self::DeploymentId,
        Self::RegionId,
        Self::ConfigVersion,
        Self::Environment,
        Self::ProcessMode,
        Self::DatabaseRef,
        Self::SecretsRoot,
        Self::PublicOrigin,
        Self::AssetsDir,
        Self::MigrationDir,
        Self::IngressBind,
        Self::HealthBind,
        Self::ExternalEffectsEnabled,
        Self::AuditRequired,
        Self::QueuePerTenant,
        Self::WorkerConcurrency,
        Self::IngressMaxBytes,
        Self::MaxAttempts,
        Self::LogLevel,
        Self::OperationsProfile,
        Self::ProviderId,
        Self::OperatorId,
        Self::TlsCertificateRef,
        Self::TlsKeyRef,
        Self::AllowedBrowserOrigins,
        Self::WebauthnRpId,
        Self::TrustedIssuerRegistryRef,
        Self::TrustedReviewerRegistryRef,
        Self::RetryProfile,
        Self::RetrySeconds,
        Self::CustodyConnectionDescriptorRef,
        Self::OpPublicOrigin,
        Self::OpBind,
        Self::OpTlsCertificateRef,
        Self::OpTlsKeyRef,
        Self::OpTrustBundleRef,
        Self::OpTrustAnchorsRef,
        Self::OpProviderClientRef,
        Self::OpBrokerSigningKeyRef,
        Self::OpSessionHashKeyRef,
        Self::OpSessionHashKeyVersion,
        Self::RecoveryProfileRef,
        Self::RecoveryPolicyRef,
        Self::EntitlementPolicyRef,
        Self::EntitlementPolicySha256,
        Self::TrustedReviewerRegistrySha256,
        Self::SessionCredentialHashKeyRef,
        Self::SessionCredentialHashKeyVersion,
        Self::CampaignMappingRef,
        Self::CampaignMappingSha256,
        Self::BootstrapTelegramPolicyRef,
        Self::BootstrapTelegramPolicySha256,
    ];
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::DeploymentId => "deployment_id",
            Self::RegionId => "region_id",
            Self::ConfigVersion => "config_version",
            Self::Environment => "environment",
            Self::ProcessMode => "process_mode",
            Self::DatabaseRef => "database_ref",
            Self::SecretsRoot => "secrets_root",
            Self::PublicOrigin => "public_origin",
            Self::AssetsDir => "assets_dir",
            Self::MigrationDir => "migration_dir",
            Self::IngressBind => "ingress_bind",
            Self::HealthBind => "health_bind",
            Self::ExternalEffectsEnabled => "external_effects_enabled",
            Self::AuditRequired => "audit_required",
            Self::QueuePerTenant => "queue_per_tenant",
            Self::WorkerConcurrency => "worker_concurrency",
            Self::IngressMaxBytes => "ingress_max_bytes",
            Self::MaxAttempts => "max_attempts",
            Self::LogLevel => "log_level",
            Self::OperationsProfile => "operations_profile",
            Self::ProviderId => "provider_id",
            Self::OperatorId => "operator_id",
            Self::TlsCertificateRef => "tls_certificate_ref",
            Self::TlsKeyRef => "tls_key_ref",
            Self::AllowedBrowserOrigins => "allowed_browser_origins",
            Self::WebauthnRpId => "webauthn_rp_id",
            Self::TrustedIssuerRegistryRef => "trusted_issuer_registry_ref",
            Self::TrustedReviewerRegistryRef => "trusted_reviewer_registry_ref",
            Self::RetryProfile => "retry_profile",
            Self::RetrySeconds => "retry_seconds",
            Self::CustodyConnectionDescriptorRef => "custody_connection_descriptor_ref",
            Self::OpPublicOrigin => "op_public_origin",
            Self::OpBind => "op_bind",
            Self::OpTlsCertificateRef => "op_tls_certificate_ref",
            Self::OpTlsKeyRef => "op_tls_key_ref",
            Self::OpTrustBundleRef => "op_trust_bundle_ref",
            Self::OpTrustAnchorsRef => "op_trust_anchors_ref",
            Self::OpProviderClientRef => "op_provider_client_ref",
            Self::OpBrokerSigningKeyRef => "op_broker_signing_key_ref",
            Self::OpSessionHashKeyRef => "op_session_hash_key_ref",
            Self::OpSessionHashKeyVersion => "op_session_hash_key_version",
            Self::RecoveryProfileRef => "recovery_profile_ref",
            Self::RecoveryPolicyRef => "recovery_policy_ref",
            Self::EntitlementPolicyRef => "entitlement_policy_ref",
            Self::EntitlementPolicySha256 => "entitlement_policy_sha256",
            Self::TrustedReviewerRegistrySha256 => "trusted_reviewer_registry_sha256",
            Self::SessionCredentialHashKeyRef => "session_credential_hash_key_ref",
            Self::SessionCredentialHashKeyVersion => "session_credential_hash_key_version",
            Self::CampaignMappingRef => "campaign_mapping_ref",
            Self::CampaignMappingSha256 => "campaign_mapping_sha256",
            Self::BootstrapTelegramPolicyRef => "bootstrap_telegram_policy_ref",
            Self::BootstrapTelegramPolicySha256 => "bootstrap_telegram_policy_sha256",
        }
    }
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|f| f.as_str() == name)
    }
    pub const fn classification(self) -> FieldClass {
        match self {
            Self::QueuePerTenant
            | Self::WorkerConcurrency
            | Self::IngressMaxBytes
            | Self::LogLevel => FieldClass::Hot,
            Self::AuditRequired | Self::OperationsProfile => FieldClass::Fixed,
            Self::ConfigVersion => FieldClass::Cas,
            Self::DeploymentId
            | Self::RegionId
            | Self::Environment
            | Self::ProcessMode
            | Self::DatabaseRef
            | Self::SecretsRoot
            | Self::PublicOrigin
            | Self::AssetsDir
            | Self::MigrationDir
            | Self::IngressBind
            | Self::HealthBind
            | Self::ExternalEffectsEnabled
            | Self::MaxAttempts
            | Self::ProviderId
            | Self::OperatorId
            | Self::TlsCertificateRef
            | Self::TlsKeyRef
            | Self::AllowedBrowserOrigins
            | Self::WebauthnRpId
            | Self::TrustedIssuerRegistryRef
            | Self::TrustedReviewerRegistryRef
            | Self::RetryProfile
            | Self::RetrySeconds
            | Self::CustodyConnectionDescriptorRef
            | Self::OpPublicOrigin
            | Self::OpBind
            | Self::OpTlsCertificateRef
            | Self::OpTlsKeyRef
            | Self::OpTrustBundleRef
            | Self::OpTrustAnchorsRef
            | Self::OpProviderClientRef
            | Self::OpBrokerSigningKeyRef
            | Self::OpSessionHashKeyRef
            | Self::OpSessionHashKeyVersion
            | Self::RecoveryProfileRef
            | Self::RecoveryPolicyRef
            | Self::EntitlementPolicyRef
            | Self::EntitlementPolicySha256
            | Self::TrustedReviewerRegistrySha256
            | Self::SessionCredentialHashKeyRef
            | Self::SessionCredentialHashKeyVersion
            | Self::CampaignMappingRef
            | Self::CampaignMappingSha256
            | Self::BootstrapTelegramPolicyRef
            | Self::BootstrapTelegramPolicySha256 => FieldClass::Static,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EffectiveConfigError {
    Config(ConfigError),
    ModeMismatch,
    // Fixed field identifiers only; never parser details or reference contents.
    InvalidDependency(Field),
    Invariant(Field),
}
impl fmt::Display for EffectiveConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config(e) => e.fmt(f),
            Self::ModeMismatch => f.write_str("CONFIG_INVALID:MODE_MISMATCH"),
            Self::InvalidDependency(field) => {
                write!(f, "CONFIG_INVALID:DEPENDENCY:{}", field.as_str())
            }
            Self::Invariant(field) => write!(f, "CONFIG_INVALID:INVARIANT:{}", field.as_str()),
        }
    }
}
impl std::error::Error for EffectiveConfigError {}
impl From<ConfigError> for EffectiveConfigError {
    fn from(error: ConfigError) -> Self {
        Self::Config(error)
    }
}

/// A configured dependency, not a loaded value or proof of its authority.
pub enum DependencyReference {
    Secret(SecretRef),
    Recovery(RecoveryRef),
}
impl DependencyReference {
    pub fn version(&self) -> &PositiveInteger {
        match self {
            Self::Secret(reference) => reference.version(),
            Self::Recovery(reference) => reference.version(),
        }
    }
    pub fn as_secret(&self) -> Option<&SecretRef> {
        match self {
            Self::Secret(reference) => Some(reference),
            Self::Recovery(_) => None,
        }
    }
    pub fn as_recovery(&self) -> Option<&RecoveryRef> {
        match self {
            Self::Recovery(reference) => Some(reference),
            Self::Secret(_) => None,
        }
    }
}
impl fmt::Debug for DependencyReference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DependencyReference([redacted])")
    }
}

pub struct DependencyRef {
    field: Field,
    reference: DependencyReference,
}
impl DependencyRef {
    pub fn field(&self) -> Field {
        self.field
    }
    pub fn reference(&self) -> &DependencyReference {
        &self.reference
    }
}
impl fmt::Debug for DependencyRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DependencyRef([redacted])")
    }
}

/// Ordinary product listeners only; the separate OP host is never enabled here.
pub struct ListenerPlan<'a> {
    pub ingress: Option<&'a str>,
    pub health: &'a str,
    pub worker_enabled: bool,
}
impl fmt::Debug for ListenerPlan<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ListenerPlan([redacted])")
    }
}

#[derive(Clone)]
pub struct EffectiveConfig {
    source: Arc<StaticConfig>,
    mode: ProcessMode,
    environment: Environment,
    cli_asserted: bool,
    dependencies: Arc<[DependencyRef]>,
    provider_id: Option<OpaqueId>,
    operator_id: Option<OpaqueId>,
}
impl fmt::Debug for EffectiveConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("EffectiveConfig([redacted])")
    }
}

/// Uses the one existing bounded UTF-8/JSON/schema/semantic loader.
pub fn load_effective(
    reader: impl Read,
    cli_mode: Option<ProcessMode>,
) -> Result<EffectiveConfig, EffectiveConfigError> {
    EffectiveConfig::from_static(Arc::new(config::from_reader(reader)?), cli_mode)
}

impl EffectiveConfig {
    pub fn from_static(
        source: Arc<StaticConfig>,
        cli_mode: Option<ProcessMode>,
    ) -> Result<Self, EffectiveConfigError> {
        let mode = match source.process_mode() {
            "ingress" => ProcessMode::Ingress,
            "worker" => ProcessMode::Worker,
            "all" => ProcessMode::All,
            _ => return Err(EffectiveConfigError::Invariant(Field::ProcessMode)),
        };
        if cli_mode.is_some_and(|asserted| asserted != mode) {
            return Err(EffectiveConfigError::ModeMismatch);
        }
        let environment = match source.environment() {
            "synthetic" => Environment::Synthetic,
            "pilot" => Environment::Pilot,
            _ => return Err(EffectiveConfigError::Invariant(Field::Environment)),
        };
        let mut dependencies = Vec::new();
        for field in DEPENDENCY_FIELDS {
            if let Some(value) = source.value(field.as_str()) {
                let raw = value
                    .as_str()
                    .ok_or(EffectiveConfigError::Invariant(*field))?;
                let reference =
                    if matches!(field, Field::RecoveryProfileRef | Field::RecoveryPolicyRef) {
                        RecoveryRef::parse(raw).map(DependencyReference::Recovery)
                    } else {
                        SecretRef::parse(raw).map(DependencyReference::Secret)
                    }
                    .map_err(|_| EffectiveConfigError::InvalidDependency(*field))?;
                dependencies.push(DependencyRef {
                    field: *field,
                    reference,
                });
            }
        }
        let id = |field: Field| -> Result<Option<OpaqueId>, EffectiveConfigError> {
            source
                .value(field.as_str())
                .map(|value| {
                    let value = value
                        .as_str()
                        .ok_or(EffectiveConfigError::Invariant(field))?;
                    OpaqueId::try_from(value.to_owned())
                        .map_err(|_| EffectiveConfigError::Invariant(field))
                })
                .transpose()
        };
        let provider_id = id(Field::ProviderId)?;
        let operator_id = id(Field::OperatorId)?;
        Ok(Self {
            source,
            mode,
            environment,
            cli_asserted: cli_mode.is_some(),
            dependencies: dependencies.into(),
            provider_id,
            operator_id,
        })
    }
    pub fn process_mode(&self) -> ProcessMode {
        self.mode
    }
    pub fn listener_plan(&self) -> ListenerPlan<'_> {
        ListenerPlan {
            ingress: (self.mode != ProcessMode::Worker).then(|| self.ingress_bind()),
            health: self.health_bind(),
            worker_enabled: self.mode != ProcessMode::Ingress,
        }
    }
    pub fn environment(&self) -> Environment {
        self.environment
    }
    pub fn version(&self) -> &PositiveInteger {
        self.source.config_version()
    }
    pub fn config_version(&self) -> &PositiveInteger {
        self.version()
    }
    pub fn deployment_id(&self) -> &OpaqueId {
        self.source.deployment_id()
    }
    pub fn region_id(&self) -> &OpaqueId {
        self.source.region_id()
    }
    pub fn provider_id(&self) -> Option<&OpaqueId> {
        self.provider_id.as_ref()
    }
    pub fn operator_id(&self) -> Option<&OpaqueId> {
        self.operator_id.as_ref()
    }
    pub fn dependency_refs(&self) -> &[DependencyRef] {
        &self.dependencies
    }
    pub fn dependency_ref(&self, field: Field) -> Option<&DependencyReference> {
        self.dependencies
            .iter()
            .find(|d| d.field == field)
            .map(DependencyRef::reference)
    }
    /// Immutable validated source shared with trusted runtime consumers.
    pub fn static_config(&self) -> &Arc<StaticConfig> {
        &self.source
    }
    /// CLI is an assertion, never an override. The file provenance remains separately available.
    pub fn provenance(&self, field: Field) -> Option<Provenance> {
        if field == Field::ProcessMode && self.cli_asserted {
            return Some(Provenance::CliAssertion);
        }
        self.file_provenance(field)
    }
    pub fn file_provenance(&self, field: Field) -> Option<Provenance> {
        self.source
            .field_provenance(field.as_str())
            .map(|p| match p {
                config::Provenance::File => Provenance::File,
                config::Provenance::Default => Provenance::Default,
            })
    }
    pub fn classification(field: Field) -> FieldClass {
        field.classification()
    }
    /// Sorted known names only. Compares materialised defaults and exact versions,
    /// without treating CLI assertions or differing equivalent number syntax as edits.
    pub fn changed_fields(&self, candidate: &Self) -> Vec<Field> {
        let mut changed: Vec<_> = Field::ALL
            .iter()
            .copied()
            .filter(|field| {
                let name = field.as_str();
                self.source.positive_integer(name) != candidate.source.positive_integer(name)
                    || self.source.value(name) != candidate.source.value(name)
            })
            .collect();
        changed.sort_by_key(|field| field.as_str());
        changed
    }
    fn text(&self, field: Field) -> &str {
        self.source
            .value(field.as_str())
            .and_then(|v| v.as_str())
            .expect("validated static config field")
    }
    pub fn secrets_root(&self) -> &Path {
        Path::new(self.text(Field::SecretsRoot))
    }
    pub fn public_origin(&self) -> &str {
        self.text(Field::PublicOrigin)
    }
    pub fn assets_dir(&self) -> &Path {
        Path::new(self.text(Field::AssetsDir))
    }
    pub fn migration_dir(&self) -> &Path {
        Path::new(self.text(Field::MigrationDir))
    }
    pub fn ingress_bind(&self) -> &str {
        self.text(Field::IngressBind)
    }
    pub fn health_bind(&self) -> &str {
        self.text(Field::HealthBind)
    }
    pub fn external_effects_enabled(&self) -> bool {
        self.source.external_effects_enabled()
    }
    pub fn audit_required(&self) -> bool {
        self.source.audit_required()
    }
    pub fn queue_per_tenant(&self) -> u64 {
        self.source.queue_per_tenant()
    }
    pub fn worker_concurrency(&self) -> u64 {
        self.source.worker_concurrency()
    }
    pub fn ingress_max_bytes(&self) -> u64 {
        self.source.ingress_max_bytes()
    }
    pub fn max_attempts(&self) -> u64 {
        self.source.max_attempts()
    }
    pub fn log_level(&self) -> LogLevel {
        match self.source.log_level() {
            "INFO" => LogLevel::Info,
            "WARN" => LogLevel::Warn,
            "ERROR" => LogLevel::Error,
            _ => unreachable!("validated log level"),
        }
    }
    pub fn operations_profile(&self) -> OperationsProfile {
        OperationsProfile::DailyUtc1
    }
    pub fn allowed_browser_origins(&self) -> impl ExactSizeIterator<Item = &str> {
        self.source
            .value("allowed_browser_origins")
            .and_then(|v| v.as_array())
            .expect("validated origin list")
            .iter()
            .map(|v| v.as_str().expect("validated origin"))
    }
    pub fn webauthn_rp_id(&self) -> &str {
        self.text(Field::WebauthnRpId)
    }
    pub fn retry_profile(&self) -> RetryProfile {
        RetryProfile::Indexed1
    }
    pub fn retry_seconds(&self) -> [u64; 5] {
        self.source.retry_seconds()
    }
    pub fn op_public_origin(&self) -> &str {
        self.text(Field::OpPublicOrigin)
    }
    pub fn op_bind(&self) -> &str {
        self.text(Field::OpBind)
    }
    pub fn op_session_hash_key_version(&self) -> &PositiveInteger {
        self.source.op_session_hash_key_version()
    }
    pub fn entitlement_policy_sha256(&self) -> &str {
        self.text(Field::EntitlementPolicySha256)
    }
    pub fn trusted_reviewer_registry_sha256(&self) -> &str {
        self.text(Field::TrustedReviewerRegistrySha256)
    }
    pub fn session_credential_hash_key_version(&self) -> &PositiveInteger {
        self.source.session_credential_hash_key_version()
    }
    pub fn campaign_mapping_sha256(&self) -> Option<&str> {
        self.source
            .value("campaign_mapping_sha256")
            .and_then(|v| v.as_str())
    }
    pub fn bootstrap_telegram_policy_sha256(&self) -> &str {
        self.text(Field::BootstrapTelegramPolicySha256)
    }
    pub fn database_ref(&self) -> &SecretRef {
        self.dependency_ref(Field::DatabaseRef)
            .and_then(DependencyReference::as_secret)
            .expect("required validated dependency")
    }
    pub fn tls_certificate_ref(&self) -> Option<&SecretRef> {
        self.dependency_ref(Field::TlsCertificateRef)
            .and_then(DependencyReference::as_secret)
    }
    pub fn tls_key_ref(&self) -> Option<&SecretRef> {
        self.dependency_ref(Field::TlsKeyRef)
            .and_then(DependencyReference::as_secret)
    }
    pub fn trusted_issuer_registry_ref(&self) -> &SecretRef {
        self.dependency_ref(Field::TrustedIssuerRegistryRef)
            .and_then(DependencyReference::as_secret)
            .expect("required validated dependency")
    }
    pub fn trusted_reviewer_registry_ref(&self) -> &SecretRef {
        self.dependency_ref(Field::TrustedReviewerRegistryRef)
            .and_then(DependencyReference::as_secret)
            .expect("required validated dependency")
    }
    pub fn custody_connection_descriptor_ref(&self) -> &SecretRef {
        self.dependency_ref(Field::CustodyConnectionDescriptorRef)
            .and_then(DependencyReference::as_secret)
            .expect("required validated dependency")
    }
    pub fn op_tls_certificate_ref(&self) -> &SecretRef {
        self.dependency_ref(Field::OpTlsCertificateRef)
            .and_then(DependencyReference::as_secret)
            .expect("required validated dependency")
    }
    pub fn op_tls_key_ref(&self) -> &SecretRef {
        self.dependency_ref(Field::OpTlsKeyRef)
            .and_then(DependencyReference::as_secret)
            .expect("required validated dependency")
    }
    pub fn op_trust_bundle_ref(&self) -> &SecretRef {
        self.dependency_ref(Field::OpTrustBundleRef)
            .and_then(DependencyReference::as_secret)
            .expect("required validated dependency")
    }
    pub fn op_trust_anchors_ref(&self) -> &SecretRef {
        self.dependency_ref(Field::OpTrustAnchorsRef)
            .and_then(DependencyReference::as_secret)
            .expect("required validated dependency")
    }
    pub fn op_provider_client_ref(&self) -> &SecretRef {
        self.dependency_ref(Field::OpProviderClientRef)
            .and_then(DependencyReference::as_secret)
            .expect("required validated dependency")
    }
    pub fn op_broker_signing_key_ref(&self) -> &SecretRef {
        self.dependency_ref(Field::OpBrokerSigningKeyRef)
            .and_then(DependencyReference::as_secret)
            .expect("required validated dependency")
    }
    pub fn op_session_hash_key_ref(&self) -> &SecretRef {
        self.dependency_ref(Field::OpSessionHashKeyRef)
            .and_then(DependencyReference::as_secret)
            .expect("required validated dependency")
    }
    pub fn recovery_profile_ref(&self) -> &RecoveryRef {
        self.dependency_ref(Field::RecoveryProfileRef)
            .and_then(DependencyReference::as_recovery)
            .expect("required validated dependency")
    }
    pub fn recovery_policy_ref(&self) -> &RecoveryRef {
        self.dependency_ref(Field::RecoveryPolicyRef)
            .and_then(DependencyReference::as_recovery)
            .expect("required validated dependency")
    }
    pub fn entitlement_policy_ref(&self) -> &SecretRef {
        self.dependency_ref(Field::EntitlementPolicyRef)
            .and_then(DependencyReference::as_secret)
            .expect("required validated dependency")
    }
    pub fn session_credential_hash_key_ref(&self) -> &SecretRef {
        self.dependency_ref(Field::SessionCredentialHashKeyRef)
            .and_then(DependencyReference::as_secret)
            .expect("required validated dependency")
    }
    pub fn campaign_mapping_ref(&self) -> Option<&SecretRef> {
        self.dependency_ref(Field::CampaignMappingRef)
            .and_then(DependencyReference::as_secret)
    }
    pub fn bootstrap_telegram_policy_ref(&self) -> &SecretRef {
        self.dependency_ref(Field::BootstrapTelegramPolicyRef)
            .and_then(DependencyReference::as_secret)
            .expect("required validated dependency")
    }
}

const DEPENDENCY_FIELDS: &[Field] = &[
    Field::DatabaseRef,
    Field::TlsCertificateRef,
    Field::TlsKeyRef,
    Field::TrustedIssuerRegistryRef,
    Field::TrustedReviewerRegistryRef,
    Field::CustodyConnectionDescriptorRef,
    Field::OpTlsCertificateRef,
    Field::OpTlsKeyRef,
    Field::OpTrustBundleRef,
    Field::OpTrustAnchorsRef,
    Field::OpProviderClientRef,
    Field::OpBrokerSigningKeyRef,
    Field::OpSessionHashKeyRef,
    Field::RecoveryProfileRef,
    Field::RecoveryPolicyRef,
    Field::EntitlementPolicyRef,
    Field::SessionCredentialHashKeyRef,
    Field::CampaignMappingRef,
    Field::BootstrapTelegramPolicyRef,
];

#[cfg(test)]
mod tests;

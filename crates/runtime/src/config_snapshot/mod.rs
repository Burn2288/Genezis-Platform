//! DEV-06 immutable snapshots and ordered startup preparation.
//! No production activation authority, dependency success or READY is invented.
mod cell;
mod change;
mod lifecycle;
#[cfg(test)]
mod ordering_tests;
mod policy;
pub use cell::AuthorityPorts;
pub use change::{HotChanges, classify_changes};
pub use lifecycle::{
    ConfigSnapshot, Dependency, PortState, ReleasePort, SecretPort, SnapshotManager,
    StartupPreparation, prepare_startup, prepare_startup_postgres,
};
pub use policy::{FieldClass, field_class};
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SnapshotError {
    InvalidConfig,
    VersionNotIncreasing,
    RestartRequired,
    FixedField,
    ReleaseUnavailable,
    ReleaseInvalid,
    SecretUnavailable,
    AuthorityUnavailable,
    SnapshotUnavailable,
    StaleSnapshot,
    DependencyUnavailable,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn classification_is_exhaustive_for_frozen_schema_and_unknowns_close() {
        let schema: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../docs/d2/v2/schemas/deployment-config.schema.json"
        ))
        .unwrap();
        for field in schema["properties"].as_object().unwrap().keys() {
            assert!(field_class(field).is_some(), "{field}");
        }
        assert_eq!(field_class("arbitrary"), None);
        for field in [
            "queue_per_tenant",
            "worker_concurrency",
            "ingress_max_bytes",
            "log_level",
        ] {
            assert_eq!(field_class(field), Some(FieldClass::Hot));
        }
        assert_eq!(field_class("config_version"), Some(FieldClass::Cas));
        assert_eq!(field_class("audit_required"), Some(FieldClass::Fixed));
        assert_eq!(field_class("operations_profile"), Some(FieldClass::Fixed));
        assert_eq!(
            field_class("external_effects_enabled"),
            Some(FieldClass::Static)
        );
        assert_eq!(field_class("secrets_root"), Some(FieldClass::Static));
    }
}

impl std::fmt::Display for SnapshotError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let code = match self {
            Self::InvalidConfig => "CONFIG_INVALID",
            Self::ReleaseUnavailable | Self::ReleaseInvalid => "RELEASE_INVALID",
            Self::SecretUnavailable => "SECRET_UNAVAILABLE",
            Self::DependencyUnavailable => "NOT_READY:DEPENDENCY_UNAVAILABLE",
            _ => "CONFIG_RELOAD_REJECTED",
        };
        f.write_str(code)
    }
}
impl std::error::Error for SnapshotError {}

#[cfg(test)]
pub(crate) mod lifecycle_tests;

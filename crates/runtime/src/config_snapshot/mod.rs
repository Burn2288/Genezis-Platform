//! DEV-06 configuration snapshot policy and local atomicity foundation.
//! Effective-config/secret/startup composition awaits the owner S2/S3 seams.
mod cell;
mod policy;
pub use policy::{FieldClass, field_class};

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

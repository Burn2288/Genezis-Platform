//! Exact field policy from BUILD_RUN_CONFIG section 9. Unknown fields fail closed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FieldClass {
    Hot,
    Static,
    Fixed,
    Cas,
}
pub fn field_class(field: &str) -> Option<FieldClass> {
    match field {
        "ingress_max_bytes" | "log_level" | "queue_per_tenant" | "worker_concurrency" => {
            Some(FieldClass::Hot)
        }
        "audit_required" | "operations_profile" => Some(FieldClass::Fixed),
        "config_version" => Some(FieldClass::Cas),
        "allowed_browser_origins"
        | "assets_dir"
        | "bootstrap_telegram_policy_ref"
        | "bootstrap_telegram_policy_sha256"
        | "campaign_mapping_ref"
        | "campaign_mapping_sha256"
        | "custody_connection_descriptor_ref"
        | "database_ref"
        | "deployment_id"
        | "entitlement_policy_ref"
        | "entitlement_policy_sha256"
        | "environment"
        | "external_effects_enabled"
        | "health_bind"
        | "ingress_bind"
        | "max_attempts"
        | "migration_dir"
        | "op_bind"
        | "op_broker_signing_key_ref"
        | "op_provider_client_ref"
        | "op_public_origin"
        | "op_session_hash_key_ref"
        | "op_session_hash_key_version"
        | "op_tls_certificate_ref"
        | "op_tls_key_ref"
        | "op_trust_anchors_ref"
        | "op_trust_bundle_ref"
        | "operator_id"
        | "process_mode"
        | "provider_id"
        | "public_origin"
        | "recovery_policy_ref"
        | "recovery_profile_ref"
        | "region_id"
        | "retry_profile"
        | "retry_seconds"
        | "secrets_root"
        | "session_credential_hash_key_ref"
        | "session_credential_hash_key_version"
        | "tls_certificate_ref"
        | "tls_key_ref"
        | "trusted_issuer_registry_ref"
        | "trusted_reviewer_registry_ref"
        | "trusted_reviewer_registry_sha256"
        | "webauthn_rp_id" => Some(FieldClass::Static),
        _ => None,
    }
}

pub const CONFIG_FIELDS: &[&str] = &[
    "deployment_id",
    "region_id",
    "config_version",
    "environment",
    "process_mode",
    "database_ref",
    "secrets_root",
    "public_origin",
    "assets_dir",
    "migration_dir",
    "ingress_bind",
    "health_bind",
    "external_effects_enabled",
    "audit_required",
    "queue_per_tenant",
    "worker_concurrency",
    "ingress_max_bytes",
    "max_attempts",
    "log_level",
    "operations_profile",
    "provider_id",
    "operator_id",
    "tls_certificate_ref",
    "tls_key_ref",
    "allowed_browser_origins",
    "webauthn_rp_id",
    "trusted_issuer_registry_ref",
    "trusted_reviewer_registry_ref",
    "retry_profile",
    "retry_seconds",
    "custody_connection_descriptor_ref",
    "op_public_origin",
    "op_bind",
    "op_tls_certificate_ref",
    "op_tls_key_ref",
    "op_trust_bundle_ref",
    "op_trust_anchors_ref",
    "op_provider_client_ref",
    "op_broker_signing_key_ref",
    "op_session_hash_key_ref",
    "op_session_hash_key_version",
    "recovery_profile_ref",
    "recovery_policy_ref",
    "entitlement_policy_ref",
    "entitlement_policy_sha256",
    "trusted_reviewer_registry_sha256",
    "session_credential_hash_key_ref",
    "session_credential_hash_key_version",
    "campaign_mapping_ref",
    "campaign_mapping_sha256",
    "bootstrap_telegram_policy_ref",
    "bootstrap_telegram_policy_sha256",
];

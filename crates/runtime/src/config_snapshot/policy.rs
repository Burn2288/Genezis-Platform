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

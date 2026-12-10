//! BOOTSTRAP-TELEGRAM-V2 integration owner.
//!
//! Coordination checkpoint: context credentials below are untrusted selectors,
//! not verified context/source/identity/session authority. Actual begin/verify/
//! nomination/bind/consume must join policy/provider/receipt/current storage
//! proofs before any restricted Session or commit-bound delivery is possible.
//! No production endpoints or authority constructors are installed here yet.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BootstrapServiceError {
    InvalidContextCredential,
    EntropyUnavailable,
    InvalidRequest,
    PolicyUnavailable,
    ProviderUnavailable,
    ProviderDenied,
    ContextDenied,
    RuntimeUnavailable,
    StorageUnavailable,
}
impl BootstrapServiceError {
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::InvalidContextCredential => "BOOTSTRAP_CONTEXT_DENIED",
            Self::EntropyUnavailable => "BOOTSTRAP_ENTROPY_UNAVAILABLE",
            Self::InvalidRequest => "BOOTSTRAP_INVALID_REQUEST",
            Self::PolicyUnavailable => "BOOTSTRAP_POLICY_UNAVAILABLE",
            Self::ProviderUnavailable => "BOOTSTRAP_PROVIDER_UNAVAILABLE",
            Self::ProviderDenied => "BOOTSTRAP_PROVIDER_DENIED",
            Self::ContextDenied => "BOOTSTRAP_CONTEXT_DENIED",
            Self::RuntimeUnavailable => "BOOTSTRAP_RUNTIME_UNAVAILABLE",
            Self::StorageUnavailable => "BOOTSTRAP_STORAGE_UNAVAILABLE",
        }
    }
}

/// Private cookie material, never a trusted ContextHandle or a serde DTO.
/// Parsing only checks canonical encoding; storage must authenticate its digest
/// against current locked context state, expiry, generation and policy.
pub(crate) struct BootstrapContextCredential(String);
impl BootstrapContextCredential {
    pub(crate) fn parse(raw: &str) -> Result<Self, BootstrapServiceError> {
        if raw.len() != 43 {
            return Err(BootstrapServiceError::InvalidContextCredential);
        }
        let mut bytes = URL_SAFE_NO_PAD
            .decode(raw)
            .map_err(|_| BootstrapServiceError::InvalidContextCredential)?;
        let valid = bytes.len() == 32 && URL_SAFE_NO_PAD.encode(&bytes) == raw;
        bytes.fill(0);
        if !valid {
            return Err(BootstrapServiceError::InvalidContextCredential);
        }
        Ok(Self(raw.to_owned()))
    }
    pub(crate) fn digest_hex(&self) -> String {
        digest_hex(self.0.as_bytes())
    }
    // Only the identity integration owner may stage cookie output; browser
    // delivery still requires the actual matching storage/session commit.
    pub(super) fn raw(&self) -> &str {
        &self.0
    }
}
impl Drop for BootstrapContextCredential {
    fn drop(&mut self) {
        let mut bytes = std::mem::take(&mut self.0).into_bytes();
        bytes.fill(0);
    }
}

/// Fresh private begin material. Generating it grants no authority; the context
/// must first be durably created and its matching commit confirmed.
pub(crate) struct BootstrapBeginSecrets {
    cookie: BootstrapContextCredential,
    nonce: String,
    csrf: String,
}
impl BootstrapBeginSecrets {
    pub(crate) fn generate() -> Result<Self, BootstrapServiceError> {
        fn random() -> Result<String, BootstrapServiceError> {
            let mut bytes = [0u8; 32];
            getrandom::getrandom(&mut bytes)
                .map_err(|_| BootstrapServiceError::EntropyUnavailable)?;
            let encoded = URL_SAFE_NO_PAD.encode(bytes);
            bytes.fill(0);
            Ok(encoded)
        }
        Ok(Self {
            cookie: BootstrapContextCredential::parse(&random()?)?,
            nonce: random()?,
            csrf: random()?,
        })
    }
    pub(crate) fn cookie_digest_hex(&self) -> String {
        self.cookie.digest_hex()
    }
    pub(crate) fn nonce_digest_hex(&self) -> String {
        digest_hex(self.nonce.as_bytes())
    }
    pub(crate) fn csrf_digest_hex(&self) -> String {
        digest_hex(self.csrf.as_bytes())
    }
    pub(super) fn cookie(&self) -> &str {
        self.cookie.raw()
    }
    pub(super) fn nonce(&self) -> &str {
        &self.nonce
    }
    pub(super) fn csrf(&self) -> &str {
        &self.csrf
    }
}
impl Drop for BootstrapBeginSecrets {
    fn drop(&mut self) {
        for value in [&mut self.nonce, &mut self.csrf] {
            let mut bytes = std::mem::take(value).into_bytes();
            bytes.fill(0);
        }
    }
}
fn digest_hex(value: &[u8]) -> String {
    Sha256::digest(value)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

// Closed public wire metadata; none of these request types is a trusted source.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BootstrapBeginRequest {
    pub(crate) request_id: String,
    pub(crate) bootstrap_audience: String,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BootstrapVerifyRequest {
    pub(crate) request_id: String,
    pub(crate) pre_session_context_ref: String,
    pub(crate) id_token: String,
}
impl Drop for BootstrapVerifyRequest {
    fn drop(&mut self) {
        let mut bytes = std::mem::take(&mut self.id_token).into_bytes();
        bytes.fill(0);
    }
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BootstrapBindRequest {
    pub(crate) request_id: String,
    pub(crate) pre_session_context_ref: String,
    pub(crate) candidate_receipt_id: String,
    pub(crate) nomination_receipt_id: String,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BootstrapStatusRequest {
    pub(crate) request_id: String,
    pub(crate) pre_session_context_ref: String,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BootstrapNominationIssueRequest {
    pub(crate) candidate_receipt_id: String,
    pub(crate) expected_admission_version: u64,
}
fn wire<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, BootstrapServiceError> {
    if bytes.is_empty() || bytes.len() > 20 * 1024 {
        return Err(BootstrapServiceError::InvalidRequest);
    }
    serde_json::from_slice(bytes).map_err(|_| BootstrapServiceError::InvalidRequest)
}
fn bounded_ids(values: &[&str]) -> Result<(), BootstrapServiceError> {
    if values
        .iter()
        .any(|value| value.is_empty() || value.chars().count() > 128)
    {
        return Err(BootstrapServiceError::InvalidRequest);
    }
    Ok(())
}
pub(crate) fn parse_begin_request(
    bytes: &[u8],
) -> Result<BootstrapBeginRequest, BootstrapServiceError> {
    let value: BootstrapBeginRequest = wire(bytes)?;
    bounded_ids(&[&value.request_id, &value.bootstrap_audience])?;
    Ok(value)
}
pub(crate) fn parse_verify_request(
    bytes: &[u8],
) -> Result<BootstrapVerifyRequest, BootstrapServiceError> {
    let value: BootstrapVerifyRequest = wire(bytes)?;
    bounded_ids(&[&value.request_id, &value.pre_session_context_ref])?;
    let parts: Vec<_> = value.id_token.split('.').collect();
    if value.id_token.len() < 32
        || value.id_token.len() > 16384
        || parts.len() != 3
        || parts.iter().any(|part| {
            part.is_empty()
                || !part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        })
    {
        return Err(BootstrapServiceError::InvalidRequest);
    }
    Ok(value)
}
pub(crate) fn parse_bind_request(
    bytes: &[u8],
) -> Result<BootstrapBindRequest, BootstrapServiceError> {
    let value: BootstrapBindRequest = wire(bytes)?;
    bounded_ids(&[
        &value.request_id,
        &value.pre_session_context_ref,
        &value.candidate_receipt_id,
        &value.nomination_receipt_id,
    ])?;
    Ok(value)
}
pub(crate) fn parse_status_request(
    bytes: &[u8],
) -> Result<BootstrapStatusRequest, BootstrapServiceError> {
    let value: BootstrapStatusRequest = wire(bytes)?;
    bounded_ids(&[&value.request_id, &value.pre_session_context_ref])?;
    Ok(value)
}
pub(crate) fn parse_nomination_issue_request(
    bytes: &[u8],
) -> Result<BootstrapNominationIssueRequest, BootstrapServiceError> {
    let value: BootstrapNominationIssueRequest = wire(bytes)?;
    bounded_ids(&[&value.candidate_receipt_id])?;
    if !(1..=9_007_199_254_740_991).contains(&value.expected_admission_version) {
        return Err(BootstrapServiceError::InvalidRequest);
    }
    Ok(value)
}

/// The verified provider output is deliberately separate from a persistent
/// context/receipt seal. Only the storage/receipt join may advance it further.
pub(crate) struct BootstrapVerifiedAttempt {
    policy: super::bootstrap_policy::BootstrapPolicy,
    assertion: super::bootstrap_provider::VerifiedProviderAssertion,
}
impl BootstrapVerifiedAttempt {
    pub(crate) fn policy(&self) -> &super::bootstrap_policy::BootstrapPolicy {
        &self.policy
    }
    pub(crate) fn assertion(&self) -> &super::bootstrap_provider::VerifiedProviderAssertion {
        &self.assertion
    }
}

/// Fixed server configuration and a shared current JWKS cache. This object
/// never accepts a caller-selected issuer, JWKS endpoint, key or trust registry.
pub(crate) struct BootstrapRuntime {
    secrets_dir: std::path::PathBuf,
    policy_ref: String,
    policy_digest: String,
    issuer_ref: String,
    reviewer_digest: String,
    deployment: String,
    origin: String,
    provider: std::sync::Mutex<super::bootstrap_provider::BootstrapProvider>,
    attempts: std::sync::Mutex<
        std::collections::BTreeMap<String, std::sync::Arc<BootstrapVerifiedAttempt>>,
    >,
}
impl BootstrapRuntime {
    pub(crate) fn from_static(
        config: &crate::config::StaticConfig,
        secrets_dir: &std::path::Path,
    ) -> Result<Option<Self>, BootstrapServiceError> {
        let text = |name| config.value(name).and_then(serde_json::Value::as_str);
        let Some(policy_ref) = text("bootstrap_telegram_policy_ref") else {
            return Ok(None);
        };
        let required = |name| {
            text(name)
                .map(str::to_owned)
                .ok_or(BootstrapServiceError::PolicyUnavailable)
        };
        // Isolated provider configuration is process-owned, never HTTP/query.
        let endpoint = std::env::var_os("GENEZIS_ISOLATED_BOOTSTRAP_JWKS_URL");
        let ca = std::env::var_os("GENEZIS_ISOLATED_BOOTSTRAP_CA_CERT");
        let provider = match (endpoint, ca) {
            (None, None) => super::bootstrap_provider::BootstrapProvider::new(),
            (Some(endpoint), Some(ca)) if matches!(config.environment(), "pilot" | "synthetic") => {
                let endpoint = endpoint
                    .to_str()
                    .ok_or(BootstrapServiceError::PolicyUnavailable)?;
                let metadata = std::fs::symlink_metadata(&ca)
                    .map_err(|_| BootstrapServiceError::PolicyUnavailable)?;
                if !metadata.file_type().is_file() || metadata.len() > 65536 {
                    return Err(BootstrapServiceError::PolicyUnavailable);
                }
                let ca = std::fs::read(ca).map_err(|_| BootstrapServiceError::PolicyUnavailable)?;
                // The provider validates literal-loopback HTTPS and verifies TLS.
                super::bootstrap_provider::BootstrapProvider::isolated_tls(endpoint, &ca)
            }
            _ => return Err(BootstrapServiceError::PolicyUnavailable),
        }
        .map_err(|_| BootstrapServiceError::PolicyUnavailable)?;
        Ok(Some(Self {
            secrets_dir: secrets_dir.to_owned(),
            policy_ref: policy_ref.to_owned(),
            policy_digest: required("bootstrap_telegram_policy_sha256")?,
            issuer_ref: required("trusted_issuer_registry_ref")?,
            reviewer_digest: required("trusted_reviewer_registry_sha256")?,
            deployment: required("deployment_id")?,
            origin: required("public_origin")?,
            provider: std::sync::Mutex::new(provider),
            attempts: std::sync::Mutex::new(std::collections::BTreeMap::new()),
        }))
    }

    pub(crate) fn current_policy(
        &self,
        now: i64,
    ) -> Result<super::bootstrap_policy::BootstrapPolicy, BootstrapServiceError> {
        use super::bootstrap_policy::{
            BootstrapPolicy, BootstrapPolicyRefs, canonical_digest, strict_json,
        };
        use crate::secret_resolver::{SecretRef, SecretResolver};
        let epoch: genezis_contracts::PositiveInteger = "1"
            .parse()
            .map_err(|_| BootstrapServiceError::PolicyUnavailable)?;
        let mut resolver = SecretResolver::open(&self.secrets_dir, epoch.clone())
            .map_err(|_| BootstrapServiceError::PolicyUnavailable)?;
        let reference = SecretRef::parse(&self.policy_ref)
            .map_err(|_| BootstrapServiceError::PolicyUnavailable)?;
        let raw = resolver
            .resolve(&reference, &epoch)
            .map_err(|_| BootstrapServiceError::PolicyUnavailable)?;
        // Audience is selected only from the config-pinned policy, not from an
        // unverified request. The strict loader repeats all closed-policy checks.
        let audience = raw.expose(|bytes| {
            let document: serde_json::Value = strict_json(bytes.as_bytes(), 65536)
                .map_err(|_| BootstrapServiceError::PolicyUnavailable)?;
            if canonical_digest(&document).map_err(|_| BootstrapServiceError::PolicyUnavailable)?
                != self.policy_digest
            {
                return Err(BootstrapServiceError::PolicyUnavailable);
            }
            if document
                .get("trusted_issuer_registry_ref")
                .and_then(serde_json::Value::as_str)
                != Some(self.issuer_ref.as_str())
            {
                return Err(BootstrapServiceError::PolicyUnavailable);
            }
            document
                .get("bootstrap_audience")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
                .ok_or(BootstrapServiceError::PolicyUnavailable)
        })?;
        // StaticConfig pins the immutable issuer registry by protected versioned
        // ref (there is no issuer-digest config field in the closed schema).
        let issuer_ref = SecretRef::parse(&self.issuer_ref)
            .map_err(|_| BootstrapServiceError::PolicyUnavailable)?;
        let issuer = resolver
            .resolve(&issuer_ref, &epoch)
            .map_err(|_| BootstrapServiceError::PolicyUnavailable)?;
        let issuer_digest = issuer.expose(|bytes| {
            let document: serde_json::Value = strict_json(bytes.as_bytes(), 1024 * 1024)
                .map_err(|_| BootstrapServiceError::PolicyUnavailable)?;
            canonical_digest(&document).map_err(|_| BootstrapServiceError::PolicyUnavailable)
        })?;
        BootstrapPolicy::load(
            &mut resolver,
            &epoch,
            &BootstrapPolicyRefs {
                policy_ref: self.policy_ref.clone(),
                policy_sha256: self.policy_digest.clone(),
                issuer_registry_sha256: issuer_digest,
                reviewer_registry_sha256: self.reviewer_digest.clone(),
                deployment_id: self.deployment.clone(),
                bootstrap_audience: audience,
                origin: self.origin.clone(),
            },
            now,
        )
        .map_err(|_| BootstrapServiceError::PolicyUnavailable)
    }

    /// Run before opening a SQL UOW. JWKS refresh and RSA verification may do
    /// network I/O; no raw JWT is retained in this result or written to storage.
    pub(crate) fn verify_outside_uow(
        &self,
        nonce: &str,
        jwt: &str,
        now: i64,
    ) -> Result<BootstrapVerifiedAttempt, BootstrapServiceError> {
        let policy = self.current_policy(now)?;
        let assertion = self
            .provider
            .lock()
            .map_err(|_| BootstrapServiceError::ProviderUnavailable)?
            .verify(&policy, nonce, jwt, now)
            .map_err(|_| BootstrapServiceError::ProviderDenied)?;
        Ok(BootstrapVerifiedAttempt { policy, assertion })
    }

    /// Repeat current pinned policy and current provider-key checks outside SQL,
    /// then join the result to fresh primary locked context/admission rows.
    pub(crate) fn revalidate_outside_uow(
        &self,
        attempt: &BootstrapVerifiedAttempt,
        now: i64,
    ) -> Result<(), BootstrapServiceError> {
        let current = self.current_policy(now)?;
        attempt
            .policy
            .ensure_current(&current, now)
            .map_err(|_| BootstrapServiceError::PolicyUnavailable)?;
        self.provider
            .lock()
            .map_err(|_| BootstrapServiceError::ProviderUnavailable)?
            .revalidate(&current, &attempt.assertion, now)
            .map_err(|_| BootstrapServiceError::ProviderDenied)
    }
}

#[cfg(test)]
mod integration_input_tests {
    use super::*;

    #[test]
    fn closed_requests_reject_authority_fields_and_ambiguous_contexts() {
        assert!(
            parse_begin_request(br#"{"request_id":"r","bootstrap_audience":"bootstrap"}"#).is_ok()
        );
        assert!(
            parse_begin_request(
                br#"{"request_id":"r","bootstrap_audience":"bootstrap","verified":true}"#
            )
            .is_err()
        );
        assert!(parse_status_request(br#"{"request_id":"r","pre_session_context_ref":"a","pre_session_context_ref":"b"}"#).is_err());
        assert!(
            parse_nomination_issue_request(
                br#"{"candidate_receipt_id":"candidate","expected_admission_version":0}"#
            )
            .is_err()
        );
        assert!(
            parse_verify_request(
                br#"{"request_id":"r","pre_session_context_ref":"context","id_token":"not-a-jwt"}"#
            )
            .is_err()
        );
        assert!(BootstrapContextCredential::parse("caller-context-reference").is_err());
        let material = BootstrapBeginSecrets::generate().unwrap();
        assert!(BootstrapContextCredential::parse(material.cookie()).is_ok());
        assert_ne!(material.cookie_digest_hex(), material.csrf_digest_hex());
        assert_ne!(material.cookie_digest_hex(), material.nonce_digest_hex());
    }
}

/// Authenticated context/current-runtime capability. Only the producer below
/// constructs it after live server, cookie/CSRF/Origin and locked-primary checks.
/// It is not serde/Clone/Debug and never carries an HTTP-selected ready flag.
pub(crate) struct AuthenticatedBootstrapContext {
    binding: super::store::UowBinding,
    context: super::bootstrap_storage::ContextRow,
    policy_fingerprint: String,
    head: crate::core_ops::authority_port::BootstrapExternalHead,
    runtime: std::sync::Arc<BootstrapRuntime>,
    readiness: std::sync::Arc<crate::core_ops::http_server::LiveReadinessState>,
}
impl AuthenticatedBootstrapContext {
    pub(crate) fn context_id(&self) -> &str {
        &self.context.id
    }
    pub(crate) fn context_version(&self) -> i64 {
        self.context.version
    }
    pub(crate) fn auth_generation(&self) -> i64 {
        self.context.auth_generation
    }
    pub(crate) fn deployment_id(&self) -> &str {
        &self.context.deployment_id
    }
    pub(crate) fn policy_fingerprint(&self) -> &str {
        &self.policy_fingerprint
    }
    pub(crate) fn expires_at(&self) -> chrono::DateTime<chrono::Utc> {
        self.context.expires_at
    }

    /// Repeat at each receipt/source boundary. A previously authenticated
    /// selector cannot authorize a different context, transaction or generation.
    pub(crate) fn ensure_current(
        &self,
        uow: &super::store::IdentityUnitOfWork,
        clock: &super::store::DbUtc,
        context: &super::bootstrap_storage::Locked<super::bootstrap_storage::ContextRow>,
        policy: &super::bootstrap_policy::BootstrapPolicy,
    ) -> Result<(), BootstrapServiceError> {
        self.ensure_snapshot_current(uow, clock, context, policy, false)
    }
    fn ensure_snapshot_current(
        &self,
        uow: &super::store::IdentityUnitOfWork,
        clock: &super::store::DbUtc,
        context: &super::bootstrap_storage::Locked<super::bootstrap_storage::ContextRow>,
        policy: &super::bootstrap_policy::BootstrapPolicy,
        read_only: bool,
    ) -> Result<(), BootstrapServiceError> {
        if !uow.matches_binding(&self.binding)
            || !context.matches(uow)
            || !uow.matches_binding(clock.binding())
            || context.row() != &self.context
            || self.policy_fingerprint != policy.fingerprint()
        {
            return Err(BootstrapServiceError::ContextDenied);
        }
        self.runtime.check_context_policy_for_status(
            context.row(),
            policy,
            clock.value().timestamp(),
            read_only,
        )?;
        let current = self.runtime.current_policy(clock.value().timestamp())?;
        policy
            .ensure_current(&current, clock.value().timestamp())
            .map_err(|_| BootstrapServiceError::PolicyUnavailable)?;
        let head = self.runtime.current_runtime_head(&self.readiness)?;
        if head.fingerprint() != self.head.fingerprint()
            || head.version() != self.head.version()
            || head.auth_generation() != self.head.auth_generation()
            || head.auth_generation() != self.context.auth_generation as u64
        {
            return Err(BootstrapServiceError::ContextDenied);
        }
        Ok(())
    }
}
/// Read-only authentication capability. Deliberately no Deref or conversion to
/// AuthenticatedBootstrapContext: consumed status cannot authorize a new source.
pub(crate) struct AuthenticatedBootstrapStatus(AuthenticatedBootstrapContext);
impl AuthenticatedBootstrapStatus {
    pub(crate) fn ensure_current(
        &self,
        uow: &super::store::IdentityUnitOfWork,
        clock: &super::store::DbUtc,
        context: &super::bootstrap_storage::Locked<super::bootstrap_storage::ContextRow>,
        policy: &super::bootstrap_policy::BootstrapPolicy,
    ) -> Result<(), BootstrapServiceError> {
        self.0
            .ensure_snapshot_current(uow, clock, context, policy, true)
    }
}
impl BootstrapRuntime {
    fn current_runtime_head(
        &self,
        readiness: &crate::core_ops::http_server::LiveReadinessState,
    ) -> Result<crate::core_ops::authority_port::BootstrapExternalHead, BootstrapServiceError> {
        use crate::core_ops::readiness::{AdmissionSurface, evaluate_readiness};
        // Do not accept the raw default Genesis snapshot or a bool supplied by
        // HTTP. Require the existing verified recovery reader AND live DB probe.
        if readiness.expected_deployment_id.as_deref() != Some(self.deployment.as_str())
            || readiness.recovery_state_path.is_none()
            || readiness.recovery_trust_path.is_none()
            || readiness.live_db_probe.is_none()
        {
            return Err(BootstrapServiceError::RuntimeUnavailable);
        }
        let inputs = readiness.current_inputs();
        if !inputs.recovery.privacy_and_unknown_barriers_clear
            || !evaluate_readiness(&inputs, AdmissionSurface::BootstrapAdmission).ready
        {
            return Err(BootstrapServiceError::RuntimeUnavailable);
        }
        let path = readiness
            .op_authority_store_path
            .as_deref()
            .ok_or(BootstrapServiceError::RuntimeUnavailable)?;
        let head =
            crate::core_ops::authority_port::read_current_bootstrap_head(path, &self.deployment)
                .map_err(|_| BootstrapServiceError::RuntimeUnavailable)?;
        if head.deployment_id() != self.deployment {
            return Err(BootstrapServiceError::RuntimeUnavailable);
        }
        Ok(head)
    }

    fn check_context_policy(
        &self,
        context: &super::bootstrap_storage::ContextRow,
        policy: &super::bootstrap_policy::BootstrapPolicy,
        now: i64,
    ) -> Result<(), BootstrapServiceError> {
        self.check_context_policy_for_status(context, policy, now, false)
    }
    fn check_context_policy_for_status(
        &self,
        context: &super::bootstrap_storage::ContextRow,
        policy: &super::bootstrap_policy::BootstrapPolicy,
        now: i64,
        read_only: bool,
    ) -> Result<(), BootstrapServiceError> {
        use super::bootstrap_storage::ContextState;
        let p = policy.document();
        policy
            .ensure_valid_at(now)
            .map_err(|_| BootstrapServiceError::PolicyUnavailable)?;
        if !context.valid()
            || now < context.created_at.timestamp()
            || now >= context.expires_at.timestamp()
            || !matches!(
                context.state,
                ContextState::Issued | ContextState::Verified | ContextState::Bound
            ) && !(read_only && context.state == ContextState::Consumed)
            || (context.consume_receipt_id.is_some() && !read_only)
            || context.deployment_id != self.deployment
            || p.deployment_id != self.deployment
            || context.bootstrap_audience != p.bootstrap_audience
            || context.client_id != p.client_id
            || context.identity_bot_id != p.identity_bot_id
            || context.policy_version as u64 != p.version
            || context.policy_sha256 != policy.policy_sha256()
            || context.trust_registry_version as u64 != policy.issuer_registry_version()
            || context.mac_key_version as u64 != p.mac_key_version
        {
            return Err(BootstrapServiceError::ContextDenied);
        }
        Ok(())
    }

    /// Actual producer of S1's authenticated context capability. The context is
    /// minted only by primary storage locks; raw selectors/rows are insufficient.
    pub(crate) fn authenticate_context(
        self: &std::sync::Arc<Self>,
        uow: &mut super::store::IdentityUnitOfWork,
        clock: &super::store::DbUtc,
        context: &super::bootstrap_storage::Locked<super::bootstrap_storage::ContextRow>,
        policy: &super::bootstrap_policy::BootstrapPolicy,
        readiness: std::sync::Arc<crate::core_ops::http_server::LiveReadinessState>,
        raw_cookie: &str,
        raw_csrf: &str,
        origin: &str,
    ) -> Result<AuthenticatedBootstrapContext, BootstrapServiceError> {
        self.authenticate_context_checked(
            uow, clock, context, policy, readiness, raw_cookie, raw_csrf, origin, false,
        )
    }
    pub(crate) fn authenticate_status_context(
        self: &std::sync::Arc<Self>,
        uow: &mut super::store::IdentityUnitOfWork,
        clock: &super::store::DbUtc,
        context: &super::bootstrap_storage::Locked<super::bootstrap_storage::ContextRow>,
        policy: &super::bootstrap_policy::BootstrapPolicy,
        readiness: std::sync::Arc<crate::core_ops::http_server::LiveReadinessState>,
        raw_cookie: &str,
        raw_csrf: &str,
        origin: &str,
    ) -> Result<AuthenticatedBootstrapStatus, BootstrapServiceError> {
        self.authenticate_context_checked(
            uow, clock, context, policy, readiness, raw_cookie, raw_csrf, origin, true,
        )
        .map(AuthenticatedBootstrapStatus)
    }
    fn authenticate_context_checked(
        self: &std::sync::Arc<Self>,
        uow: &mut super::store::IdentityUnitOfWork,
        clock: &super::store::DbUtc,
        context: &super::bootstrap_storage::Locked<super::bootstrap_storage::ContextRow>,
        policy: &super::bootstrap_policy::BootstrapPolicy,
        readiness: std::sync::Arc<crate::core_ops::http_server::LiveReadinessState>,
        raw_cookie: &str,
        raw_csrf: &str,
        origin: &str,
        read_only: bool,
    ) -> Result<AuthenticatedBootstrapContext, BootstrapServiceError> {
        use hmac::{Hmac, Mac};
        let result = (|| {
            if !context.matches(uow) || !uow.matches_binding(clock.binding()) {
                return Err(BootstrapServiceError::ContextDenied);
            }
            let row = context.row();
            self.check_context_policy_for_status(
                row,
                policy,
                clock.value().timestamp(),
                read_only,
            )?;
            let current = self.current_policy(clock.value().timestamp())?;
            policy
                .ensure_current(&current, clock.value().timestamp())
                .map_err(|_| BootstrapServiceError::PolicyUnavailable)?;
            let head = self.current_runtime_head(&readiness)?;
            if head.auth_generation() != row.auth_generation as u64 {
                return Err(BootstrapServiceError::ContextDenied);
            }
            let incoming =
                url::Url::parse(origin).map_err(|_| BootstrapServiceError::ContextDenied)?;
            let expected = url::Url::parse(&policy.document().origin)
                .map_err(|_| BootstrapServiceError::ContextDenied)?;
            if incoming.scheme() != "https"
                || !incoming.username().is_empty()
                || incoming.password().is_some()
                || incoming.query().is_some()
                || incoming.fragment().is_some()
                || incoming.path() != "/"
                || origin != incoming.origin().ascii_serialization()
                || incoming.origin() != expected.origin()
            {
                return Err(BootstrapServiceError::ContextDenied);
            }
            let cookie = BootstrapContextCredential::parse(raw_cookie)?;
            let csrf = BootstrapContextCredential::parse(raw_csrf)?;
            // Constant-time authenticated comparison through the existing HMAC
            // primitive; the policy MAC key never enters a public result.
            let checked = policy
                .with_mac_key(|key| {
                    let mut actual = Hmac::<Sha256>::new_from_slice(key)
                        .map_err(|_| BootstrapServiceError::ContextDenied)?;
                    actual.update(b"BOOTSTRAP_CONTEXT_AUTH_V1\0");
                    actual.update(cookie.digest_hex().as_bytes());
                    actual.update(csrf.digest_hex().as_bytes());
                    let tag = actual.finalize().into_bytes();
                    let mut expected = Hmac::<Sha256>::new_from_slice(key)
                        .map_err(|_| BootstrapServiceError::ContextDenied)?;
                    expected.update(b"BOOTSTRAP_CONTEXT_AUTH_V1\0");
                    expected.update(row.initiator_hash.as_bytes());
                    expected.update(row.csrf_hash.as_bytes());
                    expected
                        .verify_slice(&tag)
                        .map_err(|_| BootstrapServiceError::ContextDenied)
                })
                .map_err(|_| BootstrapServiceError::PolicyUnavailable)?;
            checked?;
            Ok(AuthenticatedBootstrapContext {
                binding: uow.binding(),
                context: row.clone(),
                policy_fingerprint: policy.fingerprint().to_owned(),
                head,
                runtime: self.clone(),
                readiness,
            })
        })();
        if result.is_err() {
            uow.fail(crate::postgres::unit_of_work::TransactionErrorKind::AuthorityUnavailable);
        }
        result
    }
}

/// Private pending begin delivery; no cookie/nonce/CSRF output exists until the
/// actual audited primary-UOW source completion commits and confirms its binding.
pub(crate) struct PendingBootstrapBegin {
    runtime: std::sync::Arc<BootstrapRuntime>,
    readiness: std::sync::Arc<crate::core_ops::http_server::LiveReadinessState>,
    policy: super::bootstrap_policy::BootstrapPolicy,
    context: super::bootstrap_storage::Locked<super::bootstrap_storage::ContextRow>,
    completion: super::bootstrap_storage::SourceCompletion,
    secrets: BootstrapBeginSecrets,
    request_id: String,
    head_fingerprint: String,
}
pub(crate) struct BootstrapBeginDelivery {
    pub(crate) body: serde_json::Value,
    pub(crate) cookie: String,
}
impl PendingBootstrapBegin {
    pub(crate) async fn commit(
        self,
        mut uow: super::store::IdentityUnitOfWork,
    ) -> Result<BootstrapBeginDelivery, BootstrapServiceError> {
        let clock = uow
            .db_utc()
            .await
            .map_err(|_| BootstrapServiceError::StorageUnavailable)?;
        if !self.context.matches(&uow) {
            return Err(BootstrapServiceError::ContextDenied);
        }
        self.runtime.check_context_policy(
            self.context.row(),
            &self.policy,
            clock.value().timestamp(),
        )?;
        let current = self.runtime.current_policy(clock.value().timestamp())?;
        self.policy
            .ensure_current(&current, clock.value().timestamp())
            .map_err(|_| BootstrapServiceError::PolicyUnavailable)?;
        let head = self.runtime.current_runtime_head(&self.readiness)?;
        if head.fingerprint() != self.head_fingerprint
            || head.auth_generation() != self.context.row().auth_generation as u64
        {
            return Err(BootstrapServiceError::ContextDenied);
        }
        let commit = uow
            .commit_bootstrap_source(&self.completion)
            .await
            .map_err(|_| BootstrapServiceError::StorageUnavailable)?;
        let confirmed = self
            .completion
            .confirm(&commit)
            .map_err(|_| BootstrapServiceError::StorageUnavailable)?;
        if confirmed.context_id != self.context.row().id
            || confirmed.context_version != self.context.row().version
        {
            return Err(BootstrapServiceError::StorageUnavailable);
        }
        Ok(BootstrapBeginDelivery {
            body: serde_json::json!({"request_id": self.request_id,
                "pre_session_context_ref": self.context.row().id,
                "client_id": self.policy.document().client_id,
                "nonce": self.secrets.nonce(), "csrf_token": self.secrets.csrf(),
                "expires_at": self.context.row().expires_at.to_rfc3339_opts(chrono::SecondsFormat::Micros, true)}),
            cookie: format!(
                "__Host-genezis_bootstrap_context={}; Path=/; HttpOnly; Secure; SameSite=Strict; Max-Age=300",
                self.secrets.cookie()
            ),
        })
    }
}
impl BootstrapRuntime {
    pub(crate) async fn begin(
        self: &std::sync::Arc<Self>,
        uow: &mut super::store::IdentityUnitOfWork,
        readiness: std::sync::Arc<crate::core_ops::http_server::LiveReadinessState>,
        request: BootstrapBeginRequest,
        origin: &str,
        existing_cookie: Option<&str>,
    ) -> Result<PendingBootstrapBegin, BootstrapServiceError> {
        use super::bootstrap_storage::{self as storage, ContextRow, ContextState};
        let clock = uow
            .db_utc()
            .await
            .map_err(|_| BootstrapServiceError::StorageUnavailable)?;
        let policy = self.current_policy(clock.value().timestamp())?;
        let p = policy.document();
        let incoming = url::Url::parse(origin).map_err(|_| BootstrapServiceError::ContextDenied)?;
        let expected =
            url::Url::parse(&p.origin).map_err(|_| BootstrapServiceError::ContextDenied)?;
        if request.bootstrap_audience != p.bootstrap_audience
            || incoming.scheme() != "https"
            || origin != incoming.origin().ascii_serialization()
            || incoming.origin() != expected.origin()
        {
            return Err(BootstrapServiceError::ContextDenied);
        }
        let head = self.current_runtime_head(&readiness)?;
        let gate = storage::require_schema(uow, &clock)
            .await
            .map_err(|_| BootstrapServiceError::StorageUnavailable)?;
        let mut secrets = BootstrapBeginSecrets::generate()?;
        if let Some(raw) = existing_cookie {
            secrets.cookie = BootstrapContextCredential::parse(raw)?;
        }
        let id = crate::identity::principal::IdentityId::generate()
            .map_err(|_| BootstrapServiceError::EntropyUnavailable)?;
        let policy_end = super::bootstrap_policy::utc(&p.expires_at)
            .map_err(|_| BootstrapServiceError::PolicyUnavailable)?;
        let issuer_end = super::bootstrap_policy::utc(
            &policy
                .signing_issuer(false, clock.value().timestamp())
                .map_err(|_| BootstrapServiceError::PolicyUnavailable)?
                .expires_at,
        )
        .map_err(|_| BootstrapServiceError::PolicyUnavailable)?;
        let nomination_end = super::bootstrap_policy::utc(
            &policy
                .signing_issuer(true, clock.value().timestamp())
                .map_err(|_| BootstrapServiceError::PolicyUnavailable)?
                .expires_at,
        )
        .map_err(|_| BootstrapServiceError::PolicyUnavailable)?;
        let expires_at = chrono::DateTime::from_timestamp(
            (clock.value().timestamp() + 300)
                .min(policy_end)
                .min(issuer_end)
                .min(nomination_end),
            0,
        )
        .ok_or(BootstrapServiceError::PolicyUnavailable)?;
        let row = ContextRow {
            id: id.as_str().to_owned(),
            version: 1,
            created_at: clock.value(),
            updated_at: clock.value(),
            deployment_id: self.deployment.clone(),
            state: ContextState::Issued,
            bootstrap_audience: p.bootstrap_audience.clone(),
            client_id: p.client_id.clone(),
            identity_bot_id: p.identity_bot_id.clone(),
            policy_version: i64::try_from(p.version)
                .map_err(|_| BootstrapServiceError::PolicyUnavailable)?,
            policy_sha256: policy.policy_sha256().to_owned(),
            trust_registry_version: i64::try_from(policy.issuer_registry_version())
                .map_err(|_| BootstrapServiceError::PolicyUnavailable)?,
            nonce_hash: secrets.nonce_digest_hex(),
            initiator_hash: secrets.cookie_digest_hex(),
            csrf_hash: secrets.csrf_digest_hex(),
            mac_key_version: i64::try_from(p.mac_key_version)
                .map_err(|_| BootstrapServiceError::PolicyUnavailable)?,
            expires_at,
            admission_id: None,
            candidate_receipt_id: None,
            final_receipt_id: None,
            consume_receipt_id: None,
            auth_generation: head.auth_generation() as i64,
        };
        let (context, completion) = storage::begin_context(uow, &gate, &clock, row)
            .await
            .map_err(|_| BootstrapServiceError::StorageUnavailable)?;
        Ok(PendingBootstrapBegin {
            runtime: self.clone(),
            readiness,
            policy,
            context,
            completion,
            secrets,
            request_id: request.request_id,
            head_fingerprint: head.fingerprint().to_owned(),
        })
    }
}

/// Current external/runtime policy fence for later Session authentication.
/// Unlike admission, a consumed lineage does not inherit the short nomination TTL.
pub(crate) struct BootstrapSessionAuthority {
    policy: super::bootstrap_policy::BootstrapPolicy,
    head: crate::core_ops::authority_port::BootstrapExternalHead,
    runtime: std::sync::Arc<BootstrapRuntime>,
    readiness: std::sync::Arc<crate::core_ops::http_server::LiveReadinessState>,
}
impl BootstrapSessionAuthority {
    pub(crate) fn policy(&self) -> &super::bootstrap_policy::BootstrapPolicy {
        &self.policy
    }
    pub(crate) fn auth_generation(&self) -> i64 {
        self.head.auth_generation() as i64
    }
    pub(crate) fn ensure_current(&self, now: i64) -> Result<(), BootstrapServiceError> {
        let current = self.runtime.current_policy(now)?;
        self.policy
            .ensure_current(&current, now)
            .map_err(|_| BootstrapServiceError::PolicyUnavailable)?;
        if self
            .runtime
            .current_runtime_head(&self.readiness)?
            .fingerprint()
            != self.head.fingerprint()
        {
            return Err(BootstrapServiceError::ContextDenied);
        }
        Ok(())
    }
}
impl BootstrapRuntime {
    pub(crate) fn current_session_authority(
        self: &std::sync::Arc<Self>,
        readiness: std::sync::Arc<crate::core_ops::http_server::LiveReadinessState>,
        now: i64,
    ) -> Result<BootstrapSessionAuthority, BootstrapServiceError> {
        Ok(BootstrapSessionAuthority {
            policy: self.current_policy(now)?,
            head: self.current_runtime_head(&readiness)?,
            runtime: self.clone(),
            readiness,
        })
    }
}

pub(crate) struct BootstrapVerificationPreflight {
    context_id: String,
    version: i64,
    nonce_hash: String,
    policy_fingerprint: String,
}
enum BootstrapProtocolCompletion {
    Mutation(
        AuthenticatedBootstrapContext,
        super::bootstrap_storage::SourceCompletion,
    ),
    Status(AuthenticatedBootstrapStatus),
}
pub(crate) struct PendingBootstrapProtocol {
    runtime: std::sync::Arc<BootstrapRuntime>,
    policy: super::bootstrap_policy::BootstrapPolicy,
    context: super::bootstrap_storage::Locked<super::bootstrap_storage::ContextRow>,
    completion: BootstrapProtocolCompletion,
    attempt: std::sync::Arc<BootstrapVerifiedAttempt>,
    body: serde_json::Value,
}
impl PendingBootstrapProtocol {
    pub(crate) async fn commit(
        self,
        mut uow: super::store::IdentityUnitOfWork,
    ) -> Result<serde_json::Value, BootstrapServiceError> {
        let clock = uow
            .db_utc()
            .await
            .map_err(|_| BootstrapServiceError::StorageUnavailable)?;
        match self.completion {
            BootstrapProtocolCompletion::Mutation(authenticated, completion) => {
                authenticated.ensure_current(&uow, &clock, &self.context, &self.policy)?;
                let receipt = uow
                    .commit_bootstrap_source(&completion)
                    .await
                    .map_err(|_| BootstrapServiceError::StorageUnavailable)?;
                completion
                    .confirm(&receipt)
                    .map_err(|_| BootstrapServiceError::StorageUnavailable)?;
            }
            BootstrapProtocolCompletion::Status(authenticated) => {
                authenticated.ensure_current(&uow, &clock, &self.context, &self.policy)?;
                uow.rollback()
                    .await
                    .map_err(|_| BootstrapServiceError::StorageUnavailable)?;
                return Ok(self.body);
            }
        }
        let mut cache = self
            .runtime
            .attempts
            .lock()
            .map_err(|_| BootstrapServiceError::RuntimeUnavailable)?;
        cache.retain(|_, a| a.assertion.expires_at() > clock.value().timestamp());
        if cache.len() >= 1000 && !cache.contains_key(&self.context.row().id) {
            if let Some(first) = cache.keys().next().cloned() {
                cache.remove(&first);
            }
        }
        cache
            .entry(self.context.row().id.clone())
            .or_insert(self.attempt);
        Ok(self.body)
    }
}
fn receipt_record<T: serde::Serialize>(
    receipt: &T,
    id: &str,
    kind: super::bootstrap_storage::ReceiptKind,
    context: &super::bootstrap_storage::ContextRow,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<super::bootstrap_storage::ReceiptRecord, BootstrapServiceError> {
    let body =
        serde_json::to_value(receipt).map_err(|_| BootstrapServiceError::StorageUnavailable)?;
    let digest = super::bootstrap_policy::canonical_digest(&body)
        .map_err(|_| BootstrapServiceError::StorageUnavailable)?;
    Ok(super::bootstrap_storage::ReceiptRecord {
        id: id.into(),
        deployment_id: context.deployment_id.clone(),
        context_id: context.id.clone(),
        kind,
        body,
        body_sha256: digest,
        created_at: now,
    })
}
impl BootstrapRuntime {
    fn check_replay_admission(
        &self,
        context: &super::bootstrap_storage::Locked<super::bootstrap_storage::ContextRow>,
        admission: &super::bootstrap_storage::Locked<super::bootstrap_storage::AdmissionRow>,
        policy: &super::bootstrap_policy::BootstrapPolicy,
        attempt: &BootstrapVerifiedAttempt,
        now: i64,
    ) -> Result<(), BootstrapServiceError> {
        use super::bootstrap_storage::{AdmissionState, ContextState};
        let a = admission.row();
        let c = context.row();
        let matching_state = matches!(
            (c.state, a.state),
            (ContextState::Verified, AdmissionState::Verified)
                | (ContextState::Bound, AdmissionState::Bound)
                | (ContextState::Consumed, AdmissionState::Consumed)
        );
        if !matching_state
            || a.context_id != c.id
            || c.admission_id.as_deref() != Some(&a.id)
            || a.deployment_id != c.deployment_id
            || a.auth_generation != c.auth_generation
            || a.policy_version != c.policy_version
            || a.policy_sha256 != policy.policy_sha256()
            || a.trust_registry_version != c.trust_registry_version
            || a.mac_key_version != c.mac_key_version
            || a.nonce_hash != c.nonce_hash
            || a.audience != c.bootstrap_audience
            || a.client_id != c.client_id
            || a.assertion_mac != attempt.assertion.proof_mac()
            || a.provider_subject != attempt.assertion.provider_subject()
            || now >= a.expires_at.timestamp()
        {
            return Err(BootstrapServiceError::ContextDenied);
        }
        Ok(())
    }

    pub(crate) async fn verification_preflight(
        self: &std::sync::Arc<Self>,
        uow: &mut super::store::IdentityUnitOfWork,
        readiness: std::sync::Arc<crate::core_ops::http_server::LiveReadinessState>,
        context_id: &str,
        cookie: &str,
        csrf: &str,
        origin: &str,
    ) -> Result<BootstrapVerificationPreflight, BootstrapServiceError> {
        let clock = uow
            .db_utc()
            .await
            .map_err(|_| BootstrapServiceError::StorageUnavailable)?;
        let policy = self.current_policy(clock.value().timestamp())?;
        let gate = super::bootstrap_storage::require_schema(uow, &clock)
            .await
            .map_err(|_| BootstrapServiceError::StorageUnavailable)?;
        let context = super::bootstrap_storage::lock_context(uow, &gate, &clock, context_id)
            .await
            .map_err(|_| BootstrapServiceError::ContextDenied)?;
        self.authenticate_status_context(
            uow, &clock, &context, &policy, readiness, cookie, csrf, origin,
        )?;
        Ok(BootstrapVerificationPreflight {
            context_id: context_id.into(),
            version: context.row().version,
            nonce_hash: context.row().nonce_hash.clone(),
            policy_fingerprint: policy.fingerprint().into(),
        })
    }
    pub(crate) fn verify_preflight_outside_uow(
        &self,
        preflight: &BootstrapVerificationPreflight,
        jwt: &str,
        now: i64,
    ) -> Result<std::sync::Arc<BootstrapVerifiedAttempt>, BootstrapServiceError> {
        let policy = self.current_policy(now)?;
        if policy.fingerprint() != preflight.policy_fingerprint {
            return Err(BootstrapServiceError::ContextDenied);
        }
        let assertion = self
            .provider
            .lock()
            .map_err(|_| BootstrapServiceError::ProviderUnavailable)?
            .verify_with_nonce_hash(&policy, &preflight.nonce_hash, jwt, now)
            .map_err(|_| BootstrapServiceError::ProviderDenied)?;
        if let Some(original) = self
            .attempts
            .lock()
            .map_err(|_| BootstrapServiceError::RuntimeUnavailable)?
            .get(&preflight.context_id)
            .cloned()
        {
            if original.assertion.proof_mac() != assertion.proof_mac()
                || original.assertion.provider_subject() != assertion.provider_subject()
            {
                return Err(BootstrapServiceError::ContextDenied);
            }
            self.revalidate_outside_uow(&original, now)?;
            return Ok(original);
        }
        Ok(std::sync::Arc::new(BootstrapVerifiedAttempt {
            policy,
            assertion,
        }))
    }
    pub(crate) fn cached_attempt_outside_uow(
        &self,
        context: &str,
        now: i64,
    ) -> Result<std::sync::Arc<BootstrapVerifiedAttempt>, BootstrapServiceError> {
        let attempt = self
            .attempts
            .lock()
            .map_err(|_| BootstrapServiceError::RuntimeUnavailable)?
            .get(context)
            .cloned()
            .ok_or(BootstrapServiceError::ProviderUnavailable)?;
        self.revalidate_outside_uow(&attempt, now)?;
        Ok(attempt)
    }
    pub(crate) async fn finish_verify(
        self: &std::sync::Arc<Self>,
        uow: &mut super::store::IdentityUnitOfWork,
        readiness: std::sync::Arc<crate::core_ops::http_server::LiveReadinessState>,
        request: &BootstrapVerifyRequest,
        preflight: &BootstrapVerificationPreflight,
        attempt: std::sync::Arc<BootstrapVerifiedAttempt>,
        cookie: &str,
        csrf: &str,
        origin: &str,
    ) -> Result<PendingBootstrapProtocol, BootstrapServiceError> {
        use super::{audience::bootstrap_source as source, bootstrap_storage as storage};
        let clock = uow
            .db_utc()
            .await
            .map_err(|_| BootstrapServiceError::StorageUnavailable)?;
        let policy = self.current_policy(clock.value().timestamp())?;
        attempt
            .policy
            .ensure_current(&policy, clock.value().timestamp())
            .map_err(|_| BootstrapServiceError::PolicyUnavailable)?;
        let gate = storage::require_schema(uow, &clock)
            .await
            .map_err(|_| BootstrapServiceError::StorageUnavailable)?;
        let mut context =
            storage::lock_context(uow, &gate, &clock, &request.pre_session_context_ref)
                .await
                .map_err(|_| BootstrapServiceError::ContextDenied)?;
        let status = self.authenticate_status_context(
            uow,
            &clock,
            &context,
            &policy,
            readiness.clone(),
            cookie,
            csrf,
            origin,
        )?;
        if context.row().version != preflight.version
            || context.row().nonce_hash != preflight.nonce_hash
        {
            return Err(BootstrapServiceError::ContextDenied);
        }
        if context.row().state != storage::ContextState::Issued {
            let admission = storage::lock_admission(uow, &clock, &context)
                .await
                .map_err(|_| BootstrapServiceError::StorageUnavailable)?
                .ok_or(BootstrapServiceError::ContextDenied)?;
            let stored = storage::candidate_replay(
                uow,
                &clock,
                &context,
                &admission,
                attempt.assertion.proof_mac(),
                attempt.assertion.provider_subject(),
            )
            .await
            .map_err(|_| BootstrapServiceError::ContextDenied)?;
            self.check_replay_admission(
                &context,
                &admission,
                &policy,
                &attempt,
                clock.value().timestamp(),
            )?;
            if context.row().candidate_receipt_id.as_deref() != Some(&stored.id) {
                return Err(BootstrapServiceError::ContextDenied);
            }
            let candidate = super::bootstrap_receipts::parse_candidate(
                &serde_json::to_vec(&stored.body)
                    .map_err(|_| BootstrapServiceError::StorageUnavailable)?,
            )
            .map_err(|_| BootstrapServiceError::ContextDenied)?;
            let body = serde_json::json!({"request_id":request.request_id,"candidate_receipt_id":stored.id,"expires_at":candidate.expires_at});
            return Ok(PendingBootstrapProtocol {
                runtime: self.clone(),
                policy,
                context,
                completion: BootstrapProtocolCompletion::Status(status),
                attempt,
                body,
            });
        }
        let authenticated = self.authenticate_context(
            uow,
            &clock,
            &context,
            &policy,
            readiness.clone(),
            cookie,
            csrf,
            origin,
        )?;
        let provider = storage::lock_provider_identity(
            uow,
            &clock,
            &context,
            None,
            attempt.assertion.provider_subject(),
        )
        .await
        .map_err(|_| BootstrapServiceError::ContextDenied)?;
        let pending = storage::reserve_pending_candidate(
            uow,
            &clock,
            &context,
            &authenticated,
            &policy,
            &attempt.assertion,
            &provider,
        )
        .await
        .map_err(|_| BootstrapServiceError::ContextDenied)?;
        let candidate = source::issue_candidate(
            &authenticated,
            &policy,
            &attempt.assertion,
            &context,
            &pending,
            uow,
            &clock,
        )
        .map_err(|_| BootstrapServiceError::ProviderDenied)?;
        let record = receipt_record(
            &candidate,
            &candidate.receipt_id,
            storage::ReceiptKind::Candidate,
            context.row(),
            clock.value(),
        )?;
        let (_, completion) = storage::finish_candidate(
            uow,
            &clock,
            &mut context,
            pending,
            &authenticated,
            &policy,
            record,
        )
        .await
        .map_err(|_| BootstrapServiceError::StorageUnavailable)?;
        let authenticated = self.authenticate_context(
            uow, &clock, &context, &policy, readiness, cookie, csrf, origin,
        )?;
        let body = serde_json::json!({"request_id":request.request_id,"candidate_receipt_id":candidate.receipt_id,"expires_at":candidate.expires_at});
        Ok(PendingBootstrapProtocol {
            runtime: self.clone(),
            policy,
            context,
            completion: BootstrapProtocolCompletion::Mutation(authenticated, completion),
            attempt,
            body,
        })
    }
    pub(crate) async fn issue_nomination(
        self: &std::sync::Arc<Self>,
        uow: &mut super::store::IdentityUnitOfWork,
        readiness: std::sync::Arc<crate::core_ops::http_server::LiveReadinessState>,
        context_id: &str,
        request: &BootstrapNominationIssueRequest,
        attempt: std::sync::Arc<BootstrapVerifiedAttempt>,
        cookie: &str,
        csrf: &str,
        origin: &str,
    ) -> Result<PendingBootstrapProtocol, BootstrapServiceError> {
        use super::{
            audience::bootstrap_source as source, bootstrap_receipts as receipts,
            bootstrap_storage as storage,
        };
        let clock = uow
            .db_utc()
            .await
            .map_err(|_| BootstrapServiceError::StorageUnavailable)?;
        let policy = self.current_policy(clock.value().timestamp())?;
        attempt
            .policy
            .ensure_current(&policy, clock.value().timestamp())
            .map_err(|_| BootstrapServiceError::PolicyUnavailable)?;
        let gate = storage::require_schema(uow, &clock)
            .await
            .map_err(|_| BootstrapServiceError::StorageUnavailable)?;
        let context = storage::lock_context(uow, &gate, &clock, context_id)
            .await
            .map_err(|_| BootstrapServiceError::ContextDenied)?;
        let status = self.authenticate_status_context(
            uow,
            &clock,
            &context,
            &policy,
            readiness.clone(),
            cookie,
            csrf,
            origin,
        )?;
        let mut admission = storage::lock_admission(uow, &clock, &context)
            .await
            .map_err(|_| BootstrapServiceError::StorageUnavailable)?
            .ok_or(BootstrapServiceError::ContextDenied)?;
        self.check_replay_admission(
            &context,
            &admission,
            &policy,
            &attempt,
            clock.value().timestamp(),
        )?;
        if context.row().candidate_receipt_id.as_deref() != Some(&request.candidate_receipt_id) {
            return Err(BootstrapServiceError::ContextDenied);
        }
        if let Some(stored) =
            storage::read_receipt(uow, &clock, &context, storage::ReceiptKind::Nomination)
                .await
                .map_err(|_| BootstrapServiceError::StorageUnavailable)?
        {
            let ctx_id = context.row().id.clone();
            // Durable existing audit records the actual post-write CAS version;
            // compare the original input version rather than today's newer row.
            let issued_version: Option<i64> = uow.mfa_kernel().run(move |conn| Box::pin(async move {
                sqlx::query_scalar("SELECT admission_version FROM identity_private.bootstrap_source_mutation WHERE context_id=$1 AND port='identity.bootstrap.nomination.issue.v1'")
                    .bind(ctx_id).fetch_optional(conn).await
            })).await.map_err(|_| BootstrapServiceError::StorageUnavailable)?;
            if issued_version
                .and_then(|v| v.checked_sub(1))
                .and_then(|v| u64::try_from(v).ok())
                != Some(request.expected_admission_version)
            {
                return Err(BootstrapServiceError::ContextDenied);
            }
            let nomination = receipts::parse_nomination(
                &serde_json::to_vec(&stored.body)
                    .map_err(|_| BootstrapServiceError::StorageUnavailable)?,
            )
            .map_err(|_| BootstrapServiceError::ContextDenied)?;
            if nomination.candidate_receipt_id != request.candidate_receipt_id
                || nomination.context_id != context.row().id
                || nomination.subject_id != admission.row().identity_id
                || admission.row().nomination_digest.as_deref()
                    != Some(&nomination.nomination_digest)
                || admission.row().prospective_project_id.as_deref()
                    != Some(&nomination.prospective_project_id)
            {
                return Err(BootstrapServiceError::ContextDenied);
            }
            let body = serde_json::json!({"nomination_receipt_id":stored.id,"expires_at":nomination.expires_at});
            return Ok(PendingBootstrapProtocol {
                runtime: self.clone(),
                policy,
                context,
                completion: BootstrapProtocolCompletion::Status(status),
                attempt,
                body,
            });
        }
        if admission.row().version as u64 != request.expected_admission_version {
            return Err(BootstrapServiceError::ContextDenied);
        }
        let authenticated = self.authenticate_context(
            uow,
            &clock,
            &context,
            &policy,
            readiness.clone(),
            cookie,
            csrf,
            origin,
        )?;
        let stored = storage::lock_receipt(uow, &clock, &context, storage::ReceiptKind::Candidate)
            .await
            .map_err(|_| BootstrapServiceError::StorageUnavailable)?
            .ok_or(BootstrapServiceError::ContextDenied)?;
        let candidate = receipts::parse_candidate(
            &serde_json::to_vec(&stored.row().body)
                .map_err(|_| BootstrapServiceError::StorageUnavailable)?,
        )
        .map_err(|_| BootstrapServiceError::ContextDenied)?;
        // Eligibility is not inferred from the caller or a bare configured ID:
        // the candidate is already provider-verified/signed and the independent
        // installed issuer must still pass current policy/key/scope checks.
        let (configured_owner, configured_reviewer) = self.configured_participants()?;
        if candidate.provider_subject != configured_owner {
            return Err(BootstrapServiceError::ContextDenied);
        }
        let selected = policy
            .eligible_reviewer(&candidate.identity_id, clock.value().timestamp())
            .map_err(|_| BootstrapServiceError::ContextDenied)?;
        let reviewer_identity = selected.identity_ref.clone();
        let audience = candidate.audience.clone();
        let current: bool = uow.mfa_kernel().run(move|conn|Box::pin(async move {
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM dev10_identity.provider_binding p JOIN dev10_identity.internal_identity i ON i.id=p.identity_id WHERE p.identity_id=$1 AND p.provider='TELEGRAM' AND p.state='VERIFIED' AND p.audience=$2 AND p.provider_subject=$3 AND i.state='ESTABLISHED')").bind(reviewer_identity).bind(audience).bind(configured_reviewer).fetch_one(conn).await
        })).await.map_err(|_|BootstrapServiceError::StorageUnavailable)?;
        if !current {
            return Err(BootstrapServiceError::ContextDenied);
        }
        let provider = storage::lock_provider_identity(
            uow,
            &clock,
            &context,
            Some(&admission),
            &candidate.provider_subject,
        )
        .await
        .map_err(|_| BootstrapServiceError::ContextDenied)?;
        let nomination = source::issue_nomination(
            &authenticated,
            &policy,
            &candidate,
            &context,
            &admission,
            &stored,
            uow,
            &clock,
        )
        .map_err(|_| BootstrapServiceError::ContextDenied)?;
        let record = receipt_record(
            &nomination,
            &nomination.receipt_id,
            storage::ReceiptKind::Nomination,
            context.row(),
            clock.value(),
        )?;
        let completion =
            storage::persist_nomination(uow, &clock, &context, &mut admission, &provider, record)
                .await
                .map_err(|_| BootstrapServiceError::StorageUnavailable)?;
        let authenticated = self.authenticate_context(
            uow, &clock, &context, &policy, readiness, cookie, csrf, origin,
        )?;
        let body = serde_json::json!({"nomination_receipt_id":nomination.receipt_id,"expires_at":nomination.expires_at});
        Ok(PendingBootstrapProtocol {
            runtime: self.clone(),
            policy,
            context,
            completion: BootstrapProtocolCompletion::Mutation(authenticated, completion),
            attempt,
            body,
        })
    }
    pub(crate) async fn bind(
        self: &std::sync::Arc<Self>,
        uow: &mut super::store::IdentityUnitOfWork,
        readiness: std::sync::Arc<crate::core_ops::http_server::LiveReadinessState>,
        request: &BootstrapBindRequest,
        attempt: std::sync::Arc<BootstrapVerifiedAttempt>,
        cookie: &str,
        csrf: &str,
        origin: &str,
    ) -> Result<PendingBootstrapProtocol, BootstrapServiceError> {
        use super::{
            audience::bootstrap_source as source, bootstrap_receipts as receipts,
            bootstrap_storage as storage,
        };
        let clock = uow
            .db_utc()
            .await
            .map_err(|_| BootstrapServiceError::StorageUnavailable)?;
        let policy = self.current_policy(clock.value().timestamp())?;
        attempt
            .policy
            .ensure_current(&policy, clock.value().timestamp())
            .map_err(|_| BootstrapServiceError::PolicyUnavailable)?;
        let gate = storage::require_schema(uow, &clock)
            .await
            .map_err(|_| BootstrapServiceError::StorageUnavailable)?;
        let mut context =
            storage::lock_context(uow, &gate, &clock, &request.pre_session_context_ref)
                .await
                .map_err(|_| BootstrapServiceError::ContextDenied)?;
        let status = self.authenticate_status_context(
            uow,
            &clock,
            &context,
            &policy,
            readiness.clone(),
            cookie,
            csrf,
            origin,
        )?;
        let mut admission = storage::lock_admission(uow, &clock, &context)
            .await
            .map_err(|_| BootstrapServiceError::StorageUnavailable)?
            .ok_or(BootstrapServiceError::ContextDenied)?;
        let cr = storage::lock_receipt(uow, &clock, &context, storage::ReceiptKind::Candidate)
            .await
            .map_err(|_| BootstrapServiceError::StorageUnavailable)?
            .ok_or(BootstrapServiceError::ContextDenied)?;
        let nr = storage::lock_receipt(uow, &clock, &context, storage::ReceiptKind::Nomination)
            .await
            .map_err(|_| BootstrapServiceError::StorageUnavailable)?
            .ok_or(BootstrapServiceError::ContextDenied)?;
        if cr.row().id != request.candidate_receipt_id
            || nr.row().id != request.nomination_receipt_id
        {
            return Err(BootstrapServiceError::ContextDenied);
        }
        let c = receipts::parse_candidate(
            &serde_json::to_vec(&cr.row().body)
                .map_err(|_| BootstrapServiceError::StorageUnavailable)?,
        )
        .map_err(|_| BootstrapServiceError::ContextDenied)?;
        let n = receipts::parse_nomination(
            &serde_json::to_vec(&nr.row().body)
                .map_err(|_| BootstrapServiceError::StorageUnavailable)?,
        )
        .map_err(|_| BootstrapServiceError::ContextDenied)?;
        self.check_replay_admission(
            &context,
            &admission,
            &policy,
            &attempt,
            clock.value().timestamp(),
        )?;
        if let Some(stored) =
            storage::read_receipt(uow, &clock, &context, storage::ReceiptKind::Final)
                .await
                .map_err(|_| BootstrapServiceError::StorageUnavailable)?
        {
            let final_receipt = receipts::parse_final(
                &serde_json::to_vec(&stored.body)
                    .map_err(|_| BootstrapServiceError::StorageUnavailable)?,
            )
            .map_err(|_| BootstrapServiceError::ContextDenied)?;
            if context.row().final_receipt_id.as_deref() != Some(&stored.id)
                || admission.row().final_receipt_id.as_deref() != Some(&stored.id)
                || final_receipt.nomination_receipt_id != n.receipt_id
                || final_receipt.nomination_digest != n.nomination_digest
                || final_receipt.prospective_project_id != n.prospective_project_id
            {
                return Err(BootstrapServiceError::ContextDenied);
            }
            let body = serde_json::json!({"request_id":request.request_id,"provider_assertion_receipt_id":stored.id,"nomination_receipt_id":n.receipt_id,"bootstrap_audience":policy.document().bootstrap_audience,"expires_at":final_receipt.expires_at});
            return Ok(PendingBootstrapProtocol {
                runtime: self.clone(),
                policy,
                context,
                completion: BootstrapProtocolCompletion::Status(status),
                attempt,
                body,
            });
        }
        let authenticated = self.authenticate_context(
            uow,
            &clock,
            &context,
            &policy,
            readiness.clone(),
            cookie,
            csrf,
            origin,
        )?;
        let provider = storage::lock_provider_identity(
            uow,
            &clock,
            &context,
            Some(&admission),
            &c.provider_subject,
        )
        .await
        .map_err(|_| BootstrapServiceError::ContextDenied)?;
        let final_receipt = source::issue_final(
            &authenticated,
            &policy,
            &c,
            &n,
            &context,
            &admission,
            &cr,
            &nr,
            uow,
            &clock,
        )
        .map_err(|_| BootstrapServiceError::ContextDenied)?;
        let record = receipt_record(
            &final_receipt,
            &final_receipt.receipt_id,
            storage::ReceiptKind::Final,
            context.row(),
            clock.value(),
        )?;
        let completion =
            storage::bind_final(uow, &clock, &mut context, &mut admission, &provider, record)
                .await
                .map_err(|_| BootstrapServiceError::StorageUnavailable)?;
        let authenticated = self.authenticate_context(
            uow, &clock, &context, &policy, readiness, cookie, csrf, origin,
        )?;
        let body = serde_json::json!({"request_id":request.request_id,"provider_assertion_receipt_id":final_receipt.receipt_id,"nomination_receipt_id":n.receipt_id,"bootstrap_audience":policy.document().bootstrap_audience,"expires_at":final_receipt.expires_at});
        Ok(PendingBootstrapProtocol {
            runtime: self.clone(),
            policy,
            context,
            completion: BootstrapProtocolCompletion::Mutation(authenticated, completion),
            attempt,
            body,
        })
    }
}

impl BootstrapRuntime {
    fn configured_participants(&self) -> Result<(String, String), BootstrapServiceError> {
        use crate::secret_resolver::{SecretRef, SecretResolver};
        let epoch: genezis_contracts::PositiveInteger = "1"
            .parse()
            .map_err(|_| BootstrapServiceError::PolicyUnavailable)?;
        let mut resolver = SecretResolver::open(&self.secrets_dir, epoch.clone())
            .map_err(|_| BootstrapServiceError::PolicyUnavailable)?;
        let mut read = |key| -> Result<String, BootstrapServiceError> {
            let reference = SecretRef::parse(&format!("file:///{key}?version=1"))
                .map_err(|_| BootstrapServiceError::PolicyUnavailable)?;
            let value = resolver
                .resolve(&reference, &epoch)
                .map_err(|_| BootstrapServiceError::PolicyUnavailable)?
                .expose(|raw| raw.trim().to_owned());
            if value
                .parse::<u64>()
                .ok()
                .filter(|v| *v > 0)
                .is_none_or(|v| v.to_string() != value)
            {
                return Err(BootstrapServiceError::PolicyUnavailable);
            }
            Ok(value)
        };
        let owner = read("owner_telegram_user_id")?;
        let reviewer = read("bootstrap_reviewer_telegram_user_id")?;
        if owner == reviewer {
            return Err(BootstrapServiceError::ContextDenied);
        }
        Ok((owner, reviewer))
    }
}

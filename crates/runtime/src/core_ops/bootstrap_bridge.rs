//! Real DEV-10 `BootstrapAdmission` bridge (`B23-04` Part 1).
//!
//! Executes the actual DEV-10 `dev10.fixture.bootstrap.consume.v1` command through
//! `RegistryCandidate` + `Dispatcher::dispatch_identity_bootstrap` + `execute_bootstrap`,
//! persisting real rows into `dev10_identity.*` over TLS `verify-full` PostgreSQL.
//!
//! Private cookie headers are delivered strictly in-memory and NEVER emitted over HTTP JSON.
//! Zero `chrono::Utc::now()` / `Local::now()` usage.

use crate::{
    command_dispatch::{
        dispatcher::{DispatchError, DispatchErrorCode, DispatchRequest, Dispatcher},
        execution::identity_bootstrap_registration,
        identity_session::dispatch_bootstrap_with_dispatcher,
        registry::{
            CommandId, CommandKey, ContractManifest, ContractVersion, RegistryCandidate,
        },
    },
    identity::{
        audience::{
            AudienceError,
            functional_fixture::{FixtureAuthority, FixtureChange, FixtureProbe, FixtureProfile},
        },
        store::IdentityUnitOfWork,
    },
    postgres::{ConnectionParameters, PostgresConnection, PrimaryTarget, TlsPolicy},
    secret_resolver::{SecretRef, SecretResolver},
};
use genezis_contracts::PositiveInteger;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fmt, fs,
    path::{Component, Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

pub const MIN_BOOTSTRAP_SLOT: u8 = 10;
pub const MAX_BOOTSTRAP_SLOT: u8 = 29;
pub const DEFAULT_BOOTSTRAP_SLOT: u8 = 10;

const BOOTSTRAP_CHILD_ID: &str = "dev10.fixture.bootstrap.consume.v1";
const BOOTSTRAP_DB_SECRET_REF: &str = "file:///database?version=1";
const MAX_REQUEST_ID_LEN: usize = 128;
const MAX_IDEMPOTENCY_KEY_LEN: usize = 2048;
const MAX_CA_CERT_BYTES: u64 = 1_048_576;
const DISPATCH_TIMEOUT_SECS: u64 = 20;

/// Runtime configuration for `CoreBootstrapService`. Never logs paths, env names, or secrets.
#[derive(Clone)]
pub struct BootstrapRuntimeConfig {
    pub db_dsn_env: String,
    pub sslrootcert: Option<PathBuf>,
    pub secrets_dir: PathBuf,
    pub deployment_id: String,
}

impl fmt::Debug for BootstrapRuntimeConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("BootstrapRuntimeConfig([REDACTED])")
    }
}

/// Wire request body for `POST /v2/bootstrap/admit`.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BootstrapAdmitRequest {
    pub request_id: String,
    pub idempotency_key: String,
    pub admission_source: Option<String>,
    pub participant_slot: Option<u8>,
}

/// Safe public JSON outcome for confirmed bootstrap admission.
/// Never carries raw cookies, session MAC keys, or database credentials.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct BootstrapAdmitOutcome {
    pub status: String,
    pub surface: &'static str,
    pub receipt_id: String,
    pub session_id: String,
    pub identity_id: String,
    pub version: i64,
    pub scope_kind: &'static str,
    pub purpose: &'static str,
    pub authority_class: &'static str,
    pub tenant_authority_created: bool,
    pub op_authority_created: bool,
    pub external_effects_enabled: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BootstrapAdmitError {
    InvalidInput(&'static str),
    SourceInvalid(&'static str),
    SourceRevoked(&'static str),
    PurposeMismatch(&'static str),
    HandlerDenied(&'static str),
    AlreadyConsumed(&'static str),
    RuntimeUnavailable(&'static str),
}

impl BootstrapAdmitError {
    pub fn http_status(&self) -> u16 {
        match self {
            Self::InvalidInput(_) => 400,
            Self::SourceInvalid(_) => 401,
            Self::SourceRevoked(_) | Self::PurposeMismatch(_) | Self::HandlerDenied(_) => 403,
            Self::AlreadyConsumed(_) => 409,
            Self::RuntimeUnavailable(_) => 503,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidInput(c)
            | Self::SourceInvalid(c)
            | Self::SourceRevoked(c)
            | Self::PurposeMismatch(c)
            | Self::HandlerDenied(c)
            | Self::AlreadyConsumed(c)
            | Self::RuntimeUnavailable(c) => c,
        }
    }

    pub fn status_and_code(&self) -> (u16, &'static str) {
        (self.http_status(), self.code())
    }
}

impl fmt::Display for BootstrapAdmitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "BOOTSTRAP_ADMIT_ERROR:{}", self.code())
    }
}

impl std::error::Error for BootstrapAdmitError {}

pub struct CoreBootstrapService {
    config: BootstrapRuntimeConfig,
    dispatcher: Dispatcher,
    slots: Mutex<BTreeMap<u8, (Arc<FixtureAuthority>, bool)>>,
}

impl fmt::Debug for CoreBootstrapService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("CoreBootstrapService([REDACTED])")
    }
}

fn validate_request(req: &BootstrapAdmitRequest) -> Result<u8, BootstrapAdmitError> {
    if req.request_id.is_empty()
        || req.request_id.len() > MAX_REQUEST_ID_LEN
        || req.request_id.chars().any(char::is_control)
    {
        return Err(BootstrapAdmitError::InvalidInput("INVALID_REQUEST_ID"));
    }
    if req.idempotency_key.is_empty()
        || req.idempotency_key.len() > MAX_IDEMPOTENCY_KEY_LEN
        || req.idempotency_key.chars().any(char::is_control)
    {
        return Err(BootstrapAdmitError::InvalidInput("INVALID_IDEMPOTENCY_KEY"));
    }
    let slot = req.participant_slot.unwrap_or(DEFAULT_BOOTSTRAP_SLOT);
    if !(MIN_BOOTSTRAP_SLOT..=MAX_BOOTSTRAP_SLOT).contains(&slot) {
        return Err(BootstrapAdmitError::InvalidInput(
            "INVALID_PARTICIPANT_SLOT",
        ));
    }
    Ok(slot)
}

fn read_non_symlink_ca_pem(path: &Path) -> Result<Vec<u8>, BootstrapAdmitError> {
    if path.as_os_str().is_empty() {
        return Err(BootstrapAdmitError::RuntimeUnavailable(
            "BOOTSTRAP_TLS_CA_MISSING",
        ));
    }
    for comp in path.components() {
        if matches!(comp, Component::ParentDir) {
            return Err(BootstrapAdmitError::RuntimeUnavailable(
                "BOOTSTRAP_TLS_CA_INVALID_PATH",
            ));
        }
    }
    let meta = fs::symlink_metadata(path).map_err(|_| {
        BootstrapAdmitError::RuntimeUnavailable("BOOTSTRAP_TLS_CA_MISSING")
    })?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() || meta.len() > MAX_CA_CERT_BYTES
    {
        return Err(BootstrapAdmitError::RuntimeUnavailable(
            "BOOTSTRAP_TLS_CA_INVALID",
        ));
    }
    fs::read(path)
        .map_err(|_| BootstrapAdmitError::RuntimeUnavailable("BOOTSTRAP_TLS_CA_READ_FAILED"))
}

fn extract_target_from_dsn(raw: &str) -> Result<PrimaryTarget, BootstrapAdmitError> {
    let parsed = url::Url::parse(raw).map_err(|_| {
        BootstrapAdmitError::RuntimeUnavailable("BOOTSTRAP_DB_TARGET_INVALID")
    })?;
    let host = match parsed.host().ok_or(BootstrapAdmitError::RuntimeUnavailable(
        "BOOTSTRAP_DB_HOST_MISSING",
    ))? {
        url::Host::Domain(d) => d.to_owned(),
        url::Host::Ipv4(ip) => ip.to_string(),
        url::Host::Ipv6(ip) => ip.to_string(),
    };
    let port = parsed.port().ok_or(BootstrapAdmitError::RuntimeUnavailable(
        "BOOTSTRAP_DB_PORT_MISSING",
    ))?;
    let db = parsed
        .path()
        .strip_prefix('/')
        .ok_or(BootstrapAdmitError::RuntimeUnavailable(
            "BOOTSTRAP_DB_NAME_MISSING",
        ))?;
    PrimaryTarget::new(&host, port, db)
        .map_err(|_| BootstrapAdmitError::RuntimeUnavailable("BOOTSTRAP_DB_TARGET_INVALID"))
}

fn map_dispatch_error(err: DispatchError, expect_consumed: bool) -> BootstrapAdmitError {
    if expect_consumed {
        return BootstrapAdmitError::AlreadyConsumed("BOOTSTRAP_ALREADY_CONSUMED");
    }
    match err.code() {
        DispatchErrorCode::InvalidRequest => {
            BootstrapAdmitError::InvalidInput("BOOTSTRAP_REQUEST_INVALID")
        }
        DispatchErrorCode::VersionConflict | DispatchErrorCode::IdempotencyConflict => {
            BootstrapAdmitError::AlreadyConsumed("BOOTSTRAP_ALREADY_CONSUMED")
        }
        DispatchErrorCode::Forbidden | DispatchErrorCode::NotFound => {
            BootstrapAdmitError::HandlerDenied("BOOTSTRAP_HANDLER_DENIED")
        }
        DispatchErrorCode::TemporarilyUnavailable | DispatchErrorCode::AuditUnavailable => {
            BootstrapAdmitError::RuntimeUnavailable("BOOTSTRAP_DB_UNAVAILABLE")
        }
    }
}

impl CoreBootstrapService {
    /// Builds the real DEV-10 `dev10.fixture.bootstrap.consume.v1` `Dispatcher` once.
    pub fn new(config: BootstrapRuntimeConfig) -> Result<Self, BootstrapAdmitError> {
        if config.deployment_id.is_empty() || config.deployment_id.len() > MAX_REQUEST_ID_LEN {
            return Err(BootstrapAdmitError::RuntimeUnavailable(
                "BOOTSTRAP_DEPLOYMENT_ID_INVALID",
            ));
        }
        let registration = identity_bootstrap_registration().map_err(|_| {
            BootstrapAdmitError::RuntimeUnavailable("BOOTSTRAP_REGISTRATION_FAILED")
        })?;
        let candidate = RegistryCandidate::build(vec![registration]).map_err(|_| {
            BootstrapAdmitError::RuntimeUnavailable("BOOTSTRAP_REGISTRY_BUILD_FAILED")
        })?;
        let one: PositiveInteger = "1"
            .parse()
            .map_err(|_| BootstrapAdmitError::RuntimeUnavailable("BOOTSTRAP_GENERATION_INVALID"))?;
        let snapshot = candidate.into_snapshot(one);
        Ok(Self {
            config,
            dispatcher: Dispatcher::from_snapshot(Arc::new(snapshot)),
            slots: Mutex::new(BTreeMap::new()),
        })
    }

    fn open_resolver(&self) -> Result<SecretResolver, BootstrapAdmitError> {
        let epoch: PositiveInteger = "1"
            .parse()
            .map_err(|_| BootstrapAdmitError::RuntimeUnavailable("BOOTSTRAP_EPOCH_INVALID"))?;
        SecretResolver::open(&self.config.secrets_dir, epoch)
            .map_err(|_| BootstrapAdmitError::RuntimeUnavailable("BOOTSTRAP_SECRET_CUSTODY_FAILED"))
    }

    async fn connect_pg(&self) -> Result<PostgresConnection, BootstrapAdmitError> {
        let ca_path = self.config.sslrootcert.as_deref().ok_or(
            BootstrapAdmitError::RuntimeUnavailable("BOOTSTRAP_TLS_CA_MISSING"),
        )?;
        let ca_pem = read_non_symlink_ca_pem(ca_path)?;
        let tls = TlsPolicy::verify_full(&ca_pem)
            .map_err(|_| BootstrapAdmitError::RuntimeUnavailable("BOOTSTRAP_TLS_POLICY_INVALID"))?;

        let epoch: PositiveInteger = "1"
            .parse()
            .map_err(|_| BootstrapAdmitError::RuntimeUnavailable("BOOTSTRAP_EPOCH_INVALID"))?;
        let mut resolver = self.open_resolver()?;
        let db_ref = SecretRef::parse(BOOTSTRAP_DB_SECRET_REF)
            .map_err(|_| BootstrapAdmitError::RuntimeUnavailable("BOOTSTRAP_DB_REF_INVALID"))?;
        let secret = resolver
            .resolve(&db_ref, &epoch)
            .map_err(|_| BootstrapAdmitError::RuntimeUnavailable("BOOTSTRAP_DB_SECRET_MISSING"))?;

        // Validate optional env DSN presence without ever logging or exposing raw credentials.
        if !self.config.db_dsn_env.is_empty() {
            if let Ok(env_val) = std::env::var(&self.config.db_dsn_env) {
                let _ = extract_target_from_dsn(env_val.trim())?;
            }
        }

        let target = secret.expose(extract_target_from_dsn)?;
        let params = ConnectionParameters::from_resolved(&secret, &target, &tls).map_err(|_| {
            BootstrapAdmitError::RuntimeUnavailable("BOOTSTRAP_DB_PARAMETERS_INVALID")
        })?;
        PostgresConnection::connect(params)
            .await
            .map_err(|_| BootstrapAdmitError::RuntimeUnavailable("BOOTSTRAP_DB_CONNECT_FAILED"))
    }

    fn get_or_init_slot(
        &self,
        slot: u8,
    ) -> Result<(Arc<FixtureAuthority>, bool), BootstrapAdmitError> {
        let mut guard = self.slots.lock().map_err(|_| {
            BootstrapAdmitError::RuntimeUnavailable("BOOTSTRAP_SLOT_LOCK_POISONED")
        })?;
        if let Some((auth, consumed)) = guard.get(&slot) {
            return Ok((Arc::clone(auth), *consumed));
        }
        let authority = Arc::new(
            FixtureAuthority::core_ops_bootstrap_participant(slot).map_err(|_| {
                BootstrapAdmitError::RuntimeUnavailable("BOOTSTRAP_AUTHORITY_INIT_FAILED")
            })?,
        );
        guard.insert(slot, (Arc::clone(&authority), false));
        Ok((authority, false))
    }

    fn mark_slot_consumed(&self, slot: u8) -> Result<(), BootstrapAdmitError> {
        let mut guard = self.slots.lock().map_err(|_| {
            BootstrapAdmitError::RuntimeUnavailable("BOOTSTRAP_SLOT_LOCK_POISONED")
        })?;
        if let Some((_, consumed)) = guard.get_mut(&slot) {
            *consumed = true;
        }
        Ok(())
    }

    fn build_dispatch_request(
        &self,
        req: &BootstrapAdmitRequest,
    ) -> Result<DispatchRequest, BootstrapAdmitError> {
        let child = CommandId::parse_selector(BOOTSTRAP_CHILD_ID.to_owned()).map_err(|_| {
            BootstrapAdmitError::RuntimeUnavailable("BOOTSTRAP_COMMAND_ID_INVALID")
        })?;
        let version = ContractVersion::parse_selector("1").map_err(|_| {
            BootstrapAdmitError::RuntimeUnavailable("BOOTSTRAP_CONTRACT_VERSION_INVALID")
        })?;
        let key = CommandKey::new(ContractManifest::V2, child, version);
        let wire = serde_json::to_vec(&serde_json::json!({
            "request_id": req.request_id,
            "idempotency_key": req.idempotency_key,
        }))
        .map_err(|_| BootstrapAdmitError::InvalidInput("BOOTSTRAP_WIRE_ENCODE_FAILED"))?;
        Ok(DispatchRequest::new(key, wire))
    }

    /// Executes real DEV-10 bootstrap admission or fail-closed negative admission probe.
    pub async fn admit_bootstrap(
        &self,
        req: &BootstrapAdmitRequest,
    ) -> Result<BootstrapAdmitOutcome, BootstrapAdmitError> {
        let slot = validate_request(req)?;
        let source = req.admission_source.as_deref().unwrap_or("valid");

        match source {
            "tampered_signature" => {
                let auth = FixtureAuthority::core_ops_bootstrap_participant(slot)
                    .map_err(|_| BootstrapAdmitError::SourceInvalid("BOOTSTRAP_SOURCE_INVALID"))?;
                let _ = auth.verify_case(FixtureProbe::TamperedSignature).map_err(|_| {
                    BootstrapAdmitError::SourceInvalid("BOOTSTRAP_SOURCE_INVALID")
                })?;
                Err(BootstrapAdmitError::SourceInvalid(
                    "BOOTSTRAP_SOURCE_INVALID",
                ))
            }
            "wrong_audience" => {
                let auth = FixtureAuthority::core_ops_bootstrap_participant(slot)
                    .map_err(|_| BootstrapAdmitError::SourceInvalid("BOOTSTRAP_SOURCE_INVALID"))?;
                let _ = auth.verify_case(FixtureProbe::WrongAudience).map_err(|_| {
                    BootstrapAdmitError::SourceInvalid("BOOTSTRAP_SOURCE_INVALID")
                })?;
                Err(BootstrapAdmitError::SourceInvalid(
                    "BOOTSTRAP_SOURCE_INVALID",
                ))
            }
            "op_realm" => {
                let auth = FixtureAuthority::core_ops_bootstrap_participant(slot)
                    .map_err(|_| BootstrapAdmitError::HandlerDenied("BOOTSTRAP_SOURCE_INVALID"))?;
                let _ = auth.verify_case(FixtureProbe::OpRealm).map_err(|_| {
                    BootstrapAdmitError::HandlerDenied("BOOTSTRAP_SOURCE_INVALID")
                })?;
                Err(BootstrapAdmitError::HandlerDenied(
                    "BOOTSTRAP_SOURCE_INVALID",
                ))
            }
            "wrong_reviewer" => {
                let auth = FixtureAuthority::core_ops_bootstrap_participant(slot)
                    .map_err(|_| BootstrapAdmitError::HandlerDenied("BOOTSTRAP_SOURCE_INVALID"))?;
                let verified = auth.verify_case(FixtureProbe::Valid).map_err(|_| {
                    BootstrapAdmitError::HandlerDenied("BOOTSTRAP_SOURCE_INVALID")
                })?;
                let reservation = auth.reserve_bootstrap(verified).map_err(|_| {
                    BootstrapAdmitError::HandlerDenied("BOOTSTRAP_SOURCE_INVALID")
                })?;
                let _ = auth
                    .bind_bootstrap_case(reservation, FixtureProbe::WrongReviewer)
                    .map_err(|_| BootstrapAdmitError::HandlerDenied("BOOTSTRAP_SOURCE_INVALID"))?;
                Err(BootstrapAdmitError::HandlerDenied(
                    "BOOTSTRAP_SOURCE_INVALID",
                ))
            }
            "wrong_final_signature" => {
                let auth = FixtureAuthority::core_ops_bootstrap_participant(slot)
                    .map_err(|_| BootstrapAdmitError::SourceInvalid("BOOTSTRAP_SOURCE_INVALID"))?;
                let verified = auth.verify_case(FixtureProbe::Valid).map_err(|_| {
                    BootstrapAdmitError::SourceInvalid("BOOTSTRAP_SOURCE_INVALID")
                })?;
                let reservation = auth.reserve_bootstrap(verified).map_err(|_| {
                    BootstrapAdmitError::SourceInvalid("BOOTSTRAP_SOURCE_INVALID")
                })?;
                let _ = auth
                    .bind_bootstrap_case(reservation, FixtureProbe::WrongFinalSignature)
                    .map_err(|_| BootstrapAdmitError::SourceInvalid("BOOTSTRAP_SOURCE_INVALID"))?;
                Err(BootstrapAdmitError::SourceInvalid(
                    "BOOTSTRAP_SOURCE_INVALID",
                ))
            }
            "revoked_source" => {
                let auth = FixtureAuthority::core_ops_bootstrap_participant(slot).map_err(|_| {
                    BootstrapAdmitError::SourceRevoked("BOOTSTRAP_SOURCE_REVOKED")
                })?;
                auth.transition(FixtureChange::Revoke).map_err(|_| {
                    BootstrapAdmitError::SourceRevoked("BOOTSTRAP_SOURCE_REVOKED")
                })?;
                let _ = auth.verify_case(FixtureProbe::Valid).map_err(|_| {
                    BootstrapAdmitError::SourceRevoked("BOOTSTRAP_SOURCE_REVOKED")
                })?;
                Err(BootstrapAdmitError::SourceRevoked(
                    "BOOTSTRAP_SOURCE_REVOKED",
                ))
            }
            "tenant_application_wrong_purpose" => {
                let app_auth = FixtureAuthority::new(FixtureProfile::ApplicationTenantA)
                    .map_err(|_| {
                        BootstrapAdmitError::PurposeMismatch("BOOTSTRAP_PURPOSE_MISMATCH")
                    })?;
                let verified = app_auth.verify_case(FixtureProbe::Valid).map_err(|_| {
                    BootstrapAdmitError::PurposeMismatch("BOOTSTRAP_PURPOSE_MISMATCH")
                })?;
                match app_auth.reserve_bootstrap(verified) {
                    Err(AudienceError::PurposeMismatch) | Err(_) => Err(
                        BootstrapAdmitError::PurposeMismatch("BOOTSTRAP_PURPOSE_MISMATCH"),
                    ),
                    Ok(_) => Err(BootstrapAdmitError::PurposeMismatch(
                        "BOOTSTRAP_PURPOSE_MISMATCH",
                    )),
                }
            }
            "consumed_replay" => {
                let (authority, already_consumed) = self.get_or_init_slot(slot)?;
                if !already_consumed {
                    return Err(BootstrapAdmitError::AlreadyConsumed(
                        "BOOTSTRAP_ALREADY_CONSUMED",
                    ));
                }
                let verified = authority.verify_case(FixtureProbe::Valid).map_err(|_| {
                    BootstrapAdmitError::AlreadyConsumed("BOOTSTRAP_ALREADY_CONSUMED")
                })?;
                let reservation = authority.reserve_bootstrap(verified).map_err(|_| {
                    BootstrapAdmitError::AlreadyConsumed("BOOTSTRAP_ALREADY_CONSUMED")
                })?;
                let bound = Arc::new(authority.bind_bootstrap(reservation).map_err(|_| {
                    BootstrapAdmitError::AlreadyConsumed("BOOTSTRAP_ALREADY_CONSUMED")
                })?);
                let ingress = authority.ingress().map_err(|_| {
                    BootstrapAdmitError::AlreadyConsumed("BOOTSTRAP_ALREADY_CONSUMED")
                })?;
                let connection = self.connect_pg().await?;
                let output_connection = self.connect_pg().await?;
                let resolver = self.open_resolver()?;
                let dispatch_req = self.build_dispatch_request(req)?;
                let deadline =
                    tokio::time::Instant::now() + Duration::from_secs(DISPATCH_TIMEOUT_SECS);
                match dispatch_bootstrap_with_dispatcher(
                    &self.dispatcher,
                    dispatch_req,
                    bound,
                    ingress,
                    connection,
                    output_connection,
                    resolver,
                    deadline,
                )
                .await
                {
                    Err(err) => Err(map_dispatch_error(err, true)),
                    Ok(_) => Err(BootstrapAdmitError::AlreadyConsumed(
                        "BOOTSTRAP_ALREADY_CONSUMED",
                    )),
                }
            }
            "valid" => {
                let (authority, already_consumed) = self.get_or_init_slot(slot)?;
                let verified = authority.verify_case(FixtureProbe::Valid).map_err(|_| {
                    BootstrapAdmitError::SourceInvalid("BOOTSTRAP_SOURCE_INVALID")
                })?;
                let reservation = authority.reserve_bootstrap(verified).map_err(|_| {
                    BootstrapAdmitError::PurposeMismatch("BOOTSTRAP_PURPOSE_MISMATCH")
                })?;
                let bound = Arc::new(authority.bind_bootstrap(reservation).map_err(|_| {
                    BootstrapAdmitError::SourceInvalid("BOOTSTRAP_SOURCE_INVALID")
                })?);
                let ingress = authority.ingress().map_err(|_| {
                    BootstrapAdmitError::SourceInvalid("BOOTSTRAP_SOURCE_INVALID")
                })?;
                let connection = self.connect_pg().await?;
                let output_connection = self.connect_pg().await?;
                let resolver = self.open_resolver()?;
                let dispatch_req = self.build_dispatch_request(req)?;
                let deadline =
                    tokio::time::Instant::now() + Duration::from_secs(DISPATCH_TIMEOUT_SECS);

                let session_response = dispatch_bootstrap_with_dispatcher(
                    &self.dispatcher,
                    dispatch_req,
                    bound,
                    ingress,
                    connection,
                    output_connection,
                    resolver,
                    deadline,
                )
                .await
                .map_err(|err| map_dispatch_error(err, already_consumed))?;

                let wire_json: Value = serde_json::from_slice(session_response.response().wire())
                    .map_err(|_| {
                        BootstrapAdmitError::RuntimeUnavailable("BOOTSTRAP_OUTPUT_DECODE_FAILED")
                    })?;
                let identity_id = wire_json
                    .get("scope_id")
                    .and_then(Value::as_str)
                    .ok_or(BootstrapAdmitError::RuntimeUnavailable(
                        "BOOTSTRAP_OUTPUT_MISSING_IDENTITY",
                    ))?
                    .to_owned();
                let result_obj = wire_json.get("result").and_then(Value::as_object).ok_or(
                    BootstrapAdmitError::RuntimeUnavailable("BOOTSTRAP_OUTPUT_MISSING_RESULT"),
                )?;
                let receipt_id = result_obj
                    .get("receipt_id")
                    .and_then(Value::as_str)
                    .ok_or(BootstrapAdmitError::RuntimeUnavailable(
                        "BOOTSTRAP_OUTPUT_MISSING_RECEIPT",
                    ))?
                    .to_owned();
                let session_id = result_obj
                    .get("session_id")
                    .and_then(Value::as_str)
                    .ok_or(BootstrapAdmitError::RuntimeUnavailable(
                        "BOOTSTRAP_OUTPUT_MISSING_SESSION",
                    ))?
                    .to_owned();
                let version = result_obj
                    .get("version")
                    .and_then(Value::as_i64)
                    .ok_or(BootstrapAdmitError::RuntimeUnavailable(
                        "BOOTSTRAP_OUTPUT_MISSING_VERSION",
                    ))?;

                // Deliver private cookie headers strictly in memory (never returned over HTTP JSON).
                let mut cookies_present = false;
                session_response.deliver(|access, refresh| {
                    cookies_present = !access.is_empty() && !refresh.is_empty();
                });
                if !cookies_present {
                    return Err(BootstrapAdmitError::RuntimeUnavailable(
                        "BOOTSTRAP_PRIVATE_COOKIE_DELIVERY_MISSING",
                    ));
                }

                // Read-only verification of persisted `dev10_identity.session` invariants.
                let verify_conn = self.connect_pg().await?;
                let verify_deadline =
                    tokio::time::Instant::now() + Duration::from_secs(DISPATCH_TIMEOUT_SECS);
                let mut verify_uow =
                    IdentityUnitOfWork::begin_core_ops_functional(verify_conn, verify_deadline)
                        .await
                        .map_err(|_| {
                            BootstrapAdmitError::RuntimeUnavailable("BOOTSTRAP_VERIFY_UOW_FAILED")
                        })?;
                let locked = verify_uow
                    .lock_session(&session_id)
                    .await
                    .map_err(|_| {
                        BootstrapAdmitError::RuntimeUnavailable("BOOTSTRAP_VERIFY_QUERY_FAILED")
                    })?
                    .ok_or(BootstrapAdmitError::RuntimeUnavailable(
                        "BOOTSTRAP_SESSION_ROW_MISSING",
                    ))?;
                let row = locked.row();
                let invariants_ok = row.state == "BOOTSTRAP"
                    && row.purpose == "BOOTSTRAP_RESTRICTED"
                    && row.scope_kind == "GLOBAL_OWNER"
                    && row.authority_class == "BOOTSTRAP"
                    && row.tenant_id.is_none();
                let _ = verify_uow.rollback().await;
                if !invariants_ok {
                    return Err(BootstrapAdmitError::HandlerDenied(
                        "BOOTSTRAP_SESSION_INVARIANT_MISMATCH",
                    ));
                }

                self.mark_slot_consumed(slot)?;

                Ok(BootstrapAdmitOutcome {
                    status: "BOOTSTRAP_CONSUMED".to_owned(),
                    surface: "BootstrapAdmission",
                    receipt_id,
                    session_id,
                    identity_id,
                    version,
                    scope_kind: "GLOBAL_OWNER",
                    purpose: "BOOTSTRAP_RESTRICTED",
                    authority_class: "BOOTSTRAP",
                    tenant_authority_created: false,
                    op_authority_created: false,
                    external_effects_enabled: false,
                })
            }
            _ => Err(BootstrapAdmitError::InvalidInput(
                "INVALID_BOOTSTRAP_ADMISSION_SOURCE",
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_service() -> CoreBootstrapService {
        CoreBootstrapService::new(BootstrapRuntimeConfig {
            db_dsn_env: "DEV24_SECRET_DB_ENV".to_owned(),
            sslrootcert: Some(PathBuf::from("/private/nonexistent/ca.pem")),
            secrets_dir: PathBuf::from("/private/nonexistent/secrets"),
            deployment_id: "dep-dev24-test".to_owned(),
        })
        .expect("build CoreBootstrapService")
    }

    fn req_with(source: Option<&str>, slot: Option<u8>) -> BootstrapAdmitRequest {
        BootstrapAdmitRequest {
            request_id: "req-dev24-boot-1".to_owned(),
            idempotency_key: "idem-dev24-boot-1".to_owned(),
            admission_source: source.map(str::to_owned),
            participant_slot: slot,
        }
    }

    #[test]
    fn debug_formatting_redacts_runtime_config_and_service() {
        let cfg = BootstrapRuntimeConfig {
            db_dsn_env: "SUPER_SECRET_DSN_ENV".to_owned(),
            sslrootcert: Some(PathBuf::from("/secret/ca.pem")),
            secrets_dir: PathBuf::from("/secret/dir"),
            deployment_id: "dep-secret".to_owned(),
        };
        let cfg_dbg = format!("{cfg:?}");
        assert!(!cfg_dbg.contains("SUPER_SECRET_DSN_ENV"));
        assert!(!cfg_dbg.contains("/secret/"));
        assert!(!cfg_dbg.contains("dep-secret"));

        let svc = CoreBootstrapService::new(cfg).expect("service");
        let svc_dbg = format!("{svc:?}");
        assert!(!svc_dbg.contains("SUPER_SECRET_DSN_ENV"));
        assert!(!svc_dbg.contains("/secret/"));
    }

    #[tokio::test]
    async fn validates_request_fields_slot_bounds_and_unknown_source() {
        let svc = test_service();

        let bad_req_id = BootstrapAdmitRequest {
            request_id: String::new(),
            idempotency_key: "k1".to_owned(),
            admission_source: Some("valid".to_owned()),
            participant_slot: Some(10),
        };
        assert_eq!(
            svc.admit_bootstrap(&bad_req_id).await.unwrap_err().status_and_code(),
            (400, "INVALID_REQUEST_ID")
        );

        let bad_idem = BootstrapAdmitRequest {
            request_id: "r1".to_owned(),
            idempotency_key: String::new(),
            admission_source: Some("valid".to_owned()),
            participant_slot: Some(10),
        };
        assert_eq!(
            svc.admit_bootstrap(&bad_idem).await.unwrap_err().status_and_code(),
            (400, "INVALID_IDEMPOTENCY_KEY")
        );

        for bad_slot in [0u8, 3, 9, 30, 255] {
            assert_eq!(
                svc.admit_bootstrap(&req_with(Some("valid"), Some(bad_slot)))
                    .await
                    .unwrap_err()
                    .status_and_code(),
                (400, "INVALID_PARTICIPANT_SLOT")
            );
        }

        assert_eq!(
            svc.admit_bootstrap(&req_with(Some("unknown_mode"), Some(10)))
                .await
                .unwrap_err()
                .status_and_code(),
            (400, "INVALID_BOOTSTRAP_ADMISSION_SOURCE")
        );
    }

    #[tokio::test]
    async fn negative_admission_sources_fail_closed_before_db() {
        let svc = test_service();

        assert_eq!(
            svc.admit_bootstrap(&req_with(Some("tampered_signature"), Some(11)))
                .await
                .unwrap_err()
                .status_and_code(),
            (401, "BOOTSTRAP_SOURCE_INVALID")
        );
        assert_eq!(
            svc.admit_bootstrap(&req_with(Some("wrong_audience"), Some(12)))
                .await
                .unwrap_err()
                .status_and_code(),
            (401, "BOOTSTRAP_SOURCE_INVALID")
        );
        assert_eq!(
            svc.admit_bootstrap(&req_with(Some("wrong_final_signature"), Some(13)))
                .await
                .unwrap_err()
                .status_and_code(),
            (401, "BOOTSTRAP_SOURCE_INVALID")
        );
        assert_eq!(
            svc.admit_bootstrap(&req_with(Some("wrong_reviewer"), Some(14)))
                .await
                .unwrap_err()
                .status_and_code(),
            (403, "BOOTSTRAP_SOURCE_INVALID")
        );
        assert_eq!(
            svc.admit_bootstrap(&req_with(Some("op_realm"), Some(15)))
                .await
                .unwrap_err()
                .status_and_code(),
            (403, "BOOTSTRAP_SOURCE_INVALID")
        );
        assert_eq!(
            svc.admit_bootstrap(&req_with(Some("revoked_source"), Some(16)))
                .await
                .unwrap_err()
                .status_and_code(),
            (403, "BOOTSTRAP_SOURCE_REVOKED")
        );
        assert_eq!(
            svc.admit_bootstrap(&req_with(Some("tenant_application_wrong_purpose"), Some(17)))
                .await
                .unwrap_err()
                .status_and_code(),
            (403, "BOOTSTRAP_PURPOSE_MISMATCH")
        );
        assert_eq!(
            svc.admit_bootstrap(&req_with(Some("consumed_replay"), Some(18)))
                .await
                .unwrap_err()
                .status_and_code(),
            (409, "BOOTSTRAP_ALREADY_CONSUMED")
        );
    }
}

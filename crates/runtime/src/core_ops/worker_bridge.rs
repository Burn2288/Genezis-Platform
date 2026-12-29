//! DEV-24 B23-04 Part 2: Real durable DEV-16/17 PostgreSQL Inbox/Outbox
//! `WorkerAdmission` bridge for `genezis-core serve`.
//! Authenticates real DEV-10 access cookies, executes durable PostgreSQL
//! transactions on `dev11_mfa.state` / `dev11_mfa.audit`. Pilot selects the live
//! executor; synthetic execution requires an explicit isolated profile. All
//! external work is commit-gated, outside SQL, with UNKNOWN preserved.
#![allow(dead_code)]

pub(crate) mod restrictions;
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
mod applicant_membership;
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) mod review_message;

use crate::{
    byob::{
        custody::PrivateCustody,
        resources::PendingLiveCredential,
        rotation::{self, ActiveCredentialExpectation},
    },
    command_dispatch::identity_session::SessionGateway,
    effect_outbox::{
        authorization,
        creation::{self, CreateRequest},
        executor::{AdapterOutcome, LiveExecutor, SyntheticExecutor, scenario_for_user},
        model::{Causation, EffectIntent, OperationStatus},
        runner::{self, RunnerError},
    },
    event_inbox::{
        consumers, ingress,
        model::{MembershipStatus, ReceiveDisposition, SyntheticUpdate},
        shared::SyntheticBotAdapter,
    },
    identity::{
        audience::functional_fixture::{FixtureAuthority, FixtureProbe},
        session::{CookiePurpose, PreparedSessionMac, PrivateCookieFrame},
        store::{CookiePreflight, IdentityUnitOfWork},
    },
    mfa::{
        shared::{MfaError, VerifiedActor},
        store as mfa_store,
    },
    postgres::{ConnectionParameters, PostgresConnection, PrimaryTarget, TlsPolicy},
    secret_resolver::{SecretRef, SecretResolver},
};
use genezis_contracts::PositiveInteger;
use serde::{Deserialize, Serialize};
use std::{
    error::Error,
    fmt,
    future::Future,
    path::{Component, Path, PathBuf},
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

const MAX_ID_LEN: usize = 128;
const MAX_NUMERIC_ID_LEN: usize = 32;
const UOW_TIMEOUT: Duration = Duration::from_secs(30);
const DEFAULT_CA_CERT_PATH: &str = "/ca.crt";

#[derive(Clone, Eq, PartialEq)]
pub struct DurableWorkerRuntimeConfig {
    pub db_dsn_env: String,
    pub sslrootcert: Option<PathBuf>,
    pub secrets_dir: PathBuf,
    pub byob_custody_root: PathBuf,
}

impl fmt::Debug for DurableWorkerRuntimeConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DurableWorkerRuntimeConfig([REDACTED])")
    }
}

#[derive(Clone, Debug)]
pub struct DurableWorkerRequest {
    pub op: Option<String>,
    pub actor_slot: Option<u8>,
    pub update_id: Option<u64>,
    pub provider_chat_id: Option<String>,
    pub provider_user_id: Option<String>,
    pub binding_id: Option<String>,
    pub custody_receipt_id: Option<String>,
    pub binding_epoch: Option<u64>,
    pub credential_epoch: Option<u64>,
    pub grant_id: Option<String>,
    pub resource_id: Option<String>,
    pub request_key: Option<String>,
    pub operation_id: Option<String>,
    pub create_effect: Option<bool>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyWorkerWire {
    #[serde(default)]
    op: Option<String>,
    #[serde(default)]
    actor_slot: Option<u8>,
    #[serde(default)]
    update_id: Option<u64>,
    #[serde(default)]
    provider_chat_id: Option<String>,
    #[serde(default)]
    provider_user_id: Option<String>,
    #[serde(default)]
    binding_id: Option<String>,
    #[serde(default)]
    custody_receipt_id: Option<String>,
    #[serde(default)]
    binding_epoch: Option<u64>,
    #[serde(default)]
    credential_epoch: Option<u64>,
    #[serde(default)]
    grant_id: Option<String>,
    #[serde(default)]
    resource_id: Option<String>,
    #[serde(default)]
    request_key: Option<String>,
    #[serde(default)]
    operation_id: Option<String>,
    #[serde(default)]
    create_effect: Option<bool>,
}
/// Closed live wire, no caller update/facts/plan/actor slot/confirmation input.
#[derive(serde::Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct LiveMembershipWire {
    op:String, binding_id:String,custody_receipt_id:String,binding_epoch:u64,credential_epoch:u64,
    resource_id:String,grant_id:String,
    #[serde(default)] rule_json:Option<String>,
    #[serde(default)] rule_id:Option<String>,
    #[serde(default)] rule_version:Option<crate::rules::model::RuleVersion>,
}
impl LiveMembershipWire {
    fn validate(&self)->Result<(),WorkerBridgeError> {
        for id in [&self.binding_id,&self.custody_receipt_id,&self.resource_id,&self.grant_id] {validate_opaque_id(Some(id),"INVALID_LIVE_MEMBERSHIP_SELECTOR")?;}
        if self.binding_epoch==0||self.credential_epoch==0 {return Err(WorkerBridgeError::InvalidRequest("INVALID_LIVE_MEMBERSHIP_EPOCH"));}
        match self.op.as_str() {
            "configure_membership_rule" if self.rule_json.as_ref().is_some_and(|v|!v.is_empty()&&v.len()<=16384)&&self.rule_id.is_none()&&self.rule_version.is_none()=>Ok(()),
            "poll_membership_event" if self.rule_json.is_none()&&self.rule_id.is_some()&&self.rule_version.is_some()=>{validate_opaque_id(self.rule_id.as_deref(),"INVALID_RULE_SELECTOR")?;Ok(())},
            _=>Err(WorkerBridgeError::InvalidRequest("INVALID_LIVE_MEMBERSHIP_COMMAND")),
        }
    }
}
impl<'de> Deserialize<'de> for DurableWorkerRequest {
    fn deserialize<D:serde::Deserializer<'de>>(deserializer:D)->Result<Self,D::Error> {
        let raw=Box::<serde_json::value::RawValue>::deserialize(deserializer)?;
        #[derive(Deserialize)] struct Probe {#[serde(default)] op:Option<String>}
        let probe:Probe=serde_json::from_str(raw.get()).map_err(serde::de::Error::custom)?;
        if matches!(probe.op.as_deref(),Some("configure_membership_rule"|"poll_membership_event")) {
            let wire:LiveMembershipWire=serde_json::from_str(raw.get()).map_err(serde::de::Error::custom)?;
            wire.validate().map_err(serde::de::Error::custom)?;
            // Preserve the existing public Rust DTO/literal API. This private
            // carrier is decoded AGAIN before use; it is configuration/selectors,
            // never a verified event, facts, authority, plan or effect result.
            let carrier=serde_json::to_string(&wire).map_err(serde::de::Error::custom)?;
            return Ok(Self{op:Some(wire.op),actor_slot:None,update_id:None,provider_chat_id:None,provider_user_id:None,
                binding_id:Some(wire.binding_id),custody_receipt_id:Some(wire.custody_receipt_id),binding_epoch:Some(wire.binding_epoch),credential_epoch:Some(wire.credential_epoch),
                grant_id:Some(wire.grant_id),resource_id:Some(wire.resource_id),request_key:Some(carrier),operation_id:None,create_effect:None});
        }
        let old:LegacyWorkerWire=serde_json::from_str(raw.get()).map_err(serde::de::Error::custom)?;
        Ok(Self{op:old.op,actor_slot:old.actor_slot,update_id:old.update_id,provider_chat_id:old.provider_chat_id,provider_user_id:old.provider_user_id,binding_id:old.binding_id,custody_receipt_id:old.custody_receipt_id,binding_epoch:old.binding_epoch,credential_epoch:old.credential_epoch,grant_id:old.grant_id,resource_id:old.resource_id,request_key:old.request_key,operation_id:old.operation_id,create_effect:old.create_effect})
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct DurableWorkerOutcome {
    #[serde(skip_serializing_if="Option::is_none")]
    pub provider_update_id: Option<u64>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub input_id: Option<String>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub rule_id: Option<String>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub rule_version: Option<String>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub evaluation_id: Option<String>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub causal_commit_id: Option<String>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub plan_id: Option<String>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub root_id: Option<String>,
    #[serde(skip_serializing_if="Vec::is_empty")]
    pub operation_ids: Vec<String>,

    pub status: String,
    pub surface: &'static str,
    pub disposition: Option<String>,
    pub inbox_event_id: Option<String>,
    pub consumer_applied_count: usize,
    pub operation_id: Option<String>,
    pub effect_id: Option<String>,
    pub effect_status: Option<String>,
    pub attempt_fence: Option<u64>,
    pub adapter_calls: u64,
    pub audit_receipts: Vec<String>,
    pub external_effects_enabled: bool,
    pub unknown_effect_id: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkerBridgeError {
    InvalidRequest(&'static str),
    Unauthenticated(&'static str),
    Forbidden(&'static str),
    Conflict(&'static str),
    Unavailable(&'static str),
}

impl WorkerBridgeError {
    pub fn http_status(self) -> u16 {
        match self {
            Self::InvalidRequest(_) => 400,
            Self::Unauthenticated(_) => 401,
            Self::Forbidden(_) => 403,
            Self::Conflict(_) => 409,
            Self::Unavailable(_) => 503,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::InvalidRequest(c)
            | Self::Unauthenticated(c)
            | Self::Forbidden(c)
            | Self::Conflict(c)
            | Self::Unavailable(c) => c,
        }
    }
}

impl fmt::Display for WorkerBridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl Error for WorkerBridgeError {}

fn validate_safe_dir_path(path: &Path, code: &'static str) -> Result<(), WorkerBridgeError> {
    if !path.is_absolute()
        || path.as_os_str().is_empty()
        || path.components().any(|c| matches!(c, Component::ParentDir))
    {
        return Err(WorkerBridgeError::InvalidRequest(code));
    }
    Ok(())
}

fn validate_opaque_id<'a>(
    value: Option<&'a str>,
    code: &'static str,
) -> Result<&'a str, WorkerBridgeError> {
    let raw = value.ok_or(WorkerBridgeError::InvalidRequest(code))?;
    if raw.is_empty()
        || raw.len() > MAX_ID_LEN
        || !raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b':'))
    {
        return Err(WorkerBridgeError::InvalidRequest(code));
    }
    Ok(raw)
}

fn validate_request_key(value: &str) -> Result<(), WorkerBridgeError> {
    if value.is_empty()
        || value.len() > MAX_ID_LEN
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    {
        return Err(WorkerBridgeError::InvalidRequest("INVALID_REQUEST_KEY"));
    }
    Ok(())
}

fn validate_provider_chat_id<'a>(value: Option<&'a str>) -> Result<&'a str, WorkerBridgeError> {
    let raw = value.ok_or(WorkerBridgeError::InvalidRequest(
        "INVALID_PROVIDER_CHAT_ID",
    ))?;
    if raw.is_empty()
        || raw.len() > MAX_NUMERIC_ID_LEN
        || raw == "-"
        || !raw
            .bytes()
            .enumerate()
            .all(|(i, b)| b.is_ascii_digit() || (i == 0 && b == b'-'))
    {
        return Err(WorkerBridgeError::InvalidRequest(
            "INVALID_PROVIDER_CHAT_ID",
        ));
    }
    Ok(raw)
}

fn validate_provider_user_id<'a>(value: Option<&'a str>) -> Result<&'a str, WorkerBridgeError> {
    let raw = value.ok_or(WorkerBridgeError::InvalidRequest(
        "INVALID_PROVIDER_USER_ID",
    ))?;
    if raw.is_empty() || raw.len() > MAX_NUMERIC_ID_LEN || !raw.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(WorkerBridgeError::InvalidRequest(
            "INVALID_PROVIDER_USER_ID",
        ));
    }
    Ok(raw)
}

fn fresh_worker_receipt_id(prefix: &str) -> Result<String, WorkerBridgeError> {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes)
        .map_err(|_| WorkerBridgeError::Unavailable("ENTROPY_UNAVAILABLE"))?;
    Ok(format!(
        "{prefix}.{}",
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ))
}

fn map_mfa_error(err: MfaError) -> WorkerBridgeError {
    match err {
        MfaError::InvalidInput => WorkerBridgeError::InvalidRequest("WORKER_INVALID_INPUT"),
        MfaError::Denied | MfaError::Expired | MfaError::Consumed => {
            WorkerBridgeError::Forbidden("WORKER_AUTHORITY_DENIED")
        }
        MfaError::Conflict => WorkerBridgeError::Conflict("WORKER_STATE_CONFLICT"),
        MfaError::NotFound => WorkerBridgeError::Conflict("WORKER_TARGET_NOT_FOUND"),
        MfaError::StorageUnavailable | MfaError::AuthorityUnavailable => {
            WorkerBridgeError::Unavailable("WORKER_STORAGE_UNAVAILABLE")
        }
    }
}

fn map_runner_error(err: RunnerError) -> WorkerBridgeError {
    match err {
        RunnerError::InvalidInput => WorkerBridgeError::InvalidRequest("RUNNER_INVALID_INPUT"),
        RunnerError::Denied | RunnerError::Expired => {
            WorkerBridgeError::Forbidden("RUNNER_AUTHORITY_DENIED")
        }
        RunnerError::Conflict => WorkerBridgeError::Conflict("RUNNER_STATE_CONFLICT"),
        RunnerError::EntropyUnavailable => {
            WorkerBridgeError::Unavailable("RUNNER_ENTROPY_UNAVAILABLE")
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ValidatedReceivePlan {
    actor_slot: u8,
    update: SyntheticUpdate,
    expected: ActiveCredentialExpectation,
    effect_plan: Option<ValidatedEffectPlan>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ValidatedEffectPlan {
    grant_id: String,
    resource_id: String,
    request_key: String,
    provider_user_id: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum ValidatedWorkerCommand {
    ReceiveAndProcess(ValidatedReceivePlan),
    RunEffect {
        actor_slot: u8,
        operation_id: String,
    },
}

fn validate_worker_request(
    req: &DurableWorkerRequest,
) -> Result<ValidatedWorkerCommand, WorkerBridgeError> {
    let actor_slot = req.actor_slot.unwrap_or(0);
    if actor_slot > 3 {
        return Err(WorkerBridgeError::InvalidRequest("INVALID_ACTOR_SLOT"));
    }

    let op = req.op.as_deref().unwrap_or("receive_and_process");
    match op {
        "receive_and_process" => {
            let update_id = req
                .update_id
                .ok_or(WorkerBridgeError::InvalidRequest("MISSING_UPDATE_ID"))?;
            if update_id > i64::MAX as u64 {
                return Err(WorkerBridgeError::InvalidRequest("INVALID_UPDATE_ID"));
            }
            let chat_id = validate_provider_chat_id(req.provider_chat_id.as_deref())?;
            let user_id = validate_provider_user_id(req.provider_user_id.as_deref())?;
            let binding_id = validate_opaque_id(req.binding_id.as_deref(), "MISSING_BINDING_ID")?;
            let custody_receipt_id = validate_opaque_id(
                req.custody_receipt_id.as_deref(),
                "MISSING_CUSTODY_RECEIPT_ID",
            )?;
            let binding_epoch = req
                .binding_epoch
                .filter(|&e| e >= 1)
                .ok_or(WorkerBridgeError::InvalidRequest("INVALID_BINDING_EPOCH"))?;
            let credential_epoch = req.credential_epoch.filter(|&e| e >= 1).ok_or(
                WorkerBridgeError::InvalidRequest("INVALID_CREDENTIAL_EPOCH"),
            )?;

            let update = SyntheticUpdate::MembershipSnapshot {
                update_id,
                provider_chat_id: chat_id.to_owned(),
                provider_user_id: user_id.to_owned(),
                membership: MembershipStatus::Present,
            };
            let encoded = serde_json::to_vec(&update)
                .map_err(|_| WorkerBridgeError::InvalidRequest("INVALID_UPDATE_PAYLOAD"))?;
            let update = ingress::parse_update(&encoded)
                .map_err(|_| WorkerBridgeError::InvalidRequest("INVALID_UPDATE_PAYLOAD"))?;

            let should_create = req
                .create_effect
                .unwrap_or(req.grant_id.is_some() && req.resource_id.is_some());
            let effect_plan = if should_create {
                let grant_id =
                    validate_opaque_id(req.grant_id.as_deref(), "MISSING_GRANT_ID")?.to_owned();
                let resource_id =
                    validate_opaque_id(req.resource_id.as_deref(), "MISSING_RESOURCE_ID")?
                        .to_owned();
                let request_key = req
                    .request_key
                    .clone()
                    .unwrap_or_else(|| format!("dev24-worker-{update_id}"));
                validate_request_key(&request_key)?;
                if scenario_for_user(user_id).is_none() {
                    return Err(WorkerBridgeError::InvalidRequest("UNSUPPORTED_EFFECT_USER"));
                }
                Some(ValidatedEffectPlan {
                    grant_id,
                    resource_id,
                    request_key,
                    provider_user_id: user_id.to_owned(),
                })
            } else {
                None
            };

            Ok(ValidatedWorkerCommand::ReceiveAndProcess(
                ValidatedReceivePlan {
                    actor_slot,
                    update,
                    expected: ActiveCredentialExpectation {
                        binding_id: binding_id.to_owned(),
                        custody_receipt_id: custody_receipt_id.to_owned(),
                        binding_epoch,
                        credential_epoch,
                    },
                    effect_plan,
                },
            ))
        }
        "run_effect" => {
            let operation_id =
                validate_opaque_id(req.operation_id.as_deref(), "MISSING_OPERATION_ID")?.to_owned();
            Ok(ValidatedWorkerCommand::RunEffect {
                actor_slot,
                operation_id,
            })
        }
        _ => Err(WorkerBridgeError::InvalidRequest("UNKNOWN_WORKER_OP")),
    }
}

/// Existing Identity/Session and custody owners implement these narrow ports;
/// no fixture-derived principal or plaintext credential comes from HTTP. A pilot
/// without installed ports fails closed before it can claim or send work.
pub(crate) trait PilotWorkerPorts: Send + Sync {
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    fn control_provider(&self) -> Option<&crate::byob::resources::LiveResourceProvider>;
    fn authenticate<'a>(
        &'a self,
        config: &'a DurableWorkerRuntimeConfig,
        session_cookie: &'a str,
    ) -> Pin<
        Box<
            dyn Future<Output = Result<(IdentityUnitOfWork, VerifiedActor), WorkerBridgeError>>
                + 'a,
        >,
    >;

    fn prepare_credential(
        &self,
        custody: &PrivateCustody,
        state: &crate::byob::model::ByobState,
        authority: &crate::authority::model::AuthorityState,
        actor: &VerifiedActor,
        expected: &ActiveCredentialExpectation,
        uow: &IdentityUnitOfWork,
        clock: &crate::identity::store::DbUtc,
    ) -> Result<PendingLiveCredential, WorkerBridgeError> {
        rotation::prepare_live_credential(custody, state, authority, actor, uow, expected, clock)
            .map_err(|_| WorkerBridgeError::Forbidden("LIVE_CREDENTIAL_NOT_CURRENT"))
    }
}

enum WorkerExecutor {
    Synthetic(SyntheticExecutor),
    Pilot(LiveExecutor),
}
impl WorkerExecutor {
    fn for_profile(
        environment: &str,
        external_effects_enabled: bool,
        api_config: crate::core_ops::telegram_bot_api::TelegramApiConfig,
    ) -> Result<(Self, Option<SyntheticBotAdapter>), WorkerBridgeError> {
        let selected = match environment {
            "synthetic" if !external_effects_enabled => (
                WorkerExecutor::Synthetic(SyntheticExecutor::fixture()),
                Some(SyntheticBotAdapter::fixture()),
            ),
            "pilot" => {
                let client =
                    crate::core_ops::telegram_bot_api::TelegramBotApiClient::new(api_config)
                        .map_err(|_| WorkerBridgeError::Unavailable("LIVE_ADAPTER_UNAVAILABLE"))?;
                (WorkerExecutor::Pilot(LiveExecutor::new(client)), None)
            }
            _ => return Err(WorkerBridgeError::InvalidRequest("INVALID_WORKER_PROFILE")),
        };
        Ok(selected)
    }
    fn is_pilot(&self) -> bool {
        matches!(self, Self::Pilot(_))
    }
    fn calls(&self, effect_id: &str) -> u64 {
        match self {
            Self::Synthetic(executor) => executor.calls(effect_id),
            Self::Pilot(executor) => executor.calls(effect_id),
        }
    }
}

pub struct DurableWorkerService {
    config: DurableWorkerRuntimeConfig,
    custody: PrivateCustody,
    ingress_adapter: Option<SyntheticBotAdapter>,
    executor: WorkerExecutor,
    pilot_ports: Option<Arc<dyn PilotWorkerPorts>>,
    external_effects_enabled: bool,
    database_ref: String,
    admitted_count: AtomicU64,
}

impl fmt::Debug for DurableWorkerService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DurableWorkerService([REDACTED])")
    }
}

impl DurableWorkerService {
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    pub(crate) fn allows_live_restrictions(&self) -> bool {
        self.external_effects_enabled && self.executor.is_pilot() && self.pilot_ports.is_some()
    }

    /// Legacy startup must never silently select the synthetic executor.
    /// S1 supplies validated config.environment()/external_effects_enabled()
    /// through new_with_profile, then installs existing Session/Custody ports.
    pub fn new(config: DurableWorkerRuntimeConfig) -> Result<Self, WorkerBridgeError> {
        Self::new_with_profile(
            config,
            "pilot",
            false,
            crate::core_ops::telegram_bot_api::TelegramApiConfig {
                base_url: "https://api.telegram.org".into(),
                ca_cert_path: None,
                timeout_secs: 5,
            },
        )
    }

    pub fn new_with_profile(
        config: DurableWorkerRuntimeConfig,
        environment: &str,
        external_effects_enabled: bool,
        api_config: crate::core_ops::telegram_bot_api::TelegramApiConfig,
    ) -> Result<Self, WorkerBridgeError> {
        validate_safe_dir_path(&config.secrets_dir, "INVALID_SECRETS_DIR")?;
        validate_safe_dir_path(&config.byob_custody_root, "INVALID_CUSTODY_ROOT")?;
        let (executor, ingress_adapter) =
            WorkerExecutor::for_profile(environment, external_effects_enabled, api_config)?;
        let custody = PrivateCustody::open_core_ops_functional(&config.byob_custody_root)
            .map_err(|_| WorkerBridgeError::Unavailable("BYOB_CUSTODY_UNAVAILABLE"))?;

        Ok(Self {
            config,
            custody,
            ingress_adapter,
            executor,
            pilot_ports: None,
            external_effects_enabled,
            database_ref: if environment=="pilot"{"file:///database_dsn?version=1"}else{"file:///database?version=1"}.into(),
            admitted_count: AtomicU64::new(0),
        })
    }

    /// S1 passes the same validated StaticConfig database_ref used by browser
    /// UOWs, keeping the worker probe/auth/effect paths on the same deployment DB.
    pub fn with_database_ref(mut self,reference:&str)->Result<Self,WorkerBridgeError>{
        SecretRef::parse(reference).map_err(|_|WorkerBridgeError::InvalidRequest("INVALID_WORKER_DATABASE_REF"))?;
        self.database_ref=reference.into();Ok(self)
    }

    pub(crate) fn with_pilot_ports(
        mut self,
        ports: Arc<dyn PilotWorkerPorts>,
    ) -> Result<Self, WorkerBridgeError> {
        if !self.executor.is_pilot() {
            return Err(WorkerBridgeError::InvalidRequest(
                "PILOT_PORTS_PROFILE_MISMATCH",
            ));
        }
        self.pilot_ports = Some(ports);
        Ok(self)
    }

    fn pilot_ports(&self) -> Result<&dyn PilotWorkerPorts, WorkerBridgeError> {
        self.pilot_ports
            .as_deref()
            .ok_or(WorkerBridgeError::Unavailable(
                "PILOT_SESSION_CUSTODY_PORTS_UNAVAILABLE",
            ))
    }

    pub fn admitted_count(&self) -> u64 {
        self.admitted_count.load(Ordering::SeqCst)
    }

    async fn open_connection(
        &self,
    ) -> Result<(PostgresConnection, SecretResolver), WorkerBridgeError> {
        let epoch: PositiveInteger = "1"
            .parse()
            .map_err(|_| WorkerBridgeError::Unavailable("SECRET_EPOCH_INVALID"))?;
        let mut resolver = SecretResolver::open(&self.config.secrets_dir, epoch.clone())
            .map_err(|_| WorkerBridgeError::Unavailable("SECRET_RESOLVER_UNAVAILABLE"))?;
        let db_ref = SecretRef::parse(&self.database_ref)
            .map_err(|_| WorkerBridgeError::Unavailable("DB_SECRET_REF_INVALID"))?;
        let db_secret = resolver
            .resolve(&db_ref, &epoch)
            .map_err(|_| WorkerBridgeError::Unavailable("DB_SECRET_UNAVAILABLE"))?;

        let (host, port, database) =
            db_secret.expose(|raw| -> Result<(String, u16, String), WorkerBridgeError> {
                let parsed = url::Url::parse(raw)
                    .map_err(|_| WorkerBridgeError::Unavailable("DB_SECRET_MALFORMED"))?;
                let host = parsed
                    .host_str()
                    .ok_or(WorkerBridgeError::Unavailable("DB_HOST_MISSING"))?
                    .to_owned();
                let port = parsed
                    .port()
                    .ok_or(WorkerBridgeError::Unavailable("DB_PORT_MISSING"))?;
                let database = parsed
                    .path()
                    .strip_prefix('/')
                    .filter(|db| !db.is_empty())
                    .ok_or(WorkerBridgeError::Unavailable("DB_NAME_MISSING"))?
                    .to_owned();
                Ok((host, port, database))
            })?;

        let target = PrimaryTarget::new(&host, port, &database)
            .map_err(|_| WorkerBridgeError::Unavailable("DB_TARGET_INVALID"))?;
        let ca_path = self
            .config
            .sslrootcert
            .as_deref()
            .unwrap_or_else(|| Path::new(DEFAULT_CA_CERT_PATH));
        let ca_pem = std::fs::read(ca_path)
            .map_err(|_| WorkerBridgeError::Unavailable("TLS_CA_UNAVAILABLE"))?;
        let tls = TlsPolicy::verify_full(&ca_pem)
            .map_err(|_| WorkerBridgeError::Unavailable("TLS_CA_INVALID"))?;
        let params = ConnectionParameters::from_resolved(&db_secret, &target, &tls)
            .map_err(|_| WorkerBridgeError::Unavailable("DB_PARAMS_INVALID"))?;
        let connection = PostgresConnection::connect(params)
            .await
            .map_err(|_| WorkerBridgeError::Unavailable("DB_CONNECT_FAILED"))?;
        Ok((connection, resolver))
    }

    async fn begin_authenticated_uow(
        &self,
        session_cookie: &str,
        actor_slot: u8,
    ) -> Result<(IdentityUnitOfWork, VerifiedActor), WorkerBridgeError> {
        let trimmed_cookie = session_cookie.trim();
        if trimmed_cookie.is_empty() {
            return Err(WorkerBridgeError::Unauthenticated("MISSING_SESSION_COOKIE"));
        }

        if self.executor.is_pilot() {
            let (uow, actor) = self
                .pilot_ports()?
                .authenticate(&self.config, trimmed_cookie)
                .await?;
            if !actor.matches_uow(&uow)
                || actor.purpose() != crate::identity::session::SessionPurpose::Standard
            {
                return Err(WorkerBridgeError::Unauthenticated(
                    "PILOT_ACTOR_UOW_MISMATCH",
                ));
            }
            return Ok((uow, actor));
        }

        let authority = FixtureAuthority::dev13_participant(actor_slot)
            .map_err(|_| WorkerBridgeError::InvalidRequest("INVALID_ACTOR_SLOT"))?;
        let subject = authority
            .verify_case(FixtureProbe::Valid)
            .map_err(|_| WorkerBridgeError::Unauthenticated("IDENTITY_SOURCE_UNAVAILABLE"))?;
        let ingress = Arc::new(
            authority
                .ingress()
                .map_err(|_| WorkerBridgeError::Unauthenticated("IDENTITY_INGRESS_UNAVAILABLE"))?,
        );

        let preflight = CookiePreflight::from_ingress(&ingress)
            .map_err(|_| WorkerBridgeError::Unauthenticated("COOKIE_PREFLIGHT_FAILED"))?;
        let frame = PrivateCookieFrame::decode(trimmed_cookie, CookiePurpose::Access)
            .map_err(|_| WorkerBridgeError::Unauthenticated("INVALID_SESSION_COOKIE"))?;

        let (connection, mut resolver) = self.open_connection().await?;
        let mac_service = PreparedSessionMac::prepare(preflight, &mut resolver)
            .map_err(|_| WorkerBridgeError::Unauthenticated("SESSION_MAC_UNAVAILABLE"))?;

        let deadline = tokio::time::Instant::now() + UOW_TIMEOUT;
        let mut uow = IdentityUnitOfWork::begin_core_ops_functional(connection, deadline)
            .await
            .map_err(|_| WorkerBridgeError::Unavailable("UOW_BEGIN_FAILED"))?;
        let sources = uow
            .lock_identity_sources(&subject)
            .await
            .map_err(|_| WorkerBridgeError::Unauthenticated("IDENTITY_SOURCES_UNAVAILABLE"))?;
        let session = uow
            .lock_session(frame.session_id().as_str())
            .await
            .map_err(|_| WorkerBridgeError::Unavailable("SESSION_LOCK_FAILED"))?
            .ok_or(WorkerBridgeError::Unauthenticated("SESSION_NOT_FOUND"))?;
        let clock = uow
            .db_utc()
            .await
            .map_err(|_| WorkerBridgeError::Unavailable("DB_CLOCK_FAILED"))?;
        let cookie_config = uow
            .cookie_configuration(&sources, &ingress)
            .map_err(|_| WorkerBridgeError::Unauthenticated("COOKIE_CONFIG_INVALID"))?;
        let ctx = SessionGateway::unavailable()
            .authenticate_current(
                &uow,
                &sources,
                &session,
                &clock,
                Arc::clone(&ingress),
                &frame,
                &mac_service,
                &cookie_config,
            )
            .map_err(|_| WorkerBridgeError::Unauthenticated("SESSION_AUTH_FAILED"))?;
        let actor = ctx
            .mfa_actor(&uow)
            .map_err(|_| WorkerBridgeError::Unauthenticated("MFA_ACTOR_FAILED"))?;
        Ok((uow, actor))
    }

    /// Lightweight read-only probe verifying `dev11_mfa.state` accessibility
    /// over real TLS PostgreSQL without mutating any DB state.
    pub async fn probe_durable_worker_ready(&self) -> Result<(), WorkerBridgeError> {
        if self.executor.is_pilot() {
            self.pilot_ports()?;
        }
        let (mut connection, _resolver) = self.open_connection().await?;
        let query_res = {
            let pg = connection
                .connection_mut()
                .map_err(|_| WorkerBridgeError::Unavailable("DB_CONNECTION_CLOSED"))?;
            sqlx::query_scalar::<_, i64>(
                "SELECT version FROM dev11_mfa.state WHERE id = 'isolated-functional'",
            )
            .fetch_optional(pg)
            .await
        };
        let _ = connection.close().await;
        query_res.map_err(|_| WorkerBridgeError::Unavailable("MFA_STATE_PROBE_FAILED"))?;
        Ok(())
    }

    pub async fn execute(
        &self,
        session_cookie: &str,
        req: &DurableWorkerRequest,
    ) -> Result<DurableWorkerOutcome, WorkerBridgeError> {
        if session_cookie.trim().is_empty() {
            return Err(WorkerBridgeError::Unauthenticated("MISSING_SESSION_COOKIE"));
        }
        if self.executor.is_pilot() {
            self.pilot_ports()?;
            if !self.external_effects_enabled {
                return Err(WorkerBridgeError::Forbidden("EXTERNAL_EFFECTS_DISABLED"));
            }
            if matches!(req.op.as_deref(),Some("configure_membership_rule"|"poll_membership_event")) {
                return self.execute_live_membership(session_cookie,req).await;
            }
            // Client-created SyntheticUpdate is never Telegram ingress evidence.
            if req.actor_slot.is_some() {
                return Err(WorkerBridgeError::InvalidRequest(
                    "PILOT_ACTOR_SLOT_FORBIDDEN",
                ));
            }
            if matches!(
                req.op.as_deref(),
                Some(
                    "queue_approve_join_request"
                        | "queue_decline_join_request"
                        | "queue_restrict_chat_member"
                )
            ) {
                return self.queue_live_effect(session_cookie, req).await;
            }
            if req.op.as_deref() != Some("run_effect") {
                return Err(WorkerBridgeError::InvalidRequest(
                    "PILOT_REQUIRES_DURABLE_EFFECT",
                ));
            }
        }
        let command = validate_worker_request(req)?;
        match command {
            ValidatedWorkerCommand::ReceiveAndProcess(plan) => {
                self.execute_receive_and_process(session_cookie, plan).await
            }
            ValidatedWorkerCommand::RunEffect {
                actor_slot,
                operation_id,
            } => {
                self.run_effect_lifecycle(
                    session_cookie,
                    actor_slot,
                    &operation_id,
                    None,
                    None,
                    0,
                    Vec::new(),
                )
                .await
            }
        }
    }

    /// The existing WorkerAdmission HTTP route supplies current authenticated
    /// cookie/CSRF. This queues canonical intent in the normal Outbox UOW; it
    /// never directly invokes Telegram. Manual restrict has an explicit 300s
    /// FUNCTIONAL_TEST duration, not a synthetic scenario or permanent ban.
    async fn queue_live_effect(
        &self,
        cookie: &str,
        request: &DurableWorkerRequest,
    ) -> Result<DurableWorkerOutcome, WorkerBridgeError> {
        use crate::effect_outbox::model::LiveAction;
        let user = request
            .provider_user_id
            .as_deref()
            .filter(|v| v.parse::<u64>().ok().is_some_and(|id| id > 0))
            .ok_or(WorkerBridgeError::InvalidRequest(
                "INVALID_PROVIDER_USER_ID",
            ))?;
        let action = match request.op.as_deref() {
            Some("queue_approve_join_request") => LiveAction::ApproveJoinRequest,
            Some("queue_decline_join_request") => LiveAction::DeclineJoinRequest,
            Some("queue_restrict_chat_member") => LiveAction::RestrictChatMember {
                duration_seconds: 300,
            },
            _ => return Err(WorkerBridgeError::InvalidRequest("INVALID_LIVE_ACTION")),
        };
        let req = CreateRequest {
            request_key: request
                .request_key
                .clone()
                .ok_or(WorkerBridgeError::InvalidRequest("MISSING_REQUEST_KEY"))?,
            intent: EffectIntent::Live {
                provider_user_id: user.into(),
                action,
            },
            causation: None,
        };
        req.validate().map_err(map_mfa_error)?;
        let grant = validate_opaque_id(request.grant_id.as_deref(), "MISSING_GRANT_ID")?;
        let resource = validate_opaque_id(request.resource_id.as_deref(), "MISSING_RESOURCE_ID")?;
        let (mut uow, actor) = self.begin_authenticated_uow(cookie, 0).await?;
        let clock = uow
            .db_utc()
            .await
            .map_err(|_| WorkerBridgeError::Unavailable("DB_CLOCK_FAILED"))?;
        let mut locked = mfa_store::lock(&mut uow, &actor)
            .await
            .map_err(map_mfa_error)?;
        let current_resource=locked.state.byob.resources.records.get(resource).ok_or(WorkerBridgeError::Forbidden("RESOURCE_NOT_CURRENT"))?;
        if !crate::effect_outbox::executor::live_rights_allow(&req.intent,&current_resource.rights){return Err(WorkerBridgeError::Forbidden("LIVE_BOT_RIGHTS_INSUFFICIENT"))}
        let digest = creation::normalized_digest(&req).map_err(map_mfa_error)?;
        if matches!(
            &req.intent,
            EffectIntent::Live {
                action: LiveAction::ApproveJoinRequest | LiveAction::DeclineJoinRequest,
                ..
            }
        ) {
            let g = locked
                .state
                .authority
                .grants
                .get(grant)
                .ok_or(WorkerBridgeError::Forbidden("ACCESS_GRANT_REQUIRED"))?;
            if !g
                .actions
                .contains(&crate::authority::model::Action::AccessManage)
            {
                return Err(WorkerBridgeError::Forbidden("ACCESS_GRANT_REQUIRED"));
            }
        }
        let permit = authorization::for_creation(
            &locked.state.authority,
            &locked.state.byob,
            &locked.state.event_inbox,
            &self.custody,
            &actor,
            &uow,
            grant,
            resource,
            &req.intent,
            &digest,
            None,
            &clock,
        )
        .map_err(|_| WorkerBridgeError::Forbidden("EFFECT_CREATE_DENIED"))?;
        let created = creation::create(
            &mut locked.state.effect_outbox,
            &locked.state.event_inbox,
            &req,
            &permit,
            &uow,
            &clock,
        )
        .map_err(map_mfa_error)?;
        let (completion, receipt) = mfa_store::write(
            &mut uow,
            &actor,
            locked,
            "LIVE_WORKER_EFFECT_QUEUE",
            fresh_worker_receipt_id("live-queue")?,
        )
        .await
        .map_err(map_mfa_error)?;
        uow.commit_mfa(completion)
            .await
            .map_err(|_| WorkerBridgeError::Unavailable("UOW_COMMIT_FAILED"))?;
        Ok(DurableWorkerOutcome {
            provider_update_id:None,
            input_id:None,
            rule_id:None,
            rule_version:None,
            evaluation_id:None,
            causal_commit_id:None,
            plan_id:None,
            root_id:None,
            operation_ids:Vec::new(),
            status: "QUEUED".into(),
            surface: "WorkerAdmission",
            disposition: None,
            inbox_event_id: None,
            consumer_applied_count: 0,
            operation_id: Some(created.operation_id),
            effect_id: Some(created.effect_id),
            effect_status: Some("QUEUED".into()),
            attempt_fence: None,
            adapter_calls: 0,
            audit_receipts: vec![receipt],
            external_effects_enabled: self.external_effects_enabled,
            unknown_effect_id: None,
        })
    }

    async fn execute_receive_and_process(
        &self,
        session_cookie: &str,
        plan: ValidatedReceivePlan,
    ) -> Result<DurableWorkerOutcome, WorkerBridgeError> {
        let mut audit_receipts: Vec<String> = Vec::new();

        // UOW #1: Durable DEV-16 event_inbox::ingress::receive
        let (receive_out, event_digest) = {
            let (mut uow, actor) = self
                .begin_authenticated_uow(session_cookie, plan.actor_slot)
                .await?;
            let clock = uow
                .db_utc()
                .await
                .map_err(|_| WorkerBridgeError::Unavailable("DB_CLOCK_FAILED"))?;
            let mut locked = mfa_store::lock(&mut uow, &actor)
                .await
                .map_err(map_mfa_error)?;
            let resolved = self
                .ingress_adapter
                .as_ref()
                .ok_or(WorkerBridgeError::Forbidden("SYNTHETIC_INGRESS_DISABLED"))?
                .resolve(
                    &locked.state.byob,
                    &locked.state.authority,
                    &self.custody,
                    &actor,
                    &uow,
                    plan.expected,
                    plan.update.provider_chat_id(),
                    &clock,
                )
                .map_err(map_mfa_error)?;
            let receive_out = ingress::receive(
                &mut locked.state.event_inbox,
                &resolved,
                plan.update,
                &uow,
                &clock,
            )
            .map_err(map_mfa_error)?;
            let event_digest = locked
                .state
                .event_inbox
                .records
                .get(&receive_out.event_id)
                .map(|r| r.normalized_digest.clone())
                .ok_or(WorkerBridgeError::Conflict("INBOX_RECORD_MISSING"))?;
            let receipt_id = fresh_worker_receipt_id("dev24-worker-rx")?;
            let (completion, saved_receipt) = mfa_store::write(
                &mut uow,
                &actor,
                locked,
                "DEV24_WORKER_INBOX_RECEIVE",
                receipt_id,
            )
            .await
            .map_err(map_mfa_error)?;
            uow.commit_mfa(completion)
                .await
                .map_err(|_| WorkerBridgeError::Unavailable("UOW_COMMIT_FAILED"))?;
            audit_receipts.push(saved_receipt);
            (receive_out, event_digest)
        };

        match receive_out.disposition {
            ReceiveDisposition::Duplicate => {
                self.admitted_count.fetch_add(1, Ordering::SeqCst);
                return Ok(DurableWorkerOutcome {
            provider_update_id:None,
            input_id:None,
            rule_id:None,
            rule_version:None,
            evaluation_id:None,
            causal_commit_id:None,
            plan_id:None,
            root_id:None,
            operation_ids:Vec::new(),
                    status: "DUPLICATE".to_owned(),
                    surface: "WorkerAdmission",
                    disposition: Some("DUPLICATE".to_owned()),
                    inbox_event_id: Some(receive_out.event_id),
                    consumer_applied_count: 0,
                    operation_id: None,
                    effect_id: None,
                    effect_status: None,
                    attempt_fence: None,
                    adapter_calls: 0,
                    audit_receipts,
                    external_effects_enabled: false,
                    unknown_effect_id: None,
                });
            }
            ReceiveDisposition::Quarantined => {
                self.admitted_count.fetch_add(1, Ordering::SeqCst);
                return Ok(DurableWorkerOutcome {
            provider_update_id:None,
            input_id:None,
            rule_id:None,
            rule_version:None,
            evaluation_id:None,
            causal_commit_id:None,
            plan_id:None,
            root_id:None,
            operation_ids:Vec::new(),
                    status: "QUARANTINED".to_owned(),
                    surface: "WorkerAdmission",
                    disposition: Some("QUARANTINED".to_owned()),
                    inbox_event_id: Some(receive_out.event_id),
                    consumer_applied_count: 0,
                    operation_id: None,
                    effect_id: None,
                    effect_status: None,
                    attempt_fence: None,
                    adapter_calls: 0,
                    audit_receipts,
                    external_effects_enabled: false,
                    unknown_effect_id: None,
                });
            }
            ReceiveDisposition::Received => {}
        }

        // UOW #2: Durable DEV-16 event_inbox::consumers::process (budget = 2)
        let consumer_applied_count = {
            let (mut uow, actor) = self
                .begin_authenticated_uow(session_cookie, plan.actor_slot)
                .await?;
            let clock = uow
                .db_utc()
                .await
                .map_err(|_| WorkerBridgeError::Unavailable("DB_CLOCK_FAILED"))?;
            let mut locked = mfa_store::lock(&mut uow, &actor)
                .await
                .map_err(map_mfa_error)?;
            let saved = locked
                .state
                .event_inbox
                .records
                .get(&receive_out.event_id)
                .cloned()
                .ok_or(WorkerBridgeError::Conflict("INBOX_RECORD_MISSING"))?;
            let pin = &saved.coordinates;
            let expected = ActiveCredentialExpectation {
                binding_id: pin.binding_id.clone(),
                custody_receipt_id: pin.custody_receipt_id.clone(),
                binding_epoch: pin.binding_epoch,
                credential_epoch: pin.credential_epoch,
            };
            let resolved = self
                .ingress_adapter
                .as_ref()
                .ok_or(WorkerBridgeError::Forbidden("SYNTHETIC_INGRESS_DISABLED"))?
                .resolve(
                    &locked.state.byob,
                    &locked.state.authority,
                    &self.custody,
                    &actor,
                    &uow,
                    expected,
                    &pin.provider_chat_id,
                    &clock,
                )
                .map_err(map_mfa_error)?;
            resolved
                .ensure_for(pin, &uow, &clock)
                .map_err(map_mfa_error)?;
            let processed = consumers::process(
                &mut locked.state.event_inbox,
                &resolved,
                &receive_out.event_id,
                2,
                &uow,
                &clock,
            )
            .map_err(|_| WorkerBridgeError::Forbidden("INBOX_CONSUMER_DENIED"))?;
            let applied = processed.applied.len();
            let receipt_id = fresh_worker_receipt_id("dev24-worker-proc")?;
            let (completion, saved_receipt) = mfa_store::write(
                &mut uow,
                &actor,
                locked,
                "DEV24_WORKER_INBOX_PROCESS",
                receipt_id,
            )
            .await
            .map_err(map_mfa_error)?;
            uow.commit_mfa(completion)
                .await
                .map_err(|_| WorkerBridgeError::Unavailable("UOW_COMMIT_FAILED"))?;
            audit_receipts.push(saved_receipt);
            applied
        };

        let Some(effect_plan) = plan.effect_plan else {
            self.admitted_count.fetch_add(1, Ordering::SeqCst);
            return Ok(DurableWorkerOutcome {
            provider_update_id:None,
            input_id:None,
            rule_id:None,
            rule_version:None,
            evaluation_id:None,
            causal_commit_id:None,
            plan_id:None,
            root_id:None,
            operation_ids:Vec::new(),
                status: "PROCESSED".to_owned(),
                surface: "WorkerAdmission",
                disposition: Some("ACCEPTED".to_owned()),
                inbox_event_id: Some(receive_out.event_id),
                consumer_applied_count,
                operation_id: None,
                effect_id: None,
                effect_status: None,
                attempt_fence: None,
                adapter_calls: 0,
                audit_receipts,
                external_effects_enabled: false,
                unknown_effect_id: None,
            });
        };

        // UOW #3: Durable DEV-17 effect_outbox::creation::create
        let created = {
            let create_req = CreateRequest {
                request_key: effect_plan.request_key,
                intent: EffectIntent::SyntheticModeration {
                    provider_user_id: effect_plan.provider_user_id,
                },
                causation: Some(Causation {
                    event_id: receive_out.event_id.clone(),
                    normalized_digest: event_digest,
                }),
            };
            let encoded = serde_json::to_vec(&create_req)
                .map_err(|_| WorkerBridgeError::InvalidRequest("INVALID_CREATE_REQUEST"))?;
            let parsed_req = creation::parse_request(&encoded).map_err(map_mfa_error)?;
            let digest = creation::normalized_digest(&parsed_req).map_err(map_mfa_error)?;

            let (mut uow, actor) = self
                .begin_authenticated_uow(session_cookie, plan.actor_slot)
                .await?;
            let clock = uow
                .db_utc()
                .await
                .map_err(|_| WorkerBridgeError::Unavailable("DB_CLOCK_FAILED"))?;
            let mut locked = mfa_store::lock(&mut uow, &actor)
                .await
                .map_err(map_mfa_error)?;
            let permit = authorization::for_creation(
                &locked.state.authority,
                &locked.state.byob,
                &locked.state.event_inbox,
                &self.custody,
                &actor,
                &uow,
                &effect_plan.grant_id,
                &effect_plan.resource_id,
                &parsed_req.intent,
                &digest,
                parsed_req.causation.as_ref(),
                &clock,
            )
            .map_err(|_| WorkerBridgeError::Forbidden("EFFECT_CREATE_DENIED"))?;
            let created = creation::create(
                &mut locked.state.effect_outbox,
                &locked.state.event_inbox,
                &parsed_req,
                &permit,
                &uow,
                &clock,
            )
            .map_err(map_mfa_error)?;
            let receipt_id = fresh_worker_receipt_id("dev24-worker-create")?;
            let (completion, saved_receipt) = mfa_store::write(
                &mut uow,
                &actor,
                locked,
                "DEV24_WORKER_EFFECT_CREATE",
                receipt_id,
            )
            .await
            .map_err(map_mfa_error)?;
            uow.commit_mfa(completion)
                .await
                .map_err(|_| WorkerBridgeError::Unavailable("UOW_COMMIT_FAILED"))?;
            audit_receipts.push(saved_receipt);
            created
        };

        self.run_effect_lifecycle(
            session_cookie,
            plan.actor_slot,
            &created.operation_id,
            Some("ACCEPTED".to_owned()),
            Some(receive_out.event_id),
            consumer_applied_count,
            audit_receipts,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    async fn run_effect_lifecycle(
        &self,
        session_cookie: &str,
        actor_slot: u8,
        operation_id: &str,
        disposition: Option<String>,
        inbox_event_id: Option<String>,
        consumer_applied_count: usize,
        mut audit_receipts: Vec<String>,
    ) -> Result<DurableWorkerOutcome, WorkerBridgeError> {
        // UOW #4: Durable DEV-17 runner::claim (refuses resend of Confirmed/Unknown)
        let prepared = {
            let (mut uow, actor) = self
                .begin_authenticated_uow(session_cookie, actor_slot)
                .await?;
            let clock = uow
                .db_utc()
                .await
                .map_err(|_| WorkerBridgeError::Unavailable("DB_CLOCK_FAILED"))?;
            let mut locked = mfa_store::lock(&mut uow, &actor)
                .await
                .map_err(map_mfa_error)?;
            if let Some(existing_op) = locked.state.effect_outbox.operations.get(operation_id) {
                if matches!(
                    existing_op.status,
                    OperationStatus::Confirmed | OperationStatus::Unknown
                ) {
                    return Err(WorkerBridgeError::Conflict("OPERATION_TERMINAL_OR_UNKNOWN"));
                }
            }
            if self.executor.is_pilot() {
                if let Some(reason) = runner::live_claim_blocker(
                    &locked.state.effect_outbox, operation_id, &actor, &uow, &clock,
                ).map_err(map_runner_error)? {
                    uow.rollback().await.map_err(|_| WorkerBridgeError::Unavailable("UOW_ROLLBACK_FAILED"))?;
                    return Err(WorkerBridgeError::Conflict(reason));
                }
            }
            let prepared = runner::claim(
                &mut locked.state.effect_outbox,
                operation_id,
                &actor,
                &uow,
                &clock,
            )
            .map_err(map_runner_error)?;
            let receipt_id = fresh_worker_receipt_id("dev24-worker-claim")?;
            let (completion, saved_receipt) = mfa_store::write(
                &mut uow,
                &actor,
                locked,
                "DEV24_WORKER_EFFECT_CLAIM",
                receipt_id,
            )
            .await
            .map_err(map_mfa_error)?;
            uow.commit_mfa(completion)
                .await
                .map_err(|_| WorkerBridgeError::Unavailable("UOW_COMMIT_FAILED"))?;
            audit_receipts.push(saved_receipt);
            prepared
        };

        // UOW #5: Reauthorize + kill switch + runner::start_send + CommitReceipt release
        let (committed_work, live_credential) = {
            let (mut uow, actor) = self
                .begin_authenticated_uow(session_cookie, actor_slot)
                .await?;
            let clock = uow
                .db_utc()
                .await
                .map_err(|_| WorkerBridgeError::Unavailable("DB_CLOCK_FAILED"))?;
            let mut locked = mfa_store::lock(&mut uow, &actor)
                .await
                .map_err(map_mfa_error)?;
            let op = locked
                .state
                .effect_outbox
                .operations
                .get(operation_id)
                .cloned()
                .ok_or(WorkerBridgeError::Conflict("OPERATION_NOT_FOUND"))?;
            let effect = locked
                .state
                .effect_outbox
                .effects
                .get(&op.effect_id)
                .cloned()
                .ok_or(WorkerBridgeError::Conflict("EFFECT_NOT_FOUND"))?;

            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            {
                let pin=&effect.authority.coordinates;
                if !super::ft_projects::external_allowed(&locked.state,&pin.project_id,&pin.resource_id,
                    op.created_at,clock.value().timestamp()) {
                    return Err(WorkerBridgeError::Conflict("FT_PROJECT_PAUSED"));
                }
            }
            let permit = authorization::for_dispatch(
                &effect,
                &locked.state.authority,
                &locked.state.byob,
                &locked.state.event_inbox,
                &self.custody,
                &actor,
                &uow,
                &clock,
            );
            let kill =
                crate::rule_automation::kill::ensure_effect(&locked.state.automation_kill, &effect);

            match (permit, kill) {
                (Ok(permit), Ok(())) if restrictions::current(&locked.state, &effect,
                    clock.value().timestamp(), self.executor.is_pilot()) => {
                    let live_credential = if self.executor.is_pilot() {
                        let coordinates = &effect.authority.coordinates;
                        let expected = ActiveCredentialExpectation {
                            binding_id: coordinates.binding_id.clone(),
                            custody_receipt_id: coordinates.custody_receipt_id.clone(),
                            binding_epoch: coordinates.binding_epoch,
                            credential_epoch: coordinates.credential_epoch,
                        };
                        // Existing current owner/binding/receipt/epochs gate,
                        // independently of the installed custody read port.
                        rotation::resolve_active(
                            &self.custody,
                            &locked.state.byob,
                            &locked.state.authority,
                            &actor,
                            &uow,
                            &expected,
                            &clock,
                        )
                        .map_err(|_| WorkerBridgeError::Forbidden("LIVE_CREDENTIAL_NOT_CURRENT"))?;
                        let binding = locked
                            .state
                            .byob
                            .bindings
                            .get(&coordinates.binding_id)
                            .ok_or(WorkerBridgeError::Forbidden("LIVE_BINDING_UNAVAILABLE"))?;
                        let credential = self.pilot_ports()?.prepare_credential(
                            &self.custody,
                            &locked.state.byob,
                            &locked.state.authority,
                            &actor,
                            &expected,
                            &uow,
                            &clock,
                        )?;
                        credential.ensure_for(binding, &uow).map_err(|_| {
                            WorkerBridgeError::Forbidden("LIVE_CREDENTIAL_PIN_MISMATCH")
                        })?;
                        Some(credential)
                    } else {
                        None
                    };
                    let pending = runner::start_send(
                        &mut locked.state.effect_outbox,
                        &prepared.attempt,
                        &permit,
                        &locked.state.automation_kill,
                        &actor,
                        &uow,
                        &clock,
                    )
                    .map_err(map_runner_error)?;
                    let pending = if self.executor.is_pilot() {
                        pending
                            .for_live_effect(&effect, &permit, &locked.state.byob, &uow, &clock)
                            .map_err(map_mfa_error)?
                    } else {
                        pending
                    };
                    restrictions::project(&mut locked.state, &effect.id, OperationStatus::Running, clock.value().timestamp());
                    let receipt_id = fresh_worker_receipt_id("dev24-worker-start")?;
                    let (completion, saved_receipt) = mfa_store::write(
                        &mut uow,
                        &actor,
                        locked,
                        "DEV24_WORKER_EFFECT_START_SEND",
                        receipt_id,
                    )
                    .await
                    .map_err(map_mfa_error)?;
                    let commit_receipt = uow
                        .commit_mfa(completion)
                        .await
                        .map_err(|_| WorkerBridgeError::Unavailable("UOW_COMMIT_FAILED"))?;
                    audit_receipts.push(saved_receipt);
                    let credential = live_credential
                        .map(|credential| {
                            credential.release(&commit_receipt).map_err(|_| {
                                WorkerBridgeError::Forbidden("CREDENTIAL_COMMIT_RELEASE_DENIED")
                            })
                        })
                        .transpose()?;
                    let work = pending
                        .release(&commit_receipt)
                        .map_err(|_| WorkerBridgeError::Forbidden("COMMIT_RELEASE_DENIED"))?;
                    (work, credential)
                }
                _ => {
                    let cancelled = runner::cancel_unsent(
                        &mut locked.state.effect_outbox,
                        &op.id,
                        op.version,
                        &actor,
                        &uow,
                        &clock,
                    )
                    .map_err(map_runner_error)?;
                    restrictions::project(&mut locked.state, &effect.id, OperationStatus::Cancelled, clock.value().timestamp());
                    let receipt_id = fresh_worker_receipt_id("dev24-worker-cancel")?;
                    let (completion, saved_receipt) = mfa_store::write(
                        &mut uow,
                        &actor,
                        locked,
                        "DEV24_WORKER_EFFECT_CANCEL_UNSENT",
                        receipt_id,
                    )
                    .await
                    .map_err(map_mfa_error)?;
                    uow.commit_mfa(completion)
                        .await
                        .map_err(|_| WorkerBridgeError::Unavailable("UOW_COMMIT_FAILED"))?;
                    audit_receipts.push(saved_receipt);
                    self.admitted_count.fetch_add(1, Ordering::SeqCst);
                    let adapter_calls = self.executor.calls(&cancelled.effect_id);
                    return Ok(DurableWorkerOutcome {
            provider_update_id:None,
            input_id:None,
            rule_id:None,
            rule_version:None,
            evaluation_id:None,
            causal_commit_id:None,
            plan_id:None,
            root_id:None,
            operation_ids:Vec::new(),
                        status: "EFFECT_BLOCKED".to_owned(),
                        surface: "WorkerAdmission",
                        disposition,
                        inbox_event_id,
                        consumer_applied_count,
                        operation_id: Some(cancelled.id),
                        effect_id: Some(cancelled.effect_id),
                        effect_status: Some("CANCELLED".to_owned()),
                        attempt_fence: Some(prepared.attempt.fence),
                        adapter_calls,
                        audit_receipts,
                        external_effects_enabled: false,
                        unknown_effect_id: None,
                    });
                }
            }
        };

        // OUTSIDE SQL: both work and credential were released by the same
        // confirmed SEND_STARTED commit. No fallback or automatic resend.
        let exec_receipt = match (&self.executor, live_credential) {
            (WorkerExecutor::Synthetic(executor), None) => {
                executor.execute(committed_work).map_err(map_mfa_error)?
            }
            (WorkerExecutor::Pilot(executor), Some(credential)) => credential
                .expose(|token| {
                    executor.execute(committed_work, token, &|| {
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .ok()
                            .and_then(|duration| i64::try_from(duration.as_secs()).ok())
                            .unwrap_or(i64::MAX)
                    })
                })
                .map_err(|_| WorkerBridgeError::Forbidden("LIVE_CREDENTIAL_INVALID"))?
                .map_err(map_mfa_error)?,
            _ => {
                return Err(WorkerBridgeError::Forbidden(
                    "EXECUTOR_CREDENTIAL_PROFILE_MISMATCH",
                ));
            }
        };
        let outcome_label = match exec_receipt.outcome() {
            AdapterOutcome::Confirmed => "CONFIRMED",
            AdapterOutcome::TemporaryNonApplication => "TEMPORARY_NON_APPLICATION",
            AdapterOutcome::AmbiguousPossibleExecution => "UNKNOWN",
        };

        // UOW #6: Durable fenced completion via runner::complete
        let completed_op = {
            let (mut uow, actor) = self
                .begin_authenticated_uow(session_cookie, actor_slot)
                .await?;
            let clock = uow
                .db_utc()
                .await
                .map_err(|_| WorkerBridgeError::Unavailable("DB_CLOCK_FAILED"))?;
            let mut locked = mfa_store::lock(&mut uow, &actor)
                .await
                .map_err(map_mfa_error)?;
            let completed_op = runner::complete(
                &mut locked.state.effect_outbox,
                &exec_receipt,
                &actor,
                &uow,
                &clock,
            )
            .map_err(map_runner_error)?;
            restrictions::project(&mut locked.state, &completed_op.effect_id, completed_op.status, clock.value().timestamp());
            let receipt_id = fresh_worker_receipt_id("dev24-worker-done")?;
            let (completion, saved_receipt) = mfa_store::write(
                &mut uow,
                &actor,
                locked,
                "DEV24_WORKER_EFFECT_COMPLETE",
                receipt_id,
            )
            .await
            .map_err(map_mfa_error)?;
            uow.commit_mfa(completion)
                .await
                .map_err(|_| WorkerBridgeError::Unavailable("UOW_COMMIT_FAILED"))?;
            audit_receipts.push(saved_receipt);
            completed_op
        };

        self.admitted_count.fetch_add(1, Ordering::SeqCst);
        let adapter_calls = self.executor.calls(&completed_op.effect_id);
        let unknown_effect_id = if completed_op.status == OperationStatus::Unknown {
            Some(completed_op.effect_id.clone())
        } else {
            None
        };
        let status = if inbox_event_id.is_some() {
            "PROCESSED".to_owned()
        } else {
            "EFFECT_EXECUTED".to_owned()
        };

        Ok(DurableWorkerOutcome {
            provider_update_id:None,
            input_id:None,
            rule_id:None,
            rule_version:None,
            evaluation_id:None,
            causal_commit_id:None,
            plan_id:None,
            root_id:None,
            operation_ids:Vec::new(),
            status,
            surface: "WorkerAdmission",
            disposition,
            inbox_event_id,
            consumer_applied_count,
            operation_id: Some(completed_op.id),
            effect_id: Some(completed_op.effect_id),
            effect_status: Some(outcome_label.to_owned()),
            attempt_fence: Some(prepared.attempt.fence),
            adapter_calls,
            audit_receipts,
            external_effects_enabled: self.external_effects_enabled,
            unknown_effect_id,
        })
    }
}

// Restricted snapshots have no rule input. Their committed observation is terminal.
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
fn terminal_membership(out: DurableWorkerOutcome) -> Result<DurableWorkerOutcome, WorkerBridgeError> {
    match out.status.as_str() {
        "POLICY_EVALUATED" | "EVALUATION_REPLAY" => Ok(out),
        "MEMBERSHIP_OBSERVED" if out.provider_update_id.is_some()
            && out.inbox_event_id.as_ref().is_some_and(|id| !id.is_empty())
            && out.audit_receipts.last().is_some_and(|id| !id.is_empty()) => Ok(out),
        _ => Err(WorkerBridgeError::Conflict("FT_UPDATE_HELD")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    #[test]
    fn ft_command_ack_requires_terminal_membership() {
        let mut observed = live_policy_outcome("MEMBERSHIP_OBSERVED", vec!["receipt".into()], true);
        observed.inbox_event_id = Some("event".into());
        observed.provider_update_id = Some(7);
        assert!(terminal_membership(observed).is_ok());
        for status in ["EVALUATION_ACTIVE", "PROVIDER_EVENT_QUARANTINED", "NO_PROVIDER_UPDATE", "MEMBERSHIP_OBSERVED", "OTHER"] {
            assert!(matches!(
                terminal_membership(live_policy_outcome(status, vec![], true)),
                Err(WorkerBridgeError::Conflict("FT_UPDATE_HELD"))
            ));
        }
        for status in ["POLICY_EVALUATED", "EVALUATION_REPLAY"] {
            let out = terminal_membership(live_policy_outcome(status, vec![], true)).unwrap();
            assert_eq!(out.status, status);
        }
    }

    #[test]
    fn live_profile_never_falls_back_to_fixture_executor() {
        let config = || crate::core_ops::telegram_bot_api::TelegramApiConfig {
            base_url: "http://127.0.0.1:1".into(),
            ca_cert_path: None,
            timeout_secs: 1,
        };
        let (pilot, ingress) = WorkerExecutor::for_profile("pilot", true, config()).unwrap();
        assert!(pilot.is_pilot());
        assert!(ingress.is_none());
        let (synthetic, ingress) =
            WorkerExecutor::for_profile("synthetic", false, config()).unwrap();
        assert!(!synthetic.is_pilot());
        assert!(ingress.is_some());
        assert!(WorkerExecutor::for_profile("synthetic", true, config()).is_err());
        assert!(WorkerExecutor::for_profile("unknown", false, config()).is_err());
        let mut invalid = config();
        invalid.base_url = "http://remote.invalid".into();
        assert!(WorkerExecutor::for_profile("pilot", true, invalid).is_err());
    }

    fn valid_receive_request() -> DurableWorkerRequest {
        DurableWorkerRequest {
            op: Some("receive_and_process".to_owned()),
            actor_slot: Some(0),
            update_id: Some(42),
            provider_chat_id: Some("-100123456".to_owned()),
            provider_user_id: Some("170001".to_owned()),
            binding_id: Some("binding-001".to_owned()),
            custody_receipt_id: Some("custody-0123456789abcdef0123456789abcdef".to_owned()),
            binding_epoch: Some(1),
            credential_epoch: Some(1),
            grant_id: Some("grant-001".to_owned()),
            resource_id: Some("resource-001".to_owned()),
            request_key: Some("req-key-42".to_owned()),
            operation_id: None,
            create_effect: Some(true),
        }
    }

    #[test]
    fn validates_receive_and_run_effect_requests_and_rejects_bad_ids() {
        let ok = validate_worker_request(&valid_receive_request()).unwrap();
        assert!(matches!(ok, ValidatedWorkerCommand::ReceiveAndProcess(_)));

        let mut bad_slot = valid_receive_request();
        bad_slot.actor_slot = Some(4);
        assert_eq!(
            validate_worker_request(&bad_slot),
            Err(WorkerBridgeError::InvalidRequest("INVALID_ACTOR_SLOT"))
        );

        let mut bad_chat = valid_receive_request();
        bad_chat.provider_chat_id = Some("not-a-chat".to_owned());
        assert_eq!(
            validate_worker_request(&bad_chat),
            Err(WorkerBridgeError::InvalidRequest(
                "INVALID_PROVIDER_CHAT_ID"
            ))
        );

        let mut dash_chat = valid_receive_request();
        dash_chat.provider_chat_id = Some("-".to_owned());
        assert_eq!(
            validate_worker_request(&dash_chat),
            Err(WorkerBridgeError::InvalidRequest(
                "INVALID_PROVIDER_CHAT_ID"
            ))
        );

        let mut neg_user = valid_receive_request();
        neg_user.provider_user_id = Some("-170001".to_owned());
        assert_eq!(
            validate_worker_request(&neg_user),
            Err(WorkerBridgeError::InvalidRequest(
                "INVALID_PROVIDER_USER_ID"
            ))
        );

        let mut unknown_user = valid_receive_request();
        unknown_user.provider_user_id = Some("999999".to_owned());
        assert_eq!(
            validate_worker_request(&unknown_user),
            Err(WorkerBridgeError::InvalidRequest("UNSUPPORTED_EFFECT_USER"))
        );

        let mut unknown_op = valid_receive_request();
        unknown_op.op = Some("bogus_op".to_owned());
        assert_eq!(
            validate_worker_request(&unknown_op),
            Err(WorkerBridgeError::InvalidRequest("UNKNOWN_WORKER_OP"))
        );

        let run_req = DurableWorkerRequest {
            op: Some("run_effect".to_owned()),
            actor_slot: Some(1),
            update_id: None,
            provider_chat_id: None,
            provider_user_id: None,
            binding_id: None,
            custody_receipt_id: None,
            binding_epoch: None,
            credential_epoch: None,
            grant_id: None,
            resource_id: None,
            request_key: None,
            operation_id: Some("dev17.operation.abc123".to_owned()),
            create_effect: None,
        };
        assert_eq!(
            validate_worker_request(&run_req),
            Ok(ValidatedWorkerCommand::RunEffect {
                actor_slot: 1,
                operation_id: "dev17.operation.abc123".to_owned(),
            })
        );
    }

    #[test]
    fn config_debug_redacts_paths_and_env_names() {
        let cfg = DurableWorkerRuntimeConfig {
            db_dsn_env: "SECRET_DB_DSN_ENV".to_owned(),
            sslrootcert: Some(PathBuf::from("/private/secret-ca.crt")),
            secrets_dir: PathBuf::from("/run/dev10-secrets"),
            byob_custody_root: PathBuf::from("/private/byob"),
        };
        let dbg = format!("{cfg:?}");
        assert_eq!(dbg, "DurableWorkerRuntimeConfig([REDACTED])");
        assert!(!dbg.contains("SECRET_DB_DSN_ENV"));
        assert!(!dbg.contains("/run/dev10-secrets"));
        assert!(!dbg.contains("/private/byob"));
    }

    #[test]
    fn worker_bridge_error_http_status_mapping() {
        assert_eq!(WorkerBridgeError::InvalidRequest("A").http_status(), 400);
        assert_eq!(WorkerBridgeError::Unauthenticated("B").http_status(), 401);
        assert_eq!(WorkerBridgeError::Forbidden("C").http_status(), 403);
        assert_eq!(WorkerBridgeError::Conflict("D").http_status(), 409);
        assert_eq!(WorkerBridgeError::Unavailable("E").http_status(), 503);
    }
}

impl DurableWorkerService {
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    fn ft_poll_error(code: &'static str) -> WorkerBridgeError {
        match code {
            "FT_WORKER_BUSY" | "FT_UPDATE_HELD" | "FT_ONCE_OTHER_UPDATE" | "FT_ONCE_NOT_FOUND" => WorkerBridgeError::Conflict(code),
            "FT_WORKER_DENIED" => WorkerBridgeError::Forbidden(code),
            _ => WorkerBridgeError::Unavailable(code),
        }
    }

    /// Poll one queue head using only a tenant cookie and group selectors.
    /// The caller runs this on the blocking worker runtime after HTTP/CSRF checks.
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    pub async fn poll_ft_group(
        &self,
        cookie: &str,
        project: &str,
        binding: &str,
        resource: &str,
    ) -> Result<&'static str, WorkerBridgeError> {
        use super::ft_commands::GroupSelector;
        use crate::event_inbox::shared::ft_command_worker::{Context, PollSource, Tick, tick};

        let WorkerExecutor::Pilot(executor) = &self.executor else {
            return Err(WorkerBridgeError::Forbidden("LIVE_POLICY_PILOT_REQUIRED"));
        };
        self.pilot_ports()?;
        let group = GroupSelector { project, binding, resource };
        let source = if self.external_effects_enabled {
            PollSource::GroupWatch(group)
        } else {
            let grant = super::ft_commands::Once::load()
                .ok_or(WorkerBridgeError::Forbidden("EXTERNAL_EFFECTS_DISABLED"))?;
            PollSource::Once(group, grant)
        };
        if cookie.trim().is_empty() {
            return Err(WorkerBridgeError::Unauthenticated("MISSING_SESSION_COOKIE"));
        }
        for id in [project, binding, resource] {
            validate_opaque_id(Some(id), "INVALID_LIVE_MEMBERSHIP_SELECTOR")?;
        }
        let context = Context {
            root: &self.config.secrets_dir,
            environment: "pilot",
            external_effects_enabled: self.external_effects_enabled,
            vault: &self.custody,
            client: executor.provider_client(),
            provider: self.pilot_ports()?.control_provider(),
            source,
        };
        let result = tick(
            context,
            self.open_connection().await?.0,
            || self.begin_authenticated_uow(cookie, 0),
            |batch| async move {
                let out = self.consume_live_membership(cookie, None, batch, Vec::new()).await?;
                terminal_membership(out)
            },
        )
        .await
        .map_err(Self::ft_poll_error)?;
        match result {
            Tick::Empty => Ok("NO_PROVIDER_UPDATE"),
            Tick::Ignored => Ok("FT_COMMAND_IGNORED"),
            Tick::DisabledProbe => Ok("FT_COMMAND_DISABLED"),
            Tick::Sent => Ok("FT_COMMAND_SENT"),
            Tick::Unknown => Ok("FT_COMMAND_UNKNOWN"),
            Tick::NoticeSent => Ok("FT_NOTICE_SENT"),
            Tick::NoticeUnknown => Ok("FT_NOTICE_UNKNOWN"),
            Tick::Membership(out) if out.status == "MEMBERSHIP_OBSERVED" => Ok("MEMBERSHIP_OBSERVED"),
            Tick::Membership(_) => Err(WorkerBridgeError::Conflict("FT_UPDATE_HELD")),
        }
    }

    async fn persist_live_phase(&self,mut uow:IdentityUnitOfWork,actor:&VerifiedActor,locked:mfa_store::LockedMfa,operation:&'static str)->Result<(crate::postgres::unit_of_work::CommitReceipt,String),WorkerBridgeError> {
        let receipt=fresh_worker_receipt_id("live-policy")?;
        let (completion,saved)=mfa_store::write(&mut uow,actor,locked,operation,receipt).await.map_err(map_mfa_error)?;
        let commit=uow.commit_mfa(completion).await.map_err(|_|WorkerBridgeError::Unavailable("LIVE_POLICY_COMMIT_FAILED"))?;
        Ok((commit,saved))
    }
    /// Genuine bounded polling producer. Every network operation follows a real
    /// commit; every later phase reauthenticates and resolves the sealed batch.
    // A browser selects an exact CR-09 publication. All binding, policy and
    // actor details are obtained under the current project lock.
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    pub(crate) async fn poll_published_warning(
        &self, cookie: &str, project: &str, resource: &str, rule: &str, version: u64,
    ) -> Result<&'static str, WorkerBridgeError> {
        if !self.external_effects_enabled {
            return Err(WorkerBridgeError::Forbidden("EXTERNAL_EFFECTS_DISABLED"));
        }
        for id in [project, resource, rule] {
            validate_opaque_id(Some(id), "INVALID_LIVE_MEMBERSHIP_SELECTOR")?;
        }
        let rule_version = serde_json::from_str(&version.to_string())
            .map_err(|_| WorkerBridgeError::InvalidRequest("INVALID_RULE_VERSION"))?;
        let (mut uow, actor) = self.begin_authenticated_uow(cookie, 0).await?;
        let clock = uow.db_utc().await.map_err(|_| WorkerBridgeError::Unavailable("DB_CLOCK_FAILED"))?;
        let mut locked = mfa_store::lock(&mut uow, &actor).await.map_err(map_mfa_error)?;
        let expected = super::ft_commands::rule_target(
            &locked.state, &actor, &mut uow, &clock, project, resource,
        ).await.map_err(|_| WorkerBridgeError::Forbidden("FT_WORKER_DENIED"))?;
        let grant_id = super::ft_projects::warning_grant(
            &locked.state, actor.subject_id(), project, resource, clock.value().timestamp(),
        ).map_err(|_| WorkerBridgeError::Forbidden("FT_WORKER_DENIED"))?;
        use super::rule_editor::model::RuleEditorCapability::{RuleRead, RulePublish};
        if ![RuleRead, RulePublish].into_iter().all(|cap|
            locked.state.rule_editor.has_capability(project, actor.subject_id(), cap))
        {
            return Err(WorkerBridgeError::Forbidden("FT_WORKER_DENIED"));
        }
        let wire = LiveMembershipWire {
            op: "poll_membership_event".into(),
            binding_id: expected.binding_id.clone(),
            custody_receipt_id: expected.custody_receipt_id.clone(),
            binding_epoch: expected.binding_epoch, credential_epoch: expected.credential_epoch,
            resource_id: resource.into(), grant_id, rule_json: None,
            rule_id: Some(rule.into()), rule_version: Some(rule_version),
        };
        wire.validate()?;
        crate::rules::shared::save_published_warning(
            &mut locked.state, project, resource, rule, version, &clock,
        ).map_err(map_mfa_error)?;
        self.persist_live_phase(uow, &actor, locked, "LIVE_POLICY_RULE_SAVE").await?;
        let result = self.operator_poll(cookie, expected, wire).await?;
        match result.status.as_str() {
            "NO_PROVIDER_UPDATE" => Ok("NO_PROVIDER_UPDATE"),
            "FT_COMMAND_IGNORED" => Ok("FT_COMMAND_IGNORED"),
            "FT_COMMAND_SENT" => Ok("FT_COMMAND_SENT"),
            "FT_COMMAND_UNKNOWN" => Ok("FT_COMMAND_UNKNOWN"),
            "FT_NOTICE_SENT" => Ok("FT_NOTICE_SENT"),
            "FT_NOTICE_UNKNOWN" => Ok("FT_NOTICE_UNKNOWN"),
            "EVALUATION_REPLAY" => Ok("EVALUATION_REPLAY"),
            "MEMBERSHIP_OBSERVED" => Ok("MEMBERSHIP_OBSERVED"),
            "POLICY_EVALUATED" => Ok("POLICY_EVALUATED"),
            _ => Err(WorkerBridgeError::Conflict("FT_UPDATE_HELD")),
        }
    }
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    async fn operator_poll(
        &self, cookie: &str, expected: ActiveCredentialExpectation, wire: LiveMembershipWire,
    ) -> Result<DurableWorkerOutcome, WorkerBridgeError> {
        use crate::event_inbox::shared::ft_command_worker::{tick, Context, PollSource, Tick};
        let WorkerExecutor::Pilot(executor) = &self.executor else {
            return Err(WorkerBridgeError::Forbidden("LIVE_POLICY_PILOT_REQUIRED"));
        };
        let resource = wire.resource_id.clone();
        let context = Context {
            root: &self.config.secrets_dir,
            environment: "pilot",
            external_effects_enabled: self.external_effects_enabled,
            vault: &self.custody,
            client: executor.provider_client(),
            provider: self.pilot_ports()?.control_provider(),
            source: PollSource::Policy(expected, &resource),
        };
        let result = tick(
            context,
            self.open_connection().await?.0,
            || self.begin_authenticated_uow(cookie, 0),
            |batch| async move {
                let out = self.consume_live_membership(cookie, Some(wire), batch, Vec::new()).await?;
                terminal_membership(out)
            },
        ).await.map_err(Self::ft_poll_error)?;
        let status = match result {
            Tick::Membership(out) => return Ok(out),
            Tick::Empty => "NO_PROVIDER_UPDATE",
            Tick::Ignored => "FT_COMMAND_IGNORED",
            Tick::DisabledProbe => return Err(WorkerBridgeError::Conflict("FT_UPDATE_HELD")),
            Tick::Sent => "FT_COMMAND_SENT",
            Tick::Unknown => "FT_COMMAND_UNKNOWN",
            Tick::NoticeSent => "FT_NOTICE_SENT",
            Tick::NoticeUnknown => "FT_NOTICE_UNKNOWN",
        };
        return Ok(live_policy_outcome(status, Vec::new(), self.external_effects_enabled));
    }

    async fn execute_live_membership(&self,cookie:&str,request:&DurableWorkerRequest)->Result<DurableWorkerOutcome,WorkerBridgeError> {
        use crate::event_inbox::shared::PendingLiveMembershipPoll;
        let wire:LiveMembershipWire=serde_json::from_str(request.request_key.as_deref().ok_or(WorkerBridgeError::InvalidRequest("LIVE_POLICY_WIRE_REQUIRED"))?).map_err(|_|WorkerBridgeError::InvalidRequest("LIVE_POLICY_WIRE_INVALID"))?;
        wire.validate()?;
        if request.op.as_deref()!=Some(wire.op.as_str()) {return Err(WorkerBridgeError::InvalidRequest("LIVE_POLICY_OP_MISMATCH"))}
        let expected=ActiveCredentialExpectation{binding_id:wire.binding_id.clone(),custody_receipt_id:wire.custody_receipt_id.clone(),binding_epoch:wire.binding_epoch,credential_epoch:wire.credential_epoch};
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        let operator = super::ft_access::load(&self.config.secrets_dir, "pilot")
            .map_err(|_| WorkerBridgeError::Forbidden("FT_WORKER_DENIED"))?
            .is_some();
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        if operator && wire.op == "poll_membership_event" {
            return self.operator_poll(cookie, expected, wire).await;
        }
        let mut receipts=Vec::new();
        let (ticket,commit)={
            let(mut uow,actor)=self.begin_authenticated_uow(cookie,0).await?;
            let clock=uow.db_utc().await.map_err(|_|WorkerBridgeError::Unavailable("DB_CLOCK_FAILED"))?;
            let locked=mfa_store::lock(&mut uow,&actor).await.map_err(map_mfa_error)?;
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            if let Some(resource)=locked.state.management_ops.resources.get(&wire.resource_id) {
                let now=clock.value().timestamp();
                if !super::ft_projects::external_allowed(&locked.state,&resource.tenant_id,&wire.resource_id,now,now) {
                    return Err(WorkerBridgeError::Conflict("FT_PROJECT_PAUSED"));
                }
            }
            let ticket=PendingLiveMembershipPoll::prepare(&locked.state.byob,&locked.state.authority,&self.custody,&actor,&uow,expected,&wire.resource_id,&clock).map_err(map_mfa_error)?;
            let(commit,saved)=self.persist_live_phase(uow,&actor,locked,"LIVE_POLICY_POLL_PREPARE").await?;receipts.push(saved);(ticket,commit)
        };
        let ticket=ticket.release(&commit).map_err(map_mfa_error)?;
        // NO SQL UOW exists here. No caller method/URL/token/raw update/offset.
        let batch = match &self.executor {
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            WorkerExecutor::Pilot(_) if operator => {
                crate::event_inbox::shared::ft_command_worker::empty(ticket)
            }
            WorkerExecutor::Pilot(executor) => ticket.poll(executor.provider_client()).map_err(map_mfa_error)?,
            _ => return Err(WorkerBridgeError::Forbidden("LIVE_POLICY_PILOT_REQUIRED")),
        };
        self.consume_live_membership(cookie, Some(wire), batch, receipts).await
    }

    async fn consume_live_membership(
        &self,
        cookie: &str,
        policy: Option<LiveMembershipWire>,
        batch: crate::event_inbox::shared::LiveMembershipBatch,
        mut receipts: Vec<String>,
    ) -> Result<DurableWorkerOutcome, WorkerBridgeError> {
        use crate::{
            rules::shared::{LiveRulesContext, save_live_rule, save_live_input},
            rule_automation::{bridge, ledger},
        };
        let update_id=batch.update_id();
        // Only the authenticated FT group watcher can omit the policy. Never
        // downgrade a rejected policy request to an observation.
        let observation_only = policy.is_none();
        let check_scope = |state: &crate::mfa::MfaState, pin: &crate::event_inbox::shared::IngressCoordinates, _now:i64| {
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            if !super::ft_projects::external_allowed(state,&pin.project_id,&pin.resource_id,batch.ft_event_at().unwrap_or(0),_now) {
                return Err(WorkerBridgeError::Conflict("FT_PROJECT_ARCHIVED"));
            }
            if observation_only && !crate::rules::shared::ft_observation_allowed(
                state, &pin.project_id, &pin.resource_id,
            ) {
                return Err(WorkerBridgeError::Conflict("FT_UPDATE_HELD"));
            }
            Ok(())
        };
        if let Some(wire) = policy.as_ref().filter(|w| w.op=="configure_membership_rule") {
            let(mut uow,actor)=self.begin_authenticated_uow(cookie,0).await?;
            let clock=uow.db_utc().await.map_err(|_|WorkerBridgeError::Unavailable("DB_CLOCK_FAILED"))?;
            let mut locked=mfa_store::lock(&mut uow,&actor).await.map_err(map_mfa_error)?;
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            if locked.state.management_ops.resources.get(&wire.resource_id)
                .is_some_and(|r|super::ft_projects::is_archived(&locked.state,&r.tenant_id)) {
                return Err(WorkerBridgeError::Conflict("FT_PROJECT_ARCHIVED"));
            }
            let ad=LiveRulesContext::new(&batch,&self.custody);
            let saved=save_live_rule(&mut locked.state,&actor,&uow,&ad,wire.rule_json.as_deref().ok_or(WorkerBridgeError::InvalidRequest("RULE_JSON_REQUIRED"))?,&clock).map_err(map_mfa_error)?;
            let(_,receipt)=self.persist_live_phase(uow,&actor,locked,"LIVE_POLICY_RULE_SAVE").await?;receipts.push(receipt);
            let mut out=live_policy_outcome("RULE_SAVED",receipts,self.external_effects_enabled);out.rule_id=Some(saved.spec.rule_id);out.rule_version=Some(saved.spec.version.canonical());return Ok(out)
        }
        if batch.is_empty(){let mut out=live_policy_outcome("NO_PROVIDER_UPDATE",receipts,self.external_effects_enabled);out.provider_update_id=update_id;return Ok(out)}
        // Receive and durably commit BEFORE consumer/policy work. Conflicting
        // provider replay persists normal quarantine and cannot produce effects.
        let received={
            let(mut uow,actor)=self.begin_authenticated_uow(cookie,0).await?;
            let clock=uow.db_utc().await.map_err(|_|WorkerBridgeError::Unavailable("DB_CLOCK_FAILED"))?;
            let mut locked=mfa_store::lock(&mut uow,&actor).await.map_err(map_mfa_error)?;
            let context=batch.resolve(&locked.state.byob,&locked.state.authority,&self.custody,&actor,&uow,&clock).map_err(map_mfa_error)?;
            check_scope(&locked.state, context.coordinates(),clock.value().timestamp())?;
            let received=batch.receive(&mut locked.state.event_inbox,&context,&uow,&clock).map_err(map_mfa_error)?;
            let(_,receipt)=self.persist_live_phase(uow,&actor,locked,"LIVE_POLICY_INBOX_RECEIVE").await?;receipts.push(receipt);received
        };
        if received.quarantined {let mut out=live_policy_outcome("PROVIDER_EVENT_QUARANTINED",receipts,self.external_effects_enabled);out.inbox_event_id=Some(received.event_id);out.provider_update_id=update_id;return Ok(out)}
        let (input,consumer_count)={
            let(mut uow,actor)=self.begin_authenticated_uow(cookie,0).await?;
            let clock=uow.db_utc().await.map_err(|_|WorkerBridgeError::Unavailable("DB_CLOCK_FAILED"))?;
            let mut locked=mfa_store::lock(&mut uow,&actor).await.map_err(map_mfa_error)?;
            let context=batch.resolve(&locked.state.byob,&locked.state.authority,&self.custody,&actor,&uow,&clock).map_err(map_mfa_error)?;
            check_scope(&locked.state, context.coordinates(),clock.value().timestamp())?;
            let processed=consumers::process(&mut locked.state.event_inbox,&context,&received.event_id,2,&uow,&clock).map_err(|_|WorkerBridgeError::Forbidden("LIVE_POLICY_CONSUMER_DENIED"))?;
            let count=processed.applied.len();
            // Restricted membership is an observation, not a Present/Absent rule input.
            let source = locked.state.event_inbox.records.get(&received.event_id)
                .ok_or(WorkerBridgeError::Unavailable("LIVE_POLICY_EVENT_MISSING"))?;
            if policy.is_none() || matches!(&source.update, SyntheticUpdate::MembershipSnapshot {
                membership: MembershipStatus::Restricted, ..
            }) {
                context.ensure_for(&source.coordinates,&uow,&clock).map_err(map_mfa_error)?;
                if source.quarantined || source.event_id != received.event_id
                    || Some(source.update.update_id()) != update_id {
                    return Err(WorkerBridgeError::Forbidden("LIVE_POLICY_OBSERVATION_MISMATCH"));
                }
                consumers::require_facts(&locked.state.event_inbox,source)
                    .map_err(|_|WorkerBridgeError::Forbidden("LIVE_POLICY_OBSERVATION_MISMATCH"))?;
                #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
                if count > 0 {
                    super::onboarding::live_membership::record(&mut locked.state, &batch, &received.event_id);
                }
                let (_,receipt) = self.persist_live_phase(uow,&actor,locked,"LIVE_POLICY_OBSERVATION_COMMIT").await?;
                receipts.push(receipt);
                let mut out=live_policy_outcome("MEMBERSHIP_OBSERVED",receipts,self.external_effects_enabled);
                out.consumer_applied_count=count;
                out.provider_update_id=update_id;
                out.inbox_event_id=Some(received.event_id);
                return Ok(out)
            }
            let ad=LiveRulesContext::new(&batch,&self.custody);
            let input=save_live_input(&mut locked.state,&actor,&uow,&ad,&received.event_id,&clock).map_err(map_mfa_error)?;
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            if count > 0 {
                super::onboarding::live_membership::record(&mut locked.state, &batch, &received.event_id);
            }
            let(_,receipt)=self.persist_live_phase(uow,&actor,locked,"LIVE_POLICY_INPUT_COMMIT").await?;receipts.push(receipt);(input,count)
        };
        // Actual E1 (original source root + exact immutable rule/input/grant).
        let wire = policy.ok_or(WorkerBridgeError::Conflict("FT_UPDATE_HELD"))?;
        let (reservation,terminal,replay)={
            let(mut uow,actor)=self.begin_authenticated_uow(cookie,0).await?;
            let clock=uow.db_utc().await.map_err(|_|WorkerBridgeError::Unavailable("DB_CLOCK_FAILED"))?;
            let mut locked=mfa_store::lock(&mut uow,&actor).await.map_err(map_mfa_error)?;
            let ad=LiveRulesContext::new(&batch,&self.custody);
            check_scope(&locked.state,&input.coordinates,clock.value().timestamp())?;
            let source=bridge::resolve_source(&locked.state,&actor,&uow,&ad,wire.rule_id.as_deref().ok_or(WorkerBridgeError::InvalidRequest("RULE_ID_REQUIRED"))?,wire.rule_version.as_ref().ok_or(WorkerBridgeError::InvalidRequest("RULE_VERSION_REQUIRED"))?,&input.id,&wire.grant_id,&clock).map_err(map_mfa_error)?;
            match ledger::reserve(&mut locked.state.causal,&source,&uow,&clock).map_err(|_|WorkerBridgeError::Forbidden("LIVE_POLICY_RESERVATION_DENIED"))? {
                ledger::ReserveOutcome::Admitted(pending)=>{
                    let(commit,receipt)=self.persist_live_phase(uow,&actor,locked,"LIVE_POLICY_E1_RESERVE").await?;receipts.push(receipt);
                    (Some(pending.release(&commit).map_err(|_|WorkerBridgeError::Forbidden("LIVE_POLICY_E1_COMMIT_MISMATCH"))?),None,false)
                },
                ledger::ReserveOutcome::Terminal(commit)=>{
                    // A budget stop or expired lease creates a permanent E1 receipt.
                    let (_,receipt)=self.persist_live_phase(uow,&actor,locked,"LIVE_POLICY_E1_STOP").await?;
                    receipts.push(receipt);
                    (None,Some(commit),false)
                },
                ledger::ReserveOutcome::Replay(commit)=>{
                    uow.rollback().await.map_err(|_|WorkerBridgeError::Unavailable("LIVE_POLICY_ROLLBACK_FAILED"))?;
                    (None,Some(commit),true)
                },
                ledger::ReserveOutcome::Active(handle)=>{
                    uow.rollback().await.map_err(|_|WorkerBridgeError::Unavailable("LIVE_POLICY_ROLLBACK_FAILED"))?;
                    let mut out=live_policy_outcome("EVALUATION_ACTIVE",receipts,self.external_effects_enabled);out.evaluation_id=Some(handle.evaluation_id);out.root_id=Some(handle.root_id);out.inbox_event_id=Some(received.event_id);out.provider_update_id=update_id;out.input_id=Some(input.id);return Ok(out)
                },
            }
        };
        let needs_e2=reservation.is_some();
        // Fresh actual current source + existing evaluator/Budget + atomic E2
        // whole-plan/outbox. Active/terminal E1 cannot create compute admission.
        let (causal,operations)={
            let(mut uow,actor)=self.begin_authenticated_uow(cookie,0).await?;
            let clock=uow.db_utc().await.map_err(|_|WorkerBridgeError::Unavailable("DB_CLOCK_FAILED"))?;
            let mut locked=mfa_store::lock(&mut uow,&actor).await.map_err(map_mfa_error)?;
            let ad=LiveRulesContext::new(&batch,&self.custody);
            let context=batch.resolve(&locked.state.byob,&locked.state.authority,&self.custody,&actor,&uow,&clock).map_err(map_mfa_error)?;
            check_scope(&locked.state,context.coordinates(),clock.value().timestamp())?;
            context.ensure_for(&input.coordinates,&uow,&clock).map_err(map_mfa_error)?;
            let causal=if let Some(commit)=terminal {commit} else {
                let measured=bridge::compute(reservation.ok_or(WorkerBridgeError::Forbidden("LIVE_POLICY_E1_TICKET_REQUIRED"))?,&locked.state,&actor,&uow,&ad,&clock);
                bridge::settle_and_outbox(&mut locked.state,measured,&actor,&uow,&ad,&clock).map_err(map_mfa_error)?
            };
            let mut operations=Vec::new();
            if let Some(plan)=causal.plan_id.as_ref().and_then(|id|locked.state.causal.plans.get(id)) {
                for id in &plan.item_ids {let item=locked.state.causal.items.get(id).ok_or(WorkerBridgeError::Unavailable("LIVE_POLICY_PLAN_ITEM_MISSING"))?;let link=item.outbox.as_ref().ok_or(WorkerBridgeError::Unavailable("LIVE_POLICY_ATOMIC_LINK_MISSING"))?;operations.push(link.operation_id.clone());}
            }
            if needs_e2 {
                let(_,receipt)=self.persist_live_phase(uow,&actor,locked,"LIVE_POLICY_E2_ATOMIC_OUTBOX").await?;
                receipts.push(receipt);
            } else {
                uow.rollback().await.map_err(|_|WorkerBridgeError::Unavailable("LIVE_POLICY_ROLLBACK_FAILED"))?;
            }
            (causal,operations)
        };
        let mut out=live_policy_outcome(if replay{"EVALUATION_REPLAY"}else{"POLICY_EVALUATED"},receipts,self.external_effects_enabled);
        if needs_e2 {for operation in &operations {
            let executed = match self.run_effect_lifecycle(cookie,0,operation,Some("PROVIDER_MEMBERSHIP".into()),Some(received.event_id.clone()),consumer_count,Vec::new()).await {
                Ok(result) => result,
                // Admission is already committed. A blocked private warning must
                // not prevent acknowledging this event or trigger a second poll.
                Err(WorkerBridgeError::Conflict("WARN_DELIVERY_INTENT_MISSING" | "WARN_DELIVERY_INTENT_EXPIRED"))
                    if operations.len() == 1 => continue,
                Err(err) => return Err(err),
            };
            out.adapter_calls=out.adapter_calls.saturating_add(executed.adapter_calls);out.audit_receipts.extend(executed.audit_receipts);out.operation_id=executed.operation_id;out.effect_id=executed.effect_id;out.effect_status=executed.effect_status;out.unknown_effect_id=executed.unknown_effect_id;
        }}
        out.provider_update_id=update_id;out.inbox_event_id=Some(received.event_id);out.consumer_applied_count=consumer_count;out.input_id=Some(input.id);
        out.rule_id=wire.rule_id;out.rule_version=wire.rule_version.map(|v|v.canonical());out.evaluation_id=Some(causal.evaluation_id);out.root_id=Some(causal.root_id);out.causal_commit_id=Some(causal.id);out.plan_id=causal.plan_id;out.operation_ids=operations;
        out.disposition=Some(serde_json::to_value(causal.status).map_err(|_|WorkerBridgeError::Unavailable("LIVE_POLICY_STATUS_ENCODING"))?.as_str().ok_or(WorkerBridgeError::Unavailable("LIVE_POLICY_STATUS_ENCODING"))?.to_owned());Ok(out)
    }
}
fn live_policy_outcome(status:&str,receipts:Vec<String>,enabled:bool)->DurableWorkerOutcome {
    DurableWorkerOutcome {provider_update_id:None,input_id:None,rule_id:None,rule_version:None,evaluation_id:None,causal_commit_id:None,plan_id:None,root_id:None,operation_ids:Vec::new(),
        status:status.into(),surface:"WorkerAdmission",disposition:None,inbox_event_id:None,consumer_applied_count:0,operation_id:None,effect_id:None,effect_status:None,attempt_fence:None,adapter_calls:0,audit_receipts:receipts,external_effects_enabled:enabled,unknown_effect_id:None}
}

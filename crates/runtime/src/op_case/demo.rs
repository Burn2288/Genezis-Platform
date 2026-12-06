//! Isolated DEV-21 OP_CASE & Scoped Diagnostics client wrapping DEV-20 support
//! routes plus separate OP_AUTH / OP_CASE / OP_CASE_READ dispatch lanes.
//! Private OP session handles and challenge secrets stay in client memory only.
use super::{
    isolated::{AUTH_COMMAND, CASE_COMMAND, OpCaseHarness, READ_COMMAND},
    session::{OpInitiatorHandle, OpSessionHandle},
    shared::default_slot_for_roster,
};
use crate::{
    command_dispatch::{
        dispatcher::{DispatchError, DispatchRequest},
        registry::{CommandId, CommandKey, ContractManifest, ContractVersion},
    },
    identity::{
        audience::isolated::{FixtureAuthority, FixtureProbe},
        isolated::SessionHarness,
    },
    postgres::{
        ConnectionParameters, PostgresConnection, PrimaryTarget, TlsPolicy,
        unit_of_work::CommitStatus,
    },
    secret_resolver::{SecretRef, SecretResolver},
    support_tickets::{demo::DemoApp as SupportApp, shared::HoursProfile},
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::PathBuf, sync::Mutex};

type Result<T> = std::result::Result<T, &'static str>;

struct TenantProbeAccount {
    authority: FixtureAuthority,
    access: String,
}

pub struct DemoApp {
    support: SupportApp,
    op_harness: OpCaseHarness,
    root: PathBuf,
    ca: Vec<u8>,
    host: String,
    port: u16,
    db: String,
    op_sessions: Mutex<BTreeMap<usize, OpSessionHandle>>,
    pending_challenges: Mutex<BTreeMap<String, (OpInitiatorHandle, String)>>,
    tenant_probe_sessions: Mutex<BTreeMap<usize, TenantProbeAccount>>,
}

impl DemoApp {
    pub async fn from_environment() -> Result<Self> {
        Self::from_environment_with_hours(HoursProfile::CurrentUtc).await
    }

    pub async fn from_environment_with_hours(hours: HoursProfile) -> Result<Self> {
        let support = SupportApp::from_environment_with_hours(hours).await?;
        let op_harness = OpCaseHarness::fixture().map_err(|_| "OP_CASE_REGISTRY")?;
        let root = PathBuf::from(
            std::env::var("DEV13_SECRET_ROOT").unwrap_or_else(|_| "/run/dev10-secrets".into()),
        );
        let ca = std::fs::read(
            std::env::var("DEV13_CA_FILE").unwrap_or_else(|_| "/ca.crt".into()),
        )
        .map_err(|_| "CA")?;
        let host = std::env::var("DEV13_DB_HOST").unwrap_or_else(|_| "dev10-s4-db".into());
        let port = std::env::var("DEV13_DB_PORT")
            .unwrap_or_else(|_| "5432".into())
            .parse()
            .map_err(|_| "PORT")?;
        let db = std::env::var("DEV13_DB_NAME").unwrap_or_else(|_| "postgres".into());
        Ok(Self {
            support,
            op_harness,
            root,
            ca,
            host,
            port,
            db,
            op_sessions: Mutex::new(BTreeMap::new()),
            pending_challenges: Mutex::new(BTreeMap::new()),
            tenant_probe_sessions: Mutex::new(BTreeMap::new()),
        })
    }

    fn resolver(&self) -> Result<SecretResolver> {
        SecretResolver::open(&self.root, "1".parse().map_err(|_| "CONFIG")?).map_err(|_| "CUSTODY")
    }

    async fn connect(&self) -> Result<PostgresConnection> {
        let mut resolver = self.resolver()?;
        let secret = resolver
            .resolve(
                &SecretRef::parse("file:///database?version=1").map_err(|_| "CONFIG")?,
                &"1".parse().map_err(|_| "CONFIG")?,
            )
            .map_err(|_| "CUSTODY")?;
        let target = PrimaryTarget::new(&self.host, self.port, &self.db).map_err(|_| "CONFIG")?;
        let tls = TlsPolicy::verify_full(&self.ca).map_err(|_| "TLS")?;
        PostgresConnection::connect(
            ConnectionParameters::from_resolved(&secret, &target, &tls).map_err(|_| "CONFIG")?,
        )
        .await
        .map_err(|_| "DB")
    }

    pub fn identities(&self) -> crate::command_dispatch::mfa::SyntheticRoster {
        self.support.identities()
    }

    pub fn local_http_access_cookie(&self, slot: usize) -> Option<String> {
        self.support.local_http_access_cookie(slot)
    }

    pub async fn project(&mut self, slot: usize, command: Value) -> Result<Value> {
        self.support.project(slot, command).await
    }

    pub async fn project_with_peer(
        &mut self,
        slot: usize,
        command: Value,
        peer: Option<usize>,
    ) -> Result<Value> {
        self.support.project_with_peer(slot, command, peer).await
    }

    pub async fn byob(&self, slot: usize, command: Value) -> Result<Value> {
        self.support.byob(slot, command).await
    }

    pub async fn intake(
        &self,
        slot: usize,
        command: Value,
        bot: crate::byob::custody::FixtureBot,
    ) -> Result<Value> {
        self.support.intake(slot, command, bot).await
    }

    pub async fn events(&self, slot: usize, command: Value) -> Result<Value> {
        self.support.events(slot, command).await
    }

    pub async fn effects(&self, slot: usize, command: Value) -> Result<Value> {
        self.support.effects(slot, command).await
    }

    pub async fn run_effect(&self, slot: usize, operation_id: &str) -> Result<Value> {
        self.support.run_effect(slot, operation_id).await
    }

    pub async fn support_call(&self, slot: usize, command: Value) -> Result<Value> {
        self.support.call(slot, command).await
    }

    pub async fn rules(&self, slot: usize, command: Value) -> Result<Value> {
        self.support.rules(slot, command).await
    }

    pub async fn automation(&self, slot: usize, command: Value) -> Result<Value> {
        self.support.automation(slot, command).await
    }

    pub async fn execute_automation(&self, slot: usize, reserve: Value) -> Result<Value> {
        self.support.execute_automation(slot, reserve).await
    }

    pub(crate) async fn privacy_call(
        &self,
        harness: &crate::privacy::isolated::PrivacyHarness,
        slot: usize,
        command: Value,
    ) -> Result<Value> {
        self.support.privacy_call(harness, slot, command).await
    }

    pub(crate) fn op_session_handle(&self, op_slot: usize) -> Option<OpSessionHandle> {
        self.op_sessions
            .lock()
            .ok()
            .and_then(|m| m.get(&op_slot).cloned())
    }

    pub(crate) async fn connect_pg(&self) -> Result<PostgresConnection> {
        self.connect().await
    }

    pub(crate) fn secret_resolver(&self) -> Result<SecretResolver> {
        self.resolver()
    }

    pub async fn op_seed_trust(
        &self,
        tenant_ids: Vec<String>,
        resource_ids: Vec<String>,
    ) -> Result<Value> {
        self.op_auth(json!({
            "kind": "seed_trust",
            "tenant_ids": tenant_ids,
            "resource_ids": resource_ids,
        }))
        .await
    }

    pub async fn op_auth(&self, mut command: Value) -> Result<Value> {
        let explicit_op_slot = command
            .as_object_mut()
            .and_then(|obj| obj.remove("op_slot"))
            .and_then(|v| v.as_u64())
            .map(|n| n as usize);
        let kind = command["kind"].as_str().unwrap_or("");
        let init_handle = if kind == "login_complete" {
            command["challenge_id"].as_str().and_then(|cid| {
                self.pending_challenges
                    .lock()
                    .ok()
                    .and_then(|m| m.get(cid).cloned())
            })
        } else {
            None
        };
        let session_handle = if matches!(kind, "session_read" | "session_revoke") {
            let slot = explicit_op_slot.unwrap_or(0);
            self.op_sessions
                .lock()
                .ok()
                .and_then(|m| m.get(&slot).cloned())
        } else {
            None
        };

        let id = crate::mfa::service::fresh("dev21-op-auth").map_err(|_| "ENTROPY")?;
        let req = build_request(
            AUTH_COMMAND,
            json!({
                "request_id": id,
                "argument": json!({"op": "op_auth", "command": command}).to_string(),
            }),
        )?;

        let response = self
            .op_harness
            .dispatch_auth(
                req,
                self.connect().await?,
                self.resolver()?,
                init_handle,
                session_handle,
                deadline(),
            )
            .await;

        match response {
            Ok((resp, delivered_init, delivered_session)) => {
                let value = unpack_response(resp.wire())?;
                if let Some((handle, nonce)) = delivered_init {
                    let cid = handle.challenge_id.clone();
                    if let Ok(mut map) = self.pending_challenges.lock() {
                        map.insert(cid, (handle, nonce));
                    }
                }
                if let Some(handle) = delivered_session {
                    let slot = explicit_op_slot.unwrap_or_else(|| {
                        let roster = value["result"]["detail"]["roster_id"]
                            .as_str()
                            .unwrap_or("");
                        default_slot_for_roster(roster)
                    });
                    if let Ok(mut map) = self.op_sessions.lock() {
                        map.insert(slot, handle);
                    }
                }
                Ok(value)
            }
            Err(error) => Ok(denied_json(&error)),
        }
    }

    pub async fn op_case(&self, op_slot: usize, command: Value) -> Result<Value> {
        let Some(session_handle) = self
            .op_sessions
            .lock()
            .ok()
            .and_then(|m| m.get(&op_slot).cloned())
        else {
            return Ok(unauthenticated_op_denied());
        };
        let init_handle = if command["kind"].as_str() == Some("step_up_complete") {
            command["challenge_id"].as_str().and_then(|cid| {
                self.pending_challenges
                    .lock()
                    .ok()
                    .and_then(|m| m.get(cid).cloned())
            })
        } else {
            None
        };

        let id = crate::mfa::service::fresh("dev21-op-case").map_err(|_| "ENTROPY")?;
        let req = build_request(
            CASE_COMMAND,
            json!({
                "request_id": id,
                "argument": json!({"op": "op_case", "command": command}).to_string(),
            }),
        )?;

        let response = self
            .op_harness
            .dispatch_case(
                req,
                &session_handle,
                self.connect().await?,
                self.resolver()?,
                init_handle,
                deadline(),
            )
            .await;

        match response {
            Ok((resp, delivered_init)) => {
                let value = unpack_response(resp.wire())?;
                if let Some((handle, nonce)) = delivered_init {
                    let cid = handle.challenge_id.clone();
                    if let Ok(mut map) = self.pending_challenges.lock() {
                        map.insert(cid, (handle, nonce));
                    }
                }
                Ok(value)
            }
            Err(error) => Ok(denied_json(&error)),
        }
    }

    pub async fn op_read(&self, op_slot: usize, command: Value) -> Result<Value> {
        let Some(session_handle) = self
            .op_sessions
            .lock()
            .ok()
            .and_then(|m| m.get(&op_slot).cloned())
        else {
            return Ok(unauthenticated_op_denied());
        };

        let id = crate::mfa::service::fresh("dev21-op-read").map_err(|_| "ENTROPY")?;
        let req = build_request(
            READ_COMMAND,
            json!({
                "request_id": id,
                "argument": json!({"op": "op_case_read", "command": command}).to_string(),
            }),
        )?;

        let response = self
            .op_harness
            .dispatch_read(
                req,
                &session_handle,
                self.connect().await?,
                self.resolver()?,
                deadline(),
            )
            .await;

        match response {
            Ok(resp) => unpack_response(resp.wire()),
            Err(error) => Ok(denied_json(&error)),
        }
    }

    /// Establishes (or reuses) a genuine DEV-10 ApplicationTenantA tenant Session
    /// for `tenant_slot` (`0..4`) and submits `command` onto the corresponding OP
    /// lane through the real `Dispatcher` + `PolicySource::session_shared`, proving
    /// that an authenticated tenant `SessionCurrentContext` is DENIED (`Forbidden`,
    /// `handler_calls == 0`, `execution_entered == false`).
    pub async fn attempt_op_with_tenant_session(
        &self,
        tenant_slot: usize,
        command: Value,
    ) -> Result<Value> {
        if tenant_slot >= 4 {
            return Err("SLOT");
        }
        let has_cached = self
            .tenant_probe_sessions
            .lock()
            .map_err(|_| "LOCK")?
            .contains_key(&tenant_slot);
        if !has_cached {
            let authority =
                FixtureAuthority::dev11_participant(tenant_slot as u8).map_err(|_| "PROVIDER")?;
            let subject = authority
                .verify_case(FixtureProbe::Valid)
                .map_err(|_| "PROVIDER")?;
            let ingress = authority.ingress().map_err(|_| "PROVIDER")?;
            let nonce = crate::mfa::service::fresh("dev21-tenant-probe").map_err(|_| "ENTROPY")?;
            let establish_req = build_request(
                "dev10.fixture.session.establish.v1",
                json!({"request_id": nonce, "idempotency_key": nonce}),
            )?;
            let establish_resp = SessionHarness::new()
                .map_err(|_| "REGISTRY")?
                .dispatch_application(
                    establish_req,
                    subject,
                    ingress,
                    self.connect().await?,
                    self.connect().await?,
                    self.resolver()?,
                    deadline(),
                )
                .await
                .map_err(|_| "SESSION_ESTABLISH")?;
            let mut access = String::new();
            establish_resp.deliver(|a, _| {
                access = access_value(a);
            });
            if access.is_empty() {
                return Err("PRIVATE_DELIVERY");
            }
            self.tenant_probe_sessions
                .lock()
                .map_err(|_| "LOCK")?
                .insert(tenant_slot, TenantProbeAccount { authority, access });
        }

        let (subject, ingress, access) = {
            let guard = self.tenant_probe_sessions.lock().map_err(|_| "LOCK")?;
            let acct = guard.get(&tenant_slot).ok_or("SLOT")?;
            (
                acct.authority
                    .verify_case(FixtureProbe::Valid)
                    .map_err(|_| "PROVIDER")?,
                acct.authority.ingress().map_err(|_| "PROVIDER")?,
                acct.access.clone(),
            )
        };

        let kind = command["kind"].as_str().unwrap_or("");
        let (target_command, op_tag) = match kind {
            "jit_status" | "diagnostics_read" | "history_read" => (READ_COMMAND, "op_case_read"),
            "seed_trust" | "login_begin" | "login_complete" | "session_read" | "session_revoke" => {
                (AUTH_COMMAND, "op_auth")
            }
            _ => (CASE_COMMAND, "op_case"),
        };

        let id = crate::mfa::service::fresh("dev21-tenant-on-op").map_err(|_| "ENTROPY")?;
        let req = build_request(
            target_command,
            json!({
                "request_id": id,
                "argument": json!({"op": op_tag, "command": command}).to_string(),
            }),
        )?;

        let response = self
            .op_harness
            .dispatch_with_tenant_session(
                req,
                subject,
                ingress,
                "__Host-dev10-access",
                &access,
                self.connect().await?,
                self.resolver()?,
                deadline(),
            )
            .await;

        match response {
            Ok(resp) => unpack_response(resp.wire()),
            Err(error) => Ok(denied_json(&error)),
        }
    }
}

fn unpack_response(wire: &[u8]) -> Result<Value> {
    let mut value: Value = serde_json::from_slice(wire).map_err(|_| "OUTPUT")?;
    let detail_str = value["result"]["detail"].as_str().ok_or("OUTPUT")?;
    let detail: Value = serde_json::from_str(detail_str).map_err(|_| "OUTPUT")?;
    value["result"]["detail"] = detail;
    Ok(value)
}

fn denied_json(error: &DispatchError) -> Value {
    let knowledge = error.commit_knowledge();
    let status = match knowledge {
        CommitStatus::NotAttempted | CommitStatus::Rejected => "DENIED",
        _ => "COMMIT_OUTCOME_UNAVAILABLE",
    };
    json!({
        "status": status,
        "dispatch_error": format!("{:?}", error.code()),
        "commit_knowledge": format!("{knowledge:?}"),
        "handler_calls": error.trace().handler_calls(),
        "execution_entered": error.trace().execution_entered(),
    })
}

fn unauthenticated_op_denied() -> Value {
    json!({
        "status": "DENIED",
        "dispatch_error": "Forbidden",
        "commit_knowledge": "NotAttempted",
        "handler_calls": 0,
        "execution_entered": false,
    })
}

fn access_value(header: &str) -> String {
    header
        .split(';')
        .next()
        .and_then(|v| v.split_once('='))
        .map(|(_, v)| v.to_owned())
        .unwrap_or_default()
}

fn deadline() -> tokio::time::Instant {
    tokio::time::Instant::now() + std::time::Duration::from_secs(20)
}

fn build_request(command: &str, body: Value) -> Result<DispatchRequest> {
    Ok(DispatchRequest::new(
        CommandKey::new(
            ContractManifest::V2,
            CommandId::parse_selector(command.into()).map_err(|_| "COMMAND")?,
            ContractVersion::parse_selector("1").map_err(|_| "COMMAND")?,
        ),
        serde_json::to_vec(&body).map_err(|_| "JSON")?,
    ))
}

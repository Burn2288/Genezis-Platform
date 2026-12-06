//! Isolated DEV-22 Privacy, Export & Restore Barrier client wrapping DEV-21
//! `op_case::demo::DemoApp` plus the real DEV-22 privacy dispatch lane.
//! Private cookies, OP session handles, and custody artifacts stay in memory
//! or isolated storage; never logged or printed.
use super::{
    isolated::{COMMAND, PrivacyHarness},
    store::ExternalControlStore,
};
use crate::{
    command_dispatch::{
        dispatcher::{DispatchError, DispatchRequest},
        registry::{CommandId, CommandKey, ContractManifest, ContractVersion},
    },
    op_case::demo::DemoApp as OpCaseApp,
    postgres::unit_of_work::CommitStatus,
    support_tickets::shared::HoursProfile,
};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

type Result<T> = std::result::Result<T, &'static str>;

pub struct DemoApp {
    op_case: OpCaseApp,
    privacy: PrivacyHarness,
    storage_root: PathBuf,
}

impl DemoApp {
    pub async fn from_environment() -> Result<Self> {
        Self::from_environment_with_hours(HoursProfile::CurrentUtc).await
    }

    pub async fn from_environment_with_hours(hours: HoursProfile) -> Result<Self> {
        let storage_root = resolve_storage_root()?;
        Self::from_environment_with_root(hours, storage_root).await
    }

    pub async fn from_environment_with_root(
        hours: HoursProfile,
        storage_root: PathBuf,
    ) -> Result<Self> {
        let op_case = OpCaseApp::from_environment_with_hours(hours).await?;
        ExternalControlStore::load_or_init(&storage_root, 1)
            .map_err(|_| "PRIVACY_CONTROL_INIT")?;
        let privacy =
            PrivacyHarness::fixture(storage_root.clone()).map_err(|_| "PRIVACY_REGISTRY")?;
        Ok(Self {
            op_case,
            privacy,
            storage_root,
        })
    }

    pub fn storage_root(&self) -> &Path {
        &self.storage_root
    }

    pub fn identities(&self) -> crate::command_dispatch::mfa::SyntheticRoster {
        self.op_case.identities()
    }

    pub fn local_http_access_cookie(&self, slot: usize) -> Option<String> {
        self.op_case.local_http_access_cookie(slot)
    }

    pub async fn project(&mut self, slot: usize, command: Value) -> Result<Value> {
        self.op_case.project(slot, command).await
    }

    pub async fn project_with_peer(
        &mut self,
        slot: usize,
        command: Value,
        peer: Option<usize>,
    ) -> Result<Value> {
        self.op_case.project_with_peer(slot, command, peer).await
    }

    pub async fn byob(&self, slot: usize, command: Value) -> Result<Value> {
        self.op_case.byob(slot, command).await
    }

    pub async fn intake(
        &self,
        slot: usize,
        command: Value,
        bot: crate::byob::custody::FixtureBot,
    ) -> Result<Value> {
        self.op_case.intake(slot, command, bot).await
    }

    pub async fn events(&self, slot: usize, command: Value) -> Result<Value> {
        self.op_case.events(slot, command).await
    }

    pub async fn effects(&self, slot: usize, command: Value) -> Result<Value> {
        self.op_case.effects(slot, command).await
    }

    pub async fn run_effect(&self, slot: usize, operation_id: &str) -> Result<Value> {
        self.op_case.run_effect(slot, operation_id).await
    }

    pub async fn support_call(&self, slot: usize, command: Value) -> Result<Value> {
        self.op_case.support_call(slot, command).await
    }

    pub async fn rules(&self, slot: usize, command: Value) -> Result<Value> {
        self.op_case.rules(slot, command).await
    }

    pub async fn automation(&self, slot: usize, command: Value) -> Result<Value> {
        self.op_case.automation(slot, command).await
    }

    pub async fn execute_automation(&self, slot: usize, reserve: Value) -> Result<Value> {
        self.op_case.execute_automation(slot, reserve).await
    }

    pub async fn op_seed_trust(
        &self,
        tenant_ids: Vec<String>,
        resource_ids: Vec<String>,
    ) -> Result<Value> {
        self.op_case.op_seed_trust(tenant_ids, resource_ids).await
    }

    pub async fn op_auth(&self, command: Value) -> Result<Value> {
        self.op_case.op_auth(command).await
    }

    pub async fn op_case(&self, op_slot: usize, command: Value) -> Result<Value> {
        self.op_case.op_case(op_slot, command).await
    }

    pub async fn op_read(&self, op_slot: usize, command: Value) -> Result<Value> {
        self.op_case.op_read(op_slot, command).await
    }

    pub async fn attempt_op_with_tenant_session(
        &self,
        tenant_slot: usize,
        command: Value,
    ) -> Result<Value> {
        self.op_case
            .attempt_op_with_tenant_session(tenant_slot, command)
            .await
    }

    pub async fn privacy_call(&self, slot: usize, command: Value) -> Result<Value> {
        self.op_case.privacy_call(&self.privacy, slot, command).await
    }

    /// Redeems an issued CR-13 export download receipt via the authenticated
    /// product session for `slot`, verifying ZIP magic (`PK\x03\x04`),
    /// `Content-Type`, `Content-Disposition`, `Cache-Control`, SHA-256, and
    /// returning parsed `manifest` and `data` JSON.
    pub async fn privacy_download(&self, slot: usize, download_receipt_id: &str) -> Result<Value> {
        self.privacy_download_at(slot, download_receipt_id, None)
            .await
    }

    pub async fn privacy_download_at(
        &self,
        slot: usize,
        download_receipt_id: &str,
        clock_override: Option<i64>,
    ) -> Result<Value> {
        let mut cmd = json!({
            "kind": "export_download_redeem",
            "download_receipt_id": download_receipt_id,
        });
        if let Some(ts) = clock_override {
            cmd["clock_override"] = json!(ts);
        }
        self.privacy_call(slot, cmd).await
    }

    /// Submits a privacy command (e.g. `export_request`, `export_download_issue`)
    /// using an authenticated DEV-21 OP session (`op_slot`) through the real
    /// `Dispatcher` + `PolicySource::op_session`, proving fail-closed OP/JIT
    /// realm separation (`status == "DENIED"`, `dispatch_error == "Forbidden"`,
    /// `handler_calls == 0`, `execution_entered == false`).
    pub async fn privacy_op_export_attempt(
        &self,
        op_slot: usize,
        command: Value,
    ) -> Result<Value> {
        let Some(session_handle) = self.op_case.op_session_handle(op_slot) else {
            return Ok(unauthenticated_op_denied());
        };
        let id = crate::mfa::service::fresh("dev22-op-on-privacy").map_err(|_| "ENTROPY")?;
        let req = build_request(
            COMMAND,
            json!({
                "request_id": id,
                "argument": json!({"op": "privacy", "command": command}).to_string(),
            }),
        )?;
        let response = self
            .privacy
            .dispatch_with_op_session(
                req,
                &session_handle,
                self.op_case.connect_pg().await?,
                self.op_case.secret_resolver()?,
                deadline(),
            )
            .await;
        match response {
            Ok(resp) => unpack_response(resp.wire()),
            Err(error) => Ok(denied_json(&error)),
        }
    }
}

fn resolve_storage_root() -> Result<PathBuf> {
    if let Ok(explicit) = std::env::var("DEV22_PRIVACY_STORAGE_ROOT") {
        if !explicit.trim().is_empty() {
            return Ok(PathBuf::from(explicit));
        }
    }
    let tag = crate::mfa::service::fresh("dev22-store").map_err(|_| "ENTROPY")?;
    Ok(std::env::temp_dir().join(format!("dev22-privacy-{}-{tag}", std::process::id())))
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

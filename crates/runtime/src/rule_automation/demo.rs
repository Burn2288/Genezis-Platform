//! Explicit owner-operated finite automation demo over existing Session/UOWs.
use super::isolated::AutomationHarness;
use crate::{byob::custody::FixtureBot, rules::demo::DemoApp as RulesApp};
use serde_json::{Value, json};
type Result<T> = std::result::Result<T, &'static str>;
pub struct DemoApp {
    rules: RulesApp,
    automation: AutomationHarness,
}
impl DemoApp {
    pub(crate) async fn support_call(&self,harness:&crate::support_tickets::isolated::SupportHarness,slot:usize,command:Value)->Result<Value>{self.rules.support_call(harness,slot,command).await}

    pub(crate) async fn privacy_call(&self,harness:&crate::privacy::isolated::PrivacyHarness,slot:usize,command:Value)->Result<Value>{self.rules.privacy_call(harness,slot,command).await}

    pub async fn from_environment() -> Result<Self> {
        let rules = RulesApp::from_environment().await?;
        let root = std::env::var("DEV14_CUSTODY_ROOT").unwrap_or("/private/byob".into());
        let automation = AutomationHarness::fixture(std::path::Path::new(&root))
            .map_err(|_| "AUTOMATION_REGISTRY")?;
        Ok(Self { rules, automation })
    }
    pub fn identities(&self) -> crate::command_dispatch::mfa::SyntheticRoster {
        self.rules.identities()
    }
    pub fn local_http_access_cookie(&self, slot: usize) -> Option<String> {
        self.rules.local_http_access_cookie(slot)
    }
    pub async fn project(&mut self, slot: usize, command: Value) -> Result<Value> {
        self.rules.project(slot, command).await
    }
    pub async fn project_with_peer(
        &mut self,
        slot: usize,
        command: Value,
        peer: Option<usize>,
    ) -> Result<Value> {
        self.rules.project_with_peer(slot, command, peer).await
    }
    pub async fn byob(&self, slot: usize, command: Value) -> Result<Value> {
        self.rules.byob(slot, command).await
    }
    pub async fn intake(&self, slot: usize, command: Value, bot: FixtureBot) -> Result<Value> {
        self.rules.intake(slot, command, bot).await
    }
    pub async fn events(&self, slot: usize, command: Value) -> Result<Value> {
        self.rules.events(slot, command).await
    }
    pub async fn effects(&self, slot: usize, command: Value) -> Result<Value> {
        self.rules.effects(slot, command).await
    }
    pub async fn run(&self, slot: usize, operation_id: &str) -> Result<Value> {
        self.rules.run(slot, operation_id).await
    }
    pub async fn run_effect(&self, slot: usize, operation_id: &str) -> Result<Value> {
        self.rules.run_effect(slot, operation_id).await
    }
    pub async fn rules(&self, slot: usize, command: Value) -> Result<Value> {
        self.rules.call(slot, command).await
    }
    pub async fn call(&self, slot: usize, command: Value) -> Result<Value> {
        self.rules
            .automation_call(&self.automation, slot, command)
            .await
    }
    /// E1 dispatch fully commits before the E2 dispatch may evaluate. Outbox sends
    /// remain separate explicit .run calls, preserving accepted outside-SQL executor.
    pub async fn execute(&self, slot: usize, reserve: Value) -> Result<Value> {
        if reserve["kind"] != "reserve" {
            return Err("RESERVE");
        }
        let first = self.call(slot, reserve).await?;
        if first["status"] == "DENIED" || first["status"] == "COMMIT_OUTCOME_UNAVAILABLE" {
            return Ok(first);
        }
        let detail = &first["result"]["detail"];
        let id = detail["evaluation"]["id"].as_str().ok_or("EVALUATION")?;
        self.call(slot, json!({"kind":"complete","evaluation_id":id}))
            .await
    }
}

//! One isolated read-only evaluator client over accepted owner/event/effect routes.
use super::isolated::RulesHarness;
use crate::{byob::custody::FixtureBot, effect_outbox::demo::DemoApp as EffectsApp};
use serde_json::Value;
type Result<T> = std::result::Result<T, &'static str>;
pub struct DemoApp {
    effects: EffectsApp,
    rules: RulesHarness,
}
impl DemoApp {
    pub(crate) async fn support_call(&self,harness:&crate::support_tickets::isolated::SupportHarness,slot:usize,command:Value)->Result<Value>{self.effects.support_call(harness,slot,command).await}

    pub(crate) async fn privacy_call(&self,harness:&crate::privacy::isolated::PrivacyHarness,slot:usize,command:Value)->Result<Value>{self.effects.privacy_call(harness,slot,command).await}

    pub(crate) async fn automation_call(&self,harness:&crate::rule_automation::isolated::AutomationHarness,slot:usize,command:Value)->Result<Value>{self.effects.automation_call(harness,slot,command).await}

    pub async fn from_environment() -> Result<Self> {
        let effects = EffectsApp::from_environment().await?;
        let root = std::env::var("DEV14_CUSTODY_ROOT").unwrap_or("/private/byob".into());
        let rules =
            RulesHarness::fixture(std::path::Path::new(&root)).map_err(|_| "RULES_REGISTRY")?;
        Ok(Self { effects, rules })
    }
    pub fn identities(&self) -> crate::command_dispatch::mfa::SyntheticRoster {
        self.effects.identities()
    }
    pub fn local_http_access_cookie(&self, slot: usize) -> Option<String> {
        self.effects.local_http_access_cookie(slot)
    }
    pub async fn project(&mut self, slot: usize, command: Value) -> Result<Value> {
        self.effects.project(slot, command).await
    }
    pub async fn project_with_peer(
        &mut self,
        slot: usize,
        command: Value,
        peer: Option<usize>,
    ) -> Result<Value> {
        self.effects.project_with_peer(slot, command, peer).await
    }
    pub async fn byob(&self, slot: usize, command: Value) -> Result<Value> {
        self.effects.byob(slot, command).await
    }
    pub async fn intake(&self, slot: usize, command: Value, bot: FixtureBot) -> Result<Value> {
        self.effects.intake(slot, command, bot).await
    }
    pub async fn events(&self, slot: usize, command: Value) -> Result<Value> {
        self.effects.events(slot, command).await
    }
    pub async fn effects(&self, slot: usize, command: Value) -> Result<Value> {
        self.effects.call(slot, command).await
    }
    pub async fn run(&self, slot: usize, operation_id: &str) -> Result<Value> {
        self.effects.run(slot, operation_id).await
    }
    pub async fn run_effect(&self, slot: usize, operation_id: &str) -> Result<Value> {
        self.effects.run(slot, operation_id).await
    }
    pub async fn call(&self, slot: usize, command: Value) -> Result<Value> {
        self.effects.rules_call(&self.rules, slot, command).await
    }
}

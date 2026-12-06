//! One isolated client reusing actual DEV13–15 owner and private Sessions.
use super::isolated::EventInboxHarness;
use crate::byob::{custody::FixtureBot, demo::DemoApp as ByobApp};
use serde_json::Value;
type Result<T> = std::result::Result<T, &'static str>;
pub struct DemoApp {
    byob: ByobApp,
    events: EventInboxHarness,
}
impl DemoApp {
    pub(crate) async fn support_call(&self,harness:&crate::support_tickets::isolated::SupportHarness,slot:usize,command:Value)->Result<Value>{self.byob.support_call(harness,slot,command).await}

    pub(crate) async fn privacy_call(&self,harness:&crate::privacy::isolated::PrivacyHarness,slot:usize,command:Value)->Result<Value>{self.byob.privacy_call(harness,slot,command).await}

    pub(crate) async fn automation_call(&self,harness:&crate::rule_automation::isolated::AutomationHarness,slot:usize,command:Value)->Result<Value>{self.byob.automation_call(harness,slot,command).await}

    pub(crate) async fn rules_call(&self,harness:&crate::rules::isolated::RulesHarness,slot:usize,command:Value)->Result<Value>{self.byob.rules_call(harness,slot,command).await}

    pub(crate) async fn effect_call(&self,harness:&crate::effect_outbox::isolated::EffectOutboxHarness,slot:usize,command:Value,receipt:Option<crate::effect_outbox::executor::ExecutionReceipt>)->Result<(Value,Option<crate::effect_outbox::executor::CommittedExecution>)>{self.byob.effect_call(harness,slot,command,receipt).await}

    pub async fn from_environment() -> Result<Self> {
        let byob = ByobApp::from_environment().await?;
        let root = std::env::var("DEV14_CUSTODY_ROOT").unwrap_or("/private/byob".into());
        let events = EventInboxHarness::fixture(std::path::Path::new(&root))
            .map_err(|_| "EVENT_REGISTRY")?;
        Ok(Self { byob, events })
    }
    pub fn identities(&self) -> crate::command_dispatch::mfa::SyntheticRoster {
        self.byob.identities()
    }
    pub fn local_http_access_cookie(&self, slot: usize) -> Option<String> {
        self.byob.local_http_access_cookie(slot)
    }
    pub async fn project(&mut self, slot: usize, command: Value) -> Result<Value> {
        self.byob.project(slot, command).await
    }
    pub async fn project_with_peer(
        &mut self,
        slot: usize,
        command: Value,
        peer: Option<usize>,
    ) -> Result<Value> {
        self.byob.project_with_peer(slot, command, peer).await
    }
    pub async fn byob(&self, slot: usize, command: Value) -> Result<Value> {
        self.byob.call(slot, command).await
    }
    pub async fn intake(&self, slot: usize, command: Value, bot: FixtureBot) -> Result<Value> {
        self.byob.intake(slot, command, bot).await
    }
    pub async fn call(&self, slot: usize, command: Value) -> Result<Value> {
        self.byob.event_call(&self.events, slot, command).await
    }
}

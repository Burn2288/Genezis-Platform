//! Explicit genuine initiating-owner operated test runner, NOT production ServicePolicy.
use super::isolated::EffectOutboxHarness;
use crate::{byob::custody::FixtureBot, event_inbox::demo::DemoApp as EventApp};
use serde_json::{Value, json};
type Result<T> = std::result::Result<T, &'static str>;
pub struct DemoApp {
    events: EventApp,
    effects: EffectOutboxHarness,
}
impl DemoApp {
    pub(crate) async fn support_call(&self,harness:&crate::support_tickets::isolated::SupportHarness,slot:usize,command:Value)->Result<Value>{self.events.support_call(harness,slot,command).await}

    pub(crate) async fn privacy_call(&self,harness:&crate::privacy::isolated::PrivacyHarness,slot:usize,command:Value)->Result<Value>{self.events.privacy_call(harness,slot,command).await}

    pub(crate) async fn automation_call(&self,harness:&crate::rule_automation::isolated::AutomationHarness,slot:usize,command:Value)->Result<Value>{self.events.automation_call(harness,slot,command).await}

    pub(crate) async fn rules_call(&self,harness:&crate::rules::isolated::RulesHarness,slot:usize,command:Value)->Result<Value>{self.events.rules_call(harness,slot,command).await}

    pub async fn from_environment() -> Result<Self> {
        let events = EventApp::from_environment().await?;
        let root = std::env::var("DEV14_CUSTODY_ROOT").unwrap_or("/private/byob".into());
        let effects = EffectOutboxHarness::fixture(std::path::Path::new(&root))
            .map_err(|_| "EFFECT_REGISTRY")?;
        Ok(Self { events, effects })
    }
    pub fn identities(&self) -> crate::command_dispatch::mfa::SyntheticRoster {
        self.events.identities()
    }
    pub fn local_http_access_cookie(&self, slot: usize) -> Option<String> {
        self.events.local_http_access_cookie(slot)
    }
    pub async fn project(&mut self, slot: usize, command: Value) -> Result<Value> {
        self.events.project(slot, command).await
    }
    pub async fn project_with_peer(
        &mut self,
        slot: usize,
        command: Value,
        peer: Option<usize>,
    ) -> Result<Value> {
        self.events.project_with_peer(slot, command, peer).await
    }
    pub async fn byob(&self, slot: usize, command: Value) -> Result<Value> {
        self.events.byob(slot, command).await
    }
    pub async fn intake(&self, slot: usize, command: Value, bot: FixtureBot) -> Result<Value> {
        self.events.intake(slot, command, bot).await
    }
    pub async fn events(&self, slot: usize, command: Value) -> Result<Value> {
        self.events.call(slot, command).await
    }
    pub async fn call(&self, slot: usize, command: Value) -> Result<Value> {
        let (v, _work) = self
            .events
            .effect_call(&self.effects, slot, command, None)
            .await?;
        Ok(v)
    }
    /// Each dispatch below fully commits and consumes its UOW. The finite adapter
    /// receives ONLY a kernel-commit-released work object, never SQL or raw token.
    pub async fn run(&self, slot: usize, operation_id: &str) -> Result<Value> {
        let (claim, _) = self
            .events
            .effect_call(
                &self.effects,
                slot,
                json!({"kind":"claim","operation_id":operation_id}),
                None,
            )
            .await?;
        if claim["status"] == "DENIED" || claim["status"] == "COMMIT_OUTCOME_UNAVAILABLE" {
            return Ok(claim);
        }
        let attempt = claim["result"]["detail"]["prepared"]["attempt"].clone();
        let (start, work) = self
            .events
            .effect_call(
                &self.effects,
                slot,
                json!({"kind":"start","attempt":attempt}),
                None,
            )
            .await?;
        let Some(work) = work else { return Ok(start) };
        // No live SQL transaction/lock/connection is passed to the actual adapter.
        let receipt = self
            .effects
            .execute_committed(work)
            .map_err(|_| "ADAPTER_OUTCOME_UNAVAILABLE")?;
        let (finalized, _) = self
            .events
            .effect_call(
                &self.effects,
                slot,
                json!({"kind":"complete","attempt":attempt}),
                Some(receipt),
            )
            .await?;
        Ok(finalized)
    }
}

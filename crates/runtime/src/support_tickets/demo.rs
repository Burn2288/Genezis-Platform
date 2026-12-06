//! Finite support client; account cookies stay in the accepted private client.
use super::{
    isolated::SupportHarness,
    shared::{HoursProfile, SupportProviders},
};
use crate::rule_automation::demo::DemoApp as AutomationApp;
use serde_json::Value;
type Result<T> = std::result::Result<T, &'static str>;
pub struct DemoApp {
    automation: AutomationApp,
    support: SupportHarness,
}
impl DemoApp {
    pub async fn from_environment() -> Result<Self> {
        Self::from_environment_with_hours(HoursProfile::CurrentUtc).await
    }
    /// Server fixture selection only; no request field changes this profile.
    pub async fn from_environment_with_hours(hours: HoursProfile) -> Result<Self> {
        let automation = AutomationApp::from_environment().await?;
        let providers = SupportProviders::fixture(automation.identities(), hours);
        let support = SupportHarness::fixture(providers).map_err(|_| "SUPPORT_REGISTRY")?;
        Ok(Self {
            automation,
            support,
        })
    }
    pub fn identities(&self) -> crate::command_dispatch::mfa::SyntheticRoster {
        self.automation.identities()
    }
    pub fn local_http_access_cookie(&self, slot: usize) -> Option<String> {
        self.automation.local_http_access_cookie(slot)
    }
    pub async fn project(&mut self, slot: usize, command: Value) -> Result<Value> {
        self.automation.project(slot, command).await
    }
    pub async fn project_with_peer(
        &mut self,
        slot: usize,
        command: Value,
        peer: Option<usize>,
    ) -> Result<Value> {
        self.automation.project_with_peer(slot, command, peer).await
    }
    pub async fn byob(&self, slot: usize, command: Value) -> Result<Value> {
        self.automation.byob(slot, command).await
    }
    pub async fn intake(
        &self,
        slot: usize,
        command: Value,
        bot: crate::byob::custody::FixtureBot,
    ) -> Result<Value> {
        self.automation.intake(slot, command, bot).await
    }
    pub async fn events(&self, slot: usize, command: Value) -> Result<Value> {
        self.automation.events(slot, command).await
    }
    pub async fn effects(&self, slot: usize, command: Value) -> Result<Value> {
        self.automation.effects(slot, command).await
    }
    pub async fn run_effect(&self, slot: usize, operation_id: &str) -> Result<Value> {
        self.automation.run_effect(slot, operation_id).await
    }
    pub async fn call(&self, slot: usize, command: Value) -> Result<Value> {
        self.automation
            .support_call(&self.support, slot, command)
            .await
    }
    pub async fn rules(&self, slot: usize, command: Value) -> Result<Value> {
        self.automation.rules(slot, command).await
    }
    pub async fn automation(&self, slot: usize, command: Value) -> Result<Value> {
        self.automation.call(slot, command).await
    }
    pub async fn execute_automation(&self, slot: usize, reserve: Value) -> Result<Value> {
        self.automation.execute(slot, reserve).await
    }
    pub(crate) async fn privacy_call(
        &self,
        harness: &crate::privacy::isolated::PrivacyHarness,
        slot: usize,
        command: Value,
    ) -> Result<Value> {
        self.automation.privacy_call(harness, slot, command).await
    }
}

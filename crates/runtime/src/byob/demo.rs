//! One isolated client, real DEV13 project Sessions retained privately.
use super::{custody::FixtureBot, isolated::ByobHarness};
use serde_json::Value;
type Result<T> = std::result::Result<T, &'static str>;
pub struct DemoApp {
    project: crate::project_team::demo::DemoApp,
    byob: ByobHarness,
}
impl DemoApp {
    pub(crate) async fn support_call(&self,harness:&crate::support_tickets::isolated::SupportHarness,slot:usize,command:Value)->Result<Value>{self.project.support_call(harness,slot,command).await}

    pub(crate) async fn privacy_call(&self,harness:&crate::privacy::isolated::PrivacyHarness,slot:usize,command:Value)->Result<Value>{self.project.privacy_call(harness,slot,command).await}

    pub(crate) async fn automation_call(&self,harness:&crate::rule_automation::isolated::AutomationHarness,slot:usize,command:Value)->Result<Value>{self.project.automation_call(harness,slot,command).await}

    pub(crate) async fn rules_call(&self,harness:&crate::rules::isolated::RulesHarness,slot:usize,command:Value)->Result<Value>{self.project.rules_call(harness,slot,command).await}

    pub(crate) async fn effect_call(&self,harness:&crate::effect_outbox::isolated::EffectOutboxHarness,slot:usize,command:Value,receipt:Option<crate::effect_outbox::executor::ExecutionReceipt>)->Result<(Value,Option<crate::effect_outbox::executor::CommittedExecution>)>{self.project.effect_call(harness,slot,command,receipt).await}

    pub async fn from_environment() -> Result<Self> {
        let project = crate::project_team::demo::DemoApp::from_environment().await?;
        let root = std::env::var("DEV14_CUSTODY_ROOT").unwrap_or("/private/byob".into());
        let byob = project.byob_harness(std::path::Path::new(&root))?;
        Ok(Self { project, byob })
    }
    pub fn identities(&self) -> crate::command_dispatch::mfa::SyntheticRoster {
        self.project.identities()
    }
    pub fn local_http_access_cookie(&self, slot: usize) -> Option<String> {
        self.project.local_http_access_cookie(slot)
    }
    pub async fn project(&mut self, slot: usize, command: Value) -> Result<Value> {
        self.project.call(slot, command).await
    }
    pub async fn project_with_peer(
        &mut self,
        slot: usize,
        command: Value,
        peer: Option<usize>,
    ) -> Result<Value> {
        self.project.call_with_peer(slot, command, peer).await
    }
    pub async fn call(&self, slot: usize, command: Value) -> Result<Value> {
        let peer = if matches!(
            command["kind"].as_str(),
            Some(
                "prepare_intake"
                    | "prepare_binding"
                    | "prepare_resource"
                    | "prepare_rotate"
                    | "prepare_disconnect"
                    | "prepare_transfer"
                    | "commit"
            )
        ) {
            Some(3)
        } else {
            None
        };
        self.project
            .byob_call(&self.byob, slot, command, peer, None)
            .await
    }
    pub(crate) async fn event_call(&self,harness:&crate::event_inbox::isolated::EventInboxHarness,slot:usize,command:Value)->Result<Value>{self.project.event_call(harness,slot,command).await}
    /// Separate opaque private input channel. No raw token JSON/argv/env/read DTO.
    pub async fn intake(&self, slot: usize, command: Value, bot: FixtureBot) -> Result<Value> {
        let token = self.byob.fixture_input(bot);
        self.project
            .byob_call(&self.byob, slot, command, Some(3), Some(token))
            .await
    }
}

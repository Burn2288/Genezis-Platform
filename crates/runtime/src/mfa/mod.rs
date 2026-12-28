//! Minimal durable MFA domain; default/production producers remain unavailable.
pub(crate) mod factors;
pub mod step_up;
pub mod recovery;
pub mod shared;
pub(crate) mod store;
#[cfg(all(feature="dev07-isolated-harness", debug_assertions, target_os="linux"))]
pub(crate) mod service;

use serde::{Deserialize, Serialize};
/// Private persisted aggregate, never a public response or authority source.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MfaState {
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub(crate) idle_floor_us: std::collections::BTreeMap<String, i64>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub(crate) idle_minutes: std::collections::BTreeMap<String, i64>,
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    #[serde(default)]
    pub(crate) platform_restrictions: crate::core_ops::browser_session::platform_admin::UserRestrictions,
    #[cfg(feature = "ft-provisioning")]
    #[serde(default)]
    pub(crate) platform_settings: crate::core_ops::browser_session::platform_settings::Settings,
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    #[serde(default)]
    pub(crate) ft_projects: crate::core_ops::ft_projects::Navigation,
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    #[serde(default)]
    pub(crate) ft_commands: crate::core_ops::ft_commands::CommandState,
    pub(crate) factors: factors::FactorState,
    pub(crate) step_up: step_up::StepUpState,
    pub(crate) recovery: recovery::RecoveryState,
    pub(crate) counter: u64,
    #[serde(default)]
    pub(crate) support: crate::support_tickets::model::SupportState,
    #[serde(default)]
    pub(crate) op_case: crate::op_case::model::OpCaseState,
    #[serde(default)]
    pub(crate) privacy: crate::privacy::model::PrivacyState,
    #[serde(default)]
    pub(crate) causal:crate::rule_automation::model::CausalState,
    #[serde(default)]
    pub(crate) automation_kill:crate::rule_automation::kill::KillState,
    #[serde(default)]
    pub(crate) rules:crate::rules::model::RuleState,
    #[serde(default)]
    pub(crate) rules_inputs:crate::rules::shared::InputState,
    #[serde(default)]
    pub(crate) effect_outbox:crate::effect_outbox::model::OutboxState,
    #[serde(default)]
    pub(crate) event_inbox:crate::event_inbox::model::InboxState,
    #[serde(default)]
    pub(crate) byob:crate::byob::model::ByobState,
    #[serde(default)]
    pub(crate) project_team:crate::project_team::model::ProjectTeamState,
    #[serde(default)]
    pub(crate) authority: crate::authority::model::AuthorityState,
    #[serde(default)]
    pub(crate) ux_home: crate::core_ops::home_projection::UxHomeState,
    #[serde(default)]
    pub(crate) preferences: crate::core_ops::preferences::PreferencesState,
    #[serde(default)]
    pub(crate) management_ops: crate::core_ops::management_ops::ManagementOpsState,
    #[serde(default)]
    pub(crate) onboarding: crate::core_ops::onboarding::model::OnboardingState,
    #[serde(default)]
    pub(crate) entry: crate::core_ops::entry::model::EntryControlState,
    #[serde(default)]
    pub(crate) access_queue: crate::core_ops::access_queue::model::AccessQueueState,
    #[serde(default)]
    pub(crate) spaces: crate::core_ops::spaces::model::SpacesState,
    #[serde(default)]
    pub(crate) migration: crate::core_ops::migration::model::MigrationState,
    #[serde(default)]
    pub(crate) moderation: crate::core_ops::moderation::model::ModerationState,
    #[serde(default)]
    pub(crate) rule_editor: crate::core_ops::rule_editor::model::RuleEditorState,
    #[serde(default)]
    pub(crate) detectors: crate::core_ops::detectors::model::DetectorsState,
    #[serde(default)]
    pub(crate) portal: crate::core_ops::portal::model::PortalState,
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    #[serde(default)]
    pub(crate) authority_demo: crate::authority::service::AuthorityDemo,
    #[cfg(not(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux")))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) authority_demo: Option<serde_json::Value>,
    #[cfg(all(feature="dev07-isolated-harness", debug_assertions, target_os="linux"))]
    pub(crate) demo: service::DemoState,
    #[cfg(not(all(feature="dev07-isolated-harness", debug_assertions, target_os="linux")))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) demo: Option<serde_json::Value>,
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    #[serde(default)]
    pub(crate) byob_demo:crate::byob::service::DemoState,
    #[cfg(not(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux")))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) byob_demo: Option<serde_json::Value>,
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    #[serde(default)]
    pub(crate) project_team_demo:crate::project_team::service::DemoState,
    #[cfg(not(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux")))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) project_team_demo: Option<serde_json::Value>,
}

#[cfg(all(feature="dev07-isolated-harness", debug_assertions, target_os="linux"))]
pub mod browser;

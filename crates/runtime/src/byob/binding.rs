//! DEV14 S2 binding lifecycle, same existing aggregate/UOW; no token input.
//! S4 necessary existing authority seam: add Action::BindingManage serialized
//! "binding.manage" and explicit owner root capability (including bounded
//! synthetic fixture). Use current DEV12 policy; do not map owner role to allow.
//! S1 requested custody seam: current server receipt selector -> nonserializable
//! verified receipt tied project/actor/session/audience/resource/bot/version,
//! same UOW and expiry; validate/consume it atomically at stage. Never HTTP seal.
//! S3 requested control seam: current server evidence selector -> verify exact
//! project/actor/bot/resource/binding epoch/version and expiry in this UOW;
//! activate requires independent control, never getMe/token possession.
//! S4 binds PLAN intent_payload to actual fresh DEV11 proof and applicable
//! independent approval, consumes them with custody/state/audit/receipt in ONE
//! commit. Stage/activate plans alone are neither MFA proof nor persisted result.
use super::model::*;
use crate::{
    authority::{model::{Action, AuthorityState, Role, Scope}, policy},
    identity::store::{IdentityUnitOfWork, UowBinding},
    mfa::shared::VerifiedActor,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag="kind",rename_all="snake_case",deny_unknown_fields)]
pub(crate) enum BindingMutation {
    Stage { project_id: String, resource_id: String, custody_receipt_id: String, expected_receipt_version: u64 },
    Activate { binding_id: String, expected_version: u64, control_evidence_id: String, expected_control_version: u64 },
}
/// Noncloneable/nonserializable transaction-local metadata, never a client allow.
pub(crate) struct BindingPlan {
    request: BindingMutation,
    actor: String,
    session: String,
    state_version: u64,
    authority_version: u64,
    scope: Scope,
    target_id: String,
    target_version: u64,
    binding: UowBinding,
}
impl BindingPlan {
    pub(crate) fn scope(&self)->&Scope { &self.scope }
    pub(crate) fn action(&self)->&'static str { "binding.manage" }
    pub(crate) fn target_id(&self)->&str { &self.target_id }
    pub(crate) fn target_version(&self)->u64 { self.target_version }
    pub(crate) fn intent_payload(&self)->ByobResult<Vec<u8>> {
        serde_json::to_vec(&(self.state_version,self.authority_version,&self.request))
            .map_err(|_|ByobError::InvalidInput)
    }
}
/// Safe ordinary response deliberately excludes custody/control internals.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct BindingView {
    pub(crate) id:String,
    pub(crate) project_id:String,
    pub(crate) bot_id:String,
    pub(crate) version:u64,
    pub(crate) epoch:u64,
    pub(crate) status:BindingStatus,
    pub(crate) created_at:i64,
    pub(crate) activated_at:Option<i64>,
}
impl From<&BotBinding> for BindingView {
    fn from(value:&BotBinding)->Self {
        Self { id:value.id.clone(),project_id:value.project_id.clone(),bot_id:value.bot_id.clone(),
            version:value.version,epoch:value.epoch,status:value.status,created_at:value.created_at,activated_at:value.activated_at }
    }
}

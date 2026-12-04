//! DEV14 shared persisted data in the ONE existing locked MFA aggregate.
//! S1 owns custody::CustodyState, S3 owns resources::ResourceState. Both must
//! support Default/Clone/serde; custody must never put raw token in Debug/DTO.
//! S4 adds serde(default) ByobState to MfaState under its existing aggregate lock.
//! This lock must cover ALL tenants for global bot ACTIVE uniqueness, not a
//! per-tenant filtered read. No new PostgreSQL subsystem or trusted role flags.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum BindingStatus { Staged, Active }
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BotBinding {
    pub(crate) id: String,
    pub(crate) project_id: String,
    pub(crate) bot_id: String,
    pub(crate) version: u64,
    pub(crate) epoch: u64,
    pub(crate) status: BindingStatus,
    pub(crate) custody_receipt_id: String,
    pub(crate) staged_by: String,
    pub(crate) audience: String,
    pub(crate) ownership_epoch: u64,
    pub(crate) created_at: i64,
    pub(crate) activated_at: Option<i64>,
    pub(crate) control_evidence_id: Option<String>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ByobState {
    pub(crate) version: u64,
    pub(crate) bindings: BTreeMap<String, BotBinding>,
    pub(crate) custody: super::custody::CustodyState,
    pub(crate) resources: super::resources::ResourceState,
}
impl Default for ByobState {
    fn default() -> Self {
        Self { version: 1, bindings: BTreeMap::new(), custody: Default::default(), resources: Default::default() }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ByobError { Denied, Conflict, InvalidInput, Expired, EntropyUnavailable }
impl std::fmt::Display for ByobError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "BYOB:{self:?}") }
}
impl std::error::Error for ByobError {}
pub(crate) type ByobResult<T> = Result<T, ByobError>;
pub(crate) fn valid_id(id: &str) -> ByobResult<()> {
    crate::authority::model::validate_id(id).map_err(|_| ByobError::InvalidInput)
}
pub(crate) fn next(version: u64) -> ByobResult<u64> {
    version.checked_add(1).ok_or(ByobError::Conflict)
}

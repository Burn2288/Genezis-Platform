//! DEV14 shared persisted data in the ONE existing locked MFA aggregate.
//! S1 owns protected private custody + ReceiptView; S3 owns ResourceState.
//! Only SAFE custody ReceiptView facts persist here; never a token/private path.
//! S4 adds serde(default) ByobState to MfaState under its existing aggregate lock.
//! This lock must cover ALL tenants for global bot ACTIVE uniqueness, not a
//! per-tenant filtered read. No new PostgreSQL subsystem or trusted role flags.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum BindingStatus {
    Staged,
    Active,
    Disabled,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BotBinding {
    pub(crate) id: String,
    pub(crate) project_id: String,
    pub(crate) bot_id: String,
    pub(crate) primary_resource_id: String,
    pub(crate) version: u64,
    pub(crate) epoch: u64,
    #[serde(default = "initial_credential_epoch")]
    pub(crate) credential_epoch: u64,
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
    pub(crate) custody_receipts: BTreeMap<String, CustodyReceiptRecord>,
    pub(crate) resources: super::resources::ResourceState,
    #[serde(default)]
    pub(crate) transfers: super::transfer::TransferState,
}
impl Default for ByobState {
    fn default() -> Self {
        Self {
            version: 1,
            bindings: BTreeMap::new(),
            custody_receipts: BTreeMap::new(),
            resources: Default::default(),
            transfers: Default::default(),
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ByobError {
    Denied,
    Conflict,
    InvalidInput,
    Expired,
    EntropyUnavailable,
}
impl std::fmt::Display for ByobError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "BYOB:{self:?}")
    }
}
impl std::error::Error for ByobError {}
pub(crate) type ByobResult<T> = Result<T, ByobError>;
pub(crate) fn valid_id(id: &str) -> ByobResult<()> {
    crate::authority::model::validate_id(id).map_err(|_| ByobError::InvalidInput)
}
pub(crate) fn next(version: u64) -> ByobResult<u64> {
    version.checked_add(1).ok_or(ByobError::Conflict)
}

impl ByobState {
    /// Storage shape/global uniqueness only; never an authorization decision.
    pub(crate) fn validate_bindings(&self) -> ByobResult<()> {
        if self.version == 0 {
            return Err(ByobError::InvalidInput);
        }
        let mut active_bots = std::collections::BTreeSet::new();
        for (key, binding) in &self.bindings {
            for id in [
                &binding.id,
                &binding.project_id,
                &binding.bot_id,
                &binding.primary_resource_id,
                &binding.custody_receipt_id,
                &binding.staged_by,
                &binding.audience,
            ] {
                valid_id(id)?;
            }
            if key != &binding.id
                || binding.version == 0
                || binding.epoch == 0
                || binding.credential_epoch == 0
                || binding.ownership_epoch == 0
            {
                return Err(ByobError::InvalidInput);
            }
            match binding.status {
                BindingStatus::Staged
                    if binding.activated_at.is_some() || binding.control_evidence_id.is_some() =>
                {
                    return Err(ByobError::InvalidInput)
                }
                BindingStatus::Active => {
                    if binding.activated_at.is_none()
                        || binding.control_evidence_id.is_none()
                        || !active_bots.insert(&binding.bot_id)
                    {
                        return Err(ByobError::Conflict);
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}

/// Ordinary committed receipt facts. The private S1 store must resolve a genuine
/// seal before stage/activation; deserializing this row never creates that seal.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CustodyReceiptRecord {
    pub(crate) view: super::custody::ReceiptView,
    pub(crate) version: u64,
    pub(crate) binding_id: Option<String>,
}

/// Accepted DEV14 rows had no separate credential epoch.
fn initial_credential_epoch() -> u64 {
    1
}

#[cfg(test)]
mod lifecycle_compatibility_tests {
    use super::*;

    #[test]
    fn accepted_dev14_record_keeps_reference_and_defaults_credential_epoch() {
        let old = serde_json::json!({
            "id":"binding","project_id":"project","bot_id":"bot",
            "primary_resource_id":"resource","version":2,"epoch":1,
            "status":"ACTIVE","custody_receipt_id":"receipt","staged_by":"owner",
            "audience":"audience","ownership_epoch":1,"created_at":100,
            "activated_at":110,"control_evidence_id":"control"
        });
        let binding: BotBinding = serde_json::from_value(old).unwrap();
        assert_eq!(binding.credential_epoch, 1);
        assert_eq!(binding.custody_receipt_id, "receipt");
        assert_eq!(binding.status, BindingStatus::Active);
        let roundtrip: BotBinding =
            serde_json::from_slice(&serde_json::to_vec(&binding).unwrap()).unwrap();
        assert_eq!(roundtrip, binding);
        let old_empty: ByobState = serde_json::from_str("{}").unwrap();
        assert!(old_empty.transfers.records.is_empty());
        assert_eq!(old_empty.version, 1);
    }
}

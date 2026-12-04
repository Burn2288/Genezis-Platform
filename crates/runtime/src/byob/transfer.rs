//! DEV15 two-phase LOCAL transfer. Source release disables management first;
//! target acceptance reuses the actual DEV14 binding activation plan/apply.
//! S4 consumes each owner's fresh exact-intent proof/independent approval and
//! commits these working copies with its actual audit/receipt in the SAME UOW.
//! No fabricated source actor, token authority, SQL or external outcome rewrite.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum TransferStatus {
    Released,
    Accepted,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TransferRecord {
    pub(crate) id: String,
    pub(crate) version: u64,
    pub(crate) status: TransferStatus,
    pub(crate) source_project_id: String,
    pub(crate) source_binding_id: String,
    pub(crate) source_binding_version: u64,
    pub(crate) source_binding_epoch: u64,
    pub(crate) source_credential_epoch: u64,
    pub(crate) source_owner_id: String,
    pub(crate) source_membership_epoch: u64,
    pub(crate) source_ownership_epoch: u64,
    pub(crate) target_project_id: String,
    pub(crate) target_binding_id: String,
    pub(crate) target_binding_version: u64,
    pub(crate) target_ownership_epoch: u64,
    pub(crate) bot_id: String,
    pub(crate) release_receipt_id: String,
    pub(crate) acceptance_receipt_id: Option<String>,
    pub(crate) released_at: i64,
    pub(crate) expires_at: i64,
    pub(crate) accepted_at: Option<i64>,
}
/// S2 embeds `#[serde(default)] transfers: transfer::TransferState` in ByobState.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct TransferState {
    pub(crate) records: BTreeMap<String, TransferRecord>,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum TransferMutation {
    Release {
        source_binding_id: String,
        expected_source_version: u64,
        target_binding_id: String,
        expected_target_version: u64,
    },
    Accept {
        transfer_id: String,
        expected_transfer_version: u64,
        control_evidence_id: String,
        expected_control_version: u64,
    },
}

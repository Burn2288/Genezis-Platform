//! DEV15 S1 lifecycle seam. Current data is loaded under the existing global
//! MFA aggregate lock; S4 consumes exact fresh proof/approval and persists switch,
//! audit and receipt in that SAME UOW. No second auth or PostgreSQL subsystem.
//! Old private files/receipts are historical, NEVER current authorization.
use serde::{Deserialize, Serialize};

/// Untrusted selection/comparison metadata, not permission.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActiveCredentialExpectation {
    pub binding_id: String,
    pub custody_receipt_id: String,
    pub binding_epoch: u64,
    pub credential_epoch: u64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SyntheticUseSignal {
    ProtectedLocalCredentialVerified,
}
/// Safe ordinary result. Contains no token, path, digest, signing key or 'owner'.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ActiveCredentialView {
    pub binding_id: String,
    pub project_id: String,
    pub bot_id: String,
    pub custody_receipt_id: String,
    pub binding_epoch: u64,
    pub credential_epoch: u64,
    pub synthetic_use: SyntheticUseSignal,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RotationRequest {
    pub(crate) binding_id: String,
    pub(crate) expected_version: u64,
    pub(crate) expected_binding_epoch: u64,
    pub(crate) expected_credential_epoch: u64,
    pub(crate) new_custody_receipt_id: String,
}
// Actual plan/apply uses S2's current model credential_epoch(default1) and common
// authorize_owner helper. S4 must bind plan.intent_payload() and target version
// to existing MFA, then apply on current working state, never a body confirmed bool.
// resolve_active will issue only a closed private current-binding permit to the
// custody reader; candidate expiry checks remain unchanged. No token getter.

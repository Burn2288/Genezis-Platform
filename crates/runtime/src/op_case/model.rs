//! Canonical durable data model for DEV-21 OP_CASE & Scoped Diagnostics.
//! Persisted inside `MfaState.op_case`; data records alone never grant authority.
#![allow(dead_code)]

use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fmt};

pub(crate) const MAX_OP_ID_LEN: usize = 128;
pub(crate) const LOGIN_CHALLENGE_TTL_SECS: i64 = 300;
pub(crate) const ASSERTION_MAX_AGE_SECS: i64 = 60;
pub(crate) const STEP_UP_PROOF_TTL_SECS: i64 = 120;
pub(crate) const OP_SESSION_TTL_SECS: i64 = 8 * 3600;
pub(crate) const OP_SESSION_IDLE_TTL_SECS: i64 = 30 * 60;
pub(crate) const OP_CASE_MAX_TTL_SECS: i64 = 8 * 3600;
pub(crate) const OP_APPROVAL_MAX_TTL_SECS: i64 = 900;
pub(crate) const OP_JIT_MAX_TTL_SECS: i64 = 1800;
pub(crate) const OP_CURSOR_TTL_SECS: i64 = 900;
pub(crate) const MAX_DIAGNOSTIC_ROWS: usize = 10;
pub(crate) const MAX_DIAGNOSTIC_WIRE_BYTES: usize = 8192;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum OpRole {
    Requester,
    Authorizer,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum OpJitAction {
    DiagnosticsRead,
    ConfigRead,
    ConfigApply,
    ConfigActivate,
    ConfigMigrate,
    ReleaseSwitch,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE", deny_unknown_fields)]
pub(crate) enum OpCaseScope {
    TenantCase {
        tenant_id: String,
        ticket_id: String,
        resource_ids: Vec<String>,
    },
    Deployment {
        deployment_id: String,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum OpCaseStateKind {
    Open,
    Closed,
    Expired,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum JitGrantState {
    Pending,
    Active,
    Rejected,
    Revoked,
    Closed,
    Expired,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum ApprovalState {
    Pending,
    Approved,
    Rejected,
    Revoked,
    Expired,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum OpProofAction {
    OpJitRequest,
    OpJitDecide,
    OpJitRevoke,
    OpConfigApply,
    OpConfigActivate,
    OpConfigMigrate,
    OpReleaseSwitch,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum OpProofPhase {
    JitRequest,
    JitDecide,
    JitRevoke,
    ConfigApply,
    ConfigActivate,
    ConfigMigrate,
    ReleaseSwitch,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum OpChallengePurpose {
    Login,
    StepUp,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum OpCommand {
    OpLoginBegin,
    OpSessionEstablish,
    OpSessionRead,
    OpSessionRevoke,
    OpStepUpBegin,
    OpProofEstablish,
    OpCaseOpen,
    OpJitRequest,
    OpJitRead,
    OpJitDecide,
    OpJitRevoke,
    OpDiagnosticsRead,
}

impl OpCommand {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::OpLoginBegin => "OP_LOGIN_BEGIN",
            Self::OpSessionEstablish => "OP_SESSION_ESTABLISH",
            Self::OpSessionRead => "OP_SESSION_READ",
            Self::OpSessionRevoke => "OP_SESSION_REVOKE",
            Self::OpStepUpBegin => "OP_STEP_UP_BEGIN",
            Self::OpProofEstablish => "OP_PROOF_ESTABLISH",
            Self::OpCaseOpen => "OP_CASE_OPEN",
            Self::OpJitRequest => "OP_JIT_REQUEST",
            Self::OpJitRead => "OP_JIT_READ",
            Self::OpJitDecide => "OP_JIT_DECIDE",
            Self::OpJitRevoke => "OP_JIT_REVOKE",
            Self::OpDiagnosticsRead => "OP_DIAGNOSTICS_READ",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OpTrustHead {
    pub(crate) version: u64,
    pub(crate) auth_generation: u64,
    pub(crate) issuer_id: String,
    pub(crate) issuer_epoch: u64,
    pub(crate) provider_key_id: String,
    pub(crate) deployment_id: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OpRosterEntry {
    pub(crate) roster_id: String,
    pub(crate) issuer_id: String,
    pub(crate) provider_subject: String,
    pub(crate) allowed_fingerprints: Vec<String>,
    pub(crate) identity_epoch: u64,
    pub(crate) role_epoch: u64,
    pub(crate) role: OpRole,
    pub(crate) allowed_actions: Vec<OpJitAction>,
    pub(crate) tenant_scopes: Vec<String>,
    pub(crate) resource_scopes: Vec<String>,
    pub(crate) enabled: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OpPrincipal {
    pub(crate) id: String,
    pub(crate) roster_id: String,
    pub(crate) issuer_id: String,
    pub(crate) provider_subject: String,
    pub(crate) role: OpRole,
    pub(crate) identity_epoch: u64,
    pub(crate) role_epoch: u64,
    pub(crate) auth_generation: u64,
    pub(crate) active: bool,
    pub(crate) created_at: i64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OpFactor {
    pub(crate) id: String,
    pub(crate) principal_id: String,
    pub(crate) credential_fingerprint: String,
    pub(crate) factor_epoch: u64,
    pub(crate) active: bool,
    pub(crate) created_at: i64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OpActionBinding {
    pub(crate) action: OpProofAction,
    pub(crate) phase: OpProofPhase,
    pub(crate) case_id: String,
    pub(crate) target_id: String,
    pub(crate) expected_version: u64,
    pub(crate) intent_digest: String,
}

#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OpChallenge {
    pub(crate) id: String,
    pub(crate) purpose: OpChallengePurpose,
    pub(crate) roster_id: String,
    pub(crate) principal_id: Option<String>,
    pub(crate) session_id: Option<String>,
    pub(crate) nonce: String,
    pub(crate) init_secret_hash: String,
    pub(crate) action_binding: Option<OpActionBinding>,
    pub(crate) issued_at: i64,
    pub(crate) expires_at: i64,
    pub(crate) consumed: bool,
}

impl fmt::Debug for OpChallenge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpChallenge")
            .field("id", &self.id)
            .field("purpose", &self.purpose)
            .field("roster_id", &self.roster_id)
            .field("principal_id", &self.principal_id)
            .field("session_id", &self.session_id)
            .field("nonce", &"[REDACTED]")
            .field("init_secret_hash", &"[REDACTED]")
            .field("action_binding", &self.action_binding)
            .field("issued_at", &self.issued_at)
            .field("expires_at", &self.expires_at)
            .field("consumed", &self.consumed)
            .finish()
    }
}

#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OpSession {
    pub(crate) id: String,
    pub(crate) principal_id: String,
    pub(crate) factor_id: String,
    pub(crate) roster_id: String,
    pub(crate) source_assertion_id: String,
    pub(crate) provider_key_id: String,
    pub(crate) issuer_epoch: u64,
    pub(crate) identity_epoch: u64,
    pub(crate) role_epoch: u64,
    pub(crate) auth_generation: u64,
    pub(crate) secret_hash: String,
    pub(crate) created_at: i64,
    pub(crate) last_used_at: i64,
    pub(crate) expires_at: i64,
    pub(crate) idle_expires_at: i64,
    pub(crate) revoked: bool,
}

impl fmt::Debug for OpSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpSession")
            .field("id", &self.id)
            .field("principal_id", &self.principal_id)
            .field("factor_id", &self.factor_id)
            .field("roster_id", &self.roster_id)
            .field("source_assertion_id", &self.source_assertion_id)
            .field("provider_key_id", &self.provider_key_id)
            .field("issuer_epoch", &self.issuer_epoch)
            .field("identity_epoch", &self.identity_epoch)
            .field("role_epoch", &self.role_epoch)
            .field("auth_generation", &self.auth_generation)
            .field("secret_hash", &"[REDACTED]")
            .field("created_at", &self.created_at)
            .field("last_used_at", &self.last_used_at)
            .field("expires_at", &self.expires_at)
            .field("idle_expires_at", &self.idle_expires_at)
            .field("revoked", &self.revoked)
            .finish()
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OpProof {
    pub(crate) id: String,
    pub(crate) session_id: String,
    pub(crate) principal_id: String,
    pub(crate) factor_id: String,
    pub(crate) source_assertion_id: String,
    pub(crate) provider_key_id: String,
    pub(crate) issuer_epoch: u64,
    pub(crate) identity_epoch: u64,
    pub(crate) role_epoch: u64,
    pub(crate) auth_generation: u64,
    pub(crate) action_binding: OpActionBinding,
    pub(crate) issued_at: i64,
    pub(crate) expires_at: i64,
    pub(crate) consumed: bool,
    pub(crate) mutation_receipt_id: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OpCase {
    pub(crate) id: String,
    pub(crate) operator_principal_id: String,
    pub(crate) scope: OpCaseScope,
    pub(crate) reason_code: String,
    pub(crate) requested_actions: Vec<OpJitAction>,
    pub(crate) state: OpCaseStateKind,
    pub(crate) version: u64,
    pub(crate) created_at: i64,
    pub(crate) expires_at: i64,
    pub(crate) updated_at: i64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct JitGrant {
    pub(crate) id: String,
    pub(crate) case_id: String,
    pub(crate) operator_principal_id: String,
    pub(crate) requester_session_id: String,
    pub(crate) approval_id: String,
    pub(crate) scope: OpCaseScope,
    pub(crate) actions: Vec<OpJitAction>,
    pub(crate) state: JitGrantState,
    pub(crate) version: u64,
    pub(crate) requested_duration_seconds: i64,
    pub(crate) request_receipt_id: String,
    pub(crate) decision_receipt_id: Option<String>,
    pub(crate) revoke_receipt_id: Option<String>,
    pub(crate) created_at: i64,
    pub(crate) request_expires_at: i64,
    pub(crate) activated_at: Option<i64>,
    pub(crate) expires_at: Option<i64>,
    pub(crate) terminated_at: Option<i64>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OpApproval {
    pub(crate) id: String,
    pub(crate) grant_id: String,
    pub(crate) case_id: String,
    pub(crate) tenant_id: Option<String>,
    pub(crate) approver_principal_id: String,
    pub(crate) approver_session_id: Option<String>,
    pub(crate) state: ApprovalState,
    pub(crate) decision_receipt_id: Option<String>,
    pub(crate) created_at: i64,
    pub(crate) expires_at: i64,
    pub(crate) decided_at: Option<i64>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OpMutationReceipt {
    pub(crate) id: String,
    pub(crate) command: OpCommand,
    pub(crate) actor_principal_id: String,
    pub(crate) session_id: String,
    pub(crate) target_id: String,
    pub(crate) result_ref: String,
    pub(crate) idempotency_key: String,
    pub(crate) intent_digest: String,
    pub(crate) committed_at: i64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OpHistoryEntry {
    pub(crate) id: String,
    pub(crate) case_id: String,
    pub(crate) grant_id: Option<String>,
    pub(crate) actor_principal_id: String,
    pub(crate) command: OpCommand,
    pub(crate) state_label: String,
    pub(crate) version: u64,
    pub(crate) at: i64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OpAuditEntry {
    pub(crate) id: String,
    pub(crate) command: OpCommand,
    pub(crate) actor_principal_id: String,
    pub(crate) session_id: String,
    pub(crate) case_id: Option<String>,
    pub(crate) grant_id: Option<String>,
    pub(crate) outcome: String,
    pub(crate) at: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct OpCaseState {
    pub(crate) trust_head: Option<OpTrustHead>,
    pub(crate) roster: BTreeMap<String, OpRosterEntry>,
    pub(crate) principals: BTreeMap<String, OpPrincipal>,
    pub(crate) factors: BTreeMap<String, OpFactor>,
    pub(crate) used_assertions: BTreeMap<String, i64>,
    pub(crate) challenges: BTreeMap<String, OpChallenge>,
    pub(crate) sessions: BTreeMap<String, OpSession>,
    pub(crate) proofs: BTreeMap<String, OpProof>,
    pub(crate) cases: BTreeMap<String, OpCase>,
    pub(crate) grants: BTreeMap<String, JitGrant>,
    pub(crate) approvals: BTreeMap<String, OpApproval>,
    pub(crate) receipts: BTreeMap<String, OpMutationReceipt>,
    pub(crate) receipt_keys: BTreeMap<String, String>,
    pub(crate) history: Vec<OpHistoryEntry>,
    pub(crate) audit: Vec<OpAuditEntry>,
}

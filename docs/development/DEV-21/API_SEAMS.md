# DEV-21 — Exact Rust API Seams (`crate::op_case`)

All modules live under `crates/runtime/src/op_case/` and are gated `#[cfg(target_os = "linux")]` in `crates/runtime/src/lib.rs`, with `service`/`isolated`/`demo` gated `#[cfg(all(feature = "dev07-isolated-harness", debug_assertions, target_os = "linux"))]`. All modules reuse `crate::mfa::shared::{MfaError, MfaResult}` and `crate::identity::store::{IdentityUnitOfWork, UowBinding}` and persist into `MfaState.op_case` (`#[serde(default)]` in `crates/runtime/src/mfa/mod.rs`).

---

## 1. `op_case::model` & `op_case::store` (Owner: `s3`)

### `crates/runtime/src/op_case/model.rs`

```rust
use crate::mfa::shared::{MfaError, MfaResult};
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
    ConfigMigrate,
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
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum OpProofPhase {
    JitRequest,
    JitDecide,
    JitRevoke,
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
```

Struct contracts in `model.rs` (all `pub(crate)`, `#[serde(deny_unknown_fields)]`):
- `OpTrustHead { version: u64, auth_generation: u64, issuer_id: String, issuer_epoch: u64, provider_key_id: String, deployment_id: String }`
- `OpRosterEntry { roster_id: String, issuer_id: String, provider_subject: String, allowed_fingerprints: Vec<String>, identity_epoch: u64, role_epoch: u64, role: OpRole, allowed_actions: Vec<OpJitAction>, tenant_scopes: Vec<String>, resource_scopes: Vec<String>, enabled: bool }`
- `OpPrincipal { id: String, roster_id: String, issuer_id: String, provider_subject: String, role: OpRole, identity_epoch: u64, role_epoch: u64, auth_generation: u64, active: bool, created_at: i64 }`
- `OpFactor { id: String, principal_id: String, credential_fingerprint: String, factor_epoch: u64, active: bool, created_at: i64 }`
- `OpActionBinding { action: OpProofAction, phase: OpProofPhase, case_id: String, target_id: String, expected_version: u64, intent_digest: String }`
- `OpChallenge` (custom `Debug` redacting `nonce` and `init_secret_hash`): `{ id: String, purpose: OpChallengePurpose, roster_id: String, principal_id: Option<String>, session_id: Option<String>, nonce: String, init_secret_hash: String, action_binding: Option<OpActionBinding>, issued_at: i64, expires_at: i64, consumed: bool }`
- `OpSession` (custom `Debug` redacting `secret_hash`): `{ id: String, principal_id: String, factor_id: String, roster_id: String, source_assertion_id: String, provider_key_id: String, issuer_epoch: u64, identity_epoch: u64, role_epoch: u64, auth_generation: u64, secret_hash: String, created_at: i64, last_used_at: i64, expires_at: i64, idle_expires_at: i64, revoked: bool }`
- `OpProof`: `{ id: String, session_id: String, principal_id: String, factor_id: String, source_assertion_id: String, provider_key_id: String, issuer_epoch: u64, identity_epoch: u64, role_epoch: u64, auth_generation: u64, action_binding: OpActionBinding, issued_at: i64, expires_at: i64, consumed: bool, mutation_receipt_id: Option<String> }`
- `OpCase`: `{ id: String, operator_principal_id: String, scope: OpCaseScope, reason_code: String, requested_actions: Vec<OpJitAction>, state: OpCaseStateKind, version: u64, created_at: i64, expires_at: i64, updated_at: i64 }`
- `JitGrant`: `{ id: String, case_id: String, operator_principal_id: String, requester_session_id: String, approval_id: String, scope: OpCaseScope, actions: Vec<OpJitAction>, state: JitGrantState, version: u64, requested_duration_seconds: i64, request_receipt_id: String, decision_receipt_id: Option<String>, revoke_receipt_id: Option<String>, created_at: i64, request_expires_at: i64, activated_at: Option<i64>, expires_at: Option<i64>, terminated_at: Option<i64> }`
- `OpApproval`: `{ id: String, grant_id: String, case_id: String, tenant_id: Option<String>, approver_principal_id: String, approver_session_id: Option<String>, state: ApprovalState, decision_receipt_id: Option<String>, created_at: i64, expires_at: i64, decided_at: Option<i64> }`
- `OpMutationReceipt`: `{ id: String, command: OpCommand, actor_principal_id: String, session_id: String, target_id: String, result_ref: String, idempotency_key: String, intent_digest: String, committed_at: i64 }`
- `OpHistoryEntry`: `{ id: String, case_id: String, grant_id: Option<String>, actor_principal_id: String, command: OpCommand, state_label: String, version: u64, at: i64 }`
- `OpAuditEntry`: `{ id: String, command: OpCommand, actor_principal_id: String, session_id: String, case_id: Option<String>, grant_id: Option<String>, outcome: String, at: i64 }`
- `OpCaseState` (`#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)] #[serde(default, deny_unknown_fields)]`):
  - `pub(crate) trust_head: Option<OpTrustHead>`
  - `pub(crate) roster: BTreeMap<String, OpRosterEntry>`
  - `pub(crate) principals: BTreeMap<String, OpPrincipal>`
  - `pub(crate) factors: BTreeMap<String, OpFactor>`
  - `pub(crate) used_assertions: BTreeMap<String, i64>`
  - `pub(crate) challenges: BTreeMap<String, OpChallenge>`
  - `pub(crate) sessions: BTreeMap<String, OpSession>`
  - `pub(crate) proofs: BTreeMap<String, OpProof>`
  - `pub(crate) cases: BTreeMap<String, OpCase>`
  - `pub(crate) grants: BTreeMap<String, JitGrant>`
  - `pub(crate) approvals: BTreeMap<String, OpApproval>`
  - `pub(crate) receipts: BTreeMap<String, OpMutationReceipt>`
  - `pub(crate) receipt_keys: BTreeMap<String, String>`
  - `pub(crate) history: Vec<OpHistoryEntry>`
  - `pub(crate) audit: Vec<OpAuditEntry>`

### `crates/runtime/src/op_case/store.rs`

```rust
pub(crate) fn validate_id(id: &str) -> MfaResult<()>;
pub(crate) fn fresh_id(kind: &str) -> MfaResult<String>;
pub(crate) fn fresh_secret_hex() -> MfaResult<String>; // 32 random bytes as 64 hex chars
pub(crate) fn next_version(current: u64) -> MfaResult<u64>;
pub(crate) fn canonical_digest<T: Serialize>(value: &T) -> MfaResult<String>; // SHA-256 over RFC8785 canonical JSON
pub(crate) fn hmac_hex(key: &[u8], domain: &str, msg: &[u8]) -> MfaResult<String>;
pub(crate) fn constant_time_eq_hex(a: &str, b: &str) -> bool;
pub(crate) fn record_history(state: &mut OpCaseState, case_id: &str, grant_id: Option<&str>, actor_principal_id: &str, command: OpCommand, state_label: &str, version: u64, at: i64) -> MfaResult<()>;
pub(crate) fn record_audit(state: &mut OpCaseState, command: OpCommand, actor_principal_id: &str, session_id: &str, case_id: Option<&str>, grant_id: Option<&str>, outcome: &str, at: i64) -> MfaResult<String>;
pub(crate) fn lookup_idempotent(state: &OpCaseState, command: OpCommand, actor_principal_id: &str, idempotency_key: &str, intent_digest: &str) -> MfaResult<Option<OpMutationReceipt>>;
pub(crate) fn store_receipt(state: &mut OpCaseState, receipt: OpMutationReceipt) -> MfaResult<()>;
```

---

## 2. `op_case::identity` (Owner: `s1`)

```rust
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OpProviderAssertion {
    pub(crate) assertion_id: String,
    pub(crate) issuer_id: String,
    pub(crate) provider_key_id: String,
    pub(crate) issuer_epoch: u64,
    pub(crate) provider_subject: String,
    pub(crate) credential_fingerprint: String,
    pub(crate) challenge_id: String,
    pub(crate) nonce: String,
    pub(crate) purpose: OpChallengePurpose,
    pub(crate) audience: String,
    pub(crate) deployment_id: String,
    pub(crate) uv: bool,
    pub(crate) auth_time: i64,
    pub(crate) issued_at: i64,
    pub(crate) expires_at: i64,
}
// Custom Debug redacting nonce/provider_subject/credential_fingerprint.

pub(crate) const SYNTHETIC_OP_AUDIENCE: &str = "dev21.op.audience.v1";

pub(crate) fn seed_synthetic_trust(state: &mut OpCaseState, head: OpTrustHead, roster: Vec<OpRosterEntry>) -> MfaResult<()>;
pub(crate) fn verify_current_roster_entry<'a>(state: &'a OpCaseState, roster_id: &str) -> MfaResult<(&'a OpTrustHead, &'a OpRosterEntry)>;
pub(crate) fn verify_provider_assertion<'a>(state: &'a OpCaseState, challenge: &OpChallenge, assertion: &OpProviderAssertion, now: i64) -> MfaResult<(&'a OpTrustHead, &'a OpRosterEntry)>;
pub(crate) fn import_or_validate_principal_and_factor(state: &mut OpCaseState, head: &OpTrustHead, roster: &OpRosterEntry, assertion: &OpProviderAssertion, now: i64) -> MfaResult<(String, String)>;
pub(crate) fn assert_distinct_independent_principals(state: &OpCaseState, requester_principal_id: &str, approver_principal_id: &str) -> MfaResult<()>;
```

---

## 3. `op_case::session` (Owner: `s2`)

```rust
pub(crate) struct OpServerContext {
    principal_id: String,
    factor_id: String,
    session_id: String,
    roster_id: String,
    role: OpRole,
    issuer_epoch: u64,
    identity_epoch: u64,
    role_epoch: u64,
    auth_generation: u64,
    session_expires_at: i64,
    uow_binding: Option<UowBinding>,
}
// Custom Debug: "OpServerContext([REDACTED])". NO Deserialize.
impl OpServerContext {
    pub(crate) fn principal_id(&self) -> &str;
    pub(crate) fn factor_id(&self) -> &str;
    pub(crate) fn session_id(&self) -> &str;
    pub(crate) fn roster_id(&self) -> &str;
    pub(crate) fn role(&self) -> OpRole;
    pub(crate) fn issuer_epoch(&self) -> u64;
    pub(crate) fn identity_epoch(&self) -> u64;
    pub(crate) fn role_epoch(&self) -> u64;
    pub(crate) fn auth_generation(&self) -> u64;
    pub(crate) fn session_expires_at(&self) -> i64;
    pub(crate) fn matches_uow(&self, uow: &IdentityUnitOfWork) -> bool;
}

#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OpSessionHandle {
    pub(crate) session_id: String,
    pub(crate) secret: String,
}
// Custom Debug redacted.

#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OpInitiatorHandle {
    pub(crate) challenge_id: String,
    pub(crate) init_secret: String,
}
// Custom Debug redacted.

pub(crate) fn begin_login(state: &mut OpCaseState, mac_key: &[u8], roster_id: &str, now: i64) -> MfaResult<(OpInitiatorHandle, String)>;
pub(crate) fn establish_session(state: &mut OpCaseState, mac_key: &[u8], init: &OpInitiatorHandle, assertion: &OpProviderAssertion, now: i64) -> MfaResult<(OpSessionHandle, OpPrincipal)>;
pub(crate) fn authenticate_session(state: &mut OpCaseState, mac_key: &[u8], handle: &OpSessionHandle, now: i64, uow_binding: UowBinding) -> MfaResult<OpServerContext>;
pub(crate) fn revoke_session(state: &mut OpCaseState, ctx: &OpServerContext, now: i64) -> MfaResult<()>;
pub(crate) fn begin_step_up(state: &mut OpCaseState, mac_key: &[u8], ctx: &OpServerContext, binding: OpActionBinding, now: i64) -> MfaResult<(OpInitiatorHandle, String)>;
pub(crate) fn establish_proof(state: &mut OpCaseState, mac_key: &[u8], ctx: &OpServerContext, init: &OpInitiatorHandle, assertion: &OpProviderAssertion, now: i64) -> MfaResult<OpProof>;
```

---

## 4. `op_case::policy` (Owner: `s5`)

```rust
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum EffectiveGrantStatus {
    Absent,
    Pending,
    Active,
    Rejected,
    Revoked,
    Closed,
    Expired,
    CaseClosed,
    CaseExpired,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct JitStatusProjection {
    pub(crate) case_id: String,
    pub(crate) case_version: u64,
    pub(crate) case_state: OpCaseStateKind,
    pub(crate) case_expires_at: i64,
    pub(crate) grant_id: Option<String>,
    pub(crate) grant_version: Option<u64>,
    pub(crate) stored_grant_state: Option<JitGrantState>,
    pub(crate) grant_expires_at: Option<i64>,
    pub(crate) effective_state: EffectiveGrantStatus,
    pub(crate) allowed_actions: Vec<OpJitAction>,
    pub(crate) allowed_resource_ids: Vec<String>,
    pub(crate) diagnostics_ready: bool,
    pub(crate) history_count: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct AuthorizedDiagnosticScope {
    pub(crate) case_id: String,
    pub(crate) case_version: u64,
    pub(crate) grant_id: String,
    pub(crate) grant_version: u64,
    pub(crate) tenant_id: String,
    pub(crate) ticket_id: String,
    pub(crate) allowed_resource_ids: Vec<String>,
    pub(crate) authority_expires_at: i64,
}

pub(crate) fn validate_ticket_link(state: &MfaState, tenant_id: &str, ticket_id: &str, requested_resources: &[String]) -> MfaResult<()>;
pub(crate) fn read_own_jit_status(state: &MfaState, ctx: &OpServerContext, case_id: &str, grant_id: Option<&str>, now: i64) -> MfaResult<JitStatusProjection>;
pub(crate) fn authorize_scoped_diagnostics(state: &MfaState, ctx: &OpServerContext, case_id: &str, grant_id: &str, target_ticket_id: &str, requested_resource_id: Option<&str>, now: i64) -> MfaResult<AuthorizedDiagnosticScope>;
```

---

## 5. `op_case::jit` (Owner: `s4`)

```rust
#[derive(Clone, Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OpenCaseInput {
    pub(crate) scope: OpCaseScope,
    pub(crate) reason_code: String,
    pub(crate) requested_actions: Vec<OpJitAction>,
    pub(crate) duration_seconds: i64,
    pub(crate) idempotency_key: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RequestJitInput {
    pub(crate) case_id: String,
    pub(crate) requested_duration_seconds: i64,
    pub(crate) proof_id: String,
    pub(crate) idempotency_key: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DecideJitInput {
    pub(crate) grant_id: String,
    pub(crate) approve: bool,
    pub(crate) expected_version: u64,
    pub(crate) proof_id: String,
    pub(crate) idempotency_key: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RevokeJitInput {
    pub(crate) grant_id: String,
    pub(crate) expected_version: u64,
    pub(crate) proof_id: Option<String>,
    pub(crate) idempotency_key: String,
}

pub(crate) fn open_case(state: &mut MfaState, ctx: &OpServerContext, input: OpenCaseInput, now: i64) -> MfaResult<OpCase>;
pub(crate) fn request_jit(state: &mut MfaState, ctx: &OpServerContext, input: RequestJitInput, now: i64) -> MfaResult<(JitGrant, OpApproval, OpMutationReceipt)>;
pub(crate) fn decide_jit(state: &mut MfaState, ctx: &OpServerContext, input: DecideJitInput, now: i64) -> MfaResult<(JitGrant, OpApproval, OpMutationReceipt)>;
pub(crate) fn revoke_jit(state: &mut MfaState, ctx: &OpServerContext, input: RevokeJitInput, now: i64) -> MfaResult<(JitGrant, OpMutationReceipt)>;
```

Note on `jit.rs` vs `policy.rs` compilation order: `jit.rs` calls `crate::op_case::policy::validate_ticket_link` (which `s5` implements in Wave 2 alongside `s4`, so `s8` integrates cleanly!). Also `jit::open_case` validates `TenantCase` via `validate_ticket_link`, while allowing `Deployment` scope ONLY for `ConfigRead`/`ConfigMigrate` (never `DiagnosticsRead`) so Criterion 8 can construct a real `Deployment` `OpCase` + `JitGrant` and prove it fails `authorize_scoped_diagnostics`!

---

## 6. `op_case::redact` (Owner: `s7`)

```rust
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum DiagnosticComponent {
    Support,
    Inbox,
    Outbox,
    Rules,
    Automation,
    Authority,
    Other,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum DiagnosticSeverity {
    Info,
    Warn,
    Error,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum DiagnosticResult {
    Ok,
    Denied,
    Failed,
    Unknown,
}

pub(crate) const ALLOWED_DIAGNOSTIC_CODES: &[&str] = &[
    "SUPPORT_TICKET_OPEN",
    "SUPPORT_TICKET_LIFECYCLE",
    "SUPPORT_APPEAL_BASIS",
    "INBOX_EVENT_OBSERVED",
    "OUTBOX_OPERATION_STATE",
    "RULES_EVALUATION_RESULT",
    "AUTOMATION_BUDGET_STATE",
    "AUTHORITY_CHECK_EVENT",
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RawDiagnosticCandidate {
    pub(crate) id: String,
    pub(crate) occurred_at: i64,
    pub(crate) component: String,
    pub(crate) code: String,
    pub(crate) severity: DiagnosticSeverity,
    pub(crate) result: DiagnosticResult,
    pub(crate) resource_id: Option<String>,
    pub(crate) operation_state: Option<String>,
    pub(crate) attempt_state: Option<String>,
    pub(crate) error_class: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OpDiagnosticRow {
    pub(crate) diagnostic_id: String,
    pub(crate) occurred_at: i64,
    pub(crate) component: DiagnosticComponent,
    pub(crate) code: String,
    pub(crate) severity: DiagnosticSeverity,
    pub(crate) result: DiagnosticResult,
    pub(crate) resource_id: Option<String>,
    pub(crate) operation_state: Option<String>,
    pub(crate) attempt_state: Option<String>,
    pub(crate) error_class: Option<String>,
}

pub(crate) fn redact_candidate(raw: RawDiagnosticCandidate) -> Option<OpDiagnosticRow>;
pub(crate) fn assert_redacted_wire_safe(wire_json: &[u8], forbidden_values: &[&str]) -> MfaResult<()>;
```

---

## 7. `op_case::diagnostics` (Owner: `s6`)

```rust
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct DiagnosticsPage {
    pub(crate) case_id: String,
    pub(crate) grant_id: String,
    pub(crate) ticket_id: String,
    pub(crate) rows: Vec<OpDiagnosticRow>,
    pub(crate) next_cursor: Option<String>,
    pub(crate) read_audit_id: String,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn read_scoped_diagnostics(
    state: &mut MfaState,
    mac_key: &[u8],
    ctx: &OpServerContext,
    case_id: &str,
    grant_id: &str,
    ticket_id: &str,
    resource_id: Option<&str>,
    limit: usize,
    cursor: Option<&str>,
    now: i64,
) -> MfaResult<DiagnosticsPage>;
```

`read_scoped_diagnostics`:
1. Calls `crate::op_case::policy::authorize_scoped_diagnostics(state, ctx, case_id, grant_id, ticket_id, resource_id, now)?`.
2. Validates optional HMAC cursor (`OP_CASE_CURSOR_V1`, TTL `<= 900s`, bound to `principal_id`, `session_id`, `case_id`, `case_version`, `grant_id`, `grant_version`, `ticket_id`, `resource_id`, `last_id`, `expires_at`).
3. Collects real persisted records from `state.support` (metadata/events/basis external state for exact `ticket_id`; NEVER `body`, `messages`, `participant_reason`, `author_id`, `assignee_id`) and scoped `state.effect_outbox`/`state.event_inbox`/`state.rules`/`state.causal` metadata matching `(tenant_id, allowed_resource_ids)`.
4. Redacts every candidate via `crate::op_case::redact::redact_candidate`, applies `limit` (`1..=10`) and `MAX_DIAGNOSTIC_WIRE_BYTES` (`8192`) check, records mandatory `OpAuditEntry` (`OpCommand::OpDiagnosticsRead`, outcome `"ALLOWED"`), and runs `crate::op_case::redact::assert_redacted_wire_safe` before returning!

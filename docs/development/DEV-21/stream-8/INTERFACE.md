# DEV-21 Stream 8 (`s8`) — Isolated Demo & Dispatch Interface for `s9`

This document defines the exact public Rust method signatures and JSON request/response shapes exposed by `genezis_runtime::op_case::demo::DemoApp`, `genezis_runtime::op_case::isolated::OpCaseHarness`, and `crates/runtime/examples/dev21_op_case.rs` under `#[cfg(all(feature = "dev07-isolated-harness", debug_assertions, target_os = "linux"))]`.

---

## 1. Registered Dispatch Commands & Lanes

| Constant (`op_case::isolated`) | Command ID | `DispatchLane` | `PolicyRealm` | `ExecutionKind` |
|---|---|---|---|---|
| `AUTH_COMMAND` | `dev21.fixture.op.auth.v1` | `OpAuth` | `OpAuth` | `ProtectedMutation` |
| `CASE_COMMAND` | `dev21.fixture.op.case.v1` | `OpCase` | `OpCase` | `ProtectedMutation` |
| `READ_COMMAND` | `dev21.fixture.op.case.read.v1` | `OpCaseRead` | `OpCase` | `ProtectedMutation` |

- Tenant `PolicySource::session_shared` / `PolicySource::session` is rejected at `policy::admit` with `PolicyError::WrongRealm` -> `DispatchErrorCode::Forbidden`, `CommitKnowledge::NotAttempted`, `handler_calls == 0`, `execution_entered == false`.
- `OpCase` and `OpCaseRead` require a server-verified `OpServerContext` minted by `op_case::session::authenticate_session` in the live `IdentityUnitOfWork` using real DB clock `uow.db_utc().await`.
- `OpCaseRead`: `diagnostics_read` commits mandatory `OpAuditEntry` (`OpCommand::OpDiagnosticsRead`) via `mfa::store::write_op` + `uow.commit_mfa`; `jit_status` and `history_read` roll back cleanly without mutating state.
- OP MAC key is derived via HMAC-SHA256 (`DEV21_OP_MAC_KEY_DERIVE_V1`) from `SecretResolver` (`file:///dev10_session_mac?version=1`); no secret keys are hardcoded or printed.

---

## 2. `genezis_runtime::op_case::demo::DemoApp` Method Signatures

```rust
pub struct DemoApp { ... }

impl DemoApp {
    pub async fn from_environment() -> Result<Self, &'static str>;
    pub async fn from_environment_with_hours(
        hours: crate::support_tickets::shared::HoursProfile,
    ) -> Result<Self, &'static str>;

    pub fn identities(&self) -> crate::command_dispatch::mfa::SyntheticRoster;

    // Delegated DEV-13..20 product routes
    pub async fn project(&mut self, slot: usize, command: Value) -> Result<Value, &'static str>;
    pub async fn project_with_peer(
        &mut self,
        slot: usize,
        command: Value,
        peer: Option<usize>,
    ) -> Result<Value, &'static str>;
    pub async fn support_call(&self, slot: usize, command: Value) -> Result<Value, &'static str>;
    pub async fn rules(&self, slot: usize, command: Value) -> Result<Value, &'static str>;
    pub async fn automation(&self, slot: usize, command: Value) -> Result<Value, &'static str>;

    // DEV-21 OP lanes
    pub async fn op_seed_trust(
        &self,
        tenant_ids: Vec<String>,
        resource_ids: Vec<String>,
    ) -> Result<Value, &'static str>;
    pub async fn op_auth(&self, command: Value) -> Result<Value, &'static str>;
    pub async fn op_case(&self, op_slot: usize, command: Value) -> Result<Value, &'static str>;
    pub async fn op_read(&self, op_slot: usize, command: Value) -> Result<Value, &'static str>;

    // Real tenant SessionCurrentContext -> OP lane denial probe
    pub async fn attempt_op_with_tenant_session(
        &self,
        tenant_slot: usize,
        command: Value,
    ) -> Result<Value, &'static str>;
}
```

### Standard Response Envelopes

Success envelope (identical to DEV-20 `support_tickets::demo::DemoApp`):
```json
{
  "request_id": "dev21-op-...",
  "scope_id": "dev21.op.auth" | "dev21.op.case",
  "result": {
    "receipt_id": "op-...",
    "version": 12,
    "counter": 0,
    "detail": { ... }
  }
}
```

Refusal / denial envelope:
```json
{
  "status": "DENIED",
  "dispatch_error": "Forbidden" | "InvalidRequest" | "TemporarilyUnavailable",
  "commit_knowledge": "NotAttempted" | "Rejected",
  "handler_calls": 0,
  "execution_entered": false
}
```

---

## 3. Synthetic OP Roster (seeded by `op_seed_trust`)

- Default `deployment_id`: `"dev21.deployment.isolated.v1"`
- Default `issuer_id`: `"dev21.op.issuer.v1"`
- Default `provider_key_id`: `"dev21.op.key.v1"`
- Default roster entries (all enabled, distinct subjects & fingerprints):
  - `dev21.roster.requester.1` (`Role: REQUESTER`, default `op_slot = 0`, actions: `DIAGNOSTICS_READ`, `CONFIG_READ`, `CONFIG_MIGRATE`)
  - `dev21.roster.authorizer.1` (`Role: AUTHORIZER`, default `op_slot = 1`, actions: `DIAGNOSTICS_READ`, `CONFIG_READ`, `CONFIG_MIGRATE`)
  - `dev21.roster.requester.2` (`Role: REQUESTER`, default `op_slot = 2`, actions: `DIAGNOSTICS_READ`, `CONFIG_READ`)

---

## 4. JSON Command Shapes

### 4.1 `op_auth` Lane (`dev21.fixture.op.auth.v1`)

1. `seed_trust` (also invoked via `app.op_seed_trust(tenant_ids, resource_ids)`):
   - Request:
     ```json
     {
       "kind": "seed_trust",
       "tenant_ids": ["<tenant_id>"],
       "resource_ids": ["<resource_id>"],
       "version": 1,
       "auth_generation": 1,
       "issuer_epoch": 1,
       "provider_key_id": "dev21.op.key.v1",
       "deployment_id": "dev21.deployment.isolated.v1"
     }
     ```
     (`version`, `auth_generation`, `issuer_epoch`, `provider_key_id`, `deployment_id` are optional; omitting `version` auto-increments `existing.version + 1`.)
   - `detail`: `{ "trust_head": { ... }, "roster_ids": ["dev21.roster.requester.1", "dev21.roster.authorizer.1", "dev21.roster.requester.2"] }`

2. `login_begin`:
   - Request: `{ "kind": "login_begin", "roster_id": "dev21.roster.requester.1" }`
   - `detail`: `{ "challenge_id": "dev21.op_chal.<hex>", "roster_id": "dev21.roster.requester.1" }`
   - Private `(OpInitiatorHandle, nonce)` is stored in `DemoApp` memory, never serialized on the wire.

3. `login_complete`:
   - Request:
     ```json
     {
       "kind": "login_complete",
       "op_slot": 0,
       "challenge_id": "dev21.op_chal.<hex>",
       "roster_id": null,
       "assertion_id": null,
       "uv": true,
       "audience": null,
       "deployment_id": null,
       "provider_subject": null,
       "credential_fingerprint": null,
       "tamper_nonce": false,
       "tamper_init_secret": false,
       "expired_by_secs": null
     }
     ```
     (Only `"kind"` and `"challenge_id"` are required; `"op_slot"` is optional and defaults by roster: `0` requester.1, `1` authorizer.1, `2` requester.2; override fields enable negative auth testing.)
   - `detail`: `{ "session_id": "dev21.op_sess.<hex>", "principal_id": "dev21.op_principal.<hex>", "roster_id": "...", "role": "REQUESTER" | "AUTHORIZER" }`
   - Private `OpSessionHandle` (containing `secret`) is retained in `DemoApp` memory slot `op_slot`, NEVER returned in JSON.

4. `session_read`:
   - Request: `{ "kind": "session_read", "op_slot": 0 }` (`op_slot` optional, defaults to `0`)
   - `detail`: `{ "active": true, "session_id": "...", "principal_id": "...", "roster_id": "...", "role": "...", "issuer_epoch": 1, "identity_epoch": 1, "role_epoch": 1, "auth_generation": 1, "expires_at": 17... }`

5. `session_revoke`:
   - Request: `{ "kind": "session_revoke", "op_slot": 0 }` (`op_slot` optional, defaults to `0`)
   - `detail`: `{ "revoked": true, "session_id": "...", "principal_id": "..." }`
   - Note: `DemoApp` keeps the revoked handle in `op_slot` so subsequent `op_case`/`op_read`/`session_read` calls verify server-side revocation denial.

---

### 4.2 `op_case` Lane (`dev21.fixture.op.case.v1`, takes `op_slot`)

1. `step_up_begin`:
   - Request (for `JitRequest`):
     ```json
     {
       "kind": "step_up_begin",
       "intent": {
         "target": "jit_request",
         "case_id": "<case_id>",
         "requested_duration_seconds": 300,
         "expected_version": 1
       }
     }
     ```
   - Request (for `JitDecide`):
     ```json
     {
       "kind": "step_up_begin",
       "intent": {
         "target": "jit_decide",
         "case_id": "<case_id>",
         "grant_id": "<grant_id>",
         "approve": true,
         "expected_version": 1
       }
     }
     ```
   - Request (for `JitRevoke` by independent authorizer):
     ```json
     {
       "kind": "step_up_begin",
       "intent": {
         "target": "jit_revoke",
         "case_id": "<case_id>",
         "grant_id": "<grant_id>",
         "expected_version": 2
       }
     }
     ```
   - `detail`: `{ "challenge_id": "dev21.op_chal.<hex>", "action_binding": { ... } }`

2. `step_up_complete`:
   - Request: `{ "kind": "step_up_complete", "challenge_id": "dev21.op_chal.<hex>" }` (supports same optional negative-test override fields as `login_complete`)
   - `detail`: `{ "proof_id": "dev21.op_proof.<hex>", "expires_at": 17..., "action_binding": { ... } }`

3. `open_case`:
   - Request (`TenantCase` or `Deployment`):
     ```json
     {
       "kind": "open_case",
       "input": {
         "scope": {
           "kind": "TENANT_CASE",
           "tenant_id": "<tenant_id>",
           "ticket_id": "<ticket_id>",
           "resource_ids": ["<resource_id>"]
         },
         "reason_code": "TICKET_DIAGNOSTICS",
         "requested_actions": ["DIAGNOSTICS_READ"],
         "duration_seconds": 1800,
         "idempotency_key": "idem-open-1"
       }
     }
     ```
     or for `Deployment` (only `CONFIG_READ` / `CONFIG_MIGRATE`, never `DIAGNOSTICS_READ`):
     ```json
     {
       "kind": "open_case",
       "input": {
         "scope": {
           "kind": "DEPLOYMENT",
           "deployment_id": "dev21.deployment.isolated.v1"
         },
         "reason_code": "DEPLOY_CONFIG",
         "requested_actions": ["CONFIG_READ"],
         "duration_seconds": 1800,
         "idempotency_key": "idem-open-deploy-1"
       }
     }
     ```
   - `detail`: `{ "case": { "id", "operator_principal_id", "scope", "reason_code", "requested_actions", "state", "version", "created_at", "expires_at", "updated_at" } }`

4. `request_jit`:
   - Request:
     ```json
     {
       "kind": "request_jit",
       "input": {
         "case_id": "<case_id>",
         "requested_duration_seconds": 300,
         "proof_id": "<proof_id>",
         "idempotency_key": "idem-jit-req-1"
       }
     }
     ```
   - `detail`: `{ "grant": { ... }, "approval": { ... }, "receipt": { ... } }`

5. `decide_jit` (called by independent authorizer `op_slot = 1`):
   - Request:
     ```json
     {
       "kind": "decide_jit",
       "input": {
         "grant_id": "<grant_id>",
         "approve": true,
         "expected_version": 1,
         "proof_id": "<proof_id>",
         "idempotency_key": "idem-jit-decide-1"
       }
     }
     ```
   - `detail`: `{ "grant": { ... }, "approval": { ... }, "receipt": { ... } }`

6. `revoke_jit` (own close by requester `proof_id: null`, or independent revoke by authorizer with `OpJitRevoke` `proof_id: Some(...)`):
   - Request:
     ```json
     {
       "kind": "revoke_jit",
       "input": {
         "grant_id": "<grant_id>",
         "expected_version": 2,
         "proof_id": null,
         "idempotency_key": "idem-jit-revoke-1"
       }
     }
     ```
   - `detail`: `{ "grant": { ... }, "receipt": { ... } }`

---

### 4.3 `op_read` Lane (`dev21.fixture.op.case.read.v1`, takes `op_slot`)

1. `jit_status` (rolls back cleanly; reachable pre-ACTIVE):
   - Request: `{ "kind": "jit_status", "case_id": "<case_id>", "grant_id": "<optional_grant_id>" }`
   - `detail`: `{ "status": { "case_id", "case_version", "case_state", "case_expires_at", "grant_id", "grant_version", "stored_grant_state", "grant_expires_at", "effective_state", "allowed_actions", "allowed_resource_ids", "diagnostics_ready", "history_count" } }`

2. `diagnostics_read` (commits mandatory `OpAuditEntry` in same UOW):
   - Request:
     ```json
     {
       "kind": "diagnostics_read",
       "case_id": "<case_id>",
       "grant_id": "<grant_id>",
       "ticket_id": "<ticket_id>",
       "resource_id": null,
       "limit": 10,
       "cursor": null
     }
     ```
   - `detail`: `{ "page": { "case_id", "grant_id", "ticket_id", "rows": [...], "next_cursor": null | "<hmac_cursor>", "read_audit_id": "dev21.audit.<hex>" } }`

3. `history_read` (rolls back cleanly; readable by case owner or assigned authorizer after revocation/expiration):
   - Request: `{ "kind": "history_read", "case_id": "<case_id>", "grant_id": null }`
   - `detail`: `{ "case": { ... }, "grants": [...], "approvals": [...], "history": [...], "audit": [...] }`

---

## 5. CLI Demo (`crates/runtime/examples/dev21_op_case.rs`)

Reads one JSON line per command (`<= 65536` bytes) from stdin after printing `{"status":"READY","fixture":"SYNTHETIC_NO_REAL_DATA","identities":...}`.
Supported `"route"` values:
- `"project"` (`slot`, optional `peer_slot`, `command`)
- `"support"` (`slot`, `command`)
- `"rules"` (`slot`, `command`)
- `"automation"` (`slot`, `command`)
- `"op_seed_trust"` (`tenant_ids`, `resource_ids`)
- `"op_auth"` (`command`)
- `"op_case"` (`op_slot`, `command`)
- `"op_read"` (`op_slot`, `command`)
- `"attempt_tenant_on_op"` (`slot`, `command`)

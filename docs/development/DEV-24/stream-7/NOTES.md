# DEV-24 Stream 7 (`s7`) — Support Tickets & `OP_CASE` Forwarding and Journey G & H Notes

## Exclusive Owned Files

1. `crates/runtime/src/support_tickets/demo.rs`
2. `crates/runtime/src/op_case/demo.rs`
3. `docs/development/DEV-24/stream-7/NOTES.md`

Base commit: `a554074b13fe8578e610a88eef100fa71bcc2469` (`origin/dev/dev-24-core-functional-integration`).
Zero changes to any other stream's files, `Cargo.lock`, `vendor/`, `docs/d2/v2/`, or `DEV-10`/`DEV-11` SQL.

---

## 1. Forwarded `DemoApp` Methods

Added identically on `support_tickets::demo::DemoApp` (delegating to `self.automation`) and `op_case::demo::DemoApp` (delegating to `self.support`), enabling `privacy::demo::DemoApp` (`s8`) to drive the entire connected Core journey B..I on one shared `dev24_core` PostgreSQL instance:

- `pub fn local_http_access_cookie(&self, slot: usize) -> Option<String>`
- `pub async fn byob(&self, slot: usize, command: Value) -> Result<Value>`
- `pub async fn intake(&self, slot: usize, command: Value, bot: crate::byob::custody::FixtureBot) -> Result<Value>`
- `pub async fn events(&self, slot: usize, command: Value) -> Result<Value>`
- `pub async fn effects(&self, slot: usize, command: Value) -> Result<Value>`
- `pub async fn run_effect(&self, slot: usize, operation_id: &str) -> Result<Value>`
- `pub async fn execute_automation(&self, slot: usize, reserve: Value) -> Result<Value>` (delegating to `self.automation.execute(slot, reserve).await`)

---

## 2. Journey G — Support Tickets & Appeal Lifecycle (`DEV-20`)

Invoked via `app.support_call(slot, command)` (exposed through `op_case::demo::DemoApp` -> `privacy::demo::DemoApp`):

### Command Sequence
1. **Support Hours Availability:**
   - `{"kind": "availability", "community_id": "dev20-community"}`
   - Verifies Mon–Fri `[07:00, 15:00)` UTC window metadata (`time_zone == "UTC"`, `window_state`, `next_window_start`); durable ticket intake remains available outside support hours.
2. **Create Tickets (`HELP`, `COMPLAINT`, `APPEAL`):**
   - `{"kind": "create", "input": {"community_id": "dev20-community", "kind": "APPEAL", "restriction_id": "dev20-own-measure-a", "body": "...", "expected_version": 1, "idempotency_key": "..."}}`
   - Read back with `{"kind": "read", "ticket_id": id, "view": "OWN"}`.
   - Assert `state == "OPEN"`, `kind == "APPEAL"`, and immutable server-verified basis snapshot `basis["external_state"] == "UNKNOWN"` with `basis["subject_id"] == identities.target`.
3. **OWN vs QUEUE Visibility & Explicit Staff Grants:**
   - Foreign actor (`slot 2`) and ungranted staff (`slot 1`) denied on `{"kind": "read", "ticket_id": id, "view": "OWN"}` and on `mutate` (`assign`) before explicit scoped capability grant issuance (`status == "DENIED"`).
   - After explicit owner-issued staff grant (`ticket.read`, `ticket.assign`, `ticket.review`, `ticket.reply`, `ticket.escalate`, `ticket.resolve`, `ticket.close`, `ticket.reopen`, `appeal.review`, `support.availability`):
     - `{"kind": "list", "view": "QUEUE", "queue_id": "GENERAL", "limit": 5}` includes ticket.
     - `{"kind": "assignees", "ticket_id": id, "limit": 5}` includes `staff.subject`.
4. **Lifecycle Transitions, CAS & Visibility Isolation:**
   - `mutate` (`assign` -> `ASSIGNED`, `start_review` -> `IN_REVIEW`, `appeal_review`, `resolve` -> `RESOLVED`, `close` -> `CLOSED`, `reopen` -> `OPEN`).
   - Stale `expected_version` mutation MUST be denied (`status == "DENIED"`).
   - `reply` with `visibility: "PUBLIC"` visible on both `OWN` and `QUEUE` `messages` pagination; `reply` with `visibility: "STAFF_ONLY"` visible ONLY on `QUEUE` and strictly omitted from `OWN` `messages` pagination.
5. **External `UNKNOWN` Preservation Invariant:**
   - Appeal review (`UPHOLD` / `CHANGE` / `LIFT`) and ticket resolution/closure NEVER overwrite `ticket["basis"]["external_state"]` (remains `"UNKNOWN"`) and NEVER pretend external Telegram execution or enqueue outbox sends.

---

## 3. Journey H — `OP_CASE` & Scoped Diagnostics (`DEV-21`)

Invoked via `op_seed_trust`, `op_auth`, `op_case`, `op_read`, and `attempt_op_with_tenant_session`:

### Command Sequence & Mandatory Assertions
1. **Tenant Session Strictly Denied on OP Routes:**
   - `app.attempt_op_with_tenant_session(tenant_slot, command)` for `op_auth` (`session_read`), `op_case` (`open_case`), and `op_read` (`jit_status` / `diagnostics_read`):
   - Assert `status == "DENIED"`, `dispatch_error == "Forbidden"`, `handler_calls == 0`, `execution_entered == false`.
2. **Separate OP Trust & Authentication:**
   - `app.op_seed_trust(vec![tenant_a_id], vec![res_a, res_b])`.
   - `op_auth`: `login_begin` + `login_complete` for independent requester (`op_slot: 0`) and distinct authorizer (`op_slot: 1`); `uv: false` assertion MUST be denied (`status == "DENIED"`).
3. **Open Case & Request JIT (`PENDING`):**
   - `op_case(0, {"kind": "open_case", "input": {"scope": {"kind": "TENANT_CASE", "tenant_id": ..., "ticket_id": ..., "resource_ids": [res_a]}, "reason_code": "...", "requested_actions": ["DIAGNOSTICS_READ"], "duration_seconds": 600, "idempotency_key": "..."}})`.
   - Step-up (`step_up_begin` + `step_up_complete` for `target: "jit_request"`) -> `request_jit` -> assert `grant["state"] == "PENDING"`, `approval["state"] == "PENDING"`.
4. **Pending JIT Status Allowed, Diagnostics Denied:**
   - `op_read(0, {"kind": "jit_status", "case_id": ..., "grant_id": ...})` succeeds with `effective_state == "PENDING"`, `diagnostics_ready == false`.
   - `op_read(0, {"kind": "diagnostics_read", ...})` MUST fail closed (`status == "DENIED"`).
5. **Self-Approval Denied & Independent Approval Required:**
   - Requester (`op_slot: 0`) step-up (`target: "jit_decide"`) + `decide_jit(approve: true)` MUST fail closed (`status == "DENIED"`).
   - Distinct authorizer (`op_slot: 1`) step-up (`target: "jit_decide"`) + `decide_jit(approve: true)` activates grant (`grant["state"] == "ACTIVE"`, `grant["version"] == 2`, `approval["state"] == "APPROVED"`).
   - `jit_status` now reports `effective_state == "ACTIVE"`, `diagnostics_ready == true`, `allowed_resource_ids == [res_a]`.
6. **Scoped Redacted Diagnostics Read & Pagination:**
   - `op_read(0, {"kind": "diagnostics_read", "case_id": ..., "grant_id": ..., "ticket_id": ticket_a_id, "resource_id": res_a, "limit": 10, "cursor": null})`:
     - Returns persisted rows (`SUPPORT_TICKET_OPEN`, `SUPPORT_TICKET_LIFECYCLE`, and any scoped inbox/outbox/rules/automation rows) matching the closed 10-key row schema (`diagnostic_id`, `occurred_at`, `component`, `code`, `severity`, `result`, `resource_id`, `operation_state`, `attempt_state`, `error_class`).
     - Wire payload `<= 8192` bytes; mandatory `read_audit_id` (`dev21.audit.*`).
     - Zero leakage of sensitive ticket body, `STAFF_ONLY` internal notes, foreign ticket body, DSNs, private keys, `secret_hash`, or `init_secret`.
     - Bounded cursor pagination (`limit: 1` -> `next_cursor` -> page 2) advances without duplicates; tampered cursor MUST be denied (`status == "DENIED"`).
7. **Foreign Scope & Deployment JIT Denial:**
   - `diagnostics_read` targeting foreign `ticket_id` or unapproved `resource_id` (`res_b`) MUST be denied (`status == "DENIED"`).
   - A `DEPLOYMENT`-scoped `OpCase` / `JitGrant` (`CONFIG_READ`) MUST be denied on `diagnostics_read` (`status == "DENIED"`).
8. **Revocation Immediately Closes Access:**
   - Authorizer (`op_slot: 1`) step-up (`target: "jit_revoke"`) + `revoke_jit` -> subsequent `diagnostics_read` MUST be denied (`status == "DENIED"`), `jit_status` reports `effective_state == "REVOKED"`, `diagnostics_ready == false`.
   - `op_auth({"kind": "session_revoke", "op_slot": 0})` -> subsequent `op_read` / `op_case` on `op_slot: 0` MUST be denied (`status == "DENIED"`).

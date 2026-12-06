# DEV-24 Stream 6 Notes — RuleSpec, Causal Budget, Automation & Kill Switch (`Journey F`)

**Owner:** `s6`
**Base:** `a554074b13fe8578e610a88eef100fa71bcc2469` (`dev/dev-24-core-functional-integration`)
**Exclusive Files:**
- `crates/runtime/src/rules/demo.rs`
- `crates/runtime/src/rule_automation/demo.rs`
- `docs/development/DEV-24/stream-6/NOTES.md`

---

## 1. `DemoApp` Forwarding Seam Changes

1. `crates/runtime/src/rules/demo.rs` (`rules::demo::DemoApp`):
   - Preserves existing forwarding methods `identities`, `project`, `project_with_peer`, `byob`, `intake`, `events`, `effects`, `run`, `call`.
   - Added:
     - `pub fn local_http_access_cookie(&self, slot: usize) -> Option<String>` delegating to `self.effects.local_http_access_cookie(slot)` (added in parallel by `@s3` on `effect_outbox::demo::DemoApp`).
     - `pub async fn run_effect(&self, slot: usize, operation_id: &str) -> Result<Value>` delegating to `self.effects.run(slot, operation_id).await`.
2. `crates/runtime/src/rule_automation/demo.rs` (`rule_automation::demo::DemoApp`):
   - Preserves existing forwarding methods `identities`, `project`, `project_with_peer`, `byob`, `intake`, `events`, `effects`, `run`, `rules`, `call`, `execute`.
   - Added:
     - `pub fn local_http_access_cookie(&self, slot: usize) -> Option<String>` delegating to `self.rules.local_http_access_cookie(slot)`.
     - `pub async fn run_effect(&self, slot: usize, operation_id: &str) -> Result<Value>` delegating to `self.rules.run_effect(slot, operation_id).await`.

Together with `@s3` (`project_team` -> `effect_outbox`), `@s7` (`support_tickets` -> `op_case`), and `@s8` (`privacy`), a single `privacy::demo::DemoApp` exposes `local_http_access_cookie`, `byob`, `intake`, `events`, `effects`, `run_effect`, `rules`, `automation` (`call`), and `execute_automation` across one shared `dev24_core` PostgreSQL instance.

---

## 2. Exact DEV-18 / DEV-19 Command Contracts for `dev24_functional.rs` (`Journey F`)

### 2.1 DEV-18 RuleSpec & Read-Only Preview (`DemoApp::rules(slot, command)`)
Dispatched via `dev18.fixture.rules.execute.v1` inside the same `dev11_mfa.state` UOW (decoded directly from raw JSON without tagged `Content` buffering so unbounded `RuleVersion` precision is preserved):

- **Save immutable RuleSpec version:**
  ```json
  { "kind": "save", "rule_json": "<canonical RuleSpec JSON string with limitsVersion=2>" }
  ```
  - Enforces RULES-2 limits, closed predicate operators (`eq`, `contains`, `regex`, `in`, `gt`, `gte`, `lt`, `lte`, `all`, `any`, `not`), allowlisted actions (`warn`, `review`, `restrict { durationSeconds: 1..=2592000, dimension: "sendMessages" }`), and current server `Action` / resource authority.
- **Read / List saved rules:**
  ```json
  { "kind": "read", "rule_id": "<rule_id>", "version": 1 }
  { "kind": "list", "resource_id": "<resource_id>" }
  ```
- **Observe immutable saved input from a persisted DEV-16 Inbox event:**
  ```json
  { "kind": "observe", "source_event_id": "<inbox_event_id>", "fixture": "MESSAGE_GREETING" }
  ```
  - Valid `InputFixture` variants: `"MESSAGE_GREETING"`, `"MESSAGE_OTHER"`, `"MESSAGE_BUDGET"`, `"MODERATION_FACT"`, `"MISSING_FIELDS"`.
  - Returns `detail.input.id` (`input_id`) pinned to real server `IngressCoordinates` (never client-trusted facts).
- **Read-only Preview:**
  ```json
  { "kind": "preview", "rules": [{ "rule_id": "<rule_id>", "version": 1 }], "input_id": "<input_id>" }
  ```
  - Pure evaluator receives `TrustedInput` only (zero DB/I/O/secret/code-execution ports).
  - **Journey F Assertion 1:** `preview` returns deterministic match/plan output AND queues ZERO `effect_outbox` operations/effects and leaves original observed inbox facts untouched.

### 2.2 DEV-19 Causal Budget, Atomic Plan & Outbox Admittance (`DemoApp::execute_automation` / `DemoApp::automation`)
Dispatched via `dev19.fixture.automation.execute.v1` in two strictly ordered commits (`E1` reservation commit BEFORE `E2` evaluation/plan commit):

- **E1 Reserve + E2 Complete (`DemoApp::execute_automation(slot, reserve)`):**
  ```json
  {
    "kind": "reserve",
    "rule_id": "<rule_id>",
    "version": 1,
    "input_id": "<input_id>",
    "grant_id": "<active_moderation_grant_id>"
  }
  ```
  - `DemoApp::execute` commits `kind: "reserve"` first (`E1`), obtains `detail.evaluation.id`, and immediately invokes `kind: "complete"` (`E2`) with `{ "kind": "complete", "evaluation_id": "<eval_id>" }`.
  - **Journey F Assertion 2 (Durable Reservation & Atomic Whole-Plan Outbox):**
    - `E1` debits `EVALUATION_COMPUTE_UPPER_BOUND` (`10000`) against the causal `Root` (`ROOT_MAX_COMPUTE_UNITS = 100000`, `ROOT_MAX_INTENTS = 8`, `ROOT_MAX_EVENTS = 32`) and per-minute tenant/resource windows before evaluation.
    - On match, `E2` atomically settles compute, publishes the whole `Plan` + `PlanItem` rows and linked `effect_outbox` `Operation`/`Effect` entries in one UOW, and never sends externally inside SQL.
    - Explicit outside-SQL execution via `DemoApp::run_effect(slot, &operation_id)` (or live `POST /internal/worker/admit` `op: "run_effect"`) drives the `SyntheticExecutor` and transitions `QUEUED -> CONFIRMED` (or preserves `UNKNOWN` without auto-retry).
  - **Journey F Assertion 3 (Causal Evaluation Dedup):**
    - Re-submitting the same `(tenant_id, rule_id, rule_version, input_id, EXECUTE)` returns the existing terminal commit/evaluation without double-charging or duplicating outbox effects.

### 2.3 DEV-19 Resource-Scoped Kill Switch (`DemoApp::automation` / `call`)
- **Read current kill epoch (absent record defaults to `enabled: true, epoch: 1`):**
  ```json
  { "kind": "kill_read", "resource_id": "<resource_id>" }
  ```
- **Disable / Re-enable automation with CAS `expected_epoch`:**
  ```json
  { "kind": "kill", "resource_id": "<resource_id>", "expected_epoch": 1, "enabled": false }
  { "kind": "kill", "resource_id": "<resource_id>", "expected_epoch": 2, "enabled": true }
  ```
- **Journey F Assertion 4 (Kill Switch & Epoch Fence):**
  - Disabling (`enabled: false`) increments `epoch` (`1 -> 2`), blocks new `E1`/`E2` admissions with `StopReason::KillSwitch`, and prevents any unsent `QUEUED` effect stamped with `kill_epoch == 1` from being executed when `run_effect` is called.
  - Re-enabling (`enabled: true`) increments `epoch` again (`2 -> 3`); stale `kill_epoch == 1` queued effects remain permanently fenced (cannot be revived by re-enable), while previously `UNKNOWN` effects stay `UNKNOWN` and are never overwritten.
  - Stale `expected_epoch` CAS updates fail closed (`DENIED`).

---

## 3. Verification Notes
- Zero changes outside `crates/runtime/src/rules/demo.rs`, `crates/runtime/src/rule_automation/demo.rs`, and `docs/development/DEV-24/stream-6/NOTES.md`.
- Zero `chrono::Utc::now()` / `Local::now()`, zero tabs, LF-only, zero edits to `Cargo.lock`, `vendor/`, or `docs/d2/v2/`.

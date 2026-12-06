# DEV-24 Stream 5 Notes — `B23-04` Part 2 Durable Worker Bridge (`WorkerAdmission`)

## Scope & Ownership

- Base: `dev/dev-24-core-functional-integration` (`a554074b13fe8578e610a88eef100fa71bcc2469`)
- Exclusive files modified/added ONLY (6 files):
  1. `crates/runtime/src/mfa/mod.rs`
  2. `crates/runtime/src/effect_outbox/mod.rs`
  3. `crates/runtime/src/effect_outbox/executor.rs`
  4. `crates/runtime/src/effect_outbox/runner.rs`
  5. `crates/runtime/src/core_ops/worker_bridge.rs`
  6. `docs/development/DEV-24/stream-5/NOTES.md`
- Zero edits to `Cargo.lock`, `vendor/`, `docs/d2/v2/`, `DEV-10`/`DEV-11` SQL, `core_ops/mod.rs`, or any other stream's files.

## Implemented Changes

1. **`MfaState` release-mode pass-through (`crates/runtime/src/mfa/mod.rs`):**
   - Added mirrored `#[cfg(not(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux")))] #[serde(default, skip_serializing_if = "Option::is_none")]` `Option<serde_json::Value>` fields for `authority_demo`, `demo`, `byob_demo`, and `project_team_demo` on `MfaState` so `--release genezis-core` preserves `DemoApp` state in `dev11_mfa.state` without failing `#[serde(deny_unknown_fields)]`.
2. **Release-build `effect_outbox` seams (`mod.rs`, `executor.rs`, `runner.rs`):**
   - Lifted `creation`, `authorization`, `runner`, `PendingExecution`, `CommittedExecution`, `ExecutionReceipt`, `SyntheticExecutor`, `dispatch_identity`, `start_send`, and `complete` to `#[cfg(target_os = "linux")]` while keeping `service`/`isolated`/`demo` gated under `dev07-isolated-harness`.
   - Replaced `crate::mfa::service::fresh("dev17-adapter")` in `executor.rs` with a local `getrandom`-based `fresh_adapter_receipt_id()` (`dev17-adapter.<32-hex>`).
3. **Durable PostgreSQL worker bridge (`crates/runtime/src/core_ops/worker_bridge.rs`):**
   - Implements `DurableWorkerRuntimeConfig` (redacted `Debug`), `DurableWorkerRequest` (`#[serde(deny_unknown_fields)]`), `DurableWorkerOutcome`, `WorkerBridgeError` (`400`/`401`/`403`/`409`/`503`), and `DurableWorkerService`.
   - Authenticates real `dev10_identity` access cookies via `PrivateCookieFrame::decode` + `PreparedSessionMac::prepare` + `IdentityUnitOfWork::begin_core_ops_functional` + `SessionGateway::unavailable().authenticate_current(...)` + `VerifiedActor`.
   - Executes real DEV-16/17 durable UOWs on `dev11_mfa.state` / `dev11_mfa.audit`: `receive` (handling `ACCEPTED`/`DUPLICATE`/`QUARANTINED`) -> `consumers::process(budget=2)` -> optional `creation::create` -> `runner::claim` (refusing resend of `Confirmed`/`Unknown` with `409`) -> `authorization::for_dispatch` + `kill::ensure_effect` + `runner::start_send` -> `CommitReceipt` release -> `SyntheticExecutor::execute` strictly outside SQL -> `runner::complete` (populating `unknown_effect_id` on `OperationStatus::Unknown` with `external_effects_enabled = false`).
   - Provides read-only `probe_durable_worker_ready()` querying `dev11_mfa.state` without mutating DB state.

## Cross-File Integration Blockers Flagged to ROOT (Out of S5 Ownership)

During static audit of the `--release --bin genezis-core` compilation and runtime path, two unowned files outside S5's 6-file list require small surgical updates by ROOT / Wave 2:
1. **`crates/runtime/src/effect_outbox/authorization.rs:452` (compile blocker in `--release`):** `pub(crate) fn for_automation_creation` references `crate::rule_automation::bridge::CausalAdmission`, while `rule_automation::bridge` is gated `#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]`. Gating `for_automation_creation` with that same `#[cfg(...)]` allows `effect_outbox::authorization` to compile cleanly under `--release`.
2. **`crates/runtime/src/byob/custody.rs:202-212, 317, 436` (runtime blocker in `--release`):** `PrivateCustody::open` and `PrivateCustody::load` (called via `rotation::resolve_active` -> `use_current_active`) call `isolated()?`, which checks `cfg!(all(feature = "dev07-isolated-harness", debug_assertions, target_os = "linux"))` and returns `Err(CustodyError::Unavailable)` in `--release` binaries. Lifting `open`/`load` on `target_os = "linux"` (keeping `SyntheticProvider::fixture()` / `intake()` gated if desired) is required for `--release genezis-core serve` to run `DurableWorkerService`.

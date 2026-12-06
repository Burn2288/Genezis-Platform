# DEV-24 Canonical API & Integration Seams

Canonical integration contract on branch `dev/dev-24-core-functional-integration` from `afc86c7ed631cb45df6992e76068418a487a5927`.
All new/modified runtime code MUST compile cleanly under BOTH `--release --bin genezis-core --locked` AND `--features dev07-isolated-harness` tests, with ZERO `chrono::Utc::now()` / `Local::now()` calls (`SystemTime::now()` / DB `clock_timestamp()` only).

---

## 1. Release-Build Safe Transaction & Identity Bootstrap Seams (`s1`, `s2`)

1. **`crates/runtime/src/postgres/unit_of_work.rs` (`s1`):**
   - Preserve `begin_isolated(...)` under `#[cfg(all(feature = "dev07-isolated-harness", debug_assertions, target_os = "linux"))]` and `require_product_transaction_authority()` untouched.
   - Add:
     ```rust
     #[cfg(target_os = "linux")]
     pub(crate) async fn begin_core_ops_functional(
         connection: PostgresConnection,
         deadline: Instant,
     ) -> Result<Self, TransactionError>
     ```
     executing the same `BEGIN ISOLATION LEVEL READ COMMITTED` + `SET LOCAL search_path=pg_catalog` kernel initialization.

2. **`crates/runtime/src/identity/store.rs` (`s2`):**
   - Preserve `begin_isolated(...)` and `pub mod isolated` untouched.
   - Add:
     ```rust
     #[cfg(target_os = "linux")]
     pub(crate) async fn begin_core_ops_functional(
         connection: PostgresConnection,
         deadline: Instant,
     ) -> Result<Self>
     ```
     delegating to `UnitOfWork::begin_core_ops_functional` + `SET LOCAL TIME ZONE 'UTC'`.

3. **`crates/runtime/src/identity/audience.rs` (`s2`):**
   - Compile `FixtureAuthority`, `FixtureProfile`, `FixtureChange`, `FixtureProbe`, `FixtureReservation` inside `#[cfg(target_os = "linux")] pub(crate) mod functional_fixture` (re-exported via `#[cfg(all(feature="dev07-isolated-harness", debug_assertions, target_os="linux"))] pub mod isolated { pub use super::functional_fixture::*; }`).
   - Add `pub fn core_ops_bootstrap_participant(slot: u8) -> Result<Self, AudienceError>` on `FixtureAuthority` for slots `10..=29` (`provider_subject = (90001 + slot)` -> `"90011".."90030"`, strictly non-overlapping with `dev13_participant(0..=3)` `"90001".."90004"`).
   - Keep `require_production_subject_source()` returning `Err(AudienceError::SourceUnavailable)`.

4. **`crates/runtime/src/command_dispatch/{policy.rs,execution.rs,dispatcher.rs,identity_session.rs}` (`s2`):**
   - Compile `PolicySpec::bootstrap`, `PolicySource::bootstrap`, `HandlerEntry::IdentityBootstrap`, `identity_bootstrap_registration()`, `ExecutionPorts::IdentityBootstrap`, `BootstrapPorts`, `execute_bootstrap` (calling `IdentityUnitOfWork::begin_core_ops_functional`), `SessionResponse`, and `Dispatcher::dispatch_identity_bootstrap` under `#[cfg(target_os = "linux")]`.
   - Keep `execute_bootstrap` persisting into `dev10_identity.{internal_identity, provider_binding, identity_reservation, session, bootstrap_consume, session_receipt, session_audit}` and delivering `PrivateCookieHeaders` privately in memory (NEVER returned over HTTP JSON).

---

## 2. `B23-04` Part 1 — `core_ops::bootstrap_bridge` & `POST /v2/bootstrap/admit` (`s2`, `s4`, `s1`)

- **Module (`s2`):** `crates/runtime/src/core_ops/bootstrap_bridge.rs`
- **Config (`Debug` redacted):**
  ```rust
  pub struct BootstrapRuntimeConfig {
      pub db_dsn_env: String,
      pub sslrootcert: Option<PathBuf>,
      pub secrets_dir: PathBuf,
      pub deployment_id: String,
  }
  ```
- **Endpoint (`s4`, `http_server.rs`):** `POST /v2/bootstrap/admit`
  - Step 1: Enforce `live_state.mode.allows_ingress()` (`404 INGRESS_DISABLED_IN_WORKER_MODE` in worker mode).
  - Step 2: Evaluate `live_state.evaluate(AdmissionSurface::BootstrapAdmission)` -> if `!verdict.ready`, fail closed `503 NOT_READY` with `verdict.codes`.
  - Step 3: Acquire `live_state.shutdown.try_admit_request_guard()` (`503 SHUTTING_DOWN_DRAIN` if draining).
  - Step 4: Require `bootstrap_service: Option<Arc<CoreBootstrapService>>` (`503 BOOTSTRAP_RUNTIME_UNAVAILABLE` if unconfigured).
  - Step 5: Execute real `rt_handle.block_on(svc.admit_bootstrap(&req))`:
    - Request JSON (`#[serde(deny_unknown_fields)]`):
      - `request_id: String`
      - `idempotency_key: String`
      - `admission_source: Option<String>` (default `"valid"`; negative test triggers: `"tampered_signature"`, `"wrong_audience"`, `"wrong_reviewer"`, `"wrong_final_signature"`, `"op_realm"`, `"revoked_source"`, `"tenant_application_wrong_purpose"`, `"consumed_replay"`)
      - `participant_slot: Option<u8>` (range `10..=29`, default `10`)
    - Positive `200` response JSON (zero raw cookies/tokens/secrets):
      ```json
      {
        "status": "BOOTSTRAP_CONSUMED",
        "surface": "BootstrapAdmission",
        "receipt_id": "...",
        "session_id": "...",
        "identity_id": "...",
        "version": 1,
        "scope_kind": "GLOBAL_OWNER",
        "purpose": "BOOTSTRAP_RESTRICTED",
        "authority_class": "BOOTSTRAP",
        "tenant_authority_created": false,
        "op_authority_created": false,
        "post_cold": false,
        "external_effects_enabled": false
      }
      ```
    - Rejections (`400`/`401`/`403`/`409`): fail closed with safe error code (`BOOTSTRAP_SOURCE_INVALID`, `BOOTSTRAP_SOURCE_REVOKED`, `BOOTSTRAP_PURPOSE_MISMATCH`, `BOOTSTRAP_ALREADY_CONSUMED`, `BOOTSTRAP_HANDLER_DENIED`) and ZERO persisted `dev10_identity.session` creation.

---

## 3. `B23-04` Part 2 — `core_ops::worker_bridge` & `POST /internal/worker/admit` (`s5`, `s4`, `s1`)

- **MfaState release-mode compatibility (`s5`, `crates/runtime/src/mfa/mod.rs`):**
  Under `#[cfg(not(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux")))]`, expose `#[serde(default, skip_serializing_if = "Option::is_none")] pub(crate)` `Option<serde_json::Value>` pass-through fields for `authority_demo`, `demo`, `byob_demo`, `project_team_demo` on `MfaState` so release `--release genezis-core` preserves `DemoApp` state in `dev11_mfa.state` without stripping or failing `deny_unknown_fields`.
- **EffectOutbox release-build seams (`s5`, `crates/runtime/src/effect_outbox/{mod.rs,executor.rs,runner.rs}`):**
  Compile `creation`, `authorization`, `runner`, `PendingExecution`, `CommittedExecution`, `ExecutionReceipt`, `SyntheticExecutor` under `#[cfg(target_os = "linux")]` with `getrandom` receipt generation in `executor.rs`.
- **Module (`s5`):** `crates/runtime/src/core_ops/worker_bridge.rs`
  ```rust
  pub struct DurableWorkerRuntimeConfig {
      pub db_dsn_env: String,
      pub sslrootcert: Option<PathBuf>,
      pub secrets_dir: PathBuf,
      pub byob_custody_root: PathBuf,
  }
  ```
- **Endpoint (`s4`, `http_server.rs`):** `POST /internal/worker/admit`
  - Requires `live_state.mode.allows_worker()` (`404` otherwise), `evaluate(AdmissionSurface::WorkerAdmission)` (`503 NOT_READY` with `verdict.codes`), `shutdown.try_acquire_lease_guard()`, and configured `worker_service: Option<Arc<DurableWorkerService>>` (`503 WORKER_RUNTIME_UNAVAILABLE` if unconfigured).
  - Reads real `dev10_identity` access cookie from `X-Worker-Session-Cookie` HTTP header (redacted, never echoed/logged) and optional `actor_slot: Option<u8>` (default `0`, range `0..=3` matching `FixtureAuthority::dev13_participant`).
  - Operations:
    - `op: "receive_and_process"`: executes real DEV-16 `event_inbox::ingress::receive` -> `event_inbox::consumers::process` -> optional DEV-17 `effect_outbox` `create` -> `claim` -> `start_send` + `CommitReceipt` -> `SyntheticExecutor` outside SQL -> `complete` across `IdentityUnitOfWork::begin_core_ops_functional` + `mfa::store::{lock, write}` + `commit_mfa`, returning `inbox_event_id`, `disposition` (`"ACCEPTED"` / `"DUPLICATE"` / `"QUARANTINED"`), `consumer_applied_count`, `operation_id`, `effect_id`, `effect_status` (`"CONFIRMED"` / `"UNKNOWN"` / `"TEMPORARY_NON_APPLICATION"`), `attempt_fence`, `adapter_calls`, `audit_receipts`, `external_effects_enabled: false`.
    - `op: "run_effect"`: executes `claim` -> `start_send` -> `CommitReceipt` -> `SyntheticExecutor` -> `complete` on existing `operation_id` (refuses resend of `CONFIRMED` or `UNKNOWN`!).
  - When `effect_status == "UNKNOWN"`, `http_server` records `effect_id` into `live_state.shutdown.record_unknown_effect(...)`.
  - Periodic worker loop calls `worker_service.probe_durable_worker_ready()` (read-only PostgreSQL `dev11_mfa.state` check under `WorkerAdmission` gate) without creating fake in-memory records.

---

## 4. `DemoApp` Forwarding Chain & CLI Extensions (`s3`, `s6`, `s7`, `s8`, `s1`)

- `project_team::demo::DemoApp::local_http_access_cookie(&self, slot: usize) -> Option<String>` forwarded cleanly through `byob`, `event_inbox`, `effect_outbox`, `rules`, `rule_automation`, `support_tickets`, `op_case`, and `privacy` `DemoApp` (plus `byob`, `intake`, `events`, `effects`, `run_effect`).
- `apps/core/src/main.rs` & `crates/runtime/src/core_ops/mod.rs` (`s1`): add optional `serve` flags `--bootstrap-secrets-dir ABS_DIR` and `--byob-custody-root ABS_DIR`, preserving all existing CLI contracts.

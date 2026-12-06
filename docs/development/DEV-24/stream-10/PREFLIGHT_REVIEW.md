# DEV-24 Stream 10 — Pre-CI Static Preflight Review

- **Verdict:** `PREFLIGHT_BLOCKERS_FOUND`
- **Audited Base Commit:** `3a13f37dc8fc492ff0bff9505c2905c25ade6b4b`
- **Audited Base Tree:** `b48995b378c3fd3a1363c670156bc7bd1a7d6e47`
- **Integration Branch:** `origin/dev/dev-24-core-functional-integration`
- **DEV-23-CORRECTION-R1 Base:** `afc86c7ed631cb45df6992e76068418a487a5927`
- **Protected `origin/main`:** `6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e`
- **CI Execution Status:** `NOT_RUN` (`dev24-functional-01` MUST NOT start until `BLOCKER-01`..`BLOCKER-04` are resolved)
- **Governance State:** `FUNCTIONAL_TEST` | `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST` | `production_ready=false` | `achieved_level=NONE` | `external_effects_enabled=false` | `GUI_NOT_STARTED`

---

## 1. Confirmed Pre-CI Blockers (4)

All 4 blockers below are verified directly against source lines at `3a13f37dc8fc492ff0bff9505c2905c25ade6b4b`. Three are deterministic Rust compilation errors (`E0599` / `E0308`) and one is a guaranteed runtime Tokio panic on every live `genezis-core serve` DB call.

| ID | Owner | Severity | File & Lines | Root Cause | Affected Stages |
|---|---|---|---|---|---|
| `BLOCKER-01` | `s2` | Compile Error (`E0599` + non-exhaustive match) | `crates/runtime/src/core_ops/bootstrap_bridge.rs:229-242` | `map_dispatch_error` matches nonexistent variant `DispatchErrorCode::Conflict` and omits `VersionConflict`, `IdempotencyConflict`, and `AuditUnavailable` defined in `crates/runtime/src/command_dispatch/dispatcher.rs:30-38`. | All Rust build/test stages (`unit-tests`, `regression-domains`, `build-core-release`, `build-dev23-functional`, `build-dev24-functional`) |
| `BLOCKER-02` | `s5` | Compile Error (`E0308`) | `crates/runtime/src/core_ops/worker_bridge.rs:500` | `let ingress = Arc::new(authority.ingress());` wraps `Result<TrustedSessionIngress, AudienceError>` (`crates/runtime/src/identity/audience.rs:820`) instead of `TrustedSessionIngress`, failing `E0308` at lines `502`, `529`, and `537`. | All Rust build/test stages (`unit-tests`, `regression-domains`, `build-core-release`, `build-dev23-functional`, `build-dev24-functional`) |
| `BLOCKER-03` | `s6` | Compile Error (`E0599`) | `crates/runtime/src/rules/demo.rs:56-58` | `run_effect` calls `self.effects.run_effect(slot, operation_id).await`, where `self.effects` is `crate::effect_outbox::demo::DemoApp`. That struct defines `pub async fn run(&self, slot: usize, operation_id: &str) -> Result<Value>` (`crates/runtime/src/effect_outbox/demo.rs:61`) and has no `run_effect` method. | `regression-domains`, `build-dev23-functional`, `build-dev24-functional` |
| `BLOCKER-04` | `s4` | Guaranteed Runtime Panic | `crates/runtime/src/core_ops/http_server.rs:1283-1287` | `BoundHttpServer::bind` builds its Tokio runtime with `.worker_threads(2).enable_time().build()` without `.enable_io()` / `.enable_all()`. Every `rt_handle.block_on(...)` call performing TLS PostgreSQL I/O (`handle_bootstrap_admit` line `987`, `handle_worker_admit` line `1115`, worker heartbeat `probe_durable_worker_ready` line `1344`) panics inside `sqlx::PgConnection::connect_with` (`IO is disabled`). | Live `genezis-core serve` in `dev23-functional` and `dev24-functional` |

### Exact Targeted Fixes

1. **`BLOCKER-01` (`s2`) — `crates/runtime/src/core_ops/bootstrap_bridge.rs:229-242`:**
   Replace `map_dispatch_error` match arms so they match the real `DispatchErrorCode` variants (`crates/runtime/src/command_dispatch/dispatcher.rs:30-38`):
   ```rust
   match err.code() {
       DispatchErrorCode::InvalidRequest => {
           BootstrapAdmitError::InvalidInput("BOOTSTRAP_REQUEST_INVALID")
       }
       DispatchErrorCode::VersionConflict | DispatchErrorCode::IdempotencyConflict => {
           BootstrapAdmitError::AlreadyConsumed("BOOTSTRAP_ALREADY_CONSUMED")
       }
       DispatchErrorCode::Forbidden | DispatchErrorCode::NotFound => {
           BootstrapAdmitError::HandlerDenied("BOOTSTRAP_HANDLER_DENIED")
       }
       DispatchErrorCode::TemporarilyUnavailable | DispatchErrorCode::AuditUnavailable => {
           BootstrapAdmitError::RuntimeUnavailable("BOOTSTRAP_DB_UNAVAILABLE")
       }
   }
   ```

2. **`BLOCKER-02` (`s5`) — `crates/runtime/src/core_ops/worker_bridge.rs:500`:**
   Unwrap `authority.ingress()` before `Arc::new`:
   ```rust
   let ingress = Arc::new(
       authority
           .ingress()
           .map_err(|_| WorkerBridgeError::Unauthenticated("IDENTITY_INGRESS_UNAVAILABLE"))?,
   );
   ```

3. **`BLOCKER-03` (`s6`) — `crates/runtime/src/rules/demo.rs:56-58`:**
   Forward to `effect_outbox::demo::DemoApp::run`:
   ```rust
   pub async fn run_effect(&self, slot: usize, operation_id: &str) -> Result<Value> {
       self.effects.run(slot, operation_id).await
   }
   ```

4. **`BLOCKER-04` (`s4`) — `crates/runtime/src/core_ops/http_server.rs:1283-1287`:**
   Enable Tokio I/O and time drivers (already supported by locked `tokio` features, matching `core_ops/mod.rs:859` and `apps/core/src/main.rs:867`):
   ```rust
   let runtime = tokio::runtime::Builder::new_multi_thread()
       .worker_threads(2)
       .enable_all()
       .build()
       .map_err(|_| HttpServerError::RuntimeInitFailed)?;
   ```

---

## 2. Non-Blocking Observations

- **Minor assertion-string overlap with `private_values` (`s9` / `s8`, non-blocking):** `docs/development/DEV-24/run_functional.py:174` includes `b'X-Worker-Session-Cookie'` in `private_values`, while `crates/runtime/tests/dev24_functional.rs:1947` uses `"missing X-Worker-Session-Cookie must return 401"` as an `assert_eq!` message. On passing runs this string is never emitted; if that specific assertion ever failed, the runner would redact the panic line as `PRIVATE_OUTPUT_WITHHELD`. Not a blocker for CI pass, but worth noting if diagnostics are ever inspected on a 401 failure.

---

## 3. Full Static Preflight Checklist (`afc86c7e..3a13f37d`, 41 Files)

| Check | Result | Notes |
|---|---|---|
| Protected paths untouched (`Cargo.lock`, `Cargo.toml`, `vendor/*`, `docs/d2/v2/*`, DEV-10/11 SQL, DEV-23 handoffs & `stream-10/*`) | `PASS` | `0` protected-path modifications across all 41 changed files. |
| Line endings & tabs across all 41 changed files | `PASS` | `0` CR bytes, `0` tab bytes. |
| Rust 1.85 / edition 2024 hazards (`Utc::now()`/`Local::now()`, `set_var`/`remove_var`, bare `extern "C"`, `gen` keyword, let-chains, `.join().to_str()`, `E0716` temporary borrows) | `PASS` | `0` hits across all modified/added `.rs` files. |
| `docs/development/DEV-24/run_functional.py` Python syntax & container/env wiring | `PASS` | `ast.parse` clean; blank `postgres` (DEV-23) + blank `dev24_core` (DEV-24) isolated TLS PG, `DEV23_SCHEMA_10/11`, `DEV24_SCHEMA_10/11`, `DEV13_*`, `DEV14_CUSTODY_ROOT`, `DEV22_PRIVACY_STORAGE_ROOT`, and BYOB `.token` leak scanning all wired consistently. |
| `--release` vs `dev07-isolated-harness` `#[cfg]` compatibility | `PASS` (subject to `BLOCKER-01`/`02`) | `crates/runtime/src/lib.rs`, `postgres/unit_of_work.rs`, `identity/{store,audience}.rs`, `command_dispatch/{identity_session,execution,policy}.rs`, `byob/custody.rs`, `effect_outbox/{mod,authorization,executor,runner}.rs`, and `mfa/mod.rs` (preserving debug-only `*_demo` fields via `Option<serde_json::Value>` under `#[serde(deny_unknown_fields)]`) align cleanly for `--release`. |
| `*/demo.rs` forwarding chain (`project_team` -> `byob` -> `event_inbox` -> `effect_outbox` -> `rules` -> `rule_automation` -> `support_tickets` -> `op_case` -> `privacy`) | `FAIL` (`BLOCKER-03`) | `local_http_access_cookie` chain is complete across all 9 files; `run_effect` breaks at `crates/runtime/src/rules/demo.rs:57`. |
| `CoreBootstrapService` (`bootstrap_bridge.rs`) | `FAIL` (`BLOCKER-01`) | Request validation, `core_ops_bootstrap_participant(10..=29)` (`provider_subject` `90011..=90030`), in-memory private cookie delivery, and `dev10_identity.session` readback invariants are sound; `DispatchErrorCode::Conflict` breaks compile. |
| `DurableWorkerService` (`worker_bridge.rs`) | `FAIL` (`BLOCKER-02`) | 6-UOW durable `dev11_mfa.state`/`audit` transaction sequence, out-of-SQL `SyntheticExecutor` after `CommitReceipt`, `UNKNOWN` non-resend guard, and `external_effects_enabled=false` are sound; `authority.ingress()` Result unwrap missing at line `500`. |
| `BoundHttpServer` & CLI wiring (`http_server.rs`, `core_ops/mod.rs`, `apps/core/src/main.rs`) | `FAIL` (`BLOCKER-04`) | CLI flags (`--bootstrap-secrets-dir`, `--byob-custody-root`), 5-surface fail-closed readiness gating, and `/v2/op/entry` (`ConfigRead` / `CONFIG_READ`) match tests; Tokio runtime in `http_server.rs:1285` lacks `.enable_all()`. |
| `dev23_functional.rs` & `dev24_functional.rs` SQL readbacks, HTTP contracts, CLI flags & `DemoApp` calls | `PASS` | Every SQL table (`dev10_identity.*`, `dev11_mfa.state`, `dev11_mfa.audit`, `recovery_control`, `active_config`), `DemoApp` method call, CLI subcommand flag, and JSON key assertion aligns with runtime code. |
| `git merge-base origin/main HEAD` ancestry | `PASS` | Exact merge-base `6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e` (`--is-ancestor` exit `0`). |

---

## 4. Recommended Next Action for ROOT

1. Dispatch targeted single-file fixes in parallel:
   - `s2`: fix `BLOCKER-01` in `crates/runtime/src/core_ops/bootstrap_bridge.rs:229-242`.
   - `s5`: fix `BLOCKER-02` in `crates/runtime/src/core_ops/worker_bridge.rs:500`.
   - `s6`: fix `BLOCKER-03` in `crates/runtime/src/rules/demo.rs:56-58`.
   - `s4`: fix `BLOCKER-04` in `crates/runtime/src/core_ops/http_server.rs:1285`.
2. Merge the 4 fixes into `dev/dev-24-core-functional-integration`, push the Tested Source commit, and execute `dev24-functional-01` via GitHub Actions.
3. After `dev24-functional-01` completes, update `CORE_ACCEPTANCE_MATRIX.md` and `MERGE_CANDIDATE_INVENTORY.md` with actual observed CI results and archive the run artifacts under `docs/development/DEV-24/stream-10/`.

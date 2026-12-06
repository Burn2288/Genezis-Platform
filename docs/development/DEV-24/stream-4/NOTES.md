# DEV-24 Stream 4 (`s4`) Notes — BYOB Custody Release Seam & Real HTTP `BootstrapAdmission` / `WorkerAdmission` Wiring

**Exclusive files modified/created:**
- `crates/runtime/src/byob/custody.rs`
- `crates/runtime/src/core_ops/http_server.rs`
- `docs/development/DEV-24/stream-4/NOTES.md`

## 1. `crates/runtime/src/byob/custody.rs` — Release-Build Safe Functional Seam

- Added private `functional_runtime: bool` field to `PrivateCustody`.
- Preserved strict `isolated()?` gating on public `PrivateCustody::open(path)` (`functional_runtime: false`), `PrivateCustody::intake(...)`, `SyntheticProvider::fixture()`, and `SyntheticProvider::identify(...)`.
- Added crate-private `#[cfg(target_os = "linux")] pub(crate) fn open_core_ops_functional(path: &Path) -> CustodyResult<Self>` sharing `open_inner(path, functional_runtime)` (`0700` dir check/create + `0600` `receipt-key` open/generate) with `functional_runtime: true`.
- Updated `PrivateCustody::load(&self, receipt_id)` to check `if !self.functional_runtime { isolated()?; }`, allowing `use_current_active` / `rotation::resolve_active` inside `--release genezis-core serve` strictly when opened via `open_core_ops_functional`.

## 2. `crates/runtime/src/core_ops/http_server.rs` — Real `B23-04` HTTP Wiring

- Completely removed the in-memory `WorkerIntakeState` / `BoundedWorkerOutcome` stub and the `BOOTSTRAP_ADMISSION_OPEN` stub.
- Added `pub bootstrap_service: Option<Arc<CoreBootstrapService>>` and `pub worker_service: Option<Arc<DurableWorkerService>>` to `ServeRuntimeConfig` (default `None` in `ServeRuntimeConfig::new(...)`, plus `ServeRuntimeConfig::with_b23_04_services(...)`).
- **`POST /v2/bootstrap/admit` (`handle_bootstrap_admit`):**
  - Enforces `mode.allows_ingress()` (`404 INGRESS_DISABLED_IN_WORKER_MODE`), `POST` (`405`), `evaluate(AdmissionSurface::BootstrapAdmission)` (`503 NOT_READY`), and `try_admit_request_guard()` (`503 SHUTTING_DOWN_DRAIN`).
  - Fails closed with `503 BOOTSTRAP_RUNTIME_UNAVAILABLE` if `bootstrap_service` is `None`.
  - Parses strict `BootstrapAdmitRequest` (`400 INVALID_BOOTSTRAP_PAYLOAD`) and runs `rt_handle.block_on(svc.admit_bootstrap(&parsed))`, returning `200` with full `BootstrapAdmitOutcome` fields + `post_cold` + `external_effects_enabled: false`, or `err.http_status()` + `err.code()`.
- **`POST /internal/worker/admit` (`handle_worker_admit`):**
  - Enforces `mode.allows_worker()` (`404 WORKER_DISABLED_IN_INGRESS_MODE`), `POST` (`405`), `evaluate(AdmissionSurface::WorkerAdmission)` (`503 NOT_READY`), `try_acquire_lease_guard()` (`503 SHUTTING_DOWN_DRAIN`), and `try_start_external_call()` (`false`).
  - Fails closed with `503 WORKER_RUNTIME_UNAVAILABLE` if `worker_service` is `None`.
  - Requires non-empty `X-Worker-Session-Cookie` header (`401 WORKER_SESSION_COOKIE_REQUIRED`, never echoed/logged), parses `DurableWorkerRequest` (`400 INVALID_WORKER_PAYLOAD`), executes `rt_handle.block_on(svc.execute(session_cookie, &parsed))`, records any returned `unknown_effect_id` into `ShutdownCoordinator::record_unknown_effect`, and returns `200` JSON or `err.http_status()` + `err.code()`.
- **Periodic worker heartbeat loop (`BoundHttpServer::run`):**
  - Checks `AdmissionSurface::WorkerAdmission` + `try_acquire_lease_guard()`, calls `svc.probe_durable_worker_ready()` when `worker_service` is configured before incrementing `worker_heartbeats`, and generates zero fake in-memory records.
- Updated unit tests in `http_server.rs` to verify fail-closed `503 BOOTSTRAP_RUNTIME_UNAVAILABLE` / `503 WORKER_RUNTIME_UNAVAILABLE` when services are `None` and `503 NOT_READY` / `404` when readiness is closed or mode disallows the route.

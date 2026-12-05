# DEV-23 Stream 4 (`s4`) Notes — `core_ops::http_server`

**Owned files:**
- `crates/runtime/src/core_ops/http_server.rs`
- `docs/development/DEV-23/stream-4/NOTES.md`

## 1. Implementation Summary

Implemented the loopback HTTP/1.1 server and bounded no-effect worker heartbeat loop with zero new Cargo dependencies (`std::net::TcpListener`, `std::io`, and existing workspace `tokio` runtime).

### Exported Surface (`crate::core_ops::http_server`)
- `HttpServerError` with `.code()` and `.exit_code()` mapped to `core_ops::readiness::{EXIT_USAGE, EXIT_CONFIG, EXIT_UNAVAILABLE, EXIT_SOFTWARE, EXIT_TEMPFAIL}`.
- `FunctionalSessionAdapter` (`from_token`, `load_from_file`, `verify_token` with constant-time comparison and redacted `Debug`; accepts JSON `{"token" | "session_token" | "adapter_token": "..."}` or plain trimmed token file, rejects symlinks and `..`).
- `LiveReadinessState` (`Arc<RwLock<ReadinessInputs>>` + `Arc<ShutdownCoordinator>` + optional `FunctionalSessionAdapter` + optional `recovery_state_path` dynamically reloaded fail-closed on each readiness check, supporting both `RecoverySnapshot` and `RecoveryControlStore` JSON).
- `ServeRuntimeConfig`, `ServeOutcome`, `BoundHttpServer::{bind, local_addr, run}`, `run_serve`, and `build_core_ops_dispatcher`.

### Route Behavior
- `GET /health/live` -> `200 OK` JSON `{"status":"LIVE","mode":"...","external_effects_enabled":false,"draining":bool}` (all modes).
- `GET /health/ready` -> dynamically evaluates `core_ops::readiness::evaluate_readiness` (checking `ShutdownCoordinator::is_draining()` and optional `--recovery-state` file): `200 OK` JSON when `READY`, `503 Service Unavailable` JSON with safe closed `codes` when `NOT_READY`.
- `GET /app/` | `/app/index.html` | `/app/assets/*` (`Ingress`/`All`): serves files strictly under `<release_dir>/static/app` with symlink and traversal rejection (`..`, `\`, NUL, `%2e`, `%2f`, `%5c`, `%00` -> `400 JSON`), real `Content-Type`, and `404 JSON` `{"error":"ASSET_NOT_FOUND"}` on missing assets (no SPA fallback). In `Worker` mode returns `404 JSON` `{"error":"INGRESS_DISABLED_IN_WORKER_MODE"}`.
- `POST /v2/contracts/{childID}` (`Ingress`/`All`; disabled in `Worker` with `404 JSON`):
  - Enforces `X-Contract-Manifest: 2` (`400 JSON` `UNSUPPORTED_CONTRACT_MANIFEST` otherwise).
  - Enforces dynamic `evaluate_readiness(..., ProductIngress)` + `ShutdownCoordinator::try_admit_request_guard()` (`503 JSON` `NOT_READY`).
  - Builds real `RegistryCandidate::build(execution::fixture_registrations(false, false)?)?.into_snapshot(PositiveInteger "1")` + `Dispatcher::from_snapshot(...)`.
  - Valid `X-Functional-Session-Token` (matching file-loaded `FunctionalSessionAdapter`) dispatches via `dispatcher.dispatch_core_ops_functional(...)` -> `200 OK` `application/json` with `DispatchResponse::into_wire()`.
  - Missing/invalid token routes through `dispatcher.dispatch(...)` (`PolicySource::unavailable()`) -> fails closed (`401`/`503`/`400`/`404` JSON, never HTML SPA fallback).

### Shutdown & Worker Loop
- Enforces loopback-only bind (`listen_addr.ip().is_loopback()`).
- Non-blocking accept loop polls `ShutdownCoordinator::sync_from_signal()` (`SIGTERM`/`SIGINT` handlers installed when `install_signals = true`).
- `Worker` and `All` modes run a bounded heartbeat thread gated by `evaluate_readiness(..., WorkerAdmission)` and `ShutdownCoordinator::try_acquire_lease_guard()`, keeping `external_effects_enabled = false` and preserving recorded `UNKNOWN` effect IDs across drain.
- Clean drain returns `EXIT_OK` (`0`); drain timeout returns `EXIT_TEMPFAIL` (`75`).

## 2. Wave 3a Integration Hints for `s3`

In `apps/core/src/main.rs` (`genezis-core serve ...`):
1. Construct `LiveReadinessState::new(mode, Arc::new(RwLock::new(inputs)), shutdown, adapter, recovery_state_path)`.
2. Construct `ServeRuntimeConfig::new(listen_addr, mode, release_dir, live_state)`.
3. Call `BoundHttpServer::bind(cfg)` -> optionally emit safe JSON startup line with `server.local_addr()` -> call `server.run()` and exit with `outcome.exit_code`.

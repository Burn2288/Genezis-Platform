# DEV-23-CORRECTION-R1 Stream 4 (`s4`) Notes — `B23-02` & `B23-04`

**Exclusive files modified/created:**
- `crates/runtime/src/core_ops/http_server.rs`
- `docs/development/DEV-23/stream-4/NOTES_R1.md`

## 1. `B23-02` — Authoritative Recovery Readiness & Live DB Probe

- Removed `RecoveryFileView` and all raw `RecoverySnapshot`/`RecoveryProjection` JSON deserialization fallback completely.
- Added `LiveDbReadinessObservation { connected, schema_compatible, clock_skew_secs, db_cold_restore_ever_started }` and `LiveDbProbe` (`Arc<dyn Fn() -> Result<LiveDbReadinessObservation, ()> + Send + Sync>`).
- Extended `LiveReadinessState` (preserving backwards-compatible `LiveReadinessState::new(...)` and adding `with_authoritative_sources(recovery_trust_path, op_authority_store_path, expected_deployment_id, live_db_probe)`):
  - When `recovery_state_path` is set, requires `recovery_trust_path` and calls `super::restore_budget::verify_authoritative_recovery_state(state_path, trust_path)`. Missing trust path, raw DTO JSON, missing/unverified targets/quorum, or invalid Ed25519 ACK all yield `RecoverySnapshot::unverified_fail_closed()`.
  - When `live_db_probe` is set, invokes it dynamically on every readiness evaluation. Probe failure sets `db_connected = false` and `schema_compatible = false`. When `obs.db_cold_restore_ever_started && snapshot.recovery.is_genesis()`, forces `RecoverySnapshot::unverified_fail_closed()` so swapping a Genesis file over a post-cold DB never opens readiness.

## 2. `B23-04` — Unified Readiness across All Admission Surfaces

- **`WorkerAdmission` (`WorkerIntakeState`, `BoundedWorkerOutcome`, periodic worker tick, `POST /internal/worker/admit`):**
  - Reuses real `crate::event_inbox::model::{InboxRecord, InboxState, MembershipStatus, SyntheticUpdate}`, `crate::event_inbox::shared::IngressCoordinates`, and `crate::effect_outbox::model::EffectIntent`.
  - Evaluates `live_state.evaluate(AdmissionSurface::WorkerAdmission)` and `live_state.shutdown.try_acquire_lease_guard()`.
  - When `NOT_READY` or draining: periodic ticks skip intake with zero leases/effects; `POST /internal/worker/admit` returns `503` JSON `{"error":"WORKER_ADMISSION_DENIED","surface":"WorkerAdmission","codes":[...]}`.
  - When `READY`: validates `SyntheticUpdate::MembershipSnapshot`, stores bounded `InboxRecord` and `EffectIntent`, preserves `recorded_unknown_effect_id` in `ShutdownCoordinator::unknown_effects()` on HTTP admission (`external_effects_enabled = false`, zero external calls), and returns `200 OK` JSON `{"status":"WORKER_WORK_ADMITTED",...}`.
- **`OpEntry` (`POST /v2/op/entry` in `Ingress`/`All`, disabled `404` in `Worker`):**
  - Evaluates `live_state.evaluate(AdmissionSurface::OpEntry)` + `try_admit_request_guard()` (`503 NOT_READY` if closed/draining).
  - Verifies active DEV-21 `OP_SESSION` via `super::authority_port::verify_active_op_session(store_path, session_id, session_secret, expected_action, os_now_secs)` using `SystemTime::now()` (zero `chrono::Utc::now()`), optional `expected_deployment_id` check, never trusting caller booleans/roles; returns `401`/`403` on missing store, forged secret, or revoked/expired session.
- **`BootstrapAdmission` (`POST /v2/bootstrap/admit` in `Ingress`/`All`, disabled `404` in `Worker`):**
  - Evaluates `live_state.evaluate(AdmissionSurface::BootstrapAdmission)` + `try_admit_request_guard()` (`503 NOT_READY` if closed/draining).
  - Rejects empty/non-object payloads (`400`) and returns `200 OK` JSON `{"status":"BOOTSTRAP_ADMISSION_OPEN","surface":"BootstrapAdmission",...}` when open.
- Preserved `/health/live`, `/health/ready`, `/app/` static serving (traversal/symlink rejection, `404 JSON` on missing asset), `POST /v2/contracts/{childID}` (`X-Contract-Manifest: 2`, real `Registry`/`Dispatcher`, no SPA fallback), and `SIGTERM`/`SIGINT` clean drain.

## 3. Unit Tests Added/Updated

- `b23_02_raw_recovery_snapshot_and_missing_trust_fail_closed_and_db_postcold_blocks_genesis`
- `b23_04_all_five_surfaces_open_and_close_consistently_with_real_op_session_and_worker_intake`
- Extended `worker_mode_disables_ingress_runs_no_effect_heartbeats_and_preserves_unknown` to verify `/v2/op/entry`, `/v2/bootstrap/admit`, and `/internal/worker/admit` open/closed behavior.

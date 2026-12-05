# DEV-23 Stream 5 Notes — `core_ops::readiness`

## Scope & Ownership

- Exclusive files:
  - `crates/runtime/src/core_ops/readiness.rs`
  - `docs/development/DEV-23/stream-5/NOTES.md`
- Base: `dev/dev-23-core-runtime-operations` (`e475ea15ba4d558f2701b2e07b40a36a1c5eed85`)
- Zero edits to `Cargo.lock`, `vendor/`, `docs/d2/v2/`, `DEV-10`/`DEV-11` SQL, or any other stream's files.

## Implemented Contracts (`API_SEAMS.md` Sections 1 & 5)

1. **Shared Exit Codes:**
   - `EXIT_OK = 0` (success / clean `SIGTERM`/`SIGINT` shutdown)
   - `EXIT_USAGE = 64` (usage / malformed CLI arguments)
   - `EXIT_UNAVAILABLE = 69` (unavailable required dependency)
   - `EXIT_SOFTWARE = 70` (internal software invariant failure)
   - `EXIT_TEMPFAIL = 75` (lock contention / drain timeout)
   - `EXIT_CONFIG = 78` (config/release/trust/compatibility/authority invalid)

2. **Unified `DOC-P04` Readiness Predicate (`evaluate_readiness`):**
   - Applies one fail-closed predicate across all five admission surfaces: `ProductStartup`, `ProductIngress`, `WorkerAdmission`, `OpEntry`, `BootstrapAdmission`.
   - `draining == true` immediately returns `NOT_READY` with `["SHUTTING_DOWN_DRAIN"]` on all surfaces.
   - Missing/invalid config, process-mode mismatch, unverified release, unresolved secrets, disconnected DB, incompatible schema, or `db_clock_skew_secs.unsigned_abs() > 2` returns `NOT_READY` with closed safe diagnostic codes only (never secrets, DSNs, or file paths).
   - **Genesis:** `state == Normal && fence == 0 && case_id.is_none() && lease_id.is_none() && !cold_restore_ever_started` opens without requiring `RecoveryReadyAck`.
   - **PostCold:** Any `cold_restore_ever_started`, `fence >= 1`, `case_id.is_some()`, `lease_id.is_some()`, or `state != Normal` enters `PostCold`.
     - `RestoreLocked` and `ReopenPending` close all surfaces (`["RESTORE_BARRIER_CLOSED"]`) regardless of any prior ACK.
     - Even in `Normal`, `PostCold` requires `fence >= 1`, `generation >= 1`, `completed_case_stored`, `all_mandatory_targets_verified`, `final_receipt_fence_matches`, `privacy_and_unknown_barriers_clear`, and `valid_recovery_ready_ack_generation == Some(recovery.generation)`. Contradictory `fence == 0` history never falls back to Genesis.

3. **POSIX Signal & Graceful Drain Coordinator:**
   - `install_shutdown_handlers()` registers POSIX `SIGTERM (15)` and `SIGINT (2)` via `unsafe extern "C" { fn signal(...); }` (Rust 1.85 / edition 2024, zero `tokio::signal` dependency) setting lock-free `SHUTDOWN_REQUESTED: AtomicBool`.
   - `ShutdownCoordinator` enforces `DEFAULT_DRAIN_BUDGET_SECS = 30` and `external_effects_enabled = false`, immediately rejects new request admission, worker leases, and external calls on drain, waits up to the drain budget (`EXIT_OK` vs `EXIT_TEMPFAIL`), and preserves all recorded `UNKNOWN` effect IDs across shutdown.

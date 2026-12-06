# DEV-23-CORRECTION-R1 Stream 5 Notes — `core_ops::readiness` (`B23-02`, `B23-04`)

## Scope & Ownership

- Base: `R1-B0` (`1e607edee91a629f77af5156638dfc961c75abf4`, branch `dev/dev-23-core-runtime-operations`)
- Exclusive files modified/added ONLY:
  - `crates/runtime/src/core_ops/readiness.rs`
  - `docs/development/DEV-23/stream-5/NOTES_R1.md`
- Zero edits to `Cargo.lock`, `vendor/`, `docs/d2/v2/`, `DEV-10`/`DEV-11` SQL, `HANDOFF.md`, `functional-04/*`, or any other stream's files.

## R1 Remediation Details

1. **Backwards-Compatible Fail-Closed Helpers (`B23-02`):**
   - Preserved 100% of existing public types, struct fields, and function signatures (`ProcessMode`, `AdmissionSurface`, `RecoveryMode`, `RecoverySnapshot`, `ReadinessInputs`, `ReadinessVerdict`, `evaluate_readiness`, `evaluate_all_surfaces`, `ShutdownCoordinator`, `install_shutdown_handlers`, `EXIT_*`).
   - Added `RecoverySnapshot::unverified_fail_closed()` and `RecoverySnapshot::is_unverified_fail_closed()` so `http_server.rs` and `mod.rs` fail closed cleanly with `["RESTORE_BARRIER_CLOSED", "RECOVERY_CONTROL_UNVERIFIED"]` whenever authoritative recovery control state, trust registry, or live DB consistency verification fails or is missing.
   - Added `ReadinessInputs::fail_closed()` for uninitialized/poisoned readiness state paths.

2. **Strict `DOC-P04` Genesis vs PostCold Separation (`B23-02` & `B23-04`):**
   - Tightened `RecoverySnapshot::is_genesis()` so Genesis requires `state == Normal && generation == 0 && fence == 0 && case_id.is_none() && lease_id.is_none() && !cold_restore_ever_started && !all_mandatory_targets_verified && !completed_case_stored && !final_receipt_fence_matches && valid_recovery_ready_ack_generation.is_none()`.
   - Any contradictory `fence == 0` history (e.g., `generation > 0`, stray `RecoveryReadyAck`, stray `case_id`/`lease_id`, or `cold_restore_ever_started == true`) is treated as invalid `PostCold` and never falls back to Genesis.
   - In `PostCold Normal`, `evaluate_readiness` additionally rejects wiped `cold_restore_ever_started == false` (`RECOVERY_HISTORY_CONTRADICTION`) and missing/empty `case_id` (`RECOVERY_CASE_INCOMPLETE`), alongside `fence >= 1`, `generation >= 1`, `completed_case_stored`, `all_mandatory_targets_verified`, `final_receipt_fence_matches`, `privacy_and_unknown_barriers_clear`, and `valid_recovery_ready_ack_generation == Some(generation)`.

3. **Unified 5-Surface Verification (`B23-04`):**
   - Added `all_five_surfaces_enforce_unified_fail_closed_invariants` unit test confirming `ProductStartup`, `ProductIngress`, `WorkerAdmission`, `OpEntry`, and `BootstrapAdmission` all produce identical fail-closed verdicts across unverified/locked/skewed/draining/contradictory/incomplete-postcold states and all open on valid Genesis and valid PostCold.

# DEV-23 Stream 8 Notes — `core_ops::restore_budget`

Owner: `s8`  
Exclusive files:
- `crates/runtime/src/core_ops/restore_budget.rs`
- `docs/development/DEV-23/stream-8/NOTES.md`

## 1. Public Seams for `core_ops::mod`, `apps/core/src/main.rs`, and `dev23_functional.rs`

### Post-Cold Restore Integration (Reusing DEV-22-R1 `crate::privacy::restore` & `B22-01`/`B22-02`)
- `RecoveryStateKind` (`Normal`, `RestoreLocked`, `ReopenPending`) and `RecoveryProjection` — matches `core_ops::readiness::RecoverySnapshot` field-for-field so `core_ops/mod.rs` converts without circular Wave 1 coupling.
- `RecoveryAuthorityKind` (`ColdRestoreController` only allowed; `TenantSession`, `PrimaryOpSession`, `ColdReceiptAsConfigApply`, `ColdReceiptAsOpCase`, `ColdReceiptAsTenant` denied via `validate_recovery_authority` and `reject_cold_receipt_authority_escalation`).
- `SignedRecoveryReadyAck` + `sign_recovery_ready_ack(...)` + `verify_recovery_ready_ack(...)` using Ed25519 (`ed25519_dalek`) over RFC 8785 canonical JSON (`serde_json_canonicalizer`, domain `"DEV23_RECOVERY_READY_ACK_V1"`), binding `(generation, fence, case_id, target_set_sha256, unknown_effects_preserved, issued_at, issuer_id)` with optional pinned public key check and `verify_strict`.
- `RecoveryControlStore`:
  - `genesis()`, `load(path)`, `save(path)` (atomic `0600`, rejects symlinks/traversal, enforces monotonic non-resettable `cold_restore_ever_started` / `generation` / `fence` -> `GenesisResetForbidden`).
  - `attempt_reset_to_genesis()` -> always returns `Err(GenesisResetForbidden)` once any post-cold history exists.
  - `projection()` -> cryptographically re-verifies `verified_ack` before reporting `valid_recovery_ready_ack_generation`.
  - `seed_restore_drill_fixture(...)` -> seeds active project/grants, live & deleted submissions, unfinished `DELETION_PENDING` global profile (`B22-01`), and `UNKNOWN` effect; captures snapshot; records post-snapshot external grant revocation + submission deletion + pending profile deletion.
  - `execute_postcold_restore(...)` -> wraps `crate::privacy::restore::restore_from_snapshot`, enforces `ColdRestoreController`, sets `RestoreLocked` & `cold_restore_ever_started = true`, computes deterministic `target_set_sha256` over all mandatory `required_restore_targets` (`B22-02`), prevents grant/profile resurrection, preserves `UNKNOWN` effects without retry.
  - `run_restore_consumer_lanes(...)`, `seal_arbitrary_watermark_for_negative_test(...)`, `advance_to_reopen_pending(...)` (calls `privacy::restore::attempt_restore_reopen`, transitions ONLY to `ReopenPending` until signed ACK arrives), `complete_postcold_reopen(...)` (re-verifies mandatory targets + Ed25519 `SignedRecoveryReadyAck`, promotes to `Normal`).
  - `inspect_restored_invariants()` -> safe summary verifying revoked grants, wiped fields, `DELETION_PENDING -> DELETED` transition, tombstones, and preserved `UNKNOWN` effect IDs.

### Operations Budget Calculator (`MONTHLY_INFRA_CAP_RUB = 3000`)
- Flat closed JSON input `OperationsBudgetInput`:
  - 6 infra lines: `compute_rub`, `storage_rub`, `backup_rub`, `diagnostics_rub`, `domain_rub`, `reserve_rub` (baseline `1400+400+250+200+150+600 = 3000 RUB`).
  - 3 separate uncounted lines (`#[serde(default)]`): `ai_api_rub`, `taxes_rub`, `legal_rub` (unsigned `u64`, excluded from infra total, never reducing infra sum).
- `evaluate_budget(&input)` / `evaluate_budget_json(&bytes)` -> `BudgetEvaluationReport` (`within_cap: true` at `3000`, `within_cap: false` / `"OVER_CAP_EXPANSION_PAUSED"` at `3001`, `procurement_authorized: false`).

### Launch Gates Evaluator
- Closed JSON input `LaunchGateInputs` (`functional_checks_passed` + 7 independent authorization booleans + 2 audit booleans).
- `evaluate_launch_gates(&inputs)` / `evaluate_launch_gates_json(&bytes)` -> `LaunchGatesReport` evaluating all 7 independent gates (`operator`, `region`, `provider`, `real_spend`, `real_data`, `pilot_live_admission`, `external_effects`), keeping all `NOT_READY` without live authorizations and clearly distinguishing `FUNCTIONAL_RUNTIME_READY` vs `PRODUCTION_OR_PILOT_NOT_READY` (`achieved_level: "NONE"`, `production_ready: false`, `external_effects_enabled: false`).

## 2. Compilation & Compatibility Notes
- Compiles on Rust 1.85.0 (`--locked`, edition 2024) under default features AND `dev07-isolated-harness` with zero new crates in `Cargo.lock` (`ed25519_dalek`, `serde_json_canonicalizer`, `sha2`, `base64`, `serde`, `serde_json`).
- LF-only, 0 tabs, balanced delimiters, unit tests included in `#[cfg(test)] mod tests`.

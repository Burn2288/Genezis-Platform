# DEV-22-CORRECTION-R1 Pre-CI Static Preflight Review (Stream 10)

- **Verdict:** `PREFLIGHT_OK`
- **Authoritative R1W3 Commit:** `a0e4f27f62f1a974949845aa089a5b658b7b6223`
- **R1W3 Tree:** `e91f3c62d2ebceab554b1fe01b0c3384f4536ef7`
- **Prior Delivery Base:** `e6b3a1c30b37d6a5b621e143ac4cc71378f32710`
- **Review Branch:** `dev/dev-22-r1-s10-preflight`
- **Scope:** Static pre-CI code, signature, `B22-01`/`B22-02` invariant, functional-test, and runner review only (no Cargo builds, Docker, WSL, or GitHub Actions runs executed).

## Executive Summary

All 7 files modified in DEV-22-CORRECTION-R1 (`model.rs`, `correction.rs`, `quorum.rs`, `restore.rs`, `service.rs`, `dev22_functional.rs`, `stream-8/INTERFACE.md`) pass static preflight review with **0 blocking defects**. Both `B22-01` (no premature `Deleted` before exact 5-lane quorum confirmation, including on snapshot replay) and `B22-02` (authoritative multi-target `required_restore_targets` binding on restore reopen) are complete, type-consistent, default-feature clean, and ready for Linux CI dispatch.

## Checklist Verification

### (a) Types, Imports, Signatures & Default-Feature Compilation
- **PASS.** `crates/runtime/src/privacy/model.rs` adds `RestoreTargetRequirement` and `#[serde(default)] pub(crate) required_restore_targets: Vec<RestoreTargetRequirement>` on `RestoreBarrierState` (initialized `Vec::new()` in `Default`). `PrivacyScope` already derives `Ord, PartialOrd`, so `BTreeMap<(PrivacyScope, String, String), PrivacyWatermark>` in `restore.rs` compiles cleanly.
- All 4 default-feature domain files (`model.rs`, `correction.rs`, `quorum.rs`, `restore.rs`) import only unconditional types (`BTreeMap`, `BTreeSet`, `CorrectionJobStatus`, `RestoreTargetRequirement`, `SyntheticGlobalProfile`, `SyntheticSubmission`, `VerifiedPrivacyActor`) with zero `dev07-isolated-harness` leakage.
- Exhaustive repository scan of `attempt_restore_reopen` confirms every call site matches the updated `Option<&str>` signature: `service.rs:1244` (`watermark_id.as_deref()`) and all 7 calls in `restore.rs` unit tests (`Some(&...)` / `None`).
- `crates/runtime/examples/dev22_privacy.rs` forwards JSON commands via `app.privacy_call(...)` and compiles unchanged.
- All 7 R1 files are LF-only with 0 tabs, balanced delimiters, zero `unsafe` blocks, and zero Rust 2024 `gen` keyword identifiers outside string literals/comments.
- Immutable boundaries (`Cargo.toml`, `Cargo.lock`, `vendor/*`, `docs/d2/v2/*`, `run_functional.py`, prior `stream-10` artifacts) are completely untouched.

### (b) `B22-01` Completeness (Deferred Terminal `Deleted` Until 5-Lane Quorum)
- **PASS.**
  - `correction.rs:926,972`: `delete_global_profile` wipes `display_name`/`bio`/`context_ids` immediately, persists `GlobalProfileState::DeletionPending`, keeps `WatermarkState::Pending` + `CorrectionJobStatus::Applying`, and returns `"state": "DELETION_PENDING"`.
  - `quorum.rs:460,496,515`: `execute_source_lane` wipes sensitive fields while preserving `SubmissionState::DeletionPending` and `GlobalProfileState::DeletionPending` (never finalizing terminal `Deleted` on `SOURCE` alone).
  - `quorum.rs:928-1025`: `record_external_ack` invokes `finalize_confirmed_target_state` strictly inside `if summary.confirmed`, promoting `Deleted`, `CorrectionJobStatus::Confirmed`, and `WatermarkState::Confirmed` (in both `state` and `ext`) atomically only on exact 5-lane quorum confirmation.
  - `restore.rs:321-418`: `restore_from_snapshot` replays external watermarks with immediate field wipe, setting terminal `Deleted` / `CorrectionJobStatus::Confirmed` strictly when `wm.state == WatermarkState::Confirmed`, keeping unfinished (`Pending`) deletions in `DeletionPending` / `Applying`.
  - `service.rs:612-705`: `PrivacyCommand::ReadGlobalProfileDeletionStatus` verifies `resolve_scope` + `authorize_global_profile_owner` (which checks `ensure_authority_open` and owner identity without rejecting `DeletionPending`/`Deleted`) and returns strictly safe status metadata (`profile_id`, `version`, `state`, `privacy_epoch`, `correction_id`, `correction_status`, `watermark_id`, `watermark_state`, `remaining_consumers`) with zero personal fields (`display_name`/`bio`/`context_ids`).
  - `dev22_functional.rs` C03 & C08 assert `"DELETION_PENDING"` immediately after `delete_global_profile`, `"DELETION_PENDING"` + `remaining_consumers: ["RESTORE"]` after 4 cleanup lanes, atomic promotion to `"DELETED"` + `"CONFIRMED"` + `[]` after the 5th `RESTORE` ACK, continuous `read_global_profile` denial, zero leaked fields, and preserved `tenant_a` operational membership.

### (c) `B22-02` Completeness (Authoritative Multi-Target Restore Barrier)
- **PASS.**
  - `restore.rs:131-198,420-476`: `restore_from_snapshot` captures pre-replay snapshot state (`snap_watermarks`, `snap_submissions`, `snap_profiles`, `snap_purged`), computes `target_diverged_or_incomplete` per distinct latest external `(scope, target_kind, target_id)`, seals a fresh `next_restore_gen` watermark per mandatory target via `quorum::seal_watermark_manifest`, persists `RestoreTargetRequirement` entries into `privacy.restore_barrier.required_restore_targets`, keeps `RestoreLocked` (`ready_acknowledged = false`), saves `ext`, and emits `required_restore_targets` in the summary JSON.
  - Complete watermark trace of `dev22_functional.rs` at `capture_snapshot("snap-dev22-1")` (line 2221):
    - Pre-snapshot watermarks in C03 (`purge_tenant_subject` 2 watermarks + slot 1 `delete_global_profile`), C04 (`correct_submission`), C07/C08 (`delete_submission`), and C08 (slot 2 `delete_global_profile`) all complete 5-lane quorum BEFORE `capture_snapshot`, so `target_diverged_or_incomplete` evaluates `false` for every pre-snapshot watermark.
    - Post-snapshot watermarks in C09 are strictly Target 1 (`sub_del_after_id`, confirmed at gen 1, absent from snapshot) and Target 2 (`prof_del_after_id`, `DELETION_PENDING` with 0 lanes, absent from snapshot), both evaluating `true`.
    - Therefore `required_restore_targets.len() == 2` holds deterministically (`req_wm_1` for `sub_del_after_id`, `req_wm_2` for `prof_del_after_id`).
  - `restore.rs:549-708`: `attempt_restore_reopen` rejects empty `required_restore_targets` (`QuorumIncomplete`), rejects stale (`StaleGeneration`) or arbitrary non-required (`Forbidden`) `watermark_id` hints, and requires EVERY mandatory target in `required_restore_targets` to pass full 5-lane quorum + exact current-generation `RESTORE` ACK before promoting `Normal` (`ready_acknowledged = true`).
  - `dev22_functional.rs` C09 verifies: (1) stale `old_gen_wm_id` denied; (2) arbitrary 5-lane `sub_live` `CORRECT` watermark denied (with and without hint), while leaving `sub_live` readable post-reopen; (3) 5-lane Target 1 + 4-lane Target 2 denied (both with `req_wm_1` hint and without hint, barrier remains locked, `sub_live` remains denied); (4) 5th `RESTORE` ACK on `req_wm_2` atomically promotes `prof_del_after_snap` to `Deleted` and unlocks `attempt_restore_reopen` (`verified_target_count == 2`, `status == "NORMAL"`); (5) post-reopen `read_global_profile_deletion_status` finds `req_wm_2` via `ext.watermarks.iter().rev()` (`job == None` because snapshot predated `s0_prof_del`) and confirms `state == "DELETED"`, `watermark_state == "CONFIRMED"`, `remaining_consumers == []`, while `read_global_profile` remains denied.

### (d) Runner & Secret Hygiene
- **PASS.** `docs/development/DEV-22/run_functional.py` is unchanged from the verified `dev22-functional-01` run. `crates/runtime/tests/dev22_functional.rs` emits strictly the 9 `DEV22_CRITERION_02=PASS`..`DEV22_CRITERION_10=PASS` markers via `println!` with zero private material, credentials, cookies, or tokens printed.

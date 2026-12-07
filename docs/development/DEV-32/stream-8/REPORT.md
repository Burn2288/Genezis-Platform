# DEV-32 Stream 8 (`s8`) Report — Migration Batch Executor (`executor.rs`)

- **Level:** `FUNCTIONAL_TEST` (`audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`)
- **Branch:** `s8-dev32`
- **Base Commit (Wave 1 Merge):** `c06b03136fa0e613e1f9e56352887b97b9fddc88`
- **Exclusive Owned Files Modified/Created:**
  1. `crates/runtime/src/core_ops/migration/executor.rs`
  2. `docs/development/DEV-32/stream-8/REPORT.md`

## Summary of Implementation

Implemented `handle_migration_step` (`CR-06.migration.step.v1`) in `crates/runtime/src/core_ops/migration/executor.rs`, preserving the exact Wave 1 public signature and removing `#![allow(dead_code, unused_variables)]`:

1. **Validation, AuthZ & Idempotency:**
   - Rejects `BOOTSTRAP_RESTRICTED` sessions (`403`), enforces strict `#[serde(deny_unknown_fields)]`, validates opaque IDs, `expected_version >= 1`, `batch_size` (`1..=100`, default `2`), `advance_phase` (`Option<MigrationPhase>`), `simulate_outcome` (`"UNKNOWN"` | `"CONFIRMED"` | `"FAILED"`, default `"UNKNOWN"`), and `security_references`.
   - Enforces tenant visibility (`404` on foreign tenants) and explicit role-free `MigrationCapability::MigrationManage` (`403` on read-only roles) via `authz::require_migration_capability`.
   - Enforces pre-mutation idempotency (`check_idempotency` / `store_idempotency`), CAS `expected_version == plan.version` (`409 VERSION_CONFLICT`), `plan.state == MigrationPlanState::Running` (`409 INVALID_STATE` on `Paused`/`Draft`/`Completed`/`Cancelled`/`Expired`), and `409 ENFORCEMENT_NOT_AUTHORIZED` whenever `Enforcing` is requested or active while `!plan.enforcement_authorized`.

2. **Deterministic Cursor Advancement & Linked `EntryOperationRecord` Creation:**
   - Queries `migration.cohorts_for_plan(&plan.migration_id)` sorted deterministically by `(snapshot_ordinal, cohort_id)`, selecting up to `batch_size` `Pending` items with `snapshot_ordinal > plan.last_committed_ordinal` (plus defense-in-depth exclusion of any `CandidateVerification::UnverifiedUnknown` subject).
   - Enforces zero duplicate operations per cohort item (`if cohort.operation_id.is_some()` skips operation creation).
   - Maps `simulate_outcome` strictly without fabricating confirmed presence:
     - `"CONFIRMED"` -> `CohortItemState::Confirmed`, `external_observation = "PRESENT"`, `EntryOperationState::Confirmed`, `ObservationPresence::Present`.
     - `"FAILED"` -> `CohortItemState::Failed`, `external_observation = "ABSENT"`, `EntryOperationState::Failed`, `ObservationPresence::Absent`.
     - `"UNKNOWN"` (default) -> `CohortItemState::Unknown`, `external_observation = "UNKNOWN"`, `EntryOperationState::Unknown`, `ObservationPresence::Unknown` (`reason_code = "EXTERNAL_OUTCOME_UNKNOWN"`).
   - Writes durable `EntryOperationRecord` (`CR-06.migration.notice` or `CR-06.migration.enforce`, `intent_id = plan.migration_id`, `cause_root_id = Some(cohort.cohort_id)`, readable via `CR-10.operation.read.v1`) and `EntryAuditEvent`, advances `plan.last_committed_ordinal` monotonically, updates `completed_count`/`pending_count`/`failed_count`/`unknown_operations_count`, advances `plan.progress_watermark` as a decimal integer string (`>= 1`), increments `plan.version`, transitions `Grace -> ReadyForReview` when `pending_count == 0 && !enforcement_authorized`, persists a `MigrationCheckpointRecord`, and records commit receipt + audit event.

3. **Inline Unit Tests Added (`executor::tests`):**
   - `cursor_advances_monotonically_across_pause_resume_with_zero_duplicate_ops_and_unknown_preserved`
   - `enforcing_blocked_without_authorization_and_authz_cas_enforced`

## Verification

- Static verification in local Windows worktree (`cargo`/`rustc` not installed locally; full compilation and test execution run in Wave 3B / Linux CI):
  - Strictly owned files only (`executor.rs`, `stream-8/REPORT.md`).
  - LF-only (`0` CR), `0` tabs.
  - Rust 1.85.0 (edition 2024) checks: `0` let-chains, `0` `let gen` identifiers, `0` ambient clocks (`Utc::now()`/`Local::now()`/`SystemTime::now()`), `0` `#![allow(dead_code, unused_variables)]`, balanced delimiters, exact public export `pub fn handle_migration_step(` present.

## CI Fix Update (`dev32-functional-02` prep)

- **Base Commit:** `d12e2d7877b3fe3e6ecdb024ed82c6f42e4e53df`
- Updated `StepOutcomeMode::Unknown` in `crates/runtime/src/core_ops/migration/executor.rs` to record `EntryOperationState::Unknown` (instead of `EntryOperationState::Queued`) so `CR-10.operation.read.v1` returns `"UNKNOWN"` and aligns with `unknown_operations_count` / `CR-06.migration.finish.v1` honest `UNKNOWN` preservation.
- Updated both inline unit test assertions in `executor::tests` to assert `EntryOperationState::Unknown`.
- Re-verified LF-only (`0` CR), `0` tabs, balanced delimiters, and Rust 1.85.0 (edition 2024) hygiene.

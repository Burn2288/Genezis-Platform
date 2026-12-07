# DEV-29 Stream 8 Report — Unified Operations, Reconciliation, Cancellation & Entry Projection (`C07`)

## Scope & Ownership
- **Stream**: `s8`
- **Base commit**: `af8d382f010eeac31a42c2b74d6f46954a378237` (DEV-29 Wave 1 merged)
- **Branch**: `s8-dev29`
- **Exclusive owned files (per `docs/development/DEV-29/OWNERSHIP.md`)**:
  1. `crates/runtime/src/core_ops/entry/operations.rs`
  2. `docs/development/DEV-29/stream-8/REPORT.md`
- **Untouched files**: zero edits to `entry/mod.rs`, `entry/model.rs`, `management_ops.rs`, `Cargo.*`, `vendor/*`, or frozen `docs/d2/v2`. All 6 exact `pub fn` signatures expected by `entry/mod.rs` are preserved.

## Implemented Handlers (`crates/runtime/src/core_ops/entry/operations.rs`)

### 1. `handle_operation_list_unified` (`CR-10.operation.list.v1`)
- Enforces `BOOTSTRAP_RESTRICTED` rejection, tenant scope validation, optional `resource_id` filter, and capability check (`diagnostics.read` OR `operation.read` OR `entry.read`).
- Merges `ManagementOpsState::operations` (preserving DEV-26 `OperationLogRecord` wire fields) AND `EntryControlState::operations` (emitting DEV-26/DEV-29 compatible fields including `version`, `telegram_observation`, `local_decision_ref`, `binding_epoch`, `dispatched`, `summary`), deduplicated by `operation_id` and sorted newest-first `(created_at_secs DESC, operation_id DESC)`.
- Supports `page: { limit (1..=100), cursor }` pagination and returns `{ operation_ids, operations, next_cursor }`.

### 2. `handle_operation_read_unified` (`CR-10.operation.read.v1`)
- Looks up `operation_id` in `EntryControlState::operations` first, enforcing tenant/resource isolation and broad read (`diagnostics.read` / `operation.read`) OR actor-owned `operation.self`.
- Returns strictly Frozen D2 `CR-10.operation.read.v1.schema.json`-compliant `{ operation_id, state, reason_code, observed_at }` (`additionalProperties: false`, UTC `Z` timestamp, `reason_code <= 64` chars).
- Falls back cleanly to DEV-26 `management_ops::handle_operation_read` when the `operation_id` lives in `ManagementOpsState::operations`.

### 3. `handle_testing_operation_outcome_report` (`POST /v2/testing/entry-event`, `OPERATION_OUTCOME_REPORT`)
- Validates `operation_id`, `operation_state` (`CONFIRMED | FAILED | UNKNOWN | EXPIRED`), optional `telegram_observation` (`PRESENT | ABSENT | UNKNOWN`), and optional `reason_code`.
- Updates `EntryOperationRecord` (`state`, `observed_at_secs`, `updated_at_secs`, `version += 1`, `dispatched_at_secs`, `telegram_observation`, `reason_code`).
- Syncs linked `EntryEpisodeRecord.telegram_observation` when observation is provided.
- On `UNKNOWN`, marks matching `ReminderSuppressionRecord.preserved_on_unknown = true` and emits `auto_retry_scheduled: false` (never blind-retries or rolls back suppression gates).

### 4. `handle_operation_reconcile` (`CR-10.operation.reconcile.v1`)
- Requires `EntryCapability::OperationManage`, tenant/resource isolation, CAS `expected_version`, and idempotency ledger check before mutation.
- Permits reconciliation only from `UNKNOWN` or `RUNNING` (rejects other states with `409 INVALID_STATE`).
- Resolves verified observation from optional `input.telegram_observation` or linked `EntryEpisodeRecord` / operation observation:
  - `PRESENT` -> `CONFIRMED` (`RECONCILED_PRESENT`)
  - `ABSENT` -> `FAILED` (`RECONCILED_ABSENT`)
  - `UNKNOWN` -> stays `UNKNOWN` (`RECONCILED_STILL_UNKNOWN`)
- Increments `version`, records idempotency, commit receipt, audit event, and domain event, and returns exact Frozen D2 `{ operation_id, state, reason_code, observed_at }`.

### 5. `handle_operation_cancel` (`CR-10.operation.cancel.v1`)
- Strict Frozen D2 request schema, `EntryCapability::OperationManage`, CAS `expected_version`, and idempotency ledger check.
- Proven-unsent `QUEUED` (`dispatched_at_secs.is_none()`): transitions `-> CANCELLED` (`CANCELLED_UNSENT`, `version >= 2`) and cancels any linked `SCHEDULED` reminder (`OPERATION_CANCELLED`).
- Already dispatched (`RUNNING`, `UNKNOWN`, or `QUEUED` with `dispatched_at_secs.is_some()`): refuses fake cancellation, transitions `-> UNKNOWN` (`DISPATCHED_CANNOT_PROVE_UNSENT`, `version >= 2`).
- Terminal states (`CONFIRMED`, `FAILED`, `EXPIRED`, `CANCELLED`, `SUPERSEDED`): returns `409 INVALID_STATE` (`OPERATION_TERMINAL_CANNOT_CANCEL`).
- Returns exact Frozen D2 `{ operation_id, state, reason_code, observed_at, version }`.

### 6. `handle_entry_projection` (`CR-04.entry.projection.v1`)
- Strictly read-only unified snapshot separating:
  - `policy`: active `EntryPolicyRecord`
  - `resource`: `ResourceEntryMeta`
  - `local_decision` (+ `recent_episodes`): latest/requested `EntryEpisodeRecord` with submission state enrichment
  - `guard_query`: latest `GuardQueryRecord`
  - `telegram_observation`: `{ member_presence, channel_read_observed, discussion_member_observed, observed_at }`
  - `restrictions`: subject-filtered (`SELF`) or resource-scoped (`ADMIN`) `ModerationRestrictionRecord` list preserving `cause` (`ONBOARDING` vs `MANUAL`/`SPAM`/`ABUSE`)
  - `reminders`: `{ items, active_reminders, suppression_gate }`
  - `operations`: scoped `EntryOperationRecord` items (`operation_id`, `version`, `state`, `command_id`, `intent_id`, `binding_epoch`, `telegram_observation`, `reason_code`, `observed_at`, `summary`, `dispatched`)
  - `permitted_actions`: explicit role-free capability list
  - `metadata`: `{ TELEGRAM_LIVE_GUI_NOT_RUN: true, external_effects_enabled: false, tenant_id, resource_id, community_id, as_of }`
- Enforces `SELF` vs `ADMIN` view boundaries (`403 FORBIDDEN` on unauthorized admin view or cross-subject self read) and tenant isolation.

## Unit Tests (`operations::tests`)
Added 5 comprehensive tests covering:
1. `operation_list_merges_mgmt_and_entry_newest_first_with_tenant_isolation`
2. `operation_read_returns_closed_schema_for_entry_and_enforces_self_ownership`
3. `outcome_report_and_reconcile_transition_unknown_without_blind_retry`
4. `operation_cancel_distinguishes_unsent_queued_vs_dispatched_and_terminal`
5. `entry_projection_separates_decision_operations_and_observation_with_self_isolation`

## Static Verification
- **Formatting**: LF-only (`0` CR bytes) and `0` tabs across both owned files.
- **Rust 1.85.0 checks**: `0` let-chains (`if let ... &&`), `0` ambient clock calls (`Utc::now` / `Local::now`), `0` `#![allow(dead_code|unused_*)]` suppressions, balanced delimiters, all 6 `pub fn` signatures verified against `entry/mod.rs`, all borrow/move usages audited across `json!` macros.
- **Toolchain note**: `cargo`/`rustc` are not installed in this local worker worktree; full compilation and test execution run in Wave 3/CI (`S9`/`S10`).

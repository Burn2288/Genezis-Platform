# DEV-32 Stream 5 Report (`FC-ENTRY-MIGRATION` Lifecycle State Machine)

- **Stream:** `s5` (Independent Engineering Stream — zero subagents, zero nested AI delegation)
- **Stage / Level:** `FUNCTIONAL_TEST` (`audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`)
- **Branch:** `s5-dev32`
- **Base Commit:** `c06b03136fa0e613e1f9e56352887b97b9fddc88` (tree `916a85292956224a56bb97985a2dd8cf703cd0eb`)
- **Normative References:** `docs/d2/v2/schemas/CR-06.migration.{start,pause,resume,cancel,finish}.v1.schema.json`, `docs/development/DEV-32/{API_SEAMS.md, WORK.md}`

## 1. Exclusive Owned Files Delivered

1. `crates/runtime/src/core_ops/migration/lifecycle.rs`
2. `docs/development/DEV-32/stream-5/REPORT.md`

No other files (`migration/mod.rs`, `migration/model.rs`, `migration/authz.rs`, `entry/model.rs`, protected paths, `Cargo.*`, `docs/d2/v2/**`) were modified. All 5 public handler signatures (`handle_migration_start`, `handle_migration_pause`, `handle_migration_resume`, `handle_migration_cancel`, `handle_migration_finish`) preserved verbatim.

## 2. Implemented Capabilities & Invariants

All 5 lifecycle handlers enforce:
- `ensure_not_bootstrap(ctx)?`, strict `#[serde(deny_unknown_fields)]` Frozen D2 schema deserialization, `scope.kind == "TENANT"` + `scope.require_tenant_scope()`, fail-closed role-free `authz::require_migration_capability(..., MigrationCapability::MigrationManage, ctx.now_secs)?` (`403` for read-only Moderator / Member / Applicant, `404` for foreign tenant `proj-beta`).
- Pre-mutation idempotency (`check_idempotency` / `store_idempotency`) and CAS `expected_version >= 1` (`409 VERSION_CONFLICT` with zero mutation).
- Pre-consumption state, grace, and `preview_token` verification BEFORE single-use Step-Up proof consumption (`verify_and_consume_migration_step_up`), returning `403 STEP_UP_REQUIRED` when proof is absent and `409 INVALID_STATE` (`STEP_UP_PROOF_ALREADY_CONSUMED`) on replay without burning proofs/previews on rejected calls.
- Durable `record_commit_receipt` + `push_audit_event` on every committed state transition.

Command-specific transitions & exact Frozen D2 results (`additionalProperties: false`):
1. **`handle_migration_start` (`CR-06.migration.start.v1`)**
   - `ACTIVATE`: `Draft -> Running` (`phase = Grace`, `version += 1`, `enforcement_authorized = false`, `enforcement_receipt_id = null`) with single-use `ACTIVATE` `preview_token`.
   - `AUTHORIZE_ENFORCEMENT`: `Running` with `last_committed_ordinal >= 1` (else `409 GRACE_NOT_COMPLETE`) and single-use `AUTHORIZE_ENFORCEMENT` `preview_token` -> `phase = Enforcing`, `enforcement_authorized = true`, `enforcement_receipt_id = Some(fresh_id("enfrc"))`, `version += 1`, plus durable `EntryOperationRecord` in `entry.operations` readable via `CR-10.operation.read.v1`.
2. **`handle_migration_pause` (`CR-06.migration.pause.v1`)**
   - `Running -> Paused` (`version += 1`), strictly preserving `last_committed_ordinal`, `phase`, enforcement fields, and all cohort items. Double pause fails closed with `409 INVALID_STATE`.
3. **`handle_migration_resume` (`CR-06.migration.resume.v1`)**
   - `Paused -> Running` (`version += 1`) requiring fresh single-use `RESUME` `preview_token`, strictly preserving `last_committed_ordinal` and all prior cohort `operation_id`s.
4. **`handle_migration_cancel` (`CR-06.migration.cancel.v1`)**
   - `{Draft, Running, Paused} -> Cancelled` (`version += 1`, non-empty `reason_code`), transitioning strictly only unprocessed `Pending` cohort items to `Cancelled` while leaving `Confirmed` and `Unknown` items untouched.
5. **`handle_migration_finish` (`CR-06.migration.finish.v1`)**
   - `{Running, Paused} -> Completed` (`version += 1`, `finish_reason = Some(reason_code)`). Strictly NEVER modifies, masks, or hides `UNKNOWN` cohort items or operations.

## 3. Unit Tests & Static Verification

6 unit tests added in `crates/runtime/src/core_ops/migration/lifecycle.rs` (`#[cfg(test)] mod tests`):
- `full_lifecycle_activate_pause_resume_enforce_and_finish_preserves_unknown_operations`
- `authorize_enforcement_before_grace_progress_returns_409_grace_not_complete`
- `cas_conflict_missing_step_up_and_step_up_replay_are_rejected`
- `preview_token_expired_and_wrong_purpose_are_rejected`
- `cancel_cancels_only_pending_cohorts_and_preserves_confirmed_and_unknown`
- `rbac_moderator_403_foreign_404_and_idempotency_replay_vs_conflict`

Local host lacks `cargo`; full build and test execution run in isolated Linux (`ubuntu-24.04`) CI. Local static verification passed: LF-only (`0` CR), `0` tabs, trailing LF, `0` Rust 1.88 let-chains, `0` `let gen`, `0` ambient clock calls, balanced delimiters, exact 5 public signatures & struct field alignment, and `0` unused imports.

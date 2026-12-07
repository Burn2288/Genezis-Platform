# DEV-32 Authoritative API Seams & Frozen D2 Contracts

All 9 contracts execute via `POST /v2/contracts/{child_id}` inside a single PostgreSQL `MfaStore` UOW. All 6 Step-Up contracts must be added to `management_ops::is_supported_assurance_command`. Mutating requests enforce CSRF, Origin checks, `BOOTSTRAP_RESTRICTED -> 403`, `idempotency_key`, and `expected_version >= 1`.

## 1. Frozen D2 Contracts (7)
1. `CR-06.migration.plan.v1` (`migration.manage`, discriminated `PREVIEW` / `COMMIT`):
   - `PREVIEW` input: `{ intent: "PREVIEW", resource_id, subject_selectors: string[], notice_at, deadline_at }` -> `{ intent: "PREVIEW", preview_token, valid_until, eligibility_watermark, coverage_state ("PARTIAL"|"UNKNOWN"), eligible_count, excluded_count, unverified_count, unknown_count, binding_epoch, entry_policy_revision }`.
   - `COMMIT` input: `{ intent: "COMMIT", resource_id, subject_selectors: string[], notice_at, deadline_at, preview_token, instruction: { ru, en } }` (+ Step-Up) -> `{ intent: "COMMIT", migration_id, version: 1, state: "DRAFT", cohort_snapshot_id, known_count, unknown_count }`.
2. `CR-06.migration.start.v1` (`migration.manage`, Step-Up, `expected_version >= 1`):
   - Input: `{ intent: "ACTIVATE"|"AUTHORIZE_ENFORCEMENT", migration_id, preview_token }` -> `{ migration_id, version, state: "RUNNING", enforcement_authorized, enforcement_receipt_id }`.
3. `CR-06.migration.pause.v1` (`migration.manage`, Step-Up, `expected_version >= 1`):
   - Input: `{ migration_id }` -> `{ migration_id, version, state: "PAUSED" }`.
4. `CR-06.migration.resume.v1` (`migration.manage`, Step-Up, `expected_version >= 1`):
   - Input: `{ migration_id, preview_token }` -> `{ migration_id, version, state: "RUNNING", enforcement_authorized, enforcement_receipt_id }`.
5. `CR-06.migration.cancel.v1` (`migration.manage`, Step-Up, `expected_version >= 1`):
   - Input: `{ migration_id, reason_code }` -> `{ migration_id, version, state: "CANCELLED" }`.
6. `CR-06.migration.finish.v1` (`migration.manage`, Step-Up, `expected_version >= 1`):
   - Input: `{ migration_id, reason_code }` -> `{ migration_id, version, state: "COMPLETED" }`.
   - Invariant: MUST NEVER mutate or hide `UNKNOWN` individual operations / cohort items.
7. `CR-06.migration.read.v1` (`migration.read`, session):
   - Input: `{ migration_id, page?, preview_for?: "ACTIVATE"|"AUTHORIZE_ENFORCEMENT"|"RESUME" }`.
   - Result (exact 23 Frozen D2 keys): `migration_id, version, state, coverage_kind, known_count, unknown_count, notice_at, grace_until, completed_count, pending_count, failed_count, last_committed_ordinal, items ([{ cohort_id, state, operation_id }]), next_cursor, resource_id, phase, coverage_state, observed_as_of, deadline_at, progress_watermark, enforcement_authorized, next_actions, preview`.

## 2. Functional Testbed Helpers (2)
8. `CR-06.migration.projection.v1` (`migration.read`, session):
   - Input: `{ community_id?, migration_id?, resource_id? }` -> `{ tenant_id, community_id, resources, candidates, plans, active_plan, cohort_items, permitted_actions }`.
9. `CR-06.migration.step.v1` (`migration.manage`, session mutation, `idempotency_key`, `expected_version >= 1`):
   - Input: `{ migration_id, batch_size?, advance_phase?, simulate_outcome?: "UNKNOWN"|"CONFIRMED"|"FAILED" }` -> `{ migration_id, version, phase, last_committed_ordinal, processed_cohort_ids, created_operation_ids, completed_count, pending_count, failed_count, unknown_operations_count }`.

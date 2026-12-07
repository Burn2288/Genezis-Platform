# DEV-32 Stream 2 (`S2`) Report — `CR-06.migration.plan.v1` Planner (`PREVIEW` + `COMMIT`)

- **Stream:** `s2` (`Genezis_Platform_Stream 2`, `РОЙ V3.0 — ROOT + S1–S10`, executed personally without subagents or extra AI sessions)
- **Active Level:** `FUNCTIONAL_TEST` (`production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`)
- **Branch:** `s2-dev32`
- **Base Commit (Wave 1 Merge):** `c06b03136fa0e613e1f9e56352887b97b9fddc88` (tree `916a85292956224a56bb97985a2dd8cf703cd0eb`)

## Exclusive Owned Files Modified / Added

1. `crates/runtime/src/core_ops/migration/planner.rs` — Full implementation of `handle_migration_plan` (`CR-06.migration.plan.v1`) replacing the Wave 1 stub, preserving the exact 7-argument public signature, plus inline `#[cfg(test)] mod tests`.
2. `docs/development/DEV-32/stream-2/REPORT.md` — This stream delivery report.

Zero files outside `S2` exclusive ownership were created or modified.

## Implemented Behavior & Invariants

- **Frozen D2 Schema Conformance (`docs/d2/v2/schemas/CR-06.migration.plan.v1.schema.json`):**
  - Strict `#[serde(deny_unknown_fields)]` deserialization for envelope, `PREVIEW` input, and `COMMIT` input (`instruction: { ru, en }`).
  - `scope.kind == "TENANT"` and `scope.tenant_id` enforced; `scope.resource_id` (if supplied) must match `input.resource_id`.
  - `PREVIEW` strictly rejects `idempotency_key`, `expected_version`, and `security_references` per schema `allOf` (`400 INVALID_REQUEST`) and returns the exact closed 11-field `PREVIEW` result (`intent`, `preview_token`, `valid_until`, `eligibility_watermark`, `coverage_state`, `eligible_count`, `excluded_count`, `unverified_count`, `unknown_count`, `binding_epoch`, `entry_policy_revision`).
  - `COMMIT` strictly requires `idempotency_key` and `expected_version >= 1`, validates trimmed `instruction.ru` / `instruction.en` (`1..=2048` scalars, no forbidden control chars or `<`/`>`), and returns the exact closed 7-field `COMMIT` result (`intent`, `migration_id`, `version: 1`, `state: "DRAFT"`, `cohort_snapshot_id`, `known_count`, `unknown_count`).
- **Role-Free Authz & Cross-Tenant Isolation:**
  - Rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`) and blank subjects (`401 UNAUTHENTICATED`).
  - Enforces `authz::require_migration_capability(authority, migration, tenant_id, ctx.subject_id, MigrationCapability::MigrationManage, ctx.now_secs)?` (`mod` with `MigrationRead` only -> `403 FORBIDDEN`; foreign tenant `proj-beta` probing `proj-alpha` -> `404 NOT_FOUND`).
  - Cross-tenant resource probes (`res-beta-1` under `proj-alpha`) fail closed with `404 NOT_FOUND`.
- **Honest Coverage & Strict Unverified/Exempt Exclusion:**
  - Classifies each unique `subject_selectors` entry (`1..=100`) against `migration.candidates` for `(tenant_id, resource_id)`:
    - `CandidateVerification::VerifiedEligible` -> `eligible_count += 1` (eligible for cohort materialization).
    - `CandidateVerification::ExcludedOrExempt` -> `excluded_count += 1` (never materialized into `migration.cohorts`).
    - `CandidateVerification::UnverifiedUnknown` or unknown selector -> `unverified_count += 1`, `unknown_count = Some(unverified_count)` (never materialized into `migration.cohorts`).
  - Reports honest `coverage_state`: `"UNKNOWN"` when `eligible_count == 0 && unverified_count > 0`, otherwise `"PARTIAL"`.
  - Computes deterministic 64-hex-char SHA-256 `eligibility_watermark` over tenant, resource, ordered selectors, resolved eligible candidate observations, counts, coverage state, `notice_at`/`deadline_at` (`notice_at < deadline_at`), `binding_epoch`, and `entry_policy_revision`.
  - `PREVIEW` persists `MigrationPreviewRecord` (`purpose: "PREVIEW"`, `valid_until_secs = ctx.now_secs + 600`, `consumed: false`) and returns `MigrationOutcome::mutated` so PostgreSQL commits the token for subsequent `COMMIT`.
- **Step-Up Proof Consumption, Idempotency, CAS, Cohort & Checkpoint Materialization (`COMMIT`):**
  - Pre-mutation idempotency via `check_idempotency` / `store_idempotency` (`read_only` replay on matching hash without re-consuming Step-Up; `409 IDEMPOTENCY_CONFLICT` on payload drift).
  - Validates CAS `expected_version` (`409 VERSION_CONFLICT`), `preview_token` existence/tenant/purpose/resource/unconsumed/expiry/watermark (`409 PREVIEW_REQUIRED` / `PREVIEW_EXPIRED` / `PREVIEW_MISMATCH`), and `eligible_count >= 1` (`409 INVALID_STATE`) strictly **before** consuming the Step-Up proof.
  - Enforces single-use Step-Up proof via `verify_and_consume_migration_step_up(..., "CR-06.migration.plan.v1", Some(&input.resource_id), false)?` (missing `proof_id` -> `403 STEP_UP_REQUIRED`; reused proof -> `409 INVALID_STATE` / `STEP_UP_PROOF_ALREADY_CONSUMED`).
  - Atomically marks preview `consumed = true`, inserts `MigrationPlanRecord` (`state: Draft`, `version: 1`, `last_committed_ordinal: 0`, `coverage_kind: "OBSERVED_SUBSET"`, `progress_watermark: "1"`), inserts `MigrationCohortRecord` strictly for `VerifiedEligible` subjects (`snapshot_ordinal = 1..=known_count`, `state: Pending`, `external_observation: "UNKNOWN"`), inserts initial `MigrationCheckpointRecord` (`job_kind: "PLAN_COMMIT"`), and records `record_commit_receipt` + `push_audit_event`.

## Inline Unit Tests Added (`crates/runtime/src/core_ops/migration/planner.rs`)

1. `preview_and_commit_enforce_step_up_replay_and_exclude_unverified_and_exempt` — End-to-end `PREVIEW` -> missing Step-Up `403 STEP_UP_REQUIRED` -> valid `COMMIT` with Step-Up -> verifies `DRAFT` plan, `known_count=2`, `unknown_count=1`, strict exclusion of `subj-dev32-unverified` and `subj-dev32-exempt` from `migration.cohorts`, checkpoint at ordinal `0`, idempotent replay (`mutated=false`), and consumed Step-Up replay rejection (`409 STEP_UP_PROOF_ALREADY_CONSUMED`).
2. `preview_only_unverified_reports_unknown_and_blocks_commit_and_drift_and_expiry` — Verifies `coverage_state="UNKNOWN"` when only unverified candidate selected, `409 INVALID_STATE` on zero-eligible commit without consuming Step-Up proof, `409 PREVIEW_MISMATCH` on selector drift, and `409 PREVIEW_EXPIRED` after TTL.
3. `enforces_tenant_isolation_404_and_role_free_capability_403` — Verifies `mod` (`MigrationRead` only) -> `403 FORBIDDEN`, foreign `proj-beta` -> `404 NOT_FOUND`, cross-tenant resource probe -> `404 NOT_FOUND`, and `PREVIEW` forbidding `idempotency_key` -> `400 INVALID_REQUEST`.

## Verification Note

- Local Windows host has no `cargo` toolchain installed; full compilation and test execution run in Linux CI (`ubuntu-24.04`, `cargo +1.85.0 test --locked`).
- Static hygiene verification performed locally via Python audit on both owned files: LF-only (`0` CR), `0` tabs, balanced delimiters, zero ambient wall-clock calls, zero Rust 1.85 let-chains, zero Rust 2024 reserved `gen` identifiers, exact 7-argument `handle_migration_plan` signature preserved, and exact 2-file diff scope verified against `c06b03136fa0e613e1f9e56352887b97b9fddc88`.

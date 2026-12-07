# DEV-32 Stream 1 (S1) Wave 1 Delivery Report

- **Stream:** `s1` (`Genezis_Platform_Stream 1` — Core Runtime, Migration State Model, Transport Routing & Wave 2 Seams)
- **DEV / Stage:** `DEV-32` (`START_DEV_32_AUTHORIZED`, `FUNCTIONAL_TEST`, Roadmap Task №27 — Existing Member Migration `FC-ENTRY-MIGRATION`)
- **Branch:** `s1-dev32`
- **Base Commit:** `17340df3e58e992d0dc54f4a9eceb27ecf2d3951` (tree `7601d61fd1ac5a5730de6d6e8e94c691cd4a4449`)
- **Governance:** `FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`

## 1. Scope Delivered (13 Exclusive S1 Wave 1 Files)

### New Core Migration Module & Wave 2 Seam Stubs (`crates/runtime/src/core_ops/migration/`)
1. `crates/runtime/src/core_ops/migration/model.rs`
   - `MigrationError` covering all Frozen D2 closed error codes (`400 INVALID_REQUEST`, `401 UNAUTHENTICATED`, `403 FORBIDDEN`/`STEP_UP_REQUIRED`/`STEP_UP_EXPIRED`, `404 NOT_FOUND`, `409 VERSION_CONFLICT`/`IDEMPOTENCY_CONFLICT`/`INVALID_STATE`/`PREVIEW_REQUIRED`/`PREVIEW_EXPIRED`/`PREVIEW_MISMATCH`/`GRACE_NOT_COMPLETE`/`ENFORCEMENT_NOT_AUTHORIZED`, `422 CHALLENGE_EXPIRED`, `503 TEMPORARILY_UNAVAILABLE`).
   - Authoritative persisted aggregate `MigrationState` (`MfaState::migration`) with deterministic `BTreeMap` collections: `candidates`, `previews`, `plans`, `cohorts`, `checkpoints`, `capabilities`, `idempotency`, `commit_receipts`, `audit_events`, `next_seq: u64`.
   - Domain enums: `MigrationCapability` (`MigrationManage`, `MigrationRead`), `MigrationPlanState` (`Draft`, `Running`, `Paused`, `Completed`, `Cancelled`, `Expired`), `MigrationPhase` (`Scheduled`, `Grace`, `ReadyForReview`, `Enforcing`), `CohortItemState` (`Pending`, `Queued`, `Confirmed`, `Failed`, `Unknown`, `Skipped`, `Cancelled`), `CandidateVerification` (`VerifiedEligible`, `ExcludedOrExempt`, `UnverifiedUnknown`).
   - Full `MigrationPlanRecord`, `MigrationCohortRecord`, `MigrationCandidateRecord`, `MigrationPreviewRecord`, and `MigrationCheckpointRecord` records matching `API_SEAMS.md` and Frozen D2 entity schemas.
   - Idempotent `seed_dev32_fixtures(&mut MigrationState, now_secs)`:
     - `proj-alpha` (`comm-alpha`, `res-alpha-1`): 4 `VerifiedEligible` (`subj-dev25-member`, `subj-dev32-mig-1`, `subj-dev32-mig-2`, `subj-dev32-mig-3`), 1 `ExcludedOrExempt` (`subj-dev32-exempt`), 1 `UnverifiedUnknown` (`subj-dev32-unverified`, strictly excluded from cohort jobs).
     - Role-free capabilities: `owner`/`owner_diag`/`admin` -> `[MigrationManage, MigrationRead]`; `mod` -> `[MigrationRead]` only; `member`/`applicant` -> NONE; `foreign_owner` -> `[MigrationManage, MigrationRead]` on `proj-beta` only (`subj-dev32-beta-1` isolated candidate).
   - Unit test verifying idempotency, candidate classification counts, and capability/tenant isolation.
2. `crates/runtime/src/core_ops/migration/mod.rs`
   - `MigrationContext<'a>`, `MigrationWireScope`, `MigrationSecurityReferencesInput`, `MigrationOutcome`, `MigrationError` re-export.
   - Shared helpers: `ensure_not_bootstrap`, `format_utc_rfc3339`, `parse_utc_rfc3339`, `sha256_payload_hex`, `fresh_id`, `wrap_ok`, `check_idempotency`, `store_idempotency`, `record_commit_receipt`, `push_audit_event`, `verify_and_consume_migration_step_up` (reusing `management_ops::consume_step_up_proof_shared`).
   - Contract predicates `is_dev32_migration_contract` (all 9 contracts), `is_dev32_mutation_contract` (7 mutating contracts), `dev32_audit_operation_name`, and `dispatch_migration_contract`.
3. `crates/runtime/src/core_ops/migration/planner.rs` (**Wave 2 S2 seam**) — `handle_migration_plan`
4. `crates/runtime/src/core_ops/migration/reader.rs` (**Wave 2 S4 seam**) — `handle_migration_read` (`&mut MigrationState` to support `preview_for` minting), `handle_migration_projection`
5. `crates/runtime/src/core_ops/migration/lifecycle.rs` (**Wave 2 S5 seam**) — `handle_migration_start`, `handle_migration_pause`, `handle_migration_resume`, `handle_migration_cancel`, `handle_migration_finish`
6. `crates/runtime/src/core_ops/migration/authz.rs` (**Wave 2 S7 seam**) — `has_migration_capability`, `ensure_tenant_visible`, `require_migration_capability`, `permitted_actions_for_subject` (working defaults ready for Wave 2 peers)
7. `crates/runtime/src/core_ops/migration/executor.rs` (**Wave 2 S8 seam**) — `handle_migration_step`

### Modified Core Runtime & Transport Files
8. `crates/runtime/src/mfa/mod.rs` — added `#[serde(default)] pub(crate) migration: crate::core_ops::migration::model::MigrationState,` to `MfaState`.
9. `crates/runtime/src/core_ops/mod.rs` — registered `pub mod migration;`.
10. `crates/runtime/src/core_ops/management_ops.rs` — added ONLY the 6 Step-Up commands (`CR-06.migration.{plan,start,pause,resume,cancel,finish}.v1`) to `is_supported_assurance_command`.
11. `crates/runtime/src/core_ops/browser_session.rs` — wired `seed_dev32_fixtures`, `is_dev32_migration_contract`, `is_dev32_mutation_contract`, `handle_migration_contract`, updated `handle_home_read` to pass `Some(&locked.state.migration)`, and added Wave 1 unit test.
12. `crates/runtime/src/core_ops/home_projection.rs` — preserved all DEV-25..31 signatures verbatim, added `handle_home_read_with_all_domains_and_migration` projecting role-free `migration.read` and `migration.manage` into `permitted_actions`, plus unit tests.
13. `docs/development/DEV-32/stream-1/REPORT.md` — this report.

## 2. Verification & Toolchain Note

- **Local Host Toolchain:** This Windows host does not have `cargo` / `rustc` installed; authoritative compilation and test execution (`Rust 1.85.0`, edition `2024`) run on `ubuntu-24.04` GitHub Actions CI.
- **Static Checks Executed Locally (Python):**
  - Exact 13 S1-owned files in `git status --porcelain -uall` (`0` extra, `0` missing).
  - `0` CR (`\r`), `0` TAB characters across all 13 files.
  - `0` Rust 1.88+ let-chains (`if let ... &&` / `while let ... &&`), `0` reserved Rust 2024 `gen` identifiers, `0` ambient `chrono::Utc::now()` / `Local::now()`.
  - Balanced `()`, `{}`, `[]` delimiters verified via token-aware Rust scanner across all 12 Rust files.
  - Trait-bound and signature audit: verified `Default` enums, zero invalid `Eq` derives on structs holding `serde_json::Value` (`MigrationIdempotencyRecord`, `MigrationState`), and exact signature alignment across `migration/mod.rs` and all 5 Wave 2 stubs.
  - Protected paths untouched: `docs/d2/v2/**`, `Cargo.*`, `vendor/**`, `.github/**`, `scripts/ci/**`, `docs/development/DEV-01..31/**`, and `main`.

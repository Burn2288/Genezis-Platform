# DEV-32 Stream 9 Report — Functional & Chromium E2E Harness

- **Stream:** `s9` (QA / Functional & Chromium E2E)
- **Branch:** `s9-dev32`
- **Base Commit:** `b0851055bd987c2887c3a4cbd0ae9a52bfa368cd` (`WAVE3A_MERGE`)
- **Level:** `FUNCTIONAL_TEST` (`audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`)

## 1. Exclusive Owned Files Delivered

1. `crates/runtime/tests/dev32_functional.rs`
   - Exposes `dev32_entry_migration_functional_test` (`#[test] #[ignore]`, 64 MiB tokio worker stack).
   - Consumes all 14 `DEV32_*` runner environment variables from `docs/development/DEV-32/run_functional.py`.
   - Verifies blank `dev32_core` database, signs and verifies `apps/mini-app/dist` bundle (including fail-closed tamper exit `78`), installs static config + DEV-10/11 TLS `verify-full` PostgreSQL schemas, runs Core #1 (Phase 1 `C01`–`C06`), sends `SIGTERM`, inspects `dev11_mfa.state` (`payload::text`) directly for durable `migration.{plans,cohorts,checkpoints}` (`COMPLETED` with `enforcement_authorized=true`, `CANCELLED`, `PAUSED` at `last_committed_ordinal=1`, `0` unverified cohorts, `>= 4` `UNKNOWN` cohorts with `operation_id`s), starts Core #2 on a distinct loopback port (Phase 2 `C07`–`C10`), and asserts `DEV32_CRITERION_01..10=PASS`, `DEV32_MIGRATION_MATRIX_JSON`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, and 10 distinct PNG SHA-256 hashes.
2. `apps/mini-app/e2e/dev32_browser.mjs`
   - Pure Node 22.14.0 ESM headless Chromium CDP suite (zero npm dependencies, verbatim `mintDirectStepUpProof` matching `dev26_browser.mjs`).
   - Covers `FC-ENTRY-MIGRATION` across all 10 criteria (`C01`–`C10`) with 10 distinct validated PNG screenshots (`01_migration_workspace.png`..`10_english_migration.png`, exact `320px` width on `08_mobile_320px.png`, `1200x600` min on `09_desktop_migration.png`).
3. `docs/development/DEV-32/stream-9/REPORT.md`
   - This stream handoff report.

## 2. Criterion & Screenshot Coverage Matrix (`C01`–`C10`)

| Criterion | Functional Scope Verified | Screenshot |
|---|---|---|
| `DEV32_CRITERION_01=PASS` | Live `/app/migration` SPA + CSP + immutable vendor script, `mod`/`member` -> `403`, foreign `proj-beta` -> `404`, coverage summary `PARTIAL`/`UNKNOWN`, unverified & exempt toggles disabled | `01_migration_workspace.png` |
| `DEV32_CRITERION_02=PASS` | `CR-06.migration.plan.v1` `PREVIEW` (omitting `idempotency_key`/`expected_version`/`security_references`) + `COMMIT` (`403` missing Step-Up, UI Step-Up commit -> `DRAFT` 4 verified cohort items, Step-Up replay `409`) | `02_migration_plan_commit.png` |
| `DEV32_CRITERION_03=PASS` | `CR-06.migration.start.v1` `ACTIVATE` -> `RUNNING`, pre-grace `AUTHORIZE_ENFORCEMENT` -> `409 GRACE_NOT_COMPLETE`, pre-auth `ENFORCING` step -> `409 ENFORCEMENT_NOT_AUTHORIZED`, UI notice batch step (`UNKNOWN`, cursor `0 -> 2`) | `03_migration_running_notice.png` |
| `DEV32_CRITERION_04=PASS` | UI `PAUSE` (`RUNNING -> PAUSED`), CAS `409 VERSION_CONFLICT` on stale resume, UI `RESUME` (`PAUSED -> RUNNING` via fresh `RESUME` `preview_token` + Step-Up), exact cursor `2` & identical op IDs preserved | `04_migration_pause_resume.png` |
| `DEV32_CRITERION_05=PASS` | Post-grace UI `AUTHORIZE_ENFORCEMENT` (`enforcement_authorized=true`, receipt ID rendered) + `CR-10.operation.read.v1` confirming honest `UNKNOWN` state | `05_enforcement_authorized.png` |
| `DEV32_CRITERION_06=PASS` | Remaining batch stepped to cursor `4`, UI `FINISH` (`COMPLETED`) preserving all 4 `UNKNOWN` individual operations (`migration-unknown-preserved-notice`), terminal `409 INVALID_STATE`, Plan #2 `CANCEL` (`CANCELLED`), Plan #3 `PAUSED` at cursor `1` | `06_migration_finished_unknown_ops.png` |
| `DEV32_CRITERION_07=PASS` | Post-`SIGTERM` PG durability verified (`Plan #1` `COMPLETED` + 4 `UNKNOWN` ops, `Plan #2` `CANCELLED`, `Plan #3` `PAUSED` cursor `1`); UI resume & step (`1 -> 3`) with `0` duplicate ops and `0` unverified candidates | `07_post_restart_resume.png` |
| `DEV32_CRITERION_08=PASS` | Exact `320x640` mobile viewport zero horizontal overflow (`scrollWidth <= 320`) & `>= 44px` touch targets | `08_mobile_320px.png` |
| `DEV32_CRITERION_09=PASS` | `1280x800` desktop overview, keyboard `Tab` focus traversal, `migration-offline-banner` under offline emulation and clean online recovery | `09_desktop_migration.png` |
| `DEV32_CRITERION_10=PASS` | Pure English `/app/migration` via `lang-quick-toggle` (`0` Cyrillic, `0` raw i18n keys), clean runtime, `0` secret leaks, 10 distinct PNGs, `DEV32_MIGRATION_MATRIX_JSON` | `10_english_migration.png` |

## 3. Static Verification Summary

- Verified exclusive 3-file diff scope, LF-only (`0` CR), `0` tabs, Rust 1.85.0 / edition 2024 compliance (`0` let-chains, `0` `let gen`, `0` ambient wall-clock calls), all 14 `DEV32_*` env vars, all 10 PNG names, `0` `expected_version: 0` calls, all contract IDs verified in `crates/runtime/src/**`, all `data-testid`s verified in `apps/mini-app/src/**/*.tsx`, `DEV32_MIGRATION_MATRIX_JSON` validated directly against S10's `run_functional.py::validate_migration_matrix_line`, and `0` sensitive output patterns.

## 4. Surgical CI Fix — `dev32-functional-01` (`BROWSER_FAIL_C01_MIGRATION_WORKSPACE`)

- Updated `C01_MIGRATION_WORKSPACE` in `apps/mini-app/e2e/dev32_browser.mjs` to match `seed_dev32_fixtures` role-free capability grants: `member` (no `MigrationRead`/`MigrationManage`) asserts `403` on `CR-06.migration.projection.v1`, while `moderator` (read-only `MigrationRead`) asserts `200` on `CR-06.migration.projection.v1` with `!permitted_actions.includes('migration.manage')` and `403` on `CR-06.migration.plan.v1` (`PREVIEW`).
- Verified `crates/runtime/tests/dev32_functional.rs` has no `moderator` projection `403` expectation (left untouched).

## 5. Surgical CI Fix — `dev32-functional-02` (`BROWSER_FAIL_C02_PLAN_PREVIEW_COMMIT`)

- Aligned `subject_selectors` across `PREVIEW` and `COMMIT` (`[...VERIFIED_SUBJECTS, 'subj-dev32-unverified']`) in all three `COMMIT` calls (`createAndCommitPlanViaApi`, `noProofCommit`, `replayCommit`) in `apps/mini-app/e2e/dev32_browser.mjs` so `eligibility_watermark` matches prior to Step-Up verification (`403` missing proof / `409` proof replay), while `planner.rs` continues excluding `subj-dev32-unverified` from the 4-member verified cohort.
- Cross-checked `C03`–`C10` `expected_version`, `preview_token`, and `MigrationLifecyclePanel` / `MigrationCohortList` badge matchers (`0` `expected_version: 0`, LF-only).



# DEV-32 Physical File Ownership (`1 File = 1 Sole Editor`)

Strict ownership across `РОЙ V3.0 — ROOT + S1–S10`. Zero subagents; no stream touches another stream's files or protected paths.

- **`ROOT`:** `docs/development/DEV-32/{BASELINE.md, ENGINEER_PROMPT.txt, WORK.md, API_SEAMS.md, OWNERSHIP.md, COVERAGE_MATRIX.md, HANDOFF.md, RESULT.json}`
- **`S1`:**
  - `crates/runtime/src/mfa/mod.rs` (`migration: MigrationState` field ONLY)
  - `crates/runtime/src/core_ops/mod.rs` (`pub mod migration;` ONLY)
  - `crates/runtime/src/core_ops/management_ops.rs` (add 6 `CR-06.migration.*` commands to `is_supported_assurance_command` ONLY)
  - `crates/runtime/src/core_ops/browser_session.rs` (DEV-32 fixture seeding + contract routes + CSRF gating)
  - `crates/runtime/src/core_ops/home_projection.rs` (`migration.read` / `migration.manage` permitted actions)
  - `crates/runtime/src/core_ops/migration/{model.rs, mod.rs}` + Wave 2 stubs (`planner.rs, lifecycle.rs, executor.rs, reader.rs, authz.rs`)
  - `docs/development/DEV-32/stream-1/REPORT.md`
- **`S2`:** `crates/runtime/src/core_ops/migration/planner.rs`, `docs/development/DEV-32/stream-2/REPORT.md`
- **`S3`:** `apps/mini-app/src/{api/migration.ts, i18n/migrationCopy.ts, screens/MigrationView.tsx}`, `docs/development/DEV-32/stream-3/REPORT.md`
- **`S4`:** `crates/runtime/src/core_ops/migration/reader.rs`, `docs/development/DEV-32/stream-4/REPORT.md`
- **`S5`:** `crates/runtime/src/core_ops/migration/lifecycle.rs`, `docs/development/DEV-32/stream-5/REPORT.md`
- **`S6`:** `apps/mini-app/src/components/{MigrationPlannerPanel.tsx, MigrationLifecyclePanel.tsx, MigrationCohortList.tsx}`, `docs/development/DEV-32/stream-6/REPORT.md`
- **`S7`:** `crates/runtime/src/core_ops/migration/authz.rs` (Wave 2), `apps/mini-app/src/{router.ts, components/AppShell.tsx, App.tsx, styles/global.css}` (Wave 3A), `docs/development/DEV-32/stream-7/REPORT.md`
- **`S8`:** `crates/runtime/src/core_ops/migration/executor.rs`, `docs/development/DEV-32/stream-8/REPORT.md`
- **`S9`:** `crates/runtime/tests/dev32_functional.rs`, `apps/mini-app/e2e/dev32_browser.mjs`, `docs/development/DEV-32/stream-9/REPORT.md` (Wave 3B + Wave 4 read-only audit)
- **`S10`:** `docs/development/DEV-32/run_functional.py`, `docs/development/DEV-32/ci/**`, `docs/development/DEV-32/stream-10/REPORT.md`

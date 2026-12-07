# DEV-32 Execution Waves & Swarm Plan (`РОЙ V3.0 — ROOT + S1–S10`)

- **Wave 0 (`ROOT`):** Branch `dev/dev-32-member-migration` from `9562065c206ca5ed5602949f9c929671927f831e`, author normative docs & API seams (`BASELINE.md`, `ENGINEER_PROMPT.txt`, `WORK.md`, `API_SEAMS.md`, `OWNERSHIP.md`, `COVERAGE_MATRIX.md`), sync `s1-dev32` and `s10-dev32`.
- **Wave 1 (`S1` + `S10`):**
  - `S1`: `MigrationState` persisted inside `MfaState::migration`, synthetic verified cohort + unverified candidate + foreign tenant fixtures, Step-Up allowlist in `management_ops.rs`, routing/CSRF in `browser_session.rs`, permitted actions in `home_projection.rs`, module scaffold `crates/runtime/src/core_ops/migration/{model,mod,planner,lifecycle,executor,reader,authz}.rs`.
  - `S10`: Isolated CI runner `docs/development/DEV-32/run_functional.py` (`10` PNG assertions, `DEV32_CRITERION_01..10=PASS`, `DEV32_MIGRATION_MATRIX_JSON`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`).
- **Wave 2 (`S2`, `S4`, `S5`, `S7`, `S8`):**
  - `S2`: `planner.rs` (`CR-06.migration.plan.v1` `PREVIEW` + `COMMIT`).
  - `S4`: `reader.rs` (`CR-06.migration.read.v1` + `CR-06.migration.projection.v1`).
  - `S5`: `lifecycle.rs` (`CR-06.migration.{start,pause,resume,cancel,finish}.v1`).
  - `S7`: `authz.rs` (role-free `MigrationCapability` checks, tenant isolation `404`, revoked membership fail-closed).
  - `S8`: `executor.rs` (`CR-06.migration.step.v1`, cursor advancement, `EntryOperationRecord` linkage, honest `UNKNOWN` preservation).
- **Wave 3A (`S3`, `S6`, `S7`):**
  - `S3`: `api/migration.ts`, `i18n/migrationCopy.ts`, `screens/MigrationView.tsx`.
  - `S6`: `components/{MigrationPlannerPanel.tsx, MigrationLifecyclePanel.tsx, MigrationCohortList.tsx}`.
  - `S7`: `router.ts` (`/app/migration`), `AppShell.tsx` (`nav-migration`), `App.tsx`, `styles/global.css`.
- **Wave 3B (`S9`):** `crates/runtime/tests/dev32_functional.rs` + `apps/mini-app/e2e/dev32_browser.mjs` (covers `C01–C10`, PG `SIGTERM` restart + cursor resume, `10` distinct PNGs).
- **Linux CI (`ROOT`):** Run `functional-test-ci.yml` (`dev32-functional-01`), inspect all `10` PNGs.
- **Wave 4 (`S10`, `S9`, `ROOT`):** Verbatim CI archival (`ci/<run_label>/`), read-only audit (`stream-9/REPORT.md`), final `HANDOFF.md` & `RESULT.json` (`READY_FOR_DEV_32_INDEPENDENT_AUDIT`).

# DEV-26 Physical File Ownership Matrix (1 File = 1 Editor)

Every file modified or added during DEV-26 has strictly one owner stream. Cross-file edits require handoff through ROOT.

| Stream | Exclusive Physical Files |
|---|---|
| **ROOT** | `docs/development/DEV-26/{ENGINEER_PROMPT.txt,BASELINE.md,WORK.md,API_SEAMS.md,OWNERSHIP.md,COVERAGE_MATRIX.md,CORE_INTEGRATION_MAPPING.md,HANDOFF.md,RESULT.json}` |
| **S1** | `crates/runtime/src/core_ops/management_ops.rs`, `crates/runtime/src/core_ops/browser_session.rs`, `crates/runtime/src/core_ops/home_projection.rs`, `crates/runtime/src/core_ops/mod.rs`, `crates/runtime/src/mfa/mod.rs`, `apps/mini-app/src/api/types.ts`, `apps/mini-app/src/api/client.ts`, `apps/mini-app/src/api/management.ts`, `apps/mini-app/src/components/StepUpPanel.tsx`, `docs/development/DEV-26/stream-1/REPORT.md` |
| **S2** | `apps/mini-app/src/screens/BootstrapIdentityView.tsx`, `apps/mini-app/src/screens/ProjectsSetupPanel.tsx`, `docs/development/DEV-26/stream-2/REPORT.md` |
| **S3** | `apps/mini-app/src/screens/TeamView.tsx`, `docs/development/DEV-26/stream-3/REPORT.md` |
| **S4** | `apps/mini-app/src/screens/CustodyPanel.tsx`, `docs/development/DEV-26/stream-4/REPORT.md` |
| **S5** | `apps/mini-app/src/screens/BotBindingPanel.tsx`, `docs/development/DEV-26/stream-5/REPORT.md` |
| **S6** | `apps/mini-app/src/screens/ResourcesPanel.tsx`, `docs/development/DEV-26/stream-6/REPORT.md` |
| **S7** | `apps/mini-app/src/screens/BindingLifecyclePanel.tsx`, `docs/development/DEV-26/stream-7/REPORT.md` |
| **S8** | `apps/mini-app/src/screens/DiagnosticsView.tsx`, `docs/development/DEV-26/stream-8/REPORT.md` |
| **S9** | `apps/mini-app/src/screens/SetupView.tsx`, `apps/mini-app/src/router.ts`, `apps/mini-app/src/App.tsx`, `apps/mini-app/src/components/AppShell.tsx`, `apps/mini-app/src/components/ContextSelector.tsx`, `apps/mini-app/src/styles/global.css`, `apps/mini-app/src/screens/{OwnerHome.tsx,AdminHome.tsx,ModeratorHome.tsx,EntryGate.tsx}`, `apps/mini-app/src/i18n/{ru.ts,en.ts}`, `apps/mini-app/e2e/dev26_browser.mjs`, `crates/runtime/tests/dev26_functional.rs`, `docs/development/DEV-26/stream-9/REPORT.md` |
| **S10** | `docs/development/DEV-26/run_functional.py`, `docs/development/DEV-26/stream-10/{PREFLIGHT_REPORT.md,COVERAGE_MATRIX.md,RUN_SUMMARY.md,results/functional-*/*}` |

## Protected Paths (Zero Edits Permitted)
- `Cargo.toml`, `Cargo.lock`, `apps/core/Cargo.toml`, `crates/runtime/Cargo.toml`, `vendor/`, `apps/mini-app/package.json`, `apps/mini-app/package-lock.json`, `apps/mini-app/vendor-lock.json`
- `.github/workflows/functional-test-ci.yml`, `scripts/ci/run_functional_ci.py` (MUST match `origin/main` `c77318d9`)
- `crates/runtime/src/secret_resolver/`
- `docs/d2/v2/`, `docs/auditor/*`, `docs/development/DEV-01`..`DEV-25` (including `DEV-25/stream-10/results/*`)
- `origin/main` and `origin/dev/dev-25-mini-app-shell`

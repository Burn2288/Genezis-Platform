# DEV-33 Strict Physical File Ownership (`1 File = 1 Sole Editor`)

| Owner | Exclusive Physical Files |
|---|---|
| `ROOT` | `docs/development/DEV-33/{BASELINE.md, ENGINEER_PROMPT.txt, WORK.md, API_SEAMS.md, OWNERSHIP.md, COVERAGE_MATRIX.md, HANDOFF.md, RESULT.json}` |
| `S1` | `crates/runtime/src/core_ops/moderation/mod.rs`, `crates/runtime/src/core_ops/moderation/model.rs`, `crates/runtime/src/core_ops/mod.rs`, `crates/runtime/src/mfa/mod.rs`, `crates/runtime/src/core_ops/browser_session.rs`, `crates/runtime/src/core_ops/home_projection.rs`, `docs/development/DEV-33/stream-1/REPORT.md` |
| `S2` | `crates/runtime/src/core_ops/moderation/signals.rs`, `docs/development/DEV-33/stream-2/REPORT.md` |
| `S3` | `apps/mini-app/src/api/moderation.ts`, `apps/mini-app/src/i18n/moderationCopy.ts`, `apps/mini-app/src/screens/ModerationView.tsx`, `docs/development/DEV-33/stream-3/REPORT.md` |
| `S4` | `crates/runtime/src/core_ops/moderation/projection.rs`, `docs/development/DEV-33/stream-4/REPORT.md` |
| `S5` | `crates/runtime/src/core_ops/moderation/measures.rs`, `docs/development/DEV-33/stream-5/REPORT.md` |
| `S6` | `apps/mini-app/src/components/ModerationSignalsPanel.tsx`, `apps/mini-app/src/components/ModerationMeasuresPanel.tsx`, `apps/mini-app/src/components/ModerationEffectivePanel.tsx`, `docs/development/DEV-33/stream-6/REPORT.md` |
| `S7` | `crates/runtime/src/core_ops/moderation/authz.rs`, `docs/development/DEV-33/stream-7/REPORT_BACKEND.md`, `apps/mini-app/src/router.ts`, `apps/mini-app/src/components/AppShell.tsx`, `apps/mini-app/src/App.tsx`, `apps/mini-app/src/styles/global.css`, `docs/development/DEV-33/stream-7/REPORT.md` |
| `S8` | `crates/runtime/src/core_ops/moderation/effective.rs`, `docs/development/DEV-33/stream-8/REPORT.md` |
| `S9` | `crates/runtime/tests/dev33_functional.rs`, `apps/mini-app/e2e/dev33_browser.mjs`, `docs/development/DEV-33/stream-9/REPORT.md`, `docs/development/DEV-33/stream-9/FINAL_AUDIT.md` |
| `S10` | `docs/development/DEV-33/run_functional.py`, `docs/development/DEV-33/stream-10/REPORT.md`, `docs/development/DEV-33/ci/**` |

Protected / untouched files (0 diffs across ALL streams): `crates/runtime/src/core_ops/entry/flexible.rs`, `docs/d2/v2/**`, `docs/auditor/**`, `.github/**`, `scripts/ci/**`, `Cargo.toml`, `Cargo.lock`, `apps/mini-app/package*.json`, `vendor/**`, `crates/secret_resolver/**`, `docs/development/DEV-01..32/**`.

# DEV-34 Strict Physical File Ownership (`1 File = 1 Sole Editor`)

| Owner | Exclusive Physical Files |
|---|---|
| `ROOT` | `docs/development/DEV-34/{BASELINE.md, ENGINEER_PROMPT.txt, WORK.md, API_SEAMS.md, OWNERSHIP.md, COVERAGE_MATRIX.md, HANDOFF.md, RESULT.json}` |
| `S1` | `crates/runtime/src/core_ops/rule_editor/{mod.rs,model.rs}`, `crates/runtime/src/core_ops/{mod.rs,browser_session.rs,home_projection.rs,management_ops.rs}`, `crates/runtime/src/mfa/mod.rs`, `docs/development/DEV-34/stream-1/REPORT.md` |
| `S2` | `crates/runtime/src/core_ops/rule_editor/draft.rs`, `docs/development/DEV-34/stream-2/REPORT.md` |
| `S3` | `apps/mini-app/src/api/ruleEditor.ts`, `apps/mini-app/src/i18n/ruleEditorCopy.ts`, `apps/mini-app/src/screens/RulesView.tsx`, `docs/development/DEV-34/stream-3/REPORT.md` |
| `S4` | `crates/runtime/src/core_ops/rule_editor/projection.rs`, `docs/development/DEV-34/stream-4/REPORT.md` |
| `S5` | `crates/runtime/src/core_ops/rule_editor/lifecycle.rs`, `docs/development/DEV-34/stream-5/REPORT.md` |
| `S6` | `apps/mini-app/src/components/{RuleSimpleEditorPanel.tsx, RuleAdvancedEditorPanel.tsx, RulePreviewAndHistoryPanel.tsx}`, `docs/development/DEV-34/stream-6/REPORT.md` |
| `S7` | `crates/runtime/src/core_ops/rule_editor/authz.rs`, `docs/development/DEV-34/stream-7/REPORT_BACKEND.md`, `apps/mini-app/src/router.ts`, `apps/mini-app/src/components/AppShell.tsx`, `apps/mini-app/src/App.tsx`, `apps/mini-app/src/styles/global.css`, `docs/development/DEV-34/stream-7/REPORT.md` |
| `S8` | `crates/runtime/src/core_ops/rule_editor/preview.rs`, `docs/development/DEV-34/stream-8/REPORT.md` |
| `S9` | `crates/runtime/tests/dev34_functional.rs`, `apps/mini-app/e2e/dev34_browser.mjs`, `docs/development/DEV-34/stream-9/REPORT.md`, `docs/development/DEV-34/stream-9/FINAL_AUDIT.md` |
| `S10` | `docs/development/DEV-34/run_functional.py`, `docs/development/DEV-34/stream-10/REPORT.md`, `docs/development/DEV-34/ci/**` |

Protected / untouched files (0 diffs across ALL streams): `crates/runtime/src/rules/**`, `crates/runtime/src/rule_automation/**`, `crates/runtime/src/core_ops/entry/flexible.rs`, `docs/d2/v2/**`, `docs/auditor/**`, `.github/**`, `scripts/ci/**`, `Cargo.*`, `apps/mini-app/package*.json`, `vendor/**`, `crates/secret_resolver/**`, `docs/development/DEV-01..33/**`.

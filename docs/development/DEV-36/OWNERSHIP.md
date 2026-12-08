# DEV-36 Strict Physical File Ownership (`1 File = 1 Sole Editor`)

| Owner | Exclusive Physical Files |
|---|---|
| `ROOT` | `docs/development/DEV-36/{BASELINE.md, ENGINEER_PROMPT.txt, WORK.md, API_SEAMS.md, OWNERSHIP.md, COVERAGE_MATRIX.md, TEST_STAND_RUNBOOK.md, MANUAL_TEST_CHECKLIST.md, HANDOFF.md, RESULT.json}` |
| `S1` | `crates/runtime/src/core_ops/portal/{mod.rs,model.rs}`, `crates/runtime/src/core_ops/{mod.rs,browser_session.rs,home_projection.rs,management_ops.rs}`, `crates/runtime/src/mfa/mod.rs`, `docs/development/DEV-36/stream-1/REPORT.md` |
| `S2` | `crates/runtime/src/core_ops/portal/support.rs`, `docs/development/DEV-36/stream-2/REPORT.md` |
| `S3` | `apps/mini-app/src/api/portal.ts`, `apps/mini-app/src/i18n/portalCopy.ts`, `apps/mini-app/src/screens/{SupportView.tsx,ProfileView.tsx,PlansView.tsx}`, `docs/development/DEV-36/stream-3/REPORT.md` |
| `S4` | `crates/runtime/src/core_ops/portal/op_handoff.rs`, `docs/development/DEV-36/stream-4/REPORT.md` |
| `S5` | `crates/runtime/src/core_ops/portal/profile_handle.rs`, `docs/development/DEV-36/stream-5/REPORT.md` |
| `S6` | `apps/mini-app/src/components/{SupportTicketsPanel.tsx,SupportOpCasePanel.tsx,ProfilePrivacyPanel.tsx,HandleRegistryPanel.tsx,PlansEntitlementsPanel.tsx}`, `docs/development/DEV-36/stream-6/REPORT.md` |
| `S7` | `crates/runtime/src/core_ops/portal/authz.rs`, `apps/mini-app/src/router.ts`, `apps/mini-app/src/components/AppShell.tsx`, `apps/mini-app/src/App.tsx`, `apps/mini-app/src/styles/global.css`, `docs/development/DEV-36/stream-7/REPORT.md` |
| `S8` | `crates/runtime/src/core_ops/portal/plans.rs`, `docs/development/DEV-36/stream-8/REPORT.md` |
| `S9` | `crates/runtime/tests/dev36_functional.rs`, `apps/mini-app/e2e/dev36_browser.mjs`, `docs/development/DEV-36/stream-9/REPORT.md`, `docs/development/DEV-36/stream-9/FINAL_AUDIT.md` |
| `S10` | `docs/development/DEV-36/run_functional.py`, `docs/development/DEV-36/stream-10/REPORT.md`, `docs/development/DEV-36/ci/**` |

Protected / untouched files (0 diffs across ALL streams): `crates/runtime/src/{rules,rule_automation,support_tickets,op_case,privacy}/**`, `crates/runtime/src/core_ops/{entry/flexible.rs,entry/model.rs,moderation/**,rule_editor/**,detectors/**}`, `docs/d2/v2/**`, `docs/auditor/**`, `.github/**`, `scripts/ci/**`, `Cargo.*`, `crates/*/Cargo.toml`, `apps/*/Cargo.toml`, `apps/mini-app/package*.json`, `vendor/**`, `crates/secret_resolver/**`, `docs/development/DEV-01..35/**`.

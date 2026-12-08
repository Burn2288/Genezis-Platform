# DEV-31–36 Closure & `STAND-01` Strict Physical File Ownership (`1 File = 1 Sole Editor`)

| Owner | Exclusive Physical Files |
| --- | --- |
| `ROOT` | `docs/auditor/DEV-3{1,2,3,4,5,6}-FUNCTIONAL-TEST-2026-12-0{7,8}/AUDIT_REPORT.md` (verbatim blobs only), `docs/development/DEV-31-36-CLOSURE/{CLOSURE_PLAN.md,OWNERSHIP.md,HANDOFF.md,RESULT.json}` |
| `S1` | `crates/runtime/tests/stand01_provision.rs`, `scripts/test_stand/{START,STOP,RESTART,RESET}_TEST_STAND.sh`, `scripts/test_stand/{START,STOP,RESTART,RESET}_TEST_STAND.ps1`, `docs/development/DEV-31-36-CLOSURE/stream-1/REPORT.md` |
| `S2` | `scripts/test_stand/pg_stand_ctl.py`, `scripts/test_stand/seed_demo_data.py`, `docs/development/DEV-31-36-CLOSURE/stream-2/REPORT.md` |
| `S3` | `apps/mini-app/src/screens/EntryGate.tsx`, `docs/development/DEV-31-36-CLOSURE/stream-3/REPORT.md` |
| `S6` | `docs/development/DEV-36/{TEST_STAND_RUNBOOK.md,MANUAL_TEST_CHECKLIST.md}`, `docs/development/DEV-31-36-CLOSURE/stream-6/REPORT.md` |
| `S9` | `crates/runtime/tests/dev31_36_integration.rs`, `apps/mini-app/e2e/dev31_36_integration_browser.mjs`, `docs/development/DEV-31-36-CLOSURE/stream-9/{REPORT.md,FINAL_AUDIT.md}` |
| `S10` | `docs/development/DEV-31-36-CLOSURE/run_integration.py`, `docs/development/DEV-31-36-CLOSURE/ci/**`, `docs/development/DEV-31-36-CLOSURE/stream-10/REPORT.md` |

Protected / untouched paths (`0` diffs across ALL streams): `docs/d2/v2/**`, `.github/**`, `scripts/ci/**`, `Cargo.*`, `crates/*/Cargo.toml`, `apps/*/Cargo.toml`, `apps/mini-app/package*.json`, `vendor/**`, `crates/secret_resolver/**`, `docs/development/DEV-01..35/**`, `docs/development/DEV-25-30-CLOSURE/**`, `docs/auditor/**` (except exact 6 verbatim audit reports above), and `docs/development/DEV-36/**` (except `TEST_STAND_RUNBOOK.md` and `MANUAL_TEST_CHECKLIST.md` owned by `S6`).

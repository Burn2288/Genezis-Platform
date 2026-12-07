# DEV-31 Physical File Ownership (1 File = 1 Sole Editor)

Strict ownership across restored existing swarm `ROOT + S1–S10`. No stream edits another stream's files or protected paths.

## Wave 0 (`ROOT`)
- `docs/development/DEV-31/BASELINE.md`
- `docs/development/DEV-31/ENGINEER_PROMPT.txt`
- `docs/development/DEV-31/WORK.md`
- `docs/development/DEV-31/API_SEAMS.md`
- `docs/development/DEV-31/OWNERSHIP.md`
- `docs/development/DEV-31/COVERAGE_MATRIX.md`
- Final wave: `docs/development/DEV-31/HANDOFF.md`, `docs/development/DEV-31/RESULT.json`

## Wave 1 (`S1` + `S10`)
- **`S1`:**
  - `crates/runtime/src/mfa/mod.rs` (add `spaces: SpacesState` ONLY)
  - `crates/runtime/src/core_ops/mod.rs` (add `pub mod spaces;`)
  - `crates/runtime/src/core_ops/management_ops.rs` (add `"CR-01.initial_spaces.publish.v1"` to `is_supported_assurance_command`)
  - `crates/runtime/src/core_ops/browser_session.rs` (wire `spaces` routes, seeding, `APPROVE` starter-grant hook & `SELF` grant enrichment hook)
  - `crates/runtime/src/core_ops/home_projection.rs` (add `spaces` permitted actions if applicable)
  - `crates/runtime/src/core_ops/spaces/model.rs`
  - `crates/runtime/src/core_ops/spaces/mod.rs`
  - Wave 2 stub shells: `crates/runtime/src/core_ops/spaces/{policy.rs, catalog.rs, grants.rs, authz.rs, admission_bridge.rs}`
  - `docs/development/DEV-31/stream-1/REPORT.md`
- **`S10`:**
  - `docs/development/DEV-31/run_functional.py`
  - `docs/development/DEV-31/ci/**` (Wave 4 verbatim CI archival)
  - `docs/development/DEV-31/stream-10/REPORT.md`

## Wave 2 (`S2`, `S4`, `S5`, `S7`, `S8`)
- **`S2`:** `crates/runtime/src/core_ops/spaces/policy.rs`, `docs/development/DEV-31/stream-2/REPORT.md`
- **`S4`:** `crates/runtime/src/core_ops/spaces/catalog.rs`, `docs/development/DEV-31/stream-4/REPORT.md`
- **`S5`:** `crates/runtime/src/core_ops/spaces/grants.rs`, `docs/development/DEV-31/stream-5/REPORT.md`
- **`S7` (backend):** `crates/runtime/src/core_ops/spaces/authz.rs` (note S7 writes `authz.rs` in Wave 2, UI shell in Wave 3A)
- **`S8`:** `crates/runtime/src/core_ops/spaces/admission_bridge.rs`, `docs/development/DEV-31/stream-8/REPORT.md`

## Wave 3A (`S3`, `S6`, `S7`)
- **`S3`:** `apps/mini-app/src/api/spaces.ts`, `apps/mini-app/src/i18n/spacesCopy.ts`, `apps/mini-app/src/screens/SpacesView.tsx`, `docs/development/DEV-31/stream-3/REPORT.md`
- **`S6`:** `apps/mini-app/src/screens/InitialSpacesPolicyPanel.tsx`, `apps/mini-app/src/screens/GrantsLifecyclePanel.tsx`, `apps/mini-app/src/screens/OnboardingStatusView.tsx` (Row 3 AccessGrant enrichment ONLY), `docs/development/DEV-31/stream-6/REPORT.md`
- **`S7` (frontend):** `apps/mini-app/src/router.ts`, `apps/mini-app/src/App.tsx`, `apps/mini-app/src/components/AppShell.tsx`, `apps/mini-app/src/styles/global.css`, `docs/development/DEV-31/stream-7/REPORT.md`

## Wave 3B & Final Audit (`S9`)
- **`S9`:** `crates/runtime/tests/dev31_functional.rs`, `apps/mini-app/e2e/dev31_browser.mjs`, `docs/development/DEV-31/stream-9/REPORT.md`

## Explicitly Untouchable Protected Paths
- `docs/d2/v2/**`, `.github/**`, `scripts/ci/**`, `Cargo.toml`, `Cargo.lock`, `apps/mini-app/package.json`, `apps/mini-app/package-lock.json`, `vendor/**`, `crates/secret_resolver/**`, `docs/development/DEV-01..30/**`, `docs/development/DEV-25-30-CLOSURE/**`, `docs/auditor/**`, `main`.

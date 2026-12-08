# DEV-35 Work Breakdown & Wave Plan (`ROOT + S1–S10`)

## Wave 0 — ROOT
- Create `dev/dev-35-detectors-protection` from `76bed845c2284e20a94b0cfe6922955f9c5a6a5d`.
- Write `BASELINE.md`, `ENGINEER_PROMPT.txt`, `WORK.md`, `API_SEAMS.md`, `OWNERSHIP.md`, `COVERAGE_MATRIX.md`.

## Wave 1 — Foundation & CI Runner (`S1` + `S10`)
- **S1:** Author `crates/runtime/src/core_ops/detectors/{mod,model}.rs` + Wave 2 stubs (`authz.rs`, `spam_profanity.rs`, `flood.rs`, `protection.rs`, `projection.rs`); wire `pub mod detectors` in `core_ops/mod.rs`; add `pub(crate) detectors: DetectorsState` in `mfa/mod.rs`; register `CR-18.protection.{start,stop}.v1` in `management_ops::is_supported_assurance_command`; wire `browser_session.rs` & `home_projection.rs` (`/app/protection`); write `docs/development/DEV-35/stream-1/REPORT.md`.
- **S10:** Author `docs/development/DEV-35/run_functional.py` (`DEV35_*`, `DEV35_CRITERION_01..10=PASS`, `DEV35_DETECTORS_MATRIX_JSON` with all 4 `FC-*` features, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, 10 distinct PNGs, PG DB `dev35_core`).

## Wave 2 — Detectors Backend (`S2`, `S4`, `S5`, `S7`, `S8`)
- **S2:** `detectors/spam_profanity.rs` (`CR-18.rule.evaluate.v1`, `CR-18.detectors.policy.update.v1`, `CR-18.detectors.review.decide.v1`).
- **S4:** `detectors/projection.rs` (`CR-18.detectors.projection.v1`).
- **S5:** `detectors/protection.rs` (`CR-18.protection.{start,stop,observe_join}.v1` with `consume_step_up_proof_shared`).
- **S7:** `detectors/authz.rs` (role-free `DetectorCapability` + `Status::Revoked` + tenant isolation).
- **S8:** `detectors/flood.rs` (`CR-18.flood.observe.v1` `AF-RECEIVE-SLIDING-2`, `MessageDedup`, `CLOCK_UNSAFE`, rolling 24h `SuppressionState`).

## Wave 3A — Mini App UI (`S3`, `S6`, `S7`)
- **S3:** `apps/mini-app/src/api/detectors.ts`, `apps/mini-app/src/i18n/detectorsCopy.ts`, `apps/mini-app/src/screens/ProtectionView.tsx`.
- **S6:** `apps/mini-app/src/components/{AntiSpamProfanityPanel.tsx, AntiFloodPanel.tsx, NewcomerRaidPanel.tsx}`.
- **S7:** Route `/app/protection` (`router.ts`, `AppShell.tsx`, `App.tsx`, `styles/global.css`).

## Wave 3B — Functional Suite (`S9`)
- **S9:** `crates/runtime/tests/dev35_functional.rs` & `apps/mini-app/e2e/dev35_browser.mjs` (`C01–C10`, real `SIGTERM` Core restart, 10 distinct PNGs).

## Wave 4 — CI Archival (`S10`) -> Final Audit (`S9`) -> ROOT Handoff (`ROOT`)

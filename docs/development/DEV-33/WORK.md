# DEV-33 Work Breakdown & Wave Plan (`ROOT + S1–S10`)

## Wave 0 — ROOT (Complete Before Wave 1)
- Create `dev/dev-33-manual-moderation` from `150dd02c90753445087271f5826d81b169d23b79`.
- Write `BASELINE.md`, `ENGINEER_PROMPT.txt`, `WORK.md`, `API_SEAMS.md`, `OWNERSHIP.md`, `COVERAGE_MATRIX.md`.

## Wave 1 — Foundation & CI Runner (`S1` + `S10`)
- **S1:** Author `crates/runtime/src/core_ops/moderation/{mod,model}.rs` + Wave 2 stubs (`authz.rs`, `signals.rs`, `effective.rs`, `measures.rs`, `projection.rs`); wire `pub mod moderation` in `core_ops/mod.rs`; add `pub(crate) moderation: ModerationState` to `MfaState` in `mfa/mod.rs`; wire fixture seeding, routing for `CR-08.moderation.*`, and post-commit audit hook on `CR-08.restriction.{apply,lift}.v1` in `browser_session.rs`; expose `moderation.{read,signals.read,restrict}` in `home_projection.rs`.
- **S10:** Author `docs/development/DEV-33/run_functional.py` validating `DEV33_CRITERION_01..10=PASS`, `DEV33_MODERATION_MATRIX_JSON` (`FC-MOD-MANUAL`, `FC-MOD-EFFECTIVE`, `FC-MOD-SIGNALS`), `restart_persisted=true`, `cause_isolation_verified=true`, `signal_separation_verified=true`, `scenarios_count=10`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, and 10 distinct PNGs.

## Wave 2 — Moderation Backend (`S2`, `S4`, `S5`, `S7`, `S8`)
- **S2:** `moderation/signals.rs` (`CR-08.moderation.signals.read.v1`, `CR-08.moderation.signal.record.v1` + provenance/evidence guardrails + unit tests).
- **S4:** `moderation/projection.rs` (`CR-08.moderation.projection.v1` + unit tests).
- **S5:** `moderation/measures.rs` (`CR-08.moderation.external.set.v1`, `record_restriction_audit` hook + unit tests).
- **S7:** `moderation/authz.rs` (role-free `ModerationCapability` + `AuthorityState` `Status::Revoked` + tenant isolation + unit tests).
- **S8:** `moderation/effective.rs` (`evaluate_effective_subject`, `CR-08.moderation.effective.read.v1` + unit tests).

## Wave 3A — Mini App UI (`S3`, `S6`, `S7`)
- **S3:** `apps/mini-app/src/api/moderation.ts`, `apps/mini-app/src/i18n/moderationCopy.ts`, `apps/mini-app/src/screens/ModerationView.tsx` (with `useEffect([locale])` clearing transient banners).
- **S6:** `apps/mini-app/src/components/{ModerationSignalsPanel.tsx, ModerationMeasuresPanel.tsx, ModerationEffectivePanel.tsx}`.
- **S7:** Route `/app/moderation` (`router.ts`, `AppShell.tsx`, `App.tsx`, `styles/global.css`).

## Wave 3B — Functional Suite (`S9`)
- **S9:** `crates/runtime/tests/dev33_functional.rs` & `apps/mini-app/e2e/dev33_browser.mjs` (`C01–C10`, real `SIGTERM` Core restart, 10 distinct PNGs).

## Wave 4 — CI Verification & Closure (`S10`, `S9`, `ROOT`)
- Linux CI `functional-test-ci.yml` (`dev33-functional-01`), visual inspection of all 10 PNGs, CI archive under `docs/development/DEV-33/ci/<run_label>/`, read-only audit `stream-9/FINAL_AUDIT.md`, `HANDOFF.md`, `RESULT.json`.

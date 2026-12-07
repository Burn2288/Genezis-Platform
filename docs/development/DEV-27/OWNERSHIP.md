# DEV-27 Exclusive File Ownership Matrix (`OWNERSHIP.md`)

**Rule:** Strictly **1 physical file = 1 exclusive owner stream** within `ROOT + S1–S10`. No two streams may edit the same physical file simultaneously or across waves without an explicit `OWNERSHIP.md` amendment by `ROOT`.

| Owner | Exclusive Files |
|---|---|
| **ROOT** | `docs/development/DEV-27/ENGINEER_PROMPT.txt`, `BASELINE.md`, `WORK.md`, `API_SEAMS.md`, `OWNERSHIP.md`, `COVERAGE_MATRIX.md`, `AUTHORITATIVE_STATE_MAPPING.md`, `HANDOFF.md`, `RESULT.json` |
| **S1** | `crates/runtime/src/core_ops/onboarding/mod.rs`, `crates/runtime/src/core_ops/onboarding/model.rs`, `crates/runtime/src/core_ops/mod.rs`, `crates/runtime/src/mfa/mod.rs`, `crates/runtime/src/core_ops/management_ops.rs` *(strictly `is_supported_assurance_command` allowlist only)*, `crates/runtime/src/core_ops/home_projection.rs`, `crates/runtime/src/core_ops/browser_session.rs`, `apps/mini-app/src/api/types.ts`, `apps/mini-app/src/api/onboarding.ts`, `docs/development/DEV-27/stream-1/REPORT.md` *(Note: in Wave 1 `S1` seeds minimal compileable empty trait/fn stubs for `S2`–`S8` `.rs` files so Wave 1 compiles, then transfers exclusive ownership of each `.rs` submodule to `S2`–`S8` in Wave 2.)* |
| **S2** | `crates/runtime/src/core_ops/onboarding/community_settings.rs`, `apps/mini-app/src/screens/CommunityHomeView.tsx`, `docs/development/DEV-27/stream-2/REPORT.md` |
| **S3** | `crates/runtime/src/core_ops/onboarding/form_draft.rs`, `apps/mini-app/src/screens/FormEditorPanel.tsx`, `docs/development/DEV-27/stream-3/REPORT.md` |
| **S4** | `crates/runtime/src/core_ops/onboarding/form_publish.rs`, `apps/mini-app/src/screens/FormVersionsPreviewPanel.tsx`, `docs/development/DEV-27/stream-4/REPORT.md` |
| **S5** | `crates/runtime/src/core_ops/onboarding/lifecycle.rs`, `apps/mini-app/src/screens/OnboardingLandingView.tsx`, `docs/development/DEV-27/stream-5/REPORT.md` |
| **S6** | `crates/runtime/src/core_ops/onboarding/draft_save.rs`, `apps/mini-app/src/screens/OnboardingFormView.tsx`, `docs/development/DEV-27/stream-6/REPORT.md` |
| **S7** | `crates/runtime/src/core_ops/onboarding/submit.rs`, `apps/mini-app/src/screens/OnboardingStatusView.tsx`, `docs/development/DEV-27/stream-7/REPORT.md` |
| **S8** | `crates/runtime/src/core_ops/onboarding/attribution.rs`, `apps/mini-app/src/components/AttributionCaptureSummary.tsx`, `docs/development/DEV-27/stream-8/REPORT.md` |
| **S9** | `apps/mini-app/src/screens/FormConfigView.tsx`, `apps/mini-app/src/screens/OnboardingWorkspaceView.tsx`, `apps/mini-app/src/router.ts`, `apps/mini-app/src/App.tsx`, `apps/mini-app/src/components/AppShell.tsx`, `apps/mini-app/src/screens/OwnerHome.tsx`, `apps/mini-app/src/screens/AdminHome.tsx`, `apps/mini-app/src/screens/MemberApplicantHome.tsx`, `apps/mini-app/src/i18n/ru.ts`, `apps/mini-app/src/i18n/en.ts`, `apps/mini-app/src/styles/global.css`, `crates/runtime/tests/dev27_functional.rs`, `apps/mini-app/e2e/dev27_browser.mjs`, `docs/development/DEV-27/stream-9/REPORT.md` |
| **S10** | `docs/development/DEV-27/run_functional.py`, `docs/development/DEV-27/ci/**`, `docs/development/DEV-27/stream-10/PREFLIGHT_REPORT.md`, `docs/development/DEV-27/stream-10/REPORT.md` |

## R1 Amendment (`B27-01` — StepUpProof Synchronization, `2026-12-07`)

Per Chief Auditor №9 R1 Disposition (`S2`–`S8` remain strictly `IDLE`), `S1` is explicitly authorized during R1 ONLY to:
- Expose `pub(crate) fn consume_step_up_proof_shared(...)` in `crates/runtime/src/core_ops/management_ops.rs` delegating directly to accepted DEV-26 `consume_step_up_proof(...)`.
- Update `crates/runtime/src/core_ops/onboarding/mod.rs` (`verify_and_consume_step_up_proof` and `dispatch_onboarding_contract`) to pass `&mut StepUpState` to `consume_step_up_proof_shared`.
- Apply the mechanical `step_up: &StepUpState` -> `step_up: &mut StepUpState` signature propagation + StepUp unit-test parity assertions in `crates/runtime/src/core_ops/onboarding/community_settings.rs` and `crates/runtime/src/core_ops/onboarding/form_publish.rs` without waking `S2` or `S4`.

# DEV-36 Work Breakdown & Wave Plan (`ROOT + S1–S10`)

## Wave 0 — ROOT
- Create `dev/dev-36-support-profile-plans` from `f251661d822f43ad8ea965f4f8c8c3cff80f83f1`.
- Write `BASELINE.md`, `ENGINEER_PROMPT.txt`, `WORK.md`, `API_SEAMS.md`, `OWNERSHIP.md`, `COVERAGE_MATRIX.md`, `TEST_STAND_RUNBOOK.md`, `MANUAL_TEST_CHECKLIST.md`.

## Wave 1 — Foundation & CI Runner (`S1` + `S10`)
- **S1:** Author `crates/runtime/src/core_ops/portal/{mod,model}.rs` + Wave 2 stubs (`authz.rs`, `support.rs`, `op_handoff.rs`, `profile_handle.rs`, `plans.rs`); wire `pub mod portal` in `core_ops/mod.rs`; add `pub(crate) portal: PortalState` in `mfa/mod.rs`; register `CR-16.handle.reissue.review.v1` and `CR-19.plan.change.v1` in `management_ops::is_supported_assurance_command`; wire `browser_session.rs` & `home_projection.rs` (`/app/support`, `/app/profile`, `/app/plans`); write `docs/development/DEV-36/stream-1/REPORT.md`.
- **S10:** Author `docs/development/DEV-36/run_functional.py` (`DEV36_*`, `DEV36_CRITERION_01..10=PASS`, `DEV36_PORTAL_MATRIX_JSON` with all 24 `FC-*` features, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, `10` distinct PNGs, PG DB `dev36_core`).

## Wave 2 — Portal Backend (`S2`, `S4`, `S5`, `S7`, `S8`)
- **S2:** `portal/support.rs` (`CR-11.ticket.{get_availability,create,list,read,assign,reply,escalate,close,reopen,link_diagnostic}.v1`, `CR-11.appeal.review.v1`).
- **S4:** `portal/op_handoff.rs` (`CR-14.op.case.open.v1`, `CR-14.op.jit.{request,decide,revoke}.v1`, `CR-10.op.case.diagnostics.read.v1`).
- **S5:** `portal/profile_handle.rs` (`CR-15.profile.{create,read,update,publish,lookup,unpublish,delete}.v1`, `CR-16.handle.{availability,claim,release,reissue.review}.v1`).
- **S7:** `portal/authz.rs` (role-free `PortalCapability` + `Status::Revoked` + strict OP lane + entitlement/admin separation).
- **S8:** `portal/plans.rs` (`CR-03.entitlements.read.v1`, `CR-19.plan.{quota.check,change}.v1`).

## Wave 3A — Mini App UI (`S3`, `S6`, `S7`)
- **S3:** `apps/mini-app/src/api/portal.ts`, `apps/mini-app/src/i18n/portalCopy.ts`, `apps/mini-app/src/screens/{SupportView.tsx,ProfileView.tsx,PlansView.tsx}`.
- **S6:** `apps/mini-app/src/components/{SupportTicketsPanel.tsx,SupportOpCasePanel.tsx,ProfilePrivacyPanel.tsx,HandleRegistryPanel.tsx,PlansEntitlementsPanel.tsx}`.
- **S7:** Routes `/app/support`, `/app/profile`, `/app/plans` (`router.ts`, `AppShell.tsx`, `App.tsx`, `styles/global.css`).

## Wave 3B — Functional Suite (`S9`)
- **S9:** `crates/runtime/tests/dev36_functional.rs` & `apps/mini-app/e2e/dev36_browser.mjs` (`C01–C10`, `24/24` features, real `SIGTERM` Core restart, `10` distinct PNGs).

## Wave 4 — CI Archival (`S10`) -> Final Audit (`S9`) -> ROOT Handoff (`ROOT`)

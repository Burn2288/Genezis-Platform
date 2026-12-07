# DEV-27 Stream 9 Report — Onboarding & Form Config Integration, Localization, Rust PG Suite & Chromium E2E

- **Stream:** `s9`
- **Branch:** `s9-dev27`
- **Base Commit (Wave 2):** `044f797a6592318a7b1b487471a1f6d5c0d58048` (`tree 1c403d6b134790410e5aa0d94e1e48e04bc56f0d`)
- **Level:** `FUNCTIONAL_TEST` (`audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`)

## 1. Exclusive File Manifest (14 Owned Files)

| # | Path | Status | Responsibility |
|---|---|---|---|
| 1 | `apps/mini-app/src/screens/FormConfigView.tsx` | Created | `/app/forms` composite workspace with community selector (`comm-gamma`, `comm-alpha`), live role-free `EDITOR` capability projection, and synchronized `FormEditorPanel` + `FormVersionsPreviewPanel` |
| 2 | `apps/mini-app/src/screens/OnboardingWorkspaceView.tsx` | Created | `/app/community` & `/app/onboarding` unified journey (`home` \| `landing` \| `form` \| `status`) composing `CommunityHomeView`, `OnboardingLandingView`, `OnboardingFormView`, `OnboardingStatusView`, and `AttributionCaptureSummary` with zero browser-storage answer persistence |
| 3 | `apps/mini-app/src/router.ts` | Modified | Added `/app/community`, `/app/forms`, and `/app/onboarding` routes preserving all DEV-25 & DEV-26 routes |
| 4 | `apps/mini-app/src/App.tsx` | Modified | Mounted `OnboardingWorkspaceView` (`/app/community`, `/app/onboarding`) and `FormConfigView` (`/app/forms`); routed `onboarding_forms` feature slug to `/app/forms` while preserving `moderation_console` on `UnavailableView` |
| 5 | `apps/mini-app/src/components/AppShell.tsx` | Modified | Added compact RU/EN `nav-community`, `nav-onboarding`, and authenticated `nav-forms` buttons (`>= 44px` touch targets, `320px`-safe) |
| 6 | `apps/mini-app/src/screens/OwnerHome.tsx` | Modified | Wired `CR-04.*` actions and minimal `owner-forms-btn` / `owner-community-btn` CTAs |
| 7 | `apps/mini-app/src/screens/AdminHome.tsx` | Modified | Wired `CR-04.*` actions and minimal `admin-forms-btn` / `admin-community-btn` CTAs |
| 8 | `apps/mini-app/src/screens/MemberApplicantHome.tsx` | Modified | Wired `open-onboarding-forms-btn` to `/app/onboarding` and added `member-community-btn` CTA |
| 9 | `apps/mini-app/src/i18n/ru.ts` | Modified | Removed mixed English `UNKNOWN` from Russian `OBSERVATION_UNCONFIRMED` and added DEV-27 error codes (keeping `i18n/index.ts` untouched) |
| 10 | `apps/mini-app/src/i18n/en.ts` | Modified | Added 100%-parity DEV-27 English error codes |
| 11 | `apps/mini-app/src/styles/global.css` | Modified | Added responsive DEV-27 editorial slate & teal cards, radio lists, error summary, `>= 1024px` 2-col desktop grid, `:focus-visible` outlines, and `@media (prefers-reduced-motion: reduce)` |
| 12 | `crates/runtime/tests/dev27_functional.rs` | Created | Isolated Linux `#[test] #[ignore]` harness (`dev27_onboarding_e2e_functional_test`) matching all 14 `DEV27_*` env vars, TLS `verify-full` `dev27_core` PG, signed web bundle tamper test, two-phase Core `SIGTERM` restart, 10 criteria + 18 PNG marker checks |
| 13 | `apps/mini-app/e2e/dev27_browser.mjs` | Created | Pure Node 22.14.0 ESM headless Chromium CDP harness driving Scenarios A–E (`C01`–`C10`) and capturing all 18 validated PNGs across Core `SIGTERM` restart |
| 14 | `docs/development/DEV-27/stream-9/REPORT.md` | Created | Stream 9 handoff report |

## 2. Acceptance Criteria (`C01`–`C10`) & 18-PNG Mapping

| Criterion | Phase | Verification Coverage | PNG Artifact(s) |
|---|---|---|---|
| `C01` | 1 | Strict CSP, `no-store`, `nosniff`, vendored immutable `telegram-web-app.js`, DEV-25 `/app/owner` + DEV-26 `/app/setup` + DEV-27 `/app/community`, `/app/forms`, `/app/onboarding` SPA routes & live smoke | — |
| `C02` | 1 | Community Home (`comm-alpha` public/rules/personal separation) + `comm-gamma` `UNCONFIGURED` state + persisted Step-Up `COMMUNITY_HOME` description update | `01_community_home_mobile.png`, `02_community_rules_mobile.png` |
| `C03` | 1 | `FormEditorPanel`: inline HTML validation error (`<script>`), RU + EN 4-segment form fill, draft `CREATE` (v1) + CAS `UPDATE` (v2) | `03_form_editor_ru.png`, `04_form_editor_en.png`, `05_form_draft_saved.png` |
| `C04` | 1 | Read-only RU/EN preview (`CR-04.form.preview.v1` leaves `comm-gamma` `UNCONFIGURED`), intent-bound Step-Up publish (`CR-04.form.publish.v1` -> `PUBLISHED v3`), version history list | `06_form_preview.png`, `07_form_publish_confirmation.png`, `08_form_versions.png` |
| `C05` | 1 | `applicant` reads published `comm-gamma` rules, launches onboarding (`CR-04.onboarding.start.v1` -> `IN_PROGRESS`, frozen `v3`, `rules_version=1`, `AccessGrant=NONE`) | `09_onboarding_start.png` |
| `C06` | 1 | `KNOWN` choice selection, server draft save (`CR-04.onboarding.draft.save.v1`), complete browser context teardown & fresh re-authentication, `CR-04.onboarding.resume.v1` preserving saved choice with unchanged `version` & `expires_at` | `10_onboarding_source_choice.png`, `13_onboarding_draft_resumed.png` |
| `C07` | 1 | CAS `409` on stale draft version; publish `v5` (new `ch-partner` choice, same rules body -> `rules_version=1`) preserves `applicant` on frozen `v3` while `applicant_2` gets `v5`; publish `v7` (materially changed rules body -> `rules_version=2`) expires `applicant_2` (`EXPIRED / POLICY_REPLACED`) while `applicant` stays `SUBMITTED` | — |
| `C08` | 1 & 2 | Validation error (`OTHER` without text -> `onb-form-error-summary` focus transition), `OTHER` text + `accepted_rules=true`, `CR-05.source.submit.v1` -> `SUBMITTED`, `AccessGrant=NONE`, `Observation=UNKNOWN`, `OBSERVED_CONTEXT (synthetic)` (`invite-gamma-synth-01`) + `SELF_REPORTED`, `comm-alpha` unobserved route (`UNKNOWN`); Phase 2 after real `genezis-core` `SIGTERM` restart confirms `SUBMITTED` & attribution survive intact in Chromium | `17_onboarding_validation_error.png`, `11_onboarding_other_input.png`, `12_onboarding_rules_acceptance.png`, `14_onboarding_submitted.png` |
| `C09` | 2 | `admin` sees `form-publish-forbidden-notice` and gets `403` on direct `CR-04.form.publish.v1`; `applicant_2` denied (`403`/`404`) reading `applicant`'s submission; `foreign_owner` isolated from `comm-gamma`; `localStorage` & `sessionStorage` verified empty of onboarding answers and secrets | — |
| `C10` | 2 | `320x640` mobile overflow/touch-target/`nav-back` checks, `1280x800` desktop responsive + keyboard `Tab` traversal + OS `prefers-reduced-motion`, EN locale switch (`lang-quick-toggle`, zero Russian leakage / raw i18n keys), Back navigation, CDP offline banner (`onb-status-offline`), all 18 PNGs validated on disk | `15_mobile_320px.png`, `16_desktop_responsive.png`, `18_onboarding_english.png` |

## 3. Static Verification Summary

- **Local Windows Static Audits (no local Node/Cargo/Docker):**
  - LF-only (`0` CR) and `0` tabs across all 14 exclusive files.
  - 100% RU/EN key parity in `i18n/ru.ts` and `i18n/en.ts` `errors` (`i18n/index.ts` untouched).
  - 100% `data-testid` cross-match between `apps/mini-app/e2e/dev27_browser.mjs` and `apps/mini-app/src/**/*.tsx`.
  - Exact 14 `DEV27_*` env vars, 18 PNG filenames, 10 `DEV27_CRITERION_01..10=PASS` markers, `#[test] #[ignore]` (`--include-ignored`), `public_origin: "http://127.0.0.1:8080"`, 14-arg `create_signed_test_release_with_web_dist`, and zero banned Rust/secret/PII patterns verified against `docs/development/DEV-27/run_functional.py`.
- **Live Runtime Execution:** Executes on Linux CI (`dev27-functional`) via `docs/development/DEV-27/run_functional.py`.

## 4. R1 Remediation Update (`B27-01` Live PG Verification & `V27-01` Distinct Screenshot Framing)

- **R1 Base Commit:** `cc5fd0be15ce89818ccae210b9d5f933252b6bfa` (includes S1 `B27-01` shared `StepUpState` synchronization).
- **Exclusive R1 Files Modified (3 files):**
  1. `crates/runtime/tests/dev27_functional.rs` — Added live PostgreSQL `B27-01` parity verification right after Core Instance #1 `SIGTERM` shutdown: queries `dev11_mfa.state` (`id = 'isolated-functional'`, `payload::text`), asserts `>= 1` consumed `CR-01.settings.update.v1` proof and `>= 1` consumed `CR-04.form.publish.v1` proof in `management_ops.proofs`, verifies every consumed DEV-27 proof is synchronized in `step_up.proofs` with `state == "BOUND"`, non-empty `bound_at`, and non-empty `mutation_receipt_id` (zero lingering `"ACTIVE"`), and emits `DEV27_B27_01_STEP_UP_CONSISTENCY=PASS`.
  2. `apps/mini-app/e2e/dev27_browser.mjs` —
     - `B27-01` single-use replay assertions: after `C02` description update succeeds, replays the consumed `descProofId` against `CR-01.settings.update.v1` at the updated community version and asserts `409 INVALID_STATE`; after `C07` draft `v6` is saved, replays the consumed `pub5Proof` against `CR-04.form.publish.v1` (`expected_version=6`) and asserts `409 INVALID_STATE` before minting fresh `pub7Proof`.
     - `V27-01` distinct framing: `07_form_publish_confirmation.png` frames `form-publish-success`; `08_form_versions.png` waits for `form-version-item-v3`, anchors `form-versions-list` directly below sticky `app-header` (`headerBottom`) using `desiredListTop = Math.min(headerBottom + 96, Math.max(headerBottom + 16, window.innerHeight - Math.ceil(v3Rect.height) - 24))`, verifies `form-versions-list` and `form-version-item-v3` visibility between `headerBottom` and `window.innerHeight`, and asserts `shot08.sha256 !== shot07.sha256`. Expected-`409` replay calls (`C02_DESC_REPLAY`, `C07_PUB5_REPLAY`) are wrapped with `ownerPage.allowExpectedNetworkErrors = true` in `try/finally`.
  3. `docs/development/DEV-27/stream-9/REPORT.md` — Documented R1 remediation and verification checks.

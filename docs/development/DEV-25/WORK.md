# DEV-25 Workplan — Mini App Shell & Role Home Screens

- **Target Functions:** `FC-UX-SURFACE`, `FC-UX-ROLE-HOME`, `FC-UX-LOCALE`, `FC-UX-A11Y`, `FC-UX-MOTION` (Roadmap Task #20, active level `FUNCTIONAL_TEST`)
- **Base `main` (`DEV-01..24 = CLOSED_MERGED`):** `a49fa63274b8dc1f443a1866dadb355177b71dba` (`tree d6849473ba2b269d09859f368edf7c5a3e745874`, Core audit `d138eac988100957cc5d58b62aae2e3bd84edabd`, confirming Core CI `47636957414`)
- **Working Branch:** `dev/dev-25-mini-app-shell`
- **Next Planned Merge Milestone:** `DEV-30` (`main` untouched in `DEV-25`)
- **Swarm:** `GENEZIS-Platform ROOT + S1-S10` only (zero subagents, zero extra sessions, strict 1-physical-file = 1-editor).

---

## 1. Stream Ownership Matrix (10 Streams × 10% Initial Weights)

| Stream | Scope & Deliverable | Weight | Exclusive Physical File Ownership |
|---|---|---|---|
| **S1** | Frontend workspace (`Node 22.14.0`, `npm 10.9.2`, `TS 5.7.3`, `React 19.0.0`, `Vite 6.1.0`), pinned `package-lock.json`, vendored Telegram bridge + `vendor-lock.json`, release bundling (`web/` + `static/app/`) | 10% | `apps/mini-app/package.json`, `apps/mini-app/package-lock.json`, `apps/mini-app/tsconfig.json`, `apps/mini-app/vite.config.ts`, `apps/mini-app/index.html`, `apps/mini-app/vendor-lock.json`, `apps/mini-app/public/vendor/telegram-web-app.js`, `crates/runtime/src/core_ops/artifacts.rs`, `apps/core/src/main.rs`, `docs/development/DEV-25/stream-1/NOTES.md` |
| **S2** | Browser Session transport (`CR-02.session.*`, `CR-14.assurance.browser.*`, PG `dev10_identity.*` + `HttpOnly; SameSite=Strict` cookies + CSRF/Origin), static SPA hosting (`/app/`), Telegram WebApp adapter, entry gate & reentry | 10% | `crates/runtime/src/core_ops/browser_session.rs`, `crates/runtime/src/core_ops/http_server.rs`, `crates/runtime/src/core_ops/mod.rs`, `apps/mini-app/src/api/types.ts`, `apps/mini-app/src/api/client.ts`, `apps/mini-app/src/bridge/telegram.ts`, `apps/mini-app/src/state/sessionContext.tsx`, `apps/mini-app/src/screens/EntryGate.tsx`, `apps/mini-app/src/screens/ExternalReentryView.tsx`, `docs/development/DEV-25/stream-2/NOTES.md` |
| **S3** | Server Home projection (`CR-03.home.read.v1`, `CR-03.home.context.v1`, `CR-01.project.{list,read}.v1`, `CR-10.diagnostics.read.v1`, `CR-09.rule.publish.v1`, `CR-01.binding.rotate.v1`), `Action::DiagnosticsRead`, CorePDP preflight | 10% | `crates/runtime/src/authority/model.rs`, `crates/runtime/src/mfa/mod.rs`, `crates/runtime/src/core_ops/home_projection.rs`, `apps/mini-app/src/state/homeContext.tsx`, `docs/development/DEV-25/stream-3/NOTES.md` |
| **S4** | Unified visual design tokens, responsive layout (`320px`..desktop), router, AppShell, shared UI components, unavailable future feature screen | 10% | `apps/mini-app/src/styles/tokens.css`, `apps/mini-app/src/styles/global.css`, `apps/mini-app/src/components/AppShell.tsx`, `apps/mini-app/src/components/ContextSelector.tsx`, `apps/mini-app/src/components/StatusBadge.tsx`, `apps/mini-app/src/components/ActionCard.tsx`, `apps/mini-app/src/screens/UnavailableView.tsx`, `apps/mini-app/src/router.ts`, `apps/mini-app/src/App.tsx`, `apps/mini-app/src/main.tsx`, `docs/development/DEV-25/stream-4/NOTES.md` |
| **S5** | `OwnerHome` & `AdminHome` screens strictly driven by `permitted_actions`, draft/publish separation, diagnostics gate, honest target states | 10% | `apps/mini-app/src/screens/OwnerHome.tsx`, `apps/mini-app/src/screens/AdminHome.tsx`, `docs/development/DEV-25/stream-5/NOTES.md` |
| **S6** | `ModeratorHome` & `MemberApplicantHome` screens strictly driven by `permitted_actions`, separate Community `onboarding`/`grant`/`observation`/`UNCONFIGURED` states | 10% | `apps/mini-app/src/screens/ModeratorHome.tsx`, `apps/mini-app/src/screens/MemberApplicantHome.tsx`, `docs/development/DEV-25/stream-6/NOTES.md` |
| **S7** | Complete RU/EN localization, durable server preferences (`CR-02.preferences.{read,update}.v1`) with absent-row fallback + `version=1` create + CAS, `SettingsView` | 10% | `crates/runtime/src/core_ops/preferences.rs`, `apps/mini-app/src/i18n/ru.ts`, `apps/mini-app/src/i18n/en.ts`, `apps/mini-app/src/i18n/index.ts`, `apps/mini-app/src/state/preferencesContext.tsx`, `apps/mini-app/src/screens/SettingsView.tsx`, `docs/development/DEV-25/stream-7/NOTES.md` |
| **S8** | UI states (`LOADING`, `EMPTY`, `READY`, `ERROR`, `OFFLINE_LIMITED`, `UNKNOWN`), `SafeDialog` focus trap/return, `LiveAnnouncer`, keyboard & `reduced_motion` support | 10% | `apps/mini-app/src/components/StateViews.tsx`, `apps/mini-app/src/components/SafeDialog.tsx`, `apps/mini-app/src/components/LiveAnnouncer.tsx`, `apps/mini-app/src/a11y/focus.ts`, `docs/development/DEV-25/stream-8/NOTES.md` |
| **S9** | Real Chromium CDP browser test harness (`10/10` criteria + 10 real PNG screenshots), Rust `dev25_functional.rs` Core integration, CI runner `run_functional.py` | 10% | `apps/mini-app/e2e/dev25_browser.mjs`, `crates/runtime/tests/dev25_functional.rs`, `docs/development/DEV-25/run_functional.py`, `docs/development/DEV-25/stream-9/NOTES.md` |
| **S10** | Preflight, coverage/visual consistency check, safe-PNG CI adaptation proposal on `dev/dev-25-mini-app-shell`, verbatim safe archival `results/functional-*/*`, `RUN_SUMMARY.md` | 10% | `docs/development/DEV-25/stream-10/PREFLIGHT_REVIEW.md`, `docs/development/DEV-25/stream-10/COVERAGE_MATRIX.md`, `docs/development/DEV-25/stream-10/CI_BROWSER_ARTIFACT_PROPOSAL.md`, `docs/development/DEV-25/stream-10/RUN_SUMMARY.md`, `docs/development/DEV-25/stream-10/results/functional-*/*`, `.github/workflows/functional-test-ci.yml` (branch proposal only), `scripts/ci/run_functional_ci.py` (branch proposal only) |
| **ROOT** | `ENGINEER_PROMPT.txt`, `WORK.md`, `API_SEAMS.md`, integration, dependency checks, `UI_REVIEW_GUIDE.md`, `HANDOFF.md` | — | `docs/development/DEV-25/{ENGINEER_PROMPT.txt,WORK.md,API_SEAMS.md,UI_REVIEW_GUIDE.md,HANDOFF.md}` |

---

## 2. Wave Execution Plan

- **Wave 0 (ROOT):** Create `dev/dev-25-mini-app-shell`, publish `ENGINEER_PROMPT.txt`, `WORK.md`, `API_SEAMS.md`.
- **Wave 1 (`@s1`, `@s3`, `@s7`):** Build frontend workspace + `package-lock.json` + vendored Telegram bridge + `artifacts.rs` bundling; Core Home projection + `Action::DiagnosticsRead` + `MfaState` fields; Core durable preferences + RU/EN i18n + `SettingsView`.
- **Wave 2 (`@s2`, `@s4`, `@s8`):** Core `BrowserSessionService` + HTTP SPA/cookie/CSP/CSRF wiring + frontend API client/Telegram bridge/EntryGate/Reentry; AppShell + design tokens + router; UI state views + SafeDialog + a11y focus & live announcer.
- **Wave 3 (`@s5`, `@s6`):** Role Home screens (`OwnerHome`, `AdminHome`, `ModeratorHome`, `MemberApplicantHome`).
- **Wave 4 (`@s9`, `@s10`):** Chromium CDP e2e (`dev25_browser.mjs`), Rust `dev25_functional.rs`, `run_functional.py`, S10 preflight, visual consistency check, safe CI artifact proposal.
- **Wave 5 (ROOT + S9/S10):** Run GitHub Actions CI (`dev25-functional-01`), fix any issues via owning stream until `10/10 PASS` + `GUI_NOT_RUN=false`, archive verbatim safe evidence, publish `UI_REVIEW_GUIDE.md` & `HANDOFF.md`.

---

## 3. Protected Paths (Zero Edits)

- `Cargo.lock`, `Cargo.toml`, `apps/core/Cargo.toml`, `crates/runtime/Cargo.toml`, `vendor/`
- `docs/d2/v2/`
- `docs/development/DEV-10/migrations/001_isolated_identity_session.sql`, `docs/development/DEV-11/migrations/001_isolated_mfa.sql`
- Historical `docs/development/DEV-01`..`DEV-24` and `docs/auditor/*`
- `origin/main` (`a49fa63274b8dc1f443a1866dadb355177b71dba`)

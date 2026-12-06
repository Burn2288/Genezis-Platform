# GENEZIS-Platform — DEV-25 Engineering Handoff

- **Qualification Task:** Roadmap #20 — Mini App Shell & Role Home Screens (`FC-UX-SURFACE`, `FC-UX-ROLE-HOME`, `FC-UX-LOCALE`, `FC-UX-A11Y`, `FC-UX-MOTION`)
- **Active Qualification Level:** `FUNCTIONAL_TEST`
- **Final Engineering Status:** `READY_FOR_DEV_25_FINAL_INDEPENDENT_AUDIT` (`visual_evidence_available=true`)
- **Working Branch:** `dev/dev-25-mini-app-shell`
- **Accepted Product Base (`main`, `CORE_FIRST_CLOSED_FUNCTIONAL_TEST`, `DEV-01..24 = CLOSED_MERGED`):**
  - Historical Core baseline: `a49fa63274b8dc1f443a1866dadb355177b71dba` (tree `d6849473ba2b269d09859f368edf7c5a3e745874`, Core audit `d138eac988100957cc5d58b62aae2e3bd84edabd`, confirming CI `47636957414`)
  - Infra-updated CI Control Ref (`main`, strictly 2 CI files via owner authorization + Chief Auditor Stage A/B admission): `c77318d9363f99cfdfb9e25bf8cab41a91197348` (tree `6bbc5e58a5ef4e035dc5af2d0b6c61071afaf832`)
  - **Product Merge Integrity:** DEV-25 product branch was NOT merged into `main`. Next planned product merge milestone is `DEV-30`.
- **Final Verified Tested Source Commit:** `a5fd383d92999fc2fe4cd7f95e6e0885e3442719` (tree `f93b1aa5aef1dcd899cefb0a440cba17e7b40531`)
- **Preserved Historical Tested Source (`dev25-functional-07`):** `8a9d4a1c6755fe43cd0e87a3bb7f7973ed28c607` (tree `f1153bb6eadcd00118ded9d755233c7824acacd8`, Run `47663896851`, archived in `results/functional-07/`)
- **Final Confirming CI Run (`dev25-functional-08`):**
  - Run ID: `47674839658` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47674839658`)
  - Job ID: `146162128953` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47674839658/job/146162128953`)
  - Core Artifacts (`15998342557`): `genezis-ci-functional-dev25-functional-08-47674839658-1`
  - Screenshot Artifacts (`15998762068`): `genezis-ci-screenshots-dev25-functional-08-47674839658-1`
- **Final Delivery Note:** Commits after `Tested Source` (`a5fd383d92999fc2fe4cd7f95e6e0885e3442719`) are strictly documentation and verified evidence archival under `docs/development/DEV-25/`; zero executable code, frontend, backend, test harness, lockfile, or runner inputs changed.
- **Verdict Boundary:** Engineering completion is `100%`; independent Chief Auditor `PASS` is NOT self-assigned here and awaits Chief Auditor №9 final visual/functional review.

```text
READY_FOR_DEV_25_FINAL_INDEPENDENT_AUDIT
visual_evidence_available=true
engineering_progress=100
criteria=10/10 PASS
frontend_build=PASS
core_integration=PASS
browser_session=PASS
role_home=PASS
durable_preferences=PASS
browser_gui=PASS
audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST
production_ready=false
achieved_level=NONE
GUI_NOT_RUN=false
TELEGRAM_LIVE_GUI_NOT_RUN=true
```

---

## 1. Progress Summary (Section 28)

`DEV-25 [████████████████████] 100% (Δ +100 п.п. vs DEV-24 closure)`

| Workstream Area | Status | Summary |
|---|---|---|
| **Frontend build (`S1`)** | `PASS` | `apps/mini-app/` (`React 19.0.0`, `TypeScript 5.7.3`, `Vite 6.1.0`), `Node v22.14.0` / `npm 10.9.2` `npm ci --engine-strict`, `tsc --noEmit && vite build`, `0` `.map`, vendored `telegram-web-app.js` (`127770` B, SHA-256 `baa788a6f686f4238db1b82ce8e76470930af7411b18b521ebb95a2c1480a267`), packaged into signed release (`web/` + `static/app/`) & verified (tamper exit `78`). |
| **Core integration (`S1`/`S2`/`S3`)** | `PASS` | Live `--release genezis-core serve --mode all` on TLS `verify-full` PostgreSQL (`dev25_core` blank DB install `9` tables + `DEV-10`/`DEV-11` schemas), `unit-core-ops` & `unit-authority` (`cargo +1.85.0 --locked`) green, `/app/` static + extensionless SPA hosting, `MINI_APP_CSP`, JSON error discipline, SIGTERM clean restart verified. |
| **Browser Session (`S2`)** | `PASS` | Real PostgreSQL `dev10_identity.{internal_identity,provider_binding,session,session_receipt,session_audit}`, HMAC-SHA256 `HttpOnly; SameSite=Strict` `genezis_session` + `genezis_csrf`, Origin/CSRF enforcement (`403 FORBIDDEN`), `CR-02.session.{establish,read,refresh,revoke}.v1`, `CR-14.assurance.browser.{start,complete}.v1` + single-use replay rejection (`409`). |
| **Role Home views (`S3`/`S4`/`S5`/`S6`)** | `PASS` | Live `CR-03.home.{read,context}.v1`, `CR-01.project.{list,read}.v1`, `CR-10.diagnostics.read.v1`, guarded preflight `CR-09.rule.publish.v1`/`CR-01.binding.rotate.v1`; distinct `EntryGate`, `OwnerHome`, `AdminHome`, `ModeratorHome`, `MemberApplicantHome` (member + visitor/applicant), `UnavailableView`, `UnknownRouteView`; strict live `AuthorityState` + delegation subset verification and cross-tenant isolation. |
| **Localization/preferences (`S7`)** | `PASS` | Complete RU/EN parity (`297/297` keys), `CR-02.preferences.{read,update}.v1` backed by `dev11_mfa.{state,audit}`: absent-row fallback returns `version: 1` without DB insert, first save creates `version = 1`, idempotency replay preserves version, stale `expected_version` returns `409 VERSION_CONFLICT`, preferences survive real `genezis-core` SIGTERM restart + CAS `version = 2` update without granting capabilities. |
| **Accessibility/motion (`S8`)** | `PASS` | Narrow `320 CSS px` layout (`scrollWidth <= 320`, `>= 44px` touch targets), `1280x800` desktop responsive layout, keyboard `Tab`/`Escape` focus trap & restoration on `SafeDialog`, `LiveAnnouncer`, non-color icon+text `StatusBadge`, dual `prefers-reduced-motion` + server `reduced_motion=true` (`html[data-reduced-motion="true"]`), and `LOADING`/`EMPTY`/`READY`/`ERROR` (`correlation_id` + retry)/`OFFLINE_LIMITED`/`UNKNOWN` (zero auto-retry). |
| **Browser verification (`S9`/`S10`)** | `PASS` | `dev25-functional-08` (`47674839658`): real headless `Chrome/158.0.8127.88` CDP execution of updated `dev25_browser.mjs` (incl. `C03_BACK_NAV`, `C09_EMPTY`, `C08_KEYBOARD_TAB`, `C08_OS_REDUCED_MOTION`) + `dev25_functional.rs` (`28.42s`), `10/10` criteria `PASS`, all `10` original PNGs published in artifact `15998762068` (`GUI_NOT_RUN=false`, `cleanup_ok=true`), zero secret leaks. |

---

## 2. Ten Mandatory Functional Criteria (`DEV25_CRITERION_01..10`)

| Criterion | Outcome | Verified Evidence & Executed Scenario |
|---|---|---|
| `01` — Build & Actual Mini App | `PASS` | `npm ci --engine-strict`, `tsc --noEmit && vite build`, `0` `.map`, vendored `telegram-web-app.js` SHA-256 `baa788...267`, signed release bundle verified & tamper-checked (exit `78`), `/app/` (`no-store` + CSP), immutable assets, traversal (`400`), missing asset JSON `404`, `0` console/page errors or web-storage secrets in `Chrome/158.0.8127.88`. |
| `02` — Entry & Browser Session | `PASS` | Explicit `SYNTHETIC TEST ADAPTER` badge on loopback; real `CR-02.session.establish.v1` -> `HttpOnly` `genezis_session` + `genezis_csrf` (`SameSite=Strict`) persisted in `dev10_identity.session`; missing/wrong `X-CSRF-Token` & foreign `Origin` return `403`; unauthenticated `/v2` rejected `401`; real `CR-14.assurance.browser.{start,complete}.v1` (`PENDING` -> `CONSUMED`) + `409` replay rejection + `CR-02.session.revoke.v1`. |
| `03` — Role-Free Authority & Diagnostics Gate | `PASS` | Live `Owner` (without `diagnostics.read`) vs `owner_with_diag` vs `Admin` vs cross-tenant `proj-beta` (`403`/`404`) + unauthenticated `/v2/testing/mutate-capability` (`401`); live revoke (`form.publish` removed from UI + `403 FORBIDDEN` on direct contract call) + live delegation-chain grant (`diagnostics.read` appears in UI & loads `200`). |
| `04` — All 5 Role Homes & Visitor | `PASS` | Verified `home-owner` (`proj-alpha` <-> `proj-gamma` switch), `home-admin` (no leaked `binding.rotate`), `home-moderator` (no leaked custody controls), `home-member`, and `home-applicant` (public Visitor `0` permitted actions & authenticated zero-grant Applicant); screenshots `01`..`05` captured (`390x844`). |
| `05` — Community Truthfulness Separation | `PASS` | Seeded `SUBMITTED` + `GRANTED` + `UNKNOWN` + `null observed_at` renders distinct non-conflated badges and no fabricated timestamp; `PRESENT` renders explicit UTC `observed_at`; `UNCONFIGURED` displays explicit unconfigured rules notice and hides `community-rules-box`. |
| `06` — RU/EN Localization & `Back` Navigation | `PASS` | Default RU Cyrillic verified (`0` raw i18n keys), live switch to EN via `SettingsView`, explicit `nav-back` (`window.history.back()`) `/app/settings` -> `/app/owner` + `nav-settings`/`nav-home` verified (`C03_BACK_NAV`), EN Home readback (`0` Cyrillic leakage, `0` raw keys), screenshot `06_ru_en_comparison.png` captured. |
| `07` — Durable Preferences & CAS Across Restart | `PASS` | Absent-row `CR-02.preferences.read.v1` returns fallback `version=1` without inserting row; first save `en` creates persisted `version=1` (NOT `2`); survives full `genezis-core` SIGTERM shutdown + fresh Core instance #2 startup on same `dev25_core` DB; second update `reduced_motion=true` via CAS `expected_version=1` advances to `version=2`; stale `expected_version=1` rejected with `409 VERSION_CONFLICT` (`10_settings_reduced_motion.png`). |
| `08` — Mobile `320px`, Desktop, Keyboard & OS Motion | `PASS` | `320x640` viewport zero horizontal overflow (`scrollWidth <= 320`, `07_mobile_320px.png`) + `>= 44px` touch targets; `1280x800` desktop landmarks (`main#main-content`, `header`), `SafeDialog` `Escape` focus restore, live CDP `Tab` traversal across `>= 3` interactive controls (`C08_KEYBOARD_TAB`), and OS `prefers-reduced-motion: reduce` emulation via `Emulation.setEmulatedMedia` -> `html[data-reduced-motion="true"]` (`C08_OS_REDUCED_MOTION`, `08_desktop_responsive.png`). |
| `09` — UI States (`EMPTY`/`ERROR`/`UNKNOWN`/`OFFLINE`) | `PASS` | Dedicated zero-object `/app/applicant` `EMPTY` state verified (`state-empty` rendered with refresh action; zero `state-error`/`state-unknown`/`state-offline`/`community-status-card`, `C09_EMPTY`); controlled `503` -> localized `state-error` + `corr-dev25-sim-503` + retry; network reset -> `state-unknown` with `0` auto-retries; `Network.emulateNetworkConditions({ offline: true })` -> `state-offline` + safe read-only cached snapshot + empty `permitted_actions` (`09_ui_states_error_offline.png`); online retry recovers `READY`. |
| `10` — Integrated Journey, Honest Unavailability & 10 PNGs | `PASS` | Post-restart `/app/unavailable/project_setup` honest DEV-26 notice, navigation to Home, zero secret leaks in DOM/storage/stdout, `dev25_functional` passed all 10 criteria & published all 10 original Chromium PNGs (`28.42s`, artifact `15998762068`). |

---

## 3. Frontend Build, Toolchain, Core API Contracts & Synthetic Adapters

- **Frontend Stack (`apps/mini-app/`):**
  - `Node.js`: `v22.14.0` (official Linux tarball SHA-256 `69b09dba5c8dcb05c4e4273a4340db1005abeafe3927efda2bc5b249e80437ec`; Windows lockgen ZIP SHA-256 `55b639295920b219bb2acbcfa00f90393a2789095b7323f79475c9f34795f217`)
  - `npm`: `10.9.2` (`npm ci --engine-strict`, `package-lock.json` pinned with 115 packages including Linux native binaries)
  - Frameworks: `react@19.0.0`, `react-dom@19.0.0`, `typescript@5.7.3`, `vite@6.1.0`, `@vitejs/plugin-react@4.3.4` (`base: "/app/"`, `build.sourcemap: false`, zero `.map` files emitted)
  - Vendored Bridge: `apps/mini-app/public/vendor/telegram-web-app.js` -> `/app/vendor/telegram-web-app.js` (`127770` bytes, SHA-256 `baa788a6f686f4238db1b82ce8e76470930af7411b18b521ebb95a2c1480a267`, `vendor-lock.json`)
- **CI Runtime & Browser Versions (`dev25-functional-08`):**
  - `Chrome/158.0.8127.88` (preinstalled headless Chromium on GitHub-hosted `ubuntu-24.04`, driven via pure Node 22.14.0 WebSocket/fetch CDP script `apps/mini-app/e2e/dev25_browser.mjs` at viewports `320x640`, `390x844`, `1280x800`; elapsed `28.42s`)
  - `rustc 1.85.0 (4d91de4e4 2025-02-17)`, `cargo 1.85.0 (d73d2caf9 2024-12-31)` (`--locked`)
  - `postgres:16.8-alpine` (isolated container, blank `dev25_core` DB, TLS `verify-full`)
- **Core Backend API Contracts (`POST /v2/contracts/{childID}`, `X-Contract-Manifest: 2`):**
  - `CR-02.session.establish.v1`, `CR-02.session.read.v1`, `CR-02.session.refresh.v1`, `CR-02.session.revoke.v1`
  - `CR-14.assurance.browser.start.v1`, `CR-14.assurance.browser.complete.v1`
  - `CR-03.home.read.v1`, `CR-03.home.context.v1`, `CR-01.project.list.v1`, `CR-01.project.read.v1`
  - `CR-10.diagnostics.read.v1` (`Action::DiagnosticsRead` added cleanly to `Action::ALL[21]` in `crates/runtime/src/authority/model.rs`)
  - `CR-09.rule.publish.v1`, `CR-01.binding.rotate.v1` (live CorePDP preflight returning `403 FORBIDDEN` or honest `409 INVALID_STATE` / `FUTURE_ROUTE_DEV26`)
  - `CR-02.preferences.read.v1`, `CR-02.preferences.update.v1` (`MfaState::preferences` persisted in `dev11_mfa.{state,audit}`)
- **Synthetic Functional Adapters (Loopback Test Only):**
  - `POST /v2/testing/synthetic-entry`: active strictly when `genezis-core serve --functional-session-adapter` is configured; issues signed short-lived `launch_context` tokens cleanly badged `SYNTHETIC TEST ADAPTER` on loopback hosts (`127.0.0.1` / `localhost`); never sets session cookies or grants capabilities by itself.
  - `POST /v2/testing/seed-home` & `POST /v2/testing/mutate-capability`: fail-closed behind private `X-Functional-Session-Token` adapter secret (never accept browser cookies).
  - Synthetic host-secret custody fallback in `crates/runtime/src/core_ops/browser_session.rs` & `crates/runtime/src/postgres/connection.rs` (`from_synthetic_secret_dsn`): tries strict UID `10001` `SecretResolver::open` first; activates non-symlink `0700`/`0600` same-UID host fallback ONLY when both `environment == "synthetic"` AND `--functional-session-adapter` are active (leaving `crates/runtime/src/secret_resolver/` and production/pilot custody 100% untouched).
  - Browser fault injection in CDP E2E Criterion `09` (`Fetch` 503/connection-reset and `Network.emulateNetworkConditions` offline) used strictly to test failure/offline UI states after live-Core positive journeys (`C01`–`C08`, `C10`) completed against unmocked Core + PostgreSQL.

---

## 4. Verified Screenshots & Fail-Closed Artifact Publication (`dev25-functional-08`)

All 10 real headless Chromium (`Chrome/158.0.8127.88`) PNG screenshots from `dev25-functional-08` (`47674839658`, `Tested Source` `a5fd383d92999fc2fe4cd7f95e6e0885e3442719`) are:
1. Published as original PNGs in GitHub Actions screenshot artifact `15998762068` (`genezis-ci-screenshots-dev25-functional-08-47674839658-1`, `697458` bytes).
2. Recorded with full metadata (`bytes`, `width`, `height`, lowercase `sha256`) inside `CI_RUN_MANIFEST.json["screenshots"]` (artifact `15998342557`) and `functional.stdout.txt`.
3. Archived byte-for-byte in `docs/development/DEV-25/stream-10/results/functional-08/screenshots/` (`01_owner_mobile.png`..`10_settings_reduced_motion.png`), alongside preserved historical `results/functional-07/` (`47663896851`).

Infrastructure controls on `main` (`c77318d9363f99cfdfb9e25bf8cab41a91197348`, `.github/workflows/functional-test-ci.yml` + `scripts/ci/run_functional_ci.py`) enforce fail-closed publication strictly when `GUI_NOT_RUN === false`, `status === "RUNNER_PASSED"`, regular non-symlink PNGs pass allowlist/size/count/CRC-32/IHDR/IDAT/IEND checks with zero `tEXt`/`zTXt`/`iTXt` chunks.

---

## 5. Non-Implemented Future Scope, Deferred Requirements & Protected Paths

- **Honest Non-Implemented Future Milestones (Routed to `UnavailableView`):**
  - `DEV-26`: Full Project/Bot setup & binding lifecycle, full Team & Capability delegation management UI
  - `DEV-27`: Full Onboarding Forms configuration/publication UI, submission & admission lifecycle, RuleSpec editor
  - `DEV-28`: Full Moderation console UI, full Support Ticket center UI, full Profile/Handle management
  - Real Android/iOS Telegram WebView execution (`TELEGRAM_LIVE_GUI_NOT_RUN=true`)
- **Preserved Deferred Requirements (`NEVER PASS` in DEV-25):**
  - `F14-01 = DEFERRED_TO_LATER_FUNCTIONAL_TEST`
  - `F14-02 = DEFERRED_TO_LATER_FUNCTIONAL_TEST`
  - `F17-02 = DEFERRED_TO_LATER_FUNCTIONAL_TEST`
  - `F17-01 = DEFERRED_TO_STANDARD`
- **External Effects & Deployment Restrictions:** `external_effects_enabled=false`, `production_ready=false`, `achieved_level=NONE`, zero real Telegram writes, zero deployments/purchases, zero `DEV-26` start, zero product merges into `main`.
- **Protected Product Paths vs Infra Baseline (`c77318d9363f99cfdfb9e25bf8cab41a91197348`):** `.github/workflows/functional-test-ci.yml`, `scripts/ci/run_functional_ci.py` match `origin/main` (`c77318d9`); `Cargo.lock`, `Cargo.toml`, `apps/core/Cargo.toml`, `crates/runtime/Cargo.toml`, `vendor/`, `docs/d2/v2/`, `docs/development/DEV-10/migrations/*.sql`, `docs/development/DEV-11/migrations/*.sql`, historical `docs/development/DEV-01`..`24`, `docs/auditor/*`, `crates/runtime/src/secret_resolver/` retain `0` product-level changes.
- **Archived Verbatim CI Evidence:** `docs/development/DEV-25/stream-10/results/functional-07/*` (preserved verbatim) and `docs/development/DEV-25/stream-10/results/functional-08/{CI_RUN_MANIFEST.json,RESULT_SUMMARY.json,functional.stdout.txt,screenshots/*.png}`, `docs/development/DEV-25/stream-10/RUN_SUMMARY.md`, `docs/development/DEV-25/stream-10/COVERAGE_MATRIX.md`, and complete CI attempt history `01`..`08`.

---

## 6. Swarm Stream States (`GENEZIS-Platform ROOT + S1-S10`)

| Stream | Role | State |
|---|---|---|
| `s1` | Frontend Workspace (`apps/mini-app/`), Pinned Locks, Vendored Bridge & Signed Web Packaging | `waiting` (IDLE) |
| `s2` | `BrowserSessionService` (`CR-02.session.*`, `CR-14.assurance.*`), HTTP `/app/` SPA Hosting, Bridge & Entry/Reentry | `waiting` (IDLE) |
| `s3` | Server Home Projection (`CR-03.home.*`, `CR-01.project.*`, `CR-10.diagnostics.read.v1`, `Action::DiagnosticsRead`), CorePDP | `waiting` (IDLE) |
| `s4` | Shared Visual Tokens, Responsive `AppShell`, Router, `UnavailableView` & Core Components | `waiting` (IDLE) |
| `s5` | `OwnerHome` & `AdminHome` Screens | `waiting` (IDLE) |
| `s6` | `ModeratorHome` & `MemberApplicantHome` (Member / Visitor / Applicant) Screens | `waiting` (IDLE) |
| `s7` | RU/EN Localization (`297/297` keys), Durable Server Preferences (`CR-02.preferences.*`) & `SettingsView` | `waiting` (IDLE) |
| `s8` | Accessibility, Keyboard/Focus Trap (`SafeDialog`), `LiveAnnouncer`, `reduced_motion`, UI State Views | `waiting` (IDLE) |
| `s9` | Real Chromium CDP Harness (`dev25_browser.mjs`), Rust Core Integration (`dev25_functional.rs`) & `run_functional.py` | `waiting` (IDLE) |
| `s10` | Static Preflight, Coverage Matrix, Safe-PNG CI Proposal & Verbatim CI Evidence Archival | `waiting` (IDLE) |
| `ROOT` | Architecture Seams, Integration, CI Coordination, `UI_REVIEW_GUIDE.md` & `HANDOFF.md` | `IDLE` (awaiting Chief Auditor №9 final visual/functional review) |

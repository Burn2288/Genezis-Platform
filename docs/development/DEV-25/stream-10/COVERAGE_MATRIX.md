# DEV-25 Stream 10 — Functional & Visual Coverage Matrix

- **Target Roadmap Task:** Task #20 — Mini App Shell & Role Home Screens (`FUNCTIONAL_TEST`)
- **Final Audit Readiness:** `READY_FOR_DEV_25_FINAL_INDEPENDENT_AUDIT` | `visual_evidence_available=true`
- **Tested Source Commit:** `a5fd383d92999fc2fe4cd7f95e6e0885e3442719`
- **Tested Source Tree:** `f93b1aa5aef1dcd899cefb0a440cba17e7b40531`
- **Confirming CI Run:** `dev25-functional-08` (`47674839658`, Job `146162128953`, `https://github.com/Burn2288/Genezis-Platform/actions/runs/47674839658`, `RUNNER_PASSED` / `FUNCTIONAL_SCENARIOS_PASSED`, `28.42s`)
- **CI Control Ref (`main`):** `c77318d9363f99cfdfb9e25bf8cab41a91197348` (`tree 6bbc5e58a5ef4e035dc5af2d0b6c61071afaf832`)
- **Published CI Artifacts:** Functional `15998342557` (`genezis-ci-functional-dev25-functional-08-47674839658-1`) | Screenshots `15998762068` (`genezis-ci-screenshots-dev25-functional-08-47674839658-1`, `https://github.com/Burn2288/Genezis-Platform/actions/runs/47674839658/artifacts/15998762068`)
- **Verified Browser & Toolchain:** `Node v22.14.0` (`npm 10.9.2`) | `Chrome/158.0.8127.88` (real headless Chromium CDP) | `rustc/cargo 1.85.0 --locked` | `--release genezis-core` | `postgres:16.8-alpine` (TLS `verify-full`)
- **Governance Flags:** `GUI_NOT_RUN=false` | `TELEGRAM_LIVE_GUI_NOT_RUN=true` | `cleanup_ok=true` | `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST` | `production_ready=false` | `achieved_level=NONE` | `external_effects_enabled=false`

---

## 1. Target Function Coverage (`FC-UX-*`)

| Target Function | Core Rust Contracts & Seams | Frontend Modules & Components | Verification Criteria | Verified CI Status (`47674839658`) |
|---|---|---|---|---|
| `FC-UX-SURFACE` | `core_ops/artifacts.rs` (`create_signed_test_release_with_web_dist`), `core_ops/http_server.rs` (`/app/*` SPA hosting, strict CSP, cache headers, JSON 404), `core_ops/browser_session.rs` (`CR-02.session.{establish,read,refresh,revoke}.v1`, `CR-14.assurance.browser.{start,complete}.v1`, `HttpOnly; SameSite=Strict` cookies, Origin/CSRF) | `apps/mini-app/package.json`, `vite.config.ts`, `index.html`, `public/vendor/telegram-web-app.js`, `src/bridge/telegram.ts`, `src/api/{types,client}.ts`, `src/state/sessionContext.tsx`, `src/router.ts`, `src/components/AppShell.tsx`, `src/screens/{EntryGate,ExternalReentryView,UnavailableView}.tsx` | `C01`, `C02`, `C03` (`C03_BACK_NAV`), `C10` | `PASS` (`dev25-functional-08`) |
| `FC-UX-ROLE-HOME` | `authority/model.rs` (`Action::DiagnosticsRead`, `Action::ALL[21]`), `mfa/mod.rs` (`MfaState::ux_home`), `core_ops/home_projection.rs` (`CR-03.home.read.v1`, `CR-03.home.context.v1`, `CR-01.project.{list,read}.v1`, `CR-10.diagnostics.read.v1`, `CR-09.rule.publish.v1`, `CR-01.binding.rotate.v1`), `/v2/testing/{seed-home,mutate-capability}` | `src/state/homeContext.tsx`, `src/components/{ContextSelector,ActionCard,StatusBadge}.tsx`, `src/screens/{OwnerHome,AdminHome,ModeratorHome,MemberApplicantHome}.tsx` | `C04`, `C05`, `C06`, `C10` | `PASS` (`dev25-functional-08`) |
| `FC-UX-LOCALE` | `mfa/mod.rs` (`MfaState::preferences`), `core_ops/preferences.rs` (`CR-02.preferences.{read,update}.v1` absent-row fallback + `version=1` create + CAS + idempotency replay + `GLOBAL_OWNER` server-derived owner) | `src/i18n/{index,ru,en}.ts` (`297` paired keys), `src/state/preferencesContext.tsx`, `src/screens/SettingsView.tsx`, `src/components/AppShell.tsx` (`lang-quick-toggle`) | `C07`, `C10` | `PASS` (`dev25-functional-08`) |
| `FC-UX-A11Y` | Safe localized error envelopes (`code`, `correlation_id`, `retryable`), non-color status semantics | `src/styles/{tokens,global}.css` (`320px` zero-overflow, `44px` touch targets, `:focus-visible`, safe-area insets), `src/a11y/focus.ts`, `src/components/{SafeDialog,LiveAnnouncer,StateViews,StatusBadge}.tsx` | `C08` (`C09_EMPTY`), `C09` (`C08_KEYBOARD_TAB`), `C10` | `PASS` (`dev25-functional-08`) |
| `FC-UX-MOTION` | `core_ops/preferences.rs` (`reduced_motion: bool` persisted across restarts, CAS version bump, zero capability side effects) | `src/styles/{tokens,global}.css` (`@media (prefers-reduced-motion: reduce)` + `html[data-reduced-motion="true"]`), `src/state/preferencesContext.tsx`, `src/screens/SettingsView.tsx` (`reduced-motion-toggle`) | `C07`, `C09` (`C08_OS_REDUCED_MOTION` + durable server `reduced_motion`), `C10` | `PASS` (`dev25-functional-08`) |

---

## 2. Ten Mandatory Original `ENGINEER_PROMPT` §23 Functional Criteria (`01`–`10`)

| Original §23 Criterion | Core Rust Contracts Exercised | Frontend Screens & `data-testid` Hooks | S9 Chromium CDP & Rust Integration Assertions Verified in `47674839658` | Verified Status |
|---|---|---|---|---|
| `Criterion 01` — Build & Actual Mini App | `create_signed_test_release_with_web_dist`, `genezis-core artifact verify` (valid exit `0`, tampered `web/index.html` exit `78`), `http_server.rs` (`/app/`, `/app/settings`, `/app/assets/*`, `/app/vendor/telegram-web-app.js`, `/v2/*`) | `index.html`, `App.tsx`, `AppShell.tsx` | `npm ci --engine-strict` + `npm run build` (`0` `.map`), `/app/` HTTP `200`, `0` console/page errors, extensionless `/app/settings` `200`, missing asset `404` JSON, `genezis_session` absent from `document.cookie`, `0` secrets in storage | `PASS` |
| `Criterion 02` — Entry & Browser Session | `POST /v2/testing/synthetic-entry`, `CR-02.session.{establish,read,refresh,revoke}.v1`, `CR-14.assurance.browser.{start,complete}.v1`, `CR-03.home.context.v1` unauth `401`, CSRF/Origin `403` | `EntryGate.tsx` (`entry-card`, `persona-select`, `entry-submit-btn`, `tg-adapter-badge`, `logout-btn`), `ExternalReentryView.tsx` (`reentry-start-btn`, `reentry-complete-btn`, `reentry-status`) | Real PG `dev10_identity.session` + `HttpOnly; SameSite=Strict` cookies; spoofed role/UID denied; missing CSRF / wrong Origin -> `403`; reentry `PENDING` -> server ACK -> `CR-02.session.read.v1`; refresh & revoke clear protected view | `PASS` |
| `Criterion 03` — App Shell & Navigation | Extensionless SPA reload on `/app/*` (`no-store` + CSP) | `AppShell.tsx` (`app-header`, `nav-home`, `nav-settings`, `nav-back`), `router.ts`, `UnavailableView.tsx` (`UnknownRouteView`) | Responsive nav, **`C03_BACK_NAV` actual Back navigation** (`/app/settings` -> click `nav-back` -> `window.history.back()` -> `/app/owner` `home-owner` + `nav-settings` -> `settings-view` -> `nav-home` -> `home-owner`), reload route restoration, `/app/unavailable/project_setup` honest unavailable view, `/app/unknown-route-xyz` localized unknown route view | `PASS` |
| `Criterion 04` — Owner & Admin Home | `CR-03.home.read.v1`, `CR-03.home.context.v1`, `CR-01.project.{list,read}.v1`, `CR-10.diagnostics.read.v1`, `CR-09.rule.publish.v1`, `CR-01.binding.rotate.v1` | `OwnerHome.tsx` (`home-owner`), `AdminHome.tsx` (`home-admin`), `permitted-actions-list`, `action-card-<command_id>`, `diagnostics-panel`, `SafeDialog` (`safe-dialog`) | Owner & `owner_with_diag` independent `diagnostics-panel` gating; Admin lacks owner-only `binding.rotate`/`capability.invite`; guarded preflight returns honest `409 INVALID_STATE` (no fake success) | `PASS` |
| `Criterion 05` — Moderator & Member/Applicant Home | `CR-03.home.read.v1` (authenticated scoped + public visitor), `CR-03.home.context.v1` | `ModeratorHome.tsx` (`home-moderator`), `MemberApplicantHome.tsx` (`home-member`, `home-applicant`, `community-status-card`, `publication-state-badge`, `onboarding-state-badge`, `grant-state-badge`, `observation-state-badge`, `observed-at-text`) | Scoped moderator actions without owner controls; separate onboarding (`NOT_STARTED`/`IN_PROGRESS`/`SUBMITTED`/`EXPIRED`), grant (`NONE`..`REVOKED`), observation (`PRESENT`/`ABSENT`/`UNKNOWN`), `UNCONFIGURED` vs `PUBLISHED`, no false membership claim | `PASS` |
| `Criterion 06` — Authority Changes & Scoped Visibility | `POST /v2/testing/mutate-capability` (`X-Functional-Session-Token` only), `CR-03.home.read.v1`, `CR-10.diagnostics.read.v1` (`403`), `CR-09.rule.publish.v1` (`403`) | `homeContext.tsx`, `ContextSelector.tsx` (`context-selector`), role Home screens | Server capability grant/revoke (honoring CorePDP delegation subset chain) updates Home actions; stale/revoked direct call rejected `403 FORBIDDEN`; account/project context switch clears previous cached data | `PASS` |
| `Criterion 07` — RU/EN & Durable Preferences | `CR-02.preferences.read.v1` (absent row -> virtual `version=1`, no DB write), `CR-02.preferences.update.v1` (first save `expected_version=1` -> persisted `version=1`; CAS `1 -> 2`; stale `409 VERSION_CONFLICT`; same-key replay) | `SettingsView.tsx` (`locale-ru-btn`, `locale-en-btn`, `reduced-motion-toggle`, `preferences-save-btn`, `preferences-version`, `preferences-status`), `AppShell.tsx` (`lang-quick-toggle`), `i18n/{ru,en}.ts` | Phase 1: RU -> EN first save (`version=1`), verify PG persistence; Phase 2 (after full Core SIGTERM & restart): readback `EN` `version=1`, save durable server `reduced_motion=true` (`version=2`), verify capabilities unchanged | `PASS` |
| `Criterion 08` — UI States & Error Recovery | Contract error envelopes (`correlation_id`, `retryable`), browser network emulation (offline / timeout / server 503) | `StateViews.tsx` (`state-loading`, `state-empty`, `state-error`, `error-correlation-id`, `state-retry-btn`, `state-offline`, `state-unknown`), `LiveAnnouncer.tsx` (`live-announcer`) | Verified `LOADING`, **`C09_EMPTY` actual `EMPTY` state with zero objects** (fresh unauthenticated `/app/applicant` -> `state-empty` localized, zero raw i18n keys, `state-error`/`state-unknown`/`state-offline`/`community-status-card` all absent + refresh button preserves `state-empty`), `READY`, `ERROR` (localized + correlation ID + retry), `OFFLINE_LIMITED` (read-only safe summary, mutations disabled), and `UNKNOWN` (no auto-retry) | `PASS` |
| `Criterion 09` — Mobile A11y & Reduced Motion | `CR-02.preferences.update.v1` (`reduced_motion=true`) | `tokens.css`, `global.css`, `a11y/focus.ts`, `SafeDialog.tsx` (`dialog-close-btn`), `StatusBadge.tsx` | `320x640` zero horizontal overflow (`scrollWidth <= innerWidth`), `>= 44px` touch targets, **`C08_KEYBOARD_TAB` real CDP `Tab` navigation** (`lang-quick-toggle` + 4 real `Input.dispatchKeyEvent` `Tab` presses staying on `>= 3` distinct interactive controls, never `BODY`/`HTML`), dialog focus trap & return on Escape/Close, non-color badges, **`C08_OS_REDUCED_MOTION` real CDP `Emulation.setEmulatedMedia` `prefers-reduced-motion: reduce` -> `matchMedia` & `html[data-reduced-motion="true"]` + reset** AND **durable server `reduced_motion=true` across Core restart** | `PASS` |
| `Criterion 10` — Integrated Browser Journey & Visual Quality | Full `--release genezis-core` + TLS `verify-full` PG across SIGTERM restart + `cargo test --lib core_ops::` + `authority::` | All DEV-25 routes, screens, and unified visual system | End-to-end journey across Phase 1 & Phase 2, all 10 verified & published real Chromium PNG screenshots (`01`..`10`, Artifact `15998762068`), `GUI_NOT_RUN=false`, `external_effects_enabled=false`, `cleanup_ok=true`, `visual_evidence_available=true` | `PASS` |

---

## 3. Published & Archived Original Chromium Screenshots (`dev25-functional-08`, Artifact `15998762068`)

All 10 original PNG files are archived verbatim under `docs/development/DEV-25/stream-10/results/functional-08/screenshots/` and published on GitHub Actions Artifact `15998762068` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47674839658/artifacts/15998762068`), with `10/10` exact match across disk, `CI_RUN_MANIFEST.json`, and `functional.stdout.txt`:

| # | Filename | Actual Dimensions | Bytes | SHA-256 (lowercase) | Target Screen / Verification | Criteria |
|---|---|---|---:|---|---|---|
| 1 | `01_owner_mobile.png` | `390x844` | `69057` | `a179afe49ce951082597449dbe518f6b886dc2ae7f82136554749673d1d2d12c` | `OwnerHome` (`home-owner`) on mobile with live `permitted_actions` | `C04`, `C10` |
| 2 | `02_admin_mobile.png` | `390x844` | `66897` | `742850ee7ddcb44aabb8bc0c8130528627eff06df85ce41542b517de24afc8a6` | `AdminHome` (`home-admin`) without owner-only actions, draft/publish separation | `C04`, `C10` |
| 3 | `03_moderator_mobile.png` | `390x844` | `75472` | `201726d614b693c0fd66eababbded8848f2b9abf0589eae90a17419e39911959` | `ModeratorHome` (`home-moderator`) scoped review & moderation actions | `C05`, `C10` |
| 4 | `04_member_mobile.png` | `390x844` | `77736` | `6d468306e369ae42cf59fdbf9c288844fe3fd1871bcf51e9b2cbd5b2737b0ba1` | `MemberApplicantHome` (`home-member`) with separate onboarding/grant/observation badges | `C05`, `C10` |
| 5 | `05_applicant_visitor_mobile.png` | `390x844` | `65723` | `518ed2dc16bfe8fe9fe4a277c73dfca70574cf7016e2c53313008f2015488c3c` | `MemberApplicantHome` (`home-applicant`) public visitor / unconfigured-vs-published honesty | `C05`, `C10` |
| 6 | `06_ru_en_comparison.png` | `390x844` | `67067` | `17bf7268292e76504b1e259551702435be6a270bd37e86215e4a265c40faca20` | Localized RU/EN comparison after switching language via `CR-02.preferences.update.v1` | `C07`, `C10` |
| 7 | `07_mobile_320px.png` | `320x640` | `51202` | `183e46e90f67efac0713c83e7424322fa6b20fff91cb74dfe855238a431a0e4d` | Narrow `320px` mobile layout proving zero horizontal scroll & readable controls | `C09`, `C10` |
| 8 | `08_desktop_responsive.png` | `1280x800` | `94612` | `44ccc06576615f46ce2874bfecc4cc58d7320e25bd306da2fc7ee5f7ada08337` | Desktop responsive container (`max-width: 720px` centered editorial layout) | `C04`, `C10` |
| 9 | `09_ui_states_error_offline.png` | `390x844` | `75627` | `59444be2fa7aadc0743b08246058b434c2358ed0e6a483fda4ae7185693a4ae2` | Representative `ERROR` / `OFFLINE_LIMITED` UI state view | `C08`, `C10` |
| 10 | `10_settings_reduced_motion.png` | `390x844` | `72618` | `293127da1418ae7e00a487c4143a048e98fcf6c77f23d600bf2fd8e7a0a58d4e` | `SettingsView` after Core restart showing persisted `EN`, `version=2`, `reduced_motion=true` | `C07`, `C09`, `C10` |

---

## 4. Honest Non-Implemented Future UI Routes & Preserved Deferred Items

### 4.1 Future Roadmap Routes (NOT Implemented in DEV-25)

All future feature routes below render honest `UnavailableView` (`/app/unavailable/:feature`) or server-guarded `409 INVALID_STATE` preflight notices without fake success:
- `project_setup` — Project/BYOB configuration & token rotation forms (`DEV-26`)
- `team_management` — Team invitations, role delegation & capability editor (`DEV-26`)
- `onboarding_forms` — Full community onboarding form builder & submission lifecycle (`DEV-27`)
- `moderation_console` — Full RuleSpec editor, moderation console & Support Center (`DEV-28`)
- Real Android/iOS Telegram WebView execution — `TELEGRAM_LIVE_GUI_NOT_RUN=true` (Chromium CDP verifies browser shell & vendored bridge only, not native Telegram mobile WebViews).

### 4.2 Preserved Deferred Items (Explicitly Without `PASS`)

| Item ID | Classification | Status in DEV-25 |
|---|---|---|
| `F14-01` | BYOB follow-up from DEV-14 | `DEFERRED_TO_LATER_FUNCTIONAL_TEST` |
| `F14-02` | BYOB follow-up from DEV-14 | `DEFERRED_TO_LATER_FUNCTIONAL_TEST` |
| `F17-02` | Effect Outbox follow-up from DEV-17 | `DEFERRED_TO_LATER_FUNCTIONAL_TEST` |
| `F17-01` | Effect Outbox standard/production item from DEV-17 | `DEFERRED_TO_STANDARD` |

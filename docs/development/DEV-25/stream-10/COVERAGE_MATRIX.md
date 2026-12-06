# DEV-25 Stream 10 — Functional & Visual Coverage Matrix

- **Target Roadmap Task:** Task #20 — Mini App Shell & Role Home Screens (`FUNCTIONAL_TEST`)
- **Audited Source Base:** `da92c9fff0ef350f1d3c6786415ff70250aea200` (`tree 47e70950d2afef020ebdadabc0723c672230cf47`)
- **Live Browser CI Status:** `NOT_RUN` (awaiting Wave 4 S9 merge + `dev25-functional-01` execution on GitHub Actions `--ref main`)
- **Governance Flags:** `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST` | `production_ready=false` | `achieved_level=NONE` | `external_effects_enabled=false` | `TELEGRAM_LIVE_GUI_NOT_RUN=true` | `main_unchanged=true`

---

## 1. Target Function Coverage (`FC-UX-*`)

| Target Function | Core Rust Contracts & Seams | Frontend Modules & Components | Verification Criteria | Pre-CI Status |
|---|---|---|---|---|
| `FC-UX-SURFACE` | `core_ops/artifacts.rs` (`create_signed_test_release_with_web_dist`), `core_ops/http_server.rs` (`/app/*` SPA hosting, strict CSP, cache headers, JSON 404), `core_ops/browser_session.rs` (`CR-02.session.{establish,read,refresh,revoke}.v1`, `CR-14.assurance.browser.{start,complete}.v1`, `HttpOnly; SameSite=Strict` cookies, Origin/CSRF) | `apps/mini-app/package.json`, `vite.config.ts`, `index.html`, `public/vendor/telegram-web-app.js`, `src/bridge/telegram.ts`, `src/api/{types,client}.ts`, `src/state/sessionContext.tsx`, `src/router.ts`, `src/components/AppShell.tsx`, `src/screens/{EntryGate,ExternalReentryView,UnavailableView}.tsx` | `C01`, `C02`, `C03`, `C10` | `STATIC_READY` / `CI_NOT_RUN` |
| `FC-UX-ROLE-HOME` | `authority/model.rs` (`Action::DiagnosticsRead`, `Action::ALL[21]`), `mfa/mod.rs` (`MfaState::ux_home`), `core_ops/home_projection.rs` (`CR-03.home.read.v1`, `CR-03.home.context.v1`, `CR-01.project.{list,read}.v1`, `CR-10.diagnostics.read.v1`, `CR-09.rule.publish.v1`, `CR-01.binding.rotate.v1`), `/v2/testing/{seed-home,mutate-capability}` | `src/state/homeContext.tsx`, `src/components/{ContextSelector,ActionCard,StatusBadge}.tsx`, `src/screens/{OwnerHome,AdminHome,ModeratorHome,MemberApplicantHome}.tsx` | `C04`, `C05`, `C06`, `C10` | `STATIC_READY` / `CI_NOT_RUN` |
| `FC-UX-LOCALE` | `mfa/mod.rs` (`MfaState::preferences`), `core_ops/preferences.rs` (`CR-02.preferences.{read,update}.v1` absent-row fallback + `version=1` create + CAS + idempotency replay + `GLOBAL_OWNER` server-derived owner) | `src/i18n/{index,ru,en}.ts` (`297` paired keys), `src/state/preferencesContext.tsx`, `src/screens/SettingsView.tsx`, `src/components/AppShell.tsx` (`lang-quick-toggle`) | `C07`, `C10` | `STATIC_READY` / `CI_NOT_RUN` |
| `FC-UX-A11Y` | Safe localized error envelopes (`code`, `correlation_id`, `retryable`), non-color status semantics | `src/styles/{tokens,global}.css` (`320px` zero-overflow, `44px` touch targets, `:focus-visible`, safe-area insets), `src/a11y/focus.ts`, `src/components/{SafeDialog,LiveAnnouncer,StateViews,StatusBadge}.tsx` | `C08`, `C09`, `C10` | `STATIC_READY` / `CI_NOT_RUN` |
| `FC-UX-MOTION` | `core_ops/preferences.rs` (`reduced_motion: bool` persisted across restarts, CAS version bump, zero capability side effects) | `src/styles/{tokens,global}.css` (`@media (prefers-reduced-motion: reduce)` + `html[data-reduced-motion="true"]`), `src/state/preferencesContext.tsx`, `src/screens/SettingsView.tsx` (`reduced-motion-toggle`) | `C07`, `C09`, `C10` | `STATIC_READY` / `CI_NOT_RUN` |

---

## 2. Ten Mandatory Functional Criteria (`DEV25_CRITERION_01..10`)

| Criterion | Core Rust Contracts Exercised | Frontend Screens & `data-testid` Hooks | S9 Chromium CDP & Rust Integration Assertions | Pre-CI Status |
|---|---|---|---|---|
| `DEV25_CRITERION_01` — Build & Actual Mini App | `create_signed_test_release_with_web_dist`, `genezis-core artifact verify` (valid exit `0`, tampered `web/index.html` exit `78`), `http_server.rs` (`/app/`, `/app/settings`, `/app/assets/*`, `/app/vendor/telegram-web-app.js`, `/v2/*`) | `index.html`, `App.tsx`, `AppShell.tsx` | `npm ci --engine-strict` + `npm run build` (`0` `.map`), `/app/` HTTP `200`, `0` console/page errors, extensionless `/app/settings` `200`, missing asset `404` JSON, `genezis_session` absent from `document.cookie`, `0` secrets in storage | `NOT_RUN` |
| `DEV25_CRITERION_02` — Entry & Browser Session | `POST /v2/testing/synthetic-entry`, `CR-02.session.{establish,read,refresh,revoke}.v1`, `CR-14.assurance.browser.{start,complete}.v1`, `CR-03.home.context.v1` unauth `401`, CSRF/Origin `403` | `EntryGate.tsx` (`entry-card`, `persona-select`, `entry-submit-btn`, `tg-adapter-badge`, `logout-btn`), `ExternalReentryView.tsx` (`reentry-start-btn`, `reentry-complete-btn`, `reentry-status`) | Real PG `dev10_identity.session` + `HttpOnly; SameSite=Strict` cookies; spoofed role/UID denied; missing CSRF / wrong Origin -> `403`; reentry `PENDING` -> server ACK -> `CR-02.session.read.v1`; refresh & revoke clear protected view | `NOT_RUN` |
| `DEV25_CRITERION_03` — App Shell & Navigation | Extensionless SPA reload on `/app/*` (`no-store` + CSP) | `AppShell.tsx` (`app-header`, `nav-home`, `nav-settings`, `nav-back`), `router.ts`, `UnavailableView.tsx` (`UnknownRouteView`) | Responsive nav, Browser Back + reload route restoration, `/app/unavailable/project_setup` honest unavailable view, `/app/unknown-route-xyz` localized unknown route view | `NOT_RUN` |
| `DEV25_CRITERION_04` — Owner & Admin Home | `CR-03.home.read.v1`, `CR-03.home.context.v1`, `CR-01.project.{list,read}.v1`, `CR-10.diagnostics.read.v1`, `CR-09.rule.publish.v1`, `CR-01.binding.rotate.v1` | `OwnerHome.tsx` (`home-owner`), `AdminHome.tsx` (`home-admin`), `permitted-actions-list`, `action-card-<command_id>`, `diagnostics-panel`, `SafeDialog` (`safe-dialog`) | Owner & `owner_with_diag` independent `diagnostics-panel` gating; Admin lacks owner-only `binding.rotate`/`capability.invite`; guarded preflight returns honest `409 INVALID_STATE` (no fake success) | `NOT_RUN` |
| `DEV25_CRITERION_05` — Moderator & Member/Applicant Home | `CR-03.home.read.v1` (authenticated scoped + public visitor), `CR-03.home.context.v1` | `ModeratorHome.tsx` (`home-moderator`), `MemberApplicantHome.tsx` (`home-member`, `home-applicant`, `community-status-card`, `publication-state-badge`, `onboarding-state-badge`, `grant-state-badge`, `observation-state-badge`, `observed-at-text`) | Scoped moderator actions without owner controls; separate onboarding (`NOT_STARTED`/`IN_PROGRESS`/`SUBMITTED`/`EXPIRED`), grant (`NONE`..`REVOKED`), observation (`PRESENT`/`ABSENT`/`UNKNOWN`), `UNCONFIGURED` vs `PUBLISHED`, no false membership claim | `NOT_RUN` |
| `DEV25_CRITERION_06` — Authority Changes & Scoped Visibility | `POST /v2/testing/mutate-capability` (`X-Functional-Session-Token` only), `CR-03.home.read.v1`, `CR-10.diagnostics.read.v1` (`403`), `CR-09.rule.publish.v1` (`403`) | `homeContext.tsx`, `ContextSelector.tsx` (`context-selector`), role Home screens | Server capability grant/revoke updates Home actions; stale/revoked direct call rejected `403 FORBIDDEN`; account/project context switch clears previous cached data | `NOT_RUN` |
| `DEV25_CRITERION_07` — RU/EN & Durable Preferences | `CR-02.preferences.read.v1` (absent row -> virtual `version=1`, no DB write), `CR-02.preferences.update.v1` (first save `expected_version=1` -> persisted `version=1`; CAS `1 -> 2`; stale `409 VERSION_CONFLICT`; same-key replay) | `SettingsView.tsx` (`locale-ru-btn`, `locale-en-btn`, `reduced-motion-toggle`, `preferences-save-btn`, `preferences-version`, `preferences-status`), `AppShell.tsx` (`lang-quick-toggle`), `i18n/{ru,en}.ts` | Phase 1: RU -> EN first save (`version=1`), verify PG persistence; Phase 2 (after full Core SIGTERM & restart): readback `EN` `version=1`, save `reduced_motion=true` (`version=2`), verify capabilities unchanged | `NOT_RUN` |
| `DEV25_CRITERION_08` — UI States & Error Recovery | Contract error envelopes (`correlation_id`, `retryable`), browser network emulation (offline / timeout / server 503) | `StateViews.tsx` (`state-loading`, `state-empty`, `state-error`, `error-correlation-id`, `state-retry-btn`, `state-offline`, `state-unknown`), `LiveAnnouncer.tsx` (`live-announcer`) | Verify `LOADING`, `EMPTY`, `READY`, `ERROR` (localized + correlation ID + retry), `OFFLINE_LIMITED` (read-only safe summary, mutations disabled), and `UNKNOWN` (no auto-retry) | `NOT_RUN` |
| `DEV25_CRITERION_09` — Mobile A11y & Reduced Motion | `CR-02.preferences.update.v1` (`reduced_motion=true`) | `tokens.css`, `global.css`, `a11y/focus.ts`, `SafeDialog.tsx` (`dialog-close-btn`), `StatusBadge.tsx` | `320x640` zero horizontal overflow (`scrollWidth <= innerWidth`), `>= 44px` touch targets, keyboard Tab + `:focus-visible`, dialog focus trap & return on Escape/Close, non-color badges, CDP `prefers-reduced-motion: reduce` + `html[data-reduced-motion="true"]` | `NOT_RUN` |
| `DEV25_CRITERION_10` — Integrated Browser Journey & Visual Quality | Full `--release genezis-core` + TLS `verify-full` PG across SIGTERM restart + `cargo test --lib core_ops::` + `authority::` | All DEV-25 routes, screens, and unified visual system | End-to-end journey across Phase 1 & Phase 2, all 10 verified real PNG screenshots (`01`..`10`), `GUI_NOT_RUN=false`, `external_effects_enabled=false`, `cleanup_ok=true` | `NOT_RUN` |

---

## 3. Required Real Browser Screenshots (10 PNGs)

| # | Filename | Viewport | Target Screen / Verification | Criteria |
|---|---|---|---|---|
| 1 | `01_owner_mobile.png` | `390x844` | `OwnerHome` (`home-owner`) on mobile with live `permitted_actions` | `C04`, `C10` |
| 2 | `02_admin_mobile.png` | `390x844` | `AdminHome` (`home-admin`) without owner-only actions, draft/publish separation | `C04`, `C10` |
| 3 | `03_moderator_mobile.png` | `390x844` | `ModeratorHome` (`home-moderator`) scoped review & moderation actions | `C05`, `C10` |
| 4 | `04_member_mobile.png` | `390x844` | `MemberApplicantHome` (`home-member`) with separate onboarding/grant/observation badges | `C05`, `C10` |
| 5 | `05_applicant_visitor_mobile.png` | `390x844` | `MemberApplicantHome` (`home-applicant`) public visitor / unconfigured-vs-published honesty | `C05`, `C10` |
| 6 | `06_ru_en_comparison.png` | `390x844` | Localized RU/EN comparison after switching language via `CR-02.preferences.update.v1` | `C07`, `C10` |
| 7 | `07_mobile_320px.png` | `320x640` | Narrow `320px` mobile layout proving zero horizontal scroll & readable controls | `C09`, `C10` |
| 8 | `08_desktop_responsive.png` | `1280x800` | Desktop responsive container (`max-width: 720px` centered editorial layout) | `C04`, `C10` |
| 9 | `09_ui_states_error_empty.png` | `390x844` | Representative `ERROR` / `EMPTY` / `OFFLINE_LIMITED` / `UNKNOWN` UI state view | `C08`, `C10` |
| 10 | `10_settings_reduced_motion.png` | `390x844` | `SettingsView` after Core restart showing persisted `EN`, `version=2`, `reduced_motion=true` | `C07`, `C09`, `C10` |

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

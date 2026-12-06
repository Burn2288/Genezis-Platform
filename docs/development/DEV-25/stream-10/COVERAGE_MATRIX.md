# DEV-25 Stream 10 — Functional & Visual Coverage Matrix

- **Target Roadmap Task:** Task #20 — Mini App Shell & Role Home Screens (`FUNCTIONAL_TEST`)
- **Tested Source Commit:** `8a9d4a1c6755fe43cd0e87a3bb7f7973ed28c607`
- **Tested Source Tree:** `f1153bb6eadcd00118ded9d755233c7824acacd8`
- **Confirming CI Run:** `dev25-functional-07` (`47663896851`, `https://github.com/Burn2288/Genezis-Platform/actions/runs/47663896851`, `RUNNER_PASSED` / `FUNCTIONAL_SCENARIOS_PASSED`, `24.91s`)
- **Verified Browser & Toolchain:** `Node v22.14.0` (`npm 10.9.2`) | `Chrome/158.0.8127.88` (real headless Chromium CDP) | `rustc/cargo 1.85.0 --locked` | `--release genezis-core` | `postgres:16.8-alpine` (TLS `verify-full`)
- **Governance Flags:** `GUI_NOT_RUN=false` | `TELEGRAM_LIVE_GUI_NOT_RUN=true` | `cleanup_ok=true` | `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST` | `production_ready=false` | `achieved_level=NONE` | `external_effects_enabled=false` | `main_unchanged=true`

---

## 1. Target Function Coverage (`FC-UX-*`)

| Target Function | Core Rust Contracts & Seams | Frontend Modules & Components | Verification Criteria | Verified CI Status (`47663896851`) |
|---|---|---|---|---|
| `FC-UX-SURFACE` | `core_ops/artifacts.rs` (`create_signed_test_release_with_web_dist`), `core_ops/http_server.rs` (`/app/*` SPA hosting, strict CSP, cache headers, JSON 404), `core_ops/browser_session.rs` (`CR-02.session.{establish,read,refresh,revoke}.v1`, `CR-14.assurance.browser.{start,complete}.v1`, `HttpOnly; SameSite=Strict` cookies, Origin/CSRF) | `apps/mini-app/package.json`, `vite.config.ts`, `index.html`, `public/vendor/telegram-web-app.js`, `src/bridge/telegram.ts`, `src/api/{types,client}.ts`, `src/state/sessionContext.tsx`, `src/router.ts`, `src/components/AppShell.tsx`, `src/screens/{EntryGate,ExternalReentryView,UnavailableView}.tsx` | `C01`, `C02`, `C03`, `C10` | `PASS` (`dev25-functional-07`) |
| `FC-UX-ROLE-HOME` | `authority/model.rs` (`Action::DiagnosticsRead`, `Action::ALL[21]`), `mfa/mod.rs` (`MfaState::ux_home`), `core_ops/home_projection.rs` (`CR-03.home.read.v1`, `CR-03.home.context.v1`, `CR-01.project.{list,read}.v1`, `CR-10.diagnostics.read.v1`, `CR-09.rule.publish.v1`, `CR-01.binding.rotate.v1`), `/v2/testing/{seed-home,mutate-capability}` | `src/state/homeContext.tsx`, `src/components/{ContextSelector,ActionCard,StatusBadge}.tsx`, `src/screens/{OwnerHome,AdminHome,ModeratorHome,MemberApplicantHome}.tsx` | `C04`, `C05`, `C06`, `C10` | `PASS` (`dev25-functional-07`) |
| `FC-UX-LOCALE` | `mfa/mod.rs` (`MfaState::preferences`), `core_ops/preferences.rs` (`CR-02.preferences.{read,update}.v1` absent-row fallback + `version=1` create + CAS + idempotency replay + `GLOBAL_OWNER` server-derived owner) | `src/i18n/{index,ru,en}.ts` (`297` paired keys), `src/state/preferencesContext.tsx`, `src/screens/SettingsView.tsx`, `src/components/AppShell.tsx` (`lang-quick-toggle`) | `C07`, `C10` | `PASS` (`dev25-functional-07`) |
| `FC-UX-A11Y` | Safe localized error envelopes (`code`, `correlation_id`, `retryable`), non-color status semantics | `src/styles/{tokens,global}.css` (`320px` zero-overflow, `44px` touch targets, `:focus-visible`, safe-area insets), `src/a11y/focus.ts`, `src/components/{SafeDialog,LiveAnnouncer,StateViews,StatusBadge}.tsx` | `C08`, `C09`, `C10` | `PASS` (`dev25-functional-07`) |
| `FC-UX-MOTION` | `core_ops/preferences.rs` (`reduced_motion: bool` persisted across restarts, CAS version bump, zero capability side effects) | `src/styles/{tokens,global}.css` (`@media (prefers-reduced-motion: reduce)` + `html[data-reduced-motion="true"]`), `src/state/preferencesContext.tsx`, `src/screens/SettingsView.tsx` (`reduced-motion-toggle`) | `C07`, `C09`, `C10` | `PASS` (`dev25-functional-07`) |

---

## 2. Ten Mandatory Functional Criteria (`DEV25_CRITERION_01..10`)

| Criterion | Core Rust Contracts Exercised | Frontend Screens & `data-testid` Hooks | S9 Chromium CDP & Rust Integration Assertions Verified | Verified Status (`47663896851`) |
|---|---|---|---|---|
| `DEV25_CRITERION_01` — Build & Actual Mini App | `create_signed_test_release_with_web_dist`, `genezis-core artifact verify` (valid exit `0`, tampered `web/index.html` exit `78`), `http_server.rs` (`/app/`, `/app/settings`, `/app/assets/*`, `/app/vendor/telegram-web-app.js`, `/v2/*`) | `index.html`, `App.tsx`, `AppShell.tsx` | `npm ci --engine-strict` + `npm run build` (`0` `.map`), `/app/` HTTP `200`, `0` console/page errors, extensionless `/app/settings` `200`, missing asset `404` JSON, `genezis_session` absent from `document.cookie`, `0` secrets in storage | `PASS` |
| `DEV25_CRITERION_02` — Entry & Browser Session | `POST /v2/testing/synthetic-entry`, `CR-02.session.{establish,read,refresh,revoke}.v1`, `CR-14.assurance.browser.{start,complete}.v1`, `CR-03.home.context.v1` unauth `401`, CSRF/Origin `403` | `EntryGate.tsx` (`entry-card`, `persona-select`, `entry-submit-btn`, `tg-adapter-badge`, `logout-btn`), `ExternalReentryView.tsx` (`reentry-start-btn`, `reentry-complete-btn`, `reentry-status`) | Real PG `dev10_identity.session` + `HttpOnly; SameSite=Strict` cookies; spoofed role/UID denied; missing CSRF / wrong Origin -> `403`; reentry `PENDING` -> server ACK -> `CR-02.session.read.v1`; refresh & revoke clear protected view | `PASS` |
| `DEV25_CRITERION_03` — App Shell & Navigation | Extensionless SPA reload on `/app/*` (`no-store` + CSP) | `AppShell.tsx` (`app-header`, `nav-home`, `nav-settings`, `nav-back`), `router.ts`, `UnavailableView.tsx` (`UnknownRouteView`) | Responsive nav, Browser Back + reload route restoration, `/app/unavailable/project_setup` honest unavailable view, `/app/unknown-route-xyz` localized unknown route view | `PASS` |
| `DEV25_CRITERION_04` — Owner & Admin Home | `CR-03.home.read.v1`, `CR-03.home.context.v1`, `CR-01.project.{list,read}.v1`, `CR-10.diagnostics.read.v1`, `CR-09.rule.publish.v1`, `CR-01.binding.rotate.v1` | `OwnerHome.tsx` (`home-owner`), `AdminHome.tsx` (`home-admin`), `permitted-actions-list`, `action-card-<command_id>`, `diagnostics-panel`, `SafeDialog` (`safe-dialog`) | Owner & `owner_with_diag` independent `diagnostics-panel` gating; Admin lacks owner-only `binding.rotate`/`capability.invite`; guarded preflight returns honest `409 INVALID_STATE` (no fake success) | `PASS` |
| `DEV25_CRITERION_05` — Moderator & Member/Applicant Home | `CR-03.home.read.v1` (authenticated scoped + public visitor), `CR-03.home.context.v1` | `ModeratorHome.tsx` (`home-moderator`), `MemberApplicantHome.tsx` (`home-member`, `home-applicant`, `community-status-card`, `publication-state-badge`, `onboarding-state-badge`, `grant-state-badge`, `observation-state-badge`, `observed-at-text`) | Scoped moderator actions without owner controls; separate onboarding (`NOT_STARTED`/`IN_PROGRESS`/`SUBMITTED`/`EXPIRED`), grant (`NONE`..`REVOKED`), observation (`PRESENT`/`ABSENT`/`UNKNOWN`), `UNCONFIGURED` vs `PUBLISHED`, no false membership claim | `PASS` |
| `DEV25_CRITERION_06` — Authority Changes & Scoped Visibility | `POST /v2/testing/mutate-capability` (`X-Functional-Session-Token` only), `CR-03.home.read.v1`, `CR-10.diagnostics.read.v1` (`403`), `CR-09.rule.publish.v1` (`403`) | `homeContext.tsx`, `ContextSelector.tsx` (`context-selector`), role Home screens | Server capability grant/revoke (honoring CorePDP delegation subset chain) updates Home actions; stale/revoked direct call rejected `403 FORBIDDEN`; account/project context switch clears previous cached data | `PASS` |
| `DEV25_CRITERION_07` — RU/EN & Durable Preferences | `CR-02.preferences.read.v1` (absent row -> virtual `version=1`, no DB write), `CR-02.preferences.update.v1` (first save `expected_version=1` -> persisted `version=1`; CAS `1 -> 2`; stale `409 VERSION_CONFLICT`; same-key replay) | `SettingsView.tsx` (`locale-ru-btn`, `locale-en-btn`, `reduced-motion-toggle`, `preferences-save-btn`, `preferences-version`, `preferences-status`), `AppShell.tsx` (`lang-quick-toggle`), `i18n/{ru,en}.ts` | Phase 1: RU -> EN first save (`version=1`), verify PG persistence; Phase 2 (after full Core SIGTERM & restart): readback `EN` `version=1`, save `reduced_motion=true` (`version=2`), verify capabilities unchanged | `PASS` |
| `DEV25_CRITERION_08` — UI States & Error Recovery | Contract error envelopes (`correlation_id`, `retryable`), browser network emulation (offline / timeout / server 503) | `StateViews.tsx` (`state-loading`, `state-empty`, `state-error`, `error-correlation-id`, `state-retry-btn`, `state-offline`, `state-unknown`), `LiveAnnouncer.tsx` (`live-announcer`) | Verified `LOADING`, `EMPTY`, `READY`, `ERROR` (localized + correlation ID + retry), `OFFLINE_LIMITED` (read-only safe summary, mutations disabled), and `UNKNOWN` (no auto-retry) | `PASS` |
| `DEV25_CRITERION_09` — Mobile A11y & Reduced Motion | `CR-02.preferences.update.v1` (`reduced_motion=true`) | `tokens.css`, `global.css`, `a11y/focus.ts`, `SafeDialog.tsx` (`dialog-close-btn`), `StatusBadge.tsx` | `320x640` zero horizontal overflow (`scrollWidth <= innerWidth`), `>= 44px` touch targets, keyboard Tab + `:focus-visible`, dialog focus trap & return on Escape/Close, non-color badges, CDP `prefers-reduced-motion: reduce` + `html[data-reduced-motion="true"]` | `PASS` |
| `DEV25_CRITERION_10` — Integrated Browser Journey & Visual Quality | Full `--release genezis-core` + TLS `verify-full` PG across SIGTERM restart + `cargo test --lib core_ops::` + `authority::` | All DEV-25 routes, screens, and unified visual system | End-to-end journey across Phase 1 & Phase 2, all 10 verified real PNG screenshots (`01`..`10`), `GUI_NOT_RUN=false`, `external_effects_enabled=false`, `cleanup_ok=true` | `PASS` |

---

## 3. Verified Real Browser Screenshots (10/10 Captured in `dev25-functional-07`)

| # | Filename | Viewport | Bytes | SHA-256 (lowercase) | Target Screen / Verification | Criteria |
|---|---|---|---:|---|---|---|
| 1 | `01_owner_mobile.png` | `390x844` | `69057` | `a179afe49ce951082597449dbe518f6b886dc2ae7f82136554749673d1d2d12c` | `OwnerHome` (`home-owner`) on mobile with live `permitted_actions` | `C04`, `C10` |
| 2 | `02_admin_mobile.png` | `390x844` | `66897` | `742850ee7ddcb44aabb8bc0c8130528627eff06df85ce41542b517de24afc8a6` | `AdminHome` (`home-admin`) without owner-only actions, draft/publish separation | `C04`, `C10` |
| 3 | `03_moderator_mobile.png` | `390x844` | `75338` | `de9598903bc79a5a43de8138c06aaba477007adca1b6c1ddd79307360c54022c` | `ModeratorHome` (`home-moderator`) scoped review & moderation actions | `C05`, `C10` |
| 4 | `04_member_mobile.png` | `390x844` | `77736` | `6d468306e369ae42cf59fdbf9c288844fe3fd1871bcf51e9b2cbd5b2737b0ba1` | `MemberApplicantHome` (`home-member`) with separate onboarding/grant/observation badges | `C05`, `C10` |
| 5 | `05_applicant_visitor_mobile.png` | `390x844` | `65744` | `f647d5fa41f47bec6ea0fa92b53878cbcad9d97f84fe5d11fff79dc52d610e5f` | `MemberApplicantHome` (`home-applicant`) public visitor / unconfigured-vs-published honesty | `C05`, `C10` |
| 6 | `06_ru_en_comparison.png` | `390x844` | `67051` | `80370fc080a5b711766802f52a6ab77602846531c05e23a7f9fa3f080b56ffe1` | Localized RU/EN comparison after switching language via `CR-02.preferences.update.v1` | `C07`, `C10` |
| 7 | `07_mobile_320px.png` | `320x640` | `51907` | `774a8821b383bbc329b41403574512bba530d1659c2f1dcaa8f0370c106a19e8` | Narrow `320px` mobile layout proving zero horizontal scroll & readable controls | `C09`, `C10` |
| 8 | `08_desktop_responsive.png` | `1280x800` | `84207` | `89bdef96062e764225d7beee85e490280f6acfba6df012dbe8d8a31cd84a1d3f` | Desktop responsive container (`max-width: 720px` centered editorial layout) | `C04`, `C10` |
| 9 | `09_ui_states_error_offline.png` | `390x844` | `75753` | `e2efd2c8746c7d07b123bb18e0bc7d682ac05dae7bbdbab17e1cf197117dbb1c` | Representative `ERROR` / `OFFLINE_LIMITED` UI state view | `C08`, `C10` |
| 10 | `10_settings_reduced_motion.png` | `390x844` | `72701` | `9310869ad121ae4bd141525ea13b507f97b6f5d66bd5c10854982627c9fabd5b` | `SettingsView` after Core restart showing persisted `EN`, `version=2`, `reduced_motion=true` | `C07`, `C09`, `C10` |

> **Honest PNG Storage Boundary (`--ref main` Safe Artifact Policy):** All 10 PNGs were generated and validated inside the confirming GitHub Actions Linux run `47663896851` (`--ref main`, untouched `a49fa63274b8dc1f443a1866dadb355177b71dba`) with exact byte sizes, dimensions, and SHA-256 digests recorded in archived `functional.stdout.txt`. Because `main`'s safe artifact wrapper publishes strictly `CI_RUN_MANIFEST.json`, `RESULT_SUMMARY.json`, and `functional.stdout.txt` (and deletes `private_output/screenshots/` during cleanup without bypassing safe artifact policy), direct GitHub Actions upload of the PNG binaries awaits review/approval of the branch-only safe-PNG proposal in `docs/development/DEV-25/stream-10/CI_BROWSER_ARTIFACT_PROPOSAL.md`.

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

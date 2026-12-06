# GENEZIS-Platform — DEV-25 UI Review Guide (`apps/mini-app/`)

- **Scope:** Roadmap #20 (`FC-UX-SURFACE`, `FC-UX-ROLE-HOME`, `FC-UX-LOCALE`, `FC-UX-A11Y`, `FC-UX-MOTION`)
- **Tested Source:** `8a9d4a1c6755fe43cd0e87a3bb7f7973ed28c607` (`tree f1153bb6eadcd00118ded9d755233c7824acacd8`)
- **Confirming CI Run:** `dev25-functional-07` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47663896851`)
- **Browser Runtime Verified:** `Node.js v22.14.0` (`npm 10.9.2`) + real headless Chromium `Chrome/158.0.8127.88` via CDP against live `--release genezis-core serve --mode all` and TLS `verify-full` PostgreSQL `postgres:16.8-alpine` (`GUI_NOT_RUN=false`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`)

---

## 1. Visual Design System & Layout Shell

- **Palette ("GENEZIS Editorial Slate & Teal"):** `#F7F8FA` alabaster canvas, `#FFFFFF` cards, `#0F172A` slate ink, `#0F766E` deep ocean teal primary accent, `#B45309` amber warning, `#B91C1C` crimson danger, `#047857` emerald success, `#E2E8F0` hairline borders (`apps/mini-app/src/styles/tokens.css`, `global.css`).
- **Responsive Shell (`AppShell.tsx`):** Single-column mobile-first layout (`max-width: 720px`), `0px` horizontal overflow tested down to `320 CSS px`, `>= 44px` interactive touch targets, skip-to-content link, `<header>`/`<nav>`/`<main id="main-content">` landmarks, safe-area inset + Telegram `--tg-viewport-stable-height` binding, non-color icon+text `StatusBadge`, keyboard `Tab`/`Escape` focus trap + return in `SafeDialog`, `LiveAnnouncer`, and dual reduced motion (`@media (prefers-reduced-motion: reduce)` + `html[data-reduced-motion="true"]`).
- **Telegram Bridge (`apps/mini-app/src/bridge/telegram.ts`):** Uses vendored local `/app/vendor/telegram-web-app.js` (`127770` bytes, SHA-256 `baa788a6f686f4238db1b82ce8e76470930af7411b18b521ebb95a2c1480a267`) with strict `Content-Security-Policy` (`script-src 'self'`, `object-src 'none'`, `base-uri 'none'`, `frame-ancestors 'self' https://web.telegram.org https://*.telegram.org`). External CDNs are never contacted.

---

## 2. Available Routes & Screens

| Route | Component | Who Sees It & Key Controls |
|---|---|---|
| `/app/`, `/app/entry` | `EntryGate` | Synthetic adapter selector (`SYNTHETIC TEST ADAPTER` badge on loopback only) or native Telegram `initData` handoff -> `CR-02.session.establish.v1` (`HttpOnly; SameSite=Strict` `genezis_session` + `genezis_csrf`), or public read-only Visitor continuation. |
| `/app/owner` | `OwnerHome` | Project context summary (`CR-03.home.context.v1`, `CR-01.project.{read,list}.v1`), server-driven `permitted_actions`, guarded preflight `SafeDialog` (`CR-09.rule.publish.v1`, `CR-01.binding.rotate.v1` -> honest `409 FUTURE_ROUTE_DEV26` / `403 FORBIDDEN`), independently gated `CR-10.diagnostics.read.v1`. |
| `/app/admin` | `AdminHome` | Granted project scope, explicit draft-vs-published notice, scoped review paths, server `permitted_actions` (no leaked owner custody controls unless explicitly granted), live grant/revoke refresh & independent diagnostics gate. |
| `/app/moderator` | `ModeratorHome` | Scoped moderation queue & review actions strictly from `permitted_actions`, support/appeal indicators, independent diagnostics gate, zero custody/owner transfer controls. |
| `/app/member` | `MemberApplicantHome` (`member`) | Verbatim community name/description, strictly separated badges for `publication_state` (`PUBLISHED`/`UNCONFIGURED`), `onboarding.state`, `grant.state`, `observation` (`PRESENT`/`ABSENT`/`UNKNOWN`), and UTC `observed_at` timestamp (never conflating `SUBMITTED` or `GRANTED` with confirmed Telegram membership). |
| `/app/applicant` | `MemberApplicantHome` (`applicant`) | Public read-only Visitor view (`0` permitted actions, zero private tenant/member/diagnostics data) or authenticated zero-grant Applicant view with honest `UNCONFIGURED` rules notice when rules are not published. |
| `/app/settings` | `SettingsView` | Durable RU/EN language switch and `reduced_motion` toggle backed by `CR-02.preferences.{read,update}.v1` in `dev11_mfa.state` (absent-row fallback returns `version: 1` without DB write; first save creates `version = 1`; subsequent saves enforce CAS `expected_version` and idempotency keys; persists across Core restarts). |
| `/app/reentry` | `ExternalReentryView` | Explicit server-backed `CR-14.assurance.browser.start.v1` -> `PENDING` -> `CR-14.assurance.browser.complete.v1` -> `CONSUMED` handoff followed by `CR-02.session.read.v1` confirmation (single-use replay returns `409`). |
| `/app/unavailable/:feature` | `UnavailableView` | Honest unavailable notice explaining scheduled `DEV-26` / `DEV-27` / `DEV-28` milestone boundaries for future routes (`project_setup`, `team_management`, `onboarding_forms`, `moderation_console`) with zero fake mutations. |
| `/app/*` (unknown) | `UnknownRouteView` | Localized safe 404 route view with Return Home button without redirect loops. |

---

## 3. Verified Real Chromium Screenshot Inventory (`dev25-functional-07`)

All 10 PNG screenshots were captured in headless `Chrome/158.0.8127.88` during CI run `47663896851` against live `--release genezis-core serve`, verified for PNG signature, IHDR dimensions, and zero secret leaks:

| # | Filename | Dimensions | Bytes | SHA-256 (lowercase) | Scenario Covered |
|---|---|---|---:|---|---|
| 1 | `01_owner_mobile.png` | `390x844` | `69057` | `a179afe49ce951082597449dbe518f6b886dc2ae7f82136554749673d1d2d12c` | Owner Home (mobile `390x844`) with context selector & server `permitted_actions` |
| 2 | `02_admin_mobile.png` | `390x844` | `66897` | `742850ee7ddcb44aabb8bc0c8130528627eff06df85ce41542b517de24afc8a6` | Admin Home (mobile `390x844`), draft/publish notice & scoped actions |
| 3 | `03_moderator_mobile.png` | `390x844` | `75338` | `de9598903bc79a5a43de8138c06aaba477007adca1b6c1ddd79307360c54022c` | Moderator Home (mobile `390x844`), moderation scope & zero owner custody actions |
| 4 | `04_member_mobile.png` | `390x844` | `77736` | `6d468306e369ae42cf59fdbf9c288844fe3fd1871bcf51e9b2cbd5b2737b0ba1` | Member Home (mobile `390x844`), separate community/onboarding/grant/observation states |
| 5 | `05_applicant_visitor_mobile.png` | `390x844` | `65744` | `f647d5fa41f47bec6ea0fa92b53878cbcad9d97f84fe5d11fff79dc52d610e5f` | Public Visitor / Applicant view (`0` actions, read-only public boundary) |
| 6 | `06_ru_en_comparison.png` | `390x844` | `67051` | `80370fc080a5b711766802f52a6ab77602846531c05e23a7f9fa3f080b56ffe1` | English localization persisted via `CR-02.preferences.update.v1` rendered on Home |
| 7 | `07_mobile_320px.png` | `320x640` | `51907` | `774a8821b383bbc329b41403574512bba530d1659c2f1dcaa8f0370c106a19e8` | Narrow `320 CSS px` mobile layout (`scrollWidth <= 320`, `>= 44px` touch targets) |
| 8 | `08_desktop_responsive.png` | `1280x800` | `84207` | `89bdef96062e764225d7beee85e490280f6acfba6df012dbe8d8a31cd84a1d3f` | Desktop responsive `1280x800` layout after `SafeDialog` keyboard `Escape` focus restore |
| 9 | `09_ui_states_error_offline.png` | `390x844` | `75753` | `e2efd2c8746c7d07b123bb18e0bc7d682ac05dae7bbdbab17e1cf197117dbb1c` | `OFFLINE_LIMITED` banner + safe cached snapshot + cleared mutations (`ERROR` & `UNKNOWN` verified prior) |
| 10 | `10_settings_reduced_motion.png` | `390x844` | `72701` | `9310869ad121ae4bd141525ea13b507f97b6f5d66bd5c10854982627c9fabd5b` | `SettingsView` post-Core-restart readback (`en`, `reduced_motion=true`, CAS `version=2`) |

### Retrieving Raw PNG Files in CI

Because `dev25-functional-07` executed against untouched `origin/main` (`a49fa63274b8dc1f443a1866dadb355177b71dba`), `main`'s `scripts/ci/run_functional_ci.py` stages strictly `{CI_RUN_MANIFEST.json, RESULT_SUMMARY.json, functional.stdout.txt}` and discards `private_output/screenshots/*.png` without bypassing safe artifact policy. A ready fail-closed safe-PNG extension proposal is prepared on `dev/dev-25-mini-app-shell` (see `docs/development/DEV-25/stream-10/CI_BROWSER_ARTIFACT_PROPOSAL.md`, `.github/workflows/functional-test-ci.yml`, `scripts/ci/run_functional_ci.py`) for Chief Auditor / owner approval on `main` if raw PNG downloads from GitHub Actions are desired.

---

## 4. Exact Reproduction Commands

1. **Isolated CI Reproduction (`--ref main`):**
   ```bash
   gh workflow run functional-test-ci.yml --ref main \
     -f mode=functional \
     -f source_commit=8a9d4a1c6755fe43cd0e87a3bb7f7973ed28c607 \
     -f source_tree=f1153bb6eadcd00118ded9d755233c7824acacd8 \
     -f run_label=dev25-functional-audit \
     -f runner_path=docs/development/DEV-25/run_functional.py \
     -f schema_paths=docs/development/DEV-10/migrations/001_isolated_identity_session.sql,docs/development/DEV-11/migrations/001_isolated_mfa.sql \
     -f expected_criteria=1,2,3,4,5,6,7,8,9,10
   ```
2. **Local Linux Host Reproduction (with Docker `postgres:16.8-alpine`, `rustc/cargo 1.85.0`, Chromium, outbound `nodejs.org` / npm for `npm ci`):**
   ```bash
   python3 docs/development/DEV-25/run_functional.py \
     --repo . \
     --output-dir /tmp/dev25-out \
     --source "$(git rev-parse HEAD)" \
     --tree "$(git rev-parse HEAD^{tree})" \
     --schema docs/development/DEV-10/migrations/001_isolated_identity_session.sql \
     --schema docs/development/DEV-11/migrations/001_isolated_mfa.sql
   # Outputs RESULT_SUMMARY.json, functional.stdout.txt, and 10 PNGs under /tmp/dev25-out/screenshots/
   ```

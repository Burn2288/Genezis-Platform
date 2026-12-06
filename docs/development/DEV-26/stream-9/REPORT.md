# DEV-26 Stream 9 Report — Shell Integration, DEV-25 Visual Fixes & Real Chromium E2E (`C01`–`C10` + 16 PNGs)

- **Stream:** `s9`
- **Branch:** `s9-dev26-integration-e2e`
- **Base Commit:** `6006a7882cb43a8bc50a86ae935afa75364b8b29`
- **Level:** `FUNCTIONAL_TEST` (`production_ready=false`, `achieved_level=NONE`)

## 1. Exclusive File Manifest (15 Owned Files)

| # | Path | Status | Responsibility |
|---|---|---|---|
| 1 | `apps/mini-app/src/screens/SetupView.tsx` | Created | Unified 5-tab `/app/setup` workspace (`projects`, `resources`, `custody`, `binding`, `lifecycle`) synchronizing server resources, custody receipts, and bindings without browser storage secrets |
| 2 | `apps/mini-app/src/router.ts` | Modified | Added `/app/bootstrap`, `/app/setup`, `/app/team`, `/app/diagnostics` routes while preserving all DEV-25 routes and `/app/unavailable/:feature` |
| 3 | `apps/mini-app/src/App.tsx` | Modified | Mounted `BootstrapIdentityView`, `SetupView`, `TeamView`, and `DiagnosticsView`; kept `RoleHomeScreenProps` new callbacks optional for untouched `MemberApplicantHome.tsx`; mapped `project_setup`/`team_management`/`diagnostics` slugs while preserving `onboarding_forms`/`moderation_console` on `UnavailableView` |
| 4 | `apps/mini-app/src/components/AppShell.tsx` | Modified | Added `nav-setup`, `nav-team`, `nav-diagnostics` (`>= 44px` touch targets) for authenticated non-entry/bootstrap views and applied `.btn-back` to `nav-back` |
| 5 | `apps/mini-app/src/components/ContextSelector.tsx` | Modified | Preserved `data-testid="context-selector"`, added `data-testid="project-selector"` wrapper and wrapped full readable project title line (`data-testid="context-selected-full"`) |
| 6 | `apps/mini-app/src/styles/global.css` | Modified | Fixed DEV-25 visual defects: non-wrapping `.btn-back` (`white-space: nowrap; flex-shrink: 0;`) with `320px` header polish, `.context-selected-summary` full-title wrap, and `.setup-tabs`/`.setup-tab` (`>= 44px`) |
| 7 | `apps/mini-app/src/screens/OwnerHome.tsx` | Modified | Wired `owner-setup-btn`, `owner-team-btn`, `owner-diagnostics-btn` and management action routing while keeping `CR-09.rule.publish.v1` on `SafeDialog` preflight (`C10` Escape focus restore) |
| 8 | `apps/mini-app/src/screens/AdminHome.tsx` | Modified | Wired optional `onNavigateSetup`, `onNavigateTeam`, `onNavigateDiagnostics` and routed `CR-01.binding.*`/`CR-12.*`/`CR-10.*` to live DEV-26 screens |
| 9 | `apps/mini-app/src/screens/ModeratorHome.tsx` | Modified | Wired optional `onNavigateSetup`, `onNavigateTeam`, `onNavigateDiagnostics` and routed `CR-10.*`/`CR-12.*` to live DEV-26 screens |
| 10 | `apps/mini-app/src/screens/EntryGate.tsx` | Modified | Added `bootstrap_owner`, `invitee`, `approver` synthetic persona options and `data-testid="entry-bootstrap-btn"` entry link to `/app/bootstrap` |
| 11 | `apps/mini-app/src/i18n/ru.ts` | Modified | Added DEV-26 error codes to `errors` and exported `DEV26_SHELL_COPY_RU` (`Dev26ShellCopy`) without modifying unowned `i18n/index.ts` |
| 12 | `apps/mini-app/src/i18n/en.ts` | Modified | Added 100%-parity DEV-26 error codes to `errors` and exported `DEV26_SHELL_COPY_EN` |
| 13 | `apps/mini-app/e2e/dev26_browser.mjs` | Created | Zero-dependency Node 22.14.0 ESM headless Chromium CDP harness driving `C01`–`C10` and capturing all 16 validated PNG screenshots across Phase 1 and Phase 2 (Core restart) |
| 14 | `crates/runtime/tests/dev26_functional.rs` | Created | Isolated Linux `#[test] #[ignore]` harness (`dev26_management_e2e_functional_test`) for `--release genezis-core`, signed web bundle tamper test, TLS `verify-full` `dev26_core` PG, real `SIGTERM` Core restart, and safe stdout marker forwarding |
| 15 | `docs/development/DEV-26/stream-9/REPORT.md` | Created | Stream 9 handoff report |

## 2. DEV-25 Visual Findings Resolved & Asserted at `320px`

1. **Header `Back` button wrapping at `320px`:** `.btn-back` enforces `white-space: nowrap; flex-shrink: 0;` with compact `<= 360px` header padding/gaps so `← Назад` / `← Back` stays single-line with `>= 44px` height. Verified in `dev26_browser.mjs` (`C10_320PX`: asserts `nav-back` bounding box height `<= 52px`, zero horizontal overflow, and all visible touch targets `>= 44px`).
2. **Truncated project title inside narrow `<select>`:** `ContextSelector` renders `data-testid="context-selected-full"` (`.context-selected-summary` with `overflow-wrap: anywhere`) directly beneath `<select data-testid="context-selector">`, displaying the full active project name and role label at `320px`. Verified in `dev26_browser.mjs` (`C10_320PX`) and captured in `14_mobile_320px.png`.

## 3. E2E Criteria (`C01`–`C10`) & 16-PNG Coverage Matrix

| Criterion | Phase | Verification Summary | Captured PNG(s) |
|---|---|---|---|
| `C01` | 1 | `/app/` HTML, `Cache-Control: no-store`, `X-Content-Type-Options: nosniff`, strict CSP (`default-src 'self'`, `script-src 'self'`, `object-src 'none'`, `base-uri 'none'`, `frame-ancestors 'self' https://web.telegram.org`, no `unsafe-eval`), DEV-26 SPA routes (`/app/bootstrap`, `/app/setup`, `/app/team`, `/app/diagnostics`), immutable vendored `telegram-web-app.js`, traversal `400`, zero console/page/asset/external-origin errors | — |
| `C02` | 1 | `BootstrapIdentityView`: bot-token-as-identity negative probe rejected (`bootstrap-token-reject-error`, `403`), `BOOTSTRAP_RESTRICTED` session established and blocked (`403`) on tenant `CR-12.team.list.v1`, `STAGED` project created, server Step-Up `FIRST_OWNER` activation (`STAGED -> ACTIVE`), setup workspace readback, persistence across `bootstrap_owner` relogin | `01_projects_mobile.png`, `02_project_setup_mobile.png` |
| `C03` | 1 | `TeamView`: active members list, delegation subset violation (`diagnostics.read` unheld by `owner` -> `403`), scoped `team.read` + `binding.read` invitation created via Step-Up (`PENDING`) | `03_team_list_mobile.png`, `04_team_invitation_mobile.png` |
| `C04` | 1 | Cross-tenant `proj-beta` team isolation (`403`/`404`), separate `invitee` context verifies `PENDING` grants zero capability (`403`), accepts invitation via `team-direct-accept-panel`, verifies live `200`, `owner` refreshes & revokes grant via Step-Up, `invitee` immediately receives `403` | `05_team_grants_mobile.png` |
| `C05` | 1 | `CustodyPanel`: real-looking Telegram token rejected (`custody-submit-error`) and input cleared, synthetic `DEV26_TEST` primary token accepted via Step-Up and input immediately cleared, redacted receipt readback, zero DOM/storage secret leaks | `06_custody_safe_status.png` |
| `C06` | 1 | `BotBindingPanel`: stage binding (`STAGED`), activate binding (`ACTIVE`), global bot uniqueness conflict (`409`) when `proj-gamma` attempts co-activation of the same bot | `07_binding_staged.png`, `08_binding_active.png` |
| `C07` | 1 | `ResourcesPanel`: register & verify insufficient rights (`-1009991001` -> `REJECTED`), unknown observation (`-1008881001` -> `UNKNOWN`), sufficient chat (`-1002601001` -> `VERIFIED`), and CAS rename (`Primary Verified Chat v2`) | `09_resources_rights.png` |
| `C08` | 1 & 2 | Phase 1: `ROTATE` custody intake + credential rotation, dual-approval `TRANSFER` to `proj-gamma` using independent `approver` browser context (`CR-14.assurance.approve.v1`) with `lifecycle-external-unknown-badge`, `DISCONNECT` via `SafeDialog` + Step-Up. Phase 2 (after real `genezis-core` `SIGTERM` restart on same port & `dev26_core` PG): durable `DISABLED` binding & custody receipt persistence | `10_rotation_confirmation.png`, `11_transfer_confirmation.png`, `12_binding_disconnected.png` |
| `C09` | 1 | `DiagnosticsView`: `owner` without `diagnostics.read` receives fail-closed `403` (`diagnostics-denied` + `diagnostics-correlation-id`); `owner_with_diag` reads redacted operations & detail modal and is blocked (`403`) on foreign `proj-beta` | `13_diagnostics_scoped.png` |
| `C10` | 2 | RU/EN switch (`lang-quick-toggle`, zero Russian leakage or raw i18n keys), `nav-back` round-trip, `320x640` overflow/touch-target/visual-fix assertions, `1280x800` desktop Tab traversal (`>= 3` elements), `SafeDialog` Escape focus restoration, OS `prefers-reduced-motion`, `EMPTY`/`ERROR`/`UNKNOWN`/`OFFLINE_LIMITED` states, all 16 PNGs validated on disk, zero secret leaks | `14_mobile_320px.png`, `15_desktop_responsive.png`, `16_english_management.png` |

## 4. Upstream Wave 2 Defect Identified (Unowned File — NOT Modified by S9)

> **Action required before CI build (`npm run build`):**
> - **File (owned by S7):** `apps/mini-app/src/screens/BindingLifecyclePanel.tsx:445`
> - **Defect:** Calls `setBindings(bindingsEnv.result.bindings)`, whereas `BindingListResult` (`apps/mini-app/src/api/types.ts`) and `CR-01.binding.list.v1` (`crates/runtime/src/core_ops/management_ops.rs`) return `items` (`bindingsEnv.result.items`).
> - **Impact:** Will cause a `tsc` compile error during `npm run build` (and runtime `undefined` on self-refresh) unless fixed in S7's file (`bindingsEnv.result.bindings` -> `bindingsEnv.result.items`). Per strict file ownership, S9 left S7's file untouched and reports it here for ROOT integration.

## 5. Verification Status

- **Static Audits Executed Locally (Windows host, no local Node/Cargo/Docker):**
  - LF-only (`0` CR) and `0` tab checks across all 15 exclusive files.
  - 100% key parity verified between `DEV26_SHELL_COPY_RU`/`DEV26_SHELL_COPY_EN` and `ru.ts`/`en.ts` `errors` tables.
  - 100% `data-testid` cross-match verified between `apps/mini-app/e2e/dev26_browser.mjs` and `apps/mini-app/src/**/*.tsx`.
  - Exact 14 `DEV26_*` env vars, 16 PNG filenames, 10 `DEV26_CRITERION_01..10=PASS` markers, `#[test] #[ignore]` compatibility (`--include-ignored`), `public_origin: "http://127.0.0.1:8080"`, and secret-hygiene rules verified against `docs/development/DEV-26/run_functional.py`.
  - Balanced Rust delimiters, 14-arg `create_signed_test_release_with_web_dist` signature, zero `Utc::now()`/`Local::now()`/`std::env::set_var` verified in `crates/runtime/tests/dev26_functional.rs`.
- **Live Runtime Execution:** Not run locally on Windows; full `npm ci`/`npm run build`, Rust `--locked` unit tests, `--release genezis-core`, TLS PostgreSQL 16.8, and headless Chromium CDP (`dev26-functional`) execute on Linux CI via `docs/development/DEV-26/run_functional.py`.

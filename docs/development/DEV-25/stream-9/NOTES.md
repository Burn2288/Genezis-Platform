# DEV-25 Stream 9 — Real Headless Browser E2E Harness, Rust Functional Suite & CI Runner

## Scope & Exclusive File Ownership

Stream `s9` delivered the Wave 4 end-to-end verification and CI orchestration layer for DEV-25 (`FC-UX-SHELL`, Mini App shell + core browser endpoints) across strictly its four owned files:

1. `apps/mini-app/e2e/dev25_browser.mjs` — Pure Node.js `v22.14.0` ESM headless Chromium CDP harness with **zero external npm dependencies** (`node:*` built-ins + native `WebSocket` and `fetch`).
2. `crates/runtime/tests/dev25_functional.rs` — Rust integration test harness (`#[cfg(all(feature = "dev07-isolated-harness", target_os = "linux"))]`) orchestrating signed web release packaging, fail-closed tamper rejection, blank TLS `verify-full` PostgreSQL install, DEV-10/11 schema bootstrap, two live `--release genezis-core serve --mode all` lifecycles split by real `SIGTERM` exit `0`, and both browser E2E phases.
3. `docs/development/DEV-25/run_functional.py` — CI runner compatible with `scripts/ci/run_functional_ci.py` (`--repo`, `--output`/`--output-dir`, `--schema`, `--source`, `--tree`, `--run-once`), pinning and SHA-256 verifying Node.js `v22.14.0`, building `apps/mini-app`, running locked Cargo tests/builds, provisioning disposable TLS `postgres:16.8-alpine`, executing `dev25_functional`, validating all 10 PNG screenshots and 10 criterion markers, scanning outputs for secret leaks, and publishing `RESULT.json` + CI-valid `RESULT_SUMMARY.json` (`GUI_NOT_RUN: false`).
4. `docs/development/DEV-25/stream-9/NOTES.md` — This engineering note.

## Acceptance Criteria & Screenshot Matrix

- `DEV25_CRITERION_01=PASS`: Signed release bundle (`web/` + `static/app/`), fail-closed tamper (`EXIT_CONFIG = 78`), strict CSP + `no-store` on `/app/*`, `immutable` caching on `/app/assets/*` & `/app/vendor/telegram-web-app.js`, traversal `400`, missing asset `404`, unknown SPA fallback (`unknown-route-view`), local Telegram bridge, zero external origins and zero console errors.
- `DEV25_CRITERION_02=PASS`: Loopback synthetic entry, `HttpOnly` + `SameSite=Strict` `genezis_session` cookie, double-submit `genezis_csrf` enforcement (`403` on missing/wrong CSRF or foreign `Origin`), session refresh (`200`), browser reentry handoff UI + single-use replay rejection (`409`), logout/revoke clearing cookies (`401` on subsequent read), zero web storage secrets.
- `DEV25_CRITERION_03=PASS`: Role-free server authority (`owner` without `diagnostics.read` denied `403`, cross-tenant `proj-beta` denied `403/404`, `owner_with_diag` loads diagnostics `200`, `admin` live `form.publish` revoke drops card & returns `403`, live `diagnostics.read` grant enables diagnostics, testing mutation endpoint rejects requests without `X-Functional-Session-Token` with `401`).
- `DEV25_CRITERION_04=PASS`: Distinct capability-driven screens for Owner (with `proj-alpha` <-> `proj-gamma` switcher), Admin, Moderator (zero token custody controls), Member, and Public Visitor / Applicant (`0` permitted actions), producing screenshots `01_owner_mobile.png` through `05_applicant_visitor_mobile.png`.
- `DEV25_CRITERION_05=PASS`: Truthful separation of `publication_state` (`PUBLISHED` vs `UNCONFIGURED`), `onboarding.state` (`SUBMITTED`), `grant.state` (`GRANTED`), `observation` (`UNKNOWN` vs `PRESENT`), and explicit UTC `observed_at` (never fabricated when null).
- `DEV25_CRITERION_06=PASS`: RU default localization -> EN switch via Settings -> zero raw i18n keys -> `06_ru_en_comparison.png`.
- `DEV25_CRITERION_07=PASS`: Durable session + preferences persistence across real `genezis-core` `SIGTERM` restart against the same `dev25_core` PostgreSQL DB, `reduced_motion=true` CAS update (`v1 -> v2`), stale `expected_version=1` conflict (`409 VERSION_CONFLICT`), reload durability, and `10_settings_reduced_motion.png`.
- `DEV25_CRITERION_08=PASS`: Zero horizontal overflow at `320x640`, `390x844`, and `1280x800`, touch targets >= 44px, landmarks (`main#main-content`, `header`), `SafeDialog` focus trap + `Escape` focus restoration, producing `07_mobile_320px.png` and `08_desktop_responsive.png`.
- `DEV25_CRITERION_09=PASS`: Live UI state coverage (`READY`, `ERROR` with `correlation_id` and retry, `UNKNOWN` with zero auto-retry, `OFFLINE_LIMITED` with cached read-only snapshot and disabled mutations, online recovery back to `READY`), producing `09_ui_states_error_offline.png`.
- `DEV25_CRITERION_10=PASS`: Honest future module route (`/app/feature/project_setup` -> `unavailable-view`), zero secret leakage in DOM/web storage/stdout, all 10 PNG files verified on disk (PNG magic + IHDR dimensions + SHA-256).

## Security & Operational Guardrails

- Node.js `v22.14.0` Linux x64 archive SHA-256 pinned to `69b09dba5c8dcb05c4e4273a4340db1005abeafe3927efda2bc5b249e80437ec`.
- No `chrono::Utc::now()` / `Local::now()`, no `std::env::set_var` / `remove_var`, no `Cargo.lock` or `vendor/` edits.
- All outputs scanned against dynamic secrets and `SENSITIVE_STDOUT_PATTERNS`; `functional.stdout.txt` capped at 240 KiB; Docker container cleanup enforced in `finally`.
- `production_ready: false`, `achieved_level: "NONE"`, `GUI_NOT_RUN: false` when real browser verification passes.

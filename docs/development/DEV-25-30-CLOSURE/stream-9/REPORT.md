# DEV-25–30 Combined Functional Integration Closure — Stream 9 Report

- **Stream:** `s9` (QA / Combined Functional E2E & Integration Harness)
- **Branch:** `s9-int-25-30`
- **Base Commit:** `ccd7cef07383b7256b1530f83469be1a989ad694`
- **Level:** `FUNCTIONAL_TEST` (`audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`)

## 1. Exclusive Owned Files Delivered

1. `crates/runtime/tests/dev25_30_integration.rs`
   - Rust integration harness exposing `dev25_30_combined_functional_integration_test` (`#[test] #[ignore]`, 64 MiB tokio worker stack).
   - Consumes all 14 runner environment variables (`INT25_30_CORE_BIN`, `INT25_30_NODE_BIN`, `INT25_30_CHROME_BIN`, `INT25_30_REPO_ROOT`, `INT25_30_PG_HOST`, `INT25_30_PG_PORT`, `INT25_30_PG_DB`, `INT25_30_PG_USER`, `INT25_30_PG_PASSWORD`, `INT25_30_PG_CA_PATH`, `INT25_30_SCHEMA_10`, `INT25_30_SCHEMA_11`, `INT25_30_WORK_DIR`, `INT25_30_SCREENSHOT_DIR`).
   - Signs and verifies the built `apps/mini-app/dist` bundle (including fail-closed tampered asset rejection), installs static config + DEV-10/11 TLS PostgreSQL schemas, runs Core instance #1 on a fresh loopback port for Phase 1 (`C01`–`C09`), terminates Core #1 via real `SIGTERM`, asserts durable persisted state directly in `dev11_mfa.state` (`payload::text`) across `management_ops.bindings`, `onboarding.submissions`, `entry.policies`, `entry.restrictions`, and `access_queue.requests` (including overridden `APPROVED` decision with `history.len() >= 3`), restarts Core instance #2 on a distinct loopback port for Phase 2 (`C10`), and verifies all 10 criteria markers, `INT25_30_MATRIX_JSON`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, and 10 distinct validated PNG artifacts.
2. `apps/mini-app/e2e/dev25_30_integration_browser.mjs`
   - Pure Node 22.14.0 ESM headless Chromium CDP driver (zero npm dependencies).
   - Executes all 10 connected cross-module closure scenarios (`C01`–`C10`) against live `--release genezis-core` + TLS PostgreSQL across a real `SIGTERM` restart.
   - Enforces clean runtime (`0` page exceptions, `0` console errors, `0` failed static assets, `0` external origins), zero secret/token/cookie/DSN leaks in DOM and storage, horizontal-overflow checks at `390px` and `1280px`, keyboard `Tab` focus traversal, offline recovery banner, and 10 distinct PNG SHA-256 hashes.
3. `docs/development/DEV-25-30-CLOSURE/stream-9/REPORT.md`
   - This closure handoff report.

All pre-existing `dev25_*` through `dev30_*` suites, product sources (`crates/runtime/src/**`, `apps/mini-app/src/**`), frozen `docs/d2/v2/**`, lockfiles, and CI scripts were left untouched.

## 2. Connected Closure Scenario Matrix (`C01`–`C10`)

| Criterion | Connected End-to-End Scope (DEV-25..DEV-30) | Evidence PNG |
|---|---|---|
| `INT25_30_CRITERION_01=PASS` | Live `/app/` serve, strict CSP (`default-src 'self'`, no `unsafe-eval`), SPA routes (`/app/entry`, `/app/queue`), immutable vendored `telegram-web-app.js` + signed bundle tamper rejection in Rust harness | — |
| `INT25_30_CRITERION_02=PASS` | Real auth lifecycle (`establish`/`read`/`refresh`/`revoke`), HttpOnly `genezis_session`, CSRF 403 enforcement, `window.Telegram.WebApp` bridge, RU/EN toggle, Owner/Moderator/Applicant persona RBAC isolation | `01_entry_roles.png` |
| `INT25_30_CRITERION_03=PASS` | Projects/Team (`CR-12.team.list.v1`), raw bot token masquerading as owner identity proof rejected (`CR-02.bootstrap.session.establish.v1` -> `403 BOT_TOKEN_NOT_OWNER_IDENTITY`), Step-Up resource register + control verify + encrypted custody intake + binding stage & activate | `02_projects_team_bots.png` |
| `INT25_30_CRITERION_04=PASS` | Forms editor projection (`CR-04.onboarding.projection.v1` `EDITOR`), Applicant onboarding start + frozen form read (`CR-04.form.read.v1`) + `CR-05.source.submit.v1` on `comm-alpha` -> live `SUBMITTED` status | `03_forms_onboarding.png` |
| `INT25_30_CRITERION_05=PASS` | Traffic attribution (`CR-05.source.read.v1` = `ch-telegram-channel`), Owner cohort analytics (`CR-05.analytics.read.v1` + `AnalyticsView`), Applicant analytics RBAC denial (`403`) | `04_attribution_analytics.png` |
| `INT25_30_CRITERION_06=PASS` | `res-alpha-1` initial `STRICT` mode + managed `CHAT_JOIN_REQUEST` guard query, BasicGroup `res-alpha-basic` fail-closed `409 STRICT_ENTRY_UNSUPPORTED`, Step-Up switch to `FLEXIBLE` with frozen `STRICT` episode preserved | `05_entry_policies.png` |
| `INT25_30_CRITERION_07=PASS` | `ONBOARDING` + independent `MANUAL` restriction apply, `flexible-complete-btn` lifting only `ONBOARDING` while preserving `MANUAL`, `GUARD_QUERY_EXPIRE` banner, `SCHEDULE_REMINDER` + `REMINDER_TICK` -> `CR-10.operation.read.v1` | `06_guard_fallback.png` |
| `INT25_30_CRITERION_08=PASS` | Moderator `DecisionQueueView` proving `C04` Applicant submission live-enqueued as `PENDING`, filter toggle, detail open (`areq-dev30-alpha-1`), three-axis separation (Decision / Operation / Telegram Observation) | `07_decision_queue.png` |
| `INT25_30_CRITERION_09=PASS` | Moderator approve (`areq-dev30-alpha-1`, Approved != Present note), CAS `409 VERSION_CONFLICT`, decline (`applicantReqId`), Moderator override hidden & API `403`, Owner override -> immutable history `>= 3`, Applicant `CommunityHomeView` -> `OnboardingStatusView` showing Owner Override Approved + reason + next step + observation != `PRESENT` | `08_override_applicant_status.png` |
| `INT25_30_CRITERION_10=PASS` | Real `SIGTERM` Core restart onto fresh loopback port; PG durable state verification + post-restart readback across Setup Binding, Forms, Analytics, EntryControl (`FLEXIBLE` + `MANUAL` `IN_FORCE` / `ONBOARDING` `LIFTED`), DecisionQueue (`APPROVED`, `overridden=true`, `history >= 3`), Applicant `SELF` projection + frozen form; `390px` & `1280x800` desktop responsive, keyboard `Tab` traversal, offline banner, 10 distinct PNGs, `INT25_30_MATRIX_JSON` | `09_post_restart_persistence.png`, `10_desktop_overview.png` |

## 3. Static Verification Summary

- Verified exclusive 3-file diff scope (`git status --porcelain -uall`), LF-only line endings (`0` CR), and `0` tabs.
- Verified Rust 1.85.0 / edition 2024 compliance in `crates/runtime/tests/dev25_30_integration.rs` (zero let-chains, zero `let gen`, zero ambient wall-clock calls, `payload::text` PG JSON decode, all 14 `INT25_30_*` env vars, all 10 `REQUIRED_SCREENSHOTS`, distinct loopback ports for Core #1 and Core #2).
- Verified 100% of contract IDs, request/response shapes, and concrete `[data-testid="..."]` selectors in `apps/mini-app/e2e/dev25_30_integration_browser.mjs` against `crates/runtime/src/core_ops/**` and `apps/mini-app/src/**`.
- Local execution note: host environment has no local `cargo`/`node`/`docker`; live functional execution runs via S10's `docs/development/DEV-25-30-CLOSURE/run_integration.py` on the GitHub Actions Linux runner.

## 4. Surgical Fix — `dev25-30-integration-01` (`BROWSER_FAIL_C03_PROJECTS_TEAM_BOTS`)

- Updated `mintDirectStepUpProof` in `apps/mini-app/e2e/dev25_30_integration_browser.mjs` to match `apps/mini-app/e2e/dev26_browser.mjs` lines 769–819 verbatim: `CR-14.assurance.browser.complete.v1` now sends `{ handoff_id, state_nonce, browser_receipt_id }` parsed against `page.baseUrl`, and `CR-14.assurance.establish.v1` explicitly includes `require_approval: false`.
- Aligned `C03` `CR-02.bootstrap.session.establish.v1` probe inputs (`bootstrap_audience: 'mini-app-bootstrap'`, `nomination_receipt_id: 'nom-dev26-boot-1'`) with `BootstrapIdentityView.tsx`, tightened the binding list render selector to `[data-testid="binding-list"] [data-testid="binding-card-${activeBindingId}"]`, and cross-verified all remaining `C03`–`C10` contract payloads/responses against `dev26..30_browser.mjs` and `crates/runtime/src/core_ops/**`.

## 5. Surgical Fix — `dev25-30-integration-02` (`BROWSER_FAIL_C05_ATTRIBUTION_ANALYTICS`)

- Enforced PII RBAC boundaries in `C05_ATTRIBUTION_ANALYTICS` (`apps/mini-app/e2e/dev25_30_integration_browser.mjs`): `ownerPage` now asserts `CR-05.source.read.v1` on `applicantSubId` returns `403` (owners cannot read raw applicant self-report PII), while the `200` `CR-05.source.read.v1` (`ch-telegram-channel`) self-read assertion runs under the `applicant` session (`appAnDeny`) alongside the `403` `CR-05.analytics.read.v1` check.
- Re-verified `C06`–`C10` persona scopes, `DecisionQueueView` default `"ALL"` filter, `SCHEDULE_REMINDER` / `REMINDER_TICK`, and `OnboardingStatusView` selectors against `dev29..30_browser.mjs` and runtime handlers.



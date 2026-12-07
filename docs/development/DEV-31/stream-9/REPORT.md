# DEV-31 Stream 9 Report — Functional & Chromium E2E Harness

- **Stream:** `s9` (QA / Functional & Chromium E2E)
- **Branch:** `s9-dev31`
- **Base Commit:** `9428139f1cbee9d0aed3ef1f2929213948efbb77` (`WAVE3A_MERGE`)
- **Level:** `FUNCTIONAL_TEST` (`audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`)

## 1. Exclusive Owned Files Delivered

1. `crates/runtime/tests/dev31_functional.rs`
   - Exposes `dev31_spaces_grants_functional_test` (`#[test] #[ignore]`, 64 MiB tokio worker stack).
   - Consumes all 14 `DEV31_*` runner environment variables from `docs/development/DEV-31/run_functional.py`.
   - Verifies blank `dev31_core` database, signs and verifies `apps/mini-app/dist` bundle (including fail-closed tamper exit `78`), installs static config + DEV-10/11 TLS `verify-full` PostgreSQL schemas, runs Core #1 (Phase 1 `C01`–`C07`), sends `SIGTERM`, inspects `dev11_mfa.state` (`payload::text`) directly for durable `spaces.{policies,pinned_admissions,interests,grants}`, starts Core #2 on a distinct loopback port (Phase 2 `C08`–`C10`), and asserts `DEV31_CRITERION_01..10=PASS`, `DEV31_SPACES_MATRIX_JSON`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, and 10 distinct PNG SHA-256 hashes.
2. `apps/mini-app/e2e/dev31_browser.mjs`
   - Pure Node 22.14.0 ESM headless Chromium CDP suite (zero npm dependencies, verbatim `mintDirectStepUpProof` matching `dev26_browser.mjs`).
   - Covers all 5 DEV-31 features (`FC-SPACE-STARTER`, `FC-SPACE-INTEREST`, `FC-SPACE-REQUEST`, `FC-SPACE-GRANT`, `FC-SPACE-RESOURCE-GUARD`) and all 10 criteria (`C01`–`C10`) with 10 distinct validated PNG screenshots (`01_spaces_catalog.png`..`10_english_spaces.png`).
3. `docs/development/DEV-31/stream-9/REPORT.md`
   - This stream handoff report.

## 2. Criterion & Screenshot Coverage Matrix (`C01`–`C10`)

| Criterion | Functional Scope Verified | Screenshot |
|---|---|---|
| `DEV31_CRITERION_01=PASS` | Live `/app/spaces` SPA + CSP + immutable vendor script, `CR-03.spaces.{list,projection}.v1`, kind/query filtering, `FORUM_TOPIC` (`res-alpha-topic`) `navigation_only=true` / `NAVIGATION_ONLY` / `eligible_for_request=false`, foreign tenant `proj-beta` `404 NOT_FOUND` | `01_spaces_catalog.png` |
| `DEV31_CRITERION_02=PASS` | `CR-01.initial_spaces.publish.v1` missing Step-Up `403`, Moderator `403`, `FORUM_TOPIC` `409` without burning proof, UI rev 2 publish with Step-Up (`comm-alpha`), single-use proof replay `409`, rev 1 `SUPERSEDED` + `grant-alpha-legacy-1` untouched | `02_starter_policy_publish.png` |
| `DEV31_CRITERION_03=PASS` | Member saves `discussion` + `news` tags via `interest-tag-*` & `interests-save-btn` (`CR-03.spaces.interest.v1`), `space-topic-nav-res-alpha-topic` shown with zero request button | `03_interests_and_topic_nav.png` |
| `DEV31_CRITERION_04=PASS` | `CR-08.grant.grant.v1` & `CR-06.access.request.v1` on `FORUM_TOPIC` rejected (`409`); Applicant requests `res-alpha-vip` via UI (`CR-06` `ADDITIONAL`) -> Owner `CR-07 APPROVE` -> `AccessGrant` issued | `04_additional_space_request.png` |
| `DEV31_CRITERION_05=PASS` | Moderator `CR-08.grant.grant.v1` `403`, Owner UI direct grant (`res-alpha-app`), `CR-08.grant.{read,list}.v1` honest `observation_state != PRESENT`, idempotent replay + `CR-10.operation.read.v1` | `05_grant_issued.png` |
| `DEV31_CRITERION_06=PASS` | CAS `409 VERSION_CONFLICT`, UI `grant-revoke-grant-alpha-seed-1` (`REVOKED` v2), repeat revoke `409 INVALID_STATE`, UI `grant-expire-*` (`EXPIRED` v2), repeat expire `409 INVALID_STATE` | `06_grant_revoked_expired.png` |
| `DEV31_CRITERION_07=PASS` | Active `MANUAL` sanction blocks `CR-08.grant.grant.v1` (`409 INVALID_STATE`) and remains `IN_FORCE`; Applicant onboarding submit + Owner `JOIN` approval pins rev 2 starter grants in `OnboardingStatusView` Row 3 (`onboarding-starter-pin`, `onboarding-grants-list`) | `07_onboarding_grant_status.png` |
| `DEV31_CRITERION_08=PASS` | Post-`SIGTERM` PG durability across policy rev 2, grants (`GRANTED`/`REVOKED`/`EXPIRED`), member interests, and applicant rev 2 pin; `320x640` mobile zero horizontal overflow & `>= 44px` touch targets | `08_mobile_320px.png` |
| `DEV31_CRITERION_09=PASS` | `1280x800` desktop overview, keyboard `Tab` focus traversal, `spaces-offline-banner` under offline emulation and clean recovery | `09_desktop_spaces.png` |
| `DEV31_CRITERION_10=PASS` | Pure English `/app/spaces` via `lang-quick-toggle` (`0` Cyrillic, `0` raw i18n keys), clean runtime (`0` exceptions/errors/external origins), `0` secret leaks, 10 distinct PNGs, `DEV31_SPACES_MATRIX_JSON` | `10_english_spaces.png` |

## 3. Seam Note Reported to Coordinator (`#490`)

- During static verification of `WAVE3A_MERGE=9428139f`, S9 identified that `crates/runtime/src/core_ops/access_queue/queue.rs:424-430` validates `CR-06.access.request.v1` solely against `entry.resource_meta` (which lacks DEV-31 `spaces.resources` such as `res-alpha-vip` and `res-alpha-topic`), which causes `404 RESOURCE_NOT_FOUND` on `C04` until S1 wires the `spaces.resources` guard/lookup in `browser_session.rs::handle_access_queue_contract`. Reported on board `#490`; S9 did not touch any S1 files.

## 4. Static Verification Summary

- Verified exclusive 3-file diff scope, LF-only (`0` CR), `0` tabs, Rust 1.85.0 / edition 2024 compliance (`0` let-chains, `0` `let gen`, `0` ambient wall-clock calls), all 14 `DEV31_*` env vars, all 10 PNG names, all contract IDs against `crates/runtime/src/core_ops/**`, all concrete & dynamic `data-testid`s against `apps/mini-app/src/**/*.tsx`, and `0` sensitive output patterns.

## 5. Surgical CI Fix — `dev31-functional-02` (`BROWSER_FAIL_C04_ADDITIONAL_REQUEST`)

- Updated `CR-06.access.request.v1` negative `FORUM_TOPIC` check (`topicReqDeny`) in `apps/mini-app/e2e/dev31_browser.mjs` from `expected_version: 0` to `expected_version: 1` (matching `access_queue/queue.rs:354` `expected_version >= 1` requirement) so the request reaches the `409 FORUM_TOPIC_NOT_GRANTABLE` guard cleanly; verified zero remaining `expected_version: 0` calls across `dev31_browser.mjs` and `dev31_functional.rs`.
- Added an explicit `waitForSelector('[data-testid="spaces-grants-panel"] .state-panel--ok')` after clicking `grant-submit-btn` in `C05` to eliminate any submit/readback race.


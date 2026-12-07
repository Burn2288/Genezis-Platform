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

## Wave 4 Final Verification Audit

- **Audited Commit (`ARCHIVE_MERGE`):** `708f7d175f8dcdcea57c40c7179c6a1e6fea2b93` (tree `25d27e08bd3e512c8aa2fbe5fde29a34a89028f1`)
- **Tested Source:** `d2bf01e5f1810285651058268b4ab8568036f1f8` (tree `ff90e272e79ca744066acc10717a374c06172464`)
- **Confirming CI Run:** `dev31-functional-03` — Run `47908822787` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47908822787`, Artifacts `16100252545` & `16099817493`)
- **Verdict:** **PASS** (`0` errors, `0` code/test/script/PNG changes)

| Audit Check | Result | Verified Evidence |
|---|---|---|
| `d2bf01e5..708f7d17` scope | `PASS` | Strictly `15` files inside `docs/development/DEV-31/**` (`ci/dev31-functional-03/**` + `stream-10/REPORT.md`); `0` code/test/runner changes after `Tested Source` |
| `1d9090ed..708f7d17` protected paths | `PASS` | `55` changed files; `0` diffs in `docs/d2/v2/**`, `docs/auditor/**`, `.github/**`, `scripts/ci/**`, `DEV-01..30/**`, `Cargo.*`, `apps/mini-app/package*.json`, `vendor/**`, `crates/secret_resolver/**` |
| Criteria & Features | `PASS` | `DEV31_CRITERION_01..10=PASS` (`10/10`); `DEV31_SPACES_MATRIX_JSON` validated via `run_functional.py::validate_spaces_matrix_line` (`FC-SPACE-STARTER`, `FC-SPACE-INTEREST`, `FC-SPACE-REQUEST`, `FC-SPACE-GRANT`, `FC-SPACE-RESOURCE-GUARD` = `PASS`, `restart_persisted=true`, `scenarios_count=10`) |
| Governance & Secret Hygiene | `PASS` | `TELEGRAM_LIVE_GUI_NOT_RUN=true`, `GUI_NOT_RUN=false`, `achieved_level=NONE`, `production_ready=false`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `0` secrets/tokens/DSN/PII in `functional.stdout.txt` |
| Archived Text/JSON Parity | `PASS` | `CI_RUN_MANIFEST.json` (`3861` B, `040b7b83328fb3cb2ab329811581c5ea51d276d8865a8b117b0c7c954e8115da`), `RESULT_SUMMARY.json` (`536` B, `c0a35304abebdf8210dc1a08a8b16b94b6ca6080b0763310f79f041304abf575`), `functional.stdout.txt` (`2690` B, `914165725ca963c88a0842a2b98eac1331dde3cfa7af553f170aca06a2097926`), `ARTIFACT_INDEX.json` (`4055` B, `46cb3f678e4fe757fcb8e7340b6a70400f9e410ea91ad0ec9e74a41cd77b713e`) |
| 10 Archived PNG Parity | `PASS` | `10/10` distinct hashes (`743,230` B total), 1:1 parity across disk, `CI_RUN_MANIFEST.json`, `ARTIFACT_INDEX.json`, and `functional.stdout.txt`; valid PNG magic/dims, `0` disallowed text chunks |

### Verified 10-PNG SHA-256 Parity Table (`dev31-functional-03`)

| # | Filename | Dims | Bytes | Recomputed SHA-256 (Disk == Manifest == Stdout == Index) |
|---|---|---|---:|---|
| 1 | `01_spaces_catalog.png` | `390x844` | `73880` | `07194d26d0da17428221a9ce53f548d086764adf79e4ff977b032b2ebea6ac93` |
| 2 | `02_starter_policy_publish.png` | `390x844` | `81628` | `3a2a3116e77b4b54cb498f8b8f0b08bbae4945398f9e81f7bcc183ef2e7b5956` |
| 3 | `03_interests_and_topic_nav.png` | `390x844` | `64485` | `1cc62ba134a9e963e6706d01d80b279c5602857d305e77a809769443b4faf0ec` |
| 4 | `04_additional_space_request.png` | `390x844` | `74799` | `e11ed7c3026b844ac18020e4f523a28ef99afe2be01359b9942ab1a68f9c8e57` |
| 5 | `05_grant_issued.png` | `390x844` | `74541` | `1708eb02121e75903fc20a7534c091bbdcb7a9957ef96ab5293204697e1c0ddf` |
| 6 | `06_grant_revoked_expired.png` | `390x844` | `76612` | `1dfca1d9d7c1bdd72ede2d4a2185ab127aebf84997b4aef9ab24af974adb3d19` |
| 7 | `07_onboarding_grant_status.png` | `390x844` | `80602` | `be36fb7b33a01c6cbbf2e320dc26dd7bce8d08aaad3d93a88cc385634f8f0857` |
| 8 | `08_mobile_320px.png` | `320x640` | `52683` | `672b80f35eb19600eab5e41f1d1168577722ea1606294aa26203aea0c98b1b83` |
| 9 | `09_desktop_spaces.png` | `1280x800` | `93979` | `cbdd87476c7e6bba4fdd7911e40d0dbad418e154ddb56d7b8adb4c7b756e8145` |
| 10 | `10_english_spaces.png` | `390x844` | `70021` | `4154883811daea697ae0a02dec4720b7e623bc05f7407b247e3c402a202cf1d3` |



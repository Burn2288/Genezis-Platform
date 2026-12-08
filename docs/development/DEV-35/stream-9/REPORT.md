# DEV-35 Stream 9 Report — Functional & Chromium E2E Harness

- **Stream:** `s9` (QA / Functional & Chromium E2E)
- **Branch:** `s9-dev35`
- **Base Commit:** `5b470a051b9e73f4290821d73ff8e04268f1e641` (`WAVE3A_SHA`)
- **Level:** `FUNCTIONAL_TEST` (`audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`)

## 1. Exclusive Owned Files Delivered

1. `crates/runtime/tests/dev35_functional.rs`
   - Exposes `dev35_detectors_functional_test` (`#[test] #[ignore]`, 64 MiB tokio worker stack).
   - Consumes all `DEV35_*` / `DEV35_TEST_*` runner environment variables from `docs/development/DEV-35/run_functional.py` (`DEPLOYMENT_ID = "dep-dev35-functional"`, `REL_V1 = "rel-dev35-v1"`).
   - Verifies blank `dev35_core` database, signs and verifies `apps/mini-app/dist` bundle (including fail-closed tamper exit `78`), installs static config + DEV-10/11 TLS `verify-full` PostgreSQL schemas, runs Core #1 (Phase 1 `C01`–`C06`), sends `SIGTERM`, inspects `dev11_mfa.state` (`payload::text`) directly for durable `detectors` state (`review_items`, `flood_windows` containing 64-hex SHA-256 `message_text_hash` and `0` raw flood text canary, separated `FLOOD` and `PROTECTION` `suppression_states`, `protection_modes`/`protection_history`, `newcomer_episodes`, `audit_log`), starts Core #2 on a distinct loopback port (Phase 2 `C07`–`C10`), and asserts `DEV35_CRITERION_01..10=PASS`, `DEV35_DETECTORS_MATRIX_JSON` (`4/4` features `PASS`), `TELEGRAM_LIVE_GUI_NOT_RUN=true`, and 10 distinct PNG SHA-256 hashes.
2. `apps/mini-app/e2e/dev35_browser.mjs`
   - Pure Node 22.14.0 ESM headless Chromium CDP suite (zero npm dependencies).
   - Covers `FC-MOD-ANTI-SPAM`, `FC-MOD-ANTI-PROFANITY`, `FC-MOD-ANTI-FLOOD`, and `FC-MOD-NEWCOMER-RAID` across all 10 criteria (`C01`–`C10`) with 10 distinct validated PNG screenshots (`01_protection_workspace.png`..`10_english_protection.png`, exact `320px` width on `08_mobile_320px.png`, `1200x600` min on `09_desktop_protection.png`).
3. `docs/development/DEV-35/stream-9/REPORT.md`
   - This stream handoff report.

## 2. Criterion & Screenshot Coverage Matrix (`C01`–`C10`)

| Criterion | Functional Scope Verified | Screenshot |
|---|---|---|
| `DEV35_CRITERION_01=PASS` | Live `/app/protection` SPA + CSP + immutable vendor script, `protection-nonclaim-banner`, RBAC (`mod` read/eval/review `200` and `403` on `policy.update`, `protection.start`, `protection.stop`, `add_subject_exception`; `member` `403`; unjoined `applicant` `404`/`403`; foreign `proj-beta` `404`) | `01_protection_workspace.png` |
| `DEV35_CRITERION_02=PASS` | `FC-MOD-ANTI-SPAM`: denied link `promo-spam.invalid` -> `MATCH` + `REVIEW`, text-exception `docs.genezis.example` -> `NO_MATCH`, allowlist & `FALSE_POSITIVE` (`add_subject_exception=true`) -> `NO_MATCH`, CAS `409` | `02_anti_spam_review.png` |
| `DEV35_CRITERION_03=PASS` | `FC-MOD-ANTI-PROFANITY`: `RU` policy raw token `"плохослово_синтетик"` preserved verbatim across UI `RU <-> EN` switch, RU match -> `REVIEW`, quoted/context-exempt -> `NO_MATCH`, `EN` policy `"badword_synth"` -> `MATCH` | `03_anti_profanity_review.png` |
| `DEV35_CRITERION_04=PASS` | `FC-MOD-ANTI-FLOOD`: `m1..m6` at `0..5s` -> counts `1..6` + 1 review; dup `m6` & `is_edit=true` -> 0 increment; identical-text `m7` -> count `7`, 0 new review; `t=10_000` evicts `m1`; backward clock -> `409 CLOCK_UNSAFE`; privacy canary absent | `04_anti_flood_sliding_window.png` |
| `DEV35_CRITERION_05=PASS` | Rolling 24h `SuppressionState`: `23:59Z` eligible -> `00:01Z` next calendar day suppressed (`notification_eligible=false`) -> post-24h eligible again | `05_rolling_24h_suppression.png` |
| `DEV35_CRITERION_06=PASS` | `FC-MOD-NEWCOMER-RAID`: missing Step-Up `403`, Step-Up start `12:00Z` `900s` (`expires_at=12:15:00Z`), younger verified join -> `NEWCOMER_PROTECTION_REVIEW` + independent `PROTECTION` suppression, dup join -> `DUPLICATE_JOIN_DEDUP`, unknown history -> `UNKNOWN_HISTORY`, `12:15:00Z` -> `MODE_EXPIRED`, consumed Step-Up replay -> `409`, UI Step-Up stop -> `STOPPED` | `06_newcomer_raid_protection.png` |
| `DEV35_CRITERION_07=PASS` | Post-`SIGTERM` PG durability verified on fresh port: persisted review history, flood windows, separated `FLOOD`/`PROTECTION` suppression states, `EXPIRED` & `STOPPED` protection history, `audit_log`, zero raw flood text | `07_post_restart_protection.png` |
| `DEV35_CRITERION_08=PASS` | Exact `320x640` mobile viewport zero horizontal overflow (`scrollWidth <= 320`) & `>= 44px` touch targets | `08_mobile_320px.png` |
| `DEV35_CRITERION_09=PASS` | `1280x800` desktop overview, keyboard `Tab` focus traversal, `protection-offline-banner` under offline emulation and clean online recovery | `09_desktop_protection.png` |
| `DEV35_CRITERION_10=PASS` | Pure English `/app/protection` & header with `EN` profanity policy active (`0` Cyrillic, `0` raw i18n keys), clean runtime, `0` secret leaks, 10 distinct PNGs, `DEV35_DETECTORS_MATRIX_JSON` (`4/4` features `PASS`) | `10_english_protection.png` |

## 3. Static Verification Summary

- Verified exclusive 3-file diff scope, LF-only (`0` CR), `0` tabs, Rust 1.85.0 / edition 2024 compliance (`0` let-chains, `0` `let gen`, `0` ambient wall-clock calls), all `DEV35_*` env vars, all 10 PNG names, `0` `expected_version: 0` calls, all contract IDs verified in `crates/runtime/src/**`, all `data-testid`s verified in `apps/mini-app/src/**/*.tsx`, `DEV35_DETECTORS_MATRIX_JSON` validated directly against S10's `run_functional.py::validate_detectors_matrix_line`, and `0` sensitive output patterns.
- Targeted CI fix (`dev35-functional-03`): updated `mintStepUpProof` in `apps/mini-app/e2e/dev35_browser.mjs` to match `BrowserAssuranceStartInput` / `BrowserAssuranceCompleteInput` / `AssuranceEstablishInput` 1:1 (removed unknown `factor_kind`, parsed `browser_receipt_id` from `authorization_url` query params), and added granular `C06_*` step tags (`C06_NO_SU`, `C06_UI_START`, `C06_UI_JOIN`, `C06_DUP_UNK_EXP`, `C06_START2_REPLAY`, `C06_UI_STOP`).

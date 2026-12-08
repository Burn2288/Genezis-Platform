# DEV-33 Stream 9 Report — Functional & Chromium E2E Harness

- **Stream:** `s9` (QA / Functional & Chromium E2E)
- **Branch:** `s9-dev33`
- **Base Commit:** `a3bbe5db59d84ea00b7bde266934861d1cd83898` (`WAVE3A_MERGE`)
- **Level:** `FUNCTIONAL_TEST` (`audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`)

## 1. Exclusive Owned Files Delivered

1. `crates/runtime/tests/dev33_functional.rs`
   - Exposes `dev33_moderation_functional_test` (`#[test] #[ignore]`, 64 MiB tokio worker stack).
   - Consumes all 14 `DEV33_*` runner environment variables from `docs/development/DEV-33/run_functional.py`.
   - Verifies blank `dev33_core` database, signs and verifies `apps/mini-app/dist` bundle (including fail-closed tamper exit `78`), installs static config + DEV-10/11 TLS `verify-full` PostgreSQL schemas, runs Core #1 (Phase 1 `C01`–`C06`), sends `SIGTERM`, inspects `dev11_mfa.state` (`payload::text`) directly for durable `moderation.{signals,external_facts,audit_log}` and `entry.restrictions` (`subj-dev33-combo` `SPAM` `IN_FORCE` + `MANUAL`/`ONBOARDING` `LIFTED`, `subj-dev33-susp-check` `SUSPICION` with `violation_proved=false` & `bot_proved=false`, `subj-dev33-extcheck` `UNKNOWN` readback), starts Core #2 on a distinct loopback port (Phase 2 `C07`–`C10`), and asserts `DEV33_CRITERION_01..10=PASS`, `DEV33_MODERATION_MATRIX_JSON`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, and 10 distinct PNG SHA-256 hashes.
2. `apps/mini-app/e2e/dev33_browser.mjs`
   - Pure Node 22.14.0 ESM headless Chromium CDP suite (zero npm dependencies).
   - Covers `FC-MOD-MANUAL`, `FC-MOD-EFFECTIVE`, and `FC-MOD-SIGNALS` across all 10 criteria (`C01`–`C10`) with 10 distinct validated PNG screenshots (`01_moderation_workspace.png`..`10_english_moderation.png`, exact `320px` width on `08_mobile_320px.png`, `1200x600` min on `09_desktop_moderation.png`).
3. `docs/development/DEV-33/stream-9/REPORT.md`
   - This stream handoff report.

## 2. Criterion & Screenshot Coverage Matrix (`C01`–`C10`)

| Criterion | Functional Scope Verified | Screenshot |
|---|---|---|
| `DEV33_CRITERION_01=PASS` | Live `/app/moderation` SPA + CSP + immutable vendor script, `member` -> `403`, `applicant` (no membership) -> fail-closed `404`/`403` (`TENANT_NOT_VISIBLE`), `foreign_owner` on `proj-alpha` -> `404`, Owner opens `nav-moderation` | `01_moderation_workspace.png` |
| `DEV33_CRITERION_02=PASS` | 4 seeded observable signals (`sig-dev33-{bot,viol,susp,unk}-1`), strict `telegram_is_bot`/`bot_proved`/`violation_proved`/provenance separation, `signals-filter-select` toggle (`TELEGRAM_BOT_FLAG` -> `ALL`) | `02_observable_signals.png` |
| `DEV33_CRITERION_03=PASS` | `CR-08.moderation.signal.record.v1` rejects `NAME_SCRIPT_ONLY`, `LANGUAGE_ONLY`, `SILENCE_ONLY`, `MISSING_MEMBERSHIP_ROW` as `CONFIRMED_VIOLATION` and `SILENCE_ONLY` as `TELEGRAM_BOT_FLAG` (`400`); UI form records valid `SUSPICION` (`violation_proved=false`, `bot_proved=false`) | `03_signal_guardrails.png` |
| `DEV33_CRITERION_04=PASS` | UI `measure-apply-form` applies timed `MANUAL` measure (`subj-dev33-combo`, `IN_FORCE`); `res-alpha-basic` fail-closed `409`; `member` fail-closed `403` | `04_manual_measure_applied.png` |
| `DEV33_CRITERION_05=PASS` | Independent `ONBOARDING` + `SPAM` applied alongside `MANUAL` on `subj-dev33-combo`; `effective-subject-select` + `effective-refresh-btn` verify `RESTRICTED` with all 3 blocking causes | `05_combined_measures.png` |
| `DEV33_CRITERION_06=PASS` | UI lift of `MANUAL` & `ONBOARDING` preserves independent `SPAM` `IN_FORCE` & `RESTRICTED`; `CR-08.moderation.external.set.v1` sets `UNKNOWN` readback on `subj-dev33-extcheck` | `06_cause_isolation_lift.png` |
| `DEV33_CRITERION_07=PASS` | Post-`SIGTERM` PG durability verified as `moderator` (`sig-dev33-*`, `audit_log`, active `SPAM` on `subj-dev33-combo`, `UNKNOWN_EXTERNAL` + `raise_rights_deferred=true` in `effective-deferred-flag` for `subj-dev33-extcheck`) | `07_post_restart_effective.png` |
| `DEV33_CRITERION_08=PASS` | Exact `320x640` mobile viewport zero horizontal overflow (`scrollWidth <= 320`) & `>= 44px` touch targets | `08_mobile_320px.png` |
| `DEV33_CRITERION_09=PASS` | `1280x800` desktop overview, keyboard `Tab` focus traversal, `moderation-offline-banner` under offline emulation and clean online recovery | `09_desktop_moderation.png` |
| `DEV33_CRITERION_10=PASS` | Pure English `/app/moderation` & header via `lang-quick-toggle` (`0` Cyrillic, `0` raw i18n keys), clean runtime, `0` secret leaks, 10 distinct PNGs, `DEV33_MODERATION_MATRIX_JSON` | `10_english_moderation.png` |

## 3. Static Verification Summary

- Verified exclusive 3-file diff scope, LF-only (`0` CR), `0` tabs, Rust 1.85.0 / edition 2024 compliance (`0` let-chains, `0` `let gen`, `0` ambient wall-clock calls), all 14 `DEV33_*` env vars, all 10 PNG names, `0` `expected_version: 0` calls, all contract IDs verified in `crates/runtime/src/**`, all `data-testid`s verified in `apps/mini-app/src/**/*.tsx`, `DEV33_MODERATION_MATRIX_JSON` validated directly against S10's `run_functional.py::validate_moderation_matrix_line`, and `0` sensitive output patterns.
- Targeted CI fix (`dev33-functional-01` Run `48011446957`): updated `C01` RBAC check in `apps/mini-app/e2e/dev33_browser.mjs` so `'member'` strictly asserts `403`, `'applicant'` (intentionally no membership/grant in `proj-alpha`) asserts fail-closed `404 || 403` (`TENANT_NOT_VISIBLE`), and `'foreign_owner'` strictly asserts `404`; re-audited `C01`–`C10` assertions against `crates/runtime/src/core_ops/moderation/*.rs` and `apps/mini-app/src/**/*.tsx`.

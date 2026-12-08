# DEV-34 Stream 9 Report — Functional & Chromium E2E Harness

- **Stream:** `s9` (QA / Functional & Chromium E2E)
- **Branch:** `s9-dev34`
- **Base Commit:** `4a9a2b1c2a041a4a3e21fed78bb124d0a2ea021d` (`WAVE3A_MERGE`)
- **Level:** `FUNCTIONAL_TEST` (`audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`)

## 1. Exclusive Owned Files Delivered

1. `crates/runtime/tests/dev34_functional.rs`
   - Exposes `dev34_rule_editors_functional_test` (`#[test] #[ignore]`, 64 MiB tokio worker stack).
   - Consumes all `DEV34_*` runner environment variables from `docs/development/DEV-34/run_functional.py` (`DEPLOYMENT_ID = "dep-dev34-functional"`, `REL_V1 = "rel-dev34-v1"`).
   - Verifies blank `dev34_core` database, signs and verifies `apps/mini-app/dist` bundle (including fail-closed tamper exit `78`), installs static config + DEV-10/11 TLS `verify-full` PostgreSQL schemas, runs Core #1 (Phase 1 `C01`–`C06`), sends `SIGTERM`, inspects `dev11_mfa.state` (`payload::text`) directly for durable `rule_editor.{rules,durable_quota_used,effects_emitted_count,audit_log}` (`durable_quota_used == 0`, `effects_emitted_count == 0`, `rule-alpha-custom-1` `v6 PUBLISHED` with `rolled_back_from_version == Some(3)` and preserved `predicate.op == "all"`, `rule-alpha-spam-disable` `DISABLED`), starts Core #2 on a distinct loopback port (Phase 2 `C07`–`C10`), and asserts `DEV34_CRITERION_01..10=PASS`, `DEV34_RULES_MATRIX_JSON` (`6/6` features `PASS`), `TELEGRAM_LIVE_GUI_NOT_RUN=true`, and 10 distinct PNG SHA-256 hashes.
2. `apps/mini-app/e2e/dev34_browser.mjs`
   - Pure Node 22.14.0 ESM headless Chromium CDP suite (zero npm dependencies).
   - Covers `FC-UX-SIMPLE-EDIT`, `FC-UX-ADVANCED-EDIT`, `FC-MOD-RULE`, `FC-MOD-PREVIEW`, `FC-MOD-PUBLISH`, and `FC-MOD-ROLLBACK` across all 10 criteria (`C01`–`C10`) with 10 distinct validated PNG screenshots (`01_rules_workspace.png`..`10_english_rules.png`, exact `320px` width on `08_mobile_320px.png`, `1200x600` min on `09_desktop_rules.png`).
3. `docs/development/DEV-34/stream-9/REPORT.md`
   - This stream handoff report.

## 2. Criterion & Screenshot Coverage Matrix (`C01`–`C10`)

| Criterion | Functional Scope Verified | Screenshot |
|---|---|---|
| `DEV34_CRITERION_01=PASS` | Live `/app/rules` SPA + CSP + immutable vendor script; RBAC (`member` -> `403`, unjoined `applicant` -> fail-closed `404`/`403`, `foreign_owner` -> `404`, `moderator` -> `200` projection & preview + `403` draft/publish); DEV-25 empty-input `CR-09.rule.publish.v1` preflight fallback -> `409 INVALID_STATE`; Owner opens `nav-rules`, `CR-09.rule.list.v1` returns `>= 2` seeded rules | `01_rules_workspace.png` |
| `DEV34_CRITERION_02=PASS` | Simple Editor creates `rule-alpha-custom-1` (`v1 DRAFT`, priority `75`, `contains` `promo.invalid`, `warn`); CAS mismatch (`expected_version: 99`) -> `409`; invalid regexes `(abc` & `a{1,5}` -> `400` | `02_simple_rule_editor.png` |
| `DEV34_CRITERION_03=PASS` | Switch `SIMPLE -> ADVANCED`, author nested `all` + `regex` (`^Check.*http://.*`) + `subject.isNewcomer=true` AST, toggle `ADVANCED -> SIMPLE` (`simple-complex-preserved-banner` visible) -> `ADVANCED` verifying lossless AST preservation, save `v2 DRAFT` | `03_advanced_lossless_roundtrip.png` |
| `DEV34_CRITERION_04=PASS` | Dry-run preview on `sample-msg-promo-link` renders `MATCH` with `0` durable quota & `0` emitted effects; API confirms `NO_MATCH` on `sample-msg-clean-chat`, `NOT_EVALUATED` on `[]`, and projection `0`/`0` counters | `04_preview_dry_run.png` |
| `DEV34_CRITERION_05=PASS` | Missing Step-Up -> `403`; UI Step-Up publish creates immutable `v3 PUBLISHED`; save `v4 DRAFT` (priority `85`); replaying consumed Step-Up proof -> `409`; fresh Step-Up UI publish creates `v5 PUBLISHED` | `05_published_stepup.png` |
| `DEV34_CRITERION_06=PASS` | UI Step-Up rollback to `v3` appends monotonic `v6 PUBLISHED` (`rolled_back_from_version=3`, priority `75`, `all` AST preserved, `v1..v6` immutable); UI Step-Up disable transitions `rule-alpha-spam-disable` to `v3 DISABLED` | `06_rollback_and_disable.png` |
| `DEV34_CRITERION_07=PASS` | Post-`SIGTERM` PG durability verified as `owner` (`v6` rollback + preserved complex AST banner, `rule-alpha-spam-disable` `DISABLED`, `audit_log >= 5`, `durable_quota_used=0`, `effects_emitted_count=0`) | `07_post_restart_history.png` |
| `DEV34_CRITERION_08=PASS` | Exact `320x640` mobile viewport zero horizontal overflow (`scrollWidth <= 320`) & `>= 44px` touch targets | `08_mobile_320px.png` |
| `DEV34_CRITERION_09=PASS` | `1280x800` desktop overview, keyboard `Tab` focus traversal, `rules-offline-banner` under offline emulation and clean online recovery | `09_desktop_rules.png` |
| `DEV34_CRITERION_10=PASS` | Pure English `/app/rules` & header via `lang-quick-toggle` (`0` Cyrillic, `0` raw i18n keys), clean runtime, `0` secret leaks, 10 distinct PNGs, `DEV34_RULES_MATRIX_JSON` (`6/6` features `PASS`) | `10_english_rules.png` |

## 3. Static Verification Summary

- Verified exclusive 3-file diff scope, LF-only (`0` CR), `0` tabs, Rust 1.85.0 / edition 2024 compliance (`0` let-chains, `0` `let gen`, `0` ambient wall-clock calls), all `DEV34_*` env vars, all 10 PNG names, `0` `expected_version: 0` calls, all contract IDs verified in `crates/runtime/src/**`, all `data-testid`s verified in `apps/mini-app/src/**/*.tsx`, `DEV34_RULES_MATRIX_JSON` validated directly against S10's `run_functional.py::validate_rules_matrix_line`, and `0` sensitive output patterns.

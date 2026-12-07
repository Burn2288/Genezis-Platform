# DEV-28 Stream 9 Report — Integrated Rust Functional Test & Real Headless Chromium E2E

- **Stream:** `s9`
- **Branch:** `s9-dev28`
- **Wave 3 Base Commit:** `ecf8cdbfcfd326eca3284ceba5c1f53e44b15554` (`tree ab1ad2ccb2fd96cf863a9f9dbb165b41f7eeb7de`)
- **Level:** `FUNCTIONAL_TEST` (`audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`)

## 1. Exclusive File Manifest (3 Owned Files)

| # | Path | Status | Responsibility |
|---|---|---|---|
| 1 | `crates/runtime/tests/dev28_functional.rs` | Created | Isolated Linux `#[test] #[ignore]` integration harness (`dev28_attribution_analytics_e2e_functional_test`) matching all 14 `DEV28_*` env vars from `docs/development/DEV-28/run_functional.py`, TLS `verify-full` `dev28_core` PostgreSQL, signed web bundle tamper test, Phase 1 -> `SIGTERM` restart -> PG durability check on `dev11_mfa.state` -> Phase 2, `DEV28_CRITERION_01..10=PASS`, `DEV28_METRICS_VECTOR_JSON=...`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, and 18 distinct PNG SHA-256 verification |
| 2 | `apps/mini-app/e2e/dev28_browser.mjs` | Created | Pure Node 22.14.0 ESM headless Chromium CDP E2E harness driving Criteria `C01`–`C10`, Scenarios A–L, `10/7/4` + `1/3` control cohort verification, live correction/deletion recalculation, snapshot cursor `409 VERSION_CONFLICT`, capability split (`source.aggregate.read` vs `source.answer.read`), cross-tenant isolation, responsive/EN/a11y/offline checks, sticky-header-aware framing, and 18 distinct validated PNG captures |
| 3 | `docs/development/DEV-28/stream-9/REPORT.md` | Created | Stream 9 handoff report |

## 2. Acceptance Criteria (`C01`–`C10`) & 18-PNG Mapping

| Criterion | Phase | Verification Coverage | PNG Artifact(s) |
|---|---|---|---|
| `C01` | 1 | Strict CSP, `no-store`, `nosniff`, immutable vendored `telegram-web-app.js`, `/app/entry` + `/app/analytics` SPA routes, `nav-analytics` navigation for `owner`, clean runtime (`0` exceptions/console errors/failed assets/external origins) | — |
| `C02` | 1 | Active `CampaignMappingRevision` v1 publish (`map-alpha`), `INITIAL_PRESENT`, `5x` duplicate `OBSERVED_ROUTE` replay (`1` insert + `4` idempotent dedups with identical `evidence_id` & `accepted_at`), `applicant` source capture & status view separation | `01_source_capture_mobile.png`, `02_observed_campaign_self_report.png` |
| `C03` | 1 | Future inactive mapping (`revision=2, active=false`) stays inert, active `revision=3` publish preserves historical `revision=1` (`camp-alpha-tg-v1`) on gen-1 touch, canonical `CR-05.source.read.v1` `quality="OBSERVED"` | — |
| `C04` | 1 | `APP_OPEN_IGNORED` and duplicate `INITIAL_PRESENT` keep `entry_generation=1`; trusted `LEFT_ABSENT -> REENTER_PRESENT` advances to `entry_generation=2` preserving `first_touch` (`v1`) and updating `last_touch` (`v3`); `applicant_2` verifies `CR-04.onboarding.start.v1` `REUSED_FORM` (`version=1, state="SUBMITTED", reused_from_submission_id`) | `03_first_last_touch.png`, `04_confirmed_reentry.png` |
| `C05` | 1 | `applicant` views `source-read-panel`, opens `source-correct-form`, corrects to `ch-friend-referral` (`CR-13.submission.correct.v1` -> `CORRECTED`), verifies `409 VERSION_CONFLICT` on stale `expected_version=1`, confirms `quality="CONFLICT"` with `observed_campaign_id` & `first_touch` unchanged | `05_source_answer_read.png`, `06_source_correction_form.png`, `07_source_correction_saved.png` |
| `C06` | 1 | `applicant` opens `source-delete-confirm-dialog`, confirms deletion (`CR-13.submission.delete.v1` -> `DELETION_PENDING`), verifies immediate `404` on `CR-05.source.read.v1`, `answer=null` in `SELF` projection, honest `APPLYING` + `["restore_barrier"]` on `CR-13.correction.read.v1`, and transition to `CONFIRMED` + `[]` after `CONFIRM_RESTORE_BARRIER` | `08_source_delete_confirmation.png`, `09_source_deleted_status.png` |
| `C07` | 1 | `SEED_CONTROL_COHORT` (`comm-analytics`, `comm-small`, `comm-empty`, `5x` dedup), live `CR-05.analytics.read.v1` + `ANALYTICS` projection verification (`10/12`, `7/10`, `4/10`, `1/3` + `7` excluded, `3/15`, unmerged `v1`/`v2`, `UNKNOWN`/`OTHER`), `privacy_agent` correction (`sub-ctrl-01` -> `2/3` discrepancy) + deletion (`sub-ctrl-02` -> `answered=9`), stale cursor `409 VERSION_CONFLICT`, and compact non-PII `DEV28_METRICS_VECTOR_JSON` | `10_analytics_overview.png`, `11_analytics_source_groups.png`, `12_analytics_coverage.png` |
| `C08` | 1 | Period filter (`empty_past` -> `analytics-empty-state`), small-group suppression (`comm-small` -> `suppressed=true`, `analytics-suppressed-banner`, zero `0%` leak), zero-denominator empty cohort (`comm-empty` -> `Нет данных`, zero `0%` leak) | `13_analytics_period_filter.png`, `14_analytics_suppressed.png`, `15_analytics_empty.png` |
| `C09` | 2 | Real `genezis-core` `SIGTERM` restart durability: deleted submission stays `404`, `sub-ctrl-02` remains excluded (`answered=9`), `analytics_only_admin` reads analytics (`200`) but is denied `CR-05.source.read.v1` (`403`), `applicant` denied analytics (`403` + `analytics-forbidden-state`), `foreign_owner` denied `proj-alpha` (`403`/`404`), `OnboardingStatusView` displays `Roadmap Task №25` (zero stale `DEV-28` queue wording) | — |
| `C10` | 2 | `320x640` mobile (zero horizontal overflow, `>=44px` touch targets), `1280x800` desktop (`>=1200x600`) + keyboard `Tab` traversal + `prefers-reduced-motion: reduce`, EN locale switch (zero raw i18n keys / Cyrillic leakage), CDP offline banner (`analytics-offline-banner`), strict `18/18` distinct PNG SHA-256 verification | `16_mobile_320px.png`, `17_desktop_analytics.png`, `18_analytics_english.png` |

## 3. Static Verification Summary

- **Local Windows Static Audits (no local Node/Cargo/Docker):**
  - Strictly 3 exclusive files touched (`git diff --name-only ecf8cdbfcfd326eca3284ceba5c1f53e44b15554`).
  - LF-only (`0` CR) and `0` tabs across all 3 files.
  - Rust 1.85.0 clean (`0` let-chains, `0` `Utc::now()`/`Local::now()`, balanced delimiters, `payload::text` PG query compatible with locked `sqlx` features).
  - Exact parity with `docs/development/DEV-28/run_functional.py`: all 14 `DEV28_*` env vars, all 18 PNG filenames and min dimensions, `DEV28_CRITERION_01..10=PASS`, `DEV28_METRICS_VECTOR_JSON=`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, and zero sensitive/PII leak patterns.
  - All locked `data-testid`s aligned with Wave 3 contracts (`S3`, `S5`, `S8`).
- **Live Runtime Execution:** Executes on Linux CI (`dev28-functional`) via `docs/development/DEV-28/run_functional.py`.
- **CI Fix #1 (`dev28-functional-02` -> `03`):** Added closed-schema required `form_version` and `rules_version` to `C04_APP2_SUBMIT1` `CR-05.source.submit.v1` payload and added `analytics-refresh-btn` reload + non-Cyrillic settle wait in `C10_EN` before capturing `18_analytics_english.png`.
- **CI Fix #2 (`dev28-functional-03` -> `04`):** Fixed `C08` framing (`13_analytics_period_filter.png` anchored on `analytics-period-select` with `2020` watermark settle wait, distinct from `15_analytics_empty.png` anchored on `analytics-empty-state` with `minDeltaFromY: m13.afterY`) and eliminated stale-DOM race on `14_analytics_suppressed.png` by waiting for `comm-small` masked KPI (`Скрыто|Hidden`, zero `%`) without `analytics-loading`.
- **CI Fix #3 (`dev28-functional-04` -> `05`):** Updated `C09_ROADMAP_LABEL` regex in `dev28_browser.mjs` to match Russian `Задача дорожной карты №25` cleanly.
- **CI Fix #4 (`dev28-functional-05` -> `06`):** Hardened `scrollBelowHeader` candidate search with visibility restore fallback, added `source-read-panel` settle wait in `C04`, added `onb-status-decision-badge` settle wait in `C09`, and hardened `C10` `comm-analytics` & EN refresh waits against `analytics-loading`.
- **CI Fix #5 (`dev28-functional-06` -> `07`):** Stripped canonical contract IDs (`CR-XX.*.vN`) before `assertNoRawI18nKeys` matching so `CR-05.analytics.read.v1` never false-positives as `analytics.read.v1`, and waited for `!lang-quick-toggle.disabled` before `analytics-refresh-btn` in `C10_EN`.
- **B28-01 Final Disposition (`#389`):** Added 3 live E2E assertions in `C07` verifying masked nullable fields (`choice_id`/`choice_label`/`campaign_id`/`campaign_revision === null`, counts `0`) on suppressed `source_groups`, zeroed `excluded_non_comparable_count` on post-delete suppressed `discrepancy_rate`, and empty `source_groups` + `null` `next_cursor` on top-suppressed `comm-small`.

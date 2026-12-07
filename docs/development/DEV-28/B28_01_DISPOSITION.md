# DEV-28 `B28-01` Final Disposition — Suppression Consistency

- **Verdict:** `RESOLVED_FOR_FUNCTIONAL_TEST_SCOPE`
- **Target Status:** `READY_FOR_DEV_28_FINAL_DISPOSITION`
- **Active Level:** `FUNCTIONAL_TEST` (`audit_2 = NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready = false`, `achieved_level = NONE`)
- **Audited Reference (Pre-Fix):** https://github.com/Burn2288/Genezis-Platform/blob/553fdb962b91bca8667f027a3c6265a7eedf0a5b/crates/runtime/src/core_ops/onboarding/analytics.rs#L816-L958
- **Fixed Tested Source (`dev28-functional-08`):** https://github.com/Burn2288/Genezis-Platform/blob/746429ca88a02441765fefe6cf7579b3b9e6fc15/crates/runtime/src/core_ops/onboarding/analytics.rs#L816-L990
- **Preserved Visual Evidence Artifact (`18` PNGs, untouched):** https://github.com/Burn2288/Genezis-Platform/actions/runs/47743551241/artifacts/16026617841 (`docs/development/DEV-28/ci/dev28-functional-07/`)
- **Confirming CI Run (`dev28-functional-08`):** https://github.com/Burn2288/Genezis-Platform/actions/runs/47778298620 (Artifacts: [`16041782704`](https://github.com/Burn2288/Genezis-Platform/actions/runs/47778298620/artifacts/16041782704), [`16041663268`](https://github.com/Burn2288/Genezis-Platform/actions/runs/47778298620/artifacts/16041663268))

---

## 1. Applicable Effective Suppression Policy (`FUNCTIONAL_TEST`)

- **Effective Policy Active at `FUNCTIONAL_TEST`:** `onboarding.suppression_policy = { enabled: true, min_group_size: 3, synthetic_policy: true }` (`METRIC_DEFINITIONS.md §2`; distinct from production review profile `k = 5` in `docs/d2/v2/12_AUTH_PRIVACY.md:116`, which remains reserved outside `FUNCTIONAL_TEST`).
- **Rule Summary:**
  1. **Top-level cohort threshold:** when `0 < raw_eligible_count < 3` or `0 < raw_answered_count < 3` (or complement suppression promotes the slice to `top_suppressed`), the entire slice is suppressed (`suppressed = true`). Per `docs/d2/v2/06_ONBOARDING.md:177` (*"Suppression не показывает точные значения/группы/cursor и не превращает placeholder 0 в число"*), zero counts (`0`), empty `source_groups = []`, `next_cursor = null`, and `suppressed = true` across all companion rate metrics are returned, and UI renders an explicit suppression notice without `0%`.
  2. **Source-group breakdown & complement suppression:** each `(form_id, form_version, choice_id, campaign_id, campaign_revision)` bucket with `0 < completed_count < 3` is suppressed; when `suppressed_count == 1`, the next smallest non-zero group is also suppressed (complement suppression) so `answered_count - sum(visible)` cannot invert the hidden count. On every suppressed placeholder row (`g.suppressed == true`), `completed_count = 0`, `unknown_count = 0`, AND nullable identifying metadata (`choice_id`, `choice_label`, `campaign_id`, `campaign_revision`) are masked to `null`.
  3. **Denominator-floor rule for extended rate metrics:** `observed_coverage`, `campaign_coverage`, `discrepancy_rate`, and `confirmed_reentry_rate` are computed when `!top_suppressed` and `denominator == 0 || denominator >= min_group_size (3)`, and are suppressed (`suppressed = true`, numerator/denominator/excluded = `0`) whenever `top_suppressed || (0 < denominator < 3)`.

---

## 2. Applicability Matrix Across All 10 Audited Items (`analytics.rs#L816-L990`)

| # | Field / Projection | Effective Policy Behavior (`746429ca88a02441765fefe6cf7579b3b9e6fc15`) | Exact Line Ref | Status |
|---|---|---|---|---|
| 1 | `eligible_count` | Zeroed (`0`) when `top_suppressed`; raw `0` (with `suppressed=false, zero_denominator=true`) when empty (`comm-empty`). | `L817-819, L897-909` | PASS |
| 2 | `answered_count` | Zeroed (`0`) when `top_suppressed`; raw count when `>= 3`; UI masks `0` behind suppression badge. | `L817-819, L897-909` | PASS |
| 3 | `unknown_count` | Zeroed (`0`) when `top_suppressed`; when `!top_suppressed`, tracks `hidden_unknown = raw_unknown_count - visible_unknown_sum` and returns `visible_unknown_sum` whenever `0 < hidden_unknown < 3` (closing Issue D1 mixed visible+suppressed `UNKNOWN` leak). | `L881-909` | FIXED & PASS |
| 4 | `source_groups` | Empty `[]` when `top_suppressed` (Issue B); when `!top_suppressed`, suppressed rows zero `completed_count`/`unknown_count` and mask `choice_id`, `choice_label`, `campaign_id`, `campaign_revision` to `null` (Issue D2). | `L836-895, L966-989` | FIXED & PASS |
| 5 | `observed_coverage` | Suppressed (`0/0, suppressed=true`) when `top_suppressed \|\| (0 < raw_answered_count < 3)`. | `L912-928` | PASS |
| 6 | `campaign_coverage` | Suppressed (`0/0, suppressed=true`) when `top_suppressed \|\| (0 < raw_answered_count < 3)`. | `L912-929` | PASS |
| 7 | `discrepancy_rate` | Suppressed (`0/0, excluded=0, suppressed=true`) when `top_suppressed \|\| (0 < raw_comparable_den < 3)`. Permissible when `raw_comparable_den >= 3` under denominator-floor rule. | `L932-948` | FIXED & PASS |
| 8 | `confirmed_reentry_rate` | Now checks `top_suppressed \|\| (0 < reentry_den < 3)` (Issue C closed: no reentry leakage on top-level suppressed cohorts). | `L950-963` | FIXED & PASS |
| 9 | `excluded_non_comparable_count` | Always `0` whenever `discrepancy_rate.suppressed == true` — both on `top_suppressed` and `!top_suppressed && raw_comparable_den < 3` (Issue A closed: blocks `answered_count - excluded` inversion after deletion). | `L932-948` | FIXED & PASS |
| 10 | Paginated projection (`source_groups` + `next_cursor`) | When `top_suppressed`, returns `source_groups = []`, `next_cursor = None`, `suppressed_groups_count = 0` (Issue B closed per `06_ONBOARDING.md:177`); cursor still pins `(comm, from, to, as_of, offset, watermark_epoch)` -> `409 VERSION_CONFLICT` on drift/mutation. | `L873-877, L965-989, L1200` | FIXED & PASS |

---

## 3. Permissibility of `discrepancy = 1/3` Under Synthetic `min_group_size = 3`

1. **Public User Projection vs Internal CI Control Vector:**
   - The internal marker `DEV28_METRICS_VECTOR_JSON` emitted in CI test stdout (`run_functional.py` / `dev28_browser.mjs`) is an automated functional-test witness inside the closed test harness, NOT an end-user UI/API projection.
   - The public user projection consists strictly of `CR-05.analytics.read.v1` and companion `CR-04.onboarding.projection.v1` (`view: "ANALYTICS"`).
2. **Why `discrepancy = 1/3` Is Permissible on the Public Projection Under `FUNCTIONAL_TEST`:**
   - Under `METRIC_DEFINITIONS.md §2–§3` and `ENGINEER_PROMPT DEV-28`, `FUNCTIONAL_TEST` governs rate metrics by the **denominator-floor threshold** (`min_group_size = 3`): a rate metric displays when its cohort/comparable denominator has size `>= 3` and is suppressed when `0 < denominator < 3`.
   - In the `comm-analytics` control cohort (`eligible = 12, answered = 10`), `discrepancy_rate` has `denominator = 3 >= min_group_size (3)` (`3` deterministically comparable pairs out of `10`, with `7` non-comparable excluded). Thus displaying `1/3` (`33.33%`) satisfies the chosen effective denominator-floor policy cleanly and matches the normative control cohort vector `1/3` (`METRIC_DEFINITIONS.md §3`).
   - Conversely, after `sub-ctrl-02` (one of the `3` comparable pairs) is deleted in `C07_RECALC_DEL`, `raw_comparable_den` drops to `2 < 3`, so `discrepancy_rate` immediately flips to `suppressed: true`, `numerator: 0`, `denominator: 0`, `excluded_non_comparable_count: 0`.
   - *Design Note Outside `FUNCTIONAL_TEST`:* production privacy review (`production_ready=false, achieved_level=NONE`) separately evaluates stricter numerator/complement rules (`k = 5` in `12_AUTH_PRIVACY.md:116`) before any real-data deployment.

---

## 4. Non-Disclosure Check Across Related Aggregates in the Main Scenario

In the main `comm-analytics` scenario (`dev28-functional-08`):
1. **Pre-deletion (`eligible=12`, `answered=10`, `observed=7/10`, `campaign=4/10`, `discrepancy=1/3`, `reentry=3/15`):**
   - Visible groups (`>= 3`): `(v1, ch-other, no campaign) = 3`, `(v2, ch-tg, no campaign) = 3` (sum = `6`).
   - Remaining `10 - 6 = 4` submissions sit across `3` suppressed placeholder rows (`choice_id: null, choice_label: null, campaign_id: null, campaign_revision: null, completed_count: 0, unknown_count: 0, suppressed: true`).
   - Because all suppressed rows mask `choice_id` and `campaign_id`/`campaign_revision`, and `unknown_count = 0` (`hidden_unknown = 1 < 3`), the observer cannot map which `choice_id` (`ch-tg`, `ch-yt`, `ch-partner`, `ch-unknown`) or which `campaign_id` holds counts `2, 1, 1`, nor reconstruct `unknown_count = 1`.
2. **Post-deletion (`C07_RECALC_DEL`, `sub-ctrl-02` deleted):**
   - `answered_count = 9`, `observed_coverage = 6/9`, `campaign_coverage = 3/9`, `discrepancy_rate` becomes `suppressed = true` with `numerator = 0`, `denominator = 0`, `excluded_non_comparable_count = 0`.
   - Zeroing `excluded_non_comparable_count = 0` ensures an observer cannot compute `answered_count (9) - excluded (7) = 2` to recover the suppressed comparable denominator `2`.
3. **Small-group community (`comm-small`, `2` submissions `< 3`):**
   - `top_suppressed = true`: `eligible_count = 0`, `answered_count = 0`, `unknown_count = 0`, `source_groups = []`, `next_cursor = null`, `suppressed_groups_count = 0`, and all 4 extended rates (`observed_coverage`, `campaign_coverage`, `discrepancy_rate`, `confirmed_reentry_rate`) have `suppressed = true, numerator = 0, denominator = 0`.
   - Related counters disclose zero information about `comm-small` counts or breakdown.

---

## 5. Exact Changes & Confirming CI Verification (`dev28-functional-08`)

- **Commits on `dev/dev-28-traffic-attribution-analytics` (strictly `S7` + `S9` + `S10` + `ROOT`; `S1–S6, S8` stayed IDLE):**
  1. `S7` (`ecc031dc7c072b4e3e8739853da0a3a07c735ba1`, tree `b1f856f6a660d8fe91d634358b1e412f73653aa6`): minimal suppression consistency fix + unit tests (`b28_01_suppression_consistency_closes_issues_a_b_c_d`) in `crates/runtime/src/core_ops/onboarding/analytics.rs` & `docs/development/DEV-28/stream-7/REPORT.md`.
  2. `S9` (`746429ca88a02441765fefe6cf7579b3b9e6fc15`, tree `11615df9ba59403596316bc51b66c751259fee6b` — new **Tested Source**): added 3 `B28-01` assertions in `apps/mini-app/e2e/dev28_browser.mjs` & 1 line in `docs/development/DEV-28/stream-9/REPORT.md`.
  3. `S10` (`61e61ee653be6839ecb6953891038b645b44582d`, tree `7a964a61cb2e04615eaf08f470bea540d639273f`): verbatim archival under `docs/development/DEV-28/ci/dev28-functional-08/` & `docs/development/DEV-28/stream-10/REPORT.md` (preserving `docs/development/DEV-28/ci/dev28-functional-07/**` 100% untouched).
- **CI `dev28-functional-08`:** Run `47778298620`, Job `146490812218`, `preflight_ok = true`, `cleanup_ok = true`, `build_exit = 0`, `test_exit = 0`, `runner_exit = 0`, `10/10` criteria `PASS`, `18/18` distinct Chromium PNGs, `GUI_NOT_RUN = false`, `TELEGRAM_LIVE_GUI_NOT_RUN = true`.

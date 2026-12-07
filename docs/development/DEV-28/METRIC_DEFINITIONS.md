# DEV-28 Metric Definitions, Control Cohort & Suppression (`METRIC_DEFINITIONS.md`)

All metrics are computed strictly server-side from authoritative records inside `MfaState::onboarding` and `MfaState::privacy` for closed half-open UTC intervals **`[from, to)`** and explicit **`as_of`** (`from < to <= as_of`).

## 1. Metric Specifications

| Metric | Population | Numerator | Denominator | Coverage / Zero-Denominator / Rules |
|---|---|---|---|---|
| **1. Completion rate** (`CR-05.analytics.read.v1`) | `FIRST_ADMISSION_ATTEMPT_COHORT` | Unique eligible `entry_generation` records whose first attempt in `[from, to)` has >=1 valid non-deleted submission accepted `<= as_of` | Unique eligible `entry_generation` records whose first attempt started in `[from, to)` (`deleted` attempts do not count as completed answers) | Retries within the same `entry_generation` do NOT inflate denominator; duplicate submit/events do NOT inflate numerator; `0` denominator renders «Нет данных» / «No data», NEVER `0%`. |
| **2. Self-reported source groups** (`CR-05.analytics.read.v1`) | Valid non-deleted `SUBMITTED` records matching cohort window | Effective latest valid answer per submission (`Submission.answer` / post-`CR-13.submission.correct` effective self-report); `UNKNOWN` & `OTHER` kept strictly distinct (`other_text` never creates sub-groups) | `answered_count` (or `submitted_count` excluding `DELETED`/`DELETION_PENDING`) | Grouping preserves `(form_id, form_version, choice_id, campaign_id, campaign_revision)` with `meaning_source: "FROZEN_FORM_VERSION_NO_INFERRED_MERGE"`. Never merges distinct `FormVersion`s by label text. |
| **3. Observed route coverage** (`ANALYTICS` projection) | Valid non-deleted `SUBMITTED` records in cohort | Submissions whose generation has non-null server-verified `observed_invite` or `campaign_id` in `AttributionTouchHistory` | Same valid `SUBMITTED` count | Self-report never substitutes for observed route. |
| **4. Campaign coverage** (`ANALYTICS` projection) | Valid non-deleted `SUBMITTED` records in cohort | Submissions with historically verified `(campaign_id, campaign_revision)` active at `accepted_at` | Same valid `SUBMITTED` count | Newer `CampaignMappingRevision` activations never reinterpret historical touches. |
| **5. Discrepancy rate** (`ANALYTICS` projection) | Submitted pairs where BOTH observed classification AND self-report choice have deterministically comparable non-`UNKNOWN`/non-`OTHER` category tags | Comparable pairs whose observed category tag differs from effective self-reported category tag | All deterministically comparable pairs (`excluded_non_comparable_count` reported explicitly) | Non-comparable items (`UNKNOWN`, unmapped `OTHER`) excluded cleanly from denominator. |
| **6. Confirmed reentry rate** (`ANALYTICS` projection) | Confirmed `EntryGenerationRecord` entries in `[from, to)` with known local history | Generations where an earlier confirmed generation exists for `(tenant_id, community_id, subject_id)` preceded by trusted `LEFT_ABSENT -> PRESENT` | All confirmed `entry_generation` records with known local history in `[from, to)` | App opens, page reloads, draft resumes, and `POLICY_REPLACED` retries without confirmed `LEFT_ABSENT -> PRESENT` are excluded. |

## 2. Suppression, Time & Retention Rules (`Q-13`)

- **Timezone & Watermarks:** Calculations use UTC `[from, to)` and `as_of`; response exposes `as_of`, `coverage_start`, `coverage_complete`, `snapshot_watermark`, `read_at`, `analytics_watermark_epoch`, `last_recalc_reason`, and UI formats display timezone from `TenantPresentationState`.
- **Pagination Cursor Safety:** Page 1 pins `{ snapshot_as_of, head_watermark_epoch }`; subsequent cursor pages reject filter mismatch or concurrent correction/delete epoch advances with `409 VERSION_CONFLICT`.
- **Synthetic Suppression Policy (`FUNCTIONAL_TEST`):** `min_group_size = 3` (`suppression_policy.synthetic_policy = true`, non-bypassable from client query parameters; production profile `k = 5` in `12_AUTH_PRIVACY.md` remains separate outside `FUNCTIONAL_TEST`).
  - Any cohort slice (`0 < eligible_count < 3` or `0 < answered_count < 3`, or complement promotion) is top-level suppressed (`suppressed: true`, `eligible_count/answered_count/unknown_count = 0`, `source_groups = []`, `next_cursor = null`, `suppressed_groups_count = 0`, and all 4 extended rates suppressed).
  - Any `source_group` with `0 < count < 3` (and its complement pair when `suppressed_count == 1`) is marked **`suppressed: true`** with numeric counts zeroed (`0`) AND nullable identifying fields (`choice_id`, `choice_label`, `campaign_id`, `campaign_revision`) masked to `null`; `unknown_count` subtracts any hidden small `UNKNOWN` subgroup (`0 < hidden_unknown < 3`) so mixed groups cannot leak it.
  - Rate metrics (`observed_coverage`, `campaign_coverage`, `discrepancy_rate`, `confirmed_reentry_rate`) apply the denominator-floor rule (`den == 0 || den >= 3`, suppressed when `top_suppressed || 0 < den < 3`); when `discrepancy_rate.suppressed == true`, `excluded_non_comparable_count` is also zeroed (`0`) so `answered_count - excluded` cannot reconstruct `den`. Thus control `discrepancy = 1/3` (`den = 3 >= 3`) is permissible pre-deletion, while post-delete `den = 2 < 3` suppresses `discrepancy_rate` and `excluded_non_comparable_count`.
  - UI renders explicit suppression notice and NEVER displays `0%` or `0` for `suppressed: true`.
- **Q-13 Retention Constants:** `RETENTION_DRAFT_SECS = 7d`, `RETENTION_ATTRIBUTION_SECS = 90d`, `RETENTION_PRIVACY_LEDGER_MIN_SECS = 37d` (`>=37d` sealed 5-lane watermark barrier).

## 3. Mandatory Control Cohort Vector & Scenarios A–L

- **Primary Control Cohort (`comm-analytics`):** `10` valid submitted submissions:
  - `7` with server-observed route evidence -> **Observed route coverage = `7 / 10` (`70%`)**
  - `4` with historically verified `CampaignMappingRevision` -> **Campaign coverage = `4 / 10` (`40%`)**
  - `3` deterministically comparable `(observed, self_report)` pairs, of which `1` mismatches -> **Discrepancy rate = `1 / 3` (`33.33%`)**
- **Additional Required Verification Scenarios:**
  - **A.** Unsubmitted `IN_PROGRESS` attempts inside `[from, to)` so Completion cohort denominator (`> 10`) differs from `SUBMITTED` count (`10`).
  - **B.** Retried attempts within same `entry_generation` (`entry_generation` preserved, denominator unchanged).
  - **C.** Confirmed `LEFT_ABSENT -> REENTER_PRESENT` (`gen + 1`, preserved `first_touch`, updated `last_touch`).
  - **D.** `5x` duplicate delivery of same provider event key (strictly idempotent dedup: zero extra touch/generation).
  - **E.** `UNKNOWN` and `OTHER` choices kept separate; `other_text` does not create distinct groups.
  - **F.** Cross-version `FormVersion` `v1` vs `v2` (`FROZEN_FORM_VERSION_NO_INFERRED_MERGE`, no label collapse).
  - **G.** Versioned `CR-13.submission.correct.v1` changes effective self-report & aggregate without altering `observed_route` or `first_touch`.
  - **H.** `CR-13.submission.delete.v1` removes deleted submission answer from active reads & analytics; persists across Core `SIGTERM` restart.
  - **I.** Zero-denominator empty community (`comm-empty`) -> `"Нет данных"`, NOT `0%`.
  - **J.** Suppressed small group (`comm-small`, count `< 3`) -> `suppressed: true` without reconstructible leak.
  - **K.** Cross-tenant / capability-split isolation (`source.aggregate.read` denied `CR-05.source.read.v1`).
  - **L.** Durability across Core `SIGTERM` restart on same PostgreSQL `dev11_mfa.state`.

## 4. Verified CI Metrics Vector (`dev28-functional-07`, Run `47743551241`)

Emitted verbatim in `docs/development/DEV-28/ci/dev28-functional-07/functional.stdout.txt`:

- **Completion (`comm-analytics`):** `10 / 12` (`83.33%`), `population = FIRST_ADMISSION_ATTEMPT_COHORT`, post-delete `answered_count = 9` (`75%`)
- **Observed route coverage:** `7 / 10` (`70%`), `dedup_5x_inserted_count = 1`
- **Campaign coverage:** `4 / 10` (`40%`)
- **Discrepancy rate:** `1 / 3` (`33.33%`), `excluded_non_comparable_count = 7`; post-correction live recalculation `1/3 -> 2/3` (`66.67%`)
- **Confirmed reentry rate:** `3 / 15` (`20%`)
- **Unmerged frozen form versions:** `[1, 2]` (`FROZEN_FORM_VERSION_NO_INFERRED_MERGE`)
- **Pagination cursor safety:** stale cursor after cohort mutation rejected with `409 VERSION_CONFLICT` (`cursor_stale_http_status = 409`)
- **Small-group & zero-denominator safeguards:** `comm_small_suppressed = true` (`min_group_size = 3`, zero `0%` leakage), `comm_empty_eligible_count = 0` (`"Нет данных"` / `"No data"`, zero `0%` leakage)

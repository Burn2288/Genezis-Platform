# DEV-28 Stream 7 (`s7`) Report — Live Traffic Attribution & Cohort Analytics (`FC-ATTR-METRIC`)

## Scope & Ownership
- **Wave / Assignment:** DEV-28 Wave 2 — `FC-ATTR-METRIC` (12% weight)
- **Base Commit:** `f869ebc085e8f7ebf899949ce88ede8c083466cf`
- **Branch:** `s7-dev28`
- **Exclusive Owned Files (strictly 3 files):**
  1. `crates/runtime/src/core_ops/onboarding/analytics.rs`
  2. `crates/runtime/src/core_ops/onboarding/attribution.rs`
  3. `docs/development/DEV-28/stream-7/REPORT.md`
- **Preserved Exact Signatures:**
  - `analytics::handle_analytics_read`
  - `analytics::handle_analytics_projection`
  - `analytics::handle_testing_seed_control_cohort`
  - `attribution::handle_onboarding_projection`

## 1. Authoritative Analytics Engine (`analytics.rs`)
- **Capability & Tenant Isolation:**
  - Enforces `OnboardingCapability::SourceAggregateRead` (`source.aggregate.read`) on both `CR-05.analytics.read.v1` and `CR-04.onboarding.projection.v1` (`view: "ANALYTICS"`).
  - Rejects `BOOTSTRAP_RESTRICTED` sessions (`403`), cross-tenant community filters (`404`), and `source.answer.read`-only / `privacy_agent` callers lacking `source.aggregate.read` (`403`).
- **Time Window & Snapshot-Pinned Pagination Cursors:**
  - Parses RFC3339 `Z` `from`, `to`, and optional `as_of` (defaulting to `ctx.now_secs` on page 1), enforcing `from < to <= as_of` (`400 INVALID_REQUEST`).
  - Encodes compact URL-safe base64 cursors (`<= 128` chars per `CR-05.analytics.read.v1.schema.json`) pinning `(community_scope, from, to, as_of, offset, watermark_epoch)`.
  - Rejects any subsequent cursor call with altered `from`/`to`/`as_of`/`community_id` or bumped `onboarding.analytics_watermark_epoch` with **`409 VERSION_CONFLICT`** (`ANALYTICS_SNAPSHOT_STALE`).
- **Single-Pass Computation (`compute_cohort_analytics`) — Zero Hardcoded Numbers:**
  - **Completion (`FIRST_ADMISSION_ATTEMPT_COHORT`):** Groups unique `(community_id, subject_id, entry_generation)` episodes whose first attempt `created_at_secs` lies in `[from, to)` (retries inside the same generation do not inflate `eligible_count`). Counts episodes with `>= 1` non-deleted `Submitted` submission (`!is_submission_hidden_by_privacy`) with `submitted_at_secs <= as_of`.
  - **Source Groups (`source_groups[]`):** Grouped strictly by `(form_id, form_version, choice_id, campaign_id, campaign_revision)` with `meaning_source: "FROZEN_FORM_VERSION_NO_INFERRED_MERGE"`, never merging distinct `form_version` labels, keeping `UNKNOWN` and `OTHER` separate, never grouping on `other_text`, and preserving historical `(campaign_id, campaign_revision)` recorded on touch history.
  - **Small-Group & Complement Suppression (`min_group_size = 3`):**
    - Any group with `0 < completed_count < 3` is marked `suppressed: true` with `completed_count: 0`, `unknown_count: 0`.
    - Complement suppression prevents arithmetic recovery by subtraction (`answered_count - sum(visible)`): when exactly 1 small group is suppressed, the next smallest non-zero visible group (or top-level slice when none) is also suppressed; top-level `unknown_count` never leaks suppressed small `UNKNOWN` counts; cohorts with `0 < eligible_count < 3` or `0 < answered_count < 3` suppress the entire top-level slice (`suppressed: true`, zeroed placeholders).
  - **Closed Schema Fidelity (`CR-05.analytics.read.v1`):** Outputs strictly the 12 schema-permitted top-level keys and 10 group keys defined in `docs/d2/v2/schemas/CR-05.analytics.read.v1.schema.json` (zero extra properties).
  - **Companion `CR-04.onboarding.projection.v1` (`view: "ANALYTICS"`):** Uses the exact same `compute_cohort_analytics` pass to expose `observed_coverage`, `campaign_coverage`, `discrepancy_rate` (with `excluded_non_comparable_count`), `confirmed_reentry_rate`, `suppressed_groups_count`, `zero_denominator`, `suppression_policy`, `deleted_excluded_count`, `analytics_watermark_epoch`, `last_recalc_reason`, and `display_timezone` with zero PII.
- **Real Domain Control Cohort Seeder (`handle_testing_seed_control_cohort`):**
  - Executes real domain mutations (`campaign_mapping::publish_and_activate_mapping`, `reentry::record_admission_observation`, `touch_history::record_observed_route`, `privacy_bridge::sync_submission_to_privacy`, real `FormVersionRecord` `v1`/`v2`, `OnboardingSubmissionRecord`, and `AttributionTouchRecord`) without precomputing analytics caches:
    - `comm-analytics`: 12 first-attempt episodes (`10/12` completion including same-generation expired retry, `7/10` observed route coverage, `4/10` campaign coverage, `1/3` discrepancy with `7` non-comparable, `v1` vs `v2` non-merged groups, `OTHER` unified across 3 distinct `other_text` values, `3` confirmed reentries, `5x` duplicate provider event dedup check).
    - `comm-small`: `2` submissions (`< 3`, small-group suppressed).
    - `comm-empty`: `0` attempts (zero denominator, `suppressed: false`).

## 2. Self Projection Privacy & Lineage Alignment (`attribution.rs`)
- Checks deletion status (`is_submission_deleted` / `SubmissionPrivacyStatus`): scrubs `answer: null`, `attribution.self_report: null`, and deleted `touch_history[].self_report: null`, and exposes `deletion_state: "DELETION_PENDING"` / `"DELETED"` (never leaks deleted answer text).
- Exposes `touch_history`, `first_touch`, `last_touch` (via `touch_history::first_last_for_scope` with deterministic `(accepted_at_secs, evidence_id)` ordering), `confirmed_entry_generation` (via `reentry::current_entry_generation`), `reused_from_submission_id`, `correction_id`, and `correction_state`.
- Aligns `decision_state` from `"PENDING_DEV28"` to `"NOT_ISSUED"`.

## 3. Verification
- Added comprehensive unit tests in `analytics.rs` and `attribution.rs` covering `10/7/4`, `1/3`, `10/12`, Scenarios A–K, `min_group_size = 3` + complement suppression, cursor `409 VERSION_CONFLICT` on filter drift and watermark bump, `FROZEN_FORM_VERSION_NO_INFERRED_MERGE`, zero-denominator `comm-empty`, correction recalculation, deleted record exclusion & self-projection scrubbing, and cross-tenant / capability-split denial.
- Static verification PASS: LF-only (`0` CR), `0` tabs, zero Rust 1.85 let-chains, zero ambient `Utc::now()`/`Local::now()`, balanced delimiters, exact signature parity with `mod.rs` and `browser_session.rs` (`cargo` absent on local Windows worktree; full build & test suite run in Wave 3/CI).

## 4. B28-01 Suppression Consistency Remediation (Issues A–D)
- **Issue A (`discrepancy_rate.excluded_non_comparable_count`):** Always zeroed (`0`) whenever `discrepancy_rate.suppressed == true` (including `!top_suppressed && raw_comparable_den < min_k`, e.g. post-delete `answered_count = 9`, `raw_comparable_den = 2 < 3`), preventing `answered_count - excluded_non_comparable_count` reconstruction of the hidden denominator.
- **Issue B (`top_suppressed == true`, `06_ONBOARDING.md:177`):** Clears `all_groups` after the complement-suppression fallback (`if top_suppressed { all_groups.clear(); }`), returning `source_groups = []`, `next_cursor = null`, and `suppressed_groups_count = 0` so zero group metadata, cursor, or group-count hints leak on a `< 3` cohort.
- **Issue C (`confirmed_reentry_rate`):** Guarded with `top_suppressed || (policy_enabled && reentry_den > 0 && reentry_den < min_k)` consistently with `observed_coverage`, `campaign_coverage`, and `discrepancy_rate`.
- **Issue D (`source_groups` suppressed-row masking & mixed `UNKNOWN` groups):**
  - On `!top_suppressed`, every `g.suppressed == true` placeholder row zeros `completed_count = 0`, `unknown_count = 0` and masks all 4 nullable identifying fields (`choice_id = null`, `choice_label = null`, `campaign_id = null`, `campaign_revision = null`) while retaining schema-required `form_id`, `form_version`, and `meaning_source`, eliminating cross-correlation against `campaign_coverage` and `discrepancy_rate`.
  - Computes `hidden_unknown = raw_unknown_count.saturating_sub(visible_unknown_sum)` and emits `visible_unknown_sum` whenever `0 < hidden_unknown < min_k`, preventing mixed visible (`>= 3`) + suppressed (`< 3`) `UNKNOWN` groups from leaking hidden `UNKNOWN` counts.
- **Added Tests (`b28_01_suppression_consistency_closes_issues_a_b_c_d` + updated cohort/complement assertions):** Verifies `comm-small` with `page.limit = 1` & `reentry_den >= 3`, post-deletion `comm-analytics` `discrepancy_rate` suppression (`excluded_non_comparable_count == 0`), masked nullable identifying fields on suppressed rows, and mixed visible (`3`) + suppressed (`1`) `UNKNOWN` groups reporting `unknown_count == 3`.

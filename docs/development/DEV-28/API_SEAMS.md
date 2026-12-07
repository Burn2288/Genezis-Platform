# DEV-28 API Seams, Contracts & Frozen Schema Gap Disposition (`API_SEAMS.md`)

All canonical product commands use strictly **`POST /v2/contracts/{childID}`** with header **`X-Contract-Manifest: 2`**, same-origin verified `Origin`, `HttpOnly` session cookie `genezis_session` (rejecting `BOOTSTRAP_RESTRICTED`), and CSRF header `X-CSRF-Token` on mutations. Actor and scope are derived exclusively server-side.

## 1. Canonical Contract Catalogue (`docs/d2/v2/schemas/`)

| Child Contract ID | Kind | Capability | Assurance | Closed Request / Result Contract Highlights |
|---|---|---|---|---|
| `CR-04.onboarding.start.v1` | mutation | `onboarding.self` | `SESSION` | Starts `IN_PROGRESS` submission OR, when `ReentryPolicy::IfRulesChanged` holds and valid non-deleted prior `SUBMITTED` consent exists on unchanged rules/form from confirmed reentry/new admission, emits `REUSED_FORM` (`version: 1`, `state: "SUBMITTED"`, `next_action: "NONE"`, `reused_from_submission_id`, `entry_generation`, `initial_space_policy_id/revision`). |
| `CR-04.onboarding.resume.v1` | mutation | `onboarding.self` | `SESSION` | Resumes current attempt without bumping `entry_generation` or extending TTL (`expires_at`); applies `TTL_EXPIRED` if elapsed; respects deletion privacy. |
| `CR-05.source.submit.v1` | mutation | `submission.self` | `SESSION` | Records self-report `SourceAnswer` + `accepted_rules=true` atomically inside `uow`, appends/updates `AttributionTouch` self-report & history without overwriting observed route/campaign, syncs DEV-22 `SyntheticSubmission`. |
| `CR-05.source.read.v1` | query | `source.answer.read` | `SESSION` | Closed result `{ submission_id, form_version, answer: SourceAnswer, observed_campaign_id, quality: "OBSERVED"|"SELF_REPORTED"|"CONFLICT"|"UNKNOWN" }`. Strictly rejects deleted submissions (`NOT_FOUND`/`FORBIDDEN` per privacy epoch) and denies `source.aggregate.read`-only holders without `source.answer.read`. |
| `CR-13.submission.correct.v1` | mutation | `submission.self_or_privacy_agent` | `SESSION` | Closed request `{ request_id, scope, input: { submission_id, answer, reason_code? }, idempotency_key, expected_version, security_references? }`; closed result `{ submission_id, version, state: "CORRECTED", correction_id }`. Validates answer against **frozen** `FormVersion` (`120` Unicode scalar cap on `OTHER`), `version = expected_version + 1`, writes `CorrectionRecord` + DEV-22 privacy watermark, updates self-report & bumps analytics watermark while preserving observed route/campaign/first-touch. |
| `CR-13.correction.read.v1` | query | `submission.self` | `SESSION` | Closed result `{ correction_id, state: "ACCEPTED"|"APPLYING"|"CONFIRMED"|"FAILED", version, remaining_projections }`. Returns honest `"APPLYING"` with `remaining_projections: ["restore_barrier"]` while unconfirmed external restore barrier exists, or `"CONFIRMED"` / `[]` once all local privacy lanes + barrier complete. Never leaks removed answer text. |
| `CR-13.submission.delete.v1` | mutation | `submission.self_or_privacy_agent` | `SESSION` | Closed request `{ request_id, scope, input: { submission_id, reason_code?, confirmation_ref? }, idempotency_key, expected_version, security_references? }`; closed result `{ submission_id, version, state: "DELETION_PENDING", correction_id }`. Immediately hides deleted answer from `CR-05.source.read.v1`, `CR-04.onboarding.projection.v1`, and active self-report analytics, seals 5-lane DEV-22 watermark (`>=37d`) + non-reidentifying tombstone without deleting operational identity, membership, or independent grants. |
| `CR-05.analytics.read.v1` | query | `source.aggregate.read` | `SESSION` | Closed request `{ request_id, scope: TENANT, input: { from, to, as_of?, page? } }`; closed result `{ eligible_count, answered_count, unknown_count, suppressed, coverage_start, as_of?, population: "FIRST_ADMISSION_ATTEMPT_COHORT", snapshot_watermark?, source_groups?, next_cursor?, coverage_complete?, read_at? }`. Enforces `from < to <= as_of`, snapshot/head-vector `VERSION_CONFLICT` across pages, `FROZEN_FORM_VERSION_NO_INFERRED_MERGE`, small-group + complement suppression. |

## 2. Frozen D2 Schema Gap Disposition (`CR-05.analytics.read.v1`)

1. **Exact Normative Gap Identified (per §13.8 & §24):**
   `docs/d2/v2/schemas/CR-05.analytics.read.v1.schema.json` sets `"additionalProperties": false` on `result` and `source_groups[]`. Its closed schema explicitly carries `eligible_count`, `answered_count`, `unknown_count`, `suppressed`, `coverage_start`, `as_of`, `population`, `snapshot_watermark`, `source_groups`, `next_cursor`, `coverage_complete`, and `read_at`, **without fields** for:
   - `observed_route_coverage` (observed_covered_count / submitted_denominator)
   - `campaign_coverage` (campaign_covered_count / submitted_denominator)
   - `discrepancy_rate` (discrepant_pairs_count / comparable_pairs_denominator)
   - `confirmed_reentry_rate` (reentry_generation_count / known_history_generation_denominator)
   - per-community scoping selector inside `CR-05.analytics.read.v1` `input` (`community_id` is forbidden by `input.additionalProperties: false`; `scope.resource_id` may optionally carry community selector when set, otherwise tenant-wide).
2. **Closed-Schema Resolution:**
   - We do **NOT** modify `docs/d2/v2/schemas/CR-05.analytics.read.v1.schema.json` and do **NOT** emit arbitrary undeclared fields on `CR-05.analytics.read.v1`.
   - `CR-05.analytics.read.v1` returns strictly schema-valid JSON over the real `analytics.rs` computation engine (with `scope.resource_id` optionally selecting community `comm-*` or aggregating the tenant).
   - The declared read-only UI projection **`CR-04.onboarding.projection.v1`** (`view: "ANALYTICS"`, gated identically by `OnboardingCapability::SourceAggregateRead`, strictly separate from `source.answer.read` and returning zero PII) exposes the companion extended breakdown computed by the **exact same `analytics.rs` pass**:
     - `observed_coverage: { numerator, denominator, suppressed }`
     - `campaign_coverage: { numerator, denominator, suppressed }`
     - `discrepancy_rate: { numerator, denominator, suppressed, excluded_non_comparable_count }`
     - `confirmed_reentry_rate: { numerator, denominator, suppressed }`
     - `display_timezone`, `last_recalc_reason`, `suppressed_groups_count`, `zero_denominator`, `suppression_policy_active`, `deleted_excluded_count`, `correction_watermark_epoch`.
   - **`CR-04.onboarding.projection.v1` (`view: "SELF"`):** extended read-only to also expose `touch_history`, `first_touch`, `last_touch`, `confirmed_entry_generation`, `reused_from_submission_id`, `correction_id`, `correction_state`, `deletion_state` (with deleted `answer` scrubbed to `null`), and `decision_state: "NOT_ISSUED"`.

## 3. Isolated Loopback Synthetic Adapters (Test-Only)

Active ONLY when `--synthetic-adapter-file` is enabled in isolated `FUNCTIONAL_TEST` runtime:
- `POST /v2/testing/synthetic-entry` — existing endpoint extended with personas `analytics_only_admin` (`source.aggregate.read` ONLY, NO `source.answer.read`) and `privacy_agent` (`submission.self_or_privacy_agent` + `source.answer.read` + `home.read`).
- `POST /v2/testing/attribution-event` — strictly gated on `X-Functional-Session-Token` (never callable by unauthenticated browser traffic):
  1. `kind: "OBSERVED_ROUTE"` — records real durable `AttributionTouchHistoryRecord` (`(provider, binding_id, update_key)` deduped) inside single `uow`.
  2. `kind: "CAMPAIGN_MAPPING_PUBLISH"` — validates & activates versioned `CampaignMappingRevision` on `OnboardingState` (preserving historical touches on older revisions).
  3. `kind: "REENTRY_OBSERVATION"` — records trusted `LEFT_ABSENT` / `PRESENT` / `INITIAL_PRESENT` admission observations generating real `EntryGenerationRecord` (no automatic grant).
  4. `kind: "SEED_CONTROL_COHORT"` — creates synthetic identities and executes genuine domain writes (`touch_history` + `campaign_mapping` + `lifecycle` + `submit`) inside `uow` to populate the `10/7/4` & `1/3` cohort and edge cohorts (`comm-analytics`, `comm-small`, `comm-empty`) without writing precomputed analytics numbers.
  5. `kind: "CONFIRM_RESTORE_BARRIER"` — flips synthetic restore barrier confirmation in `PrivacyState` (`EXT`) to verify transition of `CR-13.correction.read.v1` from `APPLYING` -> `CONFIRMED`.

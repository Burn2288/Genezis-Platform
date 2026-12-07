# DEV-28 Work Plan (`WORK.md`) — РОЙ V3.0 (`ROOT + S1–S10`)

- **Authorization:** `START_DEV_28_AUTHORIZED`, `FUNCTIONAL_TEST`, `Roadmap Task №23`
- **Weights:** `ROOT 10%`, `S1 12%`, `S2 9%`, `S3 8%`, `S4 11%`, `S5 10%`, `S6 10%`, `S7 12%`, `S8 7%`, `S9 6%`, `S10 5%`
- **Checkpoints:** `10%` Baseline/Seams -> `25%` Core Model & Transport -> `50%` Attribution/Campaign/Reentry -> `75%` Correction/Deletion/Metrics/Analytics UI -> `90%` E2E & CI -> `100%` Archived Evidence & Final Handoff.

## Wave Breakdown

- **Wave 0 (`ROOT`, 10%):** Branch creation from `185f05f8`, preflight verification, governance/architecture docs (`ENGINEER_PROMPT.txt`, `BASELINE.md`, `WORK.md`, `API_SEAMS.md`, `OWNERSHIP.md`, `COVERAGE_MATRIX.md`, `AUTHORITATIVE_STATE_MAPPING.md`, `METRIC_DEFINITIONS.md`), worker branch sync `s1-dev28`..`s10-dev28`.
- **Wave 1 (`S1` 12% + parallel `S10` CI runner prep 5%):**
  - `S1`: Extend `OnboardingState`/`OnboardingCapability`/`SubmissionState` (`model.rs`), route `CR-05.{source.read, analytics.read}`, `CR-13.{submission.correct, correction.read, submission.delete}` in `mod.rs` & `browser_session.rs`, expose capabilities in `home_projection.rs`, add test-only loopback `/v2/testing/attribution-event` in `http_server.rs` / `browser_session.rs`, and add `privacy::correction` helper for DEV-22 watermark/tombstone bridging.
  - `S10` (parallel): Author `docs/development/DEV-28/run_functional.py` & initial CI preparation.
- **Wave 2 (`S2`, `S3`, `S4`, `S5`, `S6`, `S7` in parallel — 6 disjoint filesets):**
  - `S2`: `onboarding/touch_history.rs` (`FC-ATTR-CAPTURE`: durable observed evidence, `(provider, binding_id, update_key)` dedup, deterministic first/last `(accepted_at_secs, evidence_id)`, provenance separation).
  - `S3`: `onboarding/campaign_mapping.rs` (`FC-ATTR-CAPTURE`: versioned `CampaignMappingRevision` publish/activate/resolve, inert inactive rows, canonical `CR-05.source.read.v1` `quality`, `KNOWN`/`UNKNOWN`/`OTHER` separation).
  - `S4`: `onboarding/reentry.rs` + `onboarding/lifecycle.rs` (`FC-ATTR-REENTRY`: confirmed `LEFT_ABSENT -> PRESENT` generation tracking, fix retry/expiry vs reentry generation separation, `CR-04.onboarding.start.v1` `REUSED_FORM` branch).
  - `S5`: `onboarding/source_correction.rs` (`FC-ATTR-CORRECT`: `CR-05.source.read.v1`, `CR-13.submission.correct.v1`, `CR-13.correction.read.v1`, `source.answer.read` vs `source.aggregate.read` isolation, frozen `FormVersion` choices, `version = expected_version + 1`, `state = "CORRECTED"`, CAS & idempotency).
  - `S6`: `onboarding/privacy_bridge.rs` + `onboarding/submit.rs` (`FC-ATTR-CORRECT`: `CR-13.submission.delete.v1`, DEV-22 5-lane sealed watermark `>=37d`, tombstone, immediate deny on reads & analytics, honest `APPLYING` + `remaining_projections`, touch history write on submit).
  - `S7`: `onboarding/analytics.rs` + `onboarding/attribution.rs` (`FC-ATTR-METRIC`: live computation engine for `CR-05.analytics.read.v1` & `CR-04.onboarding.projection.v1` `SELF`/`ANALYTICS`, `FIRST_ADMISSION_ATTEMPT_COHORT`, `FROZEN_FORM_VERSION_NO_INFERRED_MERGE`, `10/7/4` + `1/3` vector, Scenarios A–L, UTC `[from, to)` + `as_of` + cursor `VERSION_CONFLICT`, `min_group_size=3` + complement suppression).
- **Wave 3 (`S3`, `S5`, `S8`, `S9` in parallel — Mini App UI & E2E):**
  - `S3`: Router `/app/analytics`, capability nav gating, mobile header height reduction (`global.css`), RU/EN copy, Roadmap Task №25 queue wording fix (`ru.ts`/`en.ts`/`api/*`).
  - `S5`: `SourceCorrectionPanel.tsx`, `OnboardingStatusView.tsx` (correction, delete confirmation, deletion status, Roadmap Task №25 label fix), `AttributionCaptureSummary.tsx` (first/last touch history & reentry).
  - `S8`: `AnalyticsView.tsx`, `AnalyticsCharts.tsx`, `api/analytics.ts` («Источники трафика» UI backed by real `CR-05.analytics.read.v1` + `ANALYTICS` projection, suppression indicators, zero-denominator empty state, 320/390/1280px, RU/EN).
  - `S9`: `crates/runtime/tests/dev28_functional.rs` & `apps/mini-app/e2e/dev28_browser.mjs` (full E2E, `SIGTERM` restart durability, `10/7/4` + `1/3` & Scenarios A–L verification, 18 distinct Chromium PNGs, clean viewport framing below compact mobile header).
- **Wave 4 (`ROOT`, `S10`, `S9` read-only):** Confirming CI `dev28-functional-01`, verbatim artifact archive under `docs/development/DEV-28/ci/dev28-functional-01/`, visual inspection of PNGs, `S9` read-only audit, final Delivery & `READY_FOR_DEV_28_INDEPENDENT_AUDIT` handoff.

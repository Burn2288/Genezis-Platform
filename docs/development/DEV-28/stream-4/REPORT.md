# DEV-28 Stream 4 (`s4`) Report — Re-Entry Generation Tracking & `REUSED_FORM` (`FC-ATTR-REENTRY`)

- **Branch:** `s4-dev28`
- **Base Commit:** `f869ebc085e8f7ebf899949ce88ede8c083466cf` (`DEV-28 Wave 1`)
- **Exclusive Owned Files (3):**
  1. `crates/runtime/src/core_ops/onboarding/reentry.rs`
  2. `crates/runtime/src/core_ops/onboarding/lifecycle.rs`
  3. `docs/development/DEV-28/stream-4/REPORT.md`

---

## 1. Confirmed Re-Entry & Entry Generation Engine (`reentry.rs`)

- Preserved exact Wave 1 `pub` signatures:
  - `record_admission_observation(...) -> Result<(bool, EntryGenerationRecord), OnboardingError>`
  - `current_entry_generation(...) -> u64`
  - `confirmed_reentry_stats(...) -> (u64, u64)`
  - `handle_testing_reentry_observation(...) -> Result<Value, OnboardingError>`
- **Deduplication & Noise Immunity:**
  - Server-side deduplication via `onboarding.event_dedup_keys` ensures repeated provider events (e.g., 5x identical keys) produce at most 1 generation mutation without bumping `entry_generation`.
  - `AppOpenIgnored` and `DuplicateIgnored` never mutate `entry_generations` or advance `entry_generation`.
- **Authoritative State Machine (`LEFT_ABSENT -> REENTER_PRESENT`):**
  - `InitialPresent` creates confirmed `gen = 1` (`status = "PRESENT"`, `confirmed_present = true`, `entered_at_secs = Some(now_secs)`, `synthetic_adapter = true`), or upgrades an existing `INITIAL_PENDING` gen 1 record without creating duplicates.
  - `LeftAbsent` strictly requires prior `confirmed_present == true` (`LEFT_ABSENT_REQUIRES_CONFIRMED_PRESENT`), recording `status = "LEFT_ABSENT"` and `left_at_secs = Some(now_secs)`.
  - `ReenterPresent` strictly requires prior `status == "LEFT_ABSENT"` and `confirmed_present == true` (`REENTRY_REQUIRES_CONFIRMED_LEFT_ABSENT`), appending a new `EntryGenerationRecord` with `entry_generation = prev_gen + 1`, `status = "REENTER_PRESENT"`, `confirmed_present = true`, bumping analytics watermark, and issuing **zero** automatic `AccessGrant`s.
- **Confirmed Re-Entry Rate (`confirmed_reentry_stats`):**
  - Counts `confirmed_present == true` generations inside `[from_secs, to_secs)` (`known_history_generation_denominator`); numerator counts those with `entry_generation >= 2` and an earlier confirmed generation `prev < cur` for the same `(tenant_id, community_id, subject_id)`. Excludes app opens, `INITIAL_PENDING`, `REUSED_FORM` without new confirmed generation, and retry-after-expiry attempts.
- **Synthetic Testing Adapter (`handle_testing_reentry_observation`):**
  - Parses loopback `POST /v2/testing/attribution-event` (`kind: "REENTRY_OBSERVATION"`), invokes `record_admission_observation`, and optionally records a campaign-resolved observed touch for the new generation via `campaign_mapping::resolve_active_campaign` + `touch_history::record_observed_route`.

---

## 2. Lifecycle Fix & `REUSED_FORM` Unlock (`lifecycle.rs`)

- **Option A Compatibility:** Uses `OnboardingState::submission_ext` (`SubmissionExtRecord`) exclusively — zero changes to `OnboardingSubmissionRecord` or `SubmissionState` variants.
- **Retry vs Re-Entry Separation (`handle_onboarding_start`):**
  - Derives `confirmed_gen = reentry::current_entry_generation(...)` instead of blindly incrementing `entry_generation` on expired retries.
  - Retrying after `TTL_EXPIRED` or `POLICY_REPLACED` keeps the SAME `entry_generation` and records `attempt_seq = count_attempts_in_gen + 1` in `SubmissionExtRecord`.
- **Canonical `REUSED_FORM` Branch (`CR-04.onboarding.start.v1.schema.json`):**
  - When latest visible submission is `Submitted`, `confirmed_gen > existing.entry_generation`, `comm.reentry_policy == ReentryPolicy::IfRulesChanged`, `!comm.mandatory_rules_replacement`, and `(form_id, form_version, rules_version)` are unchanged:
    - Creates a fresh `v1` `Submitted` `OnboardingSubmissionRecord` linked via `SubmissionExtRecord::reused_from_submission_id`.
    - Creates a fresh `AttributionTouchRecord` and appends a `touch_history` entry tagged `is_reused_form: true` while preserving earlier `first_touch` untouched.
    - Returns exact closed schema `{ admission_mode: "REUSED_FORM", submission_id, version: 1, form_version, state: "SUBMITTED", next_action: "NONE", entry_generation, reused_from_submission_id, initial_space_policy_id, initial_space_policy_revision }`.
  - When `confirmed_gen <= existing.entry_generation`, still returns `409 INVALID_STATE` (`SUBMISSION_ALREADY_SUBMITTED`), preserving DEV-27 C07.
  - When `ReentryPolicy::EveryConfirmedReentry` or rules/form changed, opens a fresh `IN_PROGRESS` attempt for `confirmed_gen`.
- **Privacy Deletion Hiding:** `handle_onboarding_start`, `handle_onboarding_resume` (including idempotency cache check), and `handle_form_read` strictly respect `onboarding.is_submission_deleted(...)`.

---

## 3. Unit Tests & Static Verification

- **`reentry.rs` tests:** 5x duplicate dedup, app-open non-advancement, `ReenterPresent` denied without prior `LeftAbsent`, `LeftAbsent` denied without `confirmed_present`, confirmed `LEFT_ABSENT -> REENTER_PRESENT` gen 2 + `(1, 2)` stats, and `handle_testing_reentry_observation` transitions.
- **`lifecycle.rs` tests:** unconfigured rejection + atomic touch, frozen form survival across publish, retry-after-expiry preserving `entry_generation = 1` with `attempt_seq = 2`, confirmed reentry emitting `REUSED_FORM` v1 receipt + preserving `first_touch`, and privacy deletion + cross-tenant/subject isolation.
- **Static checks:** LF-only (`0` CR), `0` tabs, balanced delimiters, zero Rust 1.85 let-chains, zero ambient `Utc::now()`/`Local::now()`, strictly 3 S4-owned files modified, zero subagents.

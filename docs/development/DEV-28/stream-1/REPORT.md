# DEV-28 Stream 1 (S1) — Wave 1 Delivery Report

## Metadata
- **Stream:** `s1` (`Genezis_Platform_Stream 1`, Antigravity Swarm)
- **Wave / Scope:** DEV-28 Wave 1 — Core Attribution/Analytics/Privacy State Model, Transport Seams, Capabilities & Wave 2 Stubs (12%)
- **Branch:** `s1-dev28`
- **Base Commit:** `c0da29dfeb6480e536d944f3c23c6d4bc5df6d2a` (tree `dc2d477d5dd9b7e3ca10e30e6795cdb34ad67fa8`)
- **Governance Status:** `FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`

## Summary of Changes

### 1. Option A Zero-Ownership-Expansion Model Design (`crates/runtime/src/core_ops/onboarding/model.rs`)
- Preserved `SubmissionState` (`InProgress | Submitted | Expired`) and `OnboardingSubmissionRecord` struct fields verbatim per Coordinator Option A approval (`#347`), ensuring zero breaking changes to unowned `draft_save.rs`/`form_publish.rs` or Wave 2 `lifecycle.rs`/`submit.rs`/`attribution.rs`.
- Added `SubmissionPrivacyStatus` (`Active | DeletionPending | Deleted`), `SubmissionExtRecord` (`attempt_seq`, `reused_from_submission_id`, `correction_count`, `last_corrected_at_secs`, `last_correction_id`, `deletion_status`, `deleted_at_secs`, `is_suppressed_excluded`), and `OnboardingState::submission_ext: BTreeMap<String, SubmissionExtRecord>` with typed helpers (`sub_ext`, `ensure_sub_ext_mut`, `is_submission_deleted`, `effective_submission_state_str`, `bump_analytics_watermark`).
- Extended `CommunityConfigRecord` with `#[serde(default)] pub reentry_policy: ReentryPolicy` (`IfRulesChanged` | `EveryConfirmedReentry`).
- Extended `OnboardingCapability` with `SourceAnswerRead` (`"source.answer.read"`), `SourceAggregateRead` (`"source.aggregate.read"`), and `SubmissionPrivacyAgent` (`"submission.self_or_privacy_agent"`).
- Added DEV-28 records (`AttributionTouchHistoryRecord`, `CampaignRouteRule`, `CampaignMappingRevisionRecord`, `ActiveCampaignMappingRef`, `EntryGenerationEventKind`, `EntryGenerationRecord`, `CorrectionHistoryRecord`, `SuppressionPolicyConfig`) and `OnboardingState` fields (`touch_history`, `event_dedup_keys`, `campaign_mappings`, `active_campaign_mapping_refs`, `entry_generations`, `correction_records`, `suppression_policy`, `analytics_watermark_epoch`, `analytics_watermark_at_secs`, `last_recalc_reason`), all `#[serde(default)]` for full DEV-27 persistence backwards compatibility.
- Extended `ensure_synthetic_dev27_fixtures` idempotently to initialize 5-lane `PrivacyState::store_registry`, seed `comm-analytics`, `comm-small`, and `comm-empty` in `proj-alpha`, seed initial `CampaignMappingRevisionRecord`s (`map-gamma`, `map-analytics`), and grant strictly separated capabilities (`analytics_only_admin` = `[HomeRead, SourceAggregateRead]`; `privacy_agent` = `[HomeRead, SourceAnswerRead, SubmissionPrivacyAgent]`; `owner` = aggregate analytics without personal `SourceAnswerRead`; `applicant`/`applicant_2` = own `SourceAnswerRead`).

### 2. Onboarding Dispatcher & 6 Wave 2 Compileable Stubs (`onboarding/mod.rs` + 6 Stub Files)
- Declared and wired `touch_history` (`S2`), `campaign_mapping` (`S3`), `reentry` (`S4`), `source_correction` (`S5`), `privacy_bridge` (`S6`), and `analytics` (`S7`) in `crates/runtime/src/core_ops/onboarding/mod.rs`.
- Registered `CR-05.source.read.v1`, `CR-05.analytics.read.v1`, `CR-13.submission.correct.v1`, `CR-13.correction.read.v1`, and `CR-13.submission.delete.v1` in `is_dev27_onboarding_contract`, `is_dev27_mutation_contract`, `dev27_audit_operation_name`, and `dispatch_onboarding_contract`.
- Routed `CR-04.onboarding.projection.v1` (`view == "ANALYTICS"`) directly to `analytics::handle_analytics_projection` without blocking `S7`.
- Preserved DEV-26/DEV-27 `StepUpProof` synchronization (`B27-01` via `management_ops::consume_step_up_proof_shared`) 100% intact.

### 3. Home Projection, Browser Session Transport & Loopback Testing Adapter (`home_projection.rs`, `browser_session.rs`, `http_server.rs`)
- `home_projection.rs`: exposed server-derived `"source.aggregate.read"`, `"CR-05.analytics.read.v1"`, `"CR-05.source.read.v1"`, `"CR-13.submission.correct.v1"`, and `"CR-13.submission.delete.v1"` in `permitted_actions` strictly from explicit `OnboardingCapability` grants + added unit test verifying capability isolation between `analytics_only_admin` and `privacy_agent`.
- `browser_session.rs` & `http_server.rs`: added `analytics_only_admin` (`subj-dev28-analyst` / `92801`) and `privacy_agent` (`subj-dev28-privacy` / `92802`) synthetic personas, valid DEV-12 `Action::SubmissionPrivacy` grant for `privacy_agent`, and `POST /v2/testing/attribution-event` gated strictly on `X-Functional-Session-Token` dispatching `"OBSERVED_ROUTE"`, `"CAMPAIGN_MAPPING_PUBLISH"`, `"REENTRY_OBSERVATION"`, `"SEED_CONTROL_COHORT"`, and `"CONFIRM_RESTORE_BARRIER"` atomically inside a single PostgreSQL `uow`.

### 4. DEV-22 Privacy Correction & Restore Barrier Bridge (`crates/runtime/src/privacy/correction.rs`)
- Added `ensure_store_registry_initialized`, `upsert_onboarding_submission_privacy`, `record_onboarding_privacy_action`, `watermark_id_for_correction`, and `confirm_onboarding_restore_barrier` reusing DEV-22 `build_sealed_watermark` (5 canonical lanes, `>=37d` retention), `build_tombstone`, and `CorrectionJob` (`APPLYING` with `[ConsumerLane::Restore]` until restore barrier confirmation) with zero duplicated privacy logic, plus unit test coverage.

## Verification & Honest Environment Limitations
- **Local Toolchain Status:** `cargo` is not installed on this Windows worktree host; full `cargo check --locked` and `cargo test --locked -p genezis-runtime` execution runs on the `ubuntu-24.04` Linux CI runner (`Rust 1.85.0`, edition `2024`).
- **Static Verification Executed Locally (Python 3):**
  - Confirmed `13/13` strictly authorized files (7 S1-owned files + 6 Wave 2 stub files scaffolded for `S2`–`S7`).
  - Confirmed `0` CR (`\r`) bytes, `0` TAB (`\t`) bytes, `0` Rust 1.88 let-chains, `0` ambient `chrono::Utc::now()` / `Local::now()` calls in non-comment code, and balanced delimiters across all Rust files.
  - Confirmed zero edits to protected paths (`docs/d2/v2/**`, `.github/**`, `scripts/ci/**`, `Cargo.*`, `vendor/**`, `docs/development/DEV-01..27/**`) and zero edits to `draft_save.rs`, `form_publish.rs`, `lifecycle.rs`, `submit.rs`, or `attribution.rs`.

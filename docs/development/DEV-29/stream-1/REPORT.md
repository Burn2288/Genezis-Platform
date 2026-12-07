# DEV-29 Stream 1 (S1) Wave 1 Delivery Report

- **Stream:** `s1` (`Genezis_Platform_Stream 1` — Core Runtime, State Model, Transport Routing & Wave 2 Seams)
- **DEV / Stage:** `DEV-29` (`START_DEV_29_AUTHORIZED`, `FUNCTIONAL_TEST`, Roadmap Task №24 — Strict & Flexible Entry, Guard & Fallback)
- **Branch:** `s1-dev29`
- **Base Commit:** `a4be9fa46e2fdd9db88bbaa323a0748aeac1ea43` (tree `3fa1fe7de7d169931874a4f894ef524d819445bb`)
- **Governance:** `FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `external_effects_enabled=false`

## 1. Scope Delivered (15 Exclusive S1 Wave 1 Files)

### New Core Entry Module & Wave 2 Seam Stubs (`crates/runtime/src/core_ops/entry/`)
1. `crates/runtime/src/core_ops/entry/model.rs`
   - Authoritative persisted aggregate `EntryControlState` (persisted via `#[serde(default)]` in `MfaState::entry`) covering `EntryPolicyRecord`, `ResourceEntryMeta` (`ResourceKind`, `TriState`), `GuardQueryRecord` (`GuardQueryState`, `GuardQueryAction`), `EntryEpisodeRecord` (`EntryLocalDecision`, `RouteClassification`, `RecoveryAction`, `ObservationPresence`), `ModerationRestrictionRecord` (`RestrictionCause`, `RestrictionState`, `RestrictionDimensions`), `OnboardingReminderRecord` (`ReminderDeliveryChannel`, `ReminderState`), `ReminderSuppressionRecord`, `EntryOperationRecord` (`EntryOperationKind`, `EntryOperationState`), `EntryCapability`, idempotency, events, audits, commit receipts, and `EntryError`.
   - Deterministic, idempotent `seed_dev29_fixtures(&mut EntryControlState, &mut ManagementOpsState, &mut OnboardingState, now_secs)`:
     - Seeds `res-alpha-1` (`Supergroup`, `Strict`, `can_invite_users=true`, `can_restrict_members=true`, `guard_capable=True`, `guard_assigned=True`), `res-alpha-basic` (`BasicGroup`, `Flexible`, `can_restrict_members=false`), `res-alpha-channel` (`Channel`, `linked_discussion_resource_id = Some("res-alpha-discussion")`), `res-alpha-discussion` (`DiscussionGroup`), and `res-beta-1` (`proj-beta`, strictly isolated).
     - Adds `res-alpha-basic`, `res-alpha-channel`, `res-alpha-discussion` into `ManagementOpsState::resources` ONLY via `.entry(...).or_insert_with(...)` without altering DEV-26 `res-alpha-1` / `res-gamma-1` / `res-beta-1`.
     - Grants explicit role-free capabilities (`entry.read`, `entry.manage`, `moderation.restrict`, `operation.read`, `operation.self`, `operation.manage`) cleanly separated per subject/tenant (`owner` has `entry.manage`/`operation.manage`; `admin`/`mod` have `entry.read`/`moderation.restrict`/`operation.read` without `entry.manage`/`operation.manage`; `foreign_owner` isolated strictly to `proj-beta`).
2. `crates/runtime/src/core_ops/entry/mod.rs`
   - Shared `EntryContext<'a>` (with `as_actor_context()`), `EntryOutcome`, `EntryWireScope`, `EntrySecurityReferencesInput`.
   - Shared Step-Up verification helper `verify_and_consume_entry_step_up` reusing accepted DEV-26/DEV-27 `management_ops::consume_step_up_proof_shared` so `ManagementOpsState::proofs` and `StepUpState::proofs` remain atomically synchronized.
   - Shared idempotency (`sha256_payload_hex`, `check_idempotency`, `store_idempotency`), commit receipt, audit, and event helpers.
   - Unified contract routing predicates (`is_dev29_entry_contract`, `is_dev29_unified_contract`, `is_dev29_mutation_contract`, `dev29_audit_operation_name`), `dispatch_entry_contract`, and `dispatch_entry_testing_event` covering all 9 `POST /v2/testing/entry-event` event kinds.
3. `crates/runtime/src/core_ops/entry/policy.rs` (**Wave 2 S2 seam**)
   - `pub(crate) fn handle_resource_update_unified(...)` — delegates directly to `management_ops::handle_resource_update` in Wave 1 so DEV-26 `CR-01.resource.update.v1` works immediately with zero regression.
   - `pub fn sync_frozen_policy_on_onboarding_start(...)` — called atomically on `CR-04.onboarding.start.v1` commits inside `browser_session.rs` without modifying `onboarding/lifecycle.rs`.
4. `crates/runtime/src/core_ops/entry/strict.rs` (**Wave 2 S3 seam**)
   - `pub fn handle_testing_chat_join_request(...)`
5. `crates/runtime/src/core_ops/entry/flexible.rs` (**Wave 2 S4 seam**)
   - `pub fn handle_restriction_apply(...)`
   - `pub fn handle_restriction_lift(...)`
   - `pub fn handle_complete_flexible_onboarding(...)`
6. `crates/runtime/src/core_ops/entry/guard.rs` (**Wave 2 S5 seam**)
   - `pub fn handle_verify_guard_config(...)`
   - `pub fn handle_answer_guard_query(...)`
   - `pub fn handle_testing_guard_capability_update(...)`
   - `pub fn handle_testing_guard_assignment_update(...)`
   - `pub fn handle_testing_guard_query_expire(...)`
   - `pub fn handle_testing_my_chat_member_rights_change(...)`
7. `crates/runtime/src/core_ops/entry/fallback.rs` (**Wave 2 S6 seam**)
   - `pub fn handle_request_fallback_recovery(...)`
   - `pub fn handle_testing_chat_member_join_direct(...)`
   - `pub fn handle_testing_channel_discussion_event(...)`
8. `crates/runtime/src/core_ops/entry/reminder.rs` (**Wave 2 S7 seam**)
   - `pub fn handle_schedule_reminder(...)`
   - `pub fn handle_evaluate_reminders(...)`
   - `pub fn handle_cancel_reminder(...)`
   - `pub fn handle_testing_reminder_tick(...)`
   - `pub fn cancel_scheduled_reminders_for_subject(...)` (shared helper for S4 completion/revocation flows)
9. `crates/runtime/src/core_ops/entry/operations.rs` (**Wave 2 S8 seam**)
   - `pub fn handle_operation_list_unified(...)` — delegates directly to `management_ops::handle_operation_list` in Wave 1 preserving DEV-26 behavior.
   - `pub fn handle_operation_read_unified(...)` — delegates directly to `management_ops::handle_operation_read` in Wave 1 preserving DEV-26 behavior.
   - `pub fn handle_operation_reconcile(...)`
   - `pub fn handle_operation_cancel(...)`
   - `pub fn handle_entry_projection(...)`
   - `pub fn handle_testing_operation_outcome_report(...)`

### Modified Core Runtime & Transport Files
10. `crates/runtime/src/core_ops/mod.rs` — registered `pub mod entry;`.
11. `crates/runtime/src/mfa/mod.rs` — added `#[serde(default)] pub(crate) entry: crate::core_ops::entry::model::EntryControlState,` to `MfaState`.
12. `crates/runtime/src/core_ops/home_projection.rs` — preserved existing `handle_home_read_with_onboarding` signature, added `handle_home_read_with_onboarding_and_entry` exposing role-free `"entry.read"`, `"entry.manage"`, `"moderation.restrict"`, `"operation.read"`, `"operation.manage"` in `permitted_actions` when explicitly granted, plus unit test assertions.
13. `crates/runtime/src/core_ops/browser_session.rs` — wired DEV-29 fixture seeding inside `ensure_synthetic_dev25_fixtures`, registered DEV-29 contracts in `is_dev25_contract` and `is_browser_cookie_mutation`, routed unified DEV-26/29 (`CR-01.resource.update.v1`, `CR-10.operation.{list,read}.v1`) and new DEV-29 contracts through `handle_entry_contract`, hooked `entry::policy::sync_frozen_policy_on_onboarding_start` atomically on `CR-04.onboarding.start.v1` mutations, updated `handle_home_read` to pass `Some(&locked.state.entry)`, added `handle_entry_event` for `POST /v2/testing/entry-event`, and added Wave 1 unit test.
14. `crates/runtime/src/core_ops/http_server.rs` — added `POST /v2/testing/entry-event` to `route_http_request`, `handle_testing_endpoint`, and `requires_adapter_secret` (strictly requires `X-Functional-Session-Token`, never browser cookies).
15. `docs/development/DEV-29/stream-1/REPORT.md` — this report.

## 2. Verification & Toolchain Note

- **Local Host Toolchain:** This Windows host does not have `cargo` / `rustc` installed; authoritative compilation and unit/functional test execution (`Rust 1.85.0`, edition `2024`) run on `ubuntu-24.04` GitHub Actions CI.
- **Static Checks Executed Locally (Python):**
  - `0` CR (`\r`) line endings across all 15 touched/created files (strict LF-only).
  - `0` tab characters across all 15 files.
  - `0` Rust 1.88+ let-chains (`if let ... &&` / `while let ... &&`).
  - `0` ambient `chrono::Utc::now()` / `Local::now()` calls.
  - Balanced `()`, `{}`, `[]` delimiters verified via token-aware Rust scanner across all 14 Rust files.
  - Struct field & trait-bound audit: verified `ManagedResourceRecord`, `StepUpState`, `StepUpProofRecord`, `ManagementError`, `ActorContext`, `ManagementOutcome`, `EntryError` methods, `EntryCapability` variants, `Default` enums, and removed invalid `Eq` derives from structs containing `serde_json::Value` (`EntryIdempotencyRecord`, `EntryEventRecord`, `EntryControlState`).
  - Protected paths untouched: `docs/d2/v2/**`, `Cargo.toml`, `Cargo.lock`, `vendor/**`, `.github/**`, `scripts/ci/**`, `crates/secret_resolver/**`, `docs/development/DEV-01..28/**`, and `main`.

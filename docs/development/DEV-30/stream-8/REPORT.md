# DEV-30 Stream 8 Report — Access Queue / Entry Control Bridge (`C04`, `C05`, `C06`, `C09`)

## Scope & Ownership
- **Stream**: `s8`
- **Base commit**: `0abfd22f42300c0a530e6a27f254da91355a3567` (DEV-30 Wave 1 merged)
- **Branch**: `s8-dev30`
- **Exclusive owned files (per `docs/development/DEV-30/OWNERSHIP.md`)**:
  1. `crates/runtime/src/core_ops/access_queue/entry_bridge.rs`
  2. `docs/development/DEV-30/stream-8/REPORT.md`
- **Untouched files**: zero edits to `crates/runtime/src/core_ops/entry/**`, `access_queue/model.rs`, `Cargo.*`, `vendor/*`, or frozen `docs/d2/v2`. Preserved exact public signatures of `BridgeSyncResult`, `sync_decision_with_entry`, `lookup_linked_operation_summary`, and `observe_telegram_presence`.

## Implemented Bridge Logic (`crates/runtime/src/core_ops/access_queue/entry_bridge.rs`)

### 1. `sync_decision_with_entry`
- **Honest Telegram Observation**: inspects the linked `EntryEpisodeRecord` (`record.episode_id` or `entry.latest_episode_for_subject(&record.tenant_id, &record.resource_id, &record.subject_id)`) and `EntryPolicyRecord` (`entry.policies.get(&record.resource_id)`) before mutation. Never fabricates `ObservationPresence::Present` from a local `APPROVE` decision; preserves `telegram_observation` strictly unchanged.
- **Episode Local Decision Sync**: updates linked `EntryEpisodeRecord.local_decision` (`AccessDecision::Approve -> EntryLocalDecision::Approved`, `AccessDecision::Decline -> EntryLocalDecision::Declined`), clears `recovery_action` on `Approve`, and updates `updated_at_secs = now_secs`.
- **Guard Query Sync**: locates matching `GuardQueryRecord` (`record.guard_query_id` -> `active_guard_query_for_episode` -> latest scoped query) and updates it to `GuardQueryState::Approved` / `Declined` with `answered_at_secs = Some(now_secs)`, `answer_action`, and `operation_id` ONLY if it is `Active | Queued` AND `now_secs < query_expires_at_secs`. Expired or terminal guard queries remain strictly immutable.
- **Onboarding Submission Preservation**: checked `OnboardingState::submissions` against `SubmissionState` (`InProgress | Submitted | Expired` only); preserves existing submission state and history intact without mutating to invalid states or breaking DEV-27/28 invariants.
- **Approval Side Effects (`decision == AccessDecision::Approve`)**:
  - Lifts ONLY `RestrictionCause::Onboarding && RestrictionState::InForce` restrictions matching `(tenant_id, resource_id, subject_id)` (`-> Lifted`, `version += 1`, `updated_at_secs = now_secs`, `lift_operation_id = Some(op_id)`), returning exact `lifted_restriction_ids`. Independent `MANUAL` / `SPAM` / `ABUSE` sanctions are never modified.
  - Cancels unsent `ReminderState::Scheduled` reminders via `entry::reminder::cancel_scheduled_reminders_for_subject(..., "ACCESS_APPROVED", now_secs)` while leaving `Admitted` reminders and suppression gates untouched.
- **Owner Override Non-Destructive Handling (`is_override == true`)**:
  - If `record.last_operation_id` points to a prior unsent `Queued` (`dispatched_at_secs.is_none()`) operation in the same tenant/resource, cancels it (`-> Cancelled`, `version += 1`, `reason_code = Some("SUPERSEDED_BY_OWNER_OVERRIDE")`).
  - Never retroactively rewrites prior `Confirmed`, dispatched, or terminal operations; emits a clean new `CR-07.request.override.v1` `EntryOperationRecord`.
- **Durable Operation & Audit Ledger**:
  - Inserts `EntryOperationRecord` (`op-access-{seq}`) in `entry.operations` (`command_id = CR-07.request.decide.v1` or `CR-07.request.override.v1`, `state = Queued`, `dispatched_at_secs = None`, honest `telegram_observation`, `local_decision_ref = Some(record.id.clone())`, sanitized `summary`) readable via `CR-10.operation.read.v1` and `lookup_linked_operation_summary`.
  - Records an `EntryAuditEvent` carrying `correlation_id`.

### 2. `lookup_linked_operation_summary` & `observe_telegram_presence`
- `lookup_linked_operation_summary`: returns `{ operation_id, state, reason_code, observed_at }` for queue/detail/self projections.
- `observe_telegram_presence`: reads authoritative `EntryEpisodeRecord.telegram_observation` strictly from `EntryControlState` (default `"UNKNOWN"`), never inferring `"PRESENT"` from local approval.

## Unit Tests (`entry_bridge::tests`)
1. `approve_syncs_episode_guard_lifts_only_onboarding_cancels_reminders_and_never_fakes_present`: verifies `telegram_observation` stays `UNKNOWN` after `APPROVE`, episode `local_decision` becomes `Approved`, active `GuardQuery` becomes `Approved`, ONLY `ONBOARDING` restriction is lifted while `MANUAL` stays `IN_FORCE`, `SCHEDULED` reminder is cancelled (`ACCESS_APPROVED`) while `ADMITTED` stays `ADMITTED`, durable `EntryOperationRecord` is readable via `lookup_linked_operation_summary`, and `SubmissionState::Submitted` stays intact.
2. `owner_override_cancels_unsent_queued_op_and_preserves_confirmed_op_and_expired_guard`: verifies expired `GuardQueryRecord` remains immutable, `OwnerOverride` cancels prior unsent `QUEUED` operation while creating a new `CR-07.request.override.v1` operation, and a subsequent override never rewrites a prior `CONFIRMED` operation.

## Static Verification
- **Formatting**: LF-only (`0` CR bytes) and `0` tabs across both owned files.
- **Rust 1.85.0 (edition 2024) checks**: `0` let-chains, `0` `let gen` identifiers, `0` `Utc::now()`/`Local::now()`, `0` `#![allow(dead_code|unused_*)]` suppressions, balanced delimiters, all 4 required public exports verified.
- **Toolchain note**: `cargo`/`rustc` are not installed in this local worker worktree; full build and test execution run in Wave 3/CI (`S9`/`S10`).

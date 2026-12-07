# DEV-29 Stream 3 Report — Closed Managed Strict Entry (`FC-ENTRY-STRICT` / `C02`)

## Scope & Ownership (Wave 2)
- **Stream:** `s3` (DEV-29 Wave 2)
- **Base commit:** `af8d382f010eeac31a42c2b74d6f46954a378237`
- **Branch:** `s3-dev29`
- **Exclusive files modified/created (2):**
  1. `crates/runtime/src/core_ops/entry/strict.rs`
  2. `docs/development/DEV-29/stream-3/REPORT.md`
- **Protected & other-stream files:** 100% untouched (`entry/mod.rs`, `entry/model.rs`, `entry/policy.rs`, `entry/flexible.rs`, `entry/guard.rs`, `entry/fallback.rs`, `entry/reminder.rs`, `entry/operations.rs`, `docs/d2/v2/**`, `Cargo.*`, `docs/development/DEV-01..28/**`).

## Implemented Deliverable: `crates/runtime/src/core_ops/entry/strict.rs`

### `handle_testing_chat_join_request` (`POST /v2/testing/entry-event`, `kind: "CHAT_JOIN_REQUEST"`)
Preserves the exact Wave 1 public signature expected by `entry/mod.rs`:
`pub fn handle_testing_chat_join_request(entry: &mut EntryControlState, onboarding: &OnboardingState, payload: &Value, now_secs: i64) -> Result<Value, EntryError>`

- **Strict payload validation (`#[serde(deny_unknown_fields)]`):** validates `kind`, `resource_id`, `community_id`, `subject_id`, `via_managed_route`, optional `submission_id`, optional `now_secs`; verifies `ResourceEntryMeta` and `EntryPolicyRecord` existence and `(tenant_id, community_id)` alignment (`404 NOT_FOUND` on unknown or cross-community resources).
- **Bot rights-loss fail-closed block:** if `!meta.bot_is_admin || !meta.can_invite_users`, records an episode with `route_classification = RightsLost`, `local_decision = EntryUnavailable`, `recovery_action = Some(Support)`, `telegram_observation = Unknown`, with **zero** `GuardQueryRecord` and **zero** silent access.
- **Channel read-only & non-STRICT fallback:** broadcast `ResourceKind::Channel` records `ChannelReadOnly` / `EntryUnavailable` / `Unavailable`; `FLEXIBLE` resources record `FlexibleDirect` or `OldInviteLink` / `FallbackRequired` / `Complete` with zero `GuardQueryRecord`.
- **Bypass / degraded `STRICT` denial:** when `policy.mode == EntryMode::Strict` and `!via_managed_route` or guard prerequisites fail (`guard_capable != True`, `guard_assigned != True`, `degraded`, or `BasicGroup`), records `MissingGuard` (`Support`) or `OldInviteLink` (`Complete`) with `local_decision = FallbackRequired`, `telegram_observation = Unknown`, **zero** `GuardQueryRecord`, and **zero** silent admission.
- **Valid managed `STRICT` route:**
  - Allocates a fresh monotonic `entry_generation` (`max existing + 1`) and fresh `episode_id`, `query_id`, and `operation_id` without ever repurposing existing active/expired episodes or guard queries.
  - Freezes `(policy.id, policy.policy_revision, EntryMode::Strict)` onto `EntryEpisodeRecord` so subsequent policy revisions never mutate historical episodes.
  - Links explicit `submission_id` (verified for `(tenant_id, community_id, subject_id)` isolation) or the subject's latest non-deleted submission in `onboarding`, preserving `submission_state` and independent 7-day `submission_ttl_expires_at_secs` (`+ 604_800s`).
  - Creates `GuardQueryRecord` in `GuardQueryState::Active` with `webapp_deadline_secs = ts + 10` (`GUARD_WEBAPP_WINDOW_SECS`) and `query_expires_at_secs = ts + 300` (`GUARD_QUERY_TTL_SECS`), strictly independent from the 7-day submission TTL.
  - Creates durable `EntryOperationRecord` (`TG-M01 sendChatJoinRequestWebApp`, `state: Running`, `telegram_observation: Absent`, `local_decision_ref: Some(episode_id)`). Never sets `telegram_observation = Present` without verified Telegram observation.

### Unit Tests (`#[cfg(test)] mod tests`)
- `managed_strict_join_request_binds_fresh_generation_frozen_snapshot_and_independent_deadlines`: verifies generation binding (`1 -> 2`), frozen policy snapshot immutability across policy updates, 10s WebApp window vs 300s query TTL vs 7-day form TTL independence, durable `TG-M01` operation, and `telegram_observation == ABSENT` (no implicit access).
- `missing_guard_and_unmanaged_bypass_deny_guard_query_and_silent_access`: verifies `via_managed_route: false` (`OldInviteLink` / `FallbackRequired` / `Complete`) and missing guard (`MissingGuard` / `FallbackRequired` / `Support`) create zero guard queries and zero silent access.
- `bot_rights_loss_blocks_strict_entry_with_entry_unavailable_and_support`: verifies `RightsLost` -> `EntryUnavailable` + `Support` + zero guard query/operation, plus `BasicGroup` no-guard-query handling.
- `unknown_resource_or_community_mismatch_returns_not_found`: verifies `404 NOT_FOUND` on unknown resource or cross-community mismatch.

## Static Verification Summary
- Local host has Python 3 (no `cargo`/`rustc`; full Rust compile + `cargo test` execute on CI).
- Verified statically via Python script:
  - LF-only (`0` CR) and `0` tabs on both files.
  - Balanced `{}`/`()`/`[]` delimiters in `strict.rs`.
  - Rust 1.85.0 hygiene: zero `if let ... &&` let-chains, zero `Utc::now()`/`Local::now()`, zero `#![allow(...)]` suppressions.
  - Exact struct field parity verified programmatically against `entry/model.rs` and `onboarding/model.rs` for `EntryEpisodeRecord`, `GuardQueryRecord`, `EntryOperationRecord`, and `OnboardingSubmissionRecord`.
  - Strict ownership check: `git diff --name-only af8d382f010eeac31a42c2b74d6f46954a378237` contains strictly the 2 S3 files.

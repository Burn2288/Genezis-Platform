# DEV-29 Stream 5 Report (`FC-ENTRY-GUARD` / `C04`)

- **Stream:** `s5` (Independent Engineering Stream — zero subagents, zero nested AI delegation)
- **Stage / Level:** `FUNCTIONAL_TEST` (`audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`)
- **Branch:** `s5-dev29`
- **Base Commit:** `af8d382f010eeac31a42c2b74d6f46954a378237` (tree `229d40387e38aca625ef32ace1f8c21da672f718`)
- **Normative References:** `docs/d2/v2/11_TELEGRAM_REGISTRY.md` (`TG-R01`, `TG-R02`, `TG-C01`, `TG-C02`, `TG-M01`, `TG-M02`, `my_chat_member`), `docs/development/DEV-29/{API_SEAMS.md, STATE_MACHINE.md, OWNERSHIP.md}`

## 1. Exclusive Owned Files Delivered

1. `crates/runtime/src/core_ops/entry/guard.rs`
2. `docs/development/DEV-29/stream-5/REPORT.md`

No other files (`entry/mod.rs`, `entry/model.rs`, `management_ops.rs`, protected paths, `Cargo.*`, `docs/d2/v2/**`) were modified. All 6 public function signatures expected by `crates/runtime/src/core_ops/entry/mod.rs` are preserved verbatim.

## 2. Implemented Capabilities & Invariants (`FC-ENTRY-GUARD`)

1. **`handle_testing_guard_capability_update` (`POST /v2/testing/entry-event`, `kind: "GUARD_CAPABILITY_UPDATE"`)**
   - Updates `ResourceEntryMeta.guard_capable` from synthetic `getMe.supports_join_request_queries` (`TRUE` | `FALSE` | `UNKNOWN`).
   - Enforces `11_TELEGRAM_REGISTRY.md` separation: setting `guard_capable` (including `via_set_my_settings: true`) **never** mutates `guard_assigned` or `guard_bot_id`.
   - Omitted / missing capability observation defaults strictly to `TriState::Unknown`.
   - Reconciles degradation and syncs `ManagementOpsState::resources` read-back fields (`guard_capability`, `guard_assignment`, `observed_at`).

2. **`handle_testing_guard_assignment_update` (`POST /v2/testing/entry-event`, `kind: "GUARD_ASSIGNMENT_UPDATE"`)**
   - Updates `ResourceEntryMeta.guard_assigned` (`TRUE` | `FALSE` | `UNKNOWN`) and `guard_bot_id` from synthetic `getChat.guard_bot` manual appointment/read-back independently of `guard_capable`.
   - Missing observation defaults to `TriState::Unknown` and clears `guard_bot_id`.
   - Clears `MISSING_GUARD` degradation **only** when all four invariants hold simultaneously: `bot_is_admin && can_invite_users && guard_capable == True && guard_assigned == True`.

3. **`handle_verify_guard_config` (`CR-04.entry.action.v1`, `intent: "VERIFY_GUARD_CONFIG"`)**
   - Enforces strict `deny_unknown_fields`, tenant/resource scope validation, idempotency replay/conflict handling, and role-free capability check (`entry.manage` OR live `AuthorityState` `Action::BindingManage`).
   - Records `guard_last_verified_at = Some(ctx.now_secs)`, emits durable `EntryOperationRecord` (`TG-R01/TG-R02:verifyGuardConfig`), audit event, domain event, and commit receipt.
   - Returns explicit separate fields `{ resource_id, guard_capable, guard_assigned, guard_bot_id, verified_at, degraded, degraded_reason, operation_id }` without fabricating assignment.

4. **`handle_answer_guard_query` (`CR-04.entry.action.v1`, `intent: "ANSWER_GUARD_QUERY"`)**
   - Enforces strict `deny_unknown_fields`, tenant/resource/episode/query scope checks, idempotency, and role-free authorization (operator `entry.manage`/`Action::BindingManage` OR matching self-subject with `entry.read`/`onboarding.self`).
   - Rejects answers while bot rights are lost (`409 INVALID_STATE`, `BOT_RIGHTS_LOST`).
   - Rejects non-active queries (`Approved`/`Declined`/`Queued`/`Expired`) and cross-episode / superseded-generation repurpose attempts with `409 INVALID_STATE` (`GUARD_QUERY_NOT_ACTIVE_NO_REPURPOSE`).
   - Auto-expires queries past `query_expires_at_secs` (`ctx.now_secs > query.query_expires_at_secs`) to `GuardQueryState::Expired`, sets episode fallback (`GuardQueryExpired` / `FallbackRequired` / `Reenter`), leaves linked `submission_id`/`submission_state`/`submission_ttl_expires_at_secs` 100% untouched, and returns `409 EXPIRED` (`GUARD_QUERY_EXPIRED`).
   - Handles `APPROVE`, `DECLINE`, and `QUEUE`, emitting a durable `TG-M02:answerChatJoinRequestQuery` `EntryOperationRecord` while preserving honest `telegram_observation` (never claiming `PRESENT` without membership observation).

5. **`handle_testing_guard_query_expire` (`POST /v2/testing/entry-event`, `kind: "GUARD_QUERY_EXPIRE"`)**
   - Marks `GuardQueryRecord` `Expired` (rejecting already `Approved`/`Declined` terminal queries), preserves linked `EntryEpisodeRecord` submission fields untouched, and transitions episode to `GuardQueryExpired` / `FallbackRequired` / `Some(RecoveryAction::Reenter)`.

6. **`handle_testing_my_chat_member_rights_change` (`POST /v2/testing/entry-event`, `kind: "MY_CHAT_MEMBER_RIGHTS_CHANGE"`)**
   - Updates `bot_is_admin`, `can_invite_users`, `can_restrict_members` and syncs `ManagementOpsState::resources`.
   - When `!bot_is_admin || !can_invite_users`: sets `degraded = true`, `degraded_reason = Some("BOT_RIGHTS_LOST")`, pauses active pending `STRICT` episodes on that resource (`RightsLost` / `EntryUnavailable` / `Some(RecoveryAction::Support)`), preserves existing approved grants, flexible episodes, and submissions untouched, and emits durable `EntryOperationRecord` (`TG-U03:my_chat_member`) + `EntryAuditEvent` + `EntryEventRecord`.

## 3. Unit Tests & Verification

7 unit tests added in `crates/runtime/src/core_ops/entry/guard.rs` (`#[cfg(test)] mod tests`):
- `guard_capability_update_via_set_my_settings_never_auto_appoints_and_missing_stays_unknown`
- `guard_assignment_clears_missing_guard_only_when_capable_assigned_and_rights_all_hold`
- `verify_guard_config_enforces_capability_supports_binding_manage_and_records_operation`
- `answer_guard_query_handles_approve_decline_queue_honest_observation_and_blocks_repurpose`
- `answer_guard_query_past_deadline_auto_expires_with_409_expired_and_preserves_submission`
- `testing_guard_query_expire_preserves_submission_and_blocks_subsequent_answer`
- `my_chat_member_rights_change_degrades_resource_and_pauses_only_pending_strict_episodes`

Local host lacks `cargo`; full compilation and `cargo test` execution run in isolated Linux (`ubuntu-24.04`) CI. Local static verification passed:
- LF-only (`0` CR), `0` tabs, trailing LF across both owned files.
- `0` Rust 1.88 let-chains (`if let ... && ...`), `0` ambient clock calls in code (`Utc::now`/`Local::now`/`SystemTime::now`).
- Balanced delimiters, exact 6 public function signatures, exact struct literal field alignment against `entry/model.rs`, `entry/mod.rs`, and `authority/model.rs`, and zero unused imports.

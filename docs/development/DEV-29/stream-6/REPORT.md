# DEV-29 Wave 2 Report — Stream 6 (`s6`): Entry Fallback, Degraded Routes & Channel/Discussion Separation (`FC-ENTRY-FALLBACK` / `C05`)

- **Branch:** `s6-dev29`
- **Base Commit:** `af8d382f010eeac31a42c2b74d6f46954a378237`
- **Level / Policy:** `FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`

## Exclusive Owned Files

1. `crates/runtime/src/core_ops/entry/fallback.rs`
2. `docs/development/DEV-29/stream-6/REPORT.md`

---

## 1. Implemented Functions (`entry/fallback.rs`)

- **Deterministic Single Recovery Action Resolver (`compute_single_recovery_action`):**
  - Strictly resolves ONE server-derived `(EntryLocalDecision, RecoveryAction)` without ever issuing silent auto-admission:
    - `RightsLost` (`!bot_is_admin || !can_invite_users`) -> `(EntryUnavailable, Support)`
    - `ChannelReadOnly` -> `(EntryUnavailable, Unavailable)`
    - `GuardQueryExpired` -> `(FallbackRequired, Reenter)`
    - `DirectAdd` | `OldInviteLink` | `AnotherAdmin` | `MissingGuard` | `FlexibleDirect` -> `(FallbackRequired, Complete)` when group allows onboarding (`Flexible` or `bot_is_admin`), `(EntryUnavailable, Unavailable)` on `Channel`, or `(EntryUnavailable, Support)` when bot rights are absent.
- **`handle_testing_chat_member_join_direct` (`POST /v2/testing/entry-event`, `kind: "CHAT_MEMBER_JOIN_DIRECT"`):**
  - Preserves exact signature expected by `entry/mod.rs`.
  - Classifies `DIRECT_ADD`, `OLD_INVITE_LINK`, `ANOTHER_ADMIN`, and `FLEXIBLE_DIRECT`; marks `meta.degraded = true` (`STRICT_BYPASS_*`) on bypass routes in `STRICT` mode; records `ObservationPresence::Present`; creates/updates `EntryEpisodeRecord` with frozen policy snapshot, `local_decision`, and single `recovery_action`; emits `EntryOperationRecord` & `EntryAuditEvent` with `silent_access_granted: false`.
- **`handle_testing_channel_discussion_event` (`POST /v2/testing/entry-event`, `kind: "CHANNEL_DISCUSSION_EVENT"`):**
  - Preserves exact signature expected by `entry/mod.rs`.
  - Validates `Channel` + linked `DiscussionGroup`/`Supergroup` same-tenant link and strictly separates `channel_read_observed` from `discussion_member_observed` (`PRESENT` | `ABSENT` | `UNKNOWN`).
  - Channel reading never auto-admits to the linked discussion supergroup (`discussion_auto_admitted: false`) and never alters independent discussion restrictions.
- **`handle_request_fallback_recovery` (`CR-04.entry.action.v1`, `intent: "REQUEST_FALLBACK_RECOVERY"`):**
  - Preserves exact signature expected by `entry/mod.rs`.
  - Rejects `BOOTSTRAP_RESTRICTED`, enforces tenant/resource isolation (`404 NOT_FOUND`) and role-free capability checks (`EntryRead`/`OnboardingSelf`/`HomeRead` for self, `EntryManage`/`ModerationRestrict`/`Action::BindingManage` for operator), supports idempotency, detects expired `GuardQueryRecord` / missing guard / rights loss, recomputes single `recovery_action` + `guidance_code`, reports separated `channel_vs_discussion` state, records `EntryOperationRecord`, `EntryCommitReceipt`, `EntryAuditEvent`, and `EntryEventRecord`, and never issues an access grant (`access_grant_issued: false`).

## 2. Unit Tests & Static Verification

- Added 4 unit test suites in `fallback.rs` covering all `compute_single_recovery_action` branches, `STRICT` direct-add degradation + subsequent rights loss (`COMPLETE` -> `ENTRY_UNAVAILABLE`/`SUPPORT`) + idempotent replay, channel reading vs linked discussion separation + preservation of existing discussion `ModerationRestrictionRecord`, and expired guard query `REENTER` resolution + cross-tenant `404` rejection.
- Static verification: LF-only (`0` CR), `0` tabs, zero Rust 1.88 let-chains, zero ambient `Utc::now()`/`Local::now()`, balanced delimiters (`cargo` unavailable on this Windows host; full compilation & test suite runs on Linux CI).

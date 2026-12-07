# DEV-29 Stream 7 (`s7`) Report — Bounded Onboarding Reminders & Rolling 24h Suppression (`FC-ENTRY-REMINDER` / `C06`)

## Scope & Ownership
- **Wave / Assignment:** DEV-29 Wave 2 — `FC-ENTRY-REMINDER` (`C06`)
- **Base Commit:** `af8d382f010eeac31a42c2b74d6f46954a378237`
- **Branch:** `s7-dev29`
- **Exclusive Owned Files (strictly 2 files per `OWNERSHIP.md`):**
  1. `crates/runtime/src/core_ops/entry/reminder.rs`
  2. `docs/development/DEV-29/stream-7/REPORT.md`
- **Preserved Exact Public Signatures:**
  - `handle_schedule_reminder`
  - `handle_evaluate_reminders`
  - `handle_cancel_reminder`
  - `handle_testing_reminder_tick`
  - `cancel_scheduled_reminders_for_subject`

## Implemented Functionality (`crates/runtime/src/core_ops/entry/reminder.rs`)

### 1. Bounded Reminder Scheduling (`handle_schedule_reminder`)
- Handles `CR-04.entry.action.v1` (`intent: "SCHEDULE_REMINDER"`) with strict `#[serde(deny_unknown_fields)]`, rejecting `BOOTSTRAP_RESTRICTED` sessions, enforcing tenant/resource isolation (`404` on cross-tenant resource), capability (`EntryCapability::EntryManage` or `EntryCapability::OperationManage`), policy CAS (`expected_version`), and pre-mutation idempotency (`409 IDEMPOTENCY_CONFLICT` on payload mismatch).
- Computes deterministic bounds using caller-supplied timestamps only:
  - `next_due_at_secs = first_received_at_secs + 3600` (1 hour)
  - `deadline_secs = min(episode_expiry, policy_deadline, next_due_at_secs + 86400)`
- Supports `dm_available: bool`: maps `true` -> `ReminderDeliveryChannel::Dm`, `false` -> `ReminderDeliveryChannel::FallbackInstruction`.
- Emits schema-aligned `onboarding_reminder.entity.schema.json` entity (`15` exact keys), commit receipt, audit event (`dev29.reminder.schedule.v1`), and domain event (`INT-ENTRY-REMINDER-SCHEDULED-v1`).

### 2. Shared Due Evaluation & Rolling 24h UTC Suppression Engine (`handle_evaluate_reminders` + `handle_testing_reminder_tick`)
- Uses strictly caller-supplied UTC `now_secs` (`at_utc_secs` / `payload.now_secs` / `ctx.now_secs`) — zero ambient clock calls.
- Evaluates `Scheduled` reminders in deterministic `(next_due_at_secs, created_at_secs, id)` order:
  1. **Deadline expiry (`now_secs > deadline_secs`):** transitions `Scheduled -> Expired` without emitting an operation or touching suppression gates.
  2. **Not yet due (`now_secs < next_due_at_secs`):** leaves `Scheduled` untouched (`NOT_YET_DUE`).
  3. **Per-resource minute cap (`100 / resource / minute`):** checks `minute_dispatch_counts["{resource_id}:{now_secs.div_euclid(60)}"]`; when `>= 100`, defers cleanly (`DEFERRED` / `CAP_100_PER_MINUTE_REACHED`) while preserving `Scheduled` state for the next minute bucket.
  4. **Rolling 24h UTC suppression gate:** keyed strictly by `"{tenant_id}:{community_id}:{subject_id}:{notice_kind}"` across ALL episode routes and policy revisions:
     - When `supp.next_eligible_at_secs > now_secs`: denies admission (`DENIED` / `SUPPRESSED_24H`) with schema-aligned `reminder_suppression.entity.schema.json` readback (proving `23:59:00Z` accepted -> `00:01:00Z` next UTC calendar day is denied).
     - When eligible (`now_secs >= next_eligible_at_secs` or absent): atomically advances `supp.last_accepted_at_secs = now_secs`, `supp.next_eligible_at_secs = now_secs + 86400`, `version += 1`; transitions reminder `Scheduled -> Admitted`; increments minute bucket count; and emits durable `EntryOperationRecord` (`TG-REM.sendMessage.v1` when `dm_available`, or `ENTRY.FallbackInstruction.v1` when `!dm_available`).
  5. **`UNKNOWN` delivery gate preservation:** when `simulate_unknown_delivery == true`, sets operation `state = EntryOperationState::Unknown` and `supp.preserved_on_unknown = true` while preserving `next_eligible_at_secs = now_secs + 86400` — never rolls back the gate and never auto-reissues.

### 3. Safe Cancellation (`handle_cancel_reminder` + `cancel_scheduled_reminders_for_subject`)
- Cancels ONLY `Scheduled` reminders (`-> Cancelled`, storing `cancel_reason`, bumping `version`).
- Refuses retroactive cancellation of `Admitted` reminders (`409 INVALID_STATE` / `REMINDER_ALREADY_ADMITTED`) and never alters already-admitted history or `ReminderSuppressionRecord` gates.

## Verification
- Added 6 comprehensive unit tests in `reminder.rs`:
  1. `schedule_reminder_computes_1h_due_and_min_deadline_and_expires_past_deadline` (including exact 15-key entity schema validation, idempotency, early tick, deadline expiry, and unauthorized `403`).
  2. `rolling_24h_utc_suppression_denies_23_59_to_00_01_and_allows_after_86400` (across distinct episode routes and bumped policy revisions).
  3. `unknown_delivery_preserves_suppression_gate_and_never_auto_reissues`.
  4. `cancellation_cancels_scheduled_only_and_preserves_admitted_and_suppression`.
  5. `dm_unavailable_emits_fallback_instruction_operation`.
  6. `minute_cap_defers_101st_reminder_and_admits_in_next_minute`.
- Static checks PASS: LF-only (`0` CR), `0` tabs, zero Rust 1.85 let-chains, zero ambient `Utc::now()`/`Local::now()`, zero unused imports, balanced delimiters, exact 5 public signatures preserved (`cargo` absent on local Windows host; full build/test run in Wave 3/CI).

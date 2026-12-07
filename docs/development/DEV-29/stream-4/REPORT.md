# DEV-29 Stream 4 (`s4`) Report — Flexible Entry & Restriction Lifecycle (`FC-ENTRY-FLEXIBLE`)

- **Branch:** `s4-dev29`
- **Base Commit:** `af8d382f010eeac31a42c2b74d6f46954a378237` (`DEV-29 Wave 1`)
- **Exclusive Owned Files (2):**
  1. `crates/runtime/src/core_ops/entry/flexible.rs`
  2. `docs/development/DEV-29/stream-4/REPORT.md`

---

## 1. Implementation Summary (`crates/runtime/src/core_ops/entry/flexible.rs`)

Preserved exact Wave 1 public signatures expected by `entry/mod.rs`:
- `handle_restriction_apply`
- `handle_restriction_lift`
- `handle_complete_flexible_onboarding`

### `handle_restriction_apply` (`CR-08.restriction.apply.v1`)
- Strictly parses Frozen D2 schema (`#[serde(deny_unknown_fields)]`: `request_id`, `scope` = `TENANT`, `input: { subject_selector, resource_id, cause: "ONBOARDING"|"SPAM"|"ABUSE"|"MANUAL", until, reason }`, `idempotency_key`, `expected_version`, optional `security_references`).
- Enforces role-free `moderation.restrict` authorization (`EntryCapability::ModerationRestrict` or live `AuthorityState` `Action::ModerationRestrict`), cross-tenant `404 NOT_FOUND` isolation, RFC3339 UTC `Z` `until` parsing, and idempotency ledger (`409 IDEMPOTENCY_CONFLICT` on payload mismatch).
- **Fail-Closed Resource Gate:** Rejects `ResourceKind::BasicGroup` (`BASIC_GROUP_RESTRICTION_UNSUPPORTED`) and resources missing `bot_is_admin` / `can_restrict_members` (`CANNOT_RESTRICT_MEMBERS`) with `409 INVALID_STATE` and zero partial writes — never emulates `setChatPermissions` on a basic group.
- Enforces resource policy/ledger CAS `expected_version` (`409 VERSION_CONFLICT` if stale).
- Persists `ModerationRestrictionRecord` (`state: InForce`, `version: 1`, onboarding dimensions `{ send_messages: false, send_media: false, join: true }` for `Onboarding` vs `{ send_messages: false, send_media: false, join: false }` for `Manual`/`Spam`/`Abuse`) and durable `EntryOperationRecord` (`restrictChatMember`), returning exact closed schema `{ restriction_id, version: 1, operation_id, state: "IN_FORCE" }`.

### `handle_restriction_lift` (`CR-08.restriction.lift.v1`)
- Strictly parses Frozen D2 schema (`input: { restriction_id, reason }`, `expected_version`, `idempotency_key`).
- Enforces `moderation.restrict` capability, tenant/resource isolation, idempotency replay, `InForce` state check (`409 INVALID_STATE` if already `Lifted`), and CAS `restriction.version == expected_version` (`409 VERSION_CONFLICT`).
- Transitions **only** the targeted `restriction_id` (`InForce -> Lifted`, `version += 1`) and emits a durable `restrictChatMember.lift` `EntryOperationRecord` — never modifies independent `MANUAL`/`SPAM`/`ABUSE` sanctions.
- Returns exact closed schema `{ restriction_id, version, operation_id, state: "LIFTED" }`.

### `handle_complete_flexible_onboarding` (`CR-04.entry.action.v1`, `intent: "COMPLETE_FLEXIBLE_ONBOARDING"`)
- Authorizes either self (`subject_id == ctx.subject_id` with `EntryRead` / `OnboardingSelf`) or operator (`EntryManage` / `ModerationRestrict`).
- Enforces mode eligibility: succeeds on `EntryMode::Flexible` or degraded-complete episodes (`recovery_action == Some(RecoveryAction::Complete)` / `frozen_entry_mode == EntryMode::Flexible`), rejecting normal `STRICT` episodes with `409 INVALID_STATE` (`STRICT_MODE_REQUIRES_GUARD_FLOW`).
- Marks episode `local_decision = Approved`, clears `recovery_action`, lifts **only** `RestrictionCause::Onboarding` restrictions in `InForce` for `(tenant_id, resource_id, target_subject)` with durable lift operations, explicitly preserves all independent `MANUAL`/`SPAM`/`ABUSE` sanctions in `InForce`, and calls `super::reminder::cancel_scheduled_reminders_for_subject(entry, &tenant_id, &resource_id, &target_subject, "ONBOARDING_COMPLETED", ctx.now_secs)`.

---

## 2. Unit Tests & Static Verification

- **`basic_group_restriction_rejected_fail_closed_with_zero_mutation`:** proves `BasicGroup` fails `409 BASIC_GROUP_RESTRICTION_UNSUPPORTED` with empty `restrictions` & `operations`.
- **`apply_and_lift_enforce_capability_cas_idempotency_and_sanction_isolation`:** proves `403` capability denial, `409` CAS conflict on apply & lift, idempotent replay, `ONBOARDING` vs `MANUAL` dimensions, lifting `ONBOARDING` while preserving `MANUAL` `IN_FORCE`, and `409` on re-lift.
- **`complete_flexible_onboarding_lifts_only_onboarding_preserves_manual_and_cancels_reminders`:** proves `STRICT` rejection, `FLEXIBLE` completion marking episode `APPROVED`, lifting only `ONBOARDING` while preserving `MANUAL` `IN_FORCE`, and invoking `cancel_scheduled_reminders_for_subject`.
- **Static audit:** LF-only (`0` CR), `0` tabs, balanced delimiters, zero Rust 1.85 let-chains, zero ambient `Utc::now()`/`Local::now()`, strictly 2 S4-owned files, zero subagents.

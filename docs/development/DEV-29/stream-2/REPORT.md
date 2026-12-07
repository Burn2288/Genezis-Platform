# DEV-29 Wave 2 — Stream 2 (`s2`) Report

- **Stream:** `s2` (`FC-ENTRY-STRICT` / `C01`, 8% weight)
- **Branch:** `s2-dev29` (based cleanly on DEV-29 Wave 1 commit `af8d382f010eeac31a42c2b74d6f46954a378237`, tree `229d40387e38aca625ef32ace1f8c21da672f718`)
- **Governance Level:** `FUNCTIONAL_TEST` (`production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`)
- **Delegation Compliance:** Executed personally by `s2` using non-agent tools only (zero subagents, zero nested swarms).

## 1. Owned Files Modified / Created

Strictly limited to the 2 exclusive files assigned in `docs/development/DEV-29/OWNERSHIP.md` and Board `#397`:

1. `crates/runtime/src/core_ops/entry/policy.rs` (MODIFIED — full unified `CR-01.resource.update.v1` + atomic `IP-entry-policy.write.v1`, fail-closed `STRICT` validation, `sync_frozen_policy_on_onboarding_start`, and unit tests preserving exact `entry/mod.rs` signatures)
2. `docs/development/DEV-29/stream-2/REPORT.md` (NEW — this report)

Zero out-of-scope files were modified (`entry/mod.rs`, `entry/model.rs`, `management_ops.rs`, `browser_session.rs`, `Cargo.*`, `vendor/*`, `docs/d2/v2/*` untouched).

## 2. Implementation Summary (`entry/policy.rs`)

### `handle_resource_update_unified` (`CR-01.resource.update.v1` + `IP-entry-policy.write.v1`)
- **100% DEV-26 Backward Compatibility:** When `input` omits DEV-29 policy fields (`entry_mode`, `initial_space_ids`, `expected_policy_revision`), delegates verbatim to `management_ops::handle_resource_update(authority, mgmt, step_up, &actor, req_val)`.
- **Strict Frozen D2 Validation:** When DEV-29 policy fields are present (`intent == "CONFIGURE"`), deserializes with `#[serde(deny_unknown_fields)]` and validates `request_id`, `scope` (`TENANT`), `idempotency_key`, `expected_version >= 1`, `resource_id`, trimmed `name` (`1..=120`, no HTML/control chars), `entry_mode` (`STRICT` | `FLEXIBLE`), unique opaque `initial_space_ids` (`0..=100`), `expected_policy_revision >= 1`, and optional `security_references`.
- **Role-Free Capability & Isolation:** Requires explicit `EntryCapability::EntryManage` (`entry.manage`) OR live `Action::BindingManage` via `AuthorityState` (`403 FORBIDDEN` otherwise); rejects nonexistent or cross-tenant resources/policies/metadata with `404 NOT_FOUND`.
- **Idempotency & Dual CAS:** Checks `entry::check_idempotency` BEFORE CAS and Step-Up consumption so identical replays return the stored receipt without re-consuming proofs or mutating; payload mismatches return `409 IDEMPOTENCY_CONFLICT`. Enforces CAS on both `expected_version == mgmt_res.version` and `expected_policy_revision == policy.policy_revision` (`409 VERSION_CONFLICT` with zero mutation and Step-Up proof preserved).
- **Fail-Closed `STRICT` Prerequisites:** Before consuming Step-Up or mutating any state, rejects `entry_mode == "STRICT"` with `409 INVALID_STATE` (`STRICT_ENTRY_UNSUPPORTED`) whenever `ResourceKind::BasicGroup`, `!meta.bot_is_admin`, `!meta.can_invite_users`, `meta.guard_capable != TriState::True`, or `meta.guard_assigned != TriState::True`.
- **Single-Use Step-Up & Atomic Write:** Consumes intent-bound Step-Up proof via `verify_and_consume_entry_step_up` (`CR-01.resource.update.v1`, target `Some(resource_id)`), then atomically updates `mgmt.resources` (`name`, `version += 1`), `entry.policies` (`mode`, `policy_revision += 1`, `version += 1`, `initial_space_ids`, `state = Published`), syncs `onboarding.communities[community_id].initial_space_policy_revision`, records a durable `EntryOperationRecord` (`IP-entry-policy.write.v1`, `Confirmed`), commit receipt, audit event, domain event, and idempotency record.
- **Exact Frozen D2 Result:** Returns `{ id, version, state ("ACTIVE"|"DISABLED"), initial_space_policy_id, initial_space_policy_revision, entry_policy_revision, protection_mode: null, intent: "CONFIGURE" }`.

### `sync_frozen_policy_on_onboarding_start`
- Extracts `submission_id`, `tenant_id`, `community_id`, `entry_generation`, `submission_state`, and `expires_at_secs` from `start_envelope`, `req_val`, and `onboarding.submissions`.
- Resolves the published `EntryPolicyRecord` for `(tenant_id, community_id)` (honoring explicit `scope.resource_id`, then `community.primary_resource_id`, then Supergroup fallback).
- Snapshots `(frozen_policy_id, frozen_policy_revision, frozen_entry_mode)` onto an existing uninitialized or newly created `EntryEpisodeRecord`; NEVER overwrites already-frozen historical episodes when `EntryPolicy` mode/revision changes later.

### Unit Tests (`#[cfg(test)] mod tests`)
1. `dev26_resource_name_only_update_delegates_compatibly` — confirms legacy DEV-26 `CONFIGURE` name-only update delegates cleanly without altering DEV-29 `policy_revision`.
2. `dev29_strict_flexible_switches_cas_step_up_reuse_and_idempotency` — verifies role-free `403` for admin lacking `entry.manage`/`BindingManage`, CAS conflict preserving Step-Up proof, `STRICT -> FLEXIBLE` atomic commit + `IP-entry-policy.write.v1` `Confirmed` operation + Frozen D2 result shape, idempotent replay, consumed Step-Up proof rejection (`409 STEP_UP_PROOF_ALREADY_CONSUMED`), and `FLEXIBLE -> STRICT` with fresh proof.
3. `basic_group_strict_update_fails_closed_with_zero_partial_write_or_proof_consumption` — confirms `res-alpha-basic` (`BasicGroup`) fails closed with `409 STRICT_ENTRY_UNSUPPORTED`, zero mutation to `mgmt.resources`/`entry.policies`/`entry.operations`, and Step-Up proof preserved `ACTIVE`.
4. `frozen_policy_snapshot_on_onboarding_start_is_preserved_across_later_mode_switches` — confirms an episode started under `STRICT` rev 1 retains `(pol-alpha-1, rev 1, Strict)` after switching to `FLEXIBLE` rev 2, while a new subject starting afterwards freezes `(pol-alpha-1, rev 2, Flexible)`.

## 3. Verification Summary

- Host environment lacks local `cargo`; full Rust 1.85.0 compilation and unit/functional tests run in Linux CI (`ubuntu-24.04`).
- Local Python static audit verified across both owned files:
  - LF-only (`0` CR bytes) and `0` tabs.
  - Balanced delimiters (`{}`, `[]`, `()`).
  - Zero Rust let-chains (`if let ... &&`), zero ambient `Utc::now()` / `Local::now()`.
  - Exact signatures (`handle_resource_update_unified`, `sync_frozen_policy_on_onboarding_start`) and all struct fields cross-checked against `entry/{mod,model}.rs`, `management_ops.rs`, `onboarding/model.rs`, and `browser_session.rs`.

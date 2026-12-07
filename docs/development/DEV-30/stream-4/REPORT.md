# DEV-30 Stream 4 (`s4`) Report — Admission Decision Flow (`FC-ACCESS-DECIDE`)

- **Branch:** `s4-dev30`
- **Base Commit:** `0abfd22f42300c0a530e6a27f254da91355a3567` (`DEV-30 Wave 1`)
- **Exclusive Owned Files (2):**
  1. `crates/runtime/src/core_ops/access_queue/decide.rs`
  2. `docs/development/DEV-30/stream-4/REPORT.md`

---

## 1. Implementation Summary (`crates/runtime/src/core_ops/access_queue/decide.rs`)

Preserved exact Wave 1 public signature expected by `access_queue/mod.rs`:
- `pub fn handle_request_decide(authority, onboarding, entry, queue, ctx, req_val) -> Result<AccessOutcome, AccessQueueError>`

### Contract & Security Invariants (`CR-07.request.decide.v1`, `C04` & `C05`)
- **Strict Frozen D2 Schema Parsing:** `#[serde(deny_unknown_fields)]` request & input structures matching `docs/d2/v2/schemas/CR-07.request.decide.v1.schema.json` (`request_id`, `scope` with `kind == "TENANT"` + `tenant_id` + optional `resource_id`, `input: { request_id, decision: "APPROVE"|"DECLINE", reason }`, `idempotency_key`, `expected_version >= 1`, optional `security_references`).
- **Session & Role-Free AuthZ:** Enforces `ensure_not_bootstrap(ctx)` (`403 BOOTSTRAP_SESSION_RESTRICTED`) and `authz::require_access_capability(..., AccessCapability::RequestDecide, ctx.now_secs)` (`404 NOT_FOUND` on foreign tenants, `403 FORBIDDEN` when visible tenant lacks `request.decide`).
- **Reason Validation:** Rejects forbidden HTML (`<`, `>`) and control characters (`FORMAT`), enforces `<= 2048` scalar length (`RANGE`), strictly requires a non-empty trimmed reason for `DECLINE` (`400 DECLINE_REASON_REQUIRED`), and normalizes blank `APPROVE` reasons to `"Approved by reviewer"`.
- **Pre-Mutation Idempotency:** Computes canonical SHA-256 payload digest and checks `check_idempotency` before mutating state; replays return `AccessOutcome::read_only` with original receipt, payload mismatch returns `409 IDEMPOTENCY_CONFLICT`.
- **Fail-Closed Lookup, CAS & State Guard:** Verifies target request exists and matches `(tenant_id, optional scope.resource_id)` (`404 ACCESS_REQUEST_NOT_FOUND`), checks `existing.version == req.expected_version` (`409 VERSION_CONFLICT` so stale UIs reload cleanly with zero mutation), and requires `existing.state == AccessRequestState::Pending` (`409 INVALID_STATE` `REQUEST_NOT_PENDING` on already-decided/cancelled records).
- **Atomic Mutation, Bridge Sync & Immutable History:** Updates `version += 1` (`>= 2`), `state = Approved | Declined`, `decision_reason`, `decided_by`, `decided_at_secs`, `updated_at_secs`; calls `entry_bridge::sync_decision_with_entry(..., is_override = false, ...)` storing `last_operation_id`; appends immutable `DecisionActionKind::InitialDecide` entry via `append_history` preserving prior history; records commit receipt, audit event (`dev30.request.decide.v1`), and idempotency entry; returns exact closed Frozen D2 result `{ request_id, version, decision, operation_id }`.

---

## 2. Unit Tests & Static Verification

- **`approve_pending_request_commits_v2_history_bridge_and_idempotent_replay`:** verifies moderator `APPROVE` commits `v2`, normalizes blank approve reason, preserves `AutoEnqueue` + appends `InitialDecide` history, links `entry_bridge` operation without faking `telegram_observation == PRESENT`, replays idempotently read-only, and rejects payload mismatch `409 IDEMPOTENCY_CONFLICT`.
- **`decline_requires_non_empty_reason_and_commits_cleanly`:** verifies blank/whitespace `DECLINE` fails `400 DECLINE_REASON_REQUIRED` with zero mutation and valid trimmed `DECLINE` commits `v2` `DECLINED` cleanly.
- **`cas_already_decided_unauthorized_bootstrap_and_foreign_tenant_fail_closed`:** verifies `BOOTSTRAP_RESTRICTED` (`403`), applicant without `request.decide` (`403`), foreign tenant & cross-tenant request ID (`404`), stale CAS `expected_version` (`409 VERSION_CONFLICT`), and already-decided re-submission (`409 INVALID_STATE`).
- **Static audit:** LF-only (`0` CR), `0` tabs, balanced Rust delimiters, Rust 1.85.0 / edition 2024 clean (zero let-chains, zero reserved `gen` identifiers, zero ambient clock calls), strictly 2 exclusive S4 files, zero subagents.

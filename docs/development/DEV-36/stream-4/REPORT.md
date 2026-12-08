# DEV-36 Stream 4 (`s4`) Report — OP Case, Independent JIT & Redacted Diagnostics (`portal/op_handoff.rs`)

- **Branch:** `s4-dev36`
- **Base Commit:** `00de8c14fc68f937ac2b00ab738c3ac3b633d8f0` (`DEV-36 Wave 1`)
- **Exclusive Owned Files (2):**
  1. `crates/runtime/src/core_ops/portal/op_handoff.rs`
  2. `docs/development/DEV-36/stream-4/REPORT.md`

---

## 1. Implementation Summary (`crates/runtime/src/core_ops/portal/op_handoff.rs`)

Preserved all 5 exact Wave 1 public signatures wired in `portal/mod.rs`:
- `handle_op_case_open` (`CR-14.op.case.open.v1`)
- `handle_op_jit_request` (`CR-14.op.jit.request.v1`)
- `handle_op_jit_decide` (`CR-14.op.jit.decide.v1`)
- `handle_op_jit_revoke` (`CR-14.op.jit.revoke.v1`)
- `handle_op_case_diagnostics_read` (`CR-10.op.case.diagnostics.read.v1`)

### Contract & Security Invariants
- **Strict OP Lane Separation:** Enforces `authz::require_op_lane` / `authz::is_op_eligible`; tenant-only sessions (`owner`, `admin`, `mod`, `member`) fail closed with `403 OP_LANE_REQUIRED`.
- **`handle_op_case_open`:** Requires `PortalOpCase`, verifies target `ticket_id` exists in the same tenant (`404 TICKET_NOT_FOUND`), validates `duration_seconds` in `60..=3600`, enforces pre-mutation idempotency, creates `OpCaseRecord` (`OPEN`, `version=1`), and logs `is_op_lane=true` audit & commit receipt.
- **`handle_op_jit_request`:** Requires `PortalOpCase`, validates open `OpCase` & CAS `expected_case_version`, non-empty sanitized `actions` (`1..=16`), `duration_seconds` (`60..=3600`), creates `PENDING` `OpJitGrantRecord` with `requester_id = ctx.subject_id`, and logs OP audit.
- **`handle_op_jit_decide`:** Requires `PortalOpJitAuthorize`, enforces **fail-closed self-approval check** (`ctx.subject_id == jit.requester_id -> 403 SELF_APPROVAL_FORBIDDEN`), CAS `expected_version == jit.version`, and `Pending` state; on `APPROVE`, sets `Active`, `approver_id`, `approved_at_secs = Some(ctx.now_secs)`, `expires_at_secs = Some(ctx.now_secs + jit.duration_seconds)`.
- **`handle_op_jit_revoke`:** Requires OP eligibility + `PortalOpCase` or `PortalOpJitAuthorize`, enforces CAS `expected_version`, transitions to `Revoked` with `revoked_at_secs`, and optionally closes linked `OpCase` when `close_case == true`.
- **`handle_op_case_diagnostics_read`:** Strictly read-only, requires `PortalOpRead`, open `OpCase`, matching `jit.case_id` (`403 JIT_CASE_MISMATCH`), `Active` JIT (`403 JIT_NOT_ACTIVE`), unexpired `effective_now < expires_at_secs` (`403 JIT_EXPIRED`), and existing tenant-scoped diagnostic ref (`404 DIAGNOSTIC_NOT_FOUND`); returns `tenant_redacted: true`, `secrets_stripped: true`, `visibility: "OP_REDACTED"`, `reason_codes`, and `summary`.

---

## 2. Unit Tests & Static Verification

- **`tenant_only_actors_rejected_with_403_op_lane_required`:** proves `subj-dev25-owner`, `subj-dev25-mod`, and `subj-dev25-member` all receive `403 OP_LANE_REQUIRED`.
- **`op_case_independent_jit_self_approval_blocked_diagnostics_expiry_and_revoke`:** proves `404 TICKET_NOT_FOUND`, idempotent OP case open, JIT request, `403 SELF_APPROVAL_FORBIDDEN` on requester self-approval, independent approval by `subj-dev25-owner-diag`, redacted diagnostics read (`tenant_redacted=true`, `secrets_stripped=true`), exact-boundary `403 JIT_EXPIRED`, JIT revocation + optional `close_case=true`, and post-revoke `403`.
- **Static audit:** LF-only (`0` CR), `0` tabs, `0` non-ASCII bytes in `op_handoff.rs`, balanced delimiters, Rust 1.85.0 / edition 2024 clean (`0` let-chains, `0` `let gen`, `0` ambient `Utc::now()`/`Local::now()`), strictly 2 exclusive S4 files, zero subagents.

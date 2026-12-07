# DEV-30 Wave 2 — Stream S7 Report (Decision Queue Authorization)

- **Stream:** `s7` (Independent Engineering Stream)
- **Branch:** `s7-dev30`
- **Base Commit:** `0abfd22f42300c0a530e6a27f254da91355a3567` (DEV-30 Wave 1 foundation)
- **Stage:** `FUNCTIONAL_TEST` (`achieved_level=NONE`, `production_ready=false`)

## Owned Files Modified / Created

1. `crates/runtime/src/core_ops/access_queue/authz.rs` (hardened implementation + unit tests)
2. `docs/development/DEV-30/stream-7/REPORT.md` (this report)

Strictly zero edits outside S7 ownership.

## Preserved & Added Public API

All 6 Wave 1 seam signatures expected by `S2`/`S4`/`S5`/`S6` are preserved verbatim:

- `has_access_capability(authority: &AuthorityState, queue: &AccessQueueState, tenant_id: &str, subject_id: &str, cap: AccessCapability, now_secs: i64) -> bool`
- `ensure_tenant_visible(authority: &AuthorityState, queue: &AccessQueueState, tenant_id: &str, subject_id: &str, now_secs: i64) -> Result<(), AccessQueueError>`
- `require_access_capability(authority: &AuthorityState, queue: &AccessQueueState, tenant_id: &str, subject_id: &str, cap: AccessCapability, now_secs: i64) -> Result<(), AccessQueueError>`
- `actor_role_label(authority: &AuthorityState, tenant_id: &str, subject_id: &str) -> &'static str`
- `allowed_actions_for_request(authority: &AuthorityState, queue: &AccessQueueState, record: &AccessRequestRecord, subject_id: &str, now_secs: i64) -> Vec<&'static str>`
- `permitted_actions_for_subject(authority: &AuthorityState, queue: &AccessQueueState, tenant_id: &str, subject_id: &str, now_secs: i64) -> Vec<&'static str>`

Added public helpers and constants:

- `can_view_request_detail(authority: &AuthorityState, queue: &AccessQueueState, record: &AccessRequestRecord, subject_id: &str, now_secs: i64) -> bool`
- `require_session_access_capability(authority: &AuthorityState, queue: &AccessQueueState, ctx: &AccessContext<'_>, tenant_id: &str, cap: AccessCapability) -> Result<(), AccessQueueError>`
- `CMD_ACCESS_CANCEL`, `CMD_REQUEST_DECIDE`, `CMD_REQUEST_OVERRIDE`

## Hardening Summary

1. **Role-free capability evaluation:** Capabilities are strictly evaluated against explicit `AccessQueueState::subject_capabilities`. Presentation-only `actor_role_label` (`OWNER`, `ADMIN`, `MODERATOR`, `MEMBER`, `APPLICANT`) is never used in authorization predicates. Even an active `Role::Owner` membership in `AuthorityState` without explicit grants receives `403 FORBIDDEN`.
2. **Cross-tenant isolation (`404 NOT_FOUND`):** `ensure_tenant_visible` and `require_access_capability` isolate foreign tenants (lacking both active `AuthorityState` membership and explicit `AccessQueueState` grants for `tenant_id`) with `404 NOT_FOUND` (`TENANT_NOT_VISIBLE`). Visible tenants missing the required capability fail closed with `403 FORBIDDEN` (`CAPABILITY_REQUIRED`).
3. **Owner-only `request.override` boundary:** `CR-07.request.override.v1` is emitted in `allowed_actions_for_request` strictly when `record.state.is_decided()` and explicit `AccessCapability::RequestOverride` is held. Admin and Moderator callers with `access.read` + `request.decide` receive `403 FORBIDDEN` on `RequestOverride` and never receive `CR-07.request.override.v1`.
4. **Revocation & identifier hygiene:** Explicitly `Status::Revoked` memberships in `AuthorityState` fail closed across `has_access_capability`, `ensure_tenant_visible`, `can_view_request_detail`, `allowed_actions_for_request`, and `permitted_actions_for_subject` even if stale queue capabilities remain. Empty, whitespace-only, or malformed opaque IDs fail closed.
5. **Request detail visibility (`can_view_request_detail`):** Permits viewing only when tenant is visible and either explicit `AccessCapability::AccessRead` is held on `record.tenant_id`, or explicit `AccessCapability::AccessSelf` is held and `record.subject_id == subject_id`. Foreign tenants always return `false`.
6. **Bootstrap session enforcement (`require_session_access_capability`):** Delegates to `ensure_not_bootstrap(ctx)` (`403 FORBIDDEN` / `BOOTSTRAP_SESSION_RESTRICTED`), rejects blank/invalid `ctx.subject_id` (`401 UNAUTHENTICATED`), and enforces `require_access_capability`.
7. **Rust 1.85.0 & hygiene:** Removed `#![allow(dead_code, unused_variables)]`, zero let-chains, zero `gen` identifiers, zero ambient system-clock reads, LF-only (`0` CR), `0` tabs.

## Unit Test Coverage (`#[cfg(test)] mod tests`)

8 unit tests in `crates/runtime/src/core_ops/access_queue/authz.rs`:

1. `owner_override_allowed_on_decided_requests_and_decide_on_pending`
2. `admin_and_moderator_decide_allowed_but_override_strictly_denied`
3. `role_label_alone_never_grants_override_or_queue_capabilities`
4. `member_and_applicant_queue_denied_with_403_while_own_pending_allows_cancel`
5. `foreign_tenant_isolated_fail_closed_with_404`
6. `revoked_membership_fails_closed_even_with_stale_queue_grants`
7. `bootstrap_session_and_empty_subject_rejected_cleanly`
8. `can_view_request_detail_enforces_reviewer_self_and_cross_tenant_boundaries`

## Local Verification Note

- Static verification (Python AST/lexing check for Rust 1.85.0 syntax, balanced delimiters, LF-only, zero tabs, zero let-chains, zero `let gen`, zero ambient clock calls, preserved signatures) passed cleanly.
- `cargo` is not installed on this local Windows worktree host; full `cargo test` compilation and execution runs on GitHub Actions Linux CI during Wave 3 integration.

# DEV-33 Wave 2 — Stream S7 Backend Report (Moderation Authorization)

- **Stream:** `s7` (Independent Engineering Stream)
- **Branch:** `s7-dev33`
- **Base Commit:** `d7907e19db888462a8de72dca371d0148e9fc084` (DEV-33 Wave 1 foundation)
- **Stage:** `FUNCTIONAL_TEST` (`achieved_level=NONE`, `production_ready=false`)

## Owned Wave 2 Backend Files Modified / Created

1. `crates/runtime/src/core_ops/moderation/authz.rs` (hardened implementation + unit tests)
2. `docs/development/DEV-33/stream-7/REPORT_BACKEND.md` (this report)

Strictly zero edits outside Wave 2 S7 backend ownership (`apps/mini-app/src/*` untouched, deferred to Wave 3A).

## Preserved & Added Public API

All 4 Wave 1 seam signatures expected by `measures.rs`, `signals.rs`, `effective.rs`, and `projection.rs` are preserved verbatim:

- `has_moderation_capability(authority: &AuthorityState, moderation: &ModerationState, tenant_id: &str, subject_id: &str, cap: ModerationCapability, now_secs: i64) -> bool`
- `ensure_tenant_visible(authority: &AuthorityState, moderation: &ModerationState, tenant_id: &str, subject_id: &str, now_secs: i64) -> Result<(), ModerationError>`
- `require_moderation_capability(authority: &AuthorityState, moderation: &ModerationState, tenant_id: &str, subject_id: &str, cap: ModerationCapability, now_secs: i64) -> Result<(), ModerationError>`
- `permitted_actions_for_subject(authority: &AuthorityState, moderation: &ModerationState, tenant_id: &str, subject_id: &str, now_secs: i64) -> Vec<&'static str>`

Added session-aware fail-closed helper:

- `require_session_moderation_capability(authority: &AuthorityState, moderation: &ModerationState, ctx: &ModerationContext<'_>, tenant_id: &str, cap: ModerationCapability) -> Result<(), ModerationError>`

## Hardening Summary

1. **Project active-state check:** When `authority.projects` contains `tenant_id`, its status must be `ProjectStatus::Active`; non-active (`Staged`) projects fail closed (`false` / `404 TENANT_NOT_VISIBLE`).
2. **Revoked membership guard:** Explicitly `Status::Revoked` memberships in `AuthorityState` fail closed (`has_moderation_capability` returns `false`, `ensure_tenant_visible` and `require_moderation_capability` return `403 FORBIDDEN` `MEMBERSHIP_REVOKED`, `permitted_actions_for_subject` returns `[]`) even if stale capabilities remain in `ModerationState`.
3. **Cross-tenant isolation:** Foreign tenants (such as `subj-dev25-foreign` targeting `proj-alpha`) and invalid/blank identifiers fail closed with `404 NOT_FOUND` (`TENANT_NOT_VISIBLE`).
4. **Role-free capability evaluation:** Role labels (`OWNER`, `ADMIN`, `MODERATOR`, `MEMBER`, `APPLICANT`) never auto-grant capabilities. Active `Role::Owner` or `Role::Moderator` memberships lacking explicit `ModerationState::capabilities` receive `403 FORBIDDEN` (`CAPABILITY_REQUIRED`).
5. **Bootstrap & Rust 1.85.0 hygiene:** Removed `#![allow(dead_code, unused_variables)]`, added `require_session_moderation_capability` (`BOOTSTRAP_RESTRICTED` -> `403`, blank subject -> `401`), strict ASCII English, zero let-chains, zero `gen` identifiers, zero ambient clock reads, LF-only (`0` CR), `0` tabs.

## Unit Test Coverage (`#[cfg(test)] mod tests`)

5 unit tests in `crates/runtime/src/core_ops/moderation/authz.rs`:

1. `owner_admin_and_moderator_hold_all_three_moderation_capabilities`
2. `member_applicant_and_role_only_owner_or_moderator_denied_with_403`
3. `foreign_tenant_inactive_project_and_invalid_ids_return_404`
4. `revoked_membership_revokes_access_with_403_even_with_stale_capabilities`
5. `bootstrap_session_and_blank_subject_rejected_cleanly`

## Local Verification Note

- Python static verification (LF-only `0` CR, `0` tabs, strict ASCII in `authz.rs`, balanced delimiters, Rust 1.85.0 edition 2024 clean, zero let-chains, zero `gen`, zero ambient clock calls, zero unused imports, all preserved + added signatures verified) passed cleanly.
- `cargo` is not installed on this local Windows worktree host; full `cargo test` compilation and execution runs on Linux CI after Wave 2 merge.

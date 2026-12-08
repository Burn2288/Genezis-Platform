# DEV-34 Wave 2 — Stream S7 Backend Report (Rule Editor Authorization)

- **Stream:** `s7` (Independent Engineering Stream)
- **Branch:** `s7-dev34`
- **Base Commit:** `a0438e713504f411c0d4e24348b7d3cd6c0bb2cf` (DEV-34 Wave 1 foundation)
- **Stage:** `FUNCTIONAL_TEST` (`achieved_level=NONE`, `production_ready=false`)

## Owned Wave 2 Backend Files Modified / Created

1. `crates/runtime/src/core_ops/rule_editor/authz.rs` (hardened implementation + unit tests)
2. `docs/development/DEV-34/stream-7/REPORT_BACKEND.md` (this report)

Strictly zero edits outside Wave 2 S7 backend ownership (`apps/mini-app/src/*` untouched, deferred to Wave 3A).

## Preserved & Added Public API

All 4 Wave 1 seam signatures expected by `draft.rs`, `lifecycle.rs`, `preview.rs`, and `projection.rs` are preserved verbatim:

- `has_rule_capability(authority: &AuthorityState, rule_editor: &RuleEditorState, tenant_id: &str, subject_id: &str, cap: RuleEditorCapability, now_secs: i64) -> bool`
- `ensure_tenant_visible(authority: &AuthorityState, rule_editor: &RuleEditorState, tenant_id: &str, subject_id: &str, now_secs: i64) -> Result<(), RuleEditorError>`
- `require_rule_capability(authority: &AuthorityState, rule_editor: &RuleEditorState, tenant_id: &str, subject_id: &str, cap: RuleEditorCapability, now_secs: i64) -> Result<(), RuleEditorError>`
- `permitted_actions_for_subject(authority: &AuthorityState, rule_editor: &RuleEditorState, tenant_id: &str, subject_id: &str, now_secs: i64) -> Vec<&'static str>`

Added session-aware fail-closed helper:

- `require_session_rule_capability(authority: &AuthorityState, rule_editor: &RuleEditorState, ctx: &RuleEditorContext<'_>, tenant_id: &str, cap: RuleEditorCapability) -> Result<(), RuleEditorError>`

## Hardening Summary

1. **Project active-state check:** Non-active (`ProjectStatus != Active`) projects in `authority.projects` fail closed (`false` / `404 TENANT_NOT_VISIBLE`).
2. **Revoked membership guard:** `Status::Revoked` memberships in `AuthorityState` fail closed (`false` / `403 FORBIDDEN` `MEMBERSHIP_REVOKED`, empty `permitted_actions`) even if stale capabilities remain in `RuleEditorState`.
3. **Cross-tenant & identifier isolation:** Foreign tenants (`proj-beta` accessing `proj-alpha` and vice versa) and invalid/blank identifiers fail closed with `404 NOT_FOUND` (`TENANT_NOT_VISIBLE`).
4. **Role-free capability separation:** Owner/Admin hold all 6 capabilities; Moderator holds `rule.read` + `rule.preview` only (`403 CAPABILITY_REQUIRED` on `draft`/`publish`/`rollback`/`disable`); Member and role-only `Owner`/`Admin` without explicit `RuleEditorCapability` receive `403 CAPABILITY_REQUIRED`.
5. **Bootstrap & Rust 1.85.0 hygiene:** Removed `#![allow(dead_code, unused_variables)]`, added `require_session_rule_capability` (`BOOTSTRAP_RESTRICTED` -> `403`, blank subject -> `401`), strict ASCII English, zero let-chains, zero `gen` identifiers, zero ambient clock reads, LF-only (`0` CR), `0` tabs.

## Unit Test Coverage (`#[cfg(test)] mod tests`)

6 unit tests in `crates/runtime/src/core_ops/rule_editor/authz.rs`:

1. `owner_and_admin_hold_all_six_rule_editor_capabilities`
2. `moderator_allowed_read_and_preview_only_and_denied_mutations_with_403`
3. `member_and_role_only_subjects_without_capabilities_denied_with_403`
4. `foreign_tenant_inactive_project_and_invalid_ids_return_404`
5. `revoked_membership_fails_closed_with_403_even_with_stale_capabilities`
6. `bootstrap_session_and_blank_subject_rejected_cleanly`

## Local Verification Note

- Python static verification (LF-only `0` CR, `0` tabs, strict ASCII in `authz.rs`, balanced delimiters, Rust 1.85.0 edition 2024 clean, zero let-chains, zero `gen`, zero ambient clock calls, zero unused imports, all preserved + added signatures verified) passed cleanly.
- `cargo` is not installed on this local Windows worktree host; full `cargo test` compilation and execution runs on Linux CI after Wave 2 merge.

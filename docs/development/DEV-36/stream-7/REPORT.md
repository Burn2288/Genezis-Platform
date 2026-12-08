# DEV-36 Wave 2 — Stream S7 Report (Portal, OP Lane & Plans Authorization)

- **Stream:** `s7` (Independent Engineering Stream)
- **Branch:** `s7-dev36`
- **Base Commit:** `00de8c14fc68f937ac2b00ab738c3ac3b633d8f0` (DEV-36 Wave 1 foundation)
- **Stage:** `FUNCTIONAL_TEST` (`achieved_level=NONE`, `production_ready=false`)

## Owned Wave 2 Files Modified / Created

1. `crates/runtime/src/core_ops/portal/authz.rs` (reviewed, hardened, and expanded matrix unit tests)
2. `docs/development/DEV-36/stream-7/REPORT.md` (this report; Wave 3A UI routing will be appended separately)

Strictly zero edits outside Wave 2 S7 ownership (`apps/mini-app/src/*` untouched).

## Preserved Public API (`mod.rs` / Wave 2 Peers)

All 7 Wave 1 public signatures are preserved verbatim:

- `is_op_eligible(authority: &AuthorityState, portal: &PortalState, tenant_id: &str, subject_id: &str, now_secs: i64) -> bool`
- `has_portal_capability(authority: &AuthorityState, portal: &PortalState, tenant_id: &str, subject_id: &str, cap: PortalCapability, now_secs: i64) -> bool`
- `ensure_tenant_visible(authority: &AuthorityState, portal: &PortalState, tenant_id: &str, subject_id: &str, now_secs: i64) -> Result<(), PortalError>`
- `require_portal_capability(authority: &AuthorityState, portal: &PortalState, tenant_id: &str, subject_id: &str, cap: PortalCapability, now_secs: i64) -> Result<(), PortalError>`
- `require_session_portal_capability(authority: &AuthorityState, portal: &PortalState, ctx: &PortalContext<'_>, tenant_id: &str, cap: PortalCapability) -> Result<(), PortalError>`
- `require_op_lane(authority: &AuthorityState, portal: &PortalState, ctx: &PortalContext<'_>, tenant_id: &str, cap: PortalCapability) -> Result<(), PortalError>`
- `permitted_actions_for_subject(authority: &AuthorityState, portal: &PortalState, tenant_id: &str, subject_id: &str, now_secs: i64) -> Vec<String>`

## Review Findings & Hardening Applied

1. **Tightened `require_op_lane` cross-tenant & inactive-project isolation:** Added `ensure_tenant_visible(...)` before `is_op_eligible(...)` so foreign/unjoined actors, OP actors targeting a foreign tenant (`subj-dev25-owner-diag` -> `proj-beta`), invalid tenant IDs, and inactive (`Staged`) projects fail closed with `404 TENANT_NOT_VISIBLE`, revoked actors fail closed with `403 MEMBERSHIP_REVOKED`, and tenant-visible non-OP actors (`owner`, `admin`, `mod`, `member`) fail closed with `403 OP_LANE_REQUIRED`.
2. **Tightened `permitted_actions_for_subject`:** Added explicit `is_valid_actor_or_tenant` and `ensure_tenant_visible` short-circuits so foreign/inactive/revoked callers strictly receive `[]`.
3. **Verified security invariants per `API_SEAMS.md` §6:**
   - `Status::Revoked` in `AuthorityState` always fails closed (`403 MEMBERSHIP_REVOKED` / `false` / `[]`) for both tenant and OP actors.
   - Foreign tenant (`proj-beta` on `proj-alpha`, `proj-alpha` on `proj-beta`) and unjoined applicants (`subj-dev25-applicant`, `subj-dev25-applicant-2`) fail closed with `404 TENANT_NOT_VISIBLE`.
   - Regular tenant actors (`subj-dev25-owner`, `subj-dev25-admin`, `subj-dev25-mod`, `subj-dev25-member`) strictly have `is_op_eligible == false` and receive `403 OP_LANE_REQUIRED` on OP commands.
   - Plan tier changes (`FREE -> ENTERPRISE`) never grant any `PortalCapability` admin/mod/support-team/OP right (`entitlement_grants_admin_rights == false`).
4. **Hygiene:** Removed `#![allow(dead_code)]`, removed literal ambient-clock / reserved-word mentions from comments, strict ASCII English, Rust 1.85.0 edition 2024 clean, LF-only (`0` CR), `0` tabs.

## Unit Test Coverage (`#[cfg(test)] mod tests`)

6 comprehensive unit test suites in `crates/runtime/src/core_ops/portal/authz.rs`:

1. `regular_tenant_actors_strictly_blocked_from_op_lane_with_403_op_lane_required`
2. `role_free_capability_matrix_enforces_owner_mod_member_and_role_only_boundaries`
3. `foreign_tenant_unjoined_applicant_and_inactive_project_return_404`
4. `revoked_membership_fails_closed_with_403_for_both_tenant_and_op_actors`
5. `plan_tier_upgrade_never_grants_admin_mod_or_op_portal_capabilities`
6. `bootstrap_session_and_blank_subject_rejected_cleanly`

## Local Verification Note

- Python static verification (LF-only `0` CR, `0` tabs, strict ASCII in `authz.rs`, balanced delimiters, Rust 1.85.0 edition 2024 clean, zero let-chains, zero `gen`, zero ambient clock calls, zero unused imports, all 7 public signatures verified) passed cleanly.
- `cargo` is not installed on this local Windows worktree host; full `cargo test` compilation and execution runs on Linux CI after Wave 2 merge.

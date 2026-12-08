# DEV-33 Stream 4 (`s4`) Report — Moderation Workspace Projection (`CR-08.moderation.projection.v1`)

- **Branch:** `s4-dev33`
- **Base Commit:** `d7907e19db888462a8de72dca371d0148e9fc084` (`DEV-33 Wave 1`)
- **Exclusive Owned Files (2):**
  1. `crates/runtime/src/core_ops/moderation/projection.rs`
  2. `docs/development/DEV-33/stream-4/REPORT.md`

---

## 1. Implementation Summary (`crates/runtime/src/core_ops/moderation/projection.rs`)

Preserved the exact Wave 1 public signature expected by `moderation/mod.rs`:
- `pub fn handle_moderation_projection(authority, mgmt, entry, moderation, ctx, req_val) -> Result<ModerationOutcome, ModerationError>`

### Contract & Security Invariants (`CR-08.moderation.projection.v1`)
- Enforces `ensure_not_bootstrap(ctx)`, strict `#[serde(deny_unknown_fields)]` request parsing (`request_id`, `scope`, optional `input: { resource_id?, subject_id? }`, optional `security_references`), opaque ID validation, `scope.require_tenant_scope()`, and role-free `authz::require_moderation_capability(..., ModerationCapability::ModerationRead, ctx.now_secs)` (`404` on foreign tenant, `403` on member without `moderation.read`).
- Collects all `entry.resource_meta` entries scoped strictly to `tenant_id`, ordered by `resource_id`, exposing `{ resource_id, name, resource_type, bot_is_admin, can_restrict_members, policy_version }` (ASCII display name from `mgmt.resources` with `resource_id` fallback).
- Resolves requested `resource_id` (`input.resource_id` or `scope.resource_id`, defaulting to `res-alpha-1` / first tenant resource); returns `404 RESOURCE_NOT_FOUND` if explicitly supplied and absent or owned by another tenant.
- Returns all 12 keys specified in `docs/development/DEV-33/API_SEAMS.md`:
  - `tenant_id`, `community_id`, `resource_id`, `resource_policy_version`, `moderation_version`
  - `resources`, `signals` (filtered by `tenant_id` & `resource_id`), `restrictions` (all `entry.restrictions` for `tenant_id` & `resource_id` with dimensions & RFC3339 timestamps), `external_facts` (filtered by `tenant_id` & `resource_id`)
  - `effective_subjects`: evaluates `effective::evaluate_effective_subject(...)` for every distinct `subject_id` across `signals`, `restrictions`, `external_facts`, and optional `input.subject_id`
  - `audit_log` (tenant-scoped, append order / newest last) and `permitted_actions` (`authz::permitted_actions_for_subject`)

---

## 2. Unit Tests & Static Verification

- **`owner_and_mod_receive_complete_seeded_projection_with_policy_version_and_subjects`:** verifies seeded projection for owner & moderator, bumped `resource_policy_version = 3`, 4 seeded signals, 1 active `SPAM` restriction, 1 seeded external deny fact, 6 distinct evaluated `effective_subjects`, zero `proj-beta` leakage, and 3 `permitted_actions`.
- **`member_rejected_403_foreign_rejected_404_and_foreign_resource_rejected_404`:** verifies `403 FORBIDDEN` for active `proj-alpha` member lacking `moderation.read`, `404 NOT_FOUND` for `subj-dev25-foreign` on `proj-alpha`, and `404 RESOURCE_NOT_FOUND` for cross-tenant `res-beta-1` request.
- **Static audit:** LF-only (`0` CR), `0` tabs, `0` non-ASCII/Cyrillic bytes in `projection.rs`, balanced Rust delimiters, Rust 1.85.0 / edition 2024 clean (`0` let-chains, `0` `let gen`, `0` ambient `Utc::now()`/`Local::now()`), strictly 2 exclusive S4 files, zero subagents.

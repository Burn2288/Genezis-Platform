# DEV-31 Stream 4 (`s4`) Report — Spaces Catalog, Interests & Projection (`FC-SPACE-INTEREST` + `FC-SPACE-RESOURCE-GUARD`)

- **Branch:** `s4-dev31`
- **Base Commit:** `8bc17d86803a848cb44d30f569dad8abaa809395` (`DEV-31 Wave 1`)
- **Exclusive Owned Files (2):**
  1. `crates/runtime/src/core_ops/spaces/catalog.rs`
  2. `docs/development/DEV-31/stream-4/REPORT.md`

---

## 1. Implementation Summary (`crates/runtime/src/core_ops/spaces/catalog.rs`)

Preserved all 3 exact Wave 1 public signatures expected by `spaces/mod.rs`:
- `handle_spaces_list(authority, entry, access_queue, spaces, ctx, req_val)`
- `handle_spaces_interest(authority, spaces, ctx, req_val)`
- `handle_spaces_projection(authority, onboarding, entry, access_queue, spaces, ctx, req_val)`

### `handle_spaces_list` (`CR-03.spaces.list.v1`)
- Enforces `ensure_not_bootstrap` and role-free `authz::require_space_capability(..., SpaceCapability::SpaceList, ctx.now_secs)` (`404 NOT_FOUND` on foreign tenants, `403 FORBIDDEN` when capability is absent).
- Supports Frozen D2 `input.page.{limit, cursor}` pagination (`1..=100`, offset cursor `off:<n>`) plus filters (`community_id`, `kind`, `interest_tag`/`tag`, `query`) with strict `tenant_id` isolation (`proj-beta` never leaks into `proj-alpha`).
- Enriches every catalog item with all Frozen D2 required fields (`resource_id`, `name`, `kind`, `grant_state`, `external_state`) and UI metadata (`tenant_id`, `community_id`, `description`, `acl_scope`, `navigation_only`, `interest_tags`, `parent_resource_id`, `topic_thread_id`, `topic_link`, `starter_included`, `starter_default`, `matched_interests`, `recommended`, `effective_grant_state`, `effective_grant_id`, `observation_state`, `eligible_for_request`), returning both `items` and `spaces` alongside `next_cursor` and `total`.
- Strictly enforces `FORUM_TOPIC` navigation-only boundary (`navigation_only == true`, `grant_state == "NONE"`, `eligible_for_request == false`) and blocking sanctions (`MANUAL`/`SPAM`/`ABUSE` in `EntryControlState` force `eligible_for_request == false`).

### `handle_spaces_interest` (`CR-03.spaces.interest.v1`)
- Enforces `ensure_not_bootstrap`, `SpaceCapability::SpaceList`, tag sanitization (trim + lowercase, dedup, `<= MAX_INTEREST_TAGS`, rejecting empty / `<` / `>` / control chars), pre-mutation idempotency (`check_idempotency` / `store_idempotency`), and optimistic CAS `expected_version` (`409 VERSION_CONFLICT`).
- Persists `MemberInterestRecord` in `spaces.interests`, records `commit_receipt_id` and audit event (`dev31.spaces.interest.v1`), and returns `interest_tags`, `version`, `recommended_space_ids` (grantable spaces), `recommended_topics` (navigation-only topics), and `commit_receipt_id`.

### `handle_spaces_projection` (`CR-03.spaces.projection.v1`)
- Enforces `ensure_not_bootstrap` and `SpaceCapability::SpaceList`; inspecting another `subject_id` requires `GrantRead` or `AccessManage` (`403 CROSS_SUBJECT_PROJECTION_FORBIDDEN` otherwise).
- Returns unified read-only workspace snapshot (`tenant_id`, `community_id`, `target_subject_id`, `starter_policy`, `policies`, `selected_interests`, `member_interests`, `available_interest_tags`, `spaces`, `grants` with separate `operation_state` & `observation_state` from `admission_bridge::observe_resource_presence`, `pending_access_requests`, `pinned_starter` / `pinned_admission`, `has_blocking_sanction`, `onboarding_submission`, `permitted_actions`, and `metadata: { TELEGRAM_LIVE_GUI_NOT_RUN: true }`).

---

## 2. Unit Tests & Static Verification

- **`list_filters_catalog_enforces_forum_topic_nav_only_and_tenant_isolation`:** verifies tenant isolation (`proj-beta` absent), `FORUM_TOPIC` navigation-only (`grant_state == "NONE"`, `eligible_for_request == false`), seeded `GRANTED` vs `external_state == "UNKNOWN"`, `kind`+`query` filtering, and `404` foreign tenant denial.
- **`interest_save_normalizes_matches_replays_idempotently_and_enforces_cas`:** verifies trim/lowercase/dedup normalization, `recommended_space_ids` vs `recommended_topics` separation, idempotent read-only replay, `409 VERSION_CONFLICT` on stale CAS, and catalog tag matching.
- **`projection_enforces_cross_subject_authz_blocking_sanctions_and_pinned_starter`:** verifies `403` cross-subject denial for members, `GrantRead` moderator inspection of `subj-dev31-legacy` pinned rev 1 starter, and active `MANUAL` sanction setting `has_blocking_sanction == true` & `eligible_for_request == false`.
- **Static audit:** LF-only (`0` CR), `0` tabs, balanced delimiters, Rust 1.85.0 / edition 2024 clean (`0` let-chains, `0` `let gen`, `0` ambient `Utc::now()`/`Local::now()`), verified 6-arg `authz` signature parity against `spaces/authz.rs`, strictly 2 exclusive S4 files, zero subagents.

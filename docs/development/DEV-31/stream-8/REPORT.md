# DEV-31 Stream 8 (`s8`) Report — Admission Bridge (`admission_bridge.rs`)

- **Level:** `FUNCTIONAL_TEST` (`audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`)
- **Branch:** `s8-dev31`
- **Base Commit (Wave 1):** `8bc17d86803a848cb44d30f569dad8abaa809395`
- **Exclusive Owned Files Modified/Created:**
  1. `crates/runtime/src/core_ops/spaces/admission_bridge.rs`
  2. `docs/development/DEV-31/stream-8/REPORT.md`

## Summary of Implementation

Implemented the DEV-31 Wave 2 admission bridge in `crates/runtime/src/core_ops/spaces/admission_bridge.rs`, preserving the exact three public function signatures wired in `crates/runtime/src/core_ops/browser_session.rs` and removing `#![allow(dead_code, unused_variables)]`:

1. **`issue_starter_grants_on_approval(spaces, entry, access_queue, decision_envelope, now_secs) -> Vec<String>`**
   - Extracts approval context from both wrapped `{ "result": { ... } }` envelopes (matching `CR-07.request.decide.v1` / `CR-07.request.override.v1` closed D2 results combined with `AccessQueueState` lookup) and flat/nested approval payloads (supporting `CR-06` auto-approve and direct calls).
   - Returns `Vec::new()` immediately for non-approval decisions/states (`DECLINE`, `DECLINED`, `PENDING`, `CANCELLED`, `EXPIRED`).
   - Enforces a fail-closed active sanction guard: any in-force, non-expired `RestrictionCause::{Manual, Spam, Abuse}` in `EntryControlState` for `(tenant_id, subject_id)` blocks grant issuance and is never lifted.
   - For `AccessRequestKind::Join`: enforces immutable approval-time policy pinning via `spaces.pinned_admissions` (`SpacesState::subject_community_key`). If already pinned, returns `Vec::new()` without overwriting the existing revision pin or issuing grants from newer revisions. Otherwise reads `spaces.current_policy(&community_id)` (`Published` + matching `tenant_id`), skips missing/foreign/`navigation_only`/`SpaceKind::ForumTopic` resources, creates non-duplicate `AccessGrantRecord`s (`source_policy_id`, `source_policy_revision`, `source_request_id`, honest `observation_state` from `observe_resource_presence`) + linked `EntryOperationRecord`s (`Queued`, honest `telegram_observation`), records audit events, and persists `PinnedStarterGrantSummary`.
   - For `AccessRequestKind::Additional`: validates target resource belongs to `tenant_id` and is not `navigation_only`/`ForumTopic`, avoids duplicate active grants, issues a single `AccessGrantRecord` + linked `EntryOperationRecord`, and leaves `spaces.pinned_admissions` untouched.

2. **`attach_grants_to_self_projection(spaces, entry, subject_id, req_val, projection_envelope)`**
   - Supports both `{ "result": { ... } }` wrapped envelopes (as produced by `CR-04.onboarding.projection.v1`) and flat JSON objects; skips non-`SELF` views (`EDITOR`, `ANALYTICS`).
   - Resolves `tenant_id` and `community_id` preferring explicit fields in `req_val` and `projection_envelope` (falling back to `"proj-alpha"` / `"comm-alpha"` only when omitted).
   - Attaches `access_grants` (deterministic sort across `GRANTED`/`REVOKED`/`EXPIRED`, with `grant_id`, `resource_id`, `resource_name`, `kind`, `state`, `reason`, `source_policy_id`, `source_policy_revision`, live `observation_state`, `updated_at_secs`, etc.), `starter_policy_pin`, and `initial_spaces_summary` (`policy_id`, `policy_revision`, `starter_count`, `active_grants_count`, `revoked_grants_count`, `expired_grants_count`) onto the projection target and mirrors onto nested `self` when present.
   - Updates `grant_state` when grants exist (`GRANTED` / `REVOKED` / `EXPIRED`) while strictly preserving all existing keys and never modifying `telegram_observation` or `membership_observation`.

3. **`observe_resource_presence(entry, tenant_id, resource_id, subject_id) -> &'static str`**
   - Reads strictly from `EntryControlState::latest_episode_for_subject` (with `DiscussionGroup` fallback on `discussion_member_observed` when `telegram_observation` is `Unknown`).
   - Returns `"PRESENT"` only when confirmed by an actual `EntryEpisodeRecord` on that `(tenant_id, resource_id, subject_id)`, `"ABSENT"` when explicitly observed absent, and `"UNKNOWN"` otherwise. Never infers `"PRESENT"` from local `GRANTED` or `APPROVED` state.

## Inline Unit Tests Added

Added 4 unit tests in `admission_bridge::tests`:
- `approve_pins_rev1_starter_grants_and_rev2_does_not_mutate_rev1_pin`
- `decline_produces_zero_grants_and_forum_topic_never_gets_grant`
- `active_manual_sanction_blocks_starter_grants_and_is_not_lifted`
- `self_projection_includes_grants_pin_states_and_honest_presence_without_altering_observation`

## Verification

- Static verification in local Windows worktree (`cargo`/`rustc` not installed locally; full compilation and test execution run in Wave 3B / Linux CI):
  - Strictly owned files only (`admission_bridge.rs`, `stream-8/REPORT.md`).
  - LF-only line endings (`0` CR), `0` tabs.
  - Rust 1.85.0 (edition 2024) checks: `0` let-chains (`if let ... &&`), `0` `let gen` identifiers, `0` `Utc::now()`/`Local::now()`/`SystemTime::now()` calls, `0` `#![allow(dead_code, unused_variables)]`, balanced delimiters, all 3 required public exports present.

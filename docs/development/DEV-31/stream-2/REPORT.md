# DEV-31 Wave 2 — Stream 2 (`s2`) Report

- **Stream:** `s2` (`FC-SPACE-STARTER` — `CR-01.initial_spaces.publish.v1` & `CR-01.initial_spaces.read.v1`)
- **Branch:** `s2-dev31` (based cleanly on DEV-31 Wave 1 commit `8bc17d86803a848cb44d30f569dad8abaa809395`, tree `71b151dbcacfb2bf5b0dc600c3724503b2862035`)
- **Governance Level:** `FUNCTIONAL_TEST` (`production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`)
- **Delegation Compliance:** Executed personally by `s2` using non-agent tools only (zero subagents, zero nested swarms).

## 1. Owned Files Modified / Created

Strictly limited to the 2 exclusive files assigned in `docs/development/DEV-31/OWNERSHIP.md` and Board `#473`:

1. `crates/runtime/src/core_ops/spaces/policy.rs` (MODIFIED — full `CR-01.initial_spaces.publish.v1` & `CR-01.initial_spaces.read.v1` implementation + unit tests preserving exact Wave 1 `pub` function signatures)
2. `docs/development/DEV-31/stream-2/REPORT.md` (NEW — this report)

Zero out-of-scope files were modified (`spaces/{model,mod,authz,catalog,grants,admission_bridge}.rs`, `browser_session.rs`, `Cargo.*`, `vendor/*`, `docs/d2/v2/*` untouched).

## 2. Implementation Summary (`spaces/policy.rs`)

### `handle_initial_spaces_publish` (`CR-01.initial_spaces.publish.v1`)
- Strictly conforms to Frozen D2 `docs/d2/v2/schemas/CR-01.initial_spaces.publish.v1.schema.json` (`#[serde(deny_unknown_fields)]`, closed result `{ community_id, policy_id, policy_revision, version, state: "PUBLISHED", initial_space_ids }` matching `docs/development/DEV-31/API_SEAMS.md` §2.1).
- Enforces `ensure_not_bootstrap(ctx)` (`403`), tenant scope (`SpaceWireScope::require_tenant_scope()`), optional `community_id` fallback (`proj-alpha -> comm-alpha`, `proj-beta -> comm-beta`, or `spaces`/`onboarding`/`entry` lookup), non-empty deduplicated `initial_space_ids` (`1..=100`).
- Enforces role-free `authz::require_space_capability(authority, spaces, &tenant_id, ctx.subject_id, SpaceCapability::CommunityInitialSpacesPublish, ctx.now_secs)` (6-arg Wave 1 `authz.rs` seam; foreign tenants fail closed with `404`, non-publish roles with `403`).
- Runs pre-mutation idempotency (`check_idempotency` / `store_idempotency`) before CAS and Step-Up consumption.
- Validates every space in `initial_space_ids` exists in `(tenant_id, community_id)` (`404` on missing/cross-tenant) and strictly rejects any `navigation_only` / `SpaceKind::ForumTopic` space with `409 INVALID_STATE` (`FORUM_TOPIC_NOT_GRANTABLE`) BEFORE consuming Step-Up proof.
- Enforces CAS on `expected_policy_revision` and `expected_version` (`409 VERSION_CONFLICT`) BEFORE consuming Step-Up proof.
- Enforces missing Step-Up proof -> `403 STEP_UP_REQUIRED` and consumes single-use intent-bound proof via `verify_and_consume_spaces_step_up(..., "CR-01.initial_spaces.publish.v1", Some(&community_id), false)` (`409 STEP_UP_PROOF_ALREADY_CONSUMED` on replay).
- Marks previous active policy `PolicyRevisionState::Superseded` (`superseded_at_secs = Some(ctx.now_secs)`), inserts new `InitialSpacePolicyRecord` (`policy_revision = prev + 1`, `version = 1`, `state = Published`), updates `spaces.current_policy_by_community` and `onboarding.communities`, and records `record_commit_receipt` + `push_audit_event`.
- **Critical Non-Retroactivity Invariant:** NEVER modifies `spaces.pinned_admissions` or existing `AccessGrantRecord`s of prior entrants (`subj-dev31-legacy` on rev 1 stays byte-for-byte untouched).

### `handle_initial_spaces_read` (`CR-01.initial_spaces.read.v1`)
- Strictly conforms to Frozen D2 `docs/d2/v2/schemas/CR-01.initial_spaces.read.v1.schema.json` (`#[serde(deny_unknown_fields)]`, `dependentRequired` on `(initial_space_policy_id, initial_space_policy_revision)`, closed 12-field result `{ community_id, policy_id, policy_revision, community_version, state, initial_space_ids, resource_id, resource_name, entry_policy_id, entry_policy_revision, entry_mode, protection_mode }` matching `docs/development/DEV-31/API_SEAMS.md` §2.2; expanded `starter_spaces` / historical `policies` catalog lives on `CR-03.spaces.projection.v1` per `API_SEAMS.md` §2.6).
- Enforces `authz::require_space_capability(..., SpaceCapability::CommunityInitialSpacesRead, ctx.now_secs)` and tenant isolation (`404` on foreign tenant, `403` on member without read capability).
- Supports reading either the current active `PUBLISHED` policy or an explicit historical `(policy_id, policy_revision)` (`SUPERSEDED`).

### Unit Tests (`#[cfg(test)] mod tests`)
1. `publish_enforces_step_up_single_use_and_preserves_legacy_pinned_admissions` — verifies `403 STEP_UP_REQUIRED` without proof, rev 2 publish with Step-Up superseding rev 1 while leaving `subj-dev31-legacy` pinned admission & `GRANT_ALPHA_LEGACY_1` byte-for-byte untouched, idempotent replay, and `409 STEP_UP_PROOF_ALREADY_CONSUMED` on proof reuse.
2. `publish_rejects_forum_topic_non_publish_role_cas_conflict_and_foreign_tenant` — verifies moderator `403`, `ForumTopic` `409 FORUM_TOPIC_NOT_GRANTABLE` preserving Step-Up proof, cross-tenant resource `404`, stale CAS `409 VERSION_CONFLICT` preserving proof, and foreign tenant `404`.
3. `initial_spaces_read_returns_schema_fields_and_enforces_isolation` — verifies all 12 Frozen D2 `CR-01.initial_spaces.read.v1` result fields for authorized moderator, `403` for member, and `404` for foreign owner.

## 3. Verification Summary

- Host environment lacks local `cargo`; full Rust 1.85.0 compilation and unit/functional tests run in Linux CI (`ubuntu-24.04`).
- Local Python static audit verified across both owned files:
  - LF-only (`0` CR bytes) and `0` tabs.
  - Balanced delimiters (`{}`, `[]`, `()`).
  - Zero Rust let-chains (`if let ... &&`), zero reserved `let gen` identifiers, zero ambient `Utc::now()` / `Local::now()`.
  - Exact Wave 1 `pub` function signatures (`handle_initial_spaces_publish`, `handle_initial_spaces_read`) and `authz::require_space_capability` 6-arg call parity verified against `spaces/{mod,model,authz}.rs`.

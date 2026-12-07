# DEV-31 Stream 5 Report (`FC-SPACE-GRANT` + `FC-SPACE-RESOURCE-GUARD`)

- **Stream:** `s5` (Independent Engineering Stream — zero subagents, zero nested AI delegation)
- **Stage / Level:** `FUNCTIONAL_TEST` (`audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`)
- **Branch:** `s5-dev31`
- **Base Commit:** `8bc17d86803a848cb44d30f569dad8abaa809395` (tree `71b151dbcacfb2bf5b0dc600c3724503b2862035`)
- **Normative References:** `docs/d2/v2/schemas/CR-08.grant.{grant,revoke,expire,read,list}.v1.schema.json`, `docs/development/DEV-31/{API_SEAMS.md, OWNERSHIP.md, WORK.md}`

## 1. Exclusive Owned Files Delivered

1. `crates/runtime/src/core_ops/spaces/grants.rs`
2. `docs/development/DEV-31/stream-5/REPORT.md`

No other files (`spaces/mod.rs`, `spaces/model.rs`, `spaces/authz.rs`, `spaces/admission_bridge.rs`, protected paths, `Cargo.*`, `docs/d2/v2/**`) were modified. All 5 public handler signatures (`handle_grant_grant`, `handle_grant_revoke`, `handle_grant_expire`, `handle_grant_read`, `handle_grant_list`) preserved verbatim.

## 2. Implemented Capabilities & Invariants

1. **`handle_grant_grant` (`CR-08.grant.grant.v1`)**
   - Enforces `ensure_not_bootstrap` and fail-closed role-free `authz::require_space_capability(..., SpaceCapability::AccessManage, ctx.now_secs)` (`404` foreign tenant, `403` lacking capability).
   - Pre-mutation idempotency (`check_idempotency` / `store_idempotency`), strict `deny_unknown_fields`, bounded reason (`<= MAX_SPACES_REASON_LEN`, no `<`/`>` or disallowed control chars).
   - **`FC-SPACE-RESOURCE-GUARD`:**
     - Verifies target resource exists in caller's `tenant_id` (`404 NOT_FOUND` on unknown or cross-tenant resource).
     - Rejects `SpaceKind::ForumTopic` / `navigation_only == true` resources with `409 INVALID_STATE` (`FORUM_TOPIC_NOT_GRANTABLE`).
     - Rejects grant issuance when `target_subject_id` has an active `InForce` non-expired `MANUAL` / `SPAM` / `ABUSE` sanction in `EntryControlState` or `Status::Revoked` membership in `AuthorityState` (`409 INVALID_STATE` `ACTIVE_SANCTION_BLOCKS_GRANT`); never lifts any sanction.
     - Rejects duplicate active `SpaceGrantState::Granted` grants for `(tenant_id, resource_id, target_subject_id)` (`409 INVALID_STATE` `GRANT_ALREADY_ACTIVE`) and duplicate `grant_id` (`GRANT_ID_ALREADY_EXISTS`).
   - Creates `AccessGrantRecord` (`state = Granted`, `version = 1`, `source_policy_id = None`, `granted_by = ctx.subject_id`) with honest `observation_state` strictly from `admission_bridge::observe_resource_presence` (never fabricating `PRESENT`), emits durable `EntryOperationRecord` (`Queued`, readable via `CR-10.operation.read.v1`), commit receipt, and audit event, returning exact Frozen D2 result `{ grant_id, version: 1, state: "GRANTED", operation_id }`.

2. **`handle_grant_revoke` (`CR-08.grant.revoke.v1`) & `handle_grant_expire` (`CR-08.grant.expire.v1`)**
   - Enforces `SpaceCapability::AccessManage`, tenant/resource scoping, idempotency, and CAS `expected_version` (`409 VERSION_CONFLICT` with zero mutation).
   - Permits transition strictly from `SpaceGrantState::Granted` -> `Revoked` / `Expired`; double-revoke or re-expire on terminal grants fails closed with `409 INVALID_STATE`.
   - Increments `version += 1` (`>= 2`), records linked `EntryOperationRecord`, commit receipt, and audit event, returning exact Frozen D2 result `{ grant_id, version, state, operation_id }`.

3. **`handle_grant_read` (`CR-08.grant.read.v1`) & `handle_grant_list` (`CR-08.grant.list.v1`)**
   - Enforces cross-tenant isolation (`404 NOT_FOUND` on foreign tenant/grant/resource) and `SpaceCapability::GrantRead` (allowing self-read/self-list of own grants for `SpaceList` holders while denying other subjects' grants with `403 FORBIDDEN`).
   - `handle_grant_read` returns exact Frozen D2 result `{ grant_id, resource_id, state, version, observation_state, observed_at }`.
   - `handle_grant_list` supports `resource_id`, optional `subject_id`, `state`, `community_id`, deterministic newest-first sorting, and cursor pagination (`1..=100`, default `25`), returning exact Frozen D2 result `{ grant_ids, next_cursor }`.

## 3. Unit Tests & Static Verification

6 unit tests added in `crates/runtime/src/core_ops/spaces/grants.rs` (`#[cfg(test)] mod tests`):
- `forum_topic_grant_issuance_is_rejected_with_409_invalid_state`
- `active_manual_sanction_blocks_grant_and_is_never_lifted`
- `grant_revoke_and_double_revoke_enforces_cas_and_409_invalid_state`
- `grant_expire_and_re_expire_enforces_409_invalid_state`
- `idempotency_replay_returns_read_only_and_mismatch_returns_409_conflict`
- `cross_tenant_isolation_and_read_list_permissions_are_enforced`

Local host lacks `cargo`; full build and test execution run in isolated Linux (`ubuntu-24.04`) CI. Local static verification passed: LF-only (`0` CR), `0` tabs, trailing LF, `0` Rust 1.88 let-chains, `0` `let gen`, `0` ambient clock calls, balanced delimiters, exact 5 public signatures & struct field alignment, and `0` unused imports.

# DEV-31 Authoritative API & Module Seams (`crates/runtime/src/core_ops/spaces/`)

All Rust modules must compile under Rust `1.85.0` (edition 2024): ZERO `if let ... && ...` let-chains, ZERO `let gen` identifiers, ZERO ambient `Utc::now()`/`Local::now()` calls (strictly `ctx.now_secs`). Reject `BOOTSTRAP_RESTRICTED` with `403`. Foreign tenants fail closed with `404 NOT_FOUND`.

## 1. Persisted Aggregate (`MfaState::spaces` in `crates/runtime/src/mfa/mod.rs`)

- Add `#[serde(default)] pub(crate) spaces: crate::core_ops::spaces::model::SpacesState`.
- `SpacesState` holds deterministic `BTreeMap` collections:
  - `policies`: `BTreeMap<String, InitialSpacePolicyRecord>` (key: policy_id, or per revision) and `current_policy_by_community: BTreeMap<String, String>`
  - `resources`: `BTreeMap<String, SpaceResourceRecord>` (`APP_SECTION` | `PRIVATE_CHAT` | `CHANNEL` | `FORUM_TOPIC`)
  - `interests`: `BTreeMap<String, MemberInterestRecord>` (`tenant_id|community_id|subject_id`)
  - `grants`: `BTreeMap<String, AccessGrantRecord>` (`GRANTED` | `REVOKED` | `EXPIRED`)
  - `pinned_admissions`: `BTreeMap<String, PinnedStarterGrantSummary>` (`tenant_id|community_id|subject_id`, immutable snapshot of policy revision + granted resource IDs recorded at approval time)
  - `capabilities`: `BTreeMap<String, BTreeSet<SpaceCapability>>`
  - `idempotency`, `commit_receipts`, `audit_events`, `next_seq: u64`

## 2. Closed Frozen D2 Wire Contracts & Projections

1. `CR-01.initial_spaces.publish.v1` (mutation, `STEP_UP`, capability `CommunityInitialSpacesPublish`):
   - Request: `{ request_id, scope: { kind: "TENANT", tenant_id, resource_id? }, input: { community_id, initial_space_ids: string[], expected_policy_revision: int>=1 }, idempotency_key, expected_version: int>=1, security_references?: { proof_id, ... } }`
   - Result: `{ request_id, result: { community_id, policy_id, policy_revision, version, state: "PUBLISHED", initial_space_ids }, correlation_id }`
   - Consumes single-use Step-Up proof via `management_ops::consume_step_up_proof_shared(&mut mgmt, &mut step_up, ...)` atomically in the same UOW! Marks prior active revision `SUPERSEDED`; NEVER overwrites previously pinned admissions or existing `AccessGrantRecord`s!

2. `CR-01.initial_spaces.read.v1` (query, capability `CommunityInitialSpacesRead`):
   - Request: `{ request_id, scope, input: { community_id, initial_space_policy_id?, initial_space_policy_revision? }, security_references? }`
   - Result: `{ request_id, result: { community_id, policy_id, policy_revision, community_version, state ("PUBLISHED"|"SUPERSEDED"), initial_space_ids, resource_id, resource_name, entry_policy_id, entry_policy_revision, entry_mode ("STRICT"|"FLEXIBLE"), protection_mode }, correlation_id }`

3. `CR-03.spaces.list.v1` (query, capability `SpaceList`):
   - Request: `{ request_id, scope, input: { page: { limit?, cursor? } }, security_references? }`
   - Result: `{ request_id, result: { items: [{ resource_id, name, kind ("APP_SECTION"|"FORUM_TOPIC"|"PRIVATE_CHAT"|"CHANNEL"), grant_state ("NONE"|"PENDING"|"GRANTED"|"EXPIRED"|"REVOKED"), external_state ("PRESENT"|"ABSENT"|"UNKNOWN") }], next_cursor }, correlation_id }`
   - `FORUM_TOPIC` never conveys private reading ACL or `GRANTED` access for private resources.

4. `CR-08.grant.grant.v1` / `CR-08.grant.revoke.v1` / `CR-08.grant.expire.v1` (mutations, capability `AccessManage`):
   - Request: `{ request_id, scope, input: { grant_id, resource_id, subject_selector, reason }, idempotency_key, expected_version, security_references? }`
   - Result: `{ request_id, result: { grant_id, version (1 on grant, >=2 on revoke/expire), state ("GRANTED"|"REVOKED"|"EXPIRED"), operation_id }, correlation_id }`
   - Records linked `EntryOperationRecord` (readable via `CR-10.operation.read.v1`); never fabricates `PRESENT` observation; never lifts `MANUAL`/`SPAM`/`ABUSE` sanctions; rejects `FORUM_TOPIC` grant issuance with `409 INVALID_STATE` (`TOPIC_NAVIGATION_ONLY`).

5. `CR-08.grant.read.v1` & `CR-08.grant.list.v1` (queries, capability `GrantRead`):
   - `grant.read`: `{ grant_id }` -> `{ grant_id, resource_id, state ("GRANTED"|"REVOKED"|"EXPIRED"), version, observation_state ("PRESENT"|"ABSENT"|"UNKNOWN"), observed_at }` (`NOT_FOUND` for hidden/other/foreign).
   - `grant.list`: `{ resource_id, page }` -> `{ grant_ids: string[], next_cursor }`.

6. Additional DEV-31 UI & Interest Contracts (consistent closed envelopes):
   - `CR-03.spaces.interest.v1` (mutation, capability `SpaceList`): `{ community_id, interest_tags: string[] }` -> saves member's selected interest tags (`>= 0`, max 16 sanitized tags) for starter/catalog matching.
   - `CR-03.spaces.projection.v1` (query, capability `SpaceList`): `{ community_id?, resource_id? }` -> full read-only UI workspace snapshot (`spaces` catalog with `acl_scope`, `navigation_only`, `starter_default`, `interest_tags`, current & historical `policies`, `member_interests`, `grants` with separate `observation_state` & `operation_state`, pending `access_requests`, `pinned_admission`, and `permitted_actions`).

## 3. Cross-Module Hooks (`browser_session.rs` & `home_projection.rs`)

- When `CR-07.request.decide.v1` or `CR-07.request.override.v1` commits `APPROVE` (inside `handle_access_queue_contract`), call `spaces::admission_bridge::issue_starter_grants_on_approval(&mut locked.state.spaces, &mut locked.state.entry, &locked.state.access_queue, &outcome.envelope, now_secs)` atomically in the same UOW.
- On `CR-04.onboarding.projection.v1` (`SELF`), call `spaces::admission_bridge::attach_grants_to_self_projection(&locked.state.spaces, &locked.state.entry, &session.subject_id, req_val, &mut outcome.envelope)` so `OnboardingStatusView` Row 3 (`AccessGrant`) renders live granted starter/additional spaces alongside `grant_state` while keeping `TelegramMembershipObservation` strictly independent.

## 4. Synthetic Seed Fixtures (`seed_dev31_fixtures`)

Idempotent, preserves DEV-25..30 fixtures verbatim:
- Tenant `proj-alpha`, community `comm-alpha`:
  - `res-alpha-1` (`CHANNEL`/`PRIVATE_CHAT` primary Supergroup), `res-alpha-basic` (`PRIVATE_CHAT`), `res-alpha-app` (`APP_SECTION` — App ACL dashboard), `res-alpha-vip` (`PRIVATE_CHAT` — Private Advisory Chat), `res-alpha-news` (`CHANNEL` — Alpha Announcements Channel), `res-alpha-topic` (`FORUM_TOPIC` — General Forum Topic, `navigation_only=true`).
  - `pol-init-alpha-v1` (rev 1, `PUBLISHED`, `initial_space_ids: ["res-alpha-app", "res-alpha-news"]`).
  - Pre-pinned prior entrant `subj-dev31-legacy` on rev 1 with grant `grant-alpha-legacy-1` (must remain untouched when rev 2 is published!).
  - Standalone grant `grant-alpha-seed-1` on `res-alpha-vip` (`GRANTED`) for `subj-dev25-member` (demonstrating `read`/`list`/`revoke`/`expire` + CAS).
  - Foreign tenant `proj-beta` isolated fixture (`404` boundary).
  - Capabilities for `owner`, `admin`, `moderator`, `member`, `applicant`, `foreign_owner`.

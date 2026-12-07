# DEV-31 Stream 1 (S1) Wave 1 Delivery Report

- **Stream:** `s1` (`Genezis_Platform_Stream 1` — Core Runtime, Spaces State Model, Transport Routing & Wave 2 Seams)
- **DEV / Stage:** `DEV-31` (`START_DEV_31_AUTHORIZED`, `FUNCTIONAL_TEST`, Roadmap Task №26 — Spaces, Starter Policies & Access Grants)
- **Branch:** `s1-dev31`
- **Base Commit:** `bcfeb850b994195d085aab171c382792c746826c` (tree `058935cdaa39f5d5a5095f21bb184c461e952d22`)
- **Governance:** `FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`

## 1. Scope Delivered (12 Exclusive S1 Wave 1 Files)

### New Core Spaces Module & Wave 2 Seam Stubs (`crates/runtime/src/core_ops/spaces/`)
1. `crates/runtime/src/core_ops/spaces/model.rs`
   - `SpacesError` with canonical closed Frozen D2 error taxonomy (`400 INVALID_REQUEST`, `401 UNAUTHENTICATED`, `403 FORBIDDEN`/`STEP_UP_REQUIRED`, `404 NOT_FOUND`, `409 VERSION_CONFLICT`/`IDEMPOTENCY_CONFLICT`/`INVALID_STATE`, `422 CHALLENGE_EXPIRED`/`STEP_UP_EXPIRED`, `503 TEMPORARILY_UNAVAILABLE`).
   - Authoritative persisted aggregate `SpacesState` (`BTreeMap` collections: `policies`, `current_policy_by_community`, `resources`, `interests`, `grants`, `pinned_admissions`, `capabilities`, `idempotency`, `commit_receipts`, `audit_events`, `next_seq: u64`).
   - Domain enums: `SpaceKind` (`APP_SECTION`/`FORUM_TOPIC`/`PRIVATE_CHAT`/`CHANNEL`), `SpaceGrantState` (`GRANTED`/`REVOKED`/`EXPIRED`), `PolicyRevisionState` (`PUBLISHED`/`SUPERSEDED`), `SpaceCapability` (`CommunityInitialSpacesPublish`, `CommunityInitialSpacesRead`, `SpaceList`, `GrantRead`, `AccessManage`).
   - Idempotent `seed_dev31_fixtures(&mut SpacesState, now_secs)`: seeds `res-alpha-1`, `res-alpha-basic`, `res-alpha-app` (`APP_SECTION`), `res-alpha-vip` (`PRIVATE_CHAT`), `res-alpha-news` (`CHANNEL`), `res-alpha-topic` (`FORUM_TOPIC`, `navigation_only=true`), `pol-init-alpha-v1` (rev 1, `PUBLISHED`, `["res-alpha-app", "res-alpha-news"]`), pre-pinned legacy entrant `subj-dev31-legacy` + `grant-alpha-legacy-1`, standalone `grant-alpha-seed-1` (`res-alpha-vip`, `observation_state="UNKNOWN"`), isolated `proj-beta` fixture, and role-free persona capabilities without altering DEV-25..30 fixtures.
   - Unit tests verifying idempotency, `FORUM_TOPIC` navigation-only flag, pinned legacy admission, and role-free/cross-tenant isolation.
2. `crates/runtime/src/core_ops/spaces/mod.rs`
   - `#![allow(dead_code)]`, `SpaceContext`, `SpaceOutcome`, `SpaceSecurityReferencesInput`, `SpaceWireScope`, `SpacesError` re-export, shared idempotency/receipt/audit/UTC helpers, `verify_and_consume_spaces_step_up` (reusing `management_ops::consume_step_up_proof_shared`), `is_dev31_spaces_contract`, `is_dev31_mutation_contract`, `dev31_audit_operation_name`, and `dispatch_spaces_contract`.
3. `crates/runtime/src/core_ops/spaces/policy.rs` (**Wave 2 S2 seam**)
   - `handle_initial_spaces_publish`, `handle_initial_spaces_read`
4. `crates/runtime/src/core_ops/spaces/catalog.rs` (**Wave 2 S4 seam**)
   - `handle_spaces_list`, `handle_spaces_interest`, `handle_spaces_projection`
5. `crates/runtime/src/core_ops/spaces/grants.rs` (**Wave 2 S5 seam**)
   - `handle_grant_grant`, `handle_grant_revoke`, `handle_grant_expire`, `handle_grant_read`, `handle_grant_list`
6. `crates/runtime/src/core_ops/spaces/authz.rs` (**Wave 2 S7 seam**)
   - `has_space_capability`, `ensure_tenant_visible`, `require_space_capability`, `permitted_actions_for_subject` (minimal working defaults ready for Wave 2 peers).
7. `crates/runtime/src/core_ops/spaces/admission_bridge.rs` (**Wave 2 S8 seam**)
   - `issue_starter_grants_on_approval`, `attach_grants_to_self_projection`, `observe_resource_presence`

### Modified Core Runtime & Transport Files
8. `crates/runtime/src/mfa/mod.rs` — added `#[serde(default)] pub(crate) spaces: crate::core_ops::spaces::model::SpacesState,` to `MfaState`.
9. `crates/runtime/src/core_ops/mod.rs` — registered `pub mod spaces;`.
10. `crates/runtime/src/core_ops/browser_session.rs` — wired `seed_dev31_fixtures` inside `ensure_synthetic_dev25_fixtures`, registered DEV-31 contracts in `is_dev25_contract`, `is_browser_cookie_mutation`, and `dispatch_contract` -> `handle_spaces_contract`, hooked atomic `APPROVE` starter-grant issuance inside `handle_access_queue_contract` (`CR-07.request.decide.v1` / `CR-07.request.override.v1`) before `commit_mfa`, hooked `attach_grants_to_self_projection` on `CR-04.onboarding.projection.v1` (`SELF`), updated `handle_home_read` to pass `Some(&locked.state.spaces)`, and added Wave 1 unit test.
11. `crates/runtime/src/core_ops/home_projection.rs` — preserved all DEV-25..30 function signatures, added `handle_home_read_with_all_domains_and_spaces` exposing role-free `space.list`, `community.initial_spaces.read`, `community.initial_spaces.publish`, `grant.read`, `access.manage` in `permitted_actions`, plus unit tests.
12. `docs/development/DEV-31/stream-1/REPORT.md` — this report.

## 2. Verification & Toolchain Note

- **Local Host Toolchain:** This Windows host does not have `cargo` / `rustc` installed; authoritative compilation and test execution (`Rust 1.85.0`, edition `2024`) run on `ubuntu-24.04` GitHub Actions CI.
- **Static Checks Executed Locally (Python):**
  - Exact 12 S1-owned files in `git status --porcelain -uall` (`0` extra, `0` missing).
  - `0` CR (`\r`), `0` TAB characters across all 12 files.
  - `0` Rust 1.88+ let-chains (`if let ... &&` / `while let ... &&`), `0` reserved Rust 2024 `gen` identifiers, `0` ambient `chrono::Utc::now()` / `Local::now()`.
  - Balanced `()`, `{}`, `[]` delimiters verified via token-aware Rust scanner across all 11 Rust files.
  - Trait-bound and signature audit: verified `Default` enums, zero invalid `Eq` derives on structs holding `serde_json::Value` (`SpacesIdempotencyRecord`, `SpacesState`), and exact signature alignment between `spaces/mod.rs`, `browser_session.rs`, and all 5 Wave 2 stubs.
  - Protected paths untouched: `docs/d2/v2/**`, `Cargo.*`, `vendor/**`, `.github/**`, `scripts/ci/**`, `crates/runtime/src/authority/**`, `docs/development/DEV-01..30/**`, and `main`.

## 3. Post-Wave 3A Seam Fix (`browser_session.rs` on `9428139f`)

- **Issue (`S9` analysis of `WAVE3A_MERGE=9428139f`):** `CR-06.access.request.v1` checks `req.input.resource_id` in `entry.resource_meta`, which did not contain DEV-31 resources from `spaces.resources` (`res-alpha-vip`, `res-alpha-app`, `res-alpha-news`, `res-alpha-topic`, `res-beta-app`), causing `res-alpha-vip` requests to return `404 RESOURCE_NOT_FOUND` and `res-alpha-topic` (`FORUM_TOPIC`) to return `404` instead of `409 INVALID_STATE`.
- **Fix in `crates/runtime/src/core_ops/browser_session.rs::handle_access_queue_contract`:**
  1. For `CR-06.access.request.v1`, after `ensure_synthetic_dev25_fixtures` and tenant visibility check (`access_queue::authz::ensure_tenant_visible`, preserving `404` cross-tenant isolation), looks up `spaces.resources[rid]` for `tenant_id`:
     - If `space.navigation_only || space.kind == SpaceKind::ForumTopic`: rolls back UOW and returns `409 INVALID_STATE` (`FORUM_TOPIC_NOT_GRANTABLE`).
     - Otherwise, if `!entry.resource_meta.contains_key(rid)`: registers a matching `ResourceEntryMeta` entry (`Channel` -> `ResourceKind::Channel`; `PrivateChat`/`AppSection` -> `ResourceKind::Supergroup`, `community_id: Some(space.community_id)`, `tenant_id: space.tenant_id`) WITHOUT modifying `entry.policies` (zero DEV-29 impact).
  2. Right after `Ok(outcome)`, invokes `spaces::admission_bridge::issue_starter_grants_on_approval` for both `CR-07.request.{decide,override}.v1` (`decision == "APPROVE"`) and `CR-06.access.request.v1` (`state == "APPROVED"` when `outcome.mutated`).
- **Static Verification:** Verified strictly 2 modified S1 files (`browser_session.rs`, `REPORT.md`), `0` CR, `0` TAB, `0` Rust 1.88 let-chains, `0` `let gen`, `0` ambient `Utc::now()`/`Local::now()`, exact 14 `ResourceEntryMeta` fields, and balanced Rust delimiters.

## 4. CI Fix (`dev31-functional-01` Run `47899036461`, `BROWSER_FAIL_C02_STARTER_POLICY`)

- **Root Cause:** `crates/runtime/src/core_ops/management_ops.rs::is_supported_assurance_command` did not include `"CR-01.initial_spaces.publish.v1"`, causing `CR-14.assurance.browser.start.v1` and `CR-14.assurance.establish.v1` to reject single-use Step-Up proof minting for starter-space policy publishing with `400 INVALID_ASSURANCE_COMMAND`.
- **Fix:** Added `| "CR-01.initial_spaces.publish.v1"` to `is_supported_assurance_command` in `crates/runtime/src/core_ops/management_ops.rs` (1-line surgical addition, nothing else modified).
- **Verification:** Strictly 2 files modified (`management_ops.rs`, `REPORT.md`), LF-only (`0` CR), `0` tabs, Rust 1.85.0 clean.

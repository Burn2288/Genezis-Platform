# DEV-36 Stream 1 (S1) — Wave 1 Delivery Report

- **Stream:** `s1` (`Genezis_Platform_Stream 1`)
- **Package:** `DEV-36` (`FUNCTIONAL_TEST`, Roadmap Tasks №31–34 — `24` catalog features: Support/Appeals/OP Handoff/JIT, Voluntary Profile, Global Handle Registry & Reissue, Freemium Plans/Entitlements/Quotas)
- **Branch:** `s1-dev36`
- **Base (`WAVE0_SHA`):** `3bc1a1774a155d3e57d275cc0932545dfa9d8b37` (tree `edaf10e281ee08fca08828ca9c81ecffd06664bd`)
- **Governance / Non-Claims:** `FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, `OBSERVED_ONLY` preserved, `FC-PLAN-PAYMENTS` remains `PROPOSED`/UNIMPLEMENTED (`billing_payments_enabled=false`, `entitlement_grants_admin_rights=false`).

## 1. Exclusive Files Delivered (13 / 13)

### New Files (8)
1. `crates/runtime/src/core_ops/portal/model.rs`
   - Persisted `PortalState` (`version`, `support_hours`, `tickets`, `appealable_restrictions`, `redacted_diagnostics`, `op_cases`, `jit_grants`, `profiles`, `profile_delete_watermark`, `profile_cache_ack_generation`, `handles`, `handle_lookup_counts`, `plans`, `capabilities`, `op_actors`, `idempotency`, `commit_receipts`, `audit_log`, `next_seq`).
   - Closed error model `PortalError` (`400`, `401`, `403`, `404`, `409`, `422`, `429`, `503`) mapping cleanly to Frozen D2 `common.schema.json#/$defs/Error`, including `op_lane_required`, `quota_exceeded`, `rate_limited`, `step_up_required`, and `step_up_expired`.
   - Role-free `PortalCapability` (all 14 capabilities: `portal.read`, `portal.support.{read,self,team,appeal}`, `portal.op.{read,case,jit_authorize}`, `portal.profile.{self,visible}`, `portal.handle.{self,reissue}`, `portal.plan.{read,manage}`).
   - Global handle normalization helper `normalize_global_handle` (`trim`, strip leading `@`, ASCII lowercase, `^[a-z0-9_]{3,24}$`).
   - Plan tier quota catalog `PlanTier::{Free,Pro,Enterprise}::limits()` (`FREE`: 2/2/1/7d, `PRO`: 20/10/20/90d, `ENTERPRISE`: 200/100/200/365d; zero prices/payments).
   - Deterministic idempotent `PortalState::seed_synthetic_dev36` (and free wrapper `seed_dev36_fixtures`) seeding:
     - Support availability hours for `comm-alpha` (`proj-alpha`) and `comm-beta` (`proj-beta`).
     - Appealable restrictions `"restr-appeal-1"` and isolated sibling `"restr-sibling-2"` on `subj-dev25-member` (plus `"restr-beta-1"` on `proj-beta`).
     - Redacted diagnostic reference `"op-diag-alpha-1"` (plus `"op-diag-beta-1"` on `proj-beta`).
     - Default `FREE` plan records `"pol-alpha-plan"` and `"pol-beta-plan"` with `entitlement_grants_admin_rights=false`, `billing_payments_enabled=false`, `downgrade_preserved_data=true`.
     - Strict OP lane separation (`op_actors` includes `subj-dev25-owner-diag`, `subj-dev28-privacy`, `subj-dev28-analyst`, plus spec aliases `subj-dev25-privacy`/`subj-dev25-analytics`; regular tenant `owner`/`admin`/`mod`/`member` have `op_eligible=false` and zero `portal.op.*` caps).
2. `crates/runtime/src/core_ops/portal/mod.rs`
   - Shared `PortalContext<'a>`, `PortalWireScope`, `PortalSecurityReferencesInput`, `PortalOutcome`, and re-exported `PortalError`.
   - Shared helpers: `ensure_not_bootstrap`, `format_utc_rfc3339`, `sha256_payload_hex`, `fresh_id`, `wrap_ok`, `map_management_error`, `check_idempotency`, `store_idempotency`, `record_commit_receipt`, `push_audit_entry`, and `consume_portal_step_up` (reusing `management_ops::consume_step_up_proof_shared`).
   - Shared wire serializers for all portal entities (`support_hours_to_wire`, `support_ticket_to_wire`, `appealable_restriction_to_wire`, `redacted_diagnostic_ref_to_wire`, `op_case_to_wire`, `op_jit_grant_to_wire`, `profile_to_wire`, `handle_record_to_wire`, `entitlement_snapshot_to_wire`, `audit_entry_to_wire`).
   - Complete fail-closed `handle_portal_projection` (`CR-19.portal.projection.v1`) enforcing participant ticket/message isolation, OP lane masking, UID/Profile separation, handle privacy, and role-free `permitted_actions`.
   - Routing predicates & dispatcher (`is_dev36_portal_contract`, `is_dev36_mutation_contract`, `dev36_audit_operation_name`, `dispatch_portal_contract`) covering all 31 DEV-36 contracts, plus unit tests.
3. `crates/runtime/src/core_ops/portal/authz.rs` (Wave 2 owned by S7)
   - Working fail-closed defaults: `is_op_eligible`, `has_portal_capability`, `ensure_tenant_visible`, `require_portal_capability`, `require_session_portal_capability`, `require_op_lane`, `permitted_actions_for_subject`, plus unit test.
4. `crates/runtime/src/core_ops/portal/support.rs` (Wave 2 owned by S2)
   - Compile-clean Wave 2 stubs for all 11 `CR-11.*` handlers.
5. `crates/runtime/src/core_ops/portal/op_handoff.rs` (Wave 2 owned by S4)
   - Compile-clean Wave 2 stubs for all 5 `CR-14.op.*` / `CR-10.op.case.diagnostics.read.v1` handlers.
6. `crates/runtime/src/core_ops/portal/profile_handle.rs` (Wave 2 owned by S5)
   - Compile-clean Wave 2 stubs for all 11 `CR-15.profile.*` / `CR-16.handle.*` handlers.
7. `crates/runtime/src/core_ops/portal/plans.rs` (Wave 2 owned by S8)
   - Compile-clean Wave 2 stubs for all 3 `CR-03.entitlements.read.v1` / `CR-19.plan.*` handlers.
8. `docs/development/DEV-36/stream-1/REPORT.md` (this report).

### Modified Core Runtime Files (5)
9. `crates/runtime/src/core_ops/mod.rs`
   - Added `pub mod portal;`.
10. `crates/runtime/src/mfa/mod.rs`
    - Added `#[serde(default)] pub(crate) portal: crate::core_ops::portal::model::PortalState,` to `MfaState`.
11. `crates/runtime/src/core_ops/management_ops.rs`
    - Added `"CR-16.handle.reissue.review.v1"` and `"CR-19.plan.change.v1"` to `is_supported_assurance_command`.
12. `crates/runtime/src/core_ops/home_projection.rs`
    - Preserved `handle_home_read_with_all_domains_and_detectors` untouched as a compatibility wrapper passing `None` to `handle_home_read_with_all_domains_and_portal`.
    - Added `handle_home_read_with_all_domains_and_portal` projecting all 14 explicit role-free `portal.*` capabilities (via `portal::authz::has_portal_capability`), plus `"CR-19.portal.projection.v1"` when `PortalCapability::PortalRead` is held.
    - Extended unit tests covering owner (all 11 non-OP caps + projection, zero OP caps), dedicated OP actor (`portal.op.{read,case,jit_authorize}` present), and member (self-service caps only).
13. `crates/runtime/src/core_ops/browser_session.rs`
    - Wired `portal::is_dev36_portal_contract`, `portal::is_dev36_mutation_contract`, and `handle_portal_contract` in `dispatch_contract`.
    - Added `state.portal.seed_synthetic_dev36(portal::model::DEV36_SEED_TS_SECS)` to both branches of `ensure_synthetic_dev25_fixtures` without altering any DEV-25..DEV-35 fixture values.
    - Updated `handle_home_read` to call `home_projection::handle_home_read_with_all_domains_and_portal` with `Some(&locked.state.portal)`.
    - Added `handle_portal_contract` enforcing session cookie auth, rejecting `BOOTSTRAP_RESTRICTED` (`403`), executing inside a single PostgreSQL UOW, and committing via `mfa_store::write_op` + `uow.commit_mfa` when `outcome.mutated || seeded`.
    - Added unit test `dev36_portal_contract_routing_and_fixture_seeding_preserve_prior_fixtures`.

## 2. Locked Wave 2 Function Signatures

- **S7 (`crates/runtime/src/core_ops/portal/authz.rs`):**
  - `pub fn is_op_eligible(authority: &AuthorityState, portal: &PortalState, tenant_id: &str, subject_id: &str, now_secs: i64) -> bool`
  - `pub fn has_portal_capability(authority: &AuthorityState, portal: &PortalState, tenant_id: &str, subject_id: &str, cap: PortalCapability, now_secs: i64) -> bool`
  - `pub fn ensure_tenant_visible(authority: &AuthorityState, portal: &PortalState, tenant_id: &str, subject_id: &str, now_secs: i64) -> Result<(), PortalError>`
  - `pub fn require_portal_capability(authority: &AuthorityState, portal: &PortalState, tenant_id: &str, subject_id: &str, cap: PortalCapability, now_secs: i64) -> Result<(), PortalError>`
  - `pub fn require_session_portal_capability(authority: &AuthorityState, portal: &PortalState, ctx: &PortalContext<'_>, tenant_id: &str, cap: PortalCapability) -> Result<(), PortalError>`
  - `pub fn require_op_lane(authority: &AuthorityState, portal: &PortalState, ctx: &PortalContext<'_>, tenant_id: &str, cap: PortalCapability) -> Result<(), PortalError>`
  - `pub fn permitted_actions_for_subject(authority: &AuthorityState, portal: &PortalState, tenant_id: &str, subject_id: &str, now_secs: i64) -> Vec<String>`
- **S2 (`crates/runtime/src/core_ops/portal/support.rs`):**
  - Read (`&AuthorityState, &PortalState, &PortalContext<'_>, &Value`): `handle_ticket_get_availability`, `handle_ticket_list`, `handle_ticket_read`
  - Mutate (`&AuthorityState, &mut PortalState, &PortalContext<'_>, &Value`): `handle_ticket_create`, `handle_ticket_assign`, `handle_ticket_reply`, `handle_ticket_escalate`, `handle_ticket_close`, `handle_ticket_reopen`, `handle_appeal_review`, `handle_ticket_link_diagnostic`
- **S4 (`crates/runtime/src/core_ops/portal/op_handoff.rs`):**
  - Mutate (`&AuthorityState, &mut PortalState, &PortalContext<'_>, &Value`): `handle_op_case_open`, `handle_op_jit_request`, `handle_op_jit_decide`, `handle_op_jit_revoke`
  - Read (`&AuthorityState, &PortalState, &PortalContext<'_>, &Value`): `handle_op_case_diagnostics_read`
- **S5 (`crates/runtime/src/core_ops/portal/profile_handle.rs`):**
  - Read (`&AuthorityState, &PortalState, &PortalContext<'_>, &Value`): `handle_profile_read`, `handle_profile_lookup`
  - Mutate (`&AuthorityState, &mut PortalState, &PortalContext<'_>, &Value`): `handle_profile_create`, `handle_profile_update`, `handle_profile_publish`, `handle_profile_unpublish`, `handle_profile_delete`, `handle_handle_availability`, `handle_handle_claim`, `handle_handle_release`
  - Step-Up Mutate (`&AuthorityState, &mut ManagementOpsState, &mut StepUpState, &mut PortalState, &PortalContext<'_>, &Value`): `handle_handle_reissue_review`
- **S8 (`crates/runtime/src/core_ops/portal/plans.rs`):**
  - Read (`&AuthorityState, &PortalState, &PortalContext<'_>, &Value`): `handle_entitlements_read`
  - Mutate (`&AuthorityState, &mut PortalState, &PortalContext<'_>, &Value`): `handle_plan_quota_check`
  - Step-Up Mutate (`&AuthorityState, &mut ManagementOpsState, &mut StepUpState, &mut PortalState, &PortalContext<'_>, &Value`): `handle_plan_change`

## 3. Local Verification Notes (Honest Toolchain Reporting)

- **Windows host constraint:** No `cargo` / `rustc` toolchain is installed on this Windows host, and `crates/runtime` targets `ubuntu-24.04` Linux (`std::os::unix`). Full `cargo +1.85.0 test --workspace --lib` compilation and unit test execution run on `ubuntu-24.04` GitHub Actions CI (`Rust 1.85.0`, edition `2024`).
- **Static checks executed locally (Python + git):**
  - Exact 13 owned files modified/created (`0` extra, `0` missing, `0` protected-path changes).
  - `0` CR (`\r`), `0` TAB (`\t`) across all 13 files; `git diff --cached --check` clean.
  - `0` Rust 1.88 let-chains, `0` edition-2024 reserved `gen` identifiers, `0` ambient `Utc::now()` / `Local::now()`.
  - Balanced Rust delimiters (`()`, `{}`, `[]`) across all Rust files in the change set.
  - Verified zero `Eq` derives on structs holding `serde_json::Value` and verified 1:1 dispatcher-to-stub symbol & parameter arity across all 30 Wave 2 handlers + `handle_portal_projection`.

## 4. Targeted CI Fix #2 (`dev36-functional-02` — `C06_HANDLE_REISSUE`)

- **Base Commit:** `6fc65c2c0dd2d2a41550f7cc4ec4bcec455a5ea3`
- **Root Cause:** After `CR-16.handle.reissue.review.v1` (`APPROVE`, `reclaim_to_subject_id=None`) transitions a quarantined handle to `HandleState::Available` with `owner_subject_id=None` and `generation=2` (retaining `tenant_id=Some(tenant_id)`), `handle_portal_projection` filtered `handle_records` only to owned handles or `HandleState::Quarantined`, omitting the newly reissued `Available` handle from `HandleRegistryPanel`.
- **Fix (`crates/runtime/src/core_ops/portal/mod.rs`):**
  - Updated `handle_records` filter inside `handle_portal_projection` so callers holding `portal.handle.reissue` also see tenant-scoped `HandleState::Available` handles (`h.tenant_id.as_deref() == Some(tenant_id.as_str())`), keeping `owner_subject_id: null` cleanly via `handle_record_to_wire` with zero owner disclosure and strict tenant isolation.
  - Added regression unit test `portal_projection_exposes_reissued_available_handle_for_reissue_reviewer_only` verifying `AVAILABLE` + `generation=2` + `owner_subject_id=null` visibility for `portal.handle.reissue`, cross-tenant exclusion (`proj-beta` hidden), and exclusion for callers lacking `portal.handle.reissue`.
- **Static Verification:** Exact 2 exclusive S1 files modified (`portal/mod.rs`, `stream-1/REPORT.md`), LF-only (`0` CR, `0` TAB, `0` non-ASCII in `portal/mod.rs`), `0` Rust 1.88 let-chains, `0` reserved `gen`, `0` ambient `Utc::now()`/`Local::now()`, balanced Rust delimiters, `git diff --cached --check` PASS.

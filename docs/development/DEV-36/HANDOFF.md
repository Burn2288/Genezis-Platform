# DEV-36 Engineering Handoff (`FUNCTIONAL_TEST`)

- **Status:** `READY_FOR_DEV_36_INDEPENDENT_AUDIT` (`engineering_progress=100`, `acceptance_progress=0` pending Chief Auditor #9)
- **Feature Package:** Support & Appeals + Voluntary Profile & Global Handle + Freemium Plans & Quotas + Owner Test Stand Guide (`Tasks 31-34`: `24/24` accepted catalog features)
- **Level:** `FUNCTIONAL_TEST` (demonstration testbed; NOT production-hardened)
- **Swarm:** `РОЙ V3.0 — ROOT + S1–S10`
- **Working Branch:** `dev/dev-36-support-profile-plans`
- **Base (`DEV-35` Accepted Delivery):** `f251661d822f43ad8ea965f4f8c8c3cff80f83f1` (tree `937b9708864c47bd26c0f5a395a1ce80f2186c4b`)
- **Untouched Main (`origin/main`):** `1d9090ed98b37630329c80ed2a1b2d8ae56e9062`
- **Tested Source (`CI`):** `5709af8c2c622d38fa6f493067d11dcefc9d14b9` (tree `445f51c8505c985027c4d7f8b6a7df1c822c8e0b`)
- **Linux CI (`dev36-functional-06`):** https://github.com/Burn2288/Genezis-Platform/actions/runs/48074003330 (`status=RUNNER_PASSED`, `build_exit=0`, `test_exit=0`, `10/10` criteria `PASS`, `24/24` features `PASS`)
- **Archived CI Bundle:** `docs/development/DEV-36/ci/dev36-functional-06/` (`Artifact IDs`: `16174358136`, `16174296812`; `13` verbatim CI files + `ARTIFACT_INDEX.json`; `10/10` distinct PNG screenshots verified visually)
- **Read-Only Final Audit (`S9`):** `docs/development/DEV-36/stream-9/FINAL_AUDIT.md` (`ENGINEERING_AUDIT_PASS`, commit `2fc059519803dc0ec1a65621c6583d7584fc832f`, tree `b1c87fddd5db809075147731012e9dea81225a64`)
- **Owner Launch & Manual Verification Guides:**
  - `docs/development/DEV-36/TEST_STAND_RUNBOOK.md`
  - `docs/development/DEV-36/MANUAL_TEST_CHECKLIST.md`

## Delivered Capabilities (`24/24` Accepted Catalog Features)
1. **Support, Appeals & Isolated OP Handoff (`11/11`):**
   - `FC-SUPPORT-CREATE`, `FC-SUPPORT-LIST`, `FC-SUPPORT-ASSIGN`, `FC-SUPPORT-REPLY`, `FC-SUPPORT-ESCALATE`, `FC-SUPPORT-CLOSE`, `FC-SUPPORT-REOPEN`, `FC-SUPPORT-APPEAL`, `FC-SUPPORT-HOURS`, `FC-DIAG-CASE-LINK`, `FC-OP-JIT`.
   - Implemented across `crates/runtime/src/core_ops/portal/{support,op_handoff,mod,model,authz}.rs` (`CR-11.*`, `CR-13.*`, `CR-19.portal.projection.v1`) and Mini App `/app/support` (`SupportView.tsx`, `SupportTicketsPanel.tsx`, `SupportOpCasePanel.tsx`).
   - Verified member-vs-team internal note isolation (`support_visibility_isolated=true`), optimistic CAS close/reopen (`409` on stale version), single-restriction appeal isolation (`appeal_measure_isolated=true`), tenant isolation on OP endpoints (`403 OP_LANE_REQUIRED`), independent two-person JIT (`403 SELF_APPROVAL_FORBIDDEN`, `op_jit_independent_verified=true`), redacted diagnostics read/revoke (`403 JIT_NOT_ACTIVE`), and `OBSERVED_ONLY` notice.
2. **Voluntary Profile Lifecycle & Global Handle Registry (`10/10`):**
   - `FC-PROFILE-CREATE`, `FC-PROFILE-READ`, `FC-PROFILE-UPDATE`, `FC-PROFILE-PUBLISH`, `FC-PROFILE-WITHDRAW`, `FC-PROFILE-DELETE`, `FC-HANDLE-AVAILABILITY`, `FC-HANDLE-CLAIM`, `FC-HANDLE-RELEASE`, `FC-HANDLE-REISSUE`.
   - Implemented across `crates/runtime/src/core_ops/portal/{profile_handle,mod,model,authz}.rs` (`CR-15.*`, `CR-16.*`) and Mini App `/app/profile` (`ProfileView.tsx`, `ProfilePrivacyPanel.tsx`, `HandleRegistryPanel.tsx`).
   - Verified opt-in private-by-default creation (`published_fields=[]`), field minimization on lookup, audience isolation (`403 AUDIENCE_FORBIDDEN`), withdraw vs delete separation preserving active operational UID (`profile_uid_separated=true`), owner-blind handle availability (`429 RATE_LIMITED`), atomic claim (`409`), quarantine on release (`409`), and single-use Step-Up reissue with generation increment `#1 -> #2` and fresh `handle_link_token` (`handle_reissue_generation_verified=true`).
3. **Freemium Plans, Entitlements & Quotas (`3/3`, with `FC-PLAN-PAYMENTS` kept `PROPOSED`):**
   - `FC-PLAN-ENTITLEMENT`, `FC-PLAN-QUOTA`, `FC-PLAN-CHANGE`.
   - Implemented across `crates/runtime/src/core_ops/portal/{plans,mod,model,authz}.rs` (`CR-03.entitlements.read.v1`, `CR-19.plan.{quota.check,change}.v1`) and Mini App `/app/plans` (`PlansView.tsx`, `PlansEntitlementsPanel.tsx`).
   - Verified deny-by-default `403 QUOTA_EXCEEDED`, Step-Up-gated tier changes (`management_ops.rs` intent bindings), zero privilege elevation (`entitlement_no_admin_escalation=true`), billing disabled (`billing_payments_enabled=false`, `FC-PLAN-PAYMENTS=PROPOSED`), downgrade data preservation (`plan_downgrade_preserved=true`), and PostgreSQL persistence across Core `SIGTERM` restart (`restart_persisted=true`).

## Post-Test Diff (`5709af8c2c622d38fa6f493067d11dcefc9d14b9..DELIVERY_SHA` — `18` Files Strictly Archival & Documentation)
Zero code, test, or CI runner (`run_functional.py`) modifications after `5709af8c2c622d38fa6f493067d11dcefc9d14b9`:
1. `docs/development/DEV-36/ci/dev36-functional-06/{01_support_workspace..10_english_portal}.png` (`10` files)
2. `docs/development/DEV-36/ci/dev36-functional-06/CI_RUN_MANIFEST.json`
3. `docs/development/DEV-36/ci/dev36-functional-06/RESULT_SUMMARY.json`
4. `docs/development/DEV-36/ci/dev36-functional-06/functional.stdout.txt`
5. `docs/development/DEV-36/ci/dev36-functional-06/ARTIFACT_INDEX.json`
6. `docs/development/DEV-36/stream-10/REPORT.md`
7. `docs/development/DEV-36/stream-9/FINAL_AUDIT.md`
8. `docs/development/DEV-36/HANDOFF.md`
9. `docs/development/DEV-36/RESULT.json`

## Non-Claims & Governance Flags
- `engineering_progress=100` (`acceptance_progress=0` until Chief Auditor #9 review)
- `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`
- `production_ready=false`
- `achieved_level=NONE`
- `GUI_NOT_RUN=false`
- `TELEGRAM_LIVE_GUI_NOT_RUN=true`
- `OBSERVED_ONLY` boundaries preserved
- `DEFERRED={F14-01,F14-02,F17-01,F17-02}`
- `FC-PLAN-PAYMENTS=PROPOSED` (unimplemented)
- `0` protected path modifications; `DEV-31`–`DEV-36` integration closure and merge into `main` NOT executed; `origin/main` untouched at `1d9090ed98b37630329c80ed2a1b2d8ae56e9062`.

# DEV-36 Stream 6 (`s6`) Report — Wave 3A Mini App Portal Panels

- **Branch:** `s6-dev36`
- **Base SHA:** `0788cb3a42c02ca187d4e317d1bebfcc1132841a`
- **Exclusive Owned Files (6):**
  1. `apps/mini-app/src/components/SupportTicketsPanel.tsx` (NEW)
  2. `apps/mini-app/src/components/SupportOpCasePanel.tsx` (NEW)
  3. `apps/mini-app/src/components/ProfilePrivacyPanel.tsx` (NEW)
  4. `apps/mini-app/src/components/HandleRegistryPanel.tsx` (NEW)
  5. `apps/mini-app/src/components/PlansEntitlementsPanel.tsx` (NEW)
  6. `docs/development/DEV-36/stream-6/REPORT.md` (NEW)
- **Mode:** `FUNCTIONAL_TEST` (`TELEGRAM_LIVE_GUI_NOT_RUN=true`, `production_ready=false`, `achieved_level=NONE`)

## Summary of Implementation

1. **`apps/mini-app/src/components/SupportTicketsPanel.tsx`:**
   - Self-contained structural TS interfaces aligned 1:1 with `crates/runtime/src/core_ops/portal/mod.rs` and S3's `SupportView.tsx` prop contract (zero cross-stream import race, zero `any`).
   - Implements all 17 required `data-testid`s: `support-tickets-panel`, `ticket-kind-select`, `ticket-title-input`, `ticket-body-input`, `ticket-restriction-input`, `ticket-create-btn`, `ticket-row-<id>`, `ticket-assign-btn`, `ticket-reply-input`, `ticket-reply-vis-select`, `ticket-reply-btn`, `ticket-escalate-btn`, `ticket-close-btn`, `ticket-reopen-btn`, `ticket-appeal-decision-select`, `ticket-appeal-review-btn`, and `ticket-link-diag-btn`.
   - Renders support availability hours, ticket list with state badges and CAS versions, appealable restrictions status list (preserving measure-isolation visibility), ticket replies (`PUBLIC`/`INTERNAL`), and linked redacted OP diagnostic references.

2. **`apps/mini-app/src/components/SupportOpCasePanel.tsx`:**
   - Self-contained structural TS interfaces aligned 1:1 with `portal/mod.rs`, `portal/op_handoff.rs`, and S3's `SupportView.tsx` prop contract.
   - Implements all 7 required `data-testid`s: `support-op-panel`, `op-case-open-btn`, `op-jit-request-btn`, `op-jit-decide-btn`, `op-diag-read-btn`, `op-jit-revoke-btn`, and always-present `op-diag-output`.

3. **`apps/mini-app/src/components/ProfilePrivacyPanel.tsx`:**
   - Self-contained structural TS interfaces aligned 1:1 with `portal/mod.rs`, `portal/profile_handle.rs`, and S3's `ProfileView.tsx` prop contract.
   - Implements all 10 required `data-testid`s: `profile-privacy-panel`, `profile-name-input`, `profile-bio-input`, `profile-create-btn`, `profile-save-btn`, `profile-audience-select`, `profile-publish-btn`, `profile-withdraw-btn`, `profile-delete-btn`, and always-present `profile-lookup-result`.
   - Surfaces operational UID separation (`uidActive`, `deleteWatermark`, `cacheAckGeneration`) and withdraw-vs-delete semantics.

4. **`apps/mini-app/src/components/HandleRegistryPanel.tsx`:**
   - Self-contained structural TS interfaces aligned 1:1 with `portal/mod.rs`, `portal/profile_handle.rs`, and S3's `ProfileView.tsx` prop contract.
   - Implements all 9 required `data-testid`s: `handle-registry-panel`, `handle-query-input`, `handle-check-btn`, `handle-availability-badge`, `handle-claim-btn`, `handle-release-btn`, `handle-reissue-stepup-btn`, `handle-reissue-approve-btn`, and `handle-generation-badge`.
   - Preserves owner-blind availability output (never renders owner identity on availability check).

5. **`apps/mini-app/src/components/PlansEntitlementsPanel.tsx`:**
   - Self-contained structural TS interfaces aligned 1:1 with `portal/mod.rs`, `portal/plans.rs`, and S3's `PlansView.tsx` prop contract.
   - Implements all 9 required `data-testid`s: `plans-entitlements-panel`, `plans-tier-badge`, `plans-quota-kind-select`, `plans-quota-check-btn`, `plans-quota-status`, `plans-target-tier-select`, `plans-stepup-btn`, `plans-change-btn`, and always-present `plans-audit-log`.
   - Explicitly surfaces non-billing (`billing_payments_enabled=false`), non-admin-escalation (`entitlement_grants_admin_rights=false`), and downgrade data/capability preservation (`read`, `support`, `export`, `correction`) with an `overflow-x: auto` limits table for `320px` safety.

## Static Verification

- Verified all 52 required `data-testid`s (`17 + 7 + 10 + 9 + 9`), exact prop names & callback signatures matching S3's locked contract, zero `any`, 100% RU/EN/interface copy key parity across all 5 components, ZERO Cyrillic outside `COPY.ru`, valid `StatusBadge` props & `StatusTone` values, balanced TSX/JS delimiters, LF-only (`0` CR, `0` TABs, trailing LF), and strictly 6 owned files created.
- Local Windows worktree lacks `node`/`npm`; full `tsc --noEmit` + `vite build` + Chromium E2E runs in Linux CI.

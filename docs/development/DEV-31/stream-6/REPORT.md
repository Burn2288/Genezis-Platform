# DEV-31 Stream 6 (`s6`) Report — Wave 3A Spaces UI Components & `OnboardingStatusView` Row 3

- **Branch:** `s6-dev31`
- **Base SHA:** `1f2dd127b674a55402621901d21c71c3e5cf17db` (`WAVE2_MERGE`)
- **Exclusive Owned Files (4):**
  1. `apps/mini-app/src/components/InitialSpacesPolicyPanel.tsx` (NEW)
  2. `apps/mini-app/src/components/GrantsLifecyclePanel.tsx` (NEW)
  3. `apps/mini-app/src/screens/OnboardingStatusView.tsx` (UPDATED — Row 3 `AccessGrant` enrichment)
  4. `docs/development/DEV-31/stream-6/REPORT.md` (NEW)
- **Mode:** `FUNCTIONAL_TEST` (`TELEGRAM_LIVE_GUI_NOT_RUN=true`, `production_ready=false`, `achieved_level=NONE`)

## Summary of Implementation

1. **`apps/mini-app/src/components/InitialSpacesPolicyPanel.tsx`:**
   - Exports exact fixed cross-file contract consumed by `SpacesView.tsx`: `PolicySpaceOption`, `PolicyRevisionSummary`, `InitialSpacesPolicyPanelProps`, and `InitialSpacesPolicyPanel`.
   - Implements required `data-testid`s: `spaces-policy-panel`, `policy-active-revision`, `policy-space-toggle-${s.resource_id}`, `policy-stepup-proof-input`, `policy-publish-btn` (hidden when `!canPublish`), and `policy-history-list`.
   - Marks `navigation_only` / `FORUM_TOPIC` spaces with explicit RU/EN warning badge and disables toggling them into starter spaces.
   - Displays pinning invariant notice (new revisions apply to future entrants only; prior pinned admissions stay intact), full RU/EN copy, `>= 44px` touch targets, and `320px`-safe box sizing.

2. **`apps/mini-app/src/components/GrantsLifecyclePanel.tsx`:**
   - Exports exact fixed cross-file contract consumed by `SpacesView.tsx`: `GrantRowView`, `GrantsLifecyclePanelProps`, and `GrantsLifecyclePanel`.
   - Implements required `data-testid`s: `spaces-grants-panel`, `grant-resource-select`, `grant-subject-input`, `grant-reason-input`, `grant-submit-btn` (form rendered strictly when `canManage`), `grant-card-${g.grant_id}`, and `grant-revoke-${g.grant_id}` / `grant-expire-${g.grant_id}` (for `GRANTED` grants when `canManage`).
   - Strictly separates local grant `state` (`GRANTED`/`REVOKED`/`EXPIRED`), `observation_state` (`UNKNOWN`/`ABSENT`/`PRESENT` with explicit non-delivery note), linked `operation_state`/`operation_id`, and `source_policy_revision`.
   - Full RU/EN copy, `>= 44px` touch targets, `width: 100%; maxWidth: 100%; minWidth: 0; boxSizing: border-box` on inputs/selects/cards.

3. **`apps/mini-app/src/screens/OnboardingStatusView.tsx` (Row 3 `AccessGrant`):**
   - Preserves 100% of existing DEV-27..30 `data-testid`s and Row 1/2/3/4/5 behavior.
   - Safely extracts `access_grants`, `starter_policy_pin`, and `initial_spaces_summary` from `CR-04.onboarding.projection.v1` (`SELF`) via `extractDev31GrantFields` matching `admission_bridge.rs` keys 1:1.
   - Renders `onb-status-grant-badge` with live `GRANTED`/`REVOKED`/`EXPIRED`/`NONE` tones, `onboarding-starter-pin` showing pinned approval-time starter policy revision, and `onboarding-grants-list` listing each grant with its honest separate `observation_state` (`UNKNOWN`/`ABSENT`/`PRESENT`) without ever marking Telegram membership confirmed from local `GRANTED`.

## Static Verification

- Verified exact cross-file exported interface/function names and signatures against `#484` / `#485`.
- Verified 100% RU/EN copy parity across `InitialSpacesPolicyPanel.tsx`, `GrantsLifecyclePanel.tsx`, and `OnboardingStatusView.tsx`, valid `StatusTone` values, balanced TSX/JS delimiters, LF-only (`0` CR, `0` TABs, trailing LF), and strictly 4 owned files touched.
- Local Windows worktree lacks `node`/`npm`; full `tsc --noEmit` + `vite build` + Chromium E2E runs in Linux CI.

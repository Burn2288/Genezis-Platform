# DEV-32 Stream 6 (`s6`) Report — Wave 3A Migration UI Components

- **Branch:** `s6-dev32`
- **Base SHA:** `e277a9ab4761871f2a58f28956c83f0aaae42ccd` (`WAVE2_MERGE`)
- **Exclusive Owned Files (4):**
  1. `apps/mini-app/src/components/MigrationPlannerPanel.tsx` (NEW)
  2. `apps/mini-app/src/components/MigrationLifecyclePanel.tsx` (NEW)
  3. `apps/mini-app/src/components/MigrationCohortList.tsx` (NEW)
  4. `docs/development/DEV-32/stream-6/REPORT.md` (NEW)
- **Mode:** `FUNCTIONAL_TEST` (`TELEGRAM_LIVE_GUI_NOT_RUN=true`, `production_ready=false`, `achieved_level=NONE`)

## Summary of Implementation

1. **`apps/mini-app/src/components/MigrationPlannerPanel.tsx`:**
   - Exports exact fixed cross-file contract consumed by `MigrationView.tsx`: `MigrationResourceOption`, `MigrationCandidateView`, `MigrationPreviewSummary`, `MigrationPlannerPanelProps`, and `MigrationPlannerPanel`.
   - Implements all required `data-testid`s: `migration-planner-panel`, `migration-resource-select`, `migration-candidate-toggle-${c.subject_id}` (disabled whenever `verification !== "VERIFIED_ELIGIBLE"` with explicit RU/EN badges for `UNVERIFIED_UNKNOWN` and `EXCLUDED_OR_EXEMPT`), `migration-notice-input`, `migration-deadline-input`, `migration-preview-btn`, `migration-preview-summary`, `migration-instr-ru`, `migration-instr-en`, `migration-commit-stepup-input`, and `migration-commit-btn`.
   - Displays honest `PARTIAL`/`UNKNOWN` coverage, `eligible_count`, `excluded_count`, `unverified_count`, `unknown_count` (`null` rendered as localized Unknown), `binding_epoch`, `entry_policy_revision`, `valid_until`, and `eligibility_watermark`.

2. **`apps/mini-app/src/components/MigrationLifecyclePanel.tsx`:**
   - Exports exact fixed cross-file contract consumed by `MigrationView.tsx`: `MigrationPlanSummary`, `MigrationLifecyclePanelProps`, and `MigrationLifecyclePanel`.
   - Implements all required `data-testid`s: `migration-lifecycle-panel`, `migration-active-state`, `migration-active-cursor`, `migration-enforcement-badge`, `migration-step-outcome-select` (default `"UNKNOWN"`), `migration-step-btn`, `migration-lifecycle-stepup-input`, `migration-reason-input`, `migration-activate-btn`, `migration-pause-btn`, `migration-resume-btn`, `migration-authorize-btn`, `migration-finish-btn`, and `migration-cancel-btn`.
   - Gates lifecycle transition buttons strictly on `plan.next_actions`, `canManage`, `!busy`, and non-empty `stepUpProofId` (plus non-empty `reasonCode` for `FINISH` and `CANCEL`), clearing single-use `stepUpProofId` after submission.

3. **`apps/mini-app/src/components/MigrationCohortList.tsx`:**
   - Exports exact fixed cross-file contract consumed by `MigrationView.tsx`: `MigrationCohortRowView`, `MigrationCohortListProps`, and `MigrationCohortList`.
   - Implements all required `data-testid`s: `migration-cohort-list`, `migration-cohort-row-${item.cohort_id}`, and `migration-unknown-preserved-notice` (rendered when `planState === "COMPLETED"` and any row has `state === "UNKNOWN"` or `external_observation === "UNKNOWN"`).
   - Strictly separates cohort execution state from independent `external_observation` without rewriting `UNKNOWN` to `CONFIRMED`.

## Static Verification

- Verified 1:1 exported interfaces/signatures against `#519` / `#520`, 100% RU/EN/interface copy parity, zero Cyrillic in EN copy (except explicit default RU instruction string), valid `StatusTone` literals, balanced TSX/JS delimiters, LF-only (`0` CR, `0` TABs, trailing LF), and strictly 4 owned files created.
- Local Windows worktree lacks `node`/`npm`; full `tsc --noEmit` + `vite build` + Chromium E2E runs in Linux CI.

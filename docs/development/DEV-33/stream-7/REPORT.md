# DEV-33 Wave 3A — Stream S7 UI Shell & Routing Report

- **Stream:** `s7` (Independent Engineering Stream)
- **Branch:** `s7-dev33`
- **Base Commit:** `de580bf50a0f760c4a0797b9a9f5292dccec90aa` (DEV-33 Wave 2 merged)
- **Stage:** `FUNCTIONAL_TEST` (`achieved_level=NONE`, `production_ready=false`)

## Owned Wave 3A UI Files Modified / Created

1. `apps/mini-app/src/router.ts`
2. `apps/mini-app/src/components/AppShell.tsx`
3. `apps/mini-app/src/App.tsx`
4. `apps/mini-app/src/styles/global.css`
5. `docs/development/DEV-33/stream-7/REPORT.md` (this report; Wave 2 backend report preserved in `REPORT_BACKEND.md`)

Strictly zero edits outside Wave 3A S7 UI shell ownership (`ModerationView.tsx`, `Moderation*.tsx`, `api/moderation.ts`, `i18n/moderationCopy.ts`, and Rust files untouched).

## Summary of Changes

1. **`apps/mini-app/src/router.ts`:**
   - Added `| { kind: "moderation" }` to `AppRoute`.
   - Mapped `routeToPath({ kind: "moderation" })` -> `"/app/moderation"` and `parseRoutePath("/app/moderation")` -> `{ kind: "moderation" }`.
2. **`apps/mini-app/src/components/AppShell.tsx`:**
   - Added optional props `onGoModeration?: () => void` and `moderationPermitted?: boolean`.
   - Added RU/EN labels (`"Модерация"` / `"Moderation"`) in `DEV27_NAV_COPY`.
   - Computed `moderationActive = currentRoute.kind === "moderation"` and `canShowModeration = moderationPermitted ?? (home.hasPermittedAction("moderation.read") || home.hasPermittedAction("moderation.signals.read") || home.hasPermittedAction("moderation.restrict"))`.
   - Added `<button data-testid="nav-moderation" className="btn btn-nav touch-target" aria-current={moderationActive ? "page" : undefined}>` immediately after `nav-migration`, gated on `showMgmtNav && onGoModeration && canShowModeration`.
3. **`apps/mini-app/src/App.tsx`:**
   - Imported `{ ModerationView }` from `"./screens/ModerationView"` matching the locked `S3` `ModerationViewProps` contract (`locale`, `activeTenantId`, `subjectId`, `permittedActions`, `onGoEntryControl`).
   - Added `onNavigateModeration`, `handleGoModeration`, `"moderation"`/`"manual_moderation"`/`"moderation_signals"` slugs in `handleGoFeature`, and `moderationPermitted`.
   - Handled `case "moderation"` rendering `<ModerationView ... />` and passed `onGoModeration` / `moderationPermitted` into `<AppShell />`.
4. **`apps/mini-app/src/styles/global.css`:**
   - Added responsive DEV-33 styles (`.moderation-workspace`, `.moderation-card`, `.moderation-grid`, `.moderation-panels-grid`, `.moderation-summary-grid`, `.moderation-list`, `.moderation-row`, and `[data-testid="moderation-view"] select/input/textarea/button`) enforcing `width: 100%; max-width: 100%; min-width: 0; box-sizing: border-box;`, `min-height: var(--touch-min)` (`>= 44px`), single-column layout at `320px` with zero horizontal overflow, compact checkboxes, and 2-column grid at `@media (min-width: 960px)`.

## Local Verification

- Python static verification (LF-only `0` CR, `0` tabs, balanced TS/JSX/CSS delimiters, `AppRoute` exhaustiveness, exact `ModerationView` import & props seam, `nav-moderation` RU/EN & gating, responsive `moderation-*` CSS rules) passed cleanly.
- `tsc` / `vite` build and Playwright verification run on Linux CI after Wave 3A merge.

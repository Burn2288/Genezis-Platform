# DEV-34 Wave 3A — Stream S7 UI Shell & Routing Report

- **Stream:** `s7` (Independent Engineering Stream)
- **Branch:** `s7-dev34`
- **Base Commit:** `07a0bad9c68ba87ea02efb00ddbd4b0346e5a19d` (DEV-34 Wave 2 merged)
- **Stage:** `FUNCTIONAL_TEST` (`achieved_level=NONE`, `production_ready=false`)

## Owned Wave 3A UI Files Modified / Created

1. `apps/mini-app/src/router.ts`
2. `apps/mini-app/src/components/AppShell.tsx`
3. `apps/mini-app/src/App.tsx`
4. `apps/mini-app/src/styles/global.css`
5. `docs/development/DEV-34/stream-7/REPORT.md` (this report; Wave 2 backend report preserved in `REPORT_BACKEND.md`)

Strictly zero edits outside Wave 3A S7 UI shell ownership (`RulesView.tsx`, `Rule*.tsx`, `api/ruleEditor.ts`, `i18n/ruleEditorCopy.ts`, and Rust files untouched).

## Summary of Changes

1. **`apps/mini-app/src/router.ts`:**
   - Added `| { kind: "rules" }` to `AppRoute`.
   - Mapped `routeToPath({ kind: "rules" })` -> `"/app/rules"` and `parseRoutePath("/app/rules")` -> `{ kind: "rules" }`.
2. **`apps/mini-app/src/components/AppShell.tsx`:**
   - Added optional props `onGoRules?: () => void` and `rulesPermitted?: boolean`.
   - Added RU/EN labels (`"Правила"` / `"Rules"`) in `DEV27_NAV_COPY`.
   - Computed `rulesActive = currentRoute.kind === "rules"` and `canShowRules = rulesPermitted ?? (home.hasPermittedAction("rule.read") || home.hasPermittedAction("rule.preview") || home.hasPermittedAction("rule.draft") || home.hasPermittedAction("rule.publish"))`.
   - Added `<button data-testid="nav-rules" className="btn btn-nav touch-target" aria-current={rulesActive ? "page" : undefined}>` immediately after `nav-moderation`, gated on `showMgmtNav && onGoRules && canShowRules`.
3. **`apps/mini-app/src/App.tsx`:**
   - Imported `{ RulesView }` from `"./screens/RulesView"` matching the locked `S3` `RulesViewProps` contract (`locale`, `activeTenantId`, `subjectId`, `permittedActions`, `onGoModeration`).
   - Added `onNavigateRules`, `handleGoRules`, `"rules"`/`"rule_editor"`/`"rulespec"` slugs in `handleGoFeature`, and `rulesPermitted`.
   - Handled `case "rules"` rendering `<RulesView ... />` and passed `onGoRules` / `rulesPermitted` into `<AppShell />`.
4. **`apps/mini-app/src/styles/global.css`:**
   - Added responsive DEV-34 styles (`.rules-workspace`, `.rules-card`, `.rules-grid`, `.rules-panels-grid`, `.rules-summary-grid`, `.rules-list`, `.rules-row`, and `[data-testid="rules-view"] select/input/textarea/button`) enforcing `width: 100%; max-width: 100%; min-width: 0; box-sizing: border-box;`, `min-height: var(--touch-min)` (`>= 44px`), single-column layout at `320px` with zero horizontal overflow, compact checkboxes, and 2-column grid at `@media (min-width: 960px)`.

## Local Verification

- Python static verification (LF-only `0` CR, `0` tabs, balanced TS/JSX/CSS delimiters, `AppRoute` exhaustiveness, exact `RulesView` import & props seam, `nav-rules` RU/EN & gating, responsive `rules-*` CSS rules) passed cleanly.
- `tsc` / `vite` build and Playwright verification run on Linux CI after Wave 3A merge.

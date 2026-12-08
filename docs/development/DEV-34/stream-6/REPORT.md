# DEV-34 Stream 6 (`s6`) Report — Wave 3A Rule Editor UI Panels

- **Branch:** `s6-dev34`
- **Base SHA:** `07a0bad9c68ba87ea02efb00ddbd4b0346e5a19d` (`WAVE2_MERGE`)
- **Exclusive Owned Files (4):**
  1. `apps/mini-app/src/components/RuleSimpleEditorPanel.tsx` (NEW)
  2. `apps/mini-app/src/components/RuleAdvancedEditorPanel.tsx` (NEW)
  3. `apps/mini-app/src/components/RulePreviewAndHistoryPanel.tsx` (NEW)
  4. `docs/development/DEV-34/stream-6/REPORT.md` (NEW)
- **Mode:** `FUNCTIONAL_TEST` (`TELEGRAM_LIVE_GUI_NOT_RUN=true`, `production_ready=false`, `achieved_level=NONE`)

## Summary of Implementation

1. **`apps/mini-app/src/components/RuleSimpleEditorPanel.tsx`:**
   - Exports exact `RuleSimpleEditorPanelProps` and `RuleSimpleEditorPanel`.
   - Implements all required `data-testid`s: `rule-simple-editor-panel`, `simple-rule-id-input`, `simple-trigger-select`, `simple-enabled-checkbox`, `simple-priority-input`, `simple-predicate-op-select` (`contains | eq | gt | gte`), `simple-predicate-field-select` (`event.text | event.type | fact.kind | fact.count`), `simple-predicate-value-input`, `simple-action-type-select` (`warn | review | restrict`), `simple-restrict-seconds-input` (when `restrict`, building `{ type: "restrict", durationSeconds, dimension: "sendMessages" }` matching `rules/model.rs`), and `simple-complex-preserved-banner` (shown when `isComplexPredicate === true`, locking predicate/action edits so complex ASTs are never overwritten).

2. **`apps/mini-app/src/components/RuleAdvancedEditorPanel.tsx`:**
   - Exports exact `RuleAdvancedEditorPanelProps` and `RuleAdvancedEditorPanel`.
   - Implements all required `data-testid`s: `rule-advanced-editor-panel`, `advanced-json-textarea`, `advanced-format-btn`, `advanced-apply-json-btn`, and `advanced-json-error` (when `parseError !== null`).

3. **`apps/mini-app/src/components/RulePreviewAndHistoryPanel.tsx`:**
   - Exports exact `RulePreviewAndHistoryPanelProps` and `RulePreviewAndHistoryPanel`.
   - Imports only fixed wire types from `../api/ruleEditor` and `{ RULE_EDITOR_COPY, formatRuleStateLabel, formatEvaluationLabel }` from `../i18n/ruleEditorCopy`.
   - Implements all required `data-testid`s: `rule-preview-panel`, `preview-sample-checkbox-${ev.id}`, `rule-preview-run-btn`, `preview-result-badge`, `preview-side-effect-counters`, `rule-stepup-proof-input`, `rule-stepup-proof-btn`, `rule-publish-btn`, `rule-disable-btn`, `rule-history-row-${activeRule.rule_id}-v${v.version}`, `rule-rollback-btn-${activeRule.rule_id}-v${v.version}` (for historical `PUBLISHED` versions when `canRollback`), and always-present `rules-audit-log`.

## Static Verification

- Verified exact prop interfaces, exports, and wire-type/i18n imports against `#580`, `#581`, `docs/development/DEV-34/API_SEAMS.md`, and `crates/runtime/src/rules/model.rs`.
- Verified 100% RU/EN/interface copy parity across all 3 panels, ZERO Cyrillic outside `COPY.ru`, valid `StatusTone` values, balanced TSX/JS delimiters, LF-only (`0` CR, `0` TABs, trailing LF), `.rules-card` + `320px`-safe sizing & `44px` `.touch-target` buttons, and strictly 4 owned files created.
- Local Windows worktree lacks `node`/`npm`; full `tsc --noEmit` + `vite build` + Chromium E2E runs in Linux CI.

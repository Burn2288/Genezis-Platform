# DEV-34 Stream 3 (S3) Report — Rule Editor API Client, Bilingual Copy & RulesView UI

## Scope & Ownership

- **Stream:** `s3` (DEV-34 Wave 3A — Rule Editor, Dry-Run Preview & Version Lifecycle Client/UI)
- **Base commit (`WAVE2_MERGE`):** `07a0bad9c68ba87ea02efb00ddbd4b0346e5a19d`
- **Branch:** `s3-dev34`
- **Exclusive physical files created (4 NEW files, zero edits to shared/forbidden files):**
  1. `apps/mini-app/src/api/ruleEditor.ts`
  2. `apps/mini-app/src/i18n/ruleEditorCopy.ts`
  3. `apps/mini-app/src/screens/RulesView.tsx`
  4. `docs/development/DEV-34/stream-3/REPORT.md`

## Delivered Artifacts & Contract Alignment

### 1. `apps/mini-app/src/api/ruleEditor.ts`
Typed client over `callContract` (`POST /v2/contracts/{child_id}`, `X-Contract-Manifest: 2`, `credentials: "same-origin"`, `X-CSRF-Token` on mutations), aligned 1:1 with `#[serde(deny_unknown_fields)]` schemas in `crates/runtime/src/core_ops/rule_editor/{projection.rs, draft.rs, preview.rs, lifecycle.rs}`:
- `fetchRuleProjection` -> `CR-09.rule.projection.v1` (`mutation: false`)
- `listRules` -> `CR-09.rule.list.v1` (`mutation: false`)
- `saveRuleDraft` -> `CR-09.rule.draft.save.v1` (`mutation: true`, `write_mode: "CREATE" | "UPDATE"`, `expected_version >= 1`)
- `previewRuleDryRun` -> `CR-09.rule.preview.v1` (`mutation: false`, strictly read-only dry-run)
- `publishRuleVersion` -> `CR-09.rule.publish.v1` (`mutation: true`, `security_references.proof_id`, `expected_version >= 1`)
- `rollbackRuleVersion` -> `CR-09.rule.rollback.v1` (`mutation: true`, `input.rule_version = targetVersion`, `security_references.proof_id`, `expected_version >= 1`)
- `disableRuleVersion` -> `CR-09.rule.disable.v1` (`mutation: true`, `security_references.proof_id`, `expected_version >= 1`)
- `mintRuleStepUpProof` -> executes `CR-14.assurance.browser.start.v1` -> `complete.v1` -> `establish.v1` via `./management` helpers and returns single-use `reference_id`.
- Exported types: `RuleSpec`, `RulePredicate`, `RuleActionSpec`, `RuleLifecycleState`, `PreviewEvaluationState`, `RuleVersionWire`, `RuleDetailWire`, `RuleSampleEventWire`, `RuleAuditWire`, `RuleResourceWire`, `RuleProjectionResult`.

### 2. `apps/mini-app/src/i18n/ruleEditorCopy.ts`
Complete symmetric RU & EN localization (`RULE_EDITOR_COPY`, `RuleEditorCopy`, `formatRuleStateLabel`, `formatEvaluationLabel`):
- Zero Cyrillic characters in `RULE_EDITOR_COPY.en` and zero raw keys.

### 3. `apps/mini-app/src/screens/RulesView.tsx`
- **Exact S7 export seam:**
  ```ts
  export interface RulesViewProps {
    locale: "ru" | "en";
    activeTenantId: string;
    subjectId: string;
    permittedActions: readonly string[];
    onGoModeration?: () => void;
  }
  export function RulesView(props: RulesViewProps)
  export default RulesView;
  ```
- **Locale-safe banner reset:** `useEffect(() => { setFeedback(null); setError(null); setAdvancedJsonError(null); }, [locale]);`.
- **Canonical lossless `RuleSpec` state (`SIMPLE` <-> `ADVANCED`):**
  - `SIMPLE -> ADVANCED`: formats `draftSpec` into `advancedJsonText`.
  - `ADVANCED -> SIMPLE`: parses and validates `advancedJsonText` into `draftSpec`, computing `isComplexPredicate` (`all` / `any` / `not` / `regex` or `actions.length > 1`) without overwriting complex predicates.
  - `handleSaveDraft`: computes `writeMode` (`UPDATE` when `ruleId` exists in `projection.rules` with `expectedVersion = current_version`, else `CREATE` with `expectedVersion = 1`) and parses live `advancedJsonText` if saving directly from Advanced mode.
- **Exact S6 panel wiring:** `RuleSimpleEditorPanel`, `RuleAdvancedEditorPanel`, and `RulePreviewAndHistoryPanel`.
- **Required `data-testid`s:** `rules-view`, `rules-select`, `editor-mode-simple-btn`, `editor-mode-advanced-btn`, `rule-draft-save-btn`, `rules-refresh-btn`, `rules-feedback`, `rules-error`, `rules-offline-banner`, `rules-forbidden-state`.

## Static Verification

- Verified locally via Python static validator: LF-only (`0` CR), `0` tabs, UTF-8 clean, balanced `{}()[]` delimiters, 100% RU/EN key parity in `ruleEditorCopy.ts` (0 Cyrillic in EN, 0 Cyrillic in `ruleEditor.ts` & `RulesView.tsx`), zero forbidden tokens, all non-sibling imports verified exported, exact S6/S7 seam alignment, and strictly 4 new S3 files in `git status`.

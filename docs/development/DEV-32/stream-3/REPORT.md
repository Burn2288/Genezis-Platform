# DEV-32 Stream 3 (S3) Report — Migration API Client, Bilingual Copy & MigrationView UI

## Scope & Ownership

- **Stream:** `s3` (DEV-32 Wave 3A — Existing Member Migration Client, RU/EN Copy & Workspace View)
- **Base commit (`WAVE2_MERGE`):** `e277a9ab4761871f2a58f28956c83f0aaae42ccd`
- **Branch:** `s3-dev32`
- **Exclusive physical files created (4 NEW files, zero edits to shared/forbidden files):**
  1. `apps/mini-app/src/api/migration.ts`
  2. `apps/mini-app/src/i18n/migrationCopy.ts`
  3. `apps/mini-app/src/screens/MigrationView.tsx`
  4. `docs/development/DEV-32/stream-3/REPORT.md`

## Delivered Artifacts & Contract Alignment

### 1. `apps/mini-app/src/api/migration.ts`
Typed client over `callContract` (`POST /v2/contracts/{child_id}`, `X-Contract-Manifest: 2`, `credentials: "same-origin"`, `X-CSRF-Token` on mutation contracts), 100% aligned with `#[serde(deny_unknown_fields)]` schemas across all 9 DEV-32 contracts:
- `fetchMigrationProjection` -> `CR-06.migration.projection.v1` (`mutation: false`)
- `readMigration` -> `CR-06.migration.read.v1` (`mutation: false`, supports `page` and `preview_for: "ACTIVATE" | "AUTHORIZE_ENFORCEMENT" | "RESUME"`)
- `previewMigrationPlan` -> `CR-06.migration.plan.v1` (`intent: "PREVIEW"`, strictly omits `idempotency_key`/`expected_version`/`security_references` from JSON body while setting `mutation: true` for CSRF per `is_dev32_mutation_contract`)
- `commitMigrationPlan` -> `CR-06.migration.plan.v1` (`intent: "COMMIT"`, `idempotency_key`, `expected_version >= 1`, `security_references.proof_id`)
- `startMigration` -> `CR-06.migration.start.v1` (`intent: "ACTIVATE" | "AUTHORIZE_ENFORCEMENT"`, `idempotency_key`, `expected_version >= 1`, `security_references.proof_id`)
- `pauseMigration` -> `CR-06.migration.pause.v1` (`idempotency_key`, `expected_version >= 1`, `security_references.proof_id`)
- `resumeMigration` -> `CR-06.migration.resume.v1` (`idempotency_key`, `expected_version >= 1`, `security_references.proof_id`)
- `cancelMigration` -> `CR-06.migration.cancel.v1` (`reason_code`, `idempotency_key`, `expected_version >= 1`, `security_references.proof_id`)
- `finishMigration` -> `CR-06.migration.finish.v1` (`reason_code`, `idempotency_key`, `expected_version >= 1`, `security_references.proof_id`)
- `stepMigration` -> `CR-06.migration.step.v1` (`batch_size`, `advance_phase?`, `simulate_outcome?`, `idempotency_key`, `expected_version >= 1`, no Step-Up)

### 2. `apps/mini-app/src/i18n/migrationCopy.ts`
Complete symmetric RU & EN dictionary (`MIGRATION_COPY: Record<Locale, MigrationCopy>`) plus formatters (`formatMigrationResourceName`, `formatMigrationPlanStateLabel`, `formatMigrationPhaseLabel`):
- Covers workspace header, honest `OBSERVED_SUBSET` coverage summary (`PARTIAL` / `UNKNOWN`), plan switcher states/phases, Step-Up / Preview / Grace / Enforcement / CAS error messages, and read-only notices.
- Zero raw i18n keys and zero Cyrillic leakage in EN.

### 3. `apps/mini-app/src/screens/MigrationView.tsx`
- **Exact S7 export seam:**
  ```ts
  export interface MigrationViewProps {
    locale: "ru" | "en";
    activeTenantId: string;
    subjectId: string;
    permittedActions: readonly string[];
    onGoEntryControl?: () => void;
    onGoSpaces?: () => void;
  }
  export function MigrationView(props: MigrationViewProps)
  export default MigrationView;
  ```
- **Exact S6 component integration:**
  - `MigrationPlannerPanel` (`resources`, `candidates`, `preview`, `onPreview`, `onCommit` passing `expectedVersion: Math.max(1, preview?.entry_policy_revision ?? 1)`)
  - `MigrationLifecyclePanel` (`plan` merged with `enforcement_receipt_id` from `projection.plans`; `onActivate`, `onResume`, and `onAuthorizeEnforcement` always mint a fresh `preview_token` and current `version` via `readMigration(tenantId, migrationId, { previewFor })` before calling `startMigration`/`resumeMigration`)
  - `MigrationCohortList` (`planState`, `items`)
- **Required `data-testid`s & states:**
  - `migration-view`, `migration-coverage-summary`, `migration-plan-tab-${p.migration_id}`, `migration-refresh-btn`, `migration-offline-banner`, `migration-loading-state`, `migration-forbidden-state`, `migration-error-state`, `migration-readonly-notice`.
  - Responsive `320px`/`1280px`-safe layout (`minmax(min(280px, 100%), 1fr)`, `minWidth: 0`, `boxSizing: "border-box"`, `>= 44px` touch targets).

## Static Verification

- Verified locally via Python static validator: LF-only (`0` CR), `0` tabs, UTF-8 clean, balanced `{}()[]` delimiters, 100% RU/EN key parity in `migrationCopy.ts` (0 Cyrillic in EN), zero forbidden tokens (`localStorage`/`sessionStorage`/`document.cookie`/`console.log`/`: any`/`as any`/`dangerouslySetInnerHTML`), all non-sibling imports verified exported, exact S6/S7 seam alignment, and strictly 4 new S3 files in `git status`.

## CI Fix #1 (`BROWSER_FAIL_C10_ENGLISH_AND_MATRIX`, base `f7308dcd372222a76a2943b7a7ad459778c67bf7`)

- Added a `useEffect(..., [locale])` in `apps/mini-app/src/screens/MigrationView.tsx` clearing `plannerFeedback`, `plannerError`, `lifecycleFeedback`, and `lifecycleError` whenever `locale` switches (`ru` <-> `en`), eliminating stale RU feedback text inside `[data-testid="migration-view"]` after toggling to EN.
- Audited `MigrationView.tsx` (0 Cyrillic literals) and `migrationCopy.ts` (0 Cyrillic in EN block); verified LF-only (`0` CR), `0` tabs, balanced delimiters, and strictly 2 modified files.

# DEV-33 Stream 3 (S3) Report — Moderation API Client, Bilingual Copy & ModerationView UI

## Scope & Ownership

- **Stream:** `s3` (DEV-33 Wave 3A — Moderation Signals, Manual Measures & Effective Permissions Client/UI)
- **Base commit (`WAVE2_MERGE`):** `de580bf50a0f760c4a0797b9a9f5292dccec90aa`
- **Branch:** `s3-dev33`
- **Exclusive physical files created (4 NEW files, zero edits to shared/forbidden files):**
  1. `apps/mini-app/src/api/moderation.ts`
  2. `apps/mini-app/src/i18n/moderationCopy.ts`
  3. `apps/mini-app/src/screens/ModerationView.tsx`
  4. `docs/development/DEV-33/stream-3/REPORT.md`

## Delivered Artifacts & Contract Alignment

### 1. `apps/mini-app/src/api/moderation.ts`
Strict TypeScript contract client over `callContract` (`POST /v2/contracts/{child_id}`, `X-Contract-Manifest: 2`, `credentials: "same-origin"`, `X-CSRF-Token` on mutations), aligned 1:1 with `#[serde(deny_unknown_fields)]` wire DTOs in `crates/runtime/src/core_ops/moderation/{projection.rs, signals.rs, effective.rs, measures.rs}` and `crates/runtime/src/core_ops/entry/flexible.rs`:
- `fetchModerationProjection` -> `CR-08.moderation.projection.v1` (`mutation: false`)
- `readModerationSignals` -> `CR-08.moderation.signals.read.v1` (`mutation: false`)
- `readEffectiveSubject` -> `CR-08.moderation.effective.read.v1` (`mutation: false`)
- `recordModerationSignal` -> `CR-08.moderation.signal.record.v1` (`mutation: true`, `idempotency_key`, `expected_version >= 1`)
- `applyModerationRestriction` -> `CR-08.restriction.apply.v1` (`mutation: true`, `idempotency_key`, `expected_version >= 1`)
- `liftModerationRestriction` -> `CR-08.restriction.lift.v1` (`mutation: true`, `idempotency_key`, `expected_version >= 1`)
- `setExternalRestrictionFact` -> `CR-08.moderation.external.set.v1` (`mutation: true`, `idempotency_key`, `expected_version >= 1`)
- Exported wire types: `ModerationSignalKind`, `SignalEvidenceBasis`, `RestrictionCause`, `ExternalReadbackState`, `EffectiveState`, `ModerationResourceWire`, `ModerationSignalWire`, `ModerationRestrictionWire`, `EffectiveSubjectWire`, `ExternalFactWire`, `ModerationAuditWire`, `ModerationProjectionResult`.

### 2. `apps/mini-app/src/i18n/moderationCopy.ts`
Complete symmetric RU & EN localization (`MODERATION_COPY: Record<Locale, ModerationCopy>`) plus formatters (`formatSignalKindLabel`, `formatEffectiveStateLabel`, `formatCauseLabel`, `formatReadbackStateLabel`, `formatEvidenceBasisLabel`):
- Zero Cyrillic characters in `MODERATION_COPY.en` and zero untranslated keys.
- Covers signals, weak/prohibited evidence bases, isolated causes, combined effective states, deferred rights elevation (`raise_rights_deferred`), external readback states, audit log, and backend error messages.

### 3. `apps/mini-app/src/screens/ModerationView.tsx`
- **Exact S7 export seam:**
  ```ts
  export interface ModerationViewProps {
    locale: "ru" | "en";
    activeTenantId: string;
    subjectId: string;
    permittedActions: readonly string[];
    onGoEntryControl?: () => void;
  }
  export function ModerationView(props: ModerationViewProps)
  export default ModerationView;
  ```
- **Locale-safe banner reset:** `useEffect(() => { setFeedback(null); setError(null); }, [locale]);` prevents stale RU feedback/error banners from remaining after `ru -> en` language toggles.
- **Exact S6 component wiring:**
  - `ModerationSignalsPanel` (`onRecordSignal` sends `expectedVersion: Math.max(1, projection.moderation_version)` and RFC3339 UTC `Z` timestamps)
  - `ModerationMeasuresPanel` (`onApplyRestriction` sends selected resource `policy_version >= 1`; `onLiftRestriction` sends `restriction.version >= 1`)
  - `ModerationEffectivePanel` (`onRefreshEffective` calls `CR-08.moderation.effective.read.v1`; `onSetExternalFact` sends `moderation_version >= 1`)
- **Required `data-testid`s & states:** `moderation-view`, `moderation-resource-select`, `moderation-refresh-btn`, `moderation-offline-banner`, `moderation-forbidden-state`, `moderation-feedback`, `moderation-error`.
- Responsive `320px`/`1280px`-safe layout (`minmax(min(280px, 100%), 1fr)`, `minWidth: 0`, `boxSizing: "border-box"`, `>= 44px` touch targets).

## Static Verification

- Verified locally via Python static validator: LF-only (`0` CR), `0` tabs, UTF-8 clean, balanced `{}()[]` delimiters, 100% RU/EN key parity in `moderationCopy.ts` (0 Cyrillic in EN, 0 Cyrillic in `ModerationView.tsx`), zero forbidden tokens (`localStorage`/`sessionStorage`/`document.cookie`/`console.log`/`: any`/`as any`/`dangerouslySetInnerHTML`), all non-sibling imports verified exported, exact S6/S7 seam alignment, and strictly 4 new S3 files in `git status`.

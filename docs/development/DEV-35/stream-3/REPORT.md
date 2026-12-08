# DEV-35 Stream 3 (S3) Report — Detectors API Client, Bilingual Copy & ProtectionView UI

## Scope & Ownership

- **Stream:** `s3` (DEV-35 Wave 3A — Anti-Spam, Anti-Profanity, Anti-Flood & Newcomer/Raid Protection Client/UI)
- **Base commit (`WAVE2_SHA`):** `a30c67c75432bca645136b12c0872f6f9a53dc91`
- **Branch:** `s3-dev35`
- **Exclusive physical files created (4 NEW files, zero edits to shared/forbidden files):**
  1. `apps/mini-app/src/api/detectors.ts`
  2. `apps/mini-app/src/i18n/detectorsCopy.ts`
  3. `apps/mini-app/src/screens/ProtectionView.tsx`
  4. `docs/development/DEV-35/stream-3/REPORT.md`

## Delivered Artifacts & Contract Alignment

### 1. `apps/mini-app/src/api/detectors.ts`
Strict TypeScript contract client over `callContract` (`POST /v2/contracts/{child_id}`, `X-Contract-Manifest: 2`, `credentials: "same-origin"`, `X-CSRF-Token` on mutations), aligned 1:1 with `#[serde(deny_unknown_fields)]` wire DTOs in `crates/runtime/src/core_ops/detectors/{projection,spam_profanity,flood,protection}.rs`:
- `fetchDetectorsProjection` -> `CR-18.detectors.projection.v1` (`mutation: false`)
- `evaluateDetectorRule` -> `CR-18.rule.evaluate.v1` (`mutation: true`, `expected_version >= 1`)
- `observeFloodMessage` -> `CR-18.flood.observe.v1` (`mutation: true`, `expected_version >= 1`)
- `startProtectionMode` -> `CR-18.protection.start.v1` (`mutation: true`, `security_references.proof_id`, `expected_version >= 1`)
- `stopProtectionMode` -> `CR-18.protection.stop.v1` (`mutation: true`, `security_references.proof_id`, `expected_version >= 1`)
- `observeProtectionJoin` -> `CR-18.protection.observe_join.v1` (`mutation: true`, `expected_version >= 1`)
- `updateDetectorPolicy` -> `CR-18.detectors.policy.update.v1` (`mutation: true`, `expected_version >= 1`)
- `decideDetectorReview` -> `CR-18.detectors.review.decide.v1` (`mutation: true`, `expected_version >= 1`)
- `mintProtectionStepUpProof` -> executes `CR-14.assurance.browser.start.v1` -> `complete.v1` -> `establish.v1` for `"CR-18.protection.start.v1" | "CR-18.protection.stop.v1"` and returns single-use `reference_id`.

### 2. `apps/mini-app/src/i18n/detectorsCopy.ts`
Complete symmetric RU & EN localization (`DETECTORS_COPY`, `DetectorsCopy`, `formatDetectorStateLabel`, `formatDetectorOutcomeLabel`):
- Zero Cyrillic characters in `DETECTORS_COPY.en`; raw profanity tokens stored in `anti_profanity_ru` / `anti_profanity_en` are never translated.
- Includes honest non-claim observability notice, detector state/outcome formatters, and server error mappings (`CLOCK_UNSAFE`, `ALREADY_ACTIVE`, `STEP_UP_*`, `VERSION_CONFLICT`, `FORBIDDEN`).

### 3. `apps/mini-app/src/screens/ProtectionView.tsx`
- **Exact S7 export seam:**
  ```ts
  export interface ProtectionViewProps {
    locale: "ru" | "en";
    activeTenantId: string;
    subjectId: string;
    permittedActions: readonly string[];
    onGoModeration?: () => void;
    onGoRules?: () => void;
  }
  export function ProtectionView(props: ProtectionViewProps)
  export default ProtectionView;
  ```
- **Locale & policyLocale invariants:**
  - `useEffect(() => { setFeedback(null); setError(null); }, [locale]);` clears stale RU feedback/error banners when switching `ru -> en`.
  - `policyLocale` defaults to `"RU"` and is ONLY updated via `onPolicyLocaleChange` (never auto-reset when UI `locale` changes), preserving raw RU profanity tokens under EN UI and allowing explicit switch to `"EN"`.
- **Exact S6 panel composition:** composes `AntiSpamProfanityPanel`, `AntiFloodPanel`, and `NewcomerRaidPanel` with all locked prop names and callbacks.
- **Required `data-testid`s:** `protection-view`, `protection-refresh-btn`, `protection-nonclaim-banner`, `protection-feedback`, `protection-error`, `protection-offline-banner`, `protection-forbidden-state`.

## Static Verification

- Verified locally via Python static validator: LF-only (`0` CR), `0` tabs, UTF-8 clean, balanced `{}()[]` delimiters, 100% RU/EN key parity in `detectorsCopy.ts` (0 Cyrillic in EN, 0 Cyrillic in `detectors.ts` & `ProtectionView.tsx`), zero forbidden tokens, all non-sibling imports verified exported, exact S6/S7 seam alignment, and strictly 4 new S3 files in `git status`.

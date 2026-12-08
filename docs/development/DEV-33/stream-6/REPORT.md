# DEV-33 Stream 6 (`s6`) Report — Wave 3A Moderation UI Components

- **Branch:** `s6-dev33`
- **Base SHA:** `de580bf50a0f760c4a0797b9a9f5292dccec90aa` (`WAVE2_MERGE`)
- **Exclusive Owned Files (4):**
  1. `apps/mini-app/src/components/ModerationSignalsPanel.tsx` (NEW)
  2. `apps/mini-app/src/components/ModerationMeasuresPanel.tsx` (NEW)
  3. `apps/mini-app/src/components/ModerationEffectivePanel.tsx` (NEW)
  4. `docs/development/DEV-33/stream-6/REPORT.md` (NEW)
- **Mode:** `FUNCTIONAL_TEST` (`TELEGRAM_LIVE_GUI_NOT_RUN=true`, `production_ready=false`, `achieved_level=NONE`)

## Summary of Implementation

1. **`apps/mini-app/src/components/ModerationSignalsPanel.tsx`:**
   - Exact prop contract (`ModerationSignalsPanelProps`) importing wire types from `../api/moderation` and `MODERATION_COPY` + `formatSignalKindLabel` from `../i18n/moderationCopy`.
   - Implements all required `data-testid`s: `moderation-signals-panel`, `signals-filter-select`, `signal-card-${s.signal_id}` (showing `kind`, `bot_proved`, `violation_proved`, `provenance`, `evidence_basis`, `observed_at`, `watermark_at`, `summary`), and `signal-record-form` (when `canRestrict`) with `signal-subject-input`, `signal-kind-select`, `signal-basis-select`, `signal-summary-input`, and `signal-record-submit`.
   - Enforces `telegramIsBot: kind === "TELEGRAM_BOT_FLAG"` and clean ASCII defaults so EN locale contains zero Cyrillic.

2. **`apps/mini-app/src/components/ModerationMeasuresPanel.tsx`:**
   - Exact prop contract (`ModerationMeasuresPanelProps`) importing `ModerationRestrictionWire` / `RestrictionCause` from `../api/moderation` and `MODERATION_COPY` + `formatCauseLabel` from `../i18n/moderationCopy`.
   - Implements all required `data-testid`s: `moderation-measures-panel`, `measure-apply-form` (when `canRestrict`) with `measure-subject-input`, `measure-cause-select`, `measure-until-input`, `measure-reason-input`, `measure-apply-submit`, `restriction-row-${r.id}`, and `restriction-lift-btn-${r.id}` (for `IN_FORCE` restrictions when `canRestrict`).

3. **`apps/mini-app/src/components/ModerationEffectivePanel.tsx`:**
   - Exact prop contract (`ModerationEffectivePanelProps`) importing `EffectiveSubjectWire`, `ExternalFactWire`, `ModerationAuditWire`, `RestrictionCause`, `EffectiveState` from `../api/moderation` and `MODERATION_COPY` + `formatEffectiveStateLabel` + `formatCauseLabel` from `../i18n/moderationCopy`.
   - Implements all required `data-testid`s: `moderation-effective-panel`, `effective-subject-select`, `effective-refresh-btn`, `effective-state-badge`, `effective-dimensions`, `effective-blocking-causes` (`blocking_causes`, `lifted_causes`, `expired_causes`), `effective-deferred-flag` (`raise_rights_deferred`, `external_readback_state`, `external_denies`), external control (`external-state-select`, `external-reason-input`, `external-set-submit`), and `moderation-audit-log`.

## Static Verification

- Verified exact prop interfaces, exported names, and wire-type/i18n imports against `#552`, `#553`, and `docs/development/DEV-33/API_SEAMS.md`.
- Verified 100% RU/EN/interface copy parity across all 3 components, ZERO Cyrillic in EN copy or default values, valid `StatusTone` literals, balanced TSX/JS delimiters, LF-only (`0` CR, `0` TABs, trailing LF), `.moderation-card` + `320px`-safe box sizing and `44px` `.touch-target` buttons, and strictly 4 owned files created.
- Local Windows worktree lacks `node`/`npm`; full `tsc --noEmit` + `vite build` + Chromium E2E runs in Linux CI.

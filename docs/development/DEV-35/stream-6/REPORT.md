# DEV-35 Stream 6 (`s6`) Report — Wave 3A Detector UI Panels

- **Branch:** `s6-dev35`
- **Base SHA:** `a30c67c75432bca645136b12c0872f6f9a53dc91` (`WAVE2_SHA`)
- **Exclusive Owned Files (4):**
  1. `apps/mini-app/src/components/AntiSpamProfanityPanel.tsx` (NEW)
  2. `apps/mini-app/src/components/AntiFloodPanel.tsx` (NEW)
  3. `apps/mini-app/src/components/NewcomerRaidPanel.tsx` (NEW)
  4. `docs/development/DEV-35/stream-6/REPORT.md` (NEW)
- **Mode:** `FUNCTIONAL_TEST` (`TELEGRAM_LIVE_GUI_NOT_RUN=true`, `production_ready=false`, `achieved_level=NONE`)

## Summary of Implementation

1. **`apps/mini-app/src/components/AntiSpamProfanityPanel.tsx`:**
   - Self-contained structural TS interfaces matching `crates/runtime/src/core_ops/detectors/{projection,spam_profanity}.rs` and S3's `ProtectionView.tsx` prop contract (zero cross-stream import race, zero `any`).
   - Implements all 16 required `data-testid`s: `anti-spam-profanity-panel`, `detector-policy-kind-select`, `detector-profanity-locale-select`, `detector-raw-token-preview`, `detector-subject-input`, `detector-event-id-input`, `detector-message-input`, `detector-context-exempt-checkbox`, `detector-evaluate-btn`, `detector-eval-result-badge`, `detector-allowlist-subject-input`, `detector-text-exception-input`, `detector-policy-save-btn`, `detector-review-row-${review_item_id}`, `detector-review-confirm-btn-${review_item_id}`, and `detector-review-falsepos-btn-${review_item_id}`.
   - Strictly renders ONLY the selected `policyLocale` policy's raw `prohibited_tokens` verbatim in `detector-raw-token-preview` (never translates tokens when UI `locale` changes, and avoids leaking RU tokens into DOM when `policyLocale === "EN"`).

2. **`apps/mini-app/src/components/AntiFloodPanel.tsx`:**
   - Self-contained structural TS interfaces matching `detectors/{projection,flood}.rs` and S3's `ProtectionView.tsx` prop contract.
   - Implements all 11 required `data-testid`s: `anti-flood-panel`, `flood-subject-input`, `flood-msg-key-input`, `flood-text-input`, `flood-timestamp-input`, `flood-edit-checkbox`, `flood-observe-btn`, `flood-count-badge`, `flood-episode-badge`, `flood-notice-badge`, and `flood-suppression-table` (wrapped in an `overflow-x: auto` container for `320px` safety).
   - Preserves privacy invariant: displays SHA-256 `message_text_hash` and window metadata only, never raw message text from persisted windows.

3. **`apps/mini-app/src/components/NewcomerRaidPanel.tsx`:**
   - Self-contained structural TS interfaces matching `detectors/{projection,protection}.rs` and S3's `ProtectionView.tsx` prop contract.
   - Implements all 16 required `data-testid`s: `newcomer-raid-panel`, `protection-duration-input`, `protection-reason-select`, `protection-time-input`, `protection-stepup-btn`, `protection-start-btn`, `protection-stop-btn`, `protection-mode-badge`, `protection-join-subject-input`, `protection-join-key-input`, `protection-history-known-checkbox`, `protection-join-time-input`, `protection-now-input`, `protection-observe-join-btn`, `protection-join-outcome-badge`, and always-present `protection-audit-log`.

## Static Verification

- Verified exact prop names, structural wire-field parity against `detectors/projection.rs` + `API_SEAMS.md`, zero `any`, 100% RU/EN/interface copy parity across all 3 panels, ZERO Cyrillic outside `COPY.ru`, valid `StatusTone` values, balanced TSX/JS delimiters, LF-only (`0` CR, `0` TABs, trailing LF), and strictly 4 owned files created.
- Local Windows worktree lacks `node`/`npm`; full `tsc --noEmit` + `vite build` + Chromium E2E runs in Linux CI.

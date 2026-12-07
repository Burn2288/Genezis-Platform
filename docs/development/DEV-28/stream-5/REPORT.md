# DEV-28 Stream 5 (S5) — Wave 2 & Wave 3 Delivery Report (`FC-ATTR-CORRECT`)

- **Branch:** `s5-dev28`
- **Wave 2 Base Commit:** `f869ebc085e8f7ebf899949ce88ede8c083466cf` (backend merged into Wave 3 base `ecf8cdbfcfd326eca3284ceba5c1f53e44b15554`)
- **Wave 3 Base Commit:** `ecf8cdbfcfd326eca3284ceba5c1f53e44b15554`
- **Governance Status:** `FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`

## Exclusive Owned Files

### Wave 2 (Backend — merged into `ecf8cdbfcfd326eca3284ceba5c1f53e44b15554`)
1. `crates/runtime/src/core_ops/onboarding/source_correction.rs`

### Wave 3 (Frontend UI)
2. `apps/mini-app/src/screens/SourceCorrectionPanel.tsx` (NEW)
3. `apps/mini-app/src/screens/OnboardingStatusView.tsx`
4. `apps/mini-app/src/components/AttributionCaptureSummary.tsx`
5. `docs/development/DEV-28/stream-5/REPORT.md`

---

## 1. Wave 2 Backend Summary (`source_correction.rs`)
- **`handle_source_read` (`CR-05.source.read.v1`):** strictly enforces `SourceAnswerRead` (denies `analytics_only_admin` & `owner` without `SourceAnswerRead` -> `403 CAPABILITY_REQUIRED`), requires `SubmissionPrivacyAgent` for cross-subject access, rejects cross-tenant (`404`) and deleted submissions (`404 SUBMISSION_DELETED`), returns closed `{ submission_id, form_version, answer, observed_campaign_id, quality }`.
- **`handle_submission_correct` (`CR-13.submission.correct.v1`):** authorizes `SubmissionPrivacyAgent` or own `SubmissionSelf`, enforces CAS `expected_version` (`409 VERSION_CONFLICT`), validates strictly against frozen `(sub.form_id, sub.form_version)` (`1..=120` Unicode scalar `OTHER` cap, `KNOWN`/`UNKNOWN` `other_text` rejected), syncs DEV-22 5-lane sealed watermark via `record_onboarding_privacy_action`, preserves `observed_invite`/`campaign_id`/`campaign_revision`/`first_touch`/`entry_generation`/grants/membership, bumps `analytics_watermark_epoch`, returns closed `{ submission_id, version, state: "CORRECTED", correction_id }`.
- **`handle_correction_read` (`CR-13.correction.read.v1`):** returns honest `"APPLYING"` + `["restore_barrier"]` until barrier confirmation -> `"CONFIRMED"` / `[]` with zero answer text leaked.

---

## 2. Wave 3 Frontend Summary

### `apps/mini-app/src/screens/SourceCorrectionPanel.tsx` (NEW)
- Self-contained contract wiring via `callContract` (`CR-05.source.read.v1`, `CR-13.submission.correct.v1`, `CR-13.submission.delete.v1`, `CR-13.correction.read.v1`) and `readFrozenForm` (`CR-04.form.read.v1`).
- Gracefully renders `data-testid="source-read-denied"` when server returns `403 FORBIDDEN` (e.g., `owner` or `analytics_only_admin` without `source.answer.read`) without crashing.
- Displays `source-read-panel`, `source-read-quality-badge` (`OBSERVED | SELF_REPORTED | CONFLICT | UNKNOWN`), `source-read-answer-text`, and `source-read-observed-campaign`.
- **Correction flow:** `source-correct-open-btn` opens `source-correct-form` with frozen-version choices `source-correct-choice-${choice_id}`, conditional `source-correct-other-input` (120 Unicode scalar counter + HTML/control guard), `source-correct-submit-btn`, explicit `409 VERSION_CONFLICT` recovery banner (`source-correct-version-conflict` + reload button), `source-correct-saved-banner` (`CORRECTED`), and live `CR-13.correction.read.v1` status (`source-correction-status-badge` + `remaining_projections`).
- **Deletion flow:** `source-delete-open-btn` opens `<SafeDialog testId="source-delete-confirm-dialog">` with `source-delete-confirm-btn`, immediately scrubs local answer state on success, renders `source-delete-status-banner` (`DELETION_PENDING`, noting operational identity/membership/grants remain untouched) and live `source-correction-status-badge`.
- Cleanly disables mutations when `deletionState` is `DELETION_PENDING`/`DELETED`, when `reusedFromSubmissionId` is set, or when submission is not `SUBMITTED`.

### `apps/mini-app/src/screens/OnboardingStatusView.tsx`
- Preserves `OnboardingStatusViewProps` 100% backwards-compatible.
- Updated `decisionNotIssuedBadge` & `decisionNotIssuedDesc` to reference **Roadmap Task №25** (RU: `Задача дорожной карты №25`, EN: `Roadmap Task №25`, removing outdated DEV-28 wording) and added clean `DELETION_PENDING`/`DELETED` status handling.
- Safely extracts optional DEV-28 projection fields (`touch_history`, `first_touch`, `last_touch`, `confirmed_entry_generation`, `reused_from_submission_id`, `correction_id`, `correction_state`, `deletion_state`), forwards them into `AttributionCaptureSummary` (preserving single-instance rendering when `attributionSlot` is passed from `OnboardingWorkspaceView`), and mounts `<SourceCorrectionPanel ... />` whenever `resolvedSubmissionId` is present.

### `apps/mini-app/src/components/AttributionCaptureSummary.tsx`
- Extended `AttributionCaptureSummaryProps` strictly with optional DEV-28 fields (`touchHistory?`, `firstTouch?`, `lastTouch?`, `confirmedEntryGeneration?`, `reusedFromSubmissionId?`, `deletionState?`) keeping all existing callers compatible.
- Renders `touch-first-card`, `touch-last-card`, `touch-history-list`, `reentry-generation-badge`, and `reused-form-badge` when present, updates separation note accurately, and strictly suppresses `self_report` display when submission is `DELETION_PENDING`/`DELETED`.

---

## 3. Static Verification
- Verified LF-only (`0` CR), `0` tabs, trailing LF across all 4 Wave 3 S5 files.
- Verified zero `localStorage`/`sessionStorage`/external fetches, balanced delimiters, all relative TS imports & exported symbols verified against `ecf8cdbfcfd326eca3284ceba5c1f53e44b15554`, 100% RU/EN `COPY` key parity with 0 unused keys, and all locked `data-testid` hooks present.
- Verified `git diff --name-only ecf8cdbfcfd326eca3284ceba5c1f53e44b15554` lists strictly ONLY the 4 Wave 3 S5 files.
- Note: Full `npm run build` (`tsc --noEmit && vite build`) and Chromium E2E run on `ubuntu-24.04` CI (`node`/`tsc` not installed on this Windows worktree host).

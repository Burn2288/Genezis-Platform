# DEV-27 Wave 2 Report — Stream 6 (`s6`): Applicant Form & Durable Draft Save (`FC-FORM-START`, `FC-FORM-RESUME`)

- **Branch:** `s6-dev27`
- **Base Commit:** `32ebff228251e1fde5bec5ce52e54d31c8bd9041`
- **Level / Policy:** `FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`

## Exclusive Owned Files

1. `crates/runtime/src/core_ops/onboarding/draft_save.rs`
2. `apps/mini-app/src/screens/OnboardingFormView.tsx`
3. `docs/development/DEV-27/stream-6/REPORT.md`

---

## 1. Backend Contract Handler (`draft_save.rs` — `CR-04.onboarding.draft.save.v1`)

- Implemented `handle_onboarding_draft_save(onboarding, ctx, req_val)` strictly matching `docs/d2/v2/schemas/CR-04.onboarding.draft.save.v1.schema.json` (`#[serde(deny_unknown_fields)]`, closed response envelope `{ submission_id, version, state: "IN_PROGRESS", last_activity_at, expires_at }`).
- **Security & Ownership:** Rejects `BOOTSTRAP_RESTRICTED`, enforces tenant scope (`require_tenant_scope`), checks `submission.tenant_id == tenant_id` (`404 NOT_FOUND` on cross-tenant mismatch), enforces `submission.subject_id == ctx.subject_id` (`403 FORBIDDEN`), and verifies role-free `OnboardingCapability::SubmissionSelf` via `model::has_capability`.
- **Idempotency & Replay Safety:** Computes deterministic SHA-256 payload digest and checks `check_idempotency` BEFORE expiry/CAS checks and BEFORE mutating. Identical replay returns the stored original ACK (`version`, `last_activity_at`, `expires_at`) with `mutated = false` without extending `expires_at_secs`; mismatched payload returns `409 IDEMPOTENCY_CONFLICT`.
- **State, Expiry, CAS & Frozen Form Enforcement:** Rejects expired (`now_secs >= expires_at_secs`), `EXPIRED`, and `SUBMITTED` attempts with `409 INVALID_STATE`; rejects non-matching `form_version` and stale `expected_version` with `409 VERSION_CONFLICT`; validates optional `answer` strictly against the submission's frozen `(form_id, form_version)` via `model::validate_source_answer` (NFC+trim, blank -> `None`, `1..=120` scalars on `OTHER` only, forbidden on `KNOWN`/`UNKNOWN`, HTML/control chars rejected).
- **Atomic Persistence & Sliding TTL:** Increments `submission.version`, persists normalized `answer` and `accepted_rules` (`rules_accepted_at_secs`), sets `last_activity_at_secs = ctx.now_secs` and `expires_at_secs = ctx.now_secs + DEFAULT_SUBMISSION_TTL_SECS` (7d), and records idempotency, `CommitReceipt`, audit event (`dev27.onboarding.draft.save.v1`), and domain event.
- **Unit Tests (`#[cfg(test)]`):** 5 comprehensive test suites covering valid draft save & sliding 7d TTL, `OTHER` 1..120 bounds + blank normalization + HTML rejection + `KNOWN`/`UNKNOWN` `other_text` rejection, CAS mismatch + frozen `form_version` enforcement, idempotent replay not extending expiry + `IDEMPOTENCY_CONFLICT`, and foreign-owner / expired / already-submitted rejections.

---

## 2. Frontend Screen (`apps/mini-app/src/screens/OnboardingFormView.tsx` — `ONB-FORM`)

- **Exports & Props:** Named `export function OnboardingFormView` and `export default OnboardingFormView`, accepting `{ communityId, submissionId, tenantId?, onSubmitted?, onSaved?, onBack? }`.
- **Frozen Form & Projection Binding:** Loads `readFrozenForm`, `readOnboardingProjection({ view: "SELF" })`, and `readCommunityHome`; parses 4-paragraph text via `parseFormText(form.rules_text)` into structured `Heading`, `Intro`, `Question`, and frozen `Rules` (with explicit `RU` / `EN` locale badge and fallback hint). Resets `accepted_rules` to `false` if a fresh attempt carries a different `rules_version`.
- **Client Dirty State & Zero Browser Storage:** Displays visible `StatusBadge` (`onb-form-save-status`) distinguishing `"Unsaved local edits"` from server-acknowledged `"Saved on server v{version}, expires {date}"`. Never writes `choice_id`, `other_text`, or `accepted_rules` to browser storage, URLs, or console logs, and disables mutations under `OfflineLimitedBanner`.
- **Accessible Validation & State Handling:** Renders `onb-form-error-summary` (`role="alert"`, `tabIndex={-1}`) with programmatic focus movement (`ref.focus()`), field jump triggers, and `useLiveAnnouncer()` assertive announcements. Renders read-only notice on `SUBMITTED`, recovery banner (`POLICY_REPLACED` / `TTL_EXPIRED`) on `EXPIRED`, `UnknownOutcomeBanner` on indeterminate submit transport errors, and localized `ErrorState` on `409 VERSION_CONFLICT`.
- **Canonical `data-testid` Hooks:** `onb-form-view`, `onb-form-heading`, `onb-form-intro`, `onb-form-question`, `onb-form-rules-box`, `onb-form-choice-{choice_id}`, `onb-form-other-input`, `onb-form-rules-checkbox`, `onb-form-save-status`, `onb-form-save-btn`, `onb-form-submit-btn`, `onb-form-error-summary`.

---

## 3. Static Verification

- Verified LF-only (`0` CR), `0` tabs, balanced delimiters across all 3 exclusive files.
- Verified Rust 1.85.0 compatibility: zero `if let ... && ...` let-chains, zero `chrono::Utc::now()`/`Local::now()`, zero unused imports/variables.
- Verified TypeScript imports and exported symbols resolve cleanly against `apps/mini-app/src/` with zero browser storage calls.
- Note: `cargo` and `node`/`npm` are unavailable on this Windows worktree host; full `cargo test`, `tsc --noEmit`, `vite build`, and Playwright E2E will execute in CI (`ubuntu-24.04`).

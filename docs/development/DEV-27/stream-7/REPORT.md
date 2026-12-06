# DEV-27 Stream 7 (`s7`) Report — Source Submission & Onboarding Status (`FC-FORM-SUBMIT`)

## Scope & Ownership
- **Wave / Assignment:** DEV-27 Wave 2 — Source Submission & Onboarding Status (`FC-FORM-SUBMIT`, 10%)
- **Base Commit:** `32ebff228251e1fde5bec5ce52e54d31c8bd9041`
- **Branch:** `s7-dev27`
- **Exclusive Owned Files (strictly 3 files per `OWNERSHIP.md`):**
  1. `crates/runtime/src/core_ops/onboarding/submit.rs`
  2. `apps/mini-app/src/screens/OnboardingStatusView.tsx`
  3. `docs/development/DEV-27/stream-7/REPORT.md`
- **Untouched Boundaries:** Did not modify `onboarding/{mod,model,attribution,draft_save,lifecycle}.rs`, `src/i18n/{ru,en}.ts`, `Cargo.lock`, `Cargo.toml`, `package.json`, `package-lock.json`, `vendor/*`, `docs/d2/v2/*`, or any other stream's files.

## 1. Backend Implementation (`crates/runtime/src/core_ops/onboarding/submit.rs`)

Implemented `handle_source_submit` for `CR-05.source.submit.v1` (`INT-ONB-SOURCE-SUBMIT-v1`):
- **Session & Envelope Validation:**
  - Rejects `BOOTSTRAP_RESTRICTED` sessions (`ensure_not_bootstrap`).
  - Strict `#[serde(deny_unknown_fields)]` request & input parsing (`request_id`, `scope`, `idempotency_key`, `expected_version`, optional `security_references`, `input.{submission_id, form_version, answer, rules_version, accepted_rules}`).
  - Enforces tenant scope (`scope.require_tenant_scope()`) and optional `scope.community_id` match.
- **Idempotency Before Mutation:**
  - Computes domain-separated SHA-256 digest (`sha256_payload_hex`) over `(tenant_id, expected_version, input)`.
  - Calls `check_idempotency` BEFORE any state mutation or state conflict check: identical replay returns the stored original `{ submission_id, version, state: "SUBMITTED" }` as `OnboardingOutcome::read_only`; mismatched payload on reused key returns `409 IDEMPOTENCY_CONFLICT`.
- **Authorization, Expiry, Frozen Version & Answer Validation:**
  - Enforces `accepted_rules == true` (`400 INVALID_REQUEST` on `input.accepted_rules` if false).
  - Verifies community exists in tenant scope, `submission.tenant_id == tenant_id`, `submission.subject_id == ctx.subject_id` (foreign subject rejected `403 FORBIDDEN`), and explicit role-free `OnboardingCapability::SubmissionSelf` on `(tenant_id, community_id, ctx.subject_id)`.
  - Enforces `SubmissionState::InProgress` and `ctx.now_secs < submission.expires_at_secs` (expired attempts transition to `SubmissionState::Expired` with `TTL_EXPIRED` and fail `409 INVALID_STATE` / `SUBMISSION_EXPIRED`).
  - Enforces frozen `form_version`, frozen `rules_version`, and CAS `expected_version` (`409 VERSION_CONFLICT` on mismatch).
  - Loads frozen `FormVersionRecord` `(form_id, form_version)` and validates `SourceAnswer` via `validate_source_answer` (NFC+trim, 1–120 scalars on `OTHER` only, forbidden `other_text` on `KNOWN`/`UNKNOWN`, HTML/control-char rejection).
- **Atomic Commit & Non-Grant Invariant:**
  - Atomically transitions `OnboardingSubmissionRecord` to `SUBMITTED`, increments `version`, stores validated `answer`, `accepted_rules = true`, `rules_accepted_at_secs`, `submitted_at_secs`, and `last_activity_at_secs`.
  - Atomically writes `AttributionTouchRecord::self_report` and `self_reported_at_secs` (or inserts an unobserved touch with `observed_invite: None`, `campaign_id: None`, `observed_synthetic: false`, `observed_at_secs: None` if absent) while strictly preserving `observed_invite`, `campaign_id`, `campaign_revision`, `observed_synthetic`, and `observed_at_secs`.
  - Records `store_idempotency`, `record_commit_receipt`, `push_audit_event(..., "dev27.source.submit.v1", ...)`, and `push_event(..., "INT-ONB-SOURCE-SUBMIT-v1", ...)`.
  - Never creates an `AccessGrant`, `APPROVED` decision, or external Telegram effect.
- **Unit Tests (6 tests):**
  - Atomic submit + NFC normalization + `observed_invite`/`campaign_id` preservation + zero grant mutation.
  - Missing touch insertion without fabricating observed route fields.
  - `accepted_rules = false` and `other_text` on `KNOWN` rejection leaving submission untouched.
  - Stale `form_version`, stale `rules_version`, and CAS `expected_version` conflicts.
  - Idempotent replay (read-only ACK, no duplicate receipts/events), payload mismatch (`409 IDEMPOTENCY_CONFLICT`), and fresh-key resubmit (`409 INVALID_STATE`).
  - Foreign subject denial (`403`), revoked `SubmissionSelf` capability denial (`403`), and TTL-expired submission rejection (`409`).

## 2. Frontend Implementation (`apps/mini-app/src/screens/OnboardingStatusView.tsx`)

Implemented `ONB-STATUS` (`OnboardingStatusView` named + default export):
- **Props & Data Loading:** Accepts `communityId`, optional `tenantId` (falling back to `useHome()` active project), optional `submissionId`, optional `attributionSlot`, optional `onStartOrResume`, optional `onBackToHome`, and optional `onProjectionLoaded`.
- Fetches `readOnboardingProjection({ scope, view: "SELF", community_id, submission_id })` and `readCommunityHome(scope, communityId)` with `LoadingState`, `ErrorState` (showing `correlation_id`), `OfflineLimitedBanner`, and `UnknownOutcomeBanner` (zero auto-retry).
- Includes strictly read-only **Re-check status** button (`onb-status-recheck-btn`) for safe status verification after network timeouts without duplicating submission.
- **5 Explicitly Separated Status Rows (non-color-only `<StatusBadge>` + RU/EN text):**
  1. `OnboardingSubmission` (`onb-status-submission-badge`): `NOT_STARTED` / `IN_PROGRESS` / `SUBMITTED` (styled `info`, never "Approved") / `EXPIRED`, plus `submission_id`, version, frozen `form_version` / `rules_version`, `accepted_rules`, UTC `submitted_at` or `expires_at`, and `expiry_reason`.
  2. `AccessRequest / Decision` (`onb-status-decision-badge`): explicitly `NOT_ISSUED / DEV-28 Queue` (never `APPROVED`).
  3. `AccessGrant` (`onb-status-grant-badge`): explicitly `NONE` (never auto-granted).
  4. `TelegramMembershipObservation` (`onb-status-observation-badge`): explicitly `UNKNOWN` (`Not observed / Telegram membership check is out of DEV-27 scope`).
  5. `Operation` (`onb-status-operation-badge`): explicitly `NONE` (`No live Telegram effect executed`).
- Renders `attributionSlot` when provided (`onb-status-attribution-slot`), self-contained bilingual `COPY[locale]` via `useI18n()`, `>= 44px` touch targets, `320px`-safe layout, and zero browser storage persistence.

## 3. Verification
- Static verification passed on all 3 owned files:
  - LF-only (`0` CR bytes), `0` tabs.
  - Rust 1.85.0 compliance audit: zero `if let ... &&` let-chains, zero `chrono::Utc::now()` / `Local::now()`, zero unused imports/variables, balanced delimiters, all calls verified against `onboarding/{mod,model}.rs`.
  - TypeScript strict audit: zero `localStorage`/`sessionStorage`/URL secret writes, all required `data-testid` hooks verified, all imports/fields matched against `api/{types,onboarding,client}.ts`, `StatusBadge.tsx`, `StateViews.tsx`, and `homeContext.tsx`.
- Note: `cargo` and `tsc` are not installed on this local Windows worktree host; full Rust compilation/unit tests, `tsc`/`vite` build, and Playwright E2E run on GitHub Actions CI.

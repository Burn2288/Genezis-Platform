# DEV-27 Stream 5 (S5) — Wave 2 Delivery Report (`FC-FORM-START`, `FC-FORM-RESUME`)

- **Branch:** `s5-dev27`
- **Base Commit:** `32ebff228251e1fde5bec5ce52e54d31c8bd9041`
- **Governance Status:** `FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`

## Exclusive Owned Files

1. `crates/runtime/src/core_ops/onboarding/lifecycle.rs`
2. `apps/mini-app/src/screens/OnboardingLandingView.tsx`
3. `docs/development/DEV-27/stream-5/REPORT.md`

## Summary of Changes

### 1. Rust Core Onboarding Lifecycle (`crates/runtime/src/core_ops/onboarding/lifecycle.rs`)
- **`handle_onboarding_start` (`CR-04.onboarding.start.v1`):**
  - Strictly enforces non-bootstrap session, tenant scope (`WireScopeSelector`), valid `request_id`/`idempotency_key`/`expected_version >= 1`/`community_id`, idempotency ledger check before mutation, community existence in tenant scope (`404 NOT_FOUND` on foreign communities), and explicit `OnboardingCapability::OnboardingSelf`.
  - Rejects `UNCONFIGURED` communities (`503 TEMPORARILY_UNAVAILABLE` / `COMMUNITY_FORM_UNCONFIGURED`).
  - Handles existing attempts truthfully: active non-expired `IN_PROGRESS` returns the frozen snapshot read-only without creating duplicates or bumping `version`/`expires_at`; expired `IN_PROGRESS` (`now_secs >= expires_at_secs`) transitions to `EXPIRED` (`TTL_EXPIRED`) and starts a fresh attempt (`entry_generation = prev_max + 1`, `version = 1`) bound to the current published `form_id`, `form_version`, `rules_version`, and `initial_space_policy_id`/`revision`; `SUBMITTED` attempts reject duplicate starts with `409 INVALID_STATE`.
  - Atomically inserts `AttributionTouchRecord` into `onboarding.attribution_touches` in the same commit using `lookup_observed_route` (synthetic observed invite/campaign when configured, else `None`/`false`; `self_report = None`, zero `AccessGrant`s created), and records idempotency, `CommitReceipt`, audit (`dev27.onboarding.start.v1`), and event (`onboarding.attempt.started`).
- **`handle_onboarding_resume` (`CR-04.onboarding.resume.v1`):**
  - Enforces non-bootstrap session, idempotency check, community tenant match, and live `OnboardingCapability::OnboardingSelf` re-authorization.
  - Detects TTL expiry (`IN_PROGRESS` + `now_secs >= expires_at_secs` -> `EXPIRED` / `TTL_EXPIRED`) and computes Frozen D2 `next_action` (`COMPLETE` | `SUPPORT` | `UNAVAILABLE`) while NEVER incrementing `version`, `entry_generation`, `last_activity_at_secs`, or `expires_at_secs`.
- **`handle_form_read` (`CR-04.form.read.v1`):**
  - Enforces non-bootstrap session, tenant match (`404 NOT_FOUND` on foreign tenant), explicit `OnboardingCapability::SubmissionSelf`, and strict caller ownership (`403 FORBIDDEN` on cross-subject `submission_id`).
  - Reads the exact frozen `(sub.form_id, sub.form_version)` and returns Frozen D2-compliant `{ form_id, version, rules_text, choices: [{ choice_id, label, kind }], locale, locale_fallback }` localized in `ctx.locale`.
- **Unit tests (`#[cfg(test)] mod tests`):** cover unconfigured vs published start + atomic touch (`comm-gamma` observed vs `comm-alpha` unobserved), frozen refs surviving subsequent v2 publication (with RU/EN localization), resume preserving `version`/`entry_generation`/`expires_at`, TTL expiry detection & restart (`entry_generation = 2`), and foreign-subject/foreign-tenant isolation.

### 2. Onboarding Landing Screen (`apps/mini-app/src/screens/OnboardingLandingView.tsx`)
- Implements `ONB-LANDING` (`data-testid="onb-landing-view"`) with self-contained bilingual `COPY = { ru, en }` via `useI18n()`.
- Loads `readCommunityHome` (`CR-03.home.read.v1`) and `readOnboardingProjection({ view: "SELF" })`, rendering structured 4-paragraph published rules preview (`onb-landing-rules-preview`), frozen attempt references & policy badge (`onb-landing-frozen-refs`), and state-specific actions (`NOT_STARTED` -> `onb-landing-start-btn`, `IN_PROGRESS` -> `onb-landing-resume-btn`, `EXPIRED` with `POLICY_REPLACED`/`TTL_EXPIRED` explanation in `onb-landing-expired-banner` -> `onb-landing-start-btn`, `SUBMITTED` -> `onb-landing-view-status-btn`).
- Handles `LOADING`, `UNCONFIGURED`, `ERROR`, `OFFLINE_LIMITED`, and `UNKNOWN` states cleanly; zero `localStorage`/`sessionStorage` usage.

## Static Verification
- Verified LF-only (`0` CR), `0` tabs, trailing LF across all 3 S5-owned files.
- Verified `0` Rust 1.88 let-chains (`if let ... &&` / `&& let`), `0` ambient `chrono::Utc::now()`/`Local::now()` calls, balanced delimiters across Rust & TypeScript, `0` `localStorage`/`sessionStorage` references, verified TS imports/exports and 100% RU/EN `COPY` key parity.
- Verified strict ownership via `git diff --name-only 32ebff228251e1fde5bec5ce52e54d31c8bd9041`: strictly ONLY the 3 S5-owned files.
- Note: Full `cargo test --locked -p genezis-runtime` and `npm run build` execute on the `ubuntu-24.04` Linux CI runner (`cargo`/`node` not present on this Windows worktree host).

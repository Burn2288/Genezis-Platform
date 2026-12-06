# DEV-27 Stream 8 Report — Initial Attribution Capture & Read Projection (`FC-ATTR-CAPTURE`)

## Scope & Ownership
- **Stream**: `s8`
- **Base commit**: `32ebff228251e1fde5bec5ce52e54d31c8bd9041` (DEV-27 Wave 1 merged)
- **Branch**: `s8-dev27`
- **Exclusive owned files (per `docs/development/DEV-27/OWNERSHIP.md`)**:
  1. `crates/runtime/src/core_ops/onboarding/attribution.rs`
  2. `apps/mini-app/src/components/AttributionCaptureSummary.tsx`
  3. `docs/development/DEV-27/stream-8/REPORT.md`
- **Out-of-scope boundaries respected**: zero edits to `onboarding/mod.rs`, `onboarding/model.rs`, `submit.rs`, `lifecycle.rs`, `apps/mini-app/src/i18n/{ru,en}.ts`, `Cargo.lock`, `vendor/*`, or frozen `docs/d2/v2`. No attribution analytics dashboards, aggregate metrics, re-attribution, or correction lifecycle implemented (reserved for DEV-28+).

## Backend Implementation (`crates/runtime/src/core_ops/onboarding/attribution.rs`)
- Implemented `pub fn handle_onboarding_projection(onboarding: &OnboardingState, authority: &AuthorityState, ctx: &OnboardingContext<'_>, req_val: &Value) -> Result<OnboardingOutcome, OnboardingError>` for `CR-04.onboarding.projection.v1`.
- **Strictly read-only**: always returns `OnboardingOutcome::read_only(...)` with zero mutation to `OnboardingState`, `AuthorityState`, submission versions, expiry timestamps, or attribution touch records.
- **Bootstrap & Scope Guards**: rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`), empty subjects (`401 UNAUTHENTICATED`), invalid IDs/views (`400 INVALID_REQUEST`), and cross-tenant/missing communities (`404 NOT_FOUND`).
- **`view == "SELF"` (default)**:
  - Authorizes `OnboardingCapability::HomeRead | OnboardingSelf | SubmissionSelf` on `(tenant_id, community_id, ctx.subject_id)`.
  - Supports both explicit `submission_id` lookup (strictly enforcing `sub.tenant_id == tenant_id`, `sub.community_id == community_id`, and `sub.subject_id == ctx.subject_id`; cross-subject attempts fail closed with `403 FORBIDDEN`) and latest-submission lookup via `onboarding.latest_submission_for_subject(&comm.community_id, ctx.subject_id)`.
  - Computes read-only effective expiry (`IN_PROGRESS` with `ctx.now_secs >= sub.expires_at_secs` -> `state: "EXPIRED"`, `expiry_reason: "TTL_EXPIRED"`) without mutating persisted state.
  - Builds sanitized `attribution` summary from the matching `AttributionTouchRecord` (keyed by `submission_id` with tenant/community/subject check), strictly preserving separation between observed route context and applicant self-report:
    - `observed_kind`: `"OBSERVED_CONTEXT"` iff `observed_invite.is_some() || campaign_id.is_some()`, else `"UNKNOWN"`.
    - `observed_synthetic`: preserved directly from `touch.observed_synthetic`.
    - `evidence_quality`: `"OBSERVED_AND_SELF_REPORTED"`, `"OBSERVED_ONLY"`, `"SELF_REPORTED_ONLY"`, or `"UNKNOWN"`.
    - `self_report` NEVER populates or overwrites `observed_invite`, `campaign_id`, `campaign_revision`, or `observed_at`.
  - Emits exact `OnboardingSelfProjection` fields (`grant_state: "NONE"`, `decision_state: "PENDING_DEV28"`, `membership_observation: "UNKNOWN"`, `operation_state: "NONE"`).
- **`view == "EDITOR"`**:
  - Evaluates live role-free capability flags (`can_configure_settings`, `can_draft`, `can_preview`, `can_publish`, `can_list_versions`, `can_start_onboarding`, `can_submit`) strictly from `OnboardingState` grants plus `home_projection::subject_has_action` (`authority::policy::current_grant` for `Action::FormPublish` on `Scope::Project` / `Scope::Resource`).
  - `can_publish` is `true` ONLY when BOTH `OnboardingCapability::FormPublish` AND live `AuthorityState` `Action::FormPublish` are held (ensuring `admin` with `FormDraft`/`FormPreview`/`FormConfigure` gets `can_publish: false`, and authority revocation immediately flips `can_publish` to `false`).
  - Rejects actors with no editor capabilities (`member`, `applicant`, `foreign_owner`) fail-closed with `403 FORBIDDEN`.
  - Returns exact `OnboardingEditorProjection` (`community_id`, `community_version`, `active_form_id`, `active_draft_version`, `current_published_version`, `current_rules_version`, `mandatory_rules_replacement`, `capabilities`).
- **Unit tests (`attribution::tests`)**:
  - `self_projection_separates_observed_from_self_report_on_alpha_and_gamma`
  - `self_projection_rejects_cross_subject_submission_and_computes_read_only_expiry`
  - `editor_projection_evaluates_role_free_capabilities_and_draft_pointers`

## Frontend Implementation (`apps/mini-app/src/components/AttributionCaptureSummary.tsx`)
- Named + default export `AttributionCaptureSummary` (`AttributionCaptureSummaryProps`: `attribution: AttributionSummary | null`, `choices?: readonly FormChoiceView[]`, `state?: string`, `locale?: Locale`).
- Self-contained bilingual `COPY[locale]` (`ru` and `en`) consuming `useI18n()` and `formatUtcDateTime(...)` without editing `src/i18n/{ru,en}.ts`.
- Renders two clearly separated blocks:
  1. **Observed Route / Campaign** (`attr-observed-block`, `attr-observed-badge`, `attr-observed-route`, `attr-observed-synthetic-badge`): displays `OBSERVED_CONTEXT` + explicit `(Synthetic test route)` badge when `observed_synthetic=true` alongside `observed_invite`, `campaign_id` (+ revision), and `observed_at`, OR `UNKNOWN` (`No observed invite recorded`) when absent. Never reads or fills observed fields from `self_report`.
  2. **User Self-Report** (`attr-self-report-block`, `attr-self-report-badge`, `attr-self-report-details`, `attr-self-report-kind`, `attr-self-report-other-text`): displays `SELF_REPORTED` with localized choice label + `KNOWN`/`OTHER`/`UNKNOWN` badge + optional trimmed `other_text`, or `Not yet submitted`.
- Displays overall evidence quality badge (`attr-evidence-quality`) and explicit DEV-27 separation/scope notice.
- Mobile-first `320px`-safe (`minWidth: 0`, `maxWidth: "100%"`, `.mono-id` wrapping), accessible non-color `StatusBadge` icons, zero browser storage or raw payload dumps.

## Static Verification
- **Formatting**: LF-only (`0` CR bytes) and `0` tabs verified across all 3 owned files.
- **Rust 1.85.0 checks**: `0` let-chains (`if let ... &&`), `0` ambient clock calls (`Utc::now`/`Local::now`), `0` `#![allow(unused_*)]` suppressions, balanced delimiters, all struct fields/imports audited against `onboarding/mod.rs`, `onboarding/model.rs`, `home_projection.rs`, and `authority/model.rs`.
- **TypeScript checks**: balanced delimiters, `0` forbidden storage/console/eval/raw-dump patterns, strict type alignment with `apps/mini-app/src/api/types.ts`, `StatusBadge.tsx`, and `i18n/index.ts`.
- **Toolchain note**: `cargo`/`rustc`/`node`/`tsc` are not installed in this worker worktree; full compilation, unit tests, and Playwright E2E tests execute in Wave 3 / CI.

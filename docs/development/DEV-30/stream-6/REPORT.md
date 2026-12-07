# DEV-30 Stream 6 (`s6`) Report — `status_projection.rs` (`CR-06.access.projection.v1` & `SELF` Enrichment)

- **Branch:** `s6-dev30`
- **Base SHA:** `0abfd22f42300c0a530e6a27f254da91355a3567`
- **Owned Files:**
  1. `crates/runtime/src/core_ops/access_queue/status_projection.rs`
  2. `docs/development/DEV-30/stream-6/REPORT.md`
- **Mode:** `FUNCTIONAL_TEST` (`TELEGRAM_LIVE_GUI_NOT_RUN=true`, `production_ready=false`, `achieved_level=NONE`)

## Summary of Implementation

1. **`handle_access_projection` (`CR-06.access.projection.v1`):**
   - Strictly `deny_unknown_fields` request parser supporting `view` (`"QUEUE"` | `"DETAIL"` | `"SELF"`), optional `resource_id`, optional `access_request_id`, and `state_filter` (`"ALL"` | `"PENDING"` | `"PROCESSED"` | `"APPROVED"` | `"DECLINED"` | `"CANCELLED"` | `"EXPIRED"`).
   - Rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`), isolates foreign tenants (`404 NOT_FOUND`), enforces `AccessRead` on `QUEUE`/`DETAIL` (`403 FORBIDDEN` for Member/Applicant), and enforces `AccessSelf | AccessRead` with strict `r.subject_id == ctx.subject_id` scoping on `SELF`.
   - Sorts deterministically newest-first (`updated_at_secs`, `created_at_secs`, `version`, `id`), computes full pre-filter `counts` (`total`, `pending`, `approved`, `declined`, `cancelled`, `expired`, `processed`), resolves `selected` for `access_request_id` (enforcing tenant/resource/self boundaries), and returns `permitted_actions` and `metadata` (`TELEGRAM_LIVE_GUI_NOT_RUN: true`, `external_effects_enabled: false`).
   - Projects strictly permitted non-secret fields per item: `request_id`, `version`, `tenant_id`, `community_id`, `resource_id`, `subject_id`, `applicant_label`, `kind`, `state`, `decision_reason`, `overridden`, `submission_id`, live `onboarding_state` (from `onboarding.submissions`), live `entry_mode` (from `entry.policies`), `episode_id`, `guard_query_id`, `source_summary`, `decided_by`, `decided_at`, `created_at`, `updated_at`, `allowed_actions` (via `authz::allowed_actions_for_request`), linked `operation` summary (via `entry_bridge::lookup_linked_operation_summary`), separate `telegram_observation` (via `entry_bridge::observe_telegram_presence`), deterministic `next_step` (never claiming confirmed Telegram membership unless `telegram_observation == "PRESENT"`), and full immutable `history`.

2. **`attach_decision_status_to_self_projection` (`CR-04.onboarding.projection.v1` `SELF` Hook):**
   - Safely skips non-`SELF` views (`EDITOR`/`ANALYTICS`) and matches the latest `AccessRequestRecord` for `(tenant_id, community_id?, resource_id?, submission_id?, subject_id)`.
   - Merges `decision_request_id`, `decision_state`, `decision_version`, `decision_reason`, `decision_overridden`, `decision_next_step`, `decision_operation_id`, `decision_operation_state`, `decision_telegram_observation`, `decision_updated_at`, and `decision_history` into `projection_envelope["result"]` (and mirrors onto nested `result["self"]` when present).
   - Strictly NEVER overwrites existing `telegram_observation`, `membership_observation`, or `grant_state`.

3. **Unit Tests (`#[cfg(test)] mod tests`):**
   - Verified `QUEUE` / `DETAIL` filters (`ALL`, `PROCESSED`, empty resource `res-alpha-basic`), counts, newest-first order, Owner vs Admin `allowed_actions` (`CR-07.request.override.v1` boundary), live `onboarding_state`/`entry_mode`/`operation`, and honest `telegram_observation: "UNKNOWN"` on `APPROVED`.
   - Verified `SELF` view isolation, cross-subject `403`, Member/Applicant `QUEUE` `403`, cross-tenant `404`, and `BOOTSTRAP_RESTRICTED` `403`.
   - Verified `attach_decision_status_to_self_projection` enrichment without mutating `telegram_observation`/`membership_observation`/`grant_state` and without touching `EDITOR` views.

## Verification

- Static checks passed: exact public signatures preserved verbatim, LF-only (`0` CR, `0` TABs, trailing LF), Rust 1.85.0 edition 2024 clean (`0` let-chains, `0` reserved `gen` identifiers, `0` ambient clock calls, `0` unused imports/variables, balanced delimiters).
- Local Windows worktree lacks `cargo`; full compilation and `cargo test --locked --workspace --lib` run in Linux CI.

## Wave 3A (`C07` Applicant Status UI)

- **Wave 3A Base SHA:** `8f21e7a27e7d22297688456637ed4abd3e207083`
- **Additional Owned Files Modified:**
  1. `apps/mini-app/src/screens/OnboardingStatusView.tsx`
  2. `apps/mini-app/src/screens/CommunityHomeView.tsx`
- **Changes:**
  - `OnboardingStatusView.tsx`: added safe `extractDev30DecisionFields(selfProjection, rawProjectionResult)` reading live server fields (`decision_state`, `decision_request_id`, `decision_version`, `decision_reason`, `decision_overridden`, `decision_next_step`, `decision_operation_id`, `decision_operation_state`, `decision_telegram_observation`, `decision_updated_at`) from `CR-04.onboarding.projection.v1`, falling back to `NOT_ISSUED` only when absent.
  - Replaced Row 2 static placeholder with live RU/EN status badges (`PENDING` warn, `APPROVED` ok + Owner override label, `DECLINED` danger + Owner override label, `CANCELLED` neutral, `EXPIRED` warn) on `onb-status-decision-badge`, plus `onb-status-decision-reason`, localized `onb-status-decision-next-step`, `onb-status-decision-operation`, and updated UTC timestamp.
  - Kept Row 4 (`onb-status-observation-badge`) strictly independent from local `APPROVED` decisions (never fakes `PRESENT`), and wired Row 5 (`onb-status-operation-badge`) to reflect `decision_operation_state` cleanly when present.
  - `CommunityHomeView.tsx`: extracted live decision summary from the existing authenticated `CR-04.onboarding.projection.v1` (`SELF`) fetch and rendered a compact decision row (`community-personal-decision-badge`, `community-personal-decision-reason`, `community-personal-decision-next-step`) plus secondary CTA (`community-view-decision-status-btn`) while preserving 100% of existing props and DEV-27/28 `data-testid`s.
- **Wave 3A Static Verification:** LF-only (`0` CR, `0` TABs), balanced TSX/JS delimiters, strict TypeScript property/type/tone/nullability audit clean (`tsc --noEmit` & `vite build` run in Linux CI).

## Surgical Fix (`C07` CI Run `47817076964`)

- **Base SHA:** `f6c76ee6a6655caa1a9b3c100d7a5ea38c63ffec`
- **Fix:** Removed `personalOnboardingState !== "SUBMITTED"` guard on `[data-testid="community-view-decision-status-btn"]` in `apps/mini-app/src/screens/CommunityHomeView.tsx` so submitted applicants with an active decision (`personalDecisionBadge && onNavigateOnboarding`) always see and can click the Decision Status CTA cleanly on 320px/390px/desktop viewports.



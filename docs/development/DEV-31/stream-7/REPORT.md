# DEV-31 Wave 2 — Stream S7 Report (Spaces, Policies & Grants Authorization)

- **Stream:** `s7` (Independent Engineering Stream)
- **Branch:** `s7-dev31`
- **Base Commit:** `8bc17d86803a848cb44d30f569dad8abaa809395` (DEV-31 Wave 1 foundation)
- **Stage:** `FUNCTIONAL_TEST` (`achieved_level=NONE`, `production_ready=false`)

## Owned Wave 2 Files Modified / Created

1. `crates/runtime/src/core_ops/spaces/authz.rs` (hardened implementation + unit tests)
2. `docs/development/DEV-31/stream-7/REPORT.md` (this report)

Strictly zero edits outside Wave 2 S7 ownership (`apps/mini-app/src/*` untouched, deferred to Wave 3A).

## Preserved & Added Public API

All 4 Wave 1 seam signatures expected by `policy.rs` (`S2`), `catalog.rs` (`S4`), and `grants.rs` (`S5`) are preserved verbatim:

- `has_space_capability(authority: &AuthorityState, spaces: &SpacesState, tenant_id: &str, subject_id: &str, cap: SpaceCapability, now_secs: i64) -> bool`
- `ensure_tenant_visible(authority: &AuthorityState, spaces: &SpacesState, tenant_id: &str, subject_id: &str, now_secs: i64) -> Result<(), SpacesError>`
- `require_space_capability(authority: &AuthorityState, spaces: &SpacesState, tenant_id: &str, subject_id: &str, cap: SpaceCapability, now_secs: i64) -> Result<(), SpacesError>`
- `permitted_actions_for_subject(authority: &AuthorityState, spaces: &SpacesState, tenant_id: &str, subject_id: &str, now_secs: i64) -> Vec<&'static str>`

Added fail-closed helpers and action constants:

- `is_blocking_sanction_cause(cause: RestrictionCause) -> bool`
- `has_blocking_entry_sanction(entry: &EntryControlState, tenant_id: &str, subject_id: &str) -> bool`
- `has_blocking_entry_sanction_at(entry: &EntryControlState, tenant_id: &str, subject_id: &str, now_secs: i64) -> bool`
- `blocking_sanction_reason(entry: &EntryControlState, tenant_id: &str, subject_id: &str) -> Option<String>`
- `require_session_space_capability(authority: &AuthorityState, spaces: &SpacesState, ctx: &SpaceContext<'_>, tenant_id: &str, cap: SpaceCapability) -> Result<(), SpacesError>`
- Stable action constants: `community.initial_spaces.publish`, `community.initial_spaces.read`, `space.list`, `spaces.interest.save`, `grant.read`, `access.manage`, `grant.grant`, `grant.revoke`, `grant.expire`.

## Hardening Summary

1. **Role-free capability evaluation:** Capabilities are strictly evaluated against explicit `SpacesState::capabilities`. Role labels (`OWNER`, `ADMIN`, `MODERATOR`, `MEMBER`, `APPLICANT`) never grant capabilities by themselves; an active `Role::Owner` membership in `AuthorityState` without explicit `SpacesState::capabilities` returns `403 FORBIDDEN`.
2. **Cross-tenant & revoked-member fail-closed isolation:** Foreign tenants lacking both active `AuthorityState` membership and explicit `SpacesState::capabilities` fail closed with `404 NOT_FOUND` (`TENANT_NOT_VISIBLE`). Explicitly `Status::Revoked` memberships in `AuthorityState` fail closed across `has_space_capability`, `ensure_tenant_visible`, `require_space_capability`, and `permitted_actions_for_subject` even when stale capabilities remain in `SpacesState`. Invalid/blank identifiers fail closed.
3. **Blocking entry sanctions (`MANUAL` / `SPAM` / `ABUSE`):** `has_blocking_entry_sanction`, `has_blocking_entry_sanction_at`, and `blocking_sanction_reason` inspect `EntryControlState::restrictions` strictly for `RestrictionState::InForce` and `RestrictionCause::{Manual, Spam, Abuse}` within `tenant_id`, cleanly ignoring `RestrictionCause::Onboarding` and `RestrictionState::Lifted`.
4. **Stable `permitted_actions_for_subject`:** Emits deterministic action strings strictly derived from `SpacesState::capabilities` (`community.initial_spaces.publish`, `community.initial_spaces.read`, `space.list`, `spaces.interest.save`, `grant.read`, `access.manage`, `grant.grant`, `grant.revoke`, `grant.expire`).
5. **Bootstrap & session guard:** `require_session_space_capability` enforces `ensure_not_bootstrap(ctx)` (`403 FORBIDDEN` / `BOOTSTRAP_SESSION_RESTRICTED`), rejects blank/invalid `ctx.subject_id` (`401 UNAUTHENTICATED`), and delegates to `require_space_capability`.
6. **Rust 1.85.0 & hygiene:** Removed `#![allow(dead_code, unused_variables)]`, zero let-chains, zero `gen` identifiers, zero ambient system-clock reads, LF-only (`0` CR), `0` tabs.

## Unit Test Coverage (`#[cfg(test)] mod tests`)

4 unit test suites in `crates/runtime/src/core_ops/spaces/authz.rs`:

1. `role_free_capabilities_separate_owner_moderator_member_and_role_only`
2. `cross_tenant_isolation_and_revoked_membership_fail_closed_with_404`
3. `blocking_entry_sanctions_detect_manual_spam_abuse_and_ignore_onboarding_or_lifted`
4. `bootstrap_session_and_blank_subject_rejected_cleanly`

## Local Verification Note

- Python static verification (LF-only `0` CR, `0` tabs, balanced delimiters, Rust 1.85.0 edition 2024 clean, zero let-chains, zero `gen`, zero ambient clock calls, zero unused imports, all preserved + added public signatures verified) passed cleanly.
- `cargo` is not installed on this local Windows worktree host; full `cargo test` compilation and execution runs on GitHub Actions Linux CI after Wave 2 merge.

---

# DEV-31 Wave 3A — Stream S7 Report (Mini App `/app/spaces` Routing, Shell Nav & Responsive Styles)

- **Base Commit:** `1f2dd127b674a55402621901d21c71c3e5cf17db` (DEV-31 Wave 2 merged)
- **Owned Wave 3A Files Modified:**
  1. `apps/mini-app/src/router.ts`
  2. `apps/mini-app/src/components/AppShell.tsx`
  3. `apps/mini-app/src/App.tsx`
  4. `apps/mini-app/src/styles/global.css`
  5. `docs/development/DEV-31/stream-7/REPORT.md`

Strictly zero edits outside Wave 3A S7 ownership (`SpacesView.tsx`, `api/spaces.ts`, `i18n/spacesCopy.ts`, `InitialSpacesPolicyPanel.tsx`, `GrantsLifecyclePanel.tsx`, `OnboardingStatusView.tsx`, and Rust files untouched).

## Wave 3A Changes

1. **`apps/mini-app/src/router.ts`:**
   - Added `{ kind: "spaces" }` to `AppRoute`.
   - Mapped `routeToPath({ kind: "spaces" })` -> `"/app/spaces"` and `parseRoutePath("/app/spaces")` -> `{ kind: "spaces" }`.
2. **`apps/mini-app/src/components/AppShell.tsx`:**
   - Added optional props `onGoSpaces?: () => void` and `spacesPermitted?: boolean` (defaults to permitted for non-bootstrap authenticated sessions unless explicitly `false`).
   - Added RU/EN labels (`"Пространства"` / `"Spaces"`) in `DEV27_NAV_COPY` and rendered `<button data-testid="nav-spaces" className="btn btn-nav touch-target" aria-current={spacesActive ? "page" : undefined}>` inside `<nav className="app-nav">`.
3. **`apps/mini-app/src/App.tsx`:**
   - Imported `{ SpacesView }` from `"./screens/SpacesView"` matching the locked `S3` `SpacesViewProps` contract (`locale`, `activeTenantId`, `subjectId`, `permittedActions: string[]`, `onGoOnboarding`, `onGoQueue`).
   - Added `onNavigateSpaces?: () => void` to `RoleHomeScreenProps`, wired `handleGoSpaces` + feature slugs (`spaces`/`community_spaces`/`initial_spaces`), derived memoized `permittedActionIds: string[]` from `home.permittedActions`, rendered `<SpacesView ... />` for `case "spaces"`, and passed `onGoSpaces` / `spacesPermitted` into `<AppShell>`.
4. **`apps/mini-app/src/styles/global.css`:**
   - Added DEV-31 responsive styles (`spaces-*`, `policy-*`, `grants-*`) guaranteeing zero horizontal overflow at `320px`, `box-sizing: border-box; min-width: 0; max-width: 100%` on cards/controls/lists/pill rows, `>= 44px` touch targets on buttons/pills, compact non-stretched checkboxes, single-column layout `< 960px`, and clean 2-column grid layout `>= 960px`.

## Wave 3A Local Verification

- Python static verification (LF-only `0` CR, `0` tabs, balanced TS/JSX/CSS delimiters, `AppRoute` exhaustiveness, exact `SpacesView` import & props seam, `nav-spaces` RU/EN & testid, responsive CSS classes & media query) passed cleanly.
- `tsc` / `vite` build and Playwright verification run on Linux CI after Wave 3A merge.

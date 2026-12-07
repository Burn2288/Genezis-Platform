# DEV-30 Wave 2 — Stream S7 Report (Decision Queue Authorization)

- **Stream:** `s7` (Independent Engineering Stream)
- **Branch:** `s7-dev30`
- **Base Commit:** `0abfd22f42300c0a530e6a27f254da91355a3567` (DEV-30 Wave 1 foundation)
- **Stage:** `FUNCTIONAL_TEST` (`achieved_level=NONE`, `production_ready=false`)

## Owned Files Modified / Created

1. `crates/runtime/src/core_ops/access_queue/authz.rs` (hardened implementation + unit tests)
2. `docs/development/DEV-30/stream-7/REPORT.md` (this report)

Strictly zero edits outside S7 ownership.

## Preserved & Added Public API

All 6 Wave 1 seam signatures expected by `S2`/`S4`/`S5`/`S6` are preserved verbatim:

- `has_access_capability(authority: &AuthorityState, queue: &AccessQueueState, tenant_id: &str, subject_id: &str, cap: AccessCapability, now_secs: i64) -> bool`
- `ensure_tenant_visible(authority: &AuthorityState, queue: &AccessQueueState, tenant_id: &str, subject_id: &str, now_secs: i64) -> Result<(), AccessQueueError>`
- `require_access_capability(authority: &AuthorityState, queue: &AccessQueueState, tenant_id: &str, subject_id: &str, cap: AccessCapability, now_secs: i64) -> Result<(), AccessQueueError>`
- `actor_role_label(authority: &AuthorityState, tenant_id: &str, subject_id: &str) -> &'static str`
- `allowed_actions_for_request(authority: &AuthorityState, queue: &AccessQueueState, record: &AccessRequestRecord, subject_id: &str, now_secs: i64) -> Vec<&'static str>`
- `permitted_actions_for_subject(authority: &AuthorityState, queue: &AccessQueueState, tenant_id: &str, subject_id: &str, now_secs: i64) -> Vec<&'static str>`

Added public helpers and constants:

- `can_view_request_detail(authority: &AuthorityState, queue: &AccessQueueState, record: &AccessRequestRecord, subject_id: &str, now_secs: i64) -> bool`
- `require_session_access_capability(authority: &AuthorityState, queue: &AccessQueueState, ctx: &AccessContext<'_>, tenant_id: &str, cap: AccessCapability) -> Result<(), AccessQueueError>`
- `CMD_ACCESS_CANCEL`, `CMD_REQUEST_DECIDE`, `CMD_REQUEST_OVERRIDE`

## Hardening Summary

1. **Role-free capability evaluation:** Capabilities are strictly evaluated against explicit `AccessQueueState::subject_capabilities`. Presentation-only `actor_role_label` (`OWNER`, `ADMIN`, `MODERATOR`, `MEMBER`, `APPLICANT`) is never used in authorization predicates. Even an active `Role::Owner` membership in `AuthorityState` without explicit grants receives `403 FORBIDDEN`.
2. **Cross-tenant isolation (`404 NOT_FOUND`):** `ensure_tenant_visible` and `require_access_capability` isolate foreign tenants (lacking both active `AuthorityState` membership and explicit `AccessQueueState` grants for `tenant_id`) with `404 NOT_FOUND` (`TENANT_NOT_VISIBLE`). Visible tenants missing the required capability fail closed with `403 FORBIDDEN` (`CAPABILITY_REQUIRED`).
3. **Owner-only `request.override` boundary:** `CR-07.request.override.v1` is emitted in `allowed_actions_for_request` strictly when `record.state.is_decided()` and explicit `AccessCapability::RequestOverride` is held. Admin and Moderator callers with `access.read` + `request.decide` receive `403 FORBIDDEN` on `RequestOverride` and never receive `CR-07.request.override.v1`.
4. **Revocation & identifier hygiene:** Explicitly `Status::Revoked` memberships in `AuthorityState` fail closed across `has_access_capability`, `ensure_tenant_visible`, `can_view_request_detail`, `allowed_actions_for_request`, and `permitted_actions_for_subject` even if stale queue capabilities remain. Empty, whitespace-only, or malformed opaque IDs fail closed.
5. **Request detail visibility (`can_view_request_detail`):** Permits viewing only when tenant is visible and either explicit `AccessCapability::AccessRead` is held on `record.tenant_id`, or explicit `AccessCapability::AccessSelf` is held and `record.subject_id == subject_id`. Foreign tenants always return `false`.
6. **Bootstrap session enforcement (`require_session_access_capability`):** Delegates to `ensure_not_bootstrap(ctx)` (`403 FORBIDDEN` / `BOOTSTRAP_SESSION_RESTRICTED`), rejects blank/invalid `ctx.subject_id` (`401 UNAUTHENTICATED`), and enforces `require_access_capability`.
7. **Rust 1.85.0 & hygiene:** Removed `#![allow(dead_code, unused_variables)]`, zero let-chains, zero `gen` identifiers, zero ambient system-clock reads, LF-only (`0` CR), `0` tabs.

## Unit Test Coverage (`#[cfg(test)] mod tests`)

8 unit tests in `crates/runtime/src/core_ops/access_queue/authz.rs`:

1. `owner_override_allowed_on_decided_requests_and_decide_on_pending`
2. `admin_and_moderator_decide_allowed_but_override_strictly_denied`
3. `role_label_alone_never_grants_override_or_queue_capabilities`
4. `member_and_applicant_queue_denied_with_403_while_own_pending_allows_cancel`
5. `foreign_tenant_isolated_fail_closed_with_404`
6. `revoked_membership_fails_closed_even_with_stale_queue_grants`
7. `bootstrap_session_and_empty_subject_rejected_cleanly`
8. `can_view_request_detail_enforces_reviewer_self_and_cross_tenant_boundaries`

## Local Verification Note

- Static verification (Python AST/lexing check for Rust 1.85.0 syntax, balanced delimiters, LF-only, zero tabs, zero let-chains, zero `let gen`, zero ambient clock calls, preserved signatures) passed cleanly.
- `cargo` is not installed on this local Windows worktree host; full `cargo test` compilation and execution runs on GitHub Actions Linux CI during Wave 3 integration.

---

# DEV-30 Wave 3A — Stream S7 Report (Mini App Routing, Shell Nav & Responsive Styles)

- **Base Commit:** `8f21e7a27e7d22297688456637ed4abd3e207083` (DEV-30 Wave 2 integrated)
- **Owned Wave 3A Files Modified:**
  1. `apps/mini-app/src/router.ts`
  2. `apps/mini-app/src/App.tsx`
  3. `apps/mini-app/src/components/AppShell.tsx`
  4. `apps/mini-app/src/styles/global.css`
  5. `docs/development/DEV-30/stream-7/REPORT.md`

Strictly zero edits to `DecisionQueueView.tsx` (`S3`), `OnboardingStatusView.tsx` (`S6`), or any Rust file.

## Wave 3A Changes

1. **`apps/mini-app/src/router.ts`:**
   - Added `{ kind: "queue" }` to `AppRoute`.
   - Mapped `routeToPath({ kind: "queue" })` -> `"/app/queue"` and `parseRoutePath("/app/queue")` -> `{ kind: "queue" }`.
   - Kept `isHomeRoute` excluding `"queue"` so back navigation works cleanly from `/app/queue`.
2. **`apps/mini-app/src/App.tsx`:**
   - Imported `{ DecisionQueueView }` from `"./screens/DecisionQueueView"` (`{ onBack?: () => void; onOpenEntryControl?: () => void }` seam from `S3`).
   - Added `onNavigateQueue?: () => void` to `RoleHomeScreenProps` and wired `handleGoQueue` into `sharedRoleProps` and `handleGoFeature` (`"queue"`, `"decision_queue"`, `"access_queue"`).
   - Derived role-free `canViewQueue` strictly from `home.hasPermittedAction(...)` (`"access.read"`, `"request.decide"`, `"request.override"`, `"CR-06.access.list.v1"`, `"CR-07.request.decide.v1"`).
   - Handled `case "queue"` in `AppRouterView` rendering `<DecisionQueueView onBack={handleBack} onOpenEntryControl={handleGoEntryControl} />` and passed `onGoQueue` / `canViewQueue` into `<AppShell>`.
3. **`apps/mini-app/src/components/AppShell.tsx`:**
   - Added optional `onGoQueue` and `canViewQueue` props, RU/EN labels (`"Очередь"` / `"Queue"`), and `queueActive` / `queuePermitted` checks.
   - Rendered compact `<button data-testid="nav-queue" className="btn btn-nav touch-target">` strictly gated on `showMgmtNav && onGoQueue && queuePermitted` (`>= 44px` touch target). Members and Applicants lacking queue capabilities do not see `nav-queue`, while direct URL entry to `/app/queue` reaches `DecisionQueueView` for server `403 FORBIDDEN`.
4. **`apps/mini-app/src/styles/global.css`:**
   - Added `.btn-ok` (+ hover states on `.btn-danger` / `.btn-ok`) and DEV-30 responsive classes `.queue-workspace`, `.queue-grid`, `.queue-card`, `.queue-card--selected`, `.queue-history`, `.queue-history-item`, `.queue-confirm-box` (`--ok`, `--warn`, `--danger`), and `.field-textarea` / `textarea.input` constraints guaranteeing `box-sizing: border-box; min-width: 0; max-width: 100%` and `>= 44px` touch targets across `320px`, `390px`, and `1280px` viewports.

## Wave 3A Local Verification

- Static verification (LF-only `0` CR, `0` tabs, balanced TS/JSX/CSS delimiters, exhaustiveness across all `AppRoute` switches, exact `DecisionQueueView` import seam, `nav-queue` gating, CSS class presence) passed cleanly.
- `tsc` / `vite` build and Playwright verification run on Linux CI after `S3`/`S6`/`S7` Wave 3A merge.

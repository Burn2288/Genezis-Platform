# DEV-25 Stream 5 (`s5`) — Owner & Admin Home Screens

## Exclusive Owned Files

1. `apps/mini-app/src/screens/OwnerHome.tsx`
2. `apps/mini-app/src/screens/AdminHome.tsx`
3. `docs/development/DEV-25/stream-5/NOTES.md`

Base commit: `59d55457104c8624faaeb29d315ea1b79c050bf1` (`origin/dev/dev-25-mini-app-shell`).

---

## 1. `OwnerHome.tsx` (`data-testid="home-owner"`)

- **Exports:** `export function OwnerHome(props: RoleHomeScreenProps)` and `export default OwnerHome;`.
- **Full UI state handling (`home.viewState`):**
  - `LOADING` -> `<LoadingState />` (`state-loading`)
  - `EMPTY` -> `<EmptyState />` (`state-empty`) with refresh action
  - `ERROR` -> `<ErrorState onRetry={...} />` (`state-error`) with localized code & correlation ID
  - `OFFLINE_LIMITED` -> `<OfflineLimitedBanner />` (`state-offline`) + read-only safe summary from `home.offlineSnapshot` (`owner-offline-summary`) + cleared/disabled actions and disabled diagnostics notice
  - `UNKNOWN` -> `<UnknownOutcomeBanner onCheckState={...} />` (`state-unknown`, never auto-resends mutations)
  - `READY` -> full Owner workspace view
- **Active Project & Community Context (`owner-project-summary`, `owner-community-summary`):**
  - Displays authoritative project name, ID, version, and localized state `StatusBadge` (with safe fallback mapping compatible both before and after `s7`'s i18n enum update).
  - Displays community name, description, publication state (`PUBLISHED` vs `UNCONFIGURED`, with `unconfiguredRulesNotice`), rules version, observation status, and UTC `observed_at`.
  - Shows explicit non-authority notice (`data-testid="role-label-notice"`, `t.home.roleLabelOnlyNotice`).
- **Dynamic Server-Driven Actions (`data-testid="permitted-actions-list"`):**
  - Renders ONLY commands present in `home.permittedActions`, grouped by Owner domain (`project_byob`, `team_access`, `rules_forms`, `support_other`) without rendering any ungranted domain or control.
  - Each action uses `<ActionCard>` (`data-testid="action-card-<command_id>"`, `data-testid="action-trigger-<command_id>"`).
  - Guarded preflight commands (`CR-09.rule.publish.v1`, `CR-01.binding.rotate.v1`) invoke `home.preflightGuardedAction(...)` and display the live server outcome inside `<SafeDialog testId="guarded-action-dialog">`: honest `403 FORBIDDEN` (`preflight-error`) if revoked, or honest `FUTURE_ROUTE_DEV26` / `INVALID_STATE` (`preflight-outcome-info`) with correlation ID (never faking mutation success).
  - Live read commands (`CR-01.project.read.v1`, `CR-01.project.list.v1`) invoke `home.loadProjectDetail` / `home.loadProjectList` and display real server projections in `SafeDialog`.
  - Scheduled future modules navigate cleanly via `onNavigateFeature(...)` (`project_setup`, `team_management`, `onboarding_forms`, `moderation_console`).
- **Independent Diagnostics Gating (`data-testid="diagnostics-panel"`):**
  - Strictly checks `home.hasPermittedAction("CR-10.diagnostics.read.v1")`. Never assumes Owner has diagnostics access.
  - When absent: displays `t.home.diagnosticsDeniedNotice` (`diagnostics-denied-notice`) with no enabled load trigger (plus localized `403 FORBIDDEN` `ErrorState` if a server denial error is present).
  - When permitted: displays `t.home.diagnosticsGrantedNotice` and enables `data-testid="diagnostics-load-btn"` calling `home.loadDiagnostics(...)`, rendering safe redacted diagnostic entries or server error envelopes.

---

## 2. `AdminHome.tsx` (`data-testid="home-admin"`)

- **Exports:** `export function AdminHome(props: RoleHomeScreenProps)` and `export default AdminHome;`.
- **Distinct Admin Layout (not a copy of `OwnerHome`):**
  - **Granted Project Scope (`admin-project-summary`):** displays granted project context, version, state badge, active server grants count (`admin-grants-count`), and `role-label-notice`.
  - **Draft vs. Published Separation (`data-testid="draft-vs-published-notice"`):** explicitly renders `t.home.draftVsPublishedNotice`, current publication state (`PUBLISHED` vs `UNCONFIGURED`), rules version, and read-only authority indicators for `CR-09.rule.publish.v1` (`admin-rule-publish-status`) and `CR-04.form.publish.v1` (`admin-form-publish-status`) without exposing ungranted publish actions.
  - **Operational Review Paths (`data-testid="admin-review-paths"`):** summarizes only active granted review/triage lanes (`CR-07.request.decide.v1`, `CR-11.ticket.list.v1`, `CR-11.appeal.review.v1`, `CR-11.ticket.create.v1`, `CR-08.restriction.apply.v1`) without duplicating `action-card-*` test IDs.
  - **Permitted Actions (`data-testid="permitted-actions-list"`):** renders strictly `home.permittedActions` via `<ActionCard>`; owner-only controls absent from Admin's grants never render. Any granted preflight command routes through `home.preflightGuardedAction(...)` into `<SafeDialog testId="guarded-action-dialog">`.
  - **Independent Diagnostics (`data-testid="diagnostics-panel"`):** identically gated strictly on `home.hasPermittedAction("CR-10.diagnostics.read.v1")`.
  - Handles all `UiViewState` variants (`LOADING`, `EMPTY`, `ERROR`, `OFFLINE_LIMITED`, `UNKNOWN`, `READY`).

---

## 3. Accessibility, Responsive & Hygiene Compliance

- Mobile-first `320px`..`720px` layout using shared S4 CSS classes (`.card`, `.stack-*`, `.row-between`, `.row-wrap`, `.action-grid`, `.status-dl`, `.touch-target`), `>= 44px` interactive controls, non-color `StatusBadge` indicators, `data-route-heading="true"` on main `<h1>`, `LiveAnnouncer` announcements, and `SafeDialog` keyboard focus trapping.
- Zero `localStorage` usage, zero secrets/tokens exposed, zero fake mutation success; LF-only, 0 tabs, trailing LF.

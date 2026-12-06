# DEV-26 Stream 2 (`s2`) Report — Projects & Owner Verification (`FC-BYOB-VERIFY-OWNER`)

## Exclusive Owned Files (3)

1. `apps/mini-app/src/screens/BootstrapIdentityView.tsx` (NEW)
2. `apps/mini-app/src/screens/ProjectsSetupPanel.tsx` (NEW)
3. `docs/development/DEV-26/stream-2/REPORT.md` (NEW)

Base commit: `e3ff2461ad2f20359c4eb467dc0aef0325c4f893` (`origin/dev/dev-26-project-team-byob`).
Zero edits outside S2 ownership; `src/i18n/{ru,en}.ts` untouched (complete bilingual `COPY[locale]` inside each component via `useI18n().locale`); zero subagents; zero `localStorage`/`sessionStorage`/URL secret writes; LF-only (`0` CR), `0` tabs.

---

## 1. `BootstrapIdentityView.tsx`

- **Exports:** Named `BootstrapIdentityView`, default `BootstrapIdentityView`, and `BootstrapIdentityViewProps` (`{ onProjectActivated?, onNavigateSetup?, onBackEntry? }`).
- **Required `data-testid` Hooks:**
  - `bootstrap-view`
  - `bootstrap-token-reject-btn` (safe negative probe submitting synthetic `DEV26_TEST:bot-900001-primary` to `CR-02.bootstrap.session.establish.v1` and displaying real server `403 BOT_TOKEN_NOT_OWNER_IDENTITY` rejection in `ErrorState` + `StatusBadge` without ever echoing raw tokens)
  - `bootstrap-establish-btn` (calls `establishBootstrapSession` with verified synthetic assertion `prov-assert-boot-owner-1` / `mini-app-bootstrap` / `nom-dev26-boot-1` matching `browser_session.rs:3186`, refreshes `SessionContext`, and displays explicit `BOOTSTRAP_RESTRICTED` scope boundary notice)
  - `bootstrap-project-name-input` & `bootstrap-create-project-btn` (calls `createProject({ name })` -> persists `STAGED` project with `bootstrap_permit_id`, `verified_enrollment_id`, and `resource_setup`)
  - `<StepUpPanel scope={{ kind: "GLOBAL_OWNER" }} intentCommandId="CR-01.binding.activate.v1" intentTargetId={stagedProject.id} testIdPrefix="bootstrap-stepup" onReady={...} />`
  - `bootstrap-activate-owner-btn` (calls `activateFirstOwner`, clears single-use proof immediately, refreshes `session.readSession()` + `home.refreshHome()`, renders `ACTIVE` project + server-granted capabilities noting `diagnostics.read` is not auto-granted, and invokes `onProjectActivated`).

---

## 2. `ProjectsSetupPanel.tsx`

- **Exports:** Named `ProjectsSetupPanel`, default `ProjectsSetupPanel`, and `ProjectsSetupPanelProps` (`{ activeTenantId, onSelectProject?, onRefresh?, onOpenBootstrap? }`).
- **Required `data-testid` Hooks:**
  - `projects-setup-panel`
  - `projects-list` & per-row `project-item-${item.project_id}` (backed by live `CR-01.project.list.v1`)
  - `projects-empty` (`EmptyState` when zero projects exist)
  - `project-detail-card` & `project-detail-state-badge` (reads real `CR-01.project.read.v1` showing `STAGED`/`ACTIVE`/`DISABLED`, `version`, and `resource_setup` community/primary resource fields)
  - `project-create-input` & `project-create-btn` (calls `createProject({ name })`, refreshes list & parent context, displays `STAGED` summary + bootstrap navigation button)
  - Localized `ErrorState` with safe `correlation_id` and retry button on stale/denied scope.

---

## 3. Static Verification Summary

- Verified LF-only (`0` CR) and `0` tabs across all 3 files.
- Verified balanced `{}`/`()`/`[]` delimiters and exact import/export alignment against `apps/mini-app/src/api/{client,management,types}.ts`, `apps/mini-app/src/components/{StepUpPanel,StatusBadge,StateViews}.tsx`, `apps/mini-app/src/state/{sessionContext,homeContext}.tsx`, and `apps/mini-app/src/i18n/index.ts`.
- Verified zero `localStorage`, `sessionStorage`, or URL secret persistence; zero raw bot tokens rendered in DOM or error text.
- Note: `node`/`tsc` is not installed on this Windows host; full `tsc --noEmit && vite build` and Chromium CDP verification run on Linux CI (`ubuntu-24.04`).

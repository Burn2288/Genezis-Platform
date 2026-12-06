# DEV-25 Stream 6 (`s6`) — Moderator Home & Member / Applicant / Public Visitor Home

Base commit: `59d55457104c8624faaeb29d315ea1b79c050bf1` (`dev/dev-25-mini-app-shell`).

## Exclusive Owned Files

1. `apps/mini-app/src/screens/ModeratorHome.tsx`
2. `apps/mini-app/src/screens/MemberApplicantHome.tsx`
3. `docs/development/DEV-25/stream-6/NOTES.md`

---

## 1. `ModeratorHome.tsx`

- **Exports:** `export function ModeratorHome(props: RoleHomeScreenProps)` and `export default ModeratorHome`.
- **Root Test Hook:** `data-testid="home-moderator"` (with `data-route-heading="true"` on `<h1>` for S8 focus management).
- **Authority & Capability Invariants:**
  - Displays the Moderator role label strictly as informational presentation (`data-testid="role-label-only-notice"`).
  - Never renders token custody, owner transfer, or project configuration controls merely due to the Moderator role label.
  - Renders ALL actionable controls strictly and dynamically from `useHome().permittedActions` inside `data-testid="permitted-actions-list"` via `<ActionCard>` (`action-card-<command_id>` / `action-trigger-<command_id>`), honoring any individual server capability grant with zero static deny.
  - Displays scoped project/community context (`data-testid="moderator-scope-card"`) and scoped queue/appeal/support capability availability (`data-testid="moderator-queue-summary"`) derived exclusively from active server grants (`CR-07.request.decide.v1`, `CR-08.restriction.apply.v1`, `CR-08.grant.grant.v1`, `CR-11.ticket.list.v1`, `CR-11.appeal.review.v1`, `CR-11.ticket.create.v1`) without fabricating local queue items.
  - **Independent Diagnostics Gate:** `<section data-testid="diagnostics-panel">` is gated strictly on `CR-10.diagnostics.read.v1` / `homeContext.diagnostics_permitted` (never assumed from Moderator role). When ungranted, shows localized `diagnosticsDeniedNotice`; when granted, loads redacted entries via `home.loadDiagnostics()` with UTC timestamps (`formatUtcDateTime`).
  - **Honest Preflight & Future Routes:** Guarded commands (`CR-09.rule.publish.v1`, `CR-01.binding.rotate.v1`) invoke `home.preflightGuardedAction(...)` and present the honest server outcome + correlation ID in `<SafeDialog data-testid="moderator-action-dialog">`. Other permitted commands navigate honestly via `onNavigateFeature(...)` or `onNavigateSettings()` with zero fake mutation success.
- **UI States:** Full support for `LoadingState`, `EmptyState`, `ReadyStateBadge`, `ErrorState` (with safe correlation ID + retry), `OfflineLimitedBanner` (mutations disabled, `permittedActions = []`), and `UnknownOutcomeBanner` (no auto-retry).

---

## 2. `MemberApplicantHome.tsx`

- **Exports:** `export function MemberApplicantHome(props: MemberApplicantHomeProps)` and `export default MemberApplicantHome`.
- **Root Test Hook:** `data-testid={mode === "member" ? "home-member" : "home-applicant"}` (with `data-route-heading="true"` on `<h1>`).
- **Authenticated Member, Applicant & Public Visitor Support:**
  - Unauthenticated Visitor mode renders `t.roles.VISITOR`, explicit public read-only notice (`data-testid="public-visitor-notice"`), sign-in trigger (`data-testid="visitor-signin-btn"` -> `onNavigateEntry`), ZERO private data, and empty `permitted-actions-list`.
  - Authenticated Member / Applicant mode renders `t.roles.MEMBER` or `t.roles.APPLICANT`, plus refresh, re-entry, and settings utilities.
- **Community Status Card (`data-testid="community-status-card"`):**
  - Renders owner-authored community `name` (`data-testid="community-name"`) and `description` (`data-testid="community-description"`) verbatim.
  - **Publication State (`data-testid="publication-state-badge"`):**
    - `PUBLISHED`: renders `rules_version` (`data-testid="rules-version-text"`) and published `rules.rules_text` verbatim (`data-testid="community-rules-text"`) with locale fallback notice when `locale_fallback === true`.
    - `UNCONFIGURED`: renders honest `unconfiguredRulesNotice` (`data-testid="unconfigured-rules-notice"`) and omits the published onboarding form launcher so an unconfigured community is never presented as having published rules/forms.
  - **Strictly Separated Status Indicators (Non-Color Icon + Text + Semantic Tone):**
    - `onboarding-state-badge`: `NOT_STARTED | IN_PROGRESS | SUBMITTED | EXPIRED` + explicit notice that `SUBMITTED` is not confirmed Telegram chat membership.
    - `grant-state-badge`: `NONE | PENDING | GRANTED | EXPIRED | REVOKED` + explicit notice that `GRANTED` records platform authorization and is not confirmed live Telegram chat membership.
    - `observation-state-badge`: `PRESENT | ABSENT | UNKNOWN` + explicit notice (`data-testid="observation-unknown-notice"`) when `UNKNOWN` that unconfirmed observation is not success.
    - `observed-at-text`: explicit UTC timestamp via `useI18n().formatUtcDateTime(observed_at)`, falling back to localized `t.home.neverObserved` when `null`.
  - **Offline Read-Only Fallback:** In `OFFLINE_LIMITED`, renders `OfflineLimitedBanner` and falls back to the non-secret `home.offlineSnapshot` projection while keeping `permittedActions = []` and disabling action triggers.
- **Server-Permitted Actions & Honest Navigation:**
  - `data-testid="permitted-actions-list"` renders ONLY `home.permittedActions` (empty for public visitor, offline mode, and zero-grant applicants).
  - Separate navigation card (`data-testid="member-navigation-card"`) provides honest navigation to `onNavigateFeature("onboarding_forms")` (only when `publication_state === "PUBLISHED"` and online) or `onNavigateEntry()` without faking submission or membership.
  - Conditional `data-testid="diagnostics-panel"` renders ONLY if `CR-10.diagnostics.read.v1` is explicitly granted individually.

---

## 3. Accessibility, Localization & Responsive Guarantees

- **RU / EN i18n:** All headings, badges, notices, buttons, and UTC timestamps follow `useI18n()`, including full RU/EN coverage for backend enum values `IN_PROGRESS`, `EXPIRED`, `GRANTED`, and `DISABLED`.
- **Non-Color Status & Live Announcements:** Every status uses `<StatusBadge>` (glyph + text + semantic tone); refresh, diagnostics, and preflight outcomes announce via `useLiveAnnouncer()`.
- **320px Mobile & Touch Targets:** Uses S4 layout classes (`.stack-*`, `.row-wrap`, `.row-between`, `.card`, `.action-grid`, `.status-dl`, `.touch-target`, `.mono-id`) with `min-width: 0`, `overflow-wrap: anywhere`, and `>= 44px x 44px` interactive controls.

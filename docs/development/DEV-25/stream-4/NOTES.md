# DEV-25 Stream 4 (`s4`) — Visual System, AppShell, Shared Components, Router & Root App

## Exclusive Owned Files

1. `apps/mini-app/src/styles/tokens.css`
2. `apps/mini-app/src/styles/global.css`
3. `apps/mini-app/src/router.ts`
4. `apps/mini-app/src/components/StatusBadge.tsx`
5. `apps/mini-app/src/components/ActionCard.tsx`
6. `apps/mini-app/src/components/ContextSelector.tsx`
7. `apps/mini-app/src/components/AppShell.tsx`
8. `apps/mini-app/src/screens/UnavailableView.tsx`
9. `apps/mini-app/src/App.tsx`
10. `apps/mini-app/src/main.tsx`
11. `docs/development/DEV-25/stream-4/NOTES.md`

Base commit: `e56dcef9199b8246271d456cf570ffc99bd37a4f` (`dev/dev-25-mini-app-shell`).

---

## 1. Visual Design System & Layout (`tokens.css`, `global.css`)

- **Palette ("GENEZIS Editorial Slate & Teal"):**
  - `--bg-canvas: #F7F8FA`, `--bg-surface: #FFFFFF`, `--bg-subtle: #EEF2F6`
  - `--ink-primary: #0F172A`, `--ink-secondary: #475569` (`>= 7.5:1` on surface)
  - `--accent-primary: #0F766E`, `--accent-ink: #FFFFFF` (`5.47:1`), `--border-hairline: #E2E8F0` (`--border-subtle` alias for `SettingsView.tsx`), `--focus-ring: #0F766E`
  - Semantic status tones (`--tone-ok-*`, `--tone-info-*`, `--tone-warn-*`, `--tone-danger-*`, `--tone-neutral-*`) aligned with `.status-badge--*` and `.state-panel--*` classes used by `SettingsView.tsx` and Wave 2/3 screens.
- **Responsive & Mobile-First (`320px` -> `720px` desktop):**
  - `box-sizing: border-box`, `overflow-x: clip`, `min-width: 0`, `overflow-wrap: anywhere` on headings, paragraphs, IDs, and status badges.
  - Compact `@media (max-width: 380px)` rules guarantee zero horizontal scroll at `320px` CSS width.
  - All interactive controls (`button`, `select`, `input`, `.touch-target`) enforce `min-height: 44px; min-width: 44px`.
  - Safe-area bottom/top insets combine `env(safe-area-inset-*)` with `--tg-safe-area-inset-*`, `--tg-content-safe-area-inset-*`, and `--tg-viewport-stable-height`.
- **Dual Reduced Motion:**
  - Both `@media (prefers-reduced-motion: reduce)` and `html[data-reduced-motion="true"]` set `--motion-fast: 0ms`, `--motion-base: 0ms` and disable animations/transitions without hiding loading text, timestamps, or status badges.
- **Accessibility:**
  - High-contrast `:focus-visible` (`2px solid var(--focus-ring); outline-offset: 2px`), `.skip-link`, `.sr-only`, and `.dialog-backdrop` / `.dialog-surface` styles for `SafeDialog.tsx`.

---

## 2. History API Router (`router.ts`)

- Base path: `APP_BASE_PATH = "/app"`.
- Supported routes (`AppRoute`):
  - `/app/` & `/app/entry` -> `{ kind: "entry" }`
  - `/app/owner` -> `{ kind: "owner" }`
  - `/app/admin` -> `{ kind: "admin" }`
  - `/app/moderator` -> `{ kind: "moderator" }`
  - `/app/member` -> `{ kind: "member" }`
  - `/app/applicant` -> `{ kind: "applicant" }`
  - `/app/settings` -> `{ kind: "settings" }`
  - `/app/reentry` -> `{ kind: "reentry" }`
  - `/app/unavailable/:feature` -> `{ kind: "unavailable", feature }`
  - Any other `/app/*` path -> `{ kind: "unknown", rawPath }` (no redirect loops).
- Exports: `APP_BASE_PATH`, `AppRoute`, `RoleRouteKind`, `routeToPath`, `sanitizeFeatureSlug`, `parseRoutePath`, `getCurrentRoute`, `roleToRoute`, `isHomeRoute`, `navigateToRoute`, `navigateToPath`.

---

## 3. Shared Components & Screens (`components/*`, `screens/UnavailableView.tsx`)

- **`StatusBadge` (`components/StatusBadge.tsx`):**
  - Props: `{ tone: "ok" | "info" | "warn" | "danger" | "neutral", label: string, icon?: string, testId?: string, role?: "status" | "note", children?: ReactNode }`.
  - Always pairs a visible icon glyph + localized label + semantic tone (never color-only).
- **`ActionCard` (`components/ActionCard.tsx`):**
  - Props: `{ commandId: string, resourceId?: string | null, disabled?: boolean, disabledReason?: string | null, badgeLabel?: string, badgeTone?: StatusTone, buttonLabel?: string, onAction?: () => void }`.
  - Deterministic `data-testid="action-card-<command_id>"` and `data-testid="action-trigger-<command_id>"`, localized via `t.home.commandLabels[commandId]`.
- **`ContextSelector` (`components/ContextSelector.tsx`):**
  - Props: `{ disabled?: boolean, onProjectSelected?: (project: HomeProjectSummary) => void }`.
  - Renders `<select data-testid="context-selector">` strictly from `useHome().homeContext?.projects` (zero technical/persona fixture selectors).
- **`AppShell` (`components/AppShell.tsx`):**
  - Semantic `<header data-testid="app-header">`, `<nav>`, `<main id="main-content" tabIndex={-1}>`, skip link, Back button (`nav-back`), Home (`nav-home`), Settings (`nav-settings`), Sign out (`logout-btn`), quick RU/EN toggle (`lang-quick-toggle`, announces via `useLiveAnnouncer()`), Telegram/Synthetic/Browser indicator (`tg-adapter-badge`), and `ContextSelector`.
- **`UnavailableView` & `UnknownRouteView` (`screens/UnavailableView.tsx`):**
  - Honest milestone notice for `project_setup` (`DEV-26`), `team_management` (`DEV-26`), `onboarding_forms` (`DEV-27`), `moderation_console` (`DEV-28`), and unknown routes (`404`) with Back & Home buttons.

---

## 4. Exact Import & Prop Contracts for Peer Streams

### Wave 2 Peers (`s2`, `s8`)
- From `s2`:
  - `bridge/telegram.ts`: `setTelegramBackButton(visible: boolean, onClick?: () => void): () => void`
  - `state/sessionContext.tsx`: `SessionProvider`, `useSession()` (`authenticated`, `subjectId`, `sessionKey`, `defaultTenantId`, `defaultCommunityId`, `bridgeSource`, `revokeSession`, `handleUnauthenticated`)
  - `screens/EntryGate.tsx`: `EntryGate({ onAuthenticated?: (defaultRoute?: string) => void; onContinueVisitor?: () => void })`
  - `screens/ExternalReentryView.tsx`: `ExternalReentryView({ onBack?: () => void; onVerified?: () => void })`
- From `s8`:
  - `components/LiveAnnouncer.tsx`: `LiveAnnouncerProvider`, `useLiveAnnouncer()` -> `{ announce(message: string, politeness?: "polite" | "assertive"): void }`
  - `a11y/focus.ts`: `focusHeadingOrMain(targetId?: string): void`

### Wave 3 Peers (`s5`, `s6`)
`App.tsx` imports the following named exports and passes these exact props:
- `screens/OwnerHome.tsx` (`s5`): `export function OwnerHome(props: RoleHomeScreenProps)`
- `screens/AdminHome.tsx` (`s5`): `export function AdminHome(props: RoleHomeScreenProps)`
- `screens/ModeratorHome.tsx` (`s6`): `export function ModeratorHome(props: RoleHomeScreenProps)`
- `screens/MemberApplicantHome.tsx` (`s6`): `export function MemberApplicantHome(props: MemberApplicantHomeProps)`

Where (`exported from App.tsx`):
```ts
export interface RoleHomeScreenProps {
  onNavigateFeature: (feature: string) => void;
  onNavigateReentry: () => void;
  onNavigateSettings: () => void;
  onNavigateEntry: () => void;
}

export interface MemberApplicantHomeProps extends RoleHomeScreenProps {
  mode: "member" | "applicant";
}
```
Wave 3 screens can import `StatusBadge` (`../components/StatusBadge`), `ActionCard` (`../components/ActionCard`), `useHome` (`../state/homeContext`), `useSession` (`../state/sessionContext`), `useI18n` (`../i18n`), and `LoadingState`/`EmptyState`/`ErrorState`/`OfflineLimitedBanner`/`UnknownOutcomeBanner`/`SafeDialog`/`useLiveAnnouncer` from S8.

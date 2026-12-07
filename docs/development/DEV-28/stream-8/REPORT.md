# DEV-28 Stream 8 Report — Traffic Sources & Analytics UI (`FC-ATTR-METRIC`)

## Scope & Ownership
- **Stream**: `s8`
- **Base commit**: `ecf8cdbfcfd326eca3284ceba5c1f53e44b15554` (DEV-28 Wave 2 merged)
- **Branch**: `s8-dev28`
- **Exclusive owned files (per `docs/development/DEV-28/OWNERSHIP.md`)**:
  1. `apps/mini-app/src/api/analytics.ts` (NEW)
  2. `apps/mini-app/src/screens/AnalyticsView.tsx` (NEW)
  3. `apps/mini-app/src/components/AnalyticsCharts.tsx` (NEW)
  4. `docs/development/DEV-28/stream-8/REPORT.md` (NEW)
- **Untouched files**: zero edits to `router.ts`, `App.tsx`, `AppShell.tsx`, `i18n/{ru,en}.ts`, `global.css`, `types.ts`, `Cargo.*`, `vendor/*`, or frozen `docs/d2/v2`.

## Implemented Deliverables

### 1. `apps/mini-app/src/api/analytics.ts`
- Calls BOTH authoritative server contracts read-only (`mutation: false`) via `callContract` from `./client`:
  - `readAnalytics`: `CR-05.analytics.read.v1` with strictly closed schema request `{ request_id, scope: { kind: "TENANT", tenant_id, ...(communityId ? { resource_id: communityId } : {}) }, input: { from, to, as_of?, page? } }` (zero undeclared fields).
  - `readAnalyticsProjection`: `CR-04.onboarding.projection.v1` (`view: "ANALYTICS"`, `{ view: "ANALYTICS", community_id?, from, to, as_of?, page? }`) for extended coverage, discrepancy, reentry, suppression policy, display timezone, and recalculation metadata.
  - `loadAnalyticsSnapshot`: fetches both endpoints in parallel against the exact same closed half-open UTC window `[from, to)` and pinned `as_of`.
- Window & formatting helpers:
  - `buildAnalyticsWindow(preset, referenceNowMs)` supporting `"cohort_24h"` (`[now-24h, now]`), `"last_7d"` (`[now-7d, now]`), `"last_30d"` (`[now-30d, now]`), and `"empty_past"` (`[2020-01-01T00:00:00Z, 2020-01-02T00:00:00Z]`) with UTC `Z` timestamps (`from < to <= as_of`).
  - `formatRatioPercent(numerator, denominator)` returning `null` when `denominator <= 0` so zero-denominator slices never render `0%`.
  - `formatAnalyticsTimestamp(isoUtc, timeZone, locale)` formatting timestamps in tenant `display_timezone` with safe UTC fallback.

### 2. `apps/mini-app/src/screens/AnalyticsView.tsx`
- Exports `AnalyticsViewProps` (`{ readonly onBack?: () => void }`), named `AnalyticsView`, and `default` export.
- Self-contained 100% bilingual RU (`Источники трафика и аналитика`) & EN (`Traffic Sources & Analytics`) copy driven by `useI18n().locale`.
- Strictly aligned with existing Mini-App context hooks:
  - `useHome()` (`activeProjectId`, `activeProject?.project_id`, `isOffline` -> resolves active `tenantId` with fallback `"proj-alpha"`)
  - `useSession()` (`authenticated`, `defaultTenantId`, `handleUnauthenticated`)
  - `usePreferences()` (`effectiveReducedMotion`)
  - `useLiveAnnouncer()` (`announce`)
- Controls (`>= 44px` touch targets):
  - `analytics-community-select`: `""` (All tenant communities), `comm-analytics`, `comm-small`, `comm-empty`, `comm-alpha`, `comm-gamma`
  - `analytics-period-select`: `cohort_24h`, `last_7d`, `last_30d`, `empty_past`
  - `analytics-refresh-btn` + optional `analytics-back-btn`
  - `analytics-load-more-btn` for pinned-snapshot cursor pagination with `409 VERSION_CONFLICT` recovery banner (`analytics-conflict-banner`, `analytics-conflict-reload-btn`).
- Required view states & locked `data-testid`s:
  - Root: `analytics-view`
  - Non-ready states: `analytics-loading` (`LoadingState`), `analytics-offline-banner` (`OfflineLimitedBanner`), `analytics-error-state` (`ErrorState` / `UnknownOutcomeBanner`), `analytics-forbidden-state` (`403 FORBIDDEN` fail-closed panel with `correlation_id` and zero leaked metrics).
  - Ready metadata: `analytics-watermark-bar` (`coverage_start`, `as_of`, `snapshot_watermark`, `read_at`, `coverage_complete`), `analytics-timezone-label` (display timezone + UTC calculation window note), `analytics-recalc-reason` (`last_recalc_reason`, `analytics_watermark_epoch`, `deleted_excluded_count`).
  - Empty & privacy suppression notices: `analytics-empty-state` (explicit `Нет данных` / `No data`, zero `0%` anywhere), `analytics-suppressed-banner` (`min_group_size` + `suppressed_groups_count`).
  - Cohort KPI cards: `analytics-kpi-completion`, `analytics-kpi-eligible`, `analytics-kpi-answered`, `analytics-kpi-unknown` — showing explicit population (`FIRST_ADMISSION_ATTEMPT_COHORT`), `Нет данных` / `No data` on zero denominator, or `Скрыто политикой приватности` / `Hidden by privacy policy` when `suppressed === true` (never `0` / `0%`).
  - Coverage cards: `analytics-coverage-observed`, `analytics-coverage-campaign`, `analytics-coverage-discrepancy` (including `excluded_non_comparable_count`), `analytics-coverage-reentry`.
  - Source groups list: `analytics-source-groups-list` with each row `analytics-group-row` strictly preserving `(form_id, form_version)` (`v1` vs `v2` never collapsed), `campaign_id` / `campaign_revision`, distinct `UNKNOWN` & `OTHER` badges, `meaning_source` (`FROZEN_FORM_VERSION_NO_INFERRED_MERGE`), and lock/mask rendering for `suppressed` groups instead of `0`.

### 3. `apps/mini-app/src/components/AnalyticsCharts.tsx`
- Accessible horizontal SVG/CSS bar visualization (`analytics-charts`, `analytics-rates-chart`, `analytics-groups-chart`) with `role="img"` + localized `aria-label` descriptions, non-color `StatusBadge` icons/labels, reduced-motion awareness, privacy-masked suppressed bars (never `0` / `0%`), zero-denominator `Нет данных` / `No data` badges, and responsive single-column mobile layout down to `320px` with zero horizontal overflow.

## Static Verification
- **Formatting**: LF-only (`0` CR bytes) and `0` tabs verified across all 4 owned files.
- **Imports & Delimiters**: Balanced `()`, `[]`, `{}` and `0` unused imports verified across `analytics.ts` (6/6), `AnalyticsCharts.tsx` (9/9), and `AnalyticsView.tsx` (31/31).
- **Security & UI hygiene**: `0` browser storage/console/eval/`dangerouslySetInnerHTML`/`JSON.stringify` matches; `0` rendered standalone `0%` strings in empty/suppressed copy; all 22 locked `data-testid` hooks from the `S3`/`S9` contract verified present.
- **Toolchain note**: `node`/`tsc` are not installed in this local worker worktree; full Vite/TypeScript build and Playwright E2E verification run in Wave 3/4 CI (`S9`/`S10`).

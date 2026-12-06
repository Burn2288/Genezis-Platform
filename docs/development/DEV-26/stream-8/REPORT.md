# DEV-26 Stream 8 Report — Safe Owner Diagnostics (`FC-DIAG-OWNER`)

## Scope & Ownership
- **Stream**: `s8`
- **Base commit**: `e3ff2461ad2f20359c4eb467dc0aef0325c4f893` (DEV-26 Wave 1 merged)
- **Branch**: `s8-dev26-diagnostics`
- **Exclusive owned files**:
  1. `apps/mini-app/src/screens/DiagnosticsView.tsx`
  2. `docs/development/DEV-26/stream-8/REPORT.md`
- **Untouched files**: zero edits outside exclusive ownership (including `apps/mini-app/src/i18n/{ru,en}.ts`, `Cargo.lock`, `vendor/*`, frozen `docs/d2/v2`).

## Implemented Component (`apps/mini-app/src/screens/DiagnosticsView.tsx`)

### Exports & Props
- **Named + default export**: `DiagnosticsView` (`export function DiagnosticsView(...)`, `export default DiagnosticsView`).
- **Props (`DiagnosticsViewProps`)**:
  - `tenantId: string` (required)
  - `onBackHome?: () => void`
  - Optional context-compatible props (`communityId?: string`, `locale?: Locale`, `onNavigate?: (path: string) => void`) for seamless integration in `App.tsx` / `SetupView` / route shells.

### Authoritative Backend Contract Integration
- **Initial load & Refresh** (`loadDiagnosticsAndOperations`):
  1. Calls `readDiagnostics(tenantId)` (`CR-10.diagnostics.read.v1`) FIRST as the strict capability gate.
  2. Only after `CR-10.diagnostics.read.v1` succeeds, calls `listOperations(tenantId)` (`CR-10.operation.list.v1`).
  3. Monotonic request sequence refs (`loadSeqRef`, `detailSeqRef`) discard stale responses across tenant switches, rapid refreshes, or detail selections.
  4. Volatile i18n/announcer context references are kept in refs so RU/EN language switches or parent re-renders never trigger spurious re-fetches or dismiss an open operation inspection panel.
- **Operation row inspection** (`handleInspectOperation`):
  - Clicking any operation row executes BOTH `readOperation(tenantId, operationId)` (`CR-10.operation.read.v1`) AND `readDiagnostics(tenantId, operationId)` (`CR-10.diagnostics.read.v1` with `{ operation_id }`) via `Promise.all`, rendering the combined redacted projection in `data-testid="diagnostics-op-detail"`.

### Strict Capability Gate & Zero Leakage
- When either `CR-10.diagnostics.read.v1`, `CR-10.operation.list.v1`, or `CR-10.operation.read.v1` returns `403` / `FORBIDDEN` / `*_FORBIDDEN` (including `owner` without explicit `diagnostics.read`, revoked mid-session grant, or unauthorized tenant/actor):
  - Clears all in-memory projections (`diagnostics`, `diagnosticsCorrelationId`, `operations`, `detail`) immediately.
  - Does not call `listOperations` if `readDiagnostics` fails closed.
  - Renders strictly `data-testid="diagnostics-denied"` (`role="alert"`, `aria-live="assertive"`) with localized explanation and server `correlation_id` (`data-testid="diagnostics-correlation-id"`).
  - Withholds `diagnostics-entries-section`, `diagnostics-operations-list`, and `diagnostics-op-detail` completely (zero partial or cached leakage).

### Safe Redacted Projection & Security Boundary
- Explicit allowlisted rendering only (zero `JSON.stringify` dumps, zero arbitrary object iteration):
  - **Diagnostic entries**: `entry_id`, `category`, `state`, `recorded_at`, `safe_summary`, top-level `status`, and server `correlation_id`.
  - **Operations list & detail**: `operation_id`, `command_id`, `state`, `local_state`, `external_state`, `last_confirmed_observation`, `scoped_reason`, `reason_code`, `correlation_id`, `observed_at`.
- **Honest `UNKNOWN` external state preservation**:
  - When `external_state === "UNKNOWN"`, renders an explicit warning `StatusBadge` (`tone="warn"`, `icon="?"`, preserving literal `UNKNOWN`) on both the list row (`diagnostics-op-external-state-{operation_id}`) and detail panel (`diagnostics-op-detail-external-unknown-badge`, `diagnostics-op-detail-unknown-warning`) with localized explanation that external provider confirmation is absent.
- **Boundary notice (`data-testid="diagnostics-boundary-note"`)**:
  - Explicitly states that only redacted tenant-scoped fields are shown, with zero raw secrets, zero raw provider payloads, and zero OP JIT authority / `OP_CASE` mixing.

### Standard UI States, Bilingual RU/EN, Accessibility & Mobile (`320px`)
- **UI States**: `EMPTY_SCOPE` (`EmptyState`), `LOADING` (`LoadingState`), `DENIED` (`diagnostics-denied`), `OFFLINE_LIMITED` (`OfflineLimitedBanner`), `UNKNOWN` (`UnknownOutcomeBanner`), `ERROR` (`ErrorState` with localized `translateErrorCode` + retry), and `READY` (including `EmptyState` when `operations.length === 0`) + explicit `Refresh` button (`diagnostics-refresh-btn`) and optional `Back to Home` button (`diagnostics-back-btn`).
- **Localization**: Full bilingual `COPY[locale]` (`ru` and `en`) self-contained inside `DiagnosticsView.tsx` using `useI18n()` + `formatUtcDateTime` + `translateErrorCode`.
- **Accessibility & Layout**:
  - Route heading uses `data-route-heading="true"` and `tabIndex={-1}`.
  - Live region announcements via `useLiveAnnouncer()`.
  - Non-color `StatusBadge` icons paired with semantic text labels.
  - All interactive buttons enforce `>= 44px` touch targets (`minHeight: "44px"`, `minWidth: "44px"`, `touch-target`).
  - Single-column mobile-first layout (`minWidth: 0`, `maxWidth: "100%"`, `boxSizing: "border-box"`, `.mono-id` with `overflow-wrap: anywhere`) preventing horizontal overflow at `320px`.

### Canonical `data-testid` Hooks
- `diagnostics-view`
- `diagnostics-denied`
- `diagnostics-operations-list`
- `diagnostics-op-detail`
- `diagnostics-correlation-id` (unique per active view state: rendered in header when `READY`, inside `diagnostics-denied` when `DENIED`)
- Supporting hooks: `diagnostics-refresh-btn`, `diagnostics-back-btn`, `diagnostics-boundary-note`, `diagnostics-entries-section`, `diagnostics-op-row-{operation_id}`, `diagnostics-op-external-state-{operation_id}`, `diagnostics-op-detail-external-state`, `diagnostics-op-detail-external-unknown-badge`, `diagnostics-op-detail-correlation-id`, `diagnostics-op-detail-refresh-btn`, `diagnostics-op-detail-close-btn`.

## Static Verification
- **Formatting**: LF-only (`CR_IDX=-1`, `0` CR bytes) and `0` tabs (`TAB_IDX=-1`) verified across both owned files.
- **Security hygiene**: `0` matches for forbidden client storage APIs, `console.*`, `dangerouslySetInnerHTML`, `eval(`, or `JSON.stringify` in `DiagnosticsView.tsx`.
- **Syntax & Delimiters**: Balanced `()`, `[]`, `{}` verified via Python lexer scan; all imports, props, and contract field types manually audited against `apps/mini-app/src/api/{management.ts,types.ts,client.ts}`, `apps/mini-app/src/components/{StatusBadge.tsx,StateViews.tsx,LiveAnnouncer.tsx}`, `apps/mini-app/src/i18n/index.ts`, and `apps/mini-app/tsconfig.json` (`strict: true`, `isolatedModules: true`, `noFallthroughCasesInSwitch: true`).
- **Note**: `node`/`tsc` are not installed in this local worker worktree; full Vite/TypeScript build and Playwright E2E verification run in CI / Wave 3 (`s9`/`s10`).

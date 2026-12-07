# DEV-30 Stream 3 (S3) Report — Decision Queue Mini App UI & Client

## Scope & Ownership

- **Stream:** `s3` (DEV-30 Wave 3A — Decision Queue API Client, Bilingual Copy & Reviewer UI)
- **Base commit:** `8f21e7a27e7d22297688456637ed4abd3e207083`
- **Branch:** `s3-dev30`
- **Exclusive files created (5 NEW files, zero edits to shared/forbidden files):**
  1. `apps/mini-app/src/api/accessQueue.ts`
  2. `apps/mini-app/src/i18n/queueCopy.ts`
  3. `apps/mini-app/src/screens/AccessRequestDetailCard.tsx`
  4. `apps/mini-app/src/screens/DecisionQueueView.tsx`
  5. `docs/development/DEV-30/stream-3/REPORT.md`

## Delivered Artifacts & Contract Bindings

### 1. `apps/mini-app/src/api/accessQueue.ts`
Typed contract client over `callContract` (`POST /v2/contracts/{childID}`, `X-Contract-Manifest: 2`, `X-CSRF-Token` via `mutation: true` on state-changing commands), strictly matching DEV-30 backend `deny_unknown_fields` schemas:
- `readAccessProjection` -> `CR-06.access.projection.v1` (`view: "QUEUE" | "DETAIL" | "SELF"`, `resource_id`, `access_request_id`, `state_filter`)
- `listAccessRequests` -> `CR-06.access.list.v1` (`input.page.{limit, cursor}`)
- `createAccessRequest` -> `CR-06.access.request.v1` (`mutation: true`, `idempotency_key`, `expected_version`)
- `cancelAccessRequest` -> `CR-06.access.cancel.v1` (`mutation: true`, `idempotency_key`, `expected_version`)
- `decideAccessRequest` -> `CR-07.request.decide.v1` (`mutation: true`, `decision: "APPROVE" | "DECLINE"`, `reason`, `idempotency_key`, `expected_version`)
- `overrideAccessRequest` -> `CR-07.request.override.v1` (`mutation: true`, `decision: "APPROVE" | "DECLINE"`, `reason`, `idempotency_key`, `expected_version`)
- `readLinkedOperation` -> `CR-10.operation.read.v1` (`input.operation_id`)

### 2. `apps/mini-app/src/i18n/queueCopy.ts`
Complete symmetric RU & EN dictionary (`QUEUE_COPY: Record<Locale, QueueCopy>`) with helper formatters (`formatResourceLabel`, `formatRoleLabel`, `formatOnboardingStateLabel`, `formatEntryModeLabel`, `formatNextStepLabel`):
- Human-readable space names, filter tabs, summary counters, 3-axis labels, onboarding states, entry modes, linked operation states, Telegram observation states, all 8 `next_step` codes, all 5 `DecisionActionKind` labels, role labels, Approve/Decline confirmation dialogs, Owner Override panel copy, `VERSION_CONFLICT` recovery banner, and immutable history labels.
- Zero raw i18n keys and zero mixed-language strings.

### 3. `apps/mini-app/src/screens/AccessRequestDetailCard.tsx`
- Renders applicant summary, space name, request kind, onboarding state, entry mode, `source_summary`, version, and UTC timestamps (`formatUtcDateTime`).
- **Strict 3-axis status separation:**
  1. **System Decision** (`queue-axis-decision`: `PENDING` / `APPROVED` / `DECLINED` / `CANCELLED` / `EXPIRED`, plus overridden indicator and `decision_reason`)
  2. **Linked Operation State** (`queue-axis-operation`: live refreshable via `CR-10.operation.read.v1` / `queue-refresh-operation-btn`)
  3. **Telegram Observation** (`queue-axis-telegram`: `PRESENT` / `ABSENT` / `UNKNOWN`, with explicit non-equivalence note `queue-approved-not-present-note` whenever local `APPROVED` != `PRESENT`)
- **Capability-driven actions (server `allowed_actions` only):**
  - Reviewer Approve / Decline (`CR-07.request.decide.v1` on `PENDING`): confirmation boxes (`queue-approve-open`, `queue-approve-reason`, `queue-approve-confirm`, `queue-approve-cancel`; `queue-decline-open`, mandatory `queue-decline-reason`, `queue-decline-confirm`, `queue-decline-cancel`).
  - Owner Override (`CR-07.request.override.v1` on `APPROVED` / `DECLINED`): `queue-override-panel`, target decision toggle defaulting to opposite of current state (`queue-override-target-approve` / `queue-override-target-decline`), mandatory `queue-override-reason`, and `queue-override-confirm`.
- **Stale CAS recovery:** catches `VERSION_CONFLICT` (`409`), displays `queue-version-conflict`, and automatically reloads latest server state (`onReloadLatest`).
- **Immutable Decision History (`queue-history-list`):** displays all chronological `DecisionHistoryEntry` records (`seq` ascending) with action badge, state transition, actor role, version, reason, linked operation ID, and UTC timestamp.

### 4. `apps/mini-app/src/screens/DecisionQueueView.tsx`
- **Exact S7 export seam:**
  ```ts
  export interface DecisionQueueViewProps {
    readonly onBack?: () => void;
    readonly onOpenEntryControl?: () => void;
  }
  export function DecisionQueueView({ onBack, onOpenEntryControl }: DecisionQueueViewProps)
  export default DecisionQueueView;
  ```
- Active tenant derived from `useHome()` / `useSession()`.
- Loads real server data strictly via `readAccessProjection` (`QUEUE` / `DETAIL`) and `listAccessRequests` (`CR-06.access.list.v1`) — zero static request arrays.
- Full state coverage: `LOADING` (`queue-loading-state`), `OFFLINE_LIMITED` (`queue-offline-banner`, disables mutations), `FORBIDDEN` (`queue-forbidden-state`), `ERROR` (`queue-error-state` with retry), `EMPTY` (`queue-empty-state` with filter reset), and `READY`.
- Resource selector (`queue-resource-select`), state filter tabs (`queue-filter-{all,pending,processed,approved,declined}`), summary counters (`queue-count-{total,pending,approved,declined}`), concise queue item cards (`queue-item-${id}`, `queue-open-${id}`), and `320px`/`390px`/`1280px`-safe responsive layout with `>= 44px` touch targets.

## Security & Hygiene Verification

- Zero browser Web Storage calls, zero URL secret/token handling, zero `dangerouslySetInnerHTML`, zero `console.log`, zero `: any` / `as any`.
- Strict TypeScript (`strict: true`, `isolatedModules: true`, `noFallthroughCasesInSwitch: true`), LF-only line endings (`0` CR), `0` tabs, 100% RU/EN copy key parity.
- Local static validation script executed cleanly across all 5 files (full `tsc`/`vite build` and Playwright E2E run in CI on integration branch).

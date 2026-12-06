# DEV-26 Wave 2 Report — Stream 6 (`s6`): Resource Registration & Control Verification (`FC-BYOB-RESOURCE`)

- **Branch:** `s6-dev26-resources`
- **Base Commit:** `e3ff2461ad2f20359c4eb467dc0aef0325c4f893`
- **Level / Policy:** `FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`

## Exclusive Owned Files

1. `apps/mini-app/src/screens/ResourcesPanel.tsx`
2. `docs/development/DEV-26/stream-6/REPORT.md`

---

## Implemented Contract & UI Surface (`ResourcesPanel.tsx`)

- **Exports & Props:** Named `export function ResourcesPanel({ tenantId, communityId, onResourcesChanged }: ResourcesPanelProps)` and `export default ResourcesPanel`.
- **Canonical `data-testid` Hooks:**
  - Root container: `resources-panel`
  - Registration form: `resource-name-input`, `resource-type-select` (`GROUP` | `CHANNEL`), `resource-chat-input`, `resource-register-btn`
  - Step-Up assurance panel: `<StepUpPanel scope={{ kind: "TENANT", tenant_id: tenantId }} intentCommandId="CR-01.resource.register.v1" testIdPrefix="resource-stepup" ... />`
  - Resource list & items: `resources-list`, `resources-empty`, `resource-item-{resource_id}`, `resource-state-badge-{resource_id}` (`STAGED` | `VERIFIED` | `REJECTED` | `UNKNOWN` | `ACTIVE`)
  - Bot rights & guard projection: `resource-bot-rights-{resource_id}` with distinct tri-state badges for `is_administrator`, `can_invite_users`, `can_restrict_members`, `can_delete_messages`, `can_post_messages`, plus separate `resource-guard-capability-{resource_id}`, `resource-guard-assignment-{resource_id}`, and `resource-observed-at-{resource_id}` (UTC via `useI18n().formatUtcDateTime`).
  - Verification & CAS update controls: `resource-verify-chat-input-{resource_id}`, `resource-verify-btn-{resource_id}`, `resource-rename-input-{resource_id}`, `resource-update-btn-{resource_id}`.

## Security, Truthfulness & UX Invariants

1. **Single-Use Step-Up Proof Hygiene:** After every mutation (`registerResource`, `verifyResourceControl`, `updateResource`) — on both success and error — `proofId` is cleared immediately and `<StepUpPanel>` is remounted (`stepUpResetKey`) so the next operation cleanly mints a fresh single-use proof.
2. **Strict Separation of States & Tri-State Rights:** `VERIFIED`, `REJECTED` (`-100999...` / `insufficient`), and `UNKNOWN` (`-100888...` / `unknown`) are visibly separated by icon + localized text + semantic tone. Rights not observed by the backend (`can_restrict_members`, `can_delete_messages`, `can_post_messages`, or `null` observations) render explicitly as `Not observed` / `Не наблюдалось`, never conflated with confirmed denial (`false`).
3. **Boundary & Guard Honesty:** Explicit notice (`resources-boundary-notice`) clarifies that resource verification confirms target chat rights ONLY, never reads or exposes secret custody credentials, and never claims live Telegram guard appointment.
4. **CAS Optimistic Concurrency:** `updateResource` passes `expected_version: resource.version` and surfaces `409 VERSION_CONFLICT` with localized guidance, safe `correlation_id`, and a refresh button.
5. **Bilingual Local Copy & Zero Secret Storage:** All RU/EN strings live in `COPY[locale]` inside `ResourcesPanel.tsx` via `useI18n().locale` (zero edits to `src/i18n/{ru,en}.ts`). Zero writes to `localStorage`, `sessionStorage`, or URL query strings.

## Static Verification

- Verified strictly LF-only (`0` CR) and `0` tabs on both exclusive files.
- Verified all relative TypeScript imports and exported symbols resolve cleanly against `apps/mini-app/src/` with zero browser storage calls.
- Note: `node`/`npm` is unavailable on this Windows worktree host; full `tsc --noEmit`, `vite build`, and Playwright E2E will execute in CI / Wave 3 integration (`S9`/`S10`).

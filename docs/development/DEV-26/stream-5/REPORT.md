# DEV-26 Wave 2 Report — Stream 5 (`s5`, `FC-BYOB-BIND`)

- **Branch:** `s5-dev26-binding`
- **Base Commit:** `e3ff2461ad2f20359c4eb467dc0aef0325c4f893`
- **Level / Policy:** `FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`

## Exclusive Owned Files

1. `apps/mini-app/src/screens/BotBindingPanel.tsx` (NEW)
2. `docs/development/DEV-26/stream-5/REPORT.md` (NEW)

## Implemented Capabilities (`BotBindingPanel.tsx`)

- **Exports & Props Contract:**
  - Named (`export function BotBindingPanel`) and default (`export default BotBindingPanel`) exports accepting `{ tenantId, receipts?, resources?, onBindingChanged? }`.
  - Root container `data-testid="binding-panel"`, fully bilingual (`COPY["ru" | "en"]` keyed off `useI18n().locale`) without modifying `src/i18n/{ru,en}.ts`.
- **Server-Backed Loading & Standalone Fallback:**
  - Loads `listBindings(tenantId)` on mount / `tenantId` change, with live single-binding inspection via `readBinding(tenantId, bindingId)` inside `<SafeDialog testId="binding-detail-dialog">`.
  - Falls back automatically to `readCustodyStatus(tenantId)` and `readResources(tenantId)` whenever `receipts` or `resources` props are omitted, while staying reactive to parent-provided arrays when embedded in `SetupView`.
  - Renders `LoadingState`, `EmptyState`, `ErrorState` (with `correlation_id`), `OfflineLimitedBanner`, and `UnknownOutcomeBanner`.
- **Stage Binding (`CR-01.binding.stage.v1`):**
  - Selects usable `STORED` custody receipts (`data-testid="binding-receipt-select"`, displaying only redacted metadata — zero raw tokens) and registered tenant resources (`data-testid="binding-resource-select"`).
  - Embeds `<StepUpPanel scope={{ kind: "TENANT", tenant_id: tenantId }} intentCommandId="CR-01.binding.stage.v1" testIdPrefix="binding-stepup" onReady={...} />`.
  - Submit trigger `data-testid="binding-stage-btn"` invokes `stageBinding(...)`, creating a `STAGED` binding (`binding_epoch`, `credential_epoch`, `version`), then immediately clears the consumed single-use `proofId` and resets `StepUpPanel` (`key` bump) so the next step (`activate`) mints a fresh proof cleanly.
- **Bindings List & Activation (`CR-01.binding.activate.v1`, `intent: "BINDING"`):**
  - Renders `data-testid="binding-list"` with per-binding cards displaying safe `bot_id`, `project_id`, `binding_id`, `primary_resource_id`, `binding_epoch`, `credential_epoch`, `version`, resource verification status, UTC `checked_at`, and `external_state`.
  - State badge `data-testid={`binding-state-badge-${b.binding_id}`}` supports `STAGED`, `ACTIVE`, `DEGRADED`, and `DISABLED` with distinct non-color icons and semantic tones.
  - For every `STAGED` binding, renders `data-testid={`binding-activate-btn-${b.binding_id}`}` consuming the primary resource's verified `evidence_id` (`verification_id`), CAS `expected_version`, and fresh single-use `proof_id`.
  - Displays honest localized server errors (`403 FORBIDDEN`, `409 INVALID_STATE` / `VERSION_CONFLICT`, including unverified primary resource rights or cross-tenant active `bot_id` conflict) with `correlation_id` in `<ErrorState testId="binding-action-error">`, never faking success.

## Verification

- Static hygiene & integrity checks passed: LF-only (`0` CR), `0` tabs, trailing LF, zero `localStorage`/`sessionStorage`/URL secret writes, balanced delimiters, all relative imports & exported symbols verified against `e3ff2461ad2f20359c4eb467dc0aef0325c4f893`, RU/EN `COPY` key parity verified.
- Strict ownership verified via `git diff --name-only`: strictly ONLY the 2 S5-owned files.
- Note: Full `tsc --noEmit`, `vite build`, and Playwright/Cargo integration tests run in Wave 3/CI on `ubuntu-24.04` (`node`/`tsc` not present on this Windows worktree PATH).

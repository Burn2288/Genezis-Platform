# DEV-26 Stream 7 (`s7`) Report — Binding Lifecycle (Rotate, Transfer, Disconnect)

## Scope & Ownership
- **Wave / Assignment:** DEV-26 Wave 2 (`FC-BYOB-ROTATE`, `FC-BYOB-TRANSFER`, `FC-BYOB-DISCONNECT`)
- **Base Commit:** `e3ff2461ad2f20359c4eb467dc0aef0325c4f893`
- **Branch:** `s7-dev26-lifecycle`
- **Exclusive Owned Files:**
  - `apps/mini-app/src/screens/BindingLifecyclePanel.tsx` (NEW)
  - `docs/development/DEV-26/stream-7/REPORT.md` (NEW)
- **Untouched Boundaries:** Did not modify `src/i18n/{ru,en}.ts`, `package.json`, `package-lock.json`, `Cargo.lock`, `Cargo.toml`, `vendor/*`, `docs/d2/v2/*`, or any file owned by another stream.

## Implemented Functionality (`BindingLifecyclePanel.tsx`)

### Exports & Props Seam
- Exports named `BindingLifecyclePanel`, `BindingLifecyclePanelProps`, and default `BindingLifecyclePanel`:
  - `tenantId: string`
  - `bindings?: readonly BotBindingItem[]`
  - `receipts?: readonly CustodyReceiptStatusItem[]`
  - `availableProjects?: readonly HomeProjectSummary[]`
  - `onLifecycleChanged?: () => Promise<void> | void`
- Accepts parent-provided `bindings`/`receipts` when mounted inside `SetupView` and also supports standalone self-loading and manual refresh via `listBindings(tenantId)` and `readCustodyStatus(tenantId)`.
- Bilingual RU/EN copy (`COPY[locale]`) resolved locally through `useI18n()` without touching `src/i18n/{ru,en}.ts`.

### Binding Readback & Honest External State
- Displays binding selector (`lifecycle-binding-select`), local `binding_state` (`ACTIVE`/`STAGED`/`DISABLED`), `binding_id`, `bot_id`, `primary_resource_id`, `binding_epoch`, `credential_epoch`, `version`, and UTC-formatted `checked_at`.
- Surfaces non-confirmed external state (`UNKNOWN` / `UNVERIFIED`) with a unique high-contrast warning `<StatusBadge>` (`data-testid="lifecycle-external-unknown-badge"`) and explicit explanation that previously dispatched Telegram effects are never falsely marked cancelled or confirmed.

### 1. Credential Rotation (`FC-BYOB-ROTATE` -> `CR-01.binding.rotate.v1`)
- Strictly selects an existing usable server-minted `ROTATE` custody receipt (`purpose === "ROTATE"` and `receipt_usable === true` matching `bot_id`) via `data-testid="rotate-receipt-select"` — never accepts raw bot tokens.
- Uses `<StepUpPanel>` with `intentCommandId="CR-01.binding.rotate.v1"`, `intentTargetId={selectedBinding.binding_id}`, and `testIdPrefix="rotate-stepup"`.
- Submits via `rotateBinding(...)` on `data-testid="rotate-submit-btn"`, renders safe readback (`binding_id`, preserved `bot_id`, incremented `credential_epoch`, `version`, `state: ACTIVE`, `operation_id`, `correlation_id`) with zero secret material, and notifies `onLifecycleChanged`.

### 2. Binding Transfer (`FC-BYOB-TRANSFER` -> `CR-01.binding.transfer.v1`)
- Target project selector (`data-testid="transfer-target-select"`) populated from `availableProjects` strictly excluding `tenantId`.
- Uses `<StepUpPanel>` with `intentCommandId="CR-01.binding.transfer.v1"`, `intentTargetId={selectedBinding.binding_id}`, `requireApproval={true}`, and `testIdPrefix="transfer-stepup"`.
- Enforces dual approval: `data-testid="transfer-submit-btn"` remains disabled until both `proofId` and `approvalId` are present; submits `approval_ids: [transferProof.approvalId]` via `transferBinding(...)` and never bypasses dual approval.
- Displays authoritative readback showing source `local_state: TRANSFERRED` (`source_version`), exclusive target `ACTIVE` binding (`target_binding_id`, `target_tenant_id`), `external_state: UNKNOWN`, and `operation_id`.

### 3. Binding Disconnect (`FC-BYOB-DISCONNECT` -> `CR-01.binding.disconnect.v1`)
- Trigger button (`data-testid="disconnect-open-btn"`) opens `<SafeDialog>` (`data-testid="disconnect-dialog"`) explaining that local authority transitions to `DISABLED` while any prior external effects remain `UNKNOWN`.
- Embeds `<StepUpPanel>` with `intentCommandId="CR-01.binding.disconnect.v1"`, `intentTargetId={selectedBinding.binding_id}`, and `testIdPrefix="disconnect-stepup"`.
- Confirms via `data-testid="disconnect-confirm-btn"` calling `disconnectBinding(...)`, closes dialog on confirmation, and displays readback (`state: DISABLED`, `version`, `operation_id`, `external_state: UNKNOWN`).

## Security & Reliability Invariants
- **Single-use proof clearing:** All Step-Up proofs and approval references are cleared (and `StepUpPanel` remounted via incrementing keys) after every mutation attempt (success or failure), on dialog close, and on `tenantId` or `selectedBindingId` changes.
- **Zero browser secret persistence:** No usage of `localStorage`, `sessionStorage`, or URL query/hash storage for proofs, receipts, or tokens.
- **Indeterminate / Offline handling:** Maps `UNKNOWN` transport errors to `<UnknownOutcomeBanner>` with zero auto-retry (manual readback refresh only), `NETWORK_OFFLINE` to `<OfflineLimitedBanner>`, and API errors to `<ErrorState>` with safe `correlation_id`.
- **Accessibility & Telegram WebView fit:** 44px+ touch targets, non-color-only `<StatusBadge>` indicators, `SafeDialog` focus trapping, `<label htmlFor>` bindings, and `minWidth: 0` / `overflowWrap: "anywhere"` layout safety.

## Verification
- Static verification checks performed on both owned files:
  - LF-only line endings (`0` CR bytes) and `0` tab characters.
  - Zero occurrences of `localStorage`, `sessionStorage`, or raw token input controls.
  - All required `data-testid` hooks present (`lifecycle-panel`, `lifecycle-external-unknown-badge`, `rotate-receipt-select`, `rotate-stepup` prefix, `rotate-submit-btn`, `transfer-target-select`, `transfer-stepup` prefix, `transfer-submit-btn`, `disconnect-open-btn`, `disconnect-confirm-btn`).
  - Balanced delimiters and strict TypeScript import/type alignment against `apps/mini-app/src/api/{management,types,client}.ts`, `StepUpPanel.tsx`, `SafeDialog.tsx`, `StatusBadge.tsx`, `StateViews.tsx`, and `tsconfig.json`.
- Note: Full `tsc` / Vite build and Playwright E2E run on GitHub Actions CI after Wave 3 integration (`SetupView`).

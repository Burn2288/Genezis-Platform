# DEV-26 Stream 4 (`s4`) Report — Credential Intake & Secret Custody (`FC-BYOB-CUSTODY`)

- **Branch:** `s4-dev26-custody`
- **Base Commit:** `e3ff2461ad2f20359c4eb467dc0aef0325c4f893` (`dev/dev-26-setup-team-byob`)
- **Exclusive Files Created (2):**
  1. `apps/mini-app/src/screens/CustodyPanel.tsx`
  2. `docs/development/DEV-26/stream-4/REPORT.md`

---

## 1. Implementation Summary (`CustodyPanel.tsx`)

- **Exported Contract:** Named + default export `CustodyPanel` and `CustodyPanelProps`:
  ```ts
  export interface CustodyPanelProps {
    readonly tenantId: string;
    readonly resourceId?: string | null;
    readonly controlEvidenceId?: string | null;
    readonly bindingId?: string | null;
    readonly expectedBindingVersion?: number;
    readonly expectedCredentialEpoch?: number;
    readonly onReceiptStored?: (receipt: CustodyReceiptStatusItem) => void;
    readonly onAuthorityRefresh?: () => Promise<void> | void;
  }
  ```
- **Synthetic-Only Boundary & Write-Only Security Invariants:**
  - Displays a prominent bilingual RU/EN boundary banner (`data-testid="custody-synthetic-boundary"`) stating that only synthetic test credentials (`DEV26_TEST:...` / `DEV14_TEST:...`) are accepted, real Telegram bot tokens are rejected by the server, and bot token possession never establishes owner identity.
  - Uses a masked write-only password input (`<input type="password" autoComplete="off" spellCheck={false} data-testid="custody-token-input" />`) with zero toggle-to-reveal.
  - Clears React input state (`setToken("")`) **synchronously at submit start** before awaiting `intakeCustody(...)` and again in `finally`, guaranteeing zero token retention across success, error, offline, or `UNKNOWN` paths.
  - Never echoes or writes raw tokens to state, DOM, errors, URLs, `localStorage`, `sessionStorage`, or `console.*`.
- **Server Step-Up & Contract Wiring:**
  - Embeds `<StepUpPanel scope={{ kind: "TENANT", tenant_id: tenantId }} intentCommandId="CR-01.custody.intake.v1" testIdPrefix="custody-stepup" onReady={...} />`.
  - Automatically loads tenant resources via `readResources(tenantId)` when `resourceId` is omitted so `CR-01.custody.intake.v1` always targets an active tenant resource (with resource dropdown `custody-resource-select` and purpose selector `custody-purpose-select` for `"STAGE"` | `"ROTATE"`).
  - Resets consumed single-use Step-Up proof cleanly after successful intake (and on Step-Up/expiry/unknown errors) so consecutive `STAGE` -> `ROTATE` intakes mint fresh server proofs without stale-proof errors.
  - Invokes `onReceiptStored(receipt)` and `onAuthorityRefresh()` after refreshing authoritative server status via `readCustodyStatus(tenantId)`.
- **Redacted Readback (`CR-01.custody.status.v1`):**
  - Renders `LOADING`, `OFFLINE_LIMITED`, `UNKNOWN` (manual check only, no auto-retry), `ERROR` (with safe `correlation_id` and retry), `EMPTY` (`custody-empty`), and `READY` states inside `data-testid="custody-status-list"`.
  - Each receipt item renders badge `data-testid={`custody-receipt-badge-${r.custody_receipt_id}`}` (glyph + localized label + semantic tone) and strictly safe fields only: `custody_receipt_id`, `bot_identity`, `bot_id`, `purpose`, `receipt_state` / `state`, `credential_version`, `readiness` / `receipt_usable`, and UTC-formatted `expires_at`.
  - Explicitly notes in RU/EN that raw tokens are write-only and never returned in custody status DTOs or verified-resource readbacks.
- **Localization & Layout:**
  - Bilingual RU/EN copy table (`COPY[locale]`) driven by `useI18n().locale` without modifying `src/i18n/{ru,en}.ts`.
  - Responsive mobile-first layout (`320px`..`720px`, zero horizontal overflow, `>= 44px` touch targets, semantic landmarks & `aria-live` announcements).

---

## 2. Verification

- Strictly 2 owned files created; zero edits to protected paths or other streams' files.
- Static audit: LF-only (`0` CR), `0` tabs, balanced `{}` / `()` / `[]`, zero `localStorage` / `sessionStorage` / `console.*` calls, zero subagents used.

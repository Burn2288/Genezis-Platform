# DEV-26 Stream 3 Report — Team, Invitations & Scoped Grants (`FC-TEAM-INVITE`, `FC-TEAM-GRANT`)

## Scope & Ownership
- **Stream:** `s3` (DEV-26 Wave 2)
- **Base commit:** `e3ff2461ad2f20359c4eb467dc0aef0325c4f893`
- **Branch:** `s3-dev26-team`
- **Exclusive files created (2):**
  1. `apps/mini-app/src/screens/TeamView.tsx`
  2. `docs/development/DEV-26/stream-3/REPORT.md`
- **Unmodified protected boundaries:** `apps/mini-app/src/i18n/{ru,en}.ts`, `Cargo.lock`, `package.json`, `package-lock.json`, `docs/d2/v2/*`, historical `DEV-01..25`, and all other streams' files remain untouched.

## Implemented Deliverable: `apps/mini-app/src/screens/TeamView.tsx`

### Exports & Props Contract
- **Exports:** named export `TeamView` and default export `TeamView`, plus `export interface TeamViewProps`.
- **Props compatibility:** `TeamViewProps extends Partial<Omit<ManagementPanelContext, "tenantId">>` with required `tenantId: string` and optional `communityId`, `locale`, `currentSubjectId`, `onAuthorityRefresh`, `onNavigate`, and `onBackHome`. Accepts either `ManagementPanelContext` from `../api/management` or direct `{ tenantId, currentSubjectId?, onAuthorityRefresh?, onBackHome? }` calls.
- **Bilingual i18n:** Uses `useI18n().locale` (with optional `locale` prop override) and complete inline `COPY["ru" | "en"]` dictionaries inside `TeamView.tsx` (zero edits to `src/i18n/{ru,en}.ts`, zero raw i18n keys). Uses `formatUtcDateTime` and `translateErrorCode` from `../i18n`.

### Backend Contract Bindings (`apps/mini-app/src/api/management.ts`)
- `listTeam(tenantId)` -> `CR-12.team.list.v1`
  - Handles `LOADING` (`LoadingState`), `ERROR` (`ErrorState`, including `403 FORBIDDEN` when actor lacks `team.read` with explicit `correlation_id` and retry), `OFFLINE_LIMITED` (`OfflineLimitedBanner`), `UNKNOWN` (`UnknownOutcomeBanner`), `EMPTY` (`EmptyState`), and `READY`.
  - Guards against stale out-of-order responses via monotonic `requestSeqRef`.
  - When `listTeam` returns `403 FORBIDDEN`, renders honest server denial plus a clearly separated direct invitation acceptance form (`CR-12.capability.accept.v1`) so an invited recipient without `team.read` can still accept an invitation by ID and immediately trigger `onAuthorityRefresh` + team reload.
- `inviteCapability(...)` -> `CR-12.capability.invite.v1`
  - Step-Up gated via `<StepUpPanel scope={{ kind: "TENANT", tenant_id: tenantId }} intentCommandId="CR-12.capability.invite.v1" testIdPrefix="team-stepup" ... />`.
  - Exposes recipient selector (`team-invite-recipient` with quick presets including `subj-dev26-invitee`), presentation role label (`MEMBER` / `MODERATOR` / `ADMIN`), individual capability checkboxes (`team-invite-cap-${cap}` across canonical capabilities plus any server `available_capabilities`), optional `resource_id`, and optional `expires_in_secs`.
  - Does not block selecting capabilities outside the actor's grant; visually marks held vs outside-grant capabilities so over-delegation attempts are submitted honestly to the server and render the server's `403 FORBIDDEN` + `correlation_id`.
- `acceptCapability(...)` -> `CR-12.capability.accept.v1`
  - Triggered from `PENDING` invitation cards (`team-accept-btn-${inv.id}`) with `expected_version: inv.version`; refreshes both `listTeam` and `onAuthorityRefresh`.
- `revokeCapability(...)` -> `CR-12.capability.revoke.v1`
  - Supports both active member grant revocation (`target_kind: "CAPABILITY"`, `team-revoke-btn-${grantIdOrSubject}`) and pending invitation revocation (`target_kind: "INVITATION"`, `team-revoke-inv-btn-${inv.id}`) with configurable non-empty audit reason (`team-revoke-reason`), `expected_version`, and single-use `proof_id`.

### Structural Separation & Security Invariants
- **Active Members & Grants vs Invitations:** Rendered in distinct sections (`data-testid="team-members-list"` vs `data-testid="team-invitations-list"`). `PENDING` invitations carry a distinct warning `StatusBadge` and explicit notice that they grant zero active capabilities until explicit recipient acceptance.
- **Role Labels Non-Authority:** Explicit localized notices (`team-role-non-authority-notice`, inline per-member/per-invitation cues, and form help text) clarify that `OWNER` / `ADMIN` / `MODERATOR` / `MEMBER` are presentation labels only and do not grant capabilities.
- **Delegation vs Bot Binding Transfer:** Explicit localized notice (`team-binding-separation-notice`) distinguishes team capability delegation / owner-transfer from bot binding transfer.
- **Single-Use Step-Up Proof Hygiene:** `proofId` is stored strictly in React component state (never in `localStorage`, `sessionStorage`, or URL query strings). Immediately after consuming a proof on `inviteCapability` or `revokeCapability` (or on `INVALID_STATE`/`CHALLENGE_EXPIRED` errors or `tenantId` change), `stepUpProof` is cleared and `StepUpPanel` is remounted via `key={stepUpKey}` so the next sensitive operation mints a fresh single-use proof.
- **Accessibility & Responsive Layout:** Uses shared design-system classes (`card`, `card-subtle`, `stack-*`, `row-between`, `row-wrap`, `status-dl`, `btn`, `touch-target`, `field-input`, `field-select`), `>=44px` interactive controls, accessible `SafeDialog` for inspecting detailed grant/invitation metadata, and `320px`-safe wrapping with zero horizontal overflow.

### Exposed `data-testid` Hooks
- `team-view`
- `team-members-list`, `team-members-empty`, `team-members-count`, `team-member-card-${subject_id}`, `team-member-cap-${subject_id}-${cap}`, `team-revoke-btn-${grantIdOrSubject}`, `team-member-details-btn-${subject_id}`
- `team-invitations-list`, `team-invitations-empty`, `team-invitations-pending-count`, `team-invitations-accepted-count`, `team-invitation-card-${inv.id}`, `team-invitation-status-${inv.id}`, `team-invitation-zero-cap-${inv.id}`, `team-accept-btn-${inv.id}`, `team-revoke-inv-btn-${inv.id}`, `team-invitation-details-btn-${inv.id}`
- `team-stepup-panel` / `team-stepup-*` (from `StepUpPanel` with `testIdPrefix="team-stepup"`), `team-stepup-active-badge`, `team-stepup-idle-badge`, `team-active-proof-summary`, `team-revoke-reason`
- `team-invite-form`, `team-invite-recipient`, `team-invite-role`, `team-invite-cap-${cap}`, `team-invite-resource`, `team-invite-expires`, `team-invite-submit-btn`
- `team-mutation-success`, `team-mutation-error`, `team-mutation-offline`, `team-mutation-unknown`
- `team-direct-accept-panel`, `team-direct-accept-id`, `team-direct-accept-version`, `team-direct-accept-btn`
- `team-role-non-authority-notice`, `team-pending-zero-cap-notice`, `team-binding-separation-notice`
- `team-refresh-btn`, `team-back-btn`, `team-details-dialog`

## Verification Summary
- Local host environment has Python 3 (no Node/`tsc` or `cargo` locally; full `tsc --noEmit && vite build` and Playwright verification execute on CI runner).
- Verified statically via Python script:
  - LF-only (`0` CR bytes) and `0` tab characters across both new files.
  - Clean UTF-8 encoding and balanced `{}`, `()`, `[]` delimiters in `TeamView.tsx`.
  - Zero references to `localStorage`, `sessionStorage`, `document.cookie`, `window.history`, or `any` types in `TeamView.tsx`.
  - All required `data-testid` attributes, named + default exports, and exact import/prop contracts cross-checked against `management.ts`, `types.ts`, `client.ts`, `StepUpPanel.tsx`, `StatusBadge.tsx`, `StateViews.tsx`, `SafeDialog.tsx`, and `i18n/index.ts`.
  - Strict ownership check: `git status` and diff against base `e3ff2461ad2f20359c4eb467dc0aef0325c4f893` contain exclusively the two assigned S3 files.

# DEV-36 — Stream 3 (S3) Wave 3A Report

## 1. Assignment & Ownership

- **Stream:** `s3` (`Genezis_Platform_Stream 3`)
- **Wave:** DEV-36 Wave 3A — Mini App Portal API Client, RU/EN Copy & 3 Screen Workspaces
- **Base Commit:** `0788cb3a42c02ca187d4e317d1bebfcc1132841a` (DEV-36 Wave 2 integrated base)
- **Branch:** `s3-dev36`
- **Exclusive S3 Files Created (6 new files, 0 foreign files modified):**
  1. `apps/mini-app/src/api/portal.ts`
  2. `apps/mini-app/src/i18n/portalCopy.ts`
  3. `apps/mini-app/src/screens/SupportView.tsx`
  4. `apps/mini-app/src/screens/ProfileView.tsx`
  5. `apps/mini-app/src/screens/PlansView.tsx`
  6. `docs/development/DEV-36/stream-3/REPORT.md`

## 2. Delivered Contracts & Architecture

### 2.1 `apps/mini-app/src/api/portal.ts`

Typed client strictly aligned to the `#[serde(deny_unknown_fields)]` wire DTOs in `crates/runtime/src/core_ops/portal/{mod,support,op_handoff,profile_handle,plans}.rs` and `docs/development/DEV-36/API_SEAMS.md`:

- **Unified Projection (1):** `fetchPortalProjection` (`CR-19.portal.projection.v1`, read)
- **Support, Availability, Appeals & Diagnostics (10):**
  - `getSupportAvailability` (`CR-11.ticket.get_availability.v1`, read)
  - `createSupportTicket` (`CR-11.ticket.create.v1`, mutation)
  - `listSupportTickets` (`CR-11.ticket.list.v1`, read)
  - `readSupportTicket` (`CR-11.ticket.read.v1`, read)
  - `assignSupportTicket` (`CR-11.ticket.assign.v1`, mutation)
  - `replySupportTicket` (`CR-11.ticket.reply.v1`, mutation)
  - `escalateSupportTicket` (`CR-11.ticket.escalate.v1`, mutation)
  - `closeSupportTicket` (`CR-11.ticket.close.v1`, mutation)
  - `reopenSupportTicket` (`CR-11.ticket.reopen.v1`, mutation)
  - `reviewSupportAppeal` (`CR-11.appeal.review.v1`, mutation)
  - `linkTicketDiagnostic` (`CR-11.ticket.link_diagnostic.v1`, mutation)
- **OP Case, Independent Two-Person JIT & Redacted Diagnostics (5):**
  - `openOpCase` (`CR-14.op.case.open.v1`, mutation)
  - `requestOpJit` (`CR-14.op.jit.request.v1`, mutation)
  - `decideOpJit` (`CR-14.op.jit.decide.v1`, mutation)
  - `revokeOpJit` (`CR-14.op.jit.revoke.v1`, mutation)
  - `readOpCaseDiagnostics` (`CR-10.op.case.diagnostics.read.v1`, read)
- **Voluntary Profile Lifecycle (7):**
  - `createProfile` (`CR-15.profile.create.v1`, mutation)
  - `readOwnProfile` (`CR-15.profile.read.v1`, read)
  - `updateProfile` (`CR-15.profile.update.v1`, mutation)
  - `publishProfile` (`CR-15.profile.publish.v1`, mutation)
  - `lookupProfile` (`CR-15.profile.lookup.v1`, read)
  - `withdrawProfile` (`CR-15.profile.unpublish.v1`, mutation)
  - `deleteProfile` (`CR-15.profile.delete.v1`, mutation)
- **Global Handle Registry & Step-Up Reissue (4):**
  - `checkHandleAvailability` (`CR-16.handle.availability.v1`, read)
  - `claimHandle` (`CR-16.handle.claim.v1`, mutation)
  - `releaseHandle` (`CR-16.handle.release.v1`, mutation)
  - `reviewHandleReissue` (`CR-16.handle.reissue.review.v1`, mutation + `security_references.proof_id`)
- **Freemium Plans, Entitlements & Quotas (3):**
  - `readPlanEntitlements` (`CR-03.entitlements.read.v1`, read)
  - `checkPlanQuota` (`CR-19.plan.quota.check.v1`, mutation with `mutation: true` matching server `is_dev36_mutation_contract`)
  - `changeTenantPlan` (`CR-19.plan.change.v1`, mutation + `security_references.proof_id`)
- **Step-Up Proof Minting:**
  - `mintPortalStepUpProof(tenantId, intentCommandId, intentTargetId?)` executes `startBrowserAssurance` -> `parseHandoffQueryParams` -> `completeBrowserAssurance` -> `establishAssurance` and binds `intentTargetId` (`reservationId` for `CR-16.handle.reissue.review.v1`, `plan_id` for `CR-19.plan.change.v1`).
- **CAS Safety:** All mutations normalize `expected_version >= 1` via `normalizePositiveVersion`.

### 2.2 `apps/mini-app/src/i18n/portalCopy.ts`

- Complete symmetric RU/EN dictionary (`PORTAL_COPY.ru` and `PORTAL_COPY.en`) with 100% key parity and zero Cyrillic in `PORTAL_COPY.en`.
- Explicit `OBSERVED_ONLY` non-claim boundary copy, UID-independence notices, non-admin entitlement notices, and zero-billing (`FC-PLAN-PAYMENTS` remains `PROPOSED`) notices.
- Dedicated `mapPortalErrorCode` mapper covering `OP_LANE_REQUIRED`, `SELF_APPROVAL_FORBIDDEN`, `JIT_EXPIRED`, `JIT_NOT_ACTIVE`, `PROFILE_NOT_VISIBLE`, `AUDIENCE_FORBIDDEN`, `STALE_PROFILE_GENERATION`, `HANDLE_ALREADY_CLAIMED`, `HANDLE_QUARANTINED`, `HANDLE_INVALID`, `STALE_HANDLE_GENERATION`, `RATE_LIMITED`, `HANDLE_LOOKUP_RATE_LIMITED`, `QUOTA_EXCEEDED`, `STEP_UP_REQUIRED`, `STEP_UP_EXPIRED`, `CHALLENGE_EXPIRED`, `STEP_UP_PROOF_ALREADY_CONSUMED`, `VERSION_CONFLICT`, `PLAN_VERSION_CONFLICT`, `EXPECTED_VERSION_MISMATCH`, `INVALID_STATE`, `FORBIDDEN`, and `NETWORK_OFFLINE`.

### 2.3 Screen Workspaces & Locked Seam Compliance

- **Locked S7 Seam (`App.tsx`):**
  - `PortalScreenProps` (`locale`, `activeTenantId`, `subjectId`, `permittedActions`) exported from `SupportView.tsx` and re-exported from `ProfileView.tsx` and `PlansView.tsx`.
  - Named + default exports: `SupportView`, `ProfileView`, `PlansView`.
- **Locked S6 Seam (5 Panels):**
  - `SupportView.tsx` wires `SupportTicketsPanel` and `SupportOpCasePanel` with exact locked prop names and signatures.
  - `ProfileView.tsx` wires `ProfilePrivacyPanel` and `HandleRegistryPanel` with exact locked prop names and signatures, clearing `lookupResult` / `availabilityResult` on fail-closed errors and clearing single-use Step-Up proof after consumption or expiry.
  - `PlansView.tsx` wires `PlansEntitlementsPanel` with exact locked prop names and signatures, passing `plan_id` on Step-Up mint and clearing Step-Up proof after consumption or expiry.
- **Locale Switch & Hygiene:**
  - Every screen clears transient `feedback` and `error` banners in `useEffect(..., [locale])` so RU banners never leak into EN.
  - Every screen renders fail-closed `FORBIDDEN` (`retryable={false}`), `OFFLINE_LIMITED`, `LOADING`, and `ERROR` states, `support-nonclaim-banner` containing `OBSERVED_ONLY`, `>= 44px` touch targets, and `320px`-safe zero-overflow flex/grid containers (`minWidth: 0`, `maxWidth: "100%"`, `boxSizing: "border-box"`).

## 3. Local Static Verification (Windows Host)

Local Windows environment has `python.exe` (no `node`/`tsc`/`cargo`; full `tsc`, `vite build`, and Playwright suites run on Linux CI after Wave 3A integration). Static checks executed via Python across all 6 S3 files:

- LF-only line endings (`0` CR bytes) and `0` tab characters across all 6 files.
- Valid UTF-8 and balanced `{}()[]` delimiters across all TS/TSX files.
- 100% RU/EN key parity in `PORTAL_COPY`, `0` Cyrillic characters in `PORTAL_COPY.en`, `portal.ts`, `SupportView.tsx`, `ProfileView.tsx`, and `PlansView.tsx`.
- Zero forbidden tokens (`document.cookie`, browser storage APIs, `console.log`, `dangerouslySetInnerHTML`, `: any`, `as any`, `@ts-ignore`, `@ts-nocheck`).
- Verified all non-S6-sibling imports resolve to existing workspace files and exported symbols, with zero unused imports.
- Verified exact `git status` contains strictly the 6 assigned new files.

## 4. Targeted CI Fix #1 (`dev36-functional-01` `tsc-check`)

- Fixed `TS2339` on `ApiError` across `SupportView.tsx`, `ProfileView.tsx`, and `PlansView.tsx`: replaced `err.status === 403 || err.status === 404` with `err.httpStatus === 403 || err.httpStatus === 404` matching `ApiError` in `apps/mini-app/src/api/types.ts`.
- Updated offline detection in `loadWorkspace` and `mapActionError` across all 3 screen files to `(err.offline || err.code === "NETWORK_OFFLINE")`.
- Re-audited all imports, JSX props, and `ApiError`/`PortalProjectionResult`/S6 panel interface compatibility against the full synced worktree (`e6c2d94b8b1a60f9846b25800fe8d29856b9d9cc`), confirming zero remaining type mismatches, LF-only (`0` CR, `0` tabs), and `0` Cyrillic in `PORTAL_COPY.en`.

## 5. Targeted CI Fix #2 (`dev36-functional-03` `BROWSER_FAIL_C10_ENGLISH_MATRIX`)

- Decoupled `loadWorkspace` from locale changes across `SupportView.tsx`, `ProfileView.tsx`, and `PlansView.tsx`: stored `copy.announcements.{supportLoaded,profileLoaded,plansLoaded}` in `loadedAnnouncementRef`, passed `loadedAnnouncementRef.current` to `announce(...)`, and narrowed `loadWorkspace`'s `useCallback` dependencies to `[activeTenantId, announce]`.
- Prevents RU <-> EN locale toggles from recreating `loadWorkspace`, resetting `phase` to `"LOADING"`, and firing abortable redundant projection refetches during view switches.
- Verified LF-only (`0` CR, `0` tabs), balanced delimiters, and zero edits outside exclusive S3 files.

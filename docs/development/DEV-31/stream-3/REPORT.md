# DEV-31 Stream 3 (S3) Report — Spaces API Client, Bilingual Copy & SpacesView UI

## Scope & Ownership

- **Stream:** `s3` (DEV-31 Wave 3A — Spaces, Interests, Starter Policy & AccessGrant Client/UI)
- **Base commit (`WAVE2_MERGE`):** `1f2dd127b674a55402621901d21c71c3e5cf17db`
- **Branch:** `s3-dev31`
- **Exclusive physical files created (4 NEW files, zero edits to shared/forbidden files):**
  1. `apps/mini-app/src/api/spaces.ts`
  2. `apps/mini-app/src/i18n/spacesCopy.ts`
  3. `apps/mini-app/src/screens/SpacesView.tsx`
  4. `docs/development/DEV-31/stream-3/REPORT.md`

## Delivered Artifacts & Contract Alignment

### 1. `apps/mini-app/src/api/spaces.ts`
Strict TypeScript contract client built over `callContract` (`POST /v2/contracts/{childID}`, `X-Contract-Manifest: 2`, `credentials: "same-origin"`, `X-CSRF-Token` on mutations), 100% aligned with `#[serde(deny_unknown_fields)]` wire DTOs in `crates/runtime/src/core_ops/spaces/{policy.rs, catalog.rs, grants.rs}` and `crates/runtime/src/core_ops/access_queue/queue.rs`:
- `fetchSpacesProjection(tenantId, opts?)` -> `CR-03.spaces.projection.v1`
- `listSpaces(tenantId, filters?)` -> `CR-03.spaces.list.v1`
- `saveSpaceInterests(tenantId, communityId, interestTags, expectedVersion?, idempotencyKey?)` -> `CR-03.spaces.interest.v1`
- `readInitialSpacesPolicy(tenantId, communityId, opts?)` -> `CR-01.initial_spaces.read.v1`
- `publishInitialSpacesPolicy(tenantId, communityId, initialSpaceIds, stepUpProofId, expectedVersion?, idempotencyKey?)` -> `CR-01.initial_spaces.publish.v1` (omits `security_references` when proof is empty so server returns `403 STEP_UP_REQUIRED` cleanly; sends `expected_version` and `input.expected_policy_revision` for CAS)
- `grantSpaceAccess(tenantId, resourceId, subjectId, reason, idempotencyKey?)` -> `CR-08.grant.grant.v1`
- `revokeSpaceAccess(tenantId, grantId, expectedVersion, reason, idempotencyKey?)` -> `CR-08.grant.revoke.v1`
- `expireSpaceAccess(tenantId, grantId, expectedVersion, reason, idempotencyKey?)` -> `CR-08.grant.expire.v1`
- `readSpaceGrant(tenantId, grantId)` -> `CR-08.grant.read.v1`
- `listSpaceGrants(tenantId, filters?)` -> `CR-08.grant.list.v1`
- `requestAdditionalSpaceAccess(tenantId, communityId, resourceId, reason?, idempotencyKey?)` -> `CR-06.access.request.v1` (`scope: { kind: "TENANT", tenant_id, resource_id }`, `input: { resource_id, kind: "ADDITIONAL" }`, `idempotency_key`, `expected_version: 0`)

### 2. `apps/mini-app/src/i18n/spacesCopy.ts`
Complete symmetric RU & EN copy (`SPACES_COPY: Record<Locale, SpacesCopy>`) plus formatters (`formatSpaceKindLabel`, `formatAclScopeLabel`, `formatInterestTagLabel`):
- Covers workspace header, filters, interest pills & profile metadata, space cards (`APP_SECTION`/`PRIVATE_CHAT`/`CHANNEL`/`FORUM_TOPIC`), ACL scopes, ForumTopic navigation-only disclaimer, local grant vs Telegram observation separation, additional space request flow, Step-Up/409/CAS feedback for starter policies and grants, sanction warning banner, and pinned starter admission summary.
- Zero untranslated keys and zero Cyrillic leakage in EN.

### 3. `apps/mini-app/src/screens/SpacesView.tsx`
- **Exact S7 export seam:**
  ```ts
  export interface SpacesViewProps {
    locale: "ru" | "en";
    activeTenantId: string;
    subjectId: string;
    permittedActions: readonly string[];
    onGoOnboarding?: () => void;
    onGoQueue?: () => void;
  }
  export function SpacesView(props: SpacesViewProps)
  export default SpacesView;
  ```
- **Exact S6 component integration:**
  - Imports `{ InitialSpacesPolicyPanel, type PolicySpaceOption, type PolicyRevisionSummary }` from `"../components/InitialSpacesPolicyPanel"` (rendered when `permitted_actions` includes `"community.initial_spaces.read"` or `"community.initial_spaces.publish"`).
  - Imports `{ GrantsLifecyclePanel, type GrantRowView }` from `"../components/GrantsLifecyclePanel"` (rendered when `permitted_actions` includes `"grant.read"` or `"access.manage"`, hydrated across all tenant grants via `listSpaceGrants` + `readSpaceGrant` merged with `projection.grants` so Owner/Admin see seeded and newly created grants for all subjects).
- **Required `data-testid`s & guards:**
  - `spaces-view`, `spaces-kind-filter`, `spaces-search-input`, `interest-tag-${tag}`, `interests-save-btn`, `space-card-${id}`, `space-topic-nav-${id}`, `space-request-btn-${id}` (strictly rendered ONLY for eligible non-`FORUM_TOPIC`, non-granted spaces).
  - Displays blocking sanction warning (`spaces-sanction-banner`), pinned starter admission summary (`spaces-pinned-starter`), honest `grant_state` vs `observation_state` separation, and truthful feedback for Step-Up (`403`/`422`), `409 INVALID_STATE` (sanction / ForumTopic guard), and `409 VERSION_CONFLICT` auto-reload.
  - Responsive `320px`/`1280px`-safe layout (`minmax(min(..., 100%), 1fr)`, `minWidth: 0`, `boxSizing: "border-box"`, `>= 44px` touch targets).

## Static Verification

- Verified locally via Python static validator: LF-only (`0` CR), `0` tabs, UTF-8 clean, balanced `{}()[]` delimiters, 100% RU/EN key parity in `spacesCopy.ts`, zero forbidden tokens (`localStorage`/`sessionStorage`/`document.cookie`/`console.log`/`: any`/`as any`/`dangerouslySetInnerHTML`), exact S6/S7 seam alignment, and strictly 4 new S3 files in `git status`.

## CI Fix #1 (`BROWSER_FAIL_C04_ADDITIONAL_REQUEST`, base `4031cb8ca8190b7fb87ce9b2049f7a6954263d20`)

- Updated `requestAdditionalSpaceAccess` in `apps/mini-app/src/api/spaces.ts` (line 607 + JSDoc on line 586) to send `expected_version: 1` instead of `0`, matching `crates/runtime/src/core_ops/access_queue/queue.rs:354` (`expected_version >= 1`).
- Verified LF-only (`0` CR), `0` tabs, and strictly 2 modified files (`apps/mini-app/src/api/spaces.ts`, `docs/development/DEV-31/stream-3/REPORT.md`).

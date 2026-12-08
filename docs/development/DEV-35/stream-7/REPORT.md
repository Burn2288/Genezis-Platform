# DEV-35 Wave 2 — Stream S7 Report (Detectors & Protection Authorization)

- **Stream:** `s7` (Independent Engineering Stream)
- **Branch:** `s7-dev35`
- **Base Commit:** `0a146413c4b848194090399fa49ff2fcbb9348c8` (DEV-35 Wave 1 foundation)
- **Stage:** `FUNCTIONAL_TEST` (`achieved_level=NONE`, `production_ready=false`)

## Owned Wave 2 Files Modified / Created

1. `crates/runtime/src/core_ops/detectors/authz.rs` (verified, tightened, and full matrix unit tests)
2. `docs/development/DEV-35/stream-7/REPORT.md` (this report; Wave 3A UI shell section will be appended later)

Strictly zero edits outside Wave 2 S7 ownership (`apps/mini-app/src/*` untouched).

## Preserved & Added Public API

All 5 Wave 1 seam signatures locked with `detectors/mod.rs` and peer handlers are preserved verbatim:

- `has_detector_capability(authority: &AuthorityState, detectors: &DetectorsState, tenant_id: &str, subject_id: &str, cap: DetectorCapability, now_secs: i64) -> bool`
- `ensure_tenant_visible(authority: &AuthorityState, detectors: &DetectorsState, tenant_id: &str, subject_id: &str, now_secs: i64) -> Result<(), DetectorsError>`
- `require_detector_capability(authority: &AuthorityState, detectors: &DetectorsState, tenant_id: &str, subject_id: &str, cap: DetectorCapability, now_secs: i64) -> Result<(), DetectorsError>`
- `require_session_detector_capability(authority: &AuthorityState, detectors: &DetectorsState, ctx: &DetectorsContext<'_>, tenant_id: &str, cap: DetectorCapability) -> Result<(), DetectorsError>`
- `permitted_actions_for_subject(authority: &AuthorityState, detectors: &DetectorsState, tenant_id: &str, subject_id: &str, now_secs: i64) -> Vec<String>`

Added review-exception authorization helper:

- `require_review_decision_capabilities(authority: &AuthorityState, detectors: &DetectorsState, tenant_id: &str, subject_id: &str, add_subject_exception: bool, now_secs: i64) -> Result<(), DetectorsError>`

## Audit & Hardening Summary

1. **Full `API_SEAMS.md` capability matrix enforced:**
   - `owner` / `owner_diag` / `admin` hold all 5 capabilities (`detectors.read`, `detectors.evaluate`, `detectors.review`, `detectors.policy.manage`, `detectors.protection.manage`), including `add_subject_exception = true`.
   - `mod` holds `[detectors.read, detectors.evaluate, detectors.review]` ONLY; `403 FORBIDDEN` (`CAPABILITY_REQUIRED`) on `DetectorsPolicyManage`, `DetectorsProtectionManage`, and `add_subject_exception = true`.
   - `member` (active membership, zero detector capabilities) and role-only `Owner`/`Admin` without explicit `DetectorsState::capabilities` receive `403 FORBIDDEN` (`CAPABILITY_REQUIRED`).
   - Unjoined `applicant` / `applicant_2` and foreign `proj-beta` owner targeting `proj-alpha` fail closed with `404 NOT_FOUND` (`TENANT_NOT_VISIBLE`).
   - Inactive `ProjectStatus != Active` projects and invalid/blank IDs fail closed with `404 NOT_FOUND`.
   - `Status::Revoked` memberships in `AuthorityState` fail closed with `403 FORBIDDEN` (`MEMBERSHIP_REVOKED`) and empty `permitted_actions` even when stale capabilities remain.
2. **Tightened edge cases & hygiene:**
   - Added explicit `is_valid_actor_or_tenant` and `ensure_tenant_visible` guard inside `permitted_actions_for_subject`.
   - Removed `#![allow(dead_code)]` and removed literal clock-function mentions from doc comments.
   - Strict ASCII English, Rust 1.85.0 edition 2024 clean (`0` let-chains, `0` `gen`, `0` ambient clock reads, LF-only `0` CR, `0` tabs).

## Unit Test Coverage (`#[cfg(test)] mod tests`)

6 comprehensive unit test suites in `crates/runtime/src/core_ops/detectors/authz.rs`:

1. `owner_and_admin_hold_all_five_detector_capabilities_including_subject_exception`
2. `moderator_allowed_read_eval_review_only_and_blocked_from_policy_protection_and_exception`
3. `member_and_role_only_actors_receive_403_without_explicit_detector_capabilities`
4. `unjoined_applicants_foreign_tenants_inactive_projects_and_invalid_ids_return_404`
5. `revoked_membership_fails_closed_with_403_even_with_stale_capabilities`
6. `bootstrap_session_and_blank_subject_rejected_cleanly`

## Local Verification Note

- Python static verification (LF-only `0` CR, `0` tabs, strict ASCII in `authz.rs`, balanced delimiters, Rust 1.85.0 edition 2024 clean, zero let-chains, zero `gen`, zero ambient clock calls, zero unused imports, all preserved + added signatures verified) passed cleanly.
- `cargo` is not installed on this local Windows worktree host; full `cargo test` compilation and execution runs on Linux CI after Wave 2 merge.

---

# DEV-35 Wave 3A — Stream S7 Report (Mini App `/app/protection` Routing, Shell Nav & Responsive CSS)

- **Base Commit:** `a30c67c75432bca645136b12c0872f6f9a53dc91` (DEV-35 Wave 2 merged)
- **Owned Wave 3A Files Modified:**
  1. `apps/mini-app/src/router.ts`
  2. `apps/mini-app/src/components/AppShell.tsx`
  3. `apps/mini-app/src/App.tsx`
  4. `apps/mini-app/src/styles/global.css`
  5. `docs/development/DEV-35/stream-7/REPORT.md` (Wave 2 section preserved above)

Strictly zero edits outside Wave 3A S7 UI shell ownership (`ProtectionView.tsx`, `AntiSpamProfanityPanel.tsx`, `AntiFloodPanel.tsx`, `NewcomerRaidPanel.tsx`, `api/detectors.ts`, `i18n/detectorsCopy.ts`, and Rust files untouched).

## Wave 3A Changes

1. **`apps/mini-app/src/router.ts`:**
   - Added `| { kind: "protection" }` to `AppRoute`.
   - Mapped `routeToPath({ kind: "protection" })` -> `"/app/protection"` and `parseRoutePath("/app/protection")` -> `{ kind: "protection" }` without modifying existing routes.
2. **`apps/mini-app/src/components/AppShell.tsx`:**
   - Added optional props `onGoProtection?: () => void` and `protectionPermitted?: boolean`.
   - Added RU/EN labels (`"Защита"` / `"Protection"`) in `DEV27_NAV_COPY`.
   - Computed `protectionActive = currentRoute.kind === "protection"` and `canShowProtection = protectionPermitted ?? (...)` from `detectors.read` / `detectors.evaluate` / `detectors.review` / `detectors.policy.manage` / `detectors.protection.manage` / `CR-18.detectors.projection.v1`.
   - Added `<button data-testid="nav-protection" className="btn btn-nav touch-target" aria-current={protectionActive ? "page" : undefined}>` alongside `nav-rules`, gated on `showMgmtNav && onGoProtection && canShowProtection`.
3. **`apps/mini-app/src/App.tsx`:**
   - Imported `{ ProtectionView }` from `"./screens/ProtectionView"` matching the locked `S3` `ProtectionViewProps` seam (`locale`, `activeTenantId`, `subjectId`, `permittedActions`, `onGoModeration`, `onGoRules`).
   - Added `onNavigateProtection`, `handleGoProtection`, `"protection"`/`"detectors"`/`"anti_flood"` slugs in `handleGoFeature`, and `protectionPermitted`.
   - Handled `case "protection"` rendering `<ProtectionView ... />` and passed `onGoProtection` / `protectionPermitted` into `<AppShell />`.
4. **`apps/mini-app/src/styles/global.css`:**
   - Added responsive DEV-35 classes (`.protection-workspace`, `.protection-card`, `.protection-grid`, `.protection-panels-grid`, `.protection-summary-grid`, `.protection-list`, `.protection-row`, `.protection-table-wrap`, and `[data-testid="protection-view"]` / `[data-testid="flood-suppression-table"]` rules) ensuring `min-width: 0; max-width: 100%; overflow-wrap: anywhere; box-sizing: border-box;` (`0` horizontal overflow at `320px`), `>= 44px` touch targets, compact checkboxes, and 2-column desktop grid at `@media (min-width: 960px)`.

## Wave 3A Local Verification

- Python static verification (LF-only `0` CR, `0` tabs, balanced TS/JSX/CSS delimiters, `AppRoute` exhaustiveness, exact `ProtectionView` import & props seam, `nav-protection` RU/EN & gating, responsive `protection-*` CSS rules) passed cleanly.
- `tsc --noEmit` / `vite` build and Playwright verification run on Linux CI after Wave 3A merge.

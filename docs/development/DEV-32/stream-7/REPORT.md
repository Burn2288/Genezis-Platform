# DEV-32 Wave 2 — Stream S7 Report (Existing Member Migration Authorization)

- **Stream:** `s7` (Independent Engineering Stream)
- **Branch:** `s7-dev32`
- **Base Commit:** `c06b03136fa0e613e1f9e56352887b97b9fddc88` (DEV-32 Wave 1 merged)
- **Stage:** `FUNCTIONAL_TEST` (`achieved_level=NONE`, `production_ready=false`)

## Owned Wave 2 Files Modified / Created

1. `crates/runtime/src/core_ops/migration/authz.rs` (hardened implementation + unit tests)
2. `docs/development/DEV-32/stream-7/REPORT.md` (this report)

Strictly zero edits outside Wave 2 S7 ownership (`apps/mini-app/src/*` untouched, deferred to Wave 3A).

## Preserved & Added Public API

All 4 Wave 1 seam signatures expected by `planner.rs`, `lifecycle.rs`, `reader.rs`, and `executor.rs` are preserved verbatim:

- `has_migration_capability(authority: &AuthorityState, migration: &MigrationState, tenant_id: &str, subject_id: &str, cap: MigrationCapability, now_secs: i64) -> bool`
- `ensure_tenant_visible(authority: &AuthorityState, migration: &MigrationState, tenant_id: &str, subject_id: &str, now_secs: i64) -> Result<(), MigrationError>`
- `require_migration_capability(authority: &AuthorityState, migration: &MigrationState, tenant_id: &str, subject_id: &str, cap: MigrationCapability, now_secs: i64) -> Result<(), MigrationError>`
- `permitted_actions_for_subject(authority: &AuthorityState, migration: &MigrationState, tenant_id: &str, subject_id: &str, now_secs: i64) -> Vec<&'static str>`

Added session-aware fail-closed helper:

- `require_session_migration_capability(authority: &AuthorityState, migration: &MigrationState, ctx: &MigrationContext<'_>, tenant_id: &str, cap: MigrationCapability) -> Result<(), MigrationError>`

## Hardening Summary

1. **Identifier & empty-value fail-closed guard:** Empty, whitespace-only, control-char, or angle-bracket `tenant_id` / `subject_id` values fail closed (`404 TENANT_NOT_VISIBLE` / `false` / empty `permitted_actions`).
2. **Revoked membership override:** `Status::Revoked` in `AuthorityState` causes `ensure_tenant_visible` and `require_migration_capability` to return `404 TENANT_NOT_VISIBLE`, `has_migration_capability` to return `false`, and `permitted_actions_for_subject` to return `[]`, even when stale capabilities remain in `MigrationState::capabilities`.
3. **Role-free capability separation:** Role labels (`OWNER`, `ADMIN`, `MODERATOR`, `MEMBER`) never grant capabilities. `Moderator` holds `[MigrationRead]` only (`MigrationManage` -> `403 CAPABILITY_REQUIRED`); `Member` and role-only `Role::Owner` without explicit `MigrationState::capabilities` receive `403 CAPABILITY_REQUIRED` on both `MigrationRead` and `MigrationManage`.
4. **Cross-tenant isolation:** Foreign tenants (`proj-beta` accessing `proj-alpha` and vice versa) fail closed with `404 NOT_FOUND` (`TENANT_NOT_VISIBLE`).
5. **Bootstrap & Rust 1.85.0 hygiene:** Removed `#![allow(dead_code, unused_variables)]`, added `require_session_migration_capability` (`BOOTSTRAP_RESTRICTED` -> `403`, blank subject -> `401`), zero let-chains, zero `gen` identifiers, zero ambient clock reads, LF-only (`0` CR), `0` tabs.

## Unit Test Coverage (`#[cfg(test)] mod tests`)

5 unit tests in `crates/runtime/src/core_ops/migration/authz.rs`:

1. `owner_and_admin_hold_manage_and_read_capabilities`
2. `moderator_read_only_and_member_or_role_only_denied_with_403`
3. `foreign_tenant_and_invalid_ids_isolated_with_404`
4. `revoked_membership_fails_closed_with_404_even_with_stale_capabilities`
5. `bootstrap_session_and_blank_subject_rejected_cleanly`

## Local Verification Note

- Python static verification (LF-only `0` CR, `0` tabs, balanced delimiters, Rust 1.85.0 edition 2024 clean, zero let-chains, zero `gen`, zero ambient clock calls, zero unused imports, all preserved + added signatures verified) passed cleanly.
- `cargo` is not installed on this local Windows worktree host; full `cargo test` compilation and execution runs on Linux CI after Wave 2 merge.

---

# DEV-32 Wave 3A — Stream S7 Report (Mini App `/app/migration` Routing, Shell Nav & Responsive CSS)

- **Base Commit:** `e277a9ab4761871f2a58f28956c83f0aaae42ccd` (DEV-32 Wave 2 merged)
- **Owned Wave 3A Files Modified:**
  1. `apps/mini-app/src/router.ts`
  2. `apps/mini-app/src/components/AppShell.tsx`
  3. `apps/mini-app/src/App.tsx`
  4. `apps/mini-app/src/styles/global.css`
  5. `docs/development/DEV-32/stream-7/REPORT.md`

Strictly zero edits outside Wave 3A S7 ownership (`MigrationView.tsx`, `Migration*.tsx`, `api/migration.ts`, `i18n/migrationCopy.ts`, and Rust files untouched).

## Wave 3A Changes

1. **`apps/mini-app/src/router.ts`:**
   - Added `{ kind: "migration" }` to `AppRoute`.
   - Mapped `routeToPath({ kind: "migration" })` -> `"/app/migration"` and `parseRoutePath("/app/migration")` -> `{ kind: "migration" }`.
2. **`apps/mini-app/src/components/AppShell.tsx`:**
   - Added optional props `onGoMigration?: () => void` and `migrationPermitted?: boolean` (with fallback check on `migration.read` / `migration.manage`).
   - Added RU/EN labels (`"Миграция"` / `"Migration"`) in `DEV27_NAV_COPY` and rendered `<button data-testid="nav-migration" className="btn btn-nav touch-target" aria-current={migrationActive ? "page" : undefined}>` strictly gated on `showMgmtNav && onGoMigration && canShowMigration`.
3. **`apps/mini-app/src/App.tsx`:**
   - Imported `{ MigrationView }` from `"./screens/MigrationView"` matching the locked `S3` `MigrationViewProps` seam (`locale`, `activeTenantId`, `subjectId`, `permittedActions`, `onGoEntryControl`, `onGoSpaces`).
   - Derived `migrationPermitted = permittedActionIds.includes("migration.read") || permittedActionIds.includes("migration.manage")`.
   - Wired `onNavigateMigration`, `handleGoMigration`, feature slugs (`migration`/`member_migration`/`entry_migration`), `case "migration"` rendering `<MigrationView ... />`, and `onGoMigration` / `migrationPermitted` into `<AppShell />`.
4. **`apps/mini-app/src/styles/global.css`:**
   - Added responsive DEV-32 `migration-*` styles (`migration-view`, `migration-grid`, `migration-panels-grid`, `migration-summary-grid`, `migration-card`, `migration-header`, `migration-pills`, `migration-pill`, `migration-form`, `migration-actions`, `migration-candidate-list`, `migration-candidate-option`, `migration-cohort-list`, `migration-cohort-row`, `migration-notice`) with zero horizontal overflow at `320px`, `width: 100%; max-width: 100%; min-width: 0; box-sizing: border-box` on controls/cards/pills, `>= 44px` touch targets, compact non-stretched checkboxes, and 2-column desktop layout at `>= 960px`.

## Wave 3A Local Verification

- Python static verification (LF-only `0` CR, `0` tabs, balanced TS/JSX/CSS delimiters, `AppRoute` exhaustiveness, exact `MigrationView` import & props seam, `nav-migration` RU/EN & gating, responsive `migration-*` CSS rules) passed cleanly.
- `tsc` / `vite` build and Playwright verification run on Linux CI after Wave 3A merge.

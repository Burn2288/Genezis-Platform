# DEV-32 Stream 4 (`s4`) Report — Migration Reader & Workspace Projection (`FC-ENTRY-MIGRATION`)

- **Branch:** `s4-dev32`
- **Base Commit:** `c06b03136fa0e613e1f9e56352887b97b9fddc88` (`DEV-32 Wave 1`)
- **Exclusive Owned Files (2):**
  1. `crates/runtime/src/core_ops/migration/reader.rs`
  2. `docs/development/DEV-32/stream-4/REPORT.md`

---

## 1. Implementation Summary (`crates/runtime/src/core_ops/migration/reader.rs`)

Preserved both exact Wave 1 public signatures expected by `migration/mod.rs`:
- `handle_migration_read(authority, entry, migration, ctx, req_val) -> Result<MigrationOutcome, MigrationError>`
- `handle_migration_projection(authority, entry, migration, ctx, req_val) -> Result<MigrationOutcome, MigrationError>`

### `handle_migration_read` (`CR-06.migration.read.v1`)
- Enforces `ensure_not_bootstrap(ctx)`, strict `#[serde(deny_unknown_fields)]` request parsing, `scope.require_tenant_scope()`, and role-free `authz::require_migration_capability(..., MigrationCapability::MigrationRead, ctx.now_secs)` (`404` foreign tenant, `403` missing capability).
- Locates `plan` strictly within `tenant_id` (and optional `scope.resource_id`), returning `404 MIGRATION_NOT_FOUND` on absent or cross-tenant records.
- Supports cursor pagination (`page: { limit: 1..=100, cursor }`) over `migration.cohorts_for_plan(&plan.migration_id)` sorted by `(snapshot_ordinal, cohort_id)`, emitting exact 3-key items `{ cohort_id, state, operation_id }`.
- Computes exact `next_actions` per plan state (`Draft` -> `["ACTIVATE", "CANCEL"]`, `Running & !enforcement_authorized` -> `["PAUSE", "AUTHORIZE_ENFORCEMENT", "FINISH", "CANCEL"]`, `Running & enforcement_authorized` -> `["PAUSE", "FINISH", "CANCEL"]`, `Paused` -> `["RESUME", "CANCEL"]`, terminal -> `["NONE"]`).
- When `input.preview_for` is provided (`ACTIVATE` | `AUTHORIZE_ENFORCEMENT` | `RESUME`), validates transition eligibility (`409 PREVIEW_TRANSITION_NOT_ALLOWED` if disallowed), mints and stores a fresh `MigrationPreviewRecord` in `migration.previews` bound to `(plan.migration_id, plan.version, eligibility_watermark)`, and returns `MigrationOutcome::mutated(...)` so the token commits durably to PostgreSQL; without `preview_for`, returns `MigrationOutcome::read_only(...)` with `preview: null`.
- Emits the **exact 23 closed keys** required by Frozen D2 `docs/d2/v2/schemas/CR-06.migration.read.v1.schema.json` (`additionalProperties: false`), including integer `progress_watermark >= 1` and 64-hex `eligibility_watermark`.

### `handle_migration_projection` (`CR-06.migration.projection.v1`)
- Enforces `ensure_not_bootstrap(ctx)` and `MigrationCapability::MigrationRead`, strictly isolating all `resources`, `candidates`, `plans`, `active_plan`, and `cohort_items` to `tenant_id` (and rejecting cross-tenant `input.migration_id` with `404`).
- Returns complete UI workspace snapshot: `tenant_id`, `community_id`, `resources`, `candidates` (honestly displaying `VERIFIED_ELIGIBLE`, `EXCLUDED_OR_EXEMPT`, and `UNVERIFIED_UNKNOWN` with `eligible: false`), `plans` (newest first), `active_plan` (23-key read view), `cohort_items` (with live `operation_state` from `entry.operations` and honest `external_observation`), `coverage_summary` (`total_candidates`, `verified_count`, `excluded_count`, `unverified_count`, `coverage_state`), `permitted_actions`, and `metadata: { TELEGRAM_LIVE_GUI_NOT_RUN: true }`.

---

## 2. Unit Tests & Static Verification

- **`migration_read_emits_exact_23_d2_keys_paginates_and_mints_preview_token`:** verifies exact 23-key D2 result shape, 3-key cohort items, pagination (`limit=1`, `next_cursor="off:1"`), `UNKNOWN` cohort state preservation, `preview_for="ACTIVATE"` and `preview_for="AUTHORIZE_ENFORCEMENT"` token persistence with `mutated=true`, and `409` rejection of invalid `preview_for="RESUME"` on `DRAFT`.
- **`projection_excludes_foreign_tenant_and_shows_unverified_candidates_honestly`:** verifies `coverage_summary` (`4` verified / `1` excluded / `1` unverified), honest `UNVERIFIED_UNKNOWN` (`eligible: false`), strict exclusion of `proj-beta`, and `404` isolation on foreign caller and cross-tenant `migration_id`.
- **Static audit:** LF-only (`0` CR), `0` tabs, balanced delimiters, Rust 1.85.0 / edition 2024 clean (`0` let-chains, `0` `let gen`, `0` ambient `Utc::now()`/`Local::now()`), strictly 2 exclusive S4 files, zero subagents.

# DEV-33 Stream 8 (`s8`) Report — Combined Effective Permissions Evaluator (`effective.rs`)

- **Level:** `FUNCTIONAL_TEST` (`audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`)
- **Branch:** `s8-dev33`
- **Base Commit (Wave 1):** `d7907e19db888462a8de72dca371d0148e9fc084`
- **Exclusive Owned Files Modified/Created:**
  1. `crates/runtime/src/core_ops/moderation/effective.rs`
  2. `docs/development/DEV-33/stream-8/REPORT.md`

## Summary of Implementation

Implemented `FC-MOD-EFFECTIVE` in `crates/runtime/src/core_ops/moderation/effective.rs`, preserving both Wave 1 public signatures and removing `#![allow(dead_code, unused_variables)]`:

1. **`evaluate_effective_subject(entry, moderation, tenant_id, resource_id, subject_id, at_secs) -> EffectiveSubjectEvaluation`**
   - Starts with `send_messages = true`, `send_media = true`, `join = true`.
   - Scans `entry.restrictions.values()` matching `(tenant_id, resource_id, subject_id)` into deterministic `BTreeSet`s:
     - `RestrictionState::Lifted` -> added to `lifted_causes`.
     - `RestrictionState::InForce` with `expires_at_secs <= at_secs` -> added to `expired_causes` without removing other active sanctions.
     - Active non-expired `InForce` -> added to `active_causes`, `blocking_causes`, `active_restriction_ids`, and combined by logical AND on `(send_messages, send_media, join)`.
   - Evaluates the latest matching `ModerationState::external_facts` record (tie-broken deterministically by `(updated_at_secs, version, severity_rank, id)`):
     - `ExternalReadbackState::Confirmed` -> adds `"EXTERNAL_MANUAL_DENY"` to `blocking_causes` and `external_denies`, forcing `send_messages = false`, `send_media = false`, `join = false`.
     - `ExternalReadbackState::Unknown` -> sets `raise_rights_deferred = true` so rights are never auto-elevated on unknown Telegram readback.
   - Derives `effective_state` (`Restricted` if `!blocking_causes.is_empty()`, else `UnknownExternal` if `raise_rights_deferred`, else `Unrestricted`) and constructs a strictly ASCII English `explanation`.

2. **`handle_effective_read(authority, entry, moderation, ctx, req_val)` (`CR-08.moderation.effective.read.v1`)**
   - Rejects `BOOTSTRAP_RESTRICTED` (`403`), enforces strict `#[serde(deny_unknown_fields)]`, validates opaque IDs, `security_references`, tenant scope (`scope.require_tenant_scope()`), optional `at_utc` via `parse_rfc3339_utc_z`, role-free `ModerationCapability::ModerationRead` (`403` member, `404` foreign tenant), and `entry.resource_meta` tenant ownership (`404`).
   - Returns `ModerationOutcome::read_only` with the exact 14-field `EffectiveSubjectWire` payload from `API_SEAMS.md`.

3. **Inline Unit Tests Added (`effective::tests`):**
   - `lifting_onboarding_and_manual_keeps_spam_blocking_and_restricted`
   - `manual_expiry_places_manual_in_expired_causes_while_keeping_abuse_active`
   - `external_confirmed_blocks_without_internal_restrictions_and_unknown_defers_raising_rights`
   - `handle_effective_read_enforces_rbac_tenant_isolation_and_wire_schema`

## Verification

- Static verification in local Windows worktree (`cargo`/`rustc` not installed locally; full compilation and test execution run in Wave 3B / Linux CI):
  - Strictly owned files only (`effective.rs`, `stream-8/REPORT.md`).
  - LF-only (`0` CR), `0` tabs, `0` Cyrillic characters in `effective.rs`.
  - Rust 1.85.0 (edition 2024) checks: `0` let-chains, `0` `let gen` identifiers, `0` ambient clocks (`Utc::now()`/`Local::now()`/`SystemTime::now()`), `0` `#![allow(dead_code, unused_variables)]`, balanced delimiters, both required public exports present.

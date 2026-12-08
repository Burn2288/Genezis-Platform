# DEV-33 Stream 2 (S2) Report -- `FC-MOD-SIGNALS` (`signals.rs`)

- **Stream:** `s2` (`Genezis_Platform_Stream 2`, executed personally without subagents or extra AI sessions)
- **Active Level:** `FUNCTIONAL_TEST` (`production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`)
- **Branch:** `s2-dev33`
- **Base Commit (Wave 1 Merge):** `d7907e19db888462a8de72dca371d0148e9fc084` (tree `3540804dbe6865a45930cccd5b06f8bc0eaac188`)

## Exclusive Owned Files Modified / Added

1. `crates/runtime/src/core_ops/moderation/signals.rs` -- Full implementation of `handle_signals_read` (`CR-08.moderation.signals.read.v1`) and `handle_signal_record` (`CR-08.moderation.signal.record.v1`), preserving both exact Wave 1 signatures, plus inline `#[cfg(test)] mod tests`.
2. `docs/development/DEV-33/stream-2/REPORT.md` -- This stream delivery report.

Zero files outside `S2` exclusive ownership were created or modified.

## Implemented Behavior & Invariants

- **`handle_signals_read` (`CR-08.moderation.signals.read.v1`):**
  - Enforces `ensure_not_bootstrap(ctx)?`, non-empty `ctx.subject_id`, strict `#[serde(deny_unknown_fields)]` request parsing (`{ request_id, scope, input?: { resource_id?, subject_id?, kind? }, security_references? }`), `scope.require_tenant_scope()`, and opaque ID checks.
  - Authorizes via `authz::require_moderation_capability(authority, moderation, &tenant_id, ctx.subject_id, ModerationCapability::ModerationSignalsRead, ctx.now_secs)?` (`member` -> `403 FORBIDDEN`, foreign tenant -> `404 NOT_FOUND`).
  - Validates supplied `resource_id` against `entry.resource_meta` ownership (`404 NOT_FOUND` if missing or foreign); defaults to `res-alpha-1` for `proj-alpha` or first tenant resource.
  - Filters `moderation.signals` by `(tenant_id, resource_id, subject_id?, kind?)`, sorts deterministically by `id`, and serializes exact 14-key `ModerationSignalWire` objects (`signal_id`, `version`, `resource_id`, `subject_id`, `kind`, `provenance`, `evidence_basis`, `source_event_id`, `observed_at`, `watermark_at`, `telegram_is_bot`, `violation_proved`, `bot_proved`, `summary`).
- **`handle_signal_record` (`CR-08.moderation.signal.record.v1`):**
  - Enforces `ensure_not_bootstrap(ctx)?`, `request_id`, `idempotency_key`, `expected_version >= 1`, `scope.require_tenant_scope()`, `ModerationCapability::ModerationRestrict` (`403`/`404`), and resource ownership in `entry.resource_meta` (`404`).
  - Parses `observed_at` and `watermark_at` via `parse_rfc3339_utc_z`, validates non-empty `provenance`, `source_event_id`, and `summary` (`1..=2048` chars, no control chars or `<`/`>`).
  - Enforces `FC-MOD-SIGNALS` provenance/evidence guardrails:
    - Rejects prohibited weak bases (`NAME_SCRIPT_ONLY`, `LANGUAGE_ONLY`, `SILENCE_ONLY`, `MISSING_MEMBERSHIP_ROW`) paired with `CONFIRMED_VIOLATION`, `TELEGRAM_BOT_FLAG`, or `telegram_is_bot=true` with `400 INVALID_SIGNAL_EVIDENCE_BASIS`.
    - Rejects `TELEGRAM_BOT_FLAG` without `telegram_is_bot=true` and non-`TELEGRAM_BOT_FLAG` with `telegram_is_bot=true` with `400 INVALID_TELEGRAM_BOT_FLAG`.
    - Derives `telegram_is_bot`, `bot_proved`, and `violation_proved` strictly so `SUSPICION` and `UNKNOWN_OBSERVATION` never produce `violation_proved=true` or `bot_proved=true`.
  - Executes pre-CAS `check_idempotency` (clean `read_only` replay or `409 IDEMPOTENCY_CONFLICT`), then CAS `expected_version == moderation.version` (`409 VERSION_CONFLICT`), increments `moderation.version`, inserts `ModerationSignalRecord`, appends an ASCII English `ModerationAuditEntry`, stores idempotency + commit receipt, and returns `{ signal, version }` (`ModerationOutcome::mutated`).

## Inline Unit Tests Added (`crates/runtime/src/core_ops/moderation/signals.rs`)

1. `signals_read_returns_filtered_signals_and_enforces_tenant_and_capability_isolation` -- Verifies default read of 4 seeded signals sorted by `signal_id`, `(subject_id, kind)` filtering, `member` `403`, foreign `proj-beta` `404`, and cross-tenant `res-beta-1` probe `404`.
2. `signal_record_rejects_prohibited_proof_bases_and_invalid_bot_flag` -- Verifies all 4 prohibited bases (`NAME_SCRIPT_ONLY`, `LANGUAGE_ONLY`, `SILENCE_ONLY`, `MISSING_MEMBERSHIP_ROW`) fail with `400 INVALID_SIGNAL_EVIDENCE_BASIS` for both `CONFIRMED_VIOLATION` and `TELEGRAM_BOT_FLAG`, plus `400 INVALID_TELEGRAM_BOT_FLAG` mismatches, leaving `moderation.version == 1`.
3. `signal_record_allows_suspicion_with_silence_only_unproved_and_enforces_cas_idempotency_and_rbac` -- Verifies `SUSPICION` + `SILENCE_ONLY` succeeds with `violation_proved=false` and `bot_proved=false`, idempotent replay (`mutated=false`), `409 IDEMPOTENCY_CONFLICT`, stale CAS `409 VERSION_CONFLICT`, `member` `403`, and foreign tenant `404`.

## Verification Note

- Local Windows host has no `cargo` toolchain installed; full compilation and test execution run in Linux CI (`ubuntu-24.04`, `cargo +1.85.0 test --locked`).
- Local Python static audit PASS on both owned files: LF-only (`0` CR), `0` tabs, `100%` ASCII (`0` Cyrillic/non-ASCII bytes), balanced delimiters, zero ambient wall-clock calls, zero Rust 1.85 let-chains, zero Rust 2024 reserved `gen` identifiers, explicit turbofish on `serde_json::from_value`, and exact Wave 1 signatures preserved.

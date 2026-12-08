# DEV-35 Wave 2 Stream 5 Report (`FC-MOD-NEWCOMER-RAID` / `detectors/protection.rs`)

- **Stream:** `S5` (single operator, zero subagents / nested AI delegation)
- **Branch:** `s5-dev35`
- **Base Wave 1 SHA:** `0a146413c4b848194090399fa49ff2fcbb9348c8` (tree `520c97a842238935cbee817476000731c858d0d1`)
- **Governance Level:** `FUNCTIONAL_TEST` (`audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`)

## Exclusive Owned Files Modified / Created

1. `crates/runtime/src/core_ops/detectors/protection.rs`
2. `docs/development/DEV-35/stream-5/REPORT.md`

No other files were touched (zero changes to `detectors/{mod,model,authz,projection,spam_profanity,flood}.rs`, `rules/**`, `rule_editor/**`, `Cargo.*`, `vendor/**`, `docs/d2/v2/**`, or historical `DEV-01..34/**`).

## Implemented Contracts & Security Invariants

1. **`handle_protection_start` (`CR-18.protection.start.v1`):**
   - Preserves exact Wave 1 signature locked in `detectors/mod.rs`.
   - Enforces `ensure_not_bootstrap` (`403`), strict `#[serde(deny_unknown_fields)]`, tenant/resource scope alignment, and role-free `DetectorCapability::DetectorsProtectionManage` (`403` for mod/member/revoked, `404` for foreign tenant/resource).
   - Evaluates idempotency BEFORE Step-Up consumption and CAS (`mutated=false` on exact replay, `409 IDEMPOTENCY_CONFLICT` on payload drift).
   - Validates `duration_seconds` in `60..=3600` (`400 DURATION_OUT_OF_RANGE`), missing Step-Up proof (`403 STEP_UP_REQUIRED`), already-consumed proof replay (`409 STEP_UP_PROOF_ALREADY_CONSUMED`), CAS `expected_version == detectors.version` (`409 VERSION_CONFLICT`), and unexpired active mode (`409 ALREADY_ACTIVE`) BEFORE consuming single-use Step-Up proof via `consume_protection_step_up` (`consume_step_up_proof_shared`).
   - Auto-expires stale active modes when `activated_at_ms >= existing.expires_at_ms`, activates new `ProtectionModeRecord` (`state=ACTIVE`, `coverage=OBSERVED_ONLY`, `expires_at_ms = activated_at_ms + duration_seconds * 1000`, e.g. `12:00 + 900s => 12:15` exclusive), increments `generation` and `detectors.version`, appends to `protection_history`, and logs audit + commit receipt.

2. **`handle_protection_stop` (`CR-18.protection.stop.v1`):**
   - Preserves exact Wave 1 signature locked in `detectors/mod.rs`.
   - Enforces `DetectorsProtectionManage` + single-use Step-Up proof (`consume_protection_step_up`) with pre-consumption idempotency check.
   - Transitions `ACTIVE -> STOPPED` under CAS `expected_version == detectors.version`, recording `stopped_at_ms`, `stopped_by`, and monotonic generation fence in `protection_history`.
   - Returns `already_terminal = true` for modes already in `STOPPED` or `EXPIRED` state without bumping aggregate version.

3. **`handle_protection_observe_join` (`CR-18.protection.observe_join.v1`):**
   - Preserves exact Wave 1 signature locked in `detectors/mod.rs`.
   - Enforces `DetectorsEvaluate` (`owner`/`admin`/`mod` allowed; `member`/revoked `403`; foreign `404`) and idempotency.
   - Auto-expires active mode at `now_ms >= mode.expires_at_ms` (`ACTIVE -> EXPIRED`, returning `outcome="MODE_EXPIRED"`, `mode_state="EXPIRED"`, `review_created=false`).
   - Rejects unknown history (`!history_known || observed_join_at_ms.is_none()`) with `outcome="UNKNOWN_HISTORY"` and `review_created=false` (never claims unknown history is a newcomer or bot).
   - Deduplicates `NewcomerEpisodeRecord` per `(tenant_id, resource_id, subject_id)`: duplicate `provider_join_event_key` never extends `newcomer_until_ms = observed_join_at_ms + 86_400_000` and returns `outcome="DUPLICATE_JOIN_DEDUP"` with `review_created=false`.
   - Enforces per-minute (`100`) and per-mode (`1000`) quotas, flipping `coverage` to `LIMITED` (`outcome="QUOTA_LIMITED"`, `review_created=false`) when reached.
   - Within quota for younger episodes (`now_ms < newcomer_until_ms`), creates ONE `NEWCOMER_PROTECTION_REVIEW` item with `action_intent="REVIEW"` ONLY (never auto-ban/mute) and updates an independent `"PROTECTION"` rolling `86_400s` `SuppressionState` separate from `"FLOOD"`.

## Unit Tests & Local Verification

- Added 5 inline unit tests in `crates/runtime/src/core_ops/detectors/protection.rs`:
  1. `protection_1200_plus_900s_exact_1215_boundary_and_lifecycle_stop_terminal`
  2. `unknown_history_duplicate_join_dedup_and_non_newcomer_invariants`
  3. `quota_per_minute_and_per_mode_transition_coverage_to_limited`
  4. `step_up_missing_replay_idempotency_and_rbac_isolation`
  5. `independent_protection_rolling_24h_suppression_across_utc_midnight`
- Local Windows host lacks `cargo`; full Rust/Clippy/CI verification runs on Linux `ubuntu-24.04` CI.
- Local Python static audit PASS: LF-only (`0` CR), `0` tabs, trailing LF, `0` Cyrillic/non-ASCII, `0` Rust let-chains, `0` reserved `gen` identifiers, `0` ambient clock calls, balanced delimiters, exact Wave 1 handler signatures, zero unused imports, and exact model struct field verification.

## CI Fix (`E0502` Two-Phase Borrow in Unit Tests)

- Base SHA: `30d28b09c3c4aaedba2b0c78cd09dd70e0917e96` (after `dev35-functional-01` `unit-workspace-lib` failure `E0502_protection.rs_1743`).
- Hoisted `let expected_ver = detectors.version;` before all 10 unit test calls in `crates/runtime/src/core_ops/detectors/protection.rs` that previously passed `&mut detectors` and read `detectors.version` inside `&json!({ ... })` in the same call expression.
- Re-ran static AST/regex scan across the entire `protection.rs`: `0` `&mut var` + `var.*` conflicts remain, LF-only (`0` CR, `0` tabs, `0` non-ASCII), balanced delimiters.


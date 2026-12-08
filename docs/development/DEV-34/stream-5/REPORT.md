# DEV-34 Stream 5 Report (`FC-MOD-PUBLISH` + `FC-MOD-ROLLBACK` in `rule_editor/lifecycle.rs`)

- **Stream:** `s5` (Independent Engineering Stream -- zero subagents, zero nested AI delegation)
- **Stage / Level:** `FUNCTIONAL_TEST` (`audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`)
- **Branch:** `s5-dev34`
- **Base Commit:** `a0438e713504f411c0d4e24348b7d3cd6c0bb2cf` (tree `22c19ea3db8b9899f258c9a06970bd3382351fde`)
- **Normative References:** `docs/d2/v2/schemas/CR-09.rule.{publish,rollback,disable}.v1.schema.json`, `docs/development/DEV-34/API_SEAMS.md`

## 1. Exclusive Owned Files Delivered

1. `crates/runtime/src/core_ops/rule_editor/lifecycle.rs`
2. `docs/development/DEV-34/stream-5/REPORT.md`

No other files (`rule_editor/mod.rs`, `rule_editor/model.rs`, `rule_editor/authz.rs`, `crates/runtime/src/rules/**`, protected paths, `Cargo.*`, `docs/d2/v2/**`) were modified. All 3 Wave 1 public signatures (`handle_rule_publish`, `handle_rule_rollback`, `handle_rule_disable`) preserved verbatim.

## 2. Implemented Capabilities & Invariants

All 3 Step-Up lifecycle handlers share strict validation and ordering:
1. `ensure_not_bootstrap` -> strict `deny_unknown_fields` decode of `{ request_id, scope, input: { rule_id, rule_version (>=1) }, idempotency_key, expected_version (>=1), security_references? }` -> `scope.require_tenant_scope()?`.
2. Fail-closed role-free `authz::require_rule_capability` (`RulePublish` / `RuleRollback` / `RuleDisable`): `403` for read/preview-only Moderator and Member, `404` for foreign tenant `proj-beta`.
3. `check_idempotency` BEFORE Step-Up consumption & CAS so exact replay returns the cached receipt (`mutated = false`) without re-consuming Step-Up proof or mutating state; mismatched payload returns `409 IDEMPOTENCY_CONFLICT`.
4. Checks missing `proof_id` (`403 STEP_UP_REQUIRED`), rule lookup (`404 RULE_NOT_FOUND`), CAS `expected_version == rule.current_version` (`409 VERSION_CONFLICT`), and state preconditions BEFORE calling `consume_rule_step_up(..., require_target_match: false)` so invalid/stale calls never burn proofs while replayed proofs return `409 STEP_UP_PROOF_ALREADY_CONSUMED`.
5. Immutable monotonic forward version snapshots (`new_ver = current_version + 1 >= 2`, never overwriting prior versions):
   - **`handle_rule_publish` (`CR-09.rule.publish.v1`):** requires `rule_version == current_version` and `latest_state == Draft`; appends `Published` snapshot, sets `published_version = Some(new_ver)`, `current_version = new_ver`, `latest_state = Published`; returns `{ rule_id, version, state: "PUBLISHED", evaluation: "NOT_EVALUATED" }`.
   - **`handle_rule_rollback` (`CR-09.rule.rollback.v1`):** locates historical `Published` version strictly `< current_version` (`409 INVALID_ROLLBACK_TARGET` otherwise); clones its `spec_json` updating `spec_json["version"] = new_ver`, appends `Published` snapshot with `rolled_back_from_version = Some(input.rule_version)`, updates `current_version`/`published_version`/`latest_state`; returns `{ rule_id, version, state: "PUBLISHED", evaluation: "NOT_EVALUATED" }`.
   - **`handle_rule_disable` (`CR-09.rule.disable.v1`):** requires `rule_version == current_version` and `latest_state != Disabled`; appends `Disabled` snapshot with `spec_json["version"] = new_ver` and `spec_json["enabled"] = false`, updates `current_version`/`latest_state`; returns `{ rule_id, version, state: "DISABLED", evaluation: "NOT_EVALUATED" }`.
6. Records `push_audit_entry` (ASCII English), `record_commit_receipt`, and `store_idempotency`.

## 3. Unit Tests & Static Verification

4 comprehensive unit tests added in `crates/runtime/src/core_ops/rule_editor/lifecycle.rs` (`#[cfg(test)] mod tests`):
- `publish_v1_to_v2_then_rollback_after_v3_v4_creates_monotonic_v5_preserving_history`
- `step_up_missing_403_and_step_up_replay_409_and_idempotent_replay_without_burning_proof`
- `disable_creates_monotonic_disabled_version_and_rejects_double_disable`
- `rbac_moderator_403_foreign_404_and_cas_409_enforced`

Local host lacks `cargo`; full build and test execution run in isolated Linux (`ubuntu-24.04`) CI. Local static verification passed: LF-only (`0` CR), `0` tabs, trailing LF, `0` non-ASCII/Cyrillic bytes in `lifecycle.rs`, `0` Rust 1.88 let-chains, `0` `let gen`, `0` ambient clock calls, balanced delimiters, exact 3 public signatures & struct field alignment, and `0` unused imports.

# DEV-34 Stream 2 (S2) Report -- `FC-MOD-RULE` (`CR-09.rule.draft.save.v1` in `rule_editor/draft.rs`)

- **Stream:** `s2` (`Genezis_Platform_Stream 2`, executed personally without subagents or extra AI sessions)
- **Active Level:** `FUNCTIONAL_TEST` (`production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`)
- **Branch:** `s2-dev34`
- **Base Commit (Wave 1 Merge):** `a0438e713504f411c0d4e24348b7d3cd6c0bb2cf` (tree `22c19ea3db8b9899f258c9a06970bd3382351fde`)

## Exclusive Owned Files Modified / Added

1. `crates/runtime/src/core_ops/rule_editor/draft.rs` -- Full implementation of `handle_rule_draft_save` (`CR-09.rule.draft.save.v1`), preserving the exact Wave 1 5-argument signature, plus inline `#[cfg(test)] mod tests`.
2. `docs/development/DEV-34/stream-2/REPORT.md` -- This stream delivery report.

Zero files outside `S2` exclusive ownership were created or modified.

## Implemented Behavior & Invariants

- **Request Validation & Authz:**
  - Enforces `ensure_not_bootstrap(ctx)?`, non-empty `ctx.subject_id`, strict `#[serde(deny_unknown_fields)]` request parsing (`{ request_id, scope, input: { rule_id, rule_version, rule, write_mode }, idempotency_key, expected_version, security_references? }`), opaque ID checks, `expected_version >= 1`, `input.rule_version >= 1`, `write_mode` in `"CREATE" | "UPDATE"`, and `scope.require_tenant_scope()?`.
  - Authorizes via `authz::require_rule_capability(authority, rule_editor, &tenant_id, ctx.subject_id, RuleEditorCapability::RuleDraft, ctx.now_secs)?` (`404` foreign tenant, `403` moderator/member/revoked).
- **Pre-CAS Idempotency:**
  - Runs `check_idempotency` before CAS and mutation: exact replay returns the stored receipt (`mutated = false`); payload drift under a reused key fails with `409 IDEMPOTENCY_CONFLICT`.
- **Real D2 `RuleSpec` Syntax & Safe Regex Compilation:**
  - Validates `input.rule` via `crate::rules::syntax::parse_rule` (`limitsVersion == 2`, trigger/field compatibility, AST node/depth/action bounds) and `crate::rules::evaluator::validate_compilation(&validated, &mut Budget::new())` (bounded RE2 subset regex engine rejecting unsupported syntax such as `(abc` or `a{1,5}`), mapping any `SyntaxError`/`EvalError` to `400 INVALID_RULE_SPEC`.
  - Verifies `spec.tenant_id == tenant_id`, `spec.rule_id == input.rule_id`, optional `scope.resource_id == spec.resource_id` (`400 INVALID_RULE_SCOPE`), and `entry.resource_meta` tenant ownership (`404 RESOURCE_NOT_FOUND`).
- **Write Modes & Immutable Monotonic History:**
  - `CREATE`: enforces `expected_version == 1` (`409 VERSION_CONFLICT` otherwise), rejects existing `rule_id` (`409 RULE_ALREADY_EXISTS`), inserts `RuleRecord` (`current_version = 1`, `latest_state = Draft`, `published_version = None`) with `RuleVersionRecord` `v1` (`spec_json["version"] = 1`).
  - `UPDATE`: requires existing rule in `tenant_id` (`404 RULE_NOT_FOUND`), matching `resource_id`, and `expected_version == existing.current_version` (`409 VERSION_CONFLICT`); appends `new_ver = current_version + 1` as `DRAFT` (`spec_json["version"] = new_ver`) without mutating any prior snapshot or `published_version`.
- **Receipts, Audit & Closed Result:**
  - Appends ASCII English `RuleAuditEntry`, records `RuleCommitReceipt`, stores idempotency receipt, and returns the exact 4-key payload specified by `docs/development/DEV-34/API_SEAMS.md`: `{ rule_id, version, state: "DRAFT", evaluation: "NOT_EVALUATED" }`. (Note: Frozen D2 `CR-09.rule.draft.save.v1.schema.json` also lists `write_mode`; implemented strictly to the 4-key `API_SEAMS.md` + Wave 2 `#570` specification.)

## Inline Unit Tests Added (`crates/runtime/src/core_ops/rule_editor/draft.rs`)

1. `create_and_update_preserve_immutable_history_and_nested_all_regex_ast` -- Covers `CREATE` with nested `all` + safe `regex` AST, idempotent replay (`mutated = false`), `409 IDEMPOTENCY_CONFLICT`, duplicate `CREATE` (`409 RULE_ALREADY_EXISTS`), `UPDATE` (`v2 PUBLISHED` -> `v3 DRAFT` preserving `v1`/`v2` and `published_version = Some(2)`), and stale CAS `409 VERSION_CONFLICT`.
2. `rejects_invalid_or_unsupported_regex_and_enforces_rbac_and_tenant_isolation` -- Covers invalid/unsupported regex rejection (`(abc`, `a{1,5}` -> `400 INVALID_RULE_SPEC`), `moderator` `403 FORBIDDEN`, foreign tenant `404 NOT_FOUND`, and cross-tenant `res-beta-1` `404 RESOURCE_NOT_FOUND`.

## Verification Note

- Local Windows host has no `cargo` toolchain installed; full compilation and test execution run in Linux CI (`ubuntu-24.04`, `cargo +1.85.0 test --locked`).
- Local Python static audit PASS on both owned files: LF-only (`0` CR), `0` tabs, `100%` ASCII (`0` Cyrillic/non-ASCII bytes), balanced delimiters, zero ambient wall-clock calls, zero Rust 1.85 let-chains, zero Rust 2024 reserved `gen` identifiers, explicit turbofish on `serde_json::from_value`, and exact Wave 1 signature preserved.

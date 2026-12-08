# DEV-34 Stream 8 (`s8`) Report — Side-Effect-Free Rule Preview (`preview.rs`)

- **Level:** `FUNCTIONAL_TEST` (`audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`)
- **Branch:** `s8-dev34`
- **Base Commit (Wave 1):** `a0438e713504f411c0d4e24348b7d3cd6c0bb2cf`
- **Exclusive Owned Files Modified/Created:**
  1. `crates/runtime/src/core_ops/rule_editor/preview.rs`
  2. `docs/development/DEV-34/stream-8/REPORT.md`

## Summary of Implementation

Implemented `FC-MOD-PREVIEW` (`CR-09.rule.preview.v1`) in `crates/runtime/src/core_ops/rule_editor/preview.rs`, preserving the exact Wave 1 read-only public signature (`&RuleEditorState`) and removing `#![allow(dead_code, unused_variables)]`:

1. **Strict Validation, AuthZ & Side-Effect-Free Guarantee:**
   - Rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`), enforces `#[serde(deny_unknown_fields)]`, validates opaque IDs, `rule_version >= 1`, `sample_event_ids.len() <= 20`, `security_references`, and `scope.require_tenant_scope()?`.
   - Enforces role-free `RuleEditorCapability::RulePreview` via `authz::require_rule_capability` (`mod` permitted, `member` `403`, foreign tenant `404`).
   - Resolves `rule` matching `tenant_id` (and optional `scope.resource_id`) -> `404 RULE_NOT_FOUND`, and exact requested `rule_version` in `rule.versions` -> `404 RULE_VERSION_NOT_FOUND`.
   - Always returns `RuleEditorOutcome::read_only(wrap_ok(...))` (`mutated = false`) with exact Frozen D2 4 keys: `{ rule_id, version, state, evaluation }`, consuming zero durable quota and emitting zero side effects.

2. **Bounded RuleSpec Validation & Dry-Run AST Evaluation:**
   - Validates `ver_rec.spec_json` via `crate::rules::syntax::parse_rule` and `crate::rules::evaluator::validate_compilation(&validated, &mut Budget::new())` (returning `evaluation = "STOPPED"` on `EvalError::Budget`).
   - Returns `evaluation = "NOT_EVALUATED"` when `sample_event_ids` is empty, no matching `(tenant_id, rule.resource_id)` `RuleSampleEvent` exists, `!spec.enabled`, or `ver_rec.state == RuleLifecycleState::Disabled`.
   - Compiles and evaluates the complete `Predicate` AST (`Eq`, `Contains`, bounded RE2 `SafeRegex`, `In`, `Gt`, `Gte`, `Lt`, `Lte`, `All`, `Any`, `Not`) against `RuleSampleEvent` fields (`event.type`, `event.text`, `event.contentType`, `fact.kind`, `subject.isNewcomer`, `fact.notificationEligible`, `subject.isBot`, `fact.count`) under a shared `crate::rules::limits::Budget`, returning `"STOPPED"` on budget exhaustion, `"MATCH"` if any sample matches, or `"NO_MATCH"` otherwise.

3. **Inline Unit Tests Added (`preview::tests`):**
   - `preview_matches_promo_link_and_nested_all_regex_newcomer_with_zero_side_effects`
   - `preview_not_evaluated_for_empty_samples_or_disabled_rule_and_stopped_on_budget`
   - `preview_rbac_allows_mod_forbids_member_isolates_foreign_and_rejects_bootstrap`

## Verification

- Static verification in local Windows worktree (`cargo`/`rustc` not installed locally; full compilation and test execution run in Wave 3B / Linux CI):
  - Strictly owned files only (`preview.rs`, `stream-8/REPORT.md`); zero edits to `crates/runtime/src/rules/**`.
  - LF-only (`0` CR), `0` tabs, `0` Cyrillic characters in `preview.rs`.
  - Rust 1.85.0 (edition 2024) checks: `0` let-chains, `0` `let gen` identifiers, `0` ambient clocks (`Utc::now()`/`Local::now()`/`SystemTime::now()`), `0` `#![allow(dead_code, unused_variables)]`, balanced delimiters, exact public export `pub fn handle_rule_preview(` present.

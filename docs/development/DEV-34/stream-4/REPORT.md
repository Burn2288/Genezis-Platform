# DEV-34 Stream 4 (`s4`) Report — Rule List & Editor Projection (`CR-09.rule.list.v1` + `CR-09.rule.projection.v1`)

- **Branch:** `s4-dev34`
- **Base Commit:** `a0438e713504f411c0d4e24348b7d3cd6c0bb2cf` (`DEV-34 Wave 1`)
- **Exclusive Owned Files (2):**
  1. `crates/runtime/src/core_ops/rule_editor/projection.rs`
  2. `docs/development/DEV-34/stream-4/REPORT.md`

---

## 1. Implementation Summary (`crates/runtime/src/core_ops/rule_editor/projection.rs`)

Preserved both exact Wave 1 public signatures expected by `rule_editor/mod.rs`:
- `pub fn handle_rule_list(authority, rule_editor, ctx, req_val) -> Result<RuleEditorOutcome, RuleEditorError>`
- `pub fn handle_rule_projection(authority, mgmt, entry, rule_editor, ctx, req_val) -> Result<RuleEditorOutcome, RuleEditorError>`

### `handle_rule_list` (`CR-09.rule.list.v1`)
- Enforces `ensure_not_bootstrap(ctx)`, strict `#[serde(deny_unknown_fields)]` request parsing (`request_id`, `scope`, `input: { page: { limit?, cursor? } }`, optional `security_references`), `scope.require_tenant_scope()`, and role-free `authz::require_rule_capability(..., RuleEditorCapability::RuleRead, ctx.now_secs)`.
- Filters `rule_editor.rules` strictly by `tenant_id` (and optional `scope.resource_id`), orders deterministically by `rule_id`, clamps `limit` to `1..=100`, supports offset cursor (`off:<n>`), and emits the **exact 2 closed Frozen D2 keys** (`items`, `next_cursor`) with exact 3-key items `{ rule_id, version, state }`.

### `handle_rule_projection` (`CR-09.rule.projection.v1`)
- Enforces `ensure_not_bootstrap(ctx)`, strict `#[serde(deny_unknown_fields)]` parsing (`input?: { resource_id?, rule_id? }`), `RuleEditorCapability::RuleRead`, and fail-closed `404` checks on explicit unknown/foreign `resource_id` (`RESOURCE_NOT_FOUND`) or cross-tenant `rule_id` (`RULE_NOT_FOUND`).
- Collects tenant resources from `entry.resource_meta` (`{ resource_id, name, resource_type }`), filters `rules` (`RuleDetailWire` + `RuleVersionWire`), `sample_events`, and `audit_log` strictly to `(tenant_id, resource_id)`.
- Emits the exact `API_SEAMS.md` payload: `{ tenant_id, community_id, resource_id, state_version, resources, rules, sample_events, durable_quota_used, effects_emitted_count, audit_log, permitted_actions }` (`state_version` derived cleanly from `rule_editor.next_seq.max(1)` matching `RuleEditorState`).

---

## 2. Unit Tests & Static Verification

- **`rule_list_paginates_with_exact_2_d2_keys_and_enforces_rbac`:** verifies 2-key D2 list envelope, 3-key items, `limit=1` pagination & `off:1` cursor continuation, `403` member denial, and `404` foreign isolation.
- **`projection_returns_seeded_rules_samples_mod_read_only_and_isolates_foreign`:** verifies 2 seeded rules, 4 sample events, zero quota/effects counters, owner 6-cap `permitted_actions`, moderator read-only `["rule.read", "rule.preview"]`, `403` member denial, and `404` foreign tenant / foreign resource isolation.
- **Static audit:** LF-only (`0` CR), `0` tabs, `0` non-ASCII bytes in `projection.rs`, balanced delimiters, Rust 1.85.0 / edition 2024 clean (`0` let-chains, `0` `let gen`, `0` ambient `Utc::now()`/`Local::now()`), strictly 2 exclusive S4 files, zero subagents.

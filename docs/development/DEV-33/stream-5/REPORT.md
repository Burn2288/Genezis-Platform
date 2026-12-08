# DEV-33 Stream 5 Report (`FC-MOD-MANUAL`: External Fact Setter & Restriction Audit Hook)

- **Stream:** `s5` (Independent Engineering Stream — zero subagents, zero nested AI delegation)
- **Stage / Level:** `FUNCTIONAL_TEST` (`audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`)
- **Branch:** `s5-dev33`
- **Base Commit:** `d7907e19db888462a8de72dca371d0148e9fc084` (tree `3540804dbe6865a45930cccd5b06f8bc0eaac188`)
- **Normative References:** `docs/development/DEV-33/API_SEAMS.md`, `crates/runtime/src/core_ops/moderation/{mod.rs,model.rs,authz.rs,measures.rs}`

## 1. Exclusive Owned Files Delivered

1. `crates/runtime/src/core_ops/moderation/measures.rs`
2. `docs/development/DEV-33/stream-5/REPORT.md`

No other files (`moderation/mod.rs`, `moderation/model.rs`, `moderation/authz.rs`, `entry/flexible.rs`, `entry/model.rs`, protected paths, `Cargo.*`, `docs/d2/v2/**`) were modified. Both public signatures (`handle_external_fact_set` and `record_entry_restriction_audit`) preserved verbatim.

## 2. Implemented Capabilities & Invariants

1. **`record_entry_restriction_audit`**
   - Extracts `restriction_id`, `state`, and `operation_id` from `envelope["result"]`.
   - Enriches `tenant_id`, `resource_id`, `subject_id`, and `cause` from `entry.restrictions.get(restriction_id)`.
   - Appends a structured strictly ASCII English `ModerationAuditEntry` to `moderation.audit_log` atomically inside the same PostgreSQL UOW while leaving `entry/flexible.rs` completely untouched.

2. **`handle_external_fact_set` (`CR-08.moderation.external.set.v1`)**
   - Enforces `ensure_not_bootstrap(ctx)` and strict `#[serde(deny_unknown_fields)]` parsing of `{ request_id, scope, input: { resource_id, subject_id, readback_state, reason }, idempotency_key, expected_version, security_references? }`.
   - Validates opaque IDs, `expected_version >= 1`, bounded non-empty reason (`<= 2048` chars, no `<`/`>` or disallowed control chars), and strict `readback_state` in `{"CONFIRMED", "ABSENT", "UNKNOWN"}` (rejecting `"NONE"` or unknown values with `400 INVALID_EXTERNAL_READBACK_STATE`).
   - Enforces fail-closed role-free `authz::require_moderation_capability(..., ModerationCapability::ModerationRestrict, ctx.now_secs)?` (`403` without capability, `404` for foreign tenants) and verifies `entry.resource_meta` belongs to caller's `tenant_id` (`404 NOT_FOUND` otherwise).
   - Evaluates idempotency BEFORE CAS (`check_idempotency` -> read-only cached replay or `409 IDEMPOTENCY_CONFLICT`), then checks CAS against `moderation.version` (`409 MODERATION_VERSION_CONFLICT`).
   - Upserts `ExternalRestrictionFact` matching `(tenant_id, resource_id, subject_id)` (or inserts new `ext-mod-*`), increments `fact.version` and `moderation.version`, appends `ModerationAuditEntry` + `record_commit_receipt` + `store_idempotency`, and returns `{ fact: { id, version, tenant_id, resource_id, subject_id, readback_state, reason, updated_at }, version }`.

## 3. Unit Tests & Static Verification

5 unit tests added in `crates/runtime/src/core_ops/moderation/measures.rs` (`#[cfg(test)] mod tests`):
- `external_fact_upsert_transitions_confirmed_to_unknown_to_absent_and_records_audit`
- `external_fact_rejects_none_and_invalid_readback_states_and_bad_reasons`
- `external_fact_enforces_cas_409_and_idempotency_replay_vs_conflict`
- `external_fact_enforces_rbac_403_and_cross_tenant_404`
- `record_entry_restriction_audit_enriches_from_entry_and_records_ascii_entry`

Local host lacks `cargo`; full build and test execution run in isolated Linux (`ubuntu-24.04`) CI. Local static verification passed: LF-only (`0` CR), `0` tabs, trailing LF, `0` non-ASCII/Cyrillic bytes in `measures.rs`, `0` Rust 1.88 let-chains, `0` `let gen`, `0` ambient clock calls, balanced delimiters, exact public signatures & struct field alignment, and `0` unused imports.

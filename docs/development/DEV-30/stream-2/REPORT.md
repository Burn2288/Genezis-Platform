# DEV-30 Wave 2 — Stream 2 (`s2`) Report

- **Stream:** `s2` (`FC-ACCESS-QUEUE`)
- **Branch:** `s2-dev30` (based cleanly on DEV-30 Wave 1 commit `0abfd22f42300c0a530e6a27f254da91355a3567`, tree `466889fd69b14806235e31671d075ef13d259c6f`)
- **Governance Level:** `FUNCTIONAL_TEST` (`production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`)
- **Delegation Compliance:** Executed personally by `s2` using non-agent tools only (zero subagents, zero nested swarms).

## 1. Owned Files Modified / Created

Strictly limited to the 2 exclusive files assigned in `docs/development/DEV-30/OWNERSHIP.md` and Board `#429`:

1. `crates/runtime/src/core_ops/access_queue/queue.rs` (MODIFIED — full `FC-ACCESS-QUEUE` implementation and unit tests preserving all 4 exact `pub` function signatures)
2. `docs/development/DEV-30/stream-2/REPORT.md` (NEW — this report)

Zero out-of-scope files were modified (`access_queue/{model,mod,authz,decide,override_flow,entry_bridge,status_projection}.rs`, `browser_session.rs`, `Cargo.*`, `vendor/*`, `docs/d2/v2/*` untouched).

## 2. Implementation Summary (`access_queue/queue.rs`)

### `enqueue_from_onboarding_submission`
- Invoked atomically inside `browser_session.rs` right after `CR-05.source.submit.v1` commits and before `mfa_store::write_op`.
- Extracts `submission_id` from `submit_envelope["result"]["submission_id"]` (with fallback to `req_val["input"]["submission_id"]` and `onboarding.latest_submission_for_subject`), resolves `resource_id` via explicit scope, `community.primary_resource_id`, published `entry.policies` (preferring `Supergroup`), or community default (`res-alpha-1` for `comm-alpha`).
- Grants `AccessCapability::AccessSelf` to `subject_id` on `tenant_id` cleanly.
- Idempotently deduplicates active `PENDING` requests matching `(tenant_id, resource_id, subject_id, submission_id)`, returning the existing request ID without duplicating.
- Creates a linked `PENDING` v1 `AccessRequestRecord` (`kind: Join`, `submission_id`, `episode_id`, `entry_mode`, `guard_query_id`, `applicant_label`, `source_summary`) and appends an immutable `DecisionActionKind::AutoEnqueue` `DecisionHistoryEntry`.

### `handle_access_request` (`CR-06.access.request.v1`)
- Strictly validates Frozen D2 `CR-06.access.request.v1.schema.json` (`#[serde(deny_unknown_fields)]`, `kind: "JOIN" | "ADDITIONAL"`, `expected_version >= 1`, `idempotency_key`, optional `security_references`).
- Enforces `ensure_not_bootstrap(ctx)` and `authz::require_access_capability(..., AccessCapability::AccessSelf, ...)` (isolating foreign tenants with `404`).
- Runs pre-mutation `check_idempotency` / `store_idempotency`, validates `entry.resource_meta` ownership in `tenant_id` (`404 NOT_FOUND` otherwise), rejects duplicate active `PENDING` requests for `(tenant_id, resource_id, subject_id, kind)` with `409 INVALID_STATE`, creates `PENDING` v1 record + `ManualRequest` history + commit receipt + audit event, and returns exact `{ id, version: 1, state: "PENDING" }`.

### `handle_access_cancel` (`CR-06.access.cancel.v1`)
- Strictly validates Frozen D2 `CR-06.access.cancel.v1.schema.json` (`#[serde(deny_unknown_fields)]`).
- Enforces `AccessSelf`, pre-mutation idempotency, tenant/resource isolation (`404`), strict owner-only self-cancel (`rec.subject_id == ctx.subject_id`, else `403 ACCESS_CANCEL_OWNER_ONLY`), CAS `expected_version` (`409 VERSION_CONFLICT`), and `Pending` state guard (`409 INVALID_STATE`).
- Atomically transitions `Pending -> Cancelled`, increments `version` (`>= 2`), appends immutable `DecisionActionKind::Cancel` history, records receipt/audit/idempotency, and returns exact `{ id, version, state: "CANCELLED" }`.

### `handle_access_list` (`CR-06.access.list.v1`)
- Strictly validates Frozen D2 `CR-06.access.list.v1.schema.json` (`#[serde(deny_unknown_fields)]`, `page.limit` in `1..=100` defaulting to `25`, validated `idx:<offset>` cursor).
- Enforces `AccessRead` via `authz::require_access_capability` (`403` for applicant without `AccessRead`, `404` for foreign tenant).
- Filters by `tenant_id` (and optional `scope.resource_id`), sorts deterministically newest-first `(created_at_secs DESC, updated_at_secs DESC, id DESC)`, computes per-item `allowed_actions` via `authz::allowed_actions_for_request`, paginates cleanly with `next_cursor`, and returns exact `{ items: [{ request_id, resource_id, version, state, allowed_actions }], next_cursor }`.

### Unit Tests (`#[cfg(test)] mod tests`)
1. `enqueue_from_onboarding_submission_creates_linked_pending_request_and_deduplicates` — verifies linked `PENDING` v1 creation, `AutoEnqueue` history, `AccessSelf` grant, and idempotent deduplication.
2. `access_request_and_self_cancel_enforce_idempotency_cas_and_owner_only` — verifies foreign resource `404`, `JOIN` creation, idempotent replay, duplicate `PENDING` `409`, cross-subject cancel `403`, stale CAS `409`, and owner self-cancel `v2` `CANCELLED` + `Cancel` history.
3. `access_list_enforces_access_read_resource_filter_allowed_actions_and_pagination` — verifies applicant `403`, foreign tenant `404`, newest-first cursor pagination (`limit: 1` across 2 pages), `allowed_actions`, and empty-resource filtering.

## 3. Verification Summary

- Host environment lacks local `cargo`; full Rust 1.85.0 compilation and unit/functional tests run in Linux CI (`ubuntu-24.04`).
- Local Python static audit verified across both owned files:
  - LF-only (`0` CR bytes) and `0` tabs.
  - Balanced delimiters (`{}`, `[]`, `()`).
  - Zero Rust let-chains (`if let ... &&`), zero reserved `let gen` identifiers, zero ambient `Utc::now()` / `Local::now()`.
  - All 4 exact `pub` function signatures and all struct fields cross-checked against `access_queue/{model,mod,authz}.rs`, `entry/model.rs`, `onboarding/model.rs`, and `browser_session.rs`.

# DEV-28 Wave 2 — Stream 2 (`s2`) Report

- **Stream:** `s2` (`FC-ATTR-CAPTURE`, 9% weight)
- **Branch:** `s2-dev28` (based cleanly on DEV-28 Wave 1 commit `f869ebc085e8f7ebf899949ce88ede8c083466cf`, tree `5a2d1c4eeb5c036cba05f96f9880bcc623fe9048`)
- **Governance Level:** `FUNCTIONAL_TEST` (`production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`)
- **Delegation Compliance:** Executed personally by `s2` using non-agent tools only (zero subagents, zero nested swarms).

## 1. Owned Files Modified / Created

Strictly limited to the 2 exclusive files assigned in `docs/development/DEV-28/OWNERSHIP.md` and Board `#349`:

1. `crates/runtime/src/core_ops/onboarding/touch_history.rs` (MODIFIED — replaced Wave 1 stub with full implementation and unit tests preserving exact S1 `pub` function signatures)
2. `docs/development/DEV-28/stream-2/REPORT.md` (NEW — this report)

Zero out-of-scope files were modified (`model.rs`, `mod.rs`, `campaign_mapping.rs`, `reentry.rs`, `browser_session.rs`, `Cargo.*`, `vendor/*`, `docs/d2/v2/*` untouched).

## 2. Implementation Summary (`touch_history.rs`)

### `record_observed_route`
- Validates opaque identifiers (`tenant_id`, `community_id`, `subject_id`, `provider`, `binding_id`, `update_key`), `entry_generation >= 1`, positive UTC timestamps, optional `campaign_revision >= 1`, and rejects raw URL/token leaks (`http://`, `https://`, `tg://`, `t.me/`, bot token patterns) before touching `event_dedup_keys`.
- Enforces server-side deduplication via `dedup_key = "{provider}:{binding_id}:{update_key}"` inserted into `onboarding.event_dedup_keys`. Duplicate deliveries immediately return `Ok((false, None))` without creating a touch, advancing `onboarding.counter`, altering `accepted_at_secs`, bumping `entry_generation`, or inflating metrics denominators.
- Stores durable `AttributionTouchHistoryRecord` in `onboarding.touch_history` with deterministic `evidence_id = format!("ev-touch-{seq:06}")` from `onboarding.next_seq()`, separate `observed_at_secs` and `accepted_at_secs`, campaign fields, `observed_synthetic`, and truthfully normalized `provenance` strictly in `{"OBSERVED_CONTEXT", "SERVER_MATCHED", "SELF_REPORTED", "UNKNOWN"}`.

### `first_last_for_scope`
- Pure derived query over `onboarding.touch_history` filtered strictly by `(tenant_id, community_id, subject_id)`.
- Computes `first` via `min_by_key(|t| (t.accepted_at_secs, t.evidence_id.as_str()))` and `last` via `max_by_key(|t| (t.accepted_at_secs, t.evidence_id.as_str()))`.
- Never relies on browser/vector arrival order or bare `observed_at_secs`.

### `handle_testing_observed_route`
- Parses synthetic loopback payload for `POST /v2/testing/attribution-event` (`kind: "OBSERVED_ROUTE"`), enforces community/tenant isolation (`404 COMMUNITY_NOT_FOUND` on cross-tenant mismatch), and NEVER trusts client-supplied `campaign_id`, `campaign_revision`, or `observed_category_tag`.
- Resolves `(campaign_id, campaign_revision, observed_category_tag)` strictly server-side via `super::campaign_mapping::resolve_active_campaign(onboarding, &tenant_id, &community_id, invite)`, setting `provenance = "SERVER_MATCHED"` when mapped and `"OBSERVED_CONTEXT"` / `"UNKNOWN"` otherwise.
- Defaults omitted `entry_generation` via `super::reentry::current_entry_generation(...)` and omitted `accepted_at_secs` to `now_secs`.
- Returns canonical JSON summary `{ inserted, deduplicated, evidence_id, accepted_at, observed_at, campaign_id, campaign_revision, observed_synthetic }` preserving original `evidence_id` and `accepted_at` on duplicate deliveries.

### Unit Tests (`#[cfg(test)] mod tests`)
1. `record_observed_route_deduplicates_five_deliveries_to_single_touch` — verifies 5x delivery of the same `(provider, binding_id, update_key)` produces strictly 1 touch with unchanged `accepted_at_secs`, `evidence_id`, `counter`, and `entry_generations`.
2. `first_last_for_scope_uses_deterministic_accepted_at_and_evidence_id_tie_breaker` — verifies deterministic `(accepted_at_secs, evidence_id)` ordering under out-of-order arrivals, inverted `observed_at_secs`, equal `accepted_at_secs` tie-breaking, and cross-subject/cross-tenant isolation.
3. `provenance_and_url_leak_guards_separate_unknown_observed_and_server_matched` — verifies `UNKNOWN`, `OBSERVED_CONTEXT`, and `SERVER_MATCHED` provenance separation plus raw URL rejection without dedup ledger poisoning.
4. `testing_handler_ignores_client_campaign_override_and_deduplicates_replays` — verifies spoofed client `campaign_id`/`campaign_revision` are ignored in favor of server `resolve_active_campaign`, duplicate replays preserve original `evidence_id`/`accepted_at`, unknown routes record `UNKNOWN`, and cross-tenant communities fail closed (`404`).

## 3. Verification Summary

- Host environment lacks local `cargo`; full Rust 1.85.0 compilation and unit/functional tests run in Linux CI (`ubuntu-24.04`).
- Local Python static audit verified across both owned files:
  - LF-only (`0` CR bytes) and `0` tabs.
  - Balanced delimiters (`{}`, `[]`, `()`).
  - Zero Rust let-chains (`if let ... &&`), zero ambient `Utc::now()` / `Local::now()`.
  - Exact S1 `pub` function signatures preserved (`record_observed_route`, `first_last_for_scope`, `handle_testing_observed_route`).
  - All 17 `AttributionTouchHistoryRecord` struct fields and all imported symbols cross-checked against `model.rs`, `mod.rs`, `campaign_mapping.rs`, and `reentry.rs`.

# DEV-28 Stream 3 Report — Wave 2 Campaign Mapping Engine & Evidence Quality Classifier (`FC-ATTR-CAPTURE`)

## Scope & Ownership (Wave 2)
- **Stream:** `s3` (DEV-28 Wave 2 — Backend `campaign_mapping.rs`; Wave 3 Frontend Shell/i18n follows after Wave 2 merge)
- **Base commit:** `f869ebc085e8f7ebf899949ce88ede8c083466cf`
- **Branch:** `s3-dev28`
- **Exclusive files modified/created (2):**
  1. `crates/runtime/src/core_ops/onboarding/campaign_mapping.rs`
  2. `docs/development/DEV-28/stream-3/REPORT.md`
- **Protected & other-stream files:** 100% untouched (`model.rs`, `mod.rs`, `browser_session.rs`, `touch_history.rs`, `reentry.rs`, `source_correction.rs`, `analytics.rs`, `docs/d2/v2/**`, `Cargo.*`, `docs/development/DEV-01..27/**`).

## Implemented Deliverables (`crates/runtime/src/core_ops/onboarding/campaign_mapping.rs`)

All four Wave 1 `pub` function signatures defined by S1 are preserved verbatim:

1. **`publish_and_activate_mapping`**
   - Validates `tenant_id`, `community_id`, `mapping_id` (opaque IDs + scope isolation against `onboarding.communities` and prior `mapping_id` ownership).
   - Validates `routes` (`1..=1000`), unique `route_fingerprint` and `observed_invite`, and rejects raw URLs (`http://`, `https://`, `tg://`, `t.me/`, `://`, `?`) and bot token patterns (`^\d+:[A-Za-z0-9_-]{20,}$` or `*_test:` synthetic tokens).
   - Computes deterministic domain-separated SHA-256 `bundle_sha256` (`DEV28_CAMPAIGN_MAPPING_BUNDLE_V1\0`) over canonically sorted route rules.
   - Assigns monotonic `revision` (`max existing + 1`) and `config_version`.
   - Enforces **inert inactive rows**: when `effective_at_secs > now_secs` (or `activate == false`), stores `CampaignMappingRevisionRecord` with `active: false` without altering any existing active revision or `active_campaign_mapping_refs`.
   - On activation (`effective_at_secs <= now_secs`): marks prior active revisions for `(tenant_id, community_id)` as `active: false` while leaving historical `routes`, `bundle_sha256`, and all prior touches in `touch_history`/`attribution_touches` 100% immutable; updates `onboarding.active_campaign_mapping_refs` and bumps `onboarding.bump_analytics_watermark(now_secs, "CAMPAIGN_MAPPING_ACTIVATED")`.

2. **`resolve_active_campaign`**
   - Looks up `ActiveCampaignMappingRef` for `community_id` -> loads exact `(mapping_id, revision)` from `onboarding.campaign_mappings`.
   - Verifies `rec.tenant_id == tenant_id`, `rec.community_id == community_id`, `rec.active`, and `rec.bundle_sha256 == active_ref.bundle_sha256`.
   - Matches `observed_invite` against `rule.observed_invite` or `rule.route_fingerprint` and returns `Some((rule.campaign_id, rec.revision, rule.category_tag))`.

3. **`classify_evidence_quality`**
   - Returns strictly canonical `CR-05.source.read.v1` quality values (`"OBSERVED" | "SELF_REPORTED" | "CONFLICT" | "UNKNOWN"`):
     - Comparable pair (`observed_category_tag` present + `ChoiceKind::Known` + `self_report_category_tag` present): `"OBSERVED"` if tags match (case-insensitive), `"CONFLICT"` if they differ.
     - Non-comparable `ChoiceKind::Other` / `ChoiceKind::Unknown` with observed evidence: `"OBSERVED"` (never `"CONFLICT"`).
     - Observed invite or campaign without conflict: `"OBSERVED"`.
     - No observed route/campaign + `ChoiceKind::Known` or `ChoiceKind::Other`: `"SELF_REPORTED"`.
     - Otherwise (`ChoiceKind::Unknown` or `None` with no observed route/campaign): `"UNKNOWN"`.

4. **`handle_testing_campaign_mapping_publish`**
   - Deserializes loopback `/v2/testing/attribution-event` (`kind: "CAMPAIGN_MAPPING_PUBLISH"`) payload (`tenant_id`, `community_id`, `mapping_id`, `routes`, optional `effective_at_secs`, optional `activate`), delegates to the shared publish/activate engine, and returns the structured revision summary JSON.

### Unit Tests (`#[cfg(test)] mod tests`)
- `inactive_future_row_remains_strictly_inert_and_preserves_active_ref`
- `v2_activation_preserves_historical_revision_and_prior_touches_immutably`
- `duplicate_route_fingerprint_and_url_or_bot_token_leaks_are_rejected`
- `evidence_quality_classifies_observed_self_reported_conflict_and_unknown`
- `testing_endpoint_handles_inactive_flag_and_active_publish`

## Static Verification Summary
- Local host has Python 3 (no `cargo`/`rustc`; full Rust build & unit tests execute on CI).
- Verified statically via Python script:
  - LF-only (`0` CR) and `0` tabs on both files.
  - Balanced `{}`/`()`/`[]` delimiters in `campaign_mapping.rs`.
  - Rust 1.85.0 hygiene: zero `if let ... &&` let-chains, zero `Utc::now()`/`Local::now()`, zero `#![allow(dead_code, unused_variables)]` suppressions.
  - Exact `pub` signature parity with S1 Wave 1 stub and all referenced `model.rs` symbols verified.
  - Strict ownership check: `git diff --name-only f869ebc085e8f7ebf899949ce88ede8c083466cf` contains strictly the 2 S3 files.

# DEV-35 Stream 8 (`s8`) Report — Anti-Flood Sliding Window & Rolling 24h Suppression (`flood.rs`)

- **Level:** `FUNCTIONAL_TEST` (`audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`)
- **Branch:** `s8-dev35`
- **Base Commit (Wave 1):** `0a146413c4b848194090399fa49ff2fcbb9348c8`
- **Exclusive Owned Files Modified/Created:**
  1. `crates/runtime/src/core_ops/detectors/flood.rs`
  2. `docs/development/DEV-35/stream-8/REPORT.md`

## Summary of Implementation

Implemented `handle_flood_observe` (`CR-18.flood.observe.v1`, `FC-MOD-ANTI-FLOOD`, Frozen D2 `AF-RECEIVE-SLIDING-2`) in `crates/runtime/src/core_ops/detectors/flood.rs`, preserving the exact Wave 1 public signature locked in `detectors/mod.rs` and removing `#![allow(dead_code)]`:

1. **Privacy, Validation, AuthZ & Idempotency:**
   - Immediately hashes `message_text` via `sha256_message_text_hex` and NEVER stores raw `message_text` in `MessageDedupRecord`, `FloodWindowRecord`, `DetectorReviewItemRecord`, `DetectorAuditEntry`, or idempotency payload hashes.
   - Enforces strict `#[serde(deny_unknown_fields)]`, opaque ID validation, `expected_version >= 1`, `observed_at_ms >= 0`, `message_text <= MAX_DETECTOR_TEXT_LEN`, `scope.require_tenant_scope()`, and `authz::require_session_detector_capability(..., DetectorCapability::DetectorsEvaluate)` (`403` bootstrap/member, `404` foreign tenant).
   - Enforces pre-mutation idempotency (`check_idempotency`/`store_idempotency`).

2. **Sliding Window `(T - 10_000, T]`, Dedup, Edit Ignore, Monotonic Clock & Rolling 24h Suppression:**
   - `is_edit == true` returns `"EDIT_IGNORED"` without incrementing count or mutating the sliding window.
   - Deduplicates by `(tenant_id, resource_id, binding_epoch, provider_message_key)`: duplicate `provider_message_key` returns cached `MessageDedupRecord` fields with `dedup_hit = true`, `review_created = false`, and `0` increment.
   - Enforces monotonic clock on every new `provider_message_key`: `observed_at_ms < window.watermark_at_ms` returns `409 CLOCK_UNSAFE`.
   - Evicts items with `first_received_at_ms <= observed_at_ms - window_ms` (`t = 10_000` strictly excludes `t = 0`), enforces `max_items = 128` overflow pause (`WINDOW_OVERFLOW_PAUSED`), inserts distinct keys even when `message_text` is identical, and advances `watermark_at_ms`.
   - Crossing `5 -> 6` sets `threshold_active = true`, increments `episode_version`, emits `FLOOD_THRESHOLD_EXCEEDED`, creates ONE `DetectorReviewItemRecord` (`source_kind = "ANTI_FLOOD"`, `action_intent = "REVIEW"`, `review_created = true`), and updates rolling `86_400s` (`86_400_000ms`) UTC `SuppressionState(tenant_id, community_id, subject_id, "FLOOD")`: `notification_eligible = (last_accepted_at_ms.is_none() || observed_at_ms >= next_eligible_at_ms)` (`23:59Z -> 00:01Z` returns `notification_eligible = false`).
   - Continuing above threshold in the same episode (`m7` -> `7`) stays `FLOOD_THRESHOLD_EXCEEDED` in the same `episode_version` with `review_created = false`; falling back `<= 5` resets `threshold_active = false`.
   - Returns exact 14-field result payload per `API_SEAMS.md`.

3. **Inline Unit Tests Added (`flood::tests`):**
   - `flood_m1_to_m6_dedup_edit_identical_m7_and_no_raw_text_persisted`
   - `sliding_window_boundary_10000_excludes_0_and_3_at_9900_plus_3_at_10100_triggers`
   - `clock_unsafe_rejects_backward_timestamp_and_midnight_rolling_24h_suppresses_0001z`
   - `flood_enforces_rbac_and_max_items_overflow_pause`

## Verification

- Static verification in local Windows worktree (`cargo`/`rustc` not installed locally; full compilation and test execution run in Wave 3B / Linux CI):
  - Strictly owned files only (`flood.rs`, `stream-8/REPORT.md`).
  - LF-only (`0` CR), `0` tabs, `0` Cyrillic in `flood.rs`.
  - Rust 1.85.0 (edition 2024) checks: `0` let-chains, `0` `let gen` identifiers, `0` ambient clocks (`Utc::now()`/`Local::now()`/`SystemTime::now()`), `0` `#![allow(dead_code)]`, real lexer balanced delimiters `(0,0,0)`, exact public export `pub fn handle_flood_observe(` present.

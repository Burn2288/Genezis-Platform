# DEV-35 Stream 2 (S2) Report -- Anti-Spam & Localized Anti-Profanity (`detectors/spam_profanity.rs`)

- **Stream:** `s2` (`Genezis_Platform_Stream 2`, executed personally without subagents or extra AI sessions)
- **Active Level:** `FUNCTIONAL_TEST` (`production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`)
- **Branch:** `s2-dev35`
- **Base Commit (Wave 1 Merge):** `0a146413c4b848194090399fa49ff2fcbb9348c8` (tree `520c97a842238935cbee817476000731c858d0d1`)

## Exclusive Owned Files Modified / Added

1. `crates/runtime/src/core_ops/detectors/spam_profanity.rs` -- Full implementation of `handle_rule_evaluate` (`CR-18.rule.evaluate.v1`), `handle_policy_update` (`CR-18.detectors.policy.update.v1`), and `handle_review_decide` (`CR-18.detectors.review.decide.v1`), preserving all 3 exact Wave 1 signatures, plus inline `#[cfg(test)] mod tests`.
2. `docs/development/DEV-35/stream-2/REPORT.md` -- This stream delivery report.

Zero files outside `S2` exclusive ownership were created or modified.

## Implemented Behavior & Invariants

- **`handle_rule_evaluate` (`CR-18.rule.evaluate.v1`):**
  - Enforces strict `#[serde(deny_unknown_fields)]`, `DetectorsCapability::DetectorsEvaluate` via `authz::require_session_detector_capability` (`BOOTSTRAP_RESTRICTED -> 403`, `member -> 403`, foreign tenant -> `404`), and tenant resource ownership (`404 RESOURCE_NOT_FOUND`).
  - Supports pre-mutation idempotency by `idempotency_key` (`check_idempotency` / `store_idempotency`) AND deduplication by `event_id` across `(tenant_id, resource_id, policy_kind, policy_locale)` so retries never create duplicate `DetectorReviewItemRecord`s.
  - **`ANTI_SPAM` (`FC-MOD-ANTI-SPAM`):** Evaluates `subject_allowlist` -> `NO_MATCH` (`SUBJECT_ALLOWLIST`), then `text_exceptions` (e.g., `docs.genezis.example`) -> `NO_MATCH` (`TEXT_EXCEPTION`), then `denied_links` (e.g., `promo-spam.invalid`) -> `MATCH` emitting ONE `DetectorReviewItemRecord` (`action_intent = "REVIEW"`, never auto-ban).
  - **`ANTI_PROFANITY` (`FC-MOD-ANTI-PROFANITY`):** Evaluates raw prohibited tokens verbatim from the selected `policy_locale` (`RU` or `EN`) completely independent of UI `ctx.locale`; honors `context_exempt == true` and closed quotation context (`"..."` / guillemets when `policy.quoted_context_exempt == true`) -> `NO_MATCH` (`QUOTED_CONTEXT_EXEMPT`), and emits ONE `REVIEW` item on unquoted match.
- **`handle_policy_update` (`CR-18.detectors.policy.update.v1`):**
  - Enforces `DetectorCapability::DetectorsPolicyManage` (`403` for `mod`/`member`, `404` for foreign tenant/resource), pre-CAS idempotency, strict CAS `expected_version == detectors.version` (`409 VERSION_CONFLICT`), deduplicated insertion of allowlist subjects, text exceptions, denied links/prohibited tokens, and `quoted_context_exempt`, bumping policy & aggregate version and recording audit + commit receipt.
- **`handle_review_decide` (`CR-18.detectors.review.decide.v1`):**
  - Enforces `DetectorCapability::DetectorsReview`, plus `DetectorCapability::DetectorsPolicyManage` when `add_subject_exception == true` (`403` for `mod`), pre-CAS idempotency, strict CAS `expected_version == detectors.version` (`409 VERSION_CONFLICT`), transition `PENDING -> CONFIRMED | FALSE_POSITIVE` (`409 REVIEW_ITEM_ALREADY_DECIDED` if already decided), optional allowlist append to the resource's anti-spam policy, and audit + commit receipt logging.

## Inline Unit Tests Added (`crates/runtime/src/core_ops/detectors/spam_profanity.rs`)

1. `anti_spam_enforces_allowlist_text_exception_denied_link_dedup_and_review_decide` -- Verifies `SUBJECT_ALLOWLIST`, `TEXT_EXCEPTION`, denied link `MATCH` + single `REVIEW` item, both `idempotency_key` and `event_id` deduplication, `mod` blocked (`403`) on `add_subject_exception=true`, owner `FALSE_POSITIVE` + allowlist addition, and subsequent `NO_MATCH` (`SUBJECT_ALLOWLIST`).
2. `anti_profanity_isolates_ru_en_policy_tokens_from_ui_locale_and_honors_quoted_context` -- Verifies RU raw token matches RU policy under `en` UI locale, does not match EN policy, quoted RU token yields `NO_MATCH` (`QUOTED_CONTEXT_EXEMPT`), and EN token matches EN policy under `ru` UI locale.
3. `policy_update_enforces_cas_409_rbac_403_and_tenant_isolation_404` -- Verifies `mod` `403`, foreign tenant `404`, cross-tenant `res-beta-1` `404`, owner policy update (`version 1 -> 2`), and stale CAS `409 VERSION_CONFLICT`.

## Verification Note

- Local Windows host has no `cargo` toolchain installed; full compilation and test execution run in Linux CI (`ubuntu-24.04`, `cargo +1.85.0 test --locked`).
- Local Python static audit PASS on both owned files: LF-only (`0` CR), `0` tabs, `100%` ASCII (`0` non-ASCII bytes), balanced delimiters, zero ambient wall-clock calls, zero Rust 1.85 let-chains, zero Rust 2024 reserved `gen` identifiers, explicit turbofish on `serde_json::from_value`, and all 3 exact Wave 1 signatures preserved.

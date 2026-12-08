# DEV-35 Stream 4 (`s4`) Report — Detectors & Protection Projection (`CR-18.detectors.projection.v1`)

- **Branch:** `s4-dev35`
- **Base Commit:** `0a146413c4b848194090399fa49ff2fcbb9348c8` (`DEV-35 Wave 1`)
- **Exclusive Owned Files (2):**
  1. `crates/runtime/src/core_ops/detectors/projection.rs`
  2. `docs/development/DEV-35/stream-4/REPORT.md`

---

## 1. Implementation Summary (`crates/runtime/src/core_ops/detectors/projection.rs`)

Preserved the exact Wave 1 public signature locked in `detectors/mod.rs`:
- `pub fn handle_detectors_projection(authority, mgmt, entry, detectors, ctx, req_val) -> Result<DetectorsOutcome, DetectorsError>`

### Contract & Security Invariants (`CR-18.detectors.projection.v1`)
- **Read-Only Role-Free AuthZ:** Enforces `authz::require_session_detector_capability(..., DetectorCapability::DetectorsRead)` (`403 BOOTSTRAP_SESSION_RESTRICTED`, `403 MEMBERSHIP_REVOKED`, `403 CAPABILITY_REQUIRED` for members, `404 TENANT_NOT_VISIBLE` for foreign tenants/unjoined applicants) and never mutates `DetectorsState`.
- **Resource & Tenant Scoping:** Enumerates resources strictly within `tenant_id`, rejects explicit unknown/foreign `resource_id` with `404 RESOURCE_NOT_FOUND`, and scopes all policies, protection state/history, flood windows, suppression states, newcomer episodes, review items, and audit entries strictly to `(tenant_id, resource_id)` / `(tenant_id, community_id)`.
- **Complete `API_SEAMS.md` Payload:**
  - `policies`: all 5 policies (`anti_spam`, `anti_profanity_ru`, `anti_profanity_en`, `anti_flood`, `protection`) with raw RU/EN profanity tokens preserved verbatim without UI translation.
  - `protection_mode` & `protection_history`: computes read-only effective expiration (`effective_expired`) against explicit `input.now_ms` or latest recorded synthetic resource clock without mutating stored records.
  - `flood_windows`: strictly emits SHA-256 `message_text_hash` and `provider_message_key` — **zero raw message text**.
  - `suppression_states`: returns `FLOOD` and `PROTECTION` rolling 24h states cleanly separated by `notice_kind`.
  - `newcomer_episodes`, `review_items`, `audit_log`, `permitted_actions`, and explicit `non_claim_notice` (`NON_CLAIM_NOTICE_EN`).

---

## 2. Unit Tests & Static Verification

- **`owner_and_mod_projection_returns_all_5_policies_non_claim_and_distinct_caps`:** verifies all 5 seeded policies, `INACTIVE` default protection mode, `non_claim_notice`, zero `proj-beta` leakage, owner 5-cap vs moderator 3-cap `permitted_actions`.
- **`rbac_member_403_foreign_404_and_foreign_resource_404`:** verifies `403` member denial, `404` foreign tenant isolation, and `404 RESOURCE_NOT_FOUND` on cross-tenant `res-beta-1`.
- **`privacy_invariant_zero_raw_text_in_flood_projection_and_effective_mode_expiry`:** proves raw secret text is absent from serialized projection JSON (only SHA-256 `message_text_hash` present), separate `FLOOD` & `PROTECTION` suppression entries, and read-only effective `ACTIVE -> EXPIRED` at exact `expires_at_ms` boundary without mutating `DetectorsState`.
- **Static audit:** LF-only (`0` CR), `0` tabs, `0` non-ASCII bytes in `projection.rs`, balanced delimiters, Rust 1.85.0 / edition 2024 clean (`0` let-chains, `0` `let gen`, `0` ambient `Utc::now()`/`Local::now()`), strictly 2 exclusive S4 files, zero subagents.

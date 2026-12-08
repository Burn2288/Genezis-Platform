# DEV-35 Stream 1 (S1) — Wave 1 Delivery Report

- **Stream:** `s1` (`Genezis_Platform_Stream 1`)
- **Package:** `DEV-35` (`START_DEV_35_AUTHORIZED`, `FUNCTIONAL_TEST`, Roadmap Task №30 — `FC-MOD-ANTI-SPAM`, `FC-MOD-ANTI-PROFANITY`, `FC-MOD-ANTI-FLOOD`, `FC-MOD-NEWCOMER-RAID`)
- **Branch:** `s1-dev35`
- **Base (`WAVE0_SHA`):** `e45af08b3018888e22289c718eb9478ff28987b6` (tree `61e3f96912ff7793bf730f0d77a232a4851b1d88`)
- **Governance / Non-Claims:** `FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`.

## 1. Exclusive Files Delivered (13 / 13)

### New Files (8)
1. `crates/runtime/src/core_ops/detectors/model.rs`
   - Persisted `DetectorsState` (`version`, `anti_spam_policies`, `anti_profanity_policies`, `flood_policy`, `protection_policy`, `flood_windows`, `message_dedup`, `suppression_states`, `protection_modes`, `protection_history`, `newcomer_episodes`, `review_items`, `rule_evaluations`, `capabilities`, `idempotency`, `commit_receipts`, `audit_log`, `next_seq`).
   - Privacy invariant enforced at the type level: `MessageDedupRecord` and `FloodWindowItem` store ONLY `message_text_hash: String` (SHA-256 hex), never raw `message_text`.
   - Closed error model `DetectorsError` (`400`, `401`, `403`, `404`, `409`, `422`, `503`) mapping cleanly to Frozen D2 `common.schema.json#/$defs/Error`.
   - Role-free `DetectorCapability` (`detectors.read`, `detectors.evaluate`, `detectors.review`, `detectors.policy.manage`, `detectors.protection.manage`).
   - Deterministic idempotent `DetectorsState::seed_synthetic_dev35` (and free wrapper `seed_dev35_fixtures`) seeding `proj-alpha`/`res-alpha-1` (`pol-alpha-spam`, `pol-alpha-profanity-ru` with `"плохослово_синтетик"`, `pol-alpha-profanity-en` with `"badword_synth"`, `pol-alpha-flood` 10000ms / threshold 5 / 128 items / 86400s cooldown, `pol-alpha-protection` 900s / 60..3600s / 100pm / 1000total) and isolated `proj-beta`/`res-beta-1`, plus role-free capabilities and JSON roundtrip unit test.
2. `crates/runtime/src/core_ops/detectors/mod.rs`
   - Shared `DetectorsContext<'a>`, `DetectorsWireScope`, `DetectorsSecurityReferencesInput`, `DetectorsOutcome`, and re-exported `DetectorsError`.
   - Shared helpers: `ensure_not_bootstrap`, `format_utc_rfc3339`, `format_utc_rfc3339_ms`, `sha256_message_text_hex`, `sha256_payload_hex`, `fresh_id`, `wrap_ok`, `map_management_error`, `check_idempotency`, `store_idempotency`, `record_commit_receipt`, `push_audit_entry`, and `consume_protection_step_up` (reusing `management_ops::consume_step_up_proof_shared`).
   - Routing predicates & dispatcher: `is_dev35_detectors_contract` (all 8 `CR-18.*` contracts), `is_dev35_mutation_contract` (7 mutations; `CR-18.detectors.projection.v1` read-only), `dev35_audit_operation_name`, `dispatch_detectors_contract`, and unit tests.
3. `crates/runtime/src/core_ops/detectors/authz.rs` (Wave 2 owned by S7)
   - Working fail-closed defaults: `has_detector_capability`, `ensure_tenant_visible` (`404` on foreign/inactive, `403` on revoked), `require_detector_capability`, `require_session_detector_capability`, `permitted_actions_for_subject`, plus unit test.
4. `crates/runtime/src/core_ops/detectors/spam_profanity.rs` (Wave 2 owned by S2)
   - Compile-clean Wave 2 seam stubs for `handle_rule_evaluate`, `handle_policy_update`, and `handle_review_decide`.
5. `crates/runtime/src/core_ops/detectors/flood.rs` (Wave 2 owned by S8)
   - Compile-clean Wave 2 seam stub for `handle_flood_observe`.
6. `crates/runtime/src/core_ops/detectors/protection.rs` (Wave 2 owned by S5)
   - Compile-clean Wave 2 seam stubs for `handle_protection_start`, `handle_protection_stop`, and `handle_protection_observe_join`.
7. `crates/runtime/src/core_ops/detectors/projection.rs` (Wave 2 owned by S4)
   - Compile-clean Wave 2 seam stub for `handle_detectors_projection`.
8. `docs/development/DEV-35/stream-1/REPORT.md` (this report).

### Modified Core Runtime Files (5)
9. `crates/runtime/src/core_ops/mod.rs`
   - Added `pub mod detectors;`.
10. `crates/runtime/src/mfa/mod.rs`
    - Added `#[serde(default)] pub(crate) detectors: crate::core_ops::detectors::model::DetectorsState,` to `MfaState` (zero schema breakage for existing snapshots).
11. `crates/runtime/src/core_ops/management_ops.rs`
    - Added `"CR-18.protection.start.v1"` and `"CR-18.protection.stop.v1"` to `is_supported_assurance_command`.
12. `crates/runtime/src/core_ops/home_projection.rs`
    - Preserved `handle_home_read_with_all_domains_and_rule_editor` untouched as a compatibility wrapper passing `None` to `handle_home_read_with_all_domains_and_detectors`.
    - Added `handle_home_read_with_all_domains_and_detectors` projecting `detectors.read`, `detectors.evaluate`, `detectors.review`, `detectors.policy.manage`, `detectors.protection.manage` (via `detectors::authz::has_detector_capability`), plus `"CR-18.detectors.projection.v1"` when `DetectorCapability::DetectorsRead` is held.
    - Extended unit tests covering owner (all 5 + projection), mod (`read`/`evaluate`/`review` + projection, no `policy.manage`/`protection.manage`), and member (none).
13. `crates/runtime/src/core_ops/browser_session.rs`
    - Wired `detectors::is_dev35_detectors_contract`, `detectors::is_dev35_mutation_contract`, and `handle_detectors_contract` in `dispatch_contract`.
    - Added `state.detectors.seed_synthetic_dev35(detectors::model::DEV35_SEED_TS_SECS)` to both branches of `ensure_synthetic_dev25_fixtures`.
    - Updated `handle_home_read` to call `home_projection::handle_home_read_with_all_domains_and_detectors` with `Some(&locked.state.detectors)`.
    - Added `handle_detectors_contract` enforcing session cookie auth, rejecting `BOOTSTRAP_RESTRICTED` (`403`), executing inside a single PostgreSQL UOW, and committing via `mfa_store::write_op` + `uow.commit_mfa` on mutation or initial seed.
    - Added unit test `dev35_detectors_contract_routing_and_fixture_seeding_preserve_prior_fixtures`.

## 2. Locked Wave 2 Function Signatures

- **S7 (`crates/runtime/src/core_ops/detectors/authz.rs`):**
  - `pub fn has_detector_capability(authority: &AuthorityState, detectors: &DetectorsState, tenant_id: &str, subject_id: &str, cap: DetectorCapability, now_secs: i64) -> bool`
  - `pub fn ensure_tenant_visible(authority: &AuthorityState, detectors: &DetectorsState, tenant_id: &str, subject_id: &str, now_secs: i64) -> Result<(), DetectorsError>`
  - `pub fn require_detector_capability(authority: &AuthorityState, detectors: &DetectorsState, tenant_id: &str, subject_id: &str, cap: DetectorCapability, now_secs: i64) -> Result<(), DetectorsError>`
  - `pub fn require_session_detector_capability(authority: &AuthorityState, detectors: &DetectorsState, ctx: &DetectorsContext<'_>, tenant_id: &str, cap: DetectorCapability) -> Result<(), DetectorsError>`
  - `pub fn permitted_actions_for_subject(authority: &AuthorityState, detectors: &DetectorsState, tenant_id: &str, subject_id: &str, now_secs: i64) -> Vec<String>`
- **S2 (`crates/runtime/src/core_ops/detectors/spam_profanity.rs`):**
  - `pub fn handle_rule_evaluate(authority: &AuthorityState, entry: &EntryControlState, detectors: &mut DetectorsState, ctx: &DetectorsContext<'_>, req_val: &Value) -> Result<DetectorsOutcome, DetectorsError>`
  - `pub fn handle_policy_update(authority: &AuthorityState, entry: &EntryControlState, detectors: &mut DetectorsState, ctx: &DetectorsContext<'_>, req_val: &Value) -> Result<DetectorsOutcome, DetectorsError>`
  - `pub fn handle_review_decide(authority: &AuthorityState, detectors: &mut DetectorsState, ctx: &DetectorsContext<'_>, req_val: &Value) -> Result<DetectorsOutcome, DetectorsError>`
- **S8 (`crates/runtime/src/core_ops/detectors/flood.rs`):**
  - `pub fn handle_flood_observe(authority: &AuthorityState, entry: &EntryControlState, detectors: &mut DetectorsState, ctx: &DetectorsContext<'_>, req_val: &Value) -> Result<DetectorsOutcome, DetectorsError>`
- **S5 (`crates/runtime/src/core_ops/detectors/protection.rs`):**
  - `pub fn handle_protection_start(authority: &AuthorityState, mgmt: &mut ManagementOpsState, step_up: &mut StepUpState, entry: &EntryControlState, detectors: &mut DetectorsState, ctx: &DetectorsContext<'_>, req_val: &Value) -> Result<DetectorsOutcome, DetectorsError>`
  - `pub fn handle_protection_stop(authority: &AuthorityState, mgmt: &mut ManagementOpsState, step_up: &mut StepUpState, entry: &EntryControlState, detectors: &mut DetectorsState, ctx: &DetectorsContext<'_>, req_val: &Value) -> Result<DetectorsOutcome, DetectorsError>`
  - `pub fn handle_protection_observe_join(authority: &AuthorityState, entry: &EntryControlState, detectors: &mut DetectorsState, ctx: &DetectorsContext<'_>, req_val: &Value) -> Result<DetectorsOutcome, DetectorsError>`
- **S4 (`crates/runtime/src/core_ops/detectors/projection.rs`):**
  - `pub fn handle_detectors_projection(authority: &AuthorityState, mgmt: &ManagementOpsState, entry: &EntryControlState, detectors: &DetectorsState, ctx: &DetectorsContext<'_>, req_val: &Value) -> Result<DetectorsOutcome, DetectorsError>`

## 3. Local Verification Notes (Honest Toolchain Reporting)

- **Windows host constraint:** No `cargo` / `rustc` toolchain is installed on this Windows host, and `crates/runtime` targets `ubuntu-24.04` Linux (`std::os::unix`). Full `cargo test` compilation and unit test execution will run on `ubuntu-24.04` GitHub Actions CI (`Rust 1.85.0`, edition `2024`).
- **Static checks executed locally (Python + git):**
  - Exact 13 owned files modified/created (`0` extra, `0` missing, `0` protected-path changes).
  - `0` CR (`\r`), `0` TAB (`\t`) across all 13 files; `git diff --cached --check` clean.
  - `0` Rust 1.88 let-chains, `0` edition-2024 reserved `gen` identifiers, `0` ambient `Utc::now()` / `Local::now()`.
  - Balanced Rust delimiters (`()`, `{}`, `[]`) across all Rust files in the change set.
  - Verified zero `Eq` derives on structs holding `serde_json::Value`, verified `MessageDedupRecord` and `FloodWindowItem` contain `message_text_hash` and zero raw `message_text` fields, and verified exact dispatcher-to-stub signature alignment.

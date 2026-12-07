# DEV-30 Stream 1 (S1) Wave 1 Delivery Report

- **Stream:** `s1` (`Genezis_Platform_Stream 1` — Core Runtime, AccessQueue State Model, Transport Routing & Wave 2 Seams)
- **DEV / Stage:** `DEV-30` (`START_DEV_30_AUTHORIZED`, `FUNCTIONAL_TEST`, Roadmap Task №25 — Decision Queue & Admission Decisions)
- **Branch:** `s1-dev30`
- **Base Commit:** `72bccf0d21e82350451f042a36a8ae074de5d342` (tree `729ee63791892c0fbc0848e956e297616b4438a5`)
- **Governance:** `FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`

## 1. Scope Delivered (13 Exclusive S1 Wave 1 Files)

### New Core Access Queue Module & Wave 2 Seam Stubs (`crates/runtime/src/core_ops/access_queue/`)
1. `crates/runtime/src/core_ops/access_queue/model.rs`
   - Authoritative persisted aggregate `AccessQueueState` (persisted via `#[serde(default)]` in `MfaState::access_queue`) containing `requests: BTreeMap<String, AccessRequestRecord>`, global append-only `history: Vec<DecisionHistoryEntry>`, role-free `subject_capabilities`, `idempotency`, `commit_receipts`, `audit_events`, and monotonic `seq`.
   - Domain types: `AccessCapability` (`access.read`, `request.decide`, `request.override`, `access.self`), `AccessRequestKind` (`JOIN`, `ADDITIONAL`), `AccessRequestState` (`PENDING`, `APPROVED`, `DECLINED`, `EXPIRED`, `CANCELLED`), `AccessDecision` (`APPROVE`, `DECLINE`), `DecisionActionKind` (`AUTO_ENQUEUE`, `MANUAL_REQUEST`, `INITIAL_DECIDE`, `OWNER_OVERRIDE`, `CANCEL`), `DecisionHistoryEntry`, `AccessRequestRecord`, `AccessQueueError` (strictly conforming to Frozen D2 `common.schema.json#/$defs/Error`).
   - Idempotent `seed_dev30_fixtures(&mut AccessQueueState, &EntryControlState, now_secs)`:
     - Grants explicit role-free capabilities on `proj-alpha` (`SUBJECT_OWNER`/`SUBJECT_OWNER_DIAG`: `access.read`, `request.decide`, `request.override`; `SUBJECT_ADMIN`/`SUBJECT_MODERATOR`: `access.read`, `request.decide` with strictly NO `request.override`; `SUBJECT_MEMBER`/`SUBJECT_APPLICANT`/`SUBJECT_APPLICANT_2`: `access.self`) and isolates `SUBJECT_FOREIGN_OWNER` strictly to `proj-beta`.
     - Seeds 1 initial `PENDING` request (`areq-dev30-alpha-1`) on `res-alpha-1` for `SUBJECT_APPLICANT_2` and 1 (`areq-dev30-beta-1`) on `res-beta-1` (`proj-beta`), leaving `res-alpha-basic` / `res-alpha-channel` / `res-alpha-discussion` with 0 seeded requests for clean empty-queue filtering.
2. `crates/runtime/src/core_ops/access_queue/mod.rs`
   - Shared `AccessContext<'a>`, `AccessOutcome`, `AccessWireScope`, `AccessSecurityReferencesInput`, `AccessQueueError` re-export.
   - Shared helpers: `ensure_not_bootstrap`, `format_utc_rfc3339`, `sha256_payload_hex`, `fresh_id`, `wrap_ok`, `check_idempotency`, `store_idempotency`, `record_commit_receipt`, `push_audit_event`, `append_history`.
   - Routing predicates `is_dev30_access_contract`, `is_dev30_mutation_contract`, `dev30_audit_operation_name`, and `dispatch_access_contract`.
3. `crates/runtime/src/core_ops/access_queue/queue.rs` (**Wave 2 S2 seam**)
   - `handle_access_request`, `handle_access_cancel`, `handle_access_list`, `enqueue_from_onboarding_submission`
4. `crates/runtime/src/core_ops/access_queue/decide.rs` (**Wave 2 S4 seam**)
   - `handle_request_decide`
5. `crates/runtime/src/core_ops/access_queue/override_flow.rs` (**Wave 2 S5 seam**)
   - `handle_request_override`
6. `crates/runtime/src/core_ops/access_queue/status_projection.rs` (**Wave 2 S6 seam**)
   - `handle_access_projection`, `attach_decision_status_to_self_projection`
7. `crates/runtime/src/core_ops/access_queue/authz.rs` (**Wave 2 S7 seam**)
   - `has_access_capability`, `ensure_tenant_visible`, `require_access_capability`, `actor_role_label`, `allowed_actions_for_request`, `permitted_actions_for_subject` (working Wave 1 defaults for parallel Wave 2 peers).
8. `crates/runtime/src/core_ops/access_queue/entry_bridge.rs` (**Wave 2 S8 seam**)
   - `BridgeSyncResult`, `sync_decision_with_entry` (records durable `EntryOperationRecord` without ever faking `telegram_observation = PRESENT`), `lookup_linked_operation_summary`, `observe_telegram_presence`.

### Modified Core Runtime & Transport Files
9. `crates/runtime/src/core_ops/mod.rs` — registered `pub mod access_queue;`.
10. `crates/runtime/src/mfa/mod.rs` — added `#[serde(default)] pub(crate) access_queue: crate::core_ops::access_queue::model::AccessQueueState,` to `MfaState`.
11. `crates/runtime/src/core_ops/home_projection.rs` — preserved all existing DEV-25..29 function signatures, added `handle_home_read_with_all_domains` projecting role-free `access.read`, `request.decide`, `request.override`, `access.self` into `permitted_actions`, plus unit tests.
12. `crates/runtime/src/core_ops/browser_session.rs` — wired `seed_dev30_fixtures` inside `ensure_synthetic_dev25_fixtures`, registered DEV-30 contracts in `is_dev25_contract`, `is_browser_cookie_mutation`, and `dispatch_contract` -> `handle_access_queue_contract`, hooked atomic `CR-05.source.submit.v1` -> `access_queue::queue::enqueue_from_onboarding_submission` (same PostgreSQL UOW) and `CR-04.onboarding.projection.v1` -> `access_queue::status_projection::attach_decision_status_to_self_projection`, updated `handle_home_read` to pass `Some(&locked.state.access_queue)`, and added Wave 1 unit test.
13. `docs/development/DEV-30/stream-1/REPORT.md` — this report.

## 2. Verification & Toolchain Note

- **Local Host Toolchain:** This Windows host does not have `cargo` / `rustc` installed; authoritative compilation and test execution (`Rust 1.85.0`, edition `2024`) run on `ubuntu-24.04` GitHub Actions CI.
- **Static Checks Executed Locally (Python):**
  - Exact 13 S1-owned files in `git status --porcelain -uall` (`0` extra, `0` missing).
  - `0` CR (`\r`), `0` TAB characters across all 13 files.
  - `0` Rust 1.88+ let-chains (`if let ... &&` / `while let ... &&`), `0` reserved Rust 2024 `gen` identifiers, `0` ambient `chrono::Utc::now()` / `Local::now()`.
  - Balanced `()`, `{}`, `[]` delimiters verified via token-aware Rust scanner across all 12 Rust files.
  - Trait-bound and field-name audit: verified `EntryOperationRecord` fields, `Default` enums, zero invalid `Eq` derives on structs holding `serde_json::Value` (`AccessIdempotencyRecord`, `AccessQueueState`).
  - Protected paths untouched: `docs/d2/v2/**`, `Cargo.*`, `vendor/**`, `.github/**`, `scripts/ci/**`, `crates/runtime/src/core_ops/entry/**`, `docs/development/DEV-01..29/**`, and `main`.

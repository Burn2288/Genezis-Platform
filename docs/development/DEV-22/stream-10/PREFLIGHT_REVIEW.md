# DEV-22 Wave 4a Pre-CI Static Preflight Review (Stream 10)

- **Verdict:** `PREFLIGHT_OK`
- **Authoritative S22-0 Integration Commit:** `fd5ee46f633d199662dcaaa603d81ace5d3ae7b3`
- **Integration Tree:** `9802ff58f239d622959f87c3b200557ebdb7b7d5`
- **Review Branch:** `dev/dev-22-s10-preflight`
- **Scope:** Static pre-CI code, feature-gate, wire-contract, functional-test, and CI-runner review only (no Cargo builds, Docker, WSL, or GitHub Actions runs executed).

## Executive Summary

All 33 DEV-22 Rust/runner files added or modified since `354c3884` pass static preflight inspection with **0 blocking defects**. Default-feature Linux compilation, `dev07-isolated-harness` wiring, `Action` enum exhaustiveness, `PrivacyCommand` JSON wire shapes, all 10 criteria in `crates/runtime/tests/dev22_functional.rs`, and `docs/development/DEV-22/run_functional.py` CI schema alignment are consistent and ready for Linux CI dispatch.

## Checklist Verification

### (a) Default-Feature vs `dev07-isolated-harness` `#[cfg]` Gating
- **PASS.** `crates/runtime/src/lib.rs` gates `pub mod privacy;` with `#[cfg(target_os = "linux")]`.
- `crates/runtime/src/privacy/mod.rs` exposes the 9 domain modules (`register`, `model`, `store`, `authority`, `correction`, `export_build`, `export_delivery`, `quorum`, `restore`) unconditionally on Linux; all 9 use only unconditional workspace dependencies (`serde`, `serde_json`, `serde_json_canonicalizer`, `sha2`, `getrandom`, `chrono`) and unconditional crate items (`crate::authority::model::*`, `crate::authority::policy::{scope_contains, expiry_contains}`, `crate::command_dispatch::identity_session::SessionCurrentContext`, `crate::mfa::shared::MfaError`) with `allow(dead_code)` / `cfg_attr(..., allow(dead_code))`.
- `crates/runtime/src/privacy/{service,isolated,demo}.rs`, `crates/runtime/src/command_dispatch/privacy.rs`, `HandlerEntry::Privacy`, `ExecutionPorts::Privacy`, `PolicySpec::privacy()`, `privacy_registration()`, `dev22.fixture.privacy.execute.v1` limits/registry entries, all 8 forwarding `demo.rs` modules, `crates/runtime/examples/dev22_privacy.rs`, and `crates/runtime/tests/dev22_functional.rs` are uniformly gated with `#[cfg(all(feature = "dev07-isolated-harness", debug_assertions, target_os = "linux"))]`.
- `crates/runtime/src/mfa/mod.rs` adds `#[serde(default)] pub(crate) privacy: crate::privacy::model::PrivacyState` unconditionally to `MfaState`.

### (b) `Action` Enum Exhaustiveness & Workspace Boundary Integrity
- **PASS.** `crates/runtime/src/authority/model.rs` adds `Action::DataExport` (`"data.export"`) and `Action::SubmissionPrivacy` (`"submission.self_or_privacy_agent"`), updates `Action::ALL: [Self; 20]` and `Action::as_str`, and preserves `requires_step_up` / `requires_independent_approval` via `matches!`.
- Full repository scan across `crates/` and `apps/` confirms zero non-exhaustive `match` expressions on `Action`.
- `crates/runtime/src/project_team/authority_bridge.rs` grants `Action::DataExport` and `Action::SubmissionPrivacy` in `activate_first_owner`.
- Zero modifications to `Cargo.toml`, `Cargo.lock`, `vendor/*`, or frozen `docs/d2/v2/*`.
- Zero `unsafe` blocks and zero Rust 2024 reserved `gen` identifiers across all DEV-22 `.rs` files.

### (c) `command_dispatch` & `privacy::demo` Wiring
- **PASS.** `command_dispatch/policy.rs` routes `PolicySpec::privacy()` through `context.require_isolated_project_team()` for `SourceKind::Session` (admitting both `BootstrapRestricted`/`GLOBAL_OWNER` for slot 3 and `Standard`/`TENANT` for slots 0-2) while rejecting `SourceKind::OpSession` at `policy::admit` with `PolicyError::WrongRealm` -> `DispatchErrorCode::Forbidden`, `handler_calls == 0`, `execution_entered == false`.
- `command_dispatch/dispatcher.rs` lifts request and response wire limits for `dev22.fixture.privacy.execute.v1` to `65_536` bytes, matching `command_dispatch/privacy.rs:315` and `command_dispatch/execution.rs:2847-2848`.
- `command_dispatch/privacy.rs` visibility (`pub(super)` `refuse_policy`/`refuse_transaction`/`refuse_forbidden`, `pub(crate)` `op_case::session::authenticate_session`, `op_case::shared::resolve_op_mac_key`, `mfa::store::lock_op`) and `op_case::demo::DemoApp` helper forwarders (`privacy_call`, `op_session_handle`, `connect_pg`, `secret_resolver`) all match exact signatures.
- All 40 `PrivacyCommand` arms in `privacy/service.rs` match their target domain function signatures, parameter counts, return types, and `mutated` flags.

### (d) End-to-End Trace of `crates/runtime/tests/dev22_functional.rs` (Criteria 02-10)
- **PASS.** Line-by-line simulation of `journey()` confirms every request payload, serde tag (`#[serde(deny_unknown_fields)]`), version transition, clock override, watermark/quorum state, and assertion matches the implementation:
  - **Criterion 02 (Data Register):** 11 categories, exact retention windows (`7/14/30/30/>=37/90/90/90`), `CREDENTIAL`/`SECURITY_AUDIT` denials, and `PRIVACY_LEDGER` `max_restore_horizon_ts` floor (`+38d` blocked by `+45d` horizon, `+46d` expired).
  - **Criterion 03 (Scope & Authority):** `GLOBAL_OWNER` server-derived owner binding, extra `owner_subject_id` rejection via `deny_unknown_fields`, foreign tenant & cross-realm denials, `purge_tenant_subject` preserving slot 3 global profile, and `delete_global_profile` preserving slot 1 active project membership.
  - **Criterion 04 (Correction):** `correct_submission` v1->v2, stale version conflict denial, pre-quorum `read_submission` denial, 5-lane quorum confirmation (`upsert_ext_watermark` updates in place so no stale `Pending` entry lingers in `ext.watermarks`), and redacted post-quorum readback.
  - **Criterion 05 (Export Job):** `ADMIN` without `Action::DataExport`, outsider, foreign tenant, and real `Dispatcher` OP-session (`privacy_op_export_attempt`, `handler_calls == 0`, `execution_entered == false`) denials; authorized `export_request` (`state == "QUEUED"`, `version == 1`) and `export_materialize` (`state == "READY"`, `version == 2`, 64-hex SHA-256).
  - **Criterion 06 (Export Delivery):** `export_read` returns `download_receipt_id: null` before issuance; `export_download_issue` preserves `ExportJob.version == 2` and returns `redeem_path: "/v2/exports/download"`; `privacy_download_at` verifies ZIP magic, headers, SHA-256, in-range records only, and redaction of credentials/custody notes/security audits; replay, TTL expiry (`+400s > +330s`), and revocation denials; safe audit readback for all 5 lifecycle events.
  - **Criterion 07 (Deletion & Consumer Work):** Immediate read denial and fresh-export exclusion on `DELETION_PENDING`, incomplete status after 4 cleanup consumers (`missing_lanes == ["RESTORE"]`), continued read denial.
  - **Criterion 08 (5-Lane Quorum):** Duplicate `SOURCE` ACK cannot satisfy quorum; wrong-scope, wrong-digest, and wrong-generation ACKs fail closed; 5th `RESTORE` lane confirms both `TENANT` and separate `GLOBAL_OWNER` watermarks.
  - **Criterion 09 (Restore Barrier):** Missing external control causes `restore_snapshot` to fail closed with `dispatch_error == "TemporarilyUnavailable"`; restored snapshot enters `RESTORE_LOCKED` (`ready_acknowledged == false`, `restore_generation >= 2`, `unknown_effect_ids_preserved >= 1`); reads, old-gen reopen, and 4-lane new-gen reopen fail closed; 5-lane new-gen quorum reopens into `NORMAL` with `sub_live` intact, `sub_del_after` non-resurrected, slot 2 externally revoked session still denied, and tombstones + `eff-unknown-1` preserved.
  - **Criterion 10 (Regressions & Leak Scan):** DEV-20 support tickets paginate `messages` with `limit: 1` (2 PUBLIC messages, `STAFF_ONLY` excluded) and `history` with `limit: 5` (matching `support_tickets/service.rs` `page(limit, 1)` / `page(limit, 5)`); DEV-21 `OP_CASE` `open_case` -> `request_jit` -> `decide_jit` -> `diagnostics_read` asserts non-empty `page.rows` with zero sensitive ticket/staff/credential leakage; PG TLS `VerifyFull` audit readback and wire byte scan confirm zero DB credential or MAC key leakage.

### (e) `docs/development/DEV-22/run_functional.py` vs `scripts/ci/run_functional_ci.py`
- **PASS.** Python 3 `ast.parse` succeeds with zero syntax errors.
- `RESULT_SUMMARY.json` emits strictly keys inside `SUMMARY_ALLOWED_KEYS` (all 8 `SUMMARY_REQUIRED_KEYS` present, `steps` omitted, `production_ready: False`, `achieved_level: 'NONE'`, `GUI_NOT_RUN: True`, `criteria: {'1': 'PASS', ..., '10': 'PASS'}`).
- `build_exit` requires exit 0 from all three cargo steps (`default-check`, `example-build`, `build`).
- Probe container provisions `/private/dev22` (`0700`, `10001:10001`) and passes `-e DEV22_PRIVATE_STORAGE_DIR=/private/dev22`, matching `dev22_functional.rs:561`.
- Checks `test result: ok. 1 passed; 0 failed; 0 ignored;` and all markers `DEV22_CRITERION_02=PASS` through `DEV22_CRITERION_10=PASS`, with fail-closed secret scanning over `stdout`/`stderr` (and `dev22_functional.rs` never prints `DEV22_CREDENTIAL_SECRET` or any private marker).

### (f) Non-Blocking Observations (No Fix Required for CI)
1. `docs/development/DEV-22/stream-8/INTERFACE.md` lines 166, 168, 172, and 174 contain minor documentation drift relative to actual JSON field names returned by `correction.rs` and `export_build.rs` (e.g., `export_request` returns `"state": "QUEUED"` rather than `"REQUESTED"`, `purge_tenant_subject` returns `purged`/`purged_submission_ids` rather than `purged_submission_count`, `export_materialize` returns `artifact_expires_at` rather than `expires_at`). `crates/runtime/tests/dev22_functional.rs` already matches the actual Rust implementation everywhere.
2. `crates/runtime/src/privacy/demo.rs:186` reads `DEV22_PRIVACY_STORAGE_ROOT` in `from_environment()`, whereas `store.rs:204`, `dev22_functional.rs:561`, and `run_functional.py:253` use `DEV22_PRIVATE_STORAGE_DIR`. This is non-blocking because `dev22_functional.rs` calls `DemoApp::from_environment_with_root(...)` directly with `DEV22_PRIVATE_STORAGE_DIR`, and `dev22_privacy` falls back cleanly to a unique temp directory.

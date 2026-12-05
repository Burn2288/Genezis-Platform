# DEV-21 Wave 4 — Pre-CI Static Preflight Review (`s10`)

- **Reviewed baseline (`S21`):** commit `89b070feb9717f3ea695a703ab1c75f48053f7d7` (branch `dev/dev-21-s10-preflight`, derived from `origin/dev/dev-21-op-case-diagnostics`)
- **Verdict:** **`DEFECTS_FOUND`** (2 guaranteed runtime defects in `crates/runtime/tests/dev21_functional.rs` Criterion 10; 0 compile/type/cfg/visibility/dispatcher/CI-wrapper defects found in product, dispatch, example, or runner files)

---

## 1. Defects Found (Must Fix Before CI Launch)

### Defect 1 — `support` `messages` query violates `page(limit, 1)` bound and assumes 2 items on one page
- **File:** `crates/runtime/tests/dev21_functional.rs` (lines 1537–1559, function `journey`, Criterion 10)
- **Conflicting server contract:** `crates/runtime/src/support_tickets/service.rs` (lines 208–214, `Command::Messages` -> `page(limit, 1)?`)
- **Root cause:** `dev21_functional.rs` calls `support(&a, 0, json!({"kind": "messages", "ticket_id": ticket_a_id, "view": "OWN", "after_version": 0, "limit": 10}), &mut o)` and asserts `msg_items.len() == 2` on a single page. Because `support_tickets::service::apply` strictly enforces `limit in 1..=1` for `Command::Messages`, `limit: 10` deterministically returns `MfaError::InvalidInput` -> `status: "DENIED"` -> test panic (`actual route refused: support messages`). Even after changing `limit` to `1`, a single call returns at most 1 item, so `assert_eq!(msg_items.len(), 2)` will also fail without pagination.
- **Concrete fix (`s9`):** Paginate `messages` with `"limit": 1` in a bounded loop advancing `after_version` via `result["messages"]["next"]` until `next.is_null()` (matching the `pages(...)` helper in `crates/runtime/tests/dev20_functional.rs:292-321`), then assert `all_msgs.len() == 2`, all items have `visibility == "PUBLIC"`, and none has `body == SENSITIVE_STAFF_NOTE`.

### Defect 2 — `support` `history` query violates `page(limit, 5)` bound
- **File:** `crates/runtime/tests/dev21_functional.rs` (lines 1561–1579, function `journey`, Criterion 10)
- **Conflicting server contract:** `crates/runtime/src/support_tickets/service.rs` (lines 230–236, `Command::History` -> `page(limit, 5)?`)
- **Root cause:** `dev21_functional.rs` calls `support(&a, 0, json!({"kind": "history", "ticket_id": ticket_a_id, "view": "OWN", "after_version": 0, "limit": 10}), &mut o)`. Because `support_tickets::service::apply` strictly enforces `limit in 1..=5` for `Command::History`, `limit: 10` deterministically returns `MfaError::InvalidInput` -> `status: "DENIED"` -> test panic (`actual route refused: support history`).
- **Concrete fix (`s9`):** Change `"limit": 10` to `"limit": 5` (or reuse the `limit: 1` pagination helper used for `messages`).

---

## 2. Static Cross-File Review Matrix (Areas Verified Clean)

| Check Area | Files Reviewed | Status | Notes |
|---|---|---|---|
| **a) Imports, types, visibility, borrows, match exhaustiveness, Rust 1.85 / ed. 2024** | `crates/runtime/src/lib.rs`, `mfa/{mod,store}.rs`, `op_case/{mod,model,store,identity,session,jit,policy,diagnostics,redact,shared,service,isolated,demo}.rs`, `command_dispatch/{mod,op_case,policy,registry,execution,dispatcher}.rs`, `examples/dev21_op_case.rs`, `tests/dev21_functional.rs` | **PASS** | All cross-module field accesses (`support_tickets`, `effect_outbox`, `event_inbox`, `rules`, `rule_automation`, `identity`, `mfa`, `secret_resolver`) match exact struct/enum definitions and `pub`/`pub(crate)` visibility. No edition-2024 `gen` identifier or `unsafe` usage; all `Cargo.toml` deps (`hmac`, `sha2`, `getrandom`, `base64`, `serde_json_canonicalizer`, `tokio` `rt-multi-thread`/`macros`/`time`) present. |
| **b) `#[cfg(target_os = "linux")]` default-feature vs `dev07-isolated-harness` gating** | `lib.rs`, `mfa/{mod,store}.rs`, `op_case/mod.rs`, `command_dispatch/{mod,policy,registry,execution,dispatcher}.rs`, `examples/dev21_op_case.rs`, `tests/dev21_functional.rs` | **PASS** | Unconditional `op_case::{model,store,identity,session,jit,policy,diagnostics,redact}` import only unconditional crate types/deps; `#[allow(dead_code)]` / `cfg_attr` prevent default-profile dead-code issues. `command_dispatch/{policy,registry,execution,dispatcher}` match arms and `SourceKind`/`TrustedScope`/`HandlerEntry`/`ExecutionPorts` variants are symmetrically gated and exhaustive in both profiles. |
| **c) JSON request/response wire parity** | `dev21_functional.rs`, `op_case/{demo,service,jit,policy,diagnostics,redact,model}.rs`, `examples/dev21_op_case.rs` | **PASS (OP lanes)** / **FAIL (DEV-20 support limits)** | All OP JSON commands (`seed_trust`, `login_begin`, `login_complete`, `session_read`, `session_revoke`, `step_up_begin`, `step_up_complete`, `open_case`, `request_jit`, `decide_jit`, `revoke_jit`, `jit_status`, `diagnostics_read`, `history_read`), `op_slot` stripping in `DemoApp::op_auth`, `OpDiagnosticRow` 10-field closed schema, and `DiagnosticsPage` redaction/cursor checks match exactly. Only the 2 DEV-20 `support` `limit: 10` calls in `dev21_functional.rs` fail (Defects 1–2 above). |
| **d) Registry / Execution / Dispatcher allowlists & `PolicySource` realm enforcement** | `command_dispatch/{registry,execution,policy,dispatcher,op_case}.rs` | **PASS** | All three OP commands (`dev21.fixture.op.auth.v1`, `dev21.fixture.op.case.v1`, `dev21.fixture.op.case.read.v1`) match across `validate_identity`, `CommandDescriptor::validate`, `PolicySpec::{op_auth,op_case,op_case_read}`, `HandlerEntry::{OpAuth,OpCase,OpCaseRead}`, `Dispatcher::{prepare,run_prepared}` 64 KiB body/output limits, and `scope_id` (`dev21.op.auth` / `dev21.op.case`). `SourceKind::Session` explicitly returns `PolicyError::WrongRealm` -> `DispatchErrorCode::Forbidden` (`handler_calls == 0`, `execution_entered == false`) on `PolicyRealm::OpAuth | PolicyRealm::OpCase`. |
| **e) Runner & CI wrapper compatibility** | `docs/development/DEV-21/run_functional.py`, `scripts/ci/run_functional_ci.py`, `.github/workflows/functional-test-ci.yml` | **PASS** | Both Python scripts pass AST parsing. CLI flags (`--repo`, `--output`, `--schema`, `--run-once`), `RESULT_SUMMARY.json` 12-key allowlist (no `steps`, 8 required keys, `criteria: {"1".."10": "PASS"}`, `build_exit`/`test_exit` strict ints, `production_ready: false`, `achieved_level: "NONE"`), `DEV21_CRITERION_02..10=PASS` markers, `test result: ok. 1 passed; 0 failed; 0 ignored;` regex, and stdout secret scanning align cleanly. |

---

## 3. Non-Blocking Observation
- In `crates/runtime/tests/dev21_functional.rs:1358-1429` (Criterion 9b), the short-lived grant requests `requested_duration_seconds: 2` and runs `diagnostics_read` immediately before `tokio::time::sleep(3s)`. Because DB `clock_timestamp()` is truncated to integer seconds, `now + 2` always provides `> 1.0s` before `now >= expires_at` for a single local loopback read, and `3s` sleep guarantees expiration afterward. No change required unless CI shows >1s jitter on a single PG query.

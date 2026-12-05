# DEV-21 Engineering Handoff — OP_CASE & Scoped Diagnostics (`FUNCTIONAL_TEST`)

- **Status:** `READY_FOR_DEV_21_AUDIT`
- **Engineering progress:** `100`
- **Swarm:** `GENEZIS-Platform ROOT + S1-S10` (ROOT + strictly 10 independent streams `s1`–`s10`, all `waiting`/`IDLE`, zero subagents or nested swarms)
- **Audit / Readiness flags:**
  - `audit_2`: `NOT_REQUIRED_FOR_FUNCTIONAL_TEST` (independent Chief Auditor review remains separate; engineering completion does not grant independent `PASS`)
  - `production_ready`: `false`
  - `achieved_level`: `NONE`
  - `GUI_NOT_RUN`: `true`
  - **Next planned merge milestone:** `DEV-24` (`main` untouched)
  - **Next task gating:** `DEV-22` is NOT started automatically and awaits Chief Auditor acceptance + owner authorization.

---

## 1. Provenance & Exact Commit Distinction

- **Repository:** `https://github.com/Burn2288/Genezis-Platform`
- **Working branch:** `dev/dev-21-op-case-diagnostics`
- **Accumulated base branch:** `handover/antigravity-base-post-ci` (`413e9d494d5af3e4b5391661d7f57507784010db`, tree `15e0ef59b763462c5c3aa40bdec2c1d1ff619c8a`)
- **CI control branch (`main`, unmodified):** `6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e` (tree `d301492afc437a58569fed40268efa3f147c8652`)
- **Exact Tested Source Commit (`S21`):** `354c38844b12a4ef7a6c03f612a510677e3a673e`
- **Exact Tested Source Tree (`S21_TREE`):** `fcf5473a74998be7ee5b1e909307f04bd6c167b6`
- **Post-Source Docs-Only Descendants:**
  - `ab78585a684121e118571af18cc9d0d5477916e1` (`dev/dev-21-s10` fast-forward): safe bounded CI results + `RUN_SUMMARY.md` under `docs/development/DEV-21/stream-10/`
  - Current HEAD commit (`docs/development/DEV-21/HANDOFF.md` only; no self-SHA embedded; `git diff --name-only 354c38844b12a4ef7a6c03f612a510677e3a673e..HEAD` touches only `docs/development/DEV-21/stream-10/**` and `docs/development/DEV-21/HANDOFF.md`).

---

## 2. Scope Delivered (Task #16: `FC-OP-JIT`, `FC-DIAG-OWNER`, `FC-DIAG-REDACT`, `FC-DIAG-CASE-LINK`)

### File Ownership & Delivered Artifacts
- **Planning & contracts (ROOT):**
  - `docs/development/DEV-21/WORK.md`
  - `docs/development/DEV-21/API_SEAMS.md`
  - `crates/runtime/src/lib.rs` (added `#[cfg(target_os = "linux")] pub mod op_case;`)
- **Stream `s1`:** `crates/runtime/src/op_case/identity.rs` — separated OP trust seeds, OP WebAuthn/Passkey assertion validation, `uv=true` enforcement, zero cross-realm lookup with tenant identities.
- **Stream `s2`:** `crates/runtime/src/op_case/session.rs` — OP-realm HMAC session issuance (`realm = "op"`), verification, and immediate revocation.
- **Stream `s3`:** `crates/runtime/src/op_case/model.rs`, `crates/runtime/src/op_case/store.rs` — canonical `OpCase`, `JitGrant`, `OpDiagnosticRow`, HMAC cursor helpers, `OpGrantScope`, state machine (`Requested`/`Approved`/`Active`/`Expired`/`Revoked`), and isolated synthetic store.
- **Stream `s4`:** `crates/runtime/src/op_case/jit.rs` — step-up JIT grant request, non-self approval (independent OP authorizer), `ACTIVE` transition, explicit revocation, and DB-clock expiration.
- **Stream `s5`:** `crates/runtime/src/op_case/policy.rs` — case/ticket-link validation, exact `resource_ids` intersection, active `Diagnostics` vs `Deployment` scope enforcement, and realm rejection.
- **Stream `s6`:** `crates/runtime/src/op_case/diagnostics.rs` — scoped read-only `OpDiagnosticRow` queries, forward/backward HMAC-signed keyset cursor pagination with tamper rejection, and post-expiry `history_read`.
- **Stream `s7`:** `crates/runtime/src/op_case/redact.rs` — PII/credential/secret redaction pipeline over diagnostic rows, safe error surfaces, and zero `STAFF_ONLY`/secret leakage.
- **Stream `s8`:**
  - `crates/runtime/src/mfa/{mod.rs,store.rs}`
  - `crates/runtime/src/op_case/{mod.rs,shared.rs,service.rs,isolated.rs,demo.rs}`
  - `crates/runtime/src/command_dispatch/{mod.rs,op_case.rs,policy.rs,registry.rs,execution.rs,dispatcher.rs}`
  - `crates/runtime/examples/dev21_op_case.rs`
  - `docs/development/DEV-21/stream-8/INTERFACE.md`
- **Stream `s9`:**
  - `docs/development/DEV-21/run_functional.py`
  - `crates/runtime/tests/dev21_functional.rs`
- **Stream `s10`:**
  - `docs/development/DEV-21/stream-10/PREFLIGHT_REVIEW.md` (caught 2 Criterion 10 pagination bugs fixed in `f387f46b` prior to composing tested Source `S21`)
  - `docs/development/DEV-21/stream-10/RUN_SUMMARY.md`
  - `docs/development/DEV-21/stream-10/results/functional-01/{CI_RUN_MANIFEST.json,RESULT_SUMMARY.json,functional.stdout.txt}`

---

## 3. Isolated Linux GitHub Actions CI Verification

- **Workflow:** `.github/workflows/functional-test-ci.yml` (`--ref main` `6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e`, `mode=functional`, `expected_criteria=1,2,3,4,5,6,7,8,9,10`)
- **Run:** [`47563513954`](https://github.com/Burn2288/Genezis-Platform/actions/runs/47563513954) (`run_label: dev21-functional-01`)
- **Verified CI Artifact:** `genezis-ci-functional-dev21-functional-01-47563513954-1`
- **Manifest verdict (`CI_RUN_MANIFEST.json`):** `RUNNER_PASSED` (`verified_commit == 354c38844b12a4ef7a6c03f612a510677e3a673e`, `verified_tree == fcf5473a74998be7ee5b1e909307f04bd6c167b6`, `preflight_ok: true`, `runner_exit: 0`, `cleanup_ok: true`, `cargo 1.85.0` / `rustc 1.85.0` `--locked`)
- **Summary verdict (`RESULT_SUMMARY.json`):** `FUNCTIONAL_SCENARIOS_PASSED` (`build_exit: 0`, `test_exit: 0`, `cleanup_ok: true`, `GUI_NOT_RUN: true`, `production_ready: false`, `achieved_level: NONE`)

| Criterion | Status | Verified Coverage (`crates/runtime/tests/dev21_functional.rs`) |
|---|---|---|
| 1 | `PASS` | Clean isolated Linux Rust `1.85.0` `--locked` build & isolated TLS DB migration startup (`docs/development/DEV-21/run_functional.py`) |
| 2 | `PASS` | `DEV21_CRITERION_02=PASS`: OP trust seed, OP Passkey login (`uv=true`), denial of `uv=false` |
| 3 | `PASS` | `DEV21_CRITERION_03=PASS`: `TenantCase` creation & linked step-up `request_jit` (`PendingApproval`) |
| 4 | `PASS` | `DEV21_CRITERION_04=PASS`: Pre-`ACTIVE` `jit_status` visibility and `diagnostics_read` denial before approval |
| 5 | `PASS` | `DEV21_CRITERION_05=PASS`: Self-approval denial & independent OP authorizer approval -> `ACTIVE` |
| 6 | `PASS` | `DEV21_CRITERION_06=PASS`: Scoped diagnostics read + HMAC keyset cursor pagination + tampered cursor denial |
| 7 | `PASS` | `DEV21_CRITERION_07=PASS`: Closed `OpDiagnosticRow` fields & secret/PII redaction (`DEV21_SENSITIVE_TICKET_BODY_SECRET` redacted) |
| 8 | `PASS` | `DEV21_CRITERION_08=PASS`: All 5 denials — foreign ticket (`ticket_foreign`), out-of-scope resource (`res_b`), empty `resource_ids: []`, tenant session crossing into OP dispatch (`handler_calls == 0`, `execution_entered == false`), active `Deployment` grant attempting `diagnostics_read` |
| 9 | `PASS` | `DEV21_CRITERION_09=PASS`: Explicit `revoke_jit` + 2s short-lived DB-clock expiration denying further diagnostics while preserving `history_read` |
| 10 | `PASS` | `DEV21_CRITERION_10=PASS`: OP `session_revoke`, DEV-20 `support_call` parity (`limit: 1` messages & `limit: 5` history pagination, `PUBLIC` visibility, zero `STAFF_ONLY` leakage), and DB/MAC secret leak scan |

---

## 4. CLI Demo Usage (`crates/runtime/examples/dev21_op_case.rs`)

Available on Linux with isolated debug profile (`#[cfg(all(feature = "dev07-isolated-harness", debug_assertions, target_os = "linux"))]`), driven via NDJSON lines over stdin/stdout (64 KiB max line, synthetic fixture `SYNTHETIC_NO_REAL_DATA`):

- Build/run in isolated Linux environment:
  `cargo run -p genezis-runtime --example dev21_op_case --features dev07-isolated-harness --locked`
- Supported NDJSON `route` values: `project`, `support`, `rules`, `automation`, `op_seed_trust`, `op_auth`, `op_case`, `op_read`, `attempt_tenant_on_op`.

---

## 5. Simulations, Boundaries & Deferred Items

- **Simulations / Harness bounds:** Execution ran in an isolated GitHub-hosted Linux runner against ephemeral TLS PostgreSQL (`docs/development/DEV-10/migrations/001_isolated_identity_session.sql`, `docs/development/DEV-11/migrations/001_isolated_mfa.sql`) and `DemoApp` synthetic fixtures (`SYNTHETIC_NO_REAL_DATA`); `DEV-10`/`DEV-11` SQL schemas, `Cargo.lock`, `vendor/*`, and `docs/d2/v2` were kept unmodified. `GUI_NOT_RUN: true`; no live Telegram, deployment, or real user data.
- **Deferred items (preserved without `PASS`):**
  - `F14-01`: `DEFERRED_TO_LATER_FUNCTIONAL_TEST`
  - `F14-02`: `DEFERRED_TO_LATER_FUNCTIONAL_TEST`
  - `F17-02`: `DEFERRED_TO_LATER_FUNCTIONAL_TEST`
  - `F17-01`: `DEFERRED_TO_STANDARD`

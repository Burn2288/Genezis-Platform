# DEV-21 — OP_CASE & Scoped Diagnostics (`FUNCTIONAL_TEST`)

Base: `handover/antigravity-base-post-ci` (`413e9d494d5af3e4b5391661d7f57507784010db`, tree `15e0ef59b763462c5c3aa40bdec2c1d1ff619c8a`), preserving `DEV-01`–`DEV-20`, `AGENTS.md`, and activated CI (`main` `6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e`). Working branch: `dev/dev-21-op-case-diagnostics`.

## Target Features & Level

- Target features: `FC-OP-JIT`, `FC-DIAG-OWNER`, `FC-DIAG-REDACT`, `FC-DIAG-CASE-LINK` (Roadmap Task #16).
- Level: `FUNCTIONAL_TEST` (`FUNCTIONAL_TEST_FIRST_BUILD` 2026-12-04). One connected 10-criterion scenario, one independent Chief Auditor review (`audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`).
- Deferred requirements preserved without `PASS`: `F14-01`, `F14-02`, `F17-02` (`DEFERRED_TO_LATER_FUNCTIONAL_TEST`), `F17-01` (`DEFERRED_TO_STANDARD`).
- `production_ready=false`, `achieved_level=NONE`, next merge boundary `DEV-24`.

## 10-Stream Ownership (`ROOT + s1–s10`, 10% weight each, one file = one editor)

No subagents, nested swarms, or extra AI sessions are permitted for `s1`–`s10`.

| Stream | Weight | Physical File Ownership | Functional Scope |
|---|---|---|---|
| `ROOT` | — | `WORK.md`, `API_SEAMS.md`, `crates/runtime/src/lib.rs`, `HANDOFF.md`, integration & CI dispatch | Seam coordination, branch integration, Source pin, CI launch, final handoff |
| `s1` | 10% | `crates/runtime/src/op_case/identity.rs` | Separate `OpTrustHead`/`OpRosterEntry`/`OpPrincipal`/`OpFactor`, assertion verification, distinct independent authorizer enforcement (no `InternalIdentity` alias) |
| `s2` | 10% | `crates/runtime/src/op_case/session.rs` | `OP_INIT`/`OP_SESSION` HMAC handles, login & step-up challenges, `OpSession` (8h/30m idle), `OpProof` (120s), `OpServerContext` (no tenant cookie fallback), session revoke |
| `s3` | 10% | `crates/runtime/src/op_case/model.rs`, `crates/runtime/src/op_case/store.rs` | Canonical `OpCaseState` aggregate (`MfaState.op_case`), all OP DTO/receipt/history/audit types, canonical SHA-256 digest, HMAC helper, idempotent mutation helpers |
| `s4` | 10% | `crates/runtime/src/op_case/jit.rs` | `open_case` (`TenantCase` & `Deployment` separation), `request_jit` (creates pending `JitGrant` + real pending `OpApproval` + receipt), `decide_jit` (independent authorizer CAS + expiry cap), `revoke_jit` (own close / independent revoke) |
| `s5` | 10% | `crates/runtime/src/op_case/policy.rs` | `validate_ticket_link` against `state.support.tickets`, `read_own_jit_status` (reachable pre-ACTIVE without mutation), `authorize_scoped_diagnostics` (rejects tenant Session, deployment JIT, foreign ticket/resource, empty resource wildcard, expired/revoked chains) |
| `s6` | 10% | `crates/runtime/src/op_case/diagnostics.rs` | `read_scoped_diagnostics`: per-page authorization via `s5`, HMAC-MAC cursor (`OP_CASE_CURSOR_V1`), real persisted support/outbox/inbox/rules/causal metadata collection, `s7` redaction, 8192-byte/10-row paging, mandatory `OpAuditEntry` |
| `s7` | 10% | `crates/runtime/src/op_case/redact.rs` | Closed `OpDiagnosticRow` projection, fixed `ALLOWED_DIAGNOSTIC_CODES`, unknown component -> `Other`, unknown code omitted, strict field sanitization, defense-in-depth wire leak check |
| `s8` | 10% | `crates/runtime/src/op_case/{mod.rs,shared.rs,service.rs,isolated.rs,demo.rs}`, `crates/runtime/src/command_dispatch/{op_case.rs,mod.rs,policy.rs,registry.rs,execution.rs,dispatcher.rs}`, `crates/runtime/src/mfa/{mod.rs,store.rs}`, `crates/runtime/examples/dev21_op_case.rs`, `docs/development/DEV-21/stream-8/INTERFACE.md` | Registry/Dispatcher `OpAuth`/`OpCase`/`OpCaseRead` bridges, `MfaState.op_case` + `lock_op`/`write_op` under `IdentityUnitOfWork`, `op_case::demo::DemoApp`, CLI demo |
| `s9` | 10% | `docs/development/DEV-21/run_functional.py`, `crates/runtime/tests/dev21_functional.rs` | Single connected 10-criterion functional integration test + GitHub Actions compatible isolated runner |
| `s10` | 10% | `docs/development/DEV-21/stream-10/PREFLIGHT_REVIEW.md`, `docs/development/DEV-21/stream-10/RUN_SUMMARY.md`, `docs/development/DEV-21/stream-10/results/**` | Pre-CI static review + safe bounded CI result capture (no raw traces/secrets) |

## Ten FUNCTIONAL_TEST Criteria

1. Workspace and isolated target/example compile cleanly with Cargo 1.85.0 `--locked`.
2. Separate synthetic OP identity passes configured login identification.
3. Operator creates a persisted `OpCase` + `Pending` `JitGrant` linked to a genuinely created DEV-20 support ticket.
4. Own request status is readable while `PENDING` (pre-ACTIVE JIT), while diagnostics read is denied.
5. Independent authorizer approval activates time-bounded scoped `OP_CASE` `JitGrant`.
6. Authorized operator reads scoped diagnostics for the linked ticket/resource from real persisted records.
7. Disallowed data, ticket bodies, staff-only content, user/account IDs, and secrets are absent from diagnostic output.
8. Foreign ticket, out-of-scope resource, empty resource set, ordinary tenant `Session`, and deployment JIT all fail closed for `OP_CASE` diagnostics.
9. After revocation or DB-clock expiration of JIT, further diagnostics are denied while request/grant/approval history persists.
10. Simple demo client executes the full route and affected DEV-20 support ticket flows remain working.

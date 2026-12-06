# DEV-24 Merge Candidate & Audit Documentation Inventory

- **Protected `origin/main`:** `6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e`
- **Current Pre-CI Branch State (`origin/dev/dev-24-core-functional-integration`):** `3a13f37dc8fc492ff0bff9505c2905c25ade6b4b` (`tree b48995b378c3fd3a1363c670156bc7bd1a7d6e47`)
- **Final DEV-24 Tested Source / Delivery Candidate:** `PENDING` (awaiting fixes for `BLOCKER-01`..`BLOCKER-04`, passing `dev24-functional-01` CI run, and final ROOT handoff)
- **Main Protection Status:** `MAIN_UNTOUCHED=true` (no push or merge to `main` is authorized in DEV-24; final merge requires DEV-24 independent audit `PASS` plus explicit owner authorization)

---

## 1. Git Ancestry & Merge-Base Proof

- `git merge-base origin/main HEAD` = `6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e` (exact match to `origin/main`).
- `git merge-base --is-ancestor 6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e 3a13f37dc8fc492ff0bff9505c2905c25ade6b4b` = exit `0` (`strict descendant of origin/main`).
- Protected immutables verified untouched relative to `origin/main` across DEV-24 changes: `Cargo.lock`, `vendor/*`, frozen `docs/d2/v2/*`.

---

## 2. Concise Product Diff Inventory (`6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e..3a13f37dc8fc492ff0bff9505c2905c25ade6b4b`)

Total diff from `origin/main` to current pre-CI branch state `3a13f37dc8fc492ff0bff9505c2905c25ade6b4b`: **`213` files, `+73,295 / -222` lines**.

| Component / Milestone Area | Files | Insertions | Deletions | Summary of Scope Added Since `origin/main` (`DEV-01`..`DEV-18`) |
|---|---:|---:|---:|---|
| `apps/core` | 2 | +1,536 | -39 | Standalone `genezis-core` operational CLI (`install`, `migrate`, `serve`, `config`, `release`, `recovery`, `ops`) + DEV-24 `B23-04` flags (`--bootstrap-secrets-dir`, `--byob-custody-root`). |
| `crates/runtime/src/core_ops` | 12 | +19,941 | -0 | DEV-23/R1/DEV-24 runtime daemon, HTTP server, 5 readiness surfaces, native `0600` config socket, release controller, recovery/budget/launch-gates, plus DEV-24 `bootstrap_bridge.rs` & `worker_bridge.rs`. |
| `crates/runtime/src/rule_automation` | 9 | +2,690 | -0 | DEV-19 Causal Budgets, Rule Automation & Kill Switch. |
| `crates/runtime/src/support_tickets` | 13 | +2,617 | -0 | DEV-20 Support Tickets, appeals & staff redaction. |
| `crates/runtime/src/op_case` | 13 | +6,769 | -0 | DEV-21 Separate OP auth, `OP_CASE`, JIT authorization & scoped diagnostics. |
| `crates/runtime/src/privacy` | 13 | +9,834 | -0 | DEV-22/R1 Privacy Data Register, redacted exports, correction/deletion (`B22-01`), restore barriers (`B22-02`). |
| `crates/runtime/src/command_dispatch` | 10 | +2,202 | -113 | DEV-19..24 command dispatch hooks, `dispatch_bootstrap_with_dispatcher` & session gateway bindings. |
| `crates/runtime/src/{authority,byob,effect_outbox,event_inbox,identity,mfa,postgres,project_team,rules,lib.rs}` | 17 | +569 | -70 | Minimal `MfaState` aggregate extensions, `local_http_access_cookie`/`run_effect` forwarding, `--release` compatibility bridges (`core_ops_bootstrap_participant`, `begin_core_ops_functional`, `open_core_ops_functional`). |
| `crates/runtime/tests` | 6 | +15,027 | -0 | Functional integration suites for `DEV-19`..`DEV-24` (`dev23_functional.rs`, `dev24_functional.rs`, etc.). |
| `crates/runtime/examples` | 4 | +370 | -0 | Functional demo binaries/examples for DEV-19..22. |
| `docs/development/DEV-19`..`DEV-24` | 100 | +10,923 | -0 | Engineering prompts, runners, stream notes, CI archives, and handoffs for DEV-19 through DEV-24. |
| `docs/handover/*` & `AGENTS.md` | 9 | +776 | -0 | Antigravity swarm bootstrap handover & `ROOT + S1-S10` governance rules. |

---

## 3. Audit Documentation Inventory (`docs/auditor/*`)

### 3.1 Present on Product Branch (`3a13f37dc8fc492ff0bff9505c2905c25ade6b4b`)

The product branch already contains `docs/auditor/*` directories through `DEV-18`:
- `D1-2026-11-27`, `D1-REVIEW-2026-11-27-R1`, `D1-REAUDIT-2026-11-28-R1`
- `D2-CONTRACT-MANIFEST-2026-11-28`, `D2-PARTIAL-CHECKPOINT-2026-11-28`, `D2-REVIEW-2026-11-28-R1`, `D2-REAUDIT-2026-11-29`
- `DEV-01`..`DEV-07` audits/reaudits (`DEV-01-AUDIT-2026-11-29` through `DEV-07-COLUMN-BUDGET-AUDIT-2`, `DEV-01-06-AUDIT-2-2026-12-02`)
- `DEV-11-12_FINAL_MERGE`, `DEV-13-18_FINAL_MERGE`
- `DEV-13-FUNCTIONAL-TEST-2026-12-04` through `DEV-18-FUNCTIONAL-TEST-2026-12-04`
- `OWNER_DIRECTIVES`

### 3.2 Missing from Product Branch (`DEV-19`..`DEV-24` Audit Docs)

The following post-`DEV-18` audit reports exist on separate remote audit branches (or remain to be published for DEV-23/DEV-24) and are **NOT** yet merged into `dev/dev-24-core-functional-integration`:

| Milestone | Missing Path(s) on Product Branch | Authoritative Remote Branch & Commit SHA |
|---|---|---|
| `DEV-19` | `docs/auditor/DEV-19-FUNCTIONAL-TEST-2026-12-05/AUDIT_REPORT.md` | `origin/auditor/dev-19-functional-test-2026-12-05` (`e3d10ac49d6af3b46c93f00e121cea269816425e`) |
| `DEV-20` | `docs/auditor/DEV-20-FUNCTIONAL-TEST-2026-12-05/AUDIT_REPORT.md` | `origin/auditor/dev-20-functional-test-2026-12-05` (`ffd0f1f8921a3d02820355ebb29256e0cdbd3f99`) |
| `DEV-21` | `docs/auditor/DEV-21-FUNCTIONAL-TEST-2026-12-05/AUDIT_REPORT.md` | `origin/audit/dev-21-functional-test-2026-12-05` (`1d2ece733af62b1a80156d1429a38030417cf5b2`) |
| `DEV-22` | `docs/auditor/DEV-22-FUNCTIONAL-TEST-2026-12-05/AUDIT_REPORT.md` | `origin/audit/dev-22-functional-test-2026-12-05` (`7661cf577ac6dd92bd66e1ebbf3d53874b28ffbb`) |
| `DEV-22-R1` | `docs/auditor/DEV-22-FUNCTIONAL-TEST-2026-12-05/REAUDIT_R1.md` | `origin/audit/dev-22-reaudit-r1-2026-12-05` (`704eeb06128b78646403444a88744b6e133a9a58`) |
| `DEV-23` + `R1` | `docs/auditor/DEV-23-*` (none currently published on `refs/remotes/origin`) | No separate `origin/audit/*` or `origin/auditor/*` branch exists yet; Chief Auditor to publish DEV-23/R1 record (or consolidated DEV-23/24 verdict) prior to final merge. |
| `DEV-24` | `docs/auditor/DEV-24-*` (future independent audit verdict) | Pending DEV-24 CI pass, engineering handoff, and independent Chief Auditor review. |

*(Historical note: pre-`DEV-19` side-branch audit artifacts — `CONTEXT_TRANSFER`, `D2-RESUME-2026-11-29`, `DEV-03-04-INDEPENDENT-REPLAY-2026-11-30`, `DEV-05-INDEPENDENT-REPLAY-2026-11-30`, `DEV-06-REAUDIT-R2-2026-12-02`, `DEV-07-AUDIT-2`, `DEV-07-R1-AUDIT-1/2`, `DEV-07-R2-AUDIT-1/2` — remain preserved on their respective `origin/auditor/*` / `origin/integration/*` branches and were intentionally outside the `DEV-13-18_FINAL_MERGE` baseline `6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e`.)*

---

## 4. Recommended Doc-Only Inclusion Strategy (Preserving Tested Executable Tree)

To keep the DEV-24 Tested Source commit and its executable tree byte-for-byte intact while ensuring `main` receives complete audit traceability after owner authorization:

1. **Freeze Tested Source before CI:** Fix `BLOCKER-01`..`BLOCKER-04`, publish the clean DEV-24 Tested Source commit on `dev/dev-24-core-functional-integration`, and run `dev24-functional-01` against that exact commit/tree.
2. **Archive CI Results as Docs-Only:** Commit DEV-24 CI evidence (`stream-10/*`, updated `CORE_ACCEPTANCE_MATRIX.md`, updated `MERGE_CANDIDATE_INVENTORY.md`, and ROOT `HANDOFF.md`) strictly as documentation commits on top of Tested Source, proving `git diff <tested-source>..<delivery> -- apps/ crates/ Cargo.toml Cargo.lock vendor/ docs/d2/v2/` is empty.
3. **Independent Audit & Doc-Only Audit Inclusion:** After Chief Auditor publishes the DEV-24 verdict (and DEV-23/R1 record if separate) and the owner issues an explicit `main` merge command, prepare the final merge commit by importing **only** the missing `docs/auditor/DEV-19..24/*` files from the authoritative audit commits listed in §3.2 on top of the audited DEV-24 delivery commit (via `git checkout <audit-sha> -- docs/auditor/...` in a dedicated doc-only commit), again proving zero diff to `apps/`, `crates/`, `Cargo.toml`, `Cargo.lock`, `vendor/`, and `docs/d2/v2/`.
4. **No Premature Merge:** Do **not** push or merge to `main` during DEV-24; keep `main` at `6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e` until DEV-24 audit `PASS` and explicit owner authorization.

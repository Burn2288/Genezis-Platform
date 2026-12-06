# DEV-24 Merge Candidate & Audit Documentation Inventory

- **Protected `origin/main`:** `6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e` (`tree d301492afc437a58569fed40268efa3f147c8652`)
- **DEV-23-CORRECTION-R1 Base:** `afc86c7ed631cb45df6992e76068418a487a5927`
- **DEV-24 Tested Source Commit:** `59464794fd54e29db7d9797b559d1651a4c18962` (`tree 3dcfd53e0f32f5a21d072944964a85c5711034e8`)
- **Confirming CI Run:** `dev24-functional-08` (`47636957414`, `https://github.com/Burn2288/Genezis-Platform/actions/runs/47636957414`, `RUNNER_PASSED` / `FUNCTIONAL_SCENARIOS_PASSED`)
- **Merge Governance Flags:** `merge_candidate_prepared=true` | `merge_authorized=false` | `main_unchanged=true` | `production_ready=false` | `achieved_level=NONE` | `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`

---

## 1. Git Ancestry & Merge-Base Proof

- `git merge-base origin/main 59464794fd54e29db7d9797b559d1651a4c18962` = `6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e` (exact match to `origin/main`, `tree d301492afc437a58569fed40268efa3f147c8652`).
- `git merge-base --is-ancestor 6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e 59464794fd54e29db7d9797b559d1651a4c18962` = exit `0` (strict descendant of `origin/main`).
- Protected immutables verified untouched across `6a2ad0d6..59464794`: `Cargo.lock`, `vendor/*`, frozen `docs/d2/v2/*`, historical `DEV-10`/`DEV-11` SQL migrations, and `origin/main`.
- Any documentation-only commit layered on top of `59464794fd54e29db7d9797b559d1651a4c18962` (CI evidence archive, updated matrix/inventory, ROOT `HANDOFF.md`) MUST preserve empty diff on all executable/config/frozen paths (`git diff 59464794..HEAD -- apps/ crates/ Cargo.toml Cargo.lock vendor/ docs/d2/v2/` = empty).

---

## 2. Full Product Diff Inventory Since `origin/main` (`6a2ad0d6..59464794`)

Exact total diff `6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e..59464794fd54e29db7d9797b559d1651a4c18962`: **`216` files, `+73,594 / -234` lines**.

| Component / Milestone Area | Files | Insertions | Deletions | Summary of Scope Added Since `origin/main` (`DEV-01`..`DEV-18`) |
|---|---:|---:|---:|---|
| `apps/core` | 2 | +1,536 | -39 | Standalone `genezis-core` operational CLI (`install`, `migrate`, `serve`, `config`, `release`, `recovery`, `ops`) + DEV-24 `B23-04` flags (`--bootstrap-secrets-dir`, `--byob-custody-root`). |
| `crates/runtime/src/core_ops` | 12 | +19,945 | -0 | DEV-23/R1/DEV-24 runtime daemon, HTTP server (`.enable_all()` Tokio runtime), 5 readiness surfaces, native `0600` config socket, release controller, recovery/budget/launch-gates, plus DEV-24 `bootstrap_bridge.rs` & `worker_bridge.rs`. |
| `crates/runtime/src/rule_automation` | 9 | +2,690 | -0 | DEV-19 Causal Budgets, Rule Automation & Kill Switch. |
| `crates/runtime/src/support_tickets` | 13 | +2,617 | -0 | DEV-20 Support Tickets, appeals & staff redaction. |
| `crates/runtime/src/op_case` | 13 | +6,769 | -0 | DEV-21 Separate OP auth, `OP_CASE`, JIT authorization & scoped diagnostics. |
| `crates/runtime/src/privacy` | 13 | +9,834 | -0 | DEV-22/R1 Privacy Data Register, redacted exports, correction/deletion (`B22-01`), restore barriers (`B22-02`). |
| `crates/runtime/src/command_dispatch` | 10 | +2,216 | -125 | DEV-19..24 command dispatch hooks, `dispatch_bootstrap_with_dispatcher`, session gateway bindings, and `crates/runtime/src/command_dispatch/registry.rs` (`dev10.fixture.bootstrap.consume.v1` enabled for `--release` Linux `CoreBootstrapService`). |
| `crates/runtime/src/{authority,byob,effect_outbox,event_inbox,identity,mfa,postgres,project_team,rules,lib.rs}` | 17 | +569 | -70 | Minimal `MfaState` aggregate extensions, `local_http_access_cookie`/`run_effect` forwarding, `--release` compatibility bridges (`core_ops_bootstrap_participant`, `begin_core_ops_functional`, `open_core_ops_functional`). |
| `crates/runtime/tests` | 6 | +15,064 | -0 | Functional integration suites for `DEV-19`..`DEV-24` (`dev23_functional.rs`, `dev24_functional.rs`, etc.). |
| `crates/runtime/examples` | 4 | +370 | -0 | Functional demo binaries/examples for DEV-19..22. |
| `docs/development/DEV-19`..`DEV-24` | 103 | +11,167 | -0 | Engineering prompts, runners, stream notes, CI archives, preflight review, acceptance matrix, merge inventory, and handoffs for DEV-19 through DEV-24. |
| `docs/handover/*` & `AGENTS.md` | 9 | +776 | -0 | Antigravity swarm bootstrap handover & `ROOT + S1-S10` governance rules. |

---

## 3. DEV-24 Delta From DEV-23-CORRECTION-R1 (`afc86c7e..59464794`)

Exact DEV-24 Tested Source diff `afc86c7ed631cb45df6992e76068418a487a5927..59464794fd54e29db7d9797b559d1651a4c18962`: **`45` files, `+10,210 / -552` lines**.

| Area | Files | Insertions | Deletions | Key Files Included |
|---|---:|---:|---:|---|
| `apps/core` | 1 | +122 | -2 | `apps/core/src/main.rs` (`--bootstrap-secrets-dir`, `--byob-custody-root` flags + unit tests) |
| `crates/runtime/src/core_ops` | 4 | +2,373 | -322 | `bootstrap_bridge.rs` (`+789`), `worker_bridge.rs` (`+1258`), `http_server.rs` (`+258/-320`), `mod.rs` (`+68/-2`) |
| `crates/runtime/src/command_dispatch` | 5 | +92 | -131 | `dispatcher.rs` (`+1/-5`), `execution.rs` (`+8/-27`), `identity_session.rs` (`+60/-42`), `policy.rs` (`+9/-45`), **`crates/runtime/src/command_dispatch/registry.rs` (`+14/-12`)** |
| `crates/runtime/src/{byob,effect_outbox,event_inbox,identity,mfa,postgres,project_team,rule_automation,rules,support_tickets,op_case,privacy}` | 18 | +250 | -43 | `--release` bridges (`byob/custody.rs`, `identity/{audience,store}.rs`, `mfa/mod.rs`, `postgres/unit_of_work.rs`, `effect_outbox/{authorization,executor,mod,runner}.rs`) + 9 `*/demo.rs` forwarding helpers |
| `crates/runtime/tests` | 2 | +4,901 | -54 | `dev23_functional.rs` (`+626/-54`), `dev24_functional.rs` (`+4275`) |
| `docs/development/DEV-24` | 15 | +2,472 | -0 | `ENGINEER_PROMPT.txt`, `API_SEAMS.md`, `WORK.md`, `run_functional.py`, `stream-{1..8}/NOTES.md`, `stream-10/PREFLIGHT_REVIEW.md`, `CORE_ACCEPTANCE_MATRIX.md`, `MERGE_CANDIDATE_INVENTORY.md` |

---

## 4. Audit Documentation Inventory (`docs/auditor/*`)

### 4.1 Present on Product Branch (`59464794fd54e29db7d9797b559d1651a4c18962`)

`docs/auditor/*` directories already present through `DEV-18`:
- `D1-2026-11-27`, `D1-REVIEW-2026-11-27-R1`, `D1-REAUDIT-2026-11-28-R1`
- `D2-CONTRACT-MANIFEST-2026-11-28`, `D2-PARTIAL-CHECKPOINT-2026-11-28`, `D2-REVIEW-2026-11-28-R1`, `D2-REAUDIT-2026-11-29`
- `DEV-01`..`DEV-07` audits/reaudits (`DEV-01-AUDIT-2026-11-29` through `DEV-07-COLUMN-BUDGET-AUDIT-2`, `DEV-01-06-AUDIT-2-2026-12-02`)
- `DEV-11-12_FINAL_MERGE`, `DEV-13-18_FINAL_MERGE`
- `DEV-13-FUNCTIONAL-TEST-2026-12-04` through `DEV-18-FUNCTIONAL-TEST-2026-12-04`
- `OWNER_DIRECTIVES`

### 4.2 Missing from Product Branch (`DEV-19`..`DEV-24` Audit Docs)

The following post-`DEV-18` audit reports live on separate remote audit branches (or remain to be published for DEV-23/DEV-24) and are **NOT** yet merged into `dev/dev-24-core-functional-integration`:

| Milestone | Missing Path(s) on Product Branch | Authoritative Remote Branch & Commit SHA |
|---|---|---|
| `DEV-19` | `docs/auditor/DEV-19-FUNCTIONAL-TEST-2026-12-05/AUDIT_REPORT.md` | `origin/auditor/dev-19-functional-test-2026-12-05` (`e3d10ac49d6af3b46c93f00e121cea269816425e`) |
| `DEV-20` | `docs/auditor/DEV-20-FUNCTIONAL-TEST-2026-12-05/AUDIT_REPORT.md` | `origin/auditor/dev-20-functional-test-2026-12-05` (`ffd0f1f8921a3d02820355ebb29256e0cdbd3f99`) |
| `DEV-21` | `docs/auditor/DEV-21-FUNCTIONAL-TEST-2026-12-05/AUDIT_REPORT.md` | `origin/audit/dev-21-functional-test-2026-12-05` (`1d2ece733af62b1a80156d1429a38030417cf5b2`) |
| `DEV-22` | `docs/auditor/DEV-22-FUNCTIONAL-TEST-2026-12-05/AUDIT_REPORT.md` | `origin/audit/dev-22-functional-test-2026-12-05` (`7661cf577ac6dd92bd66e1ebbf3d53874b28ffbb`) |
| `DEV-22-R1` | `docs/auditor/DEV-22-FUNCTIONAL-TEST-2026-12-05/REAUDIT_R1.md` | `origin/audit/dev-22-reaudit-r1-2026-12-05` (`704eeb06128b78646403444a88744b6e133a9a58`) |
| `DEV-23` + `R1` | `docs/auditor/DEV-23-*` (none currently published on `refs/remotes/origin`) | No separate `origin/audit/*` or `origin/auditor/*` branch exists yet; Chief Auditor to publish DEV-23/R1 record (or consolidated DEV-23/24 verdict) prior to final merge. |
| `DEV-24` | `docs/auditor/DEV-24-*` (independent audit verdict) | Pending independent Chief Auditor review of DEV-24 delivery (`59464794fd54e29db7d9797b559d1651a4c18962` + docs-only handoff). |

*(Historical note: pre-`DEV-19` side-branch audit artifacts — `CONTEXT_TRANSFER`, `D2-RESUME-2026-11-29`, `DEV-03-04-INDEPENDENT-REPLAY-2026-11-30`, `DEV-05-INDEPENDENT-REPLAY-2026-11-30`, `DEV-06-REAUDIT-R2-2026-12-02`, `DEV-07-AUDIT-2`, `DEV-07-R1-AUDIT-1/2`, `DEV-07-R2-AUDIT-1/2` — remain preserved on their respective `origin/auditor/*` / `origin/integration/*` branches outside the `DEV-13-18_FINAL_MERGE` baseline `6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e`.)*

---

## 5. Recommended Doc-Only Inclusion Strategy (Preserving Tested Executable Tree)

1. **Keep Tested Source Byte-Identical:** `59464794fd54e29db7d9797b559d1651a4c18962` (`tree 3dcfd53e0f32f5a21d072944964a85c5711034e8`) is the exact Tested Source verified by `dev24-functional-08` (`47636957414`). Never rewrite or modify tested executable files after CI.
2. **Docs-Only Delivery Layer:** Archive `stream-10/results/functional-08/*`, `RUN_SUMMARY.md`, finalized `CORE_ACCEPTANCE_MATRIX.md`, finalized `MERGE_CANDIDATE_INVENTORY.md`, and ROOT `HANDOFF.md` strictly as docs-only commits on top of `59464794fd54e29db7d9797b559d1651a4c18962`, verifying `git diff 59464794..HEAD -- apps/ crates/ Cargo.toml Cargo.lock vendor/ docs/d2/v2/` is empty.
3. **Post-Audit Doc-Only Audit Bundle Before `main` Merge:** Only AFTER independent Chief Auditor issues DEV-24 `PASS` AND the owner issues an explicit `main` merge command (`merge_authorized=false` today), import ONLY `docs/auditor/DEV-19..24/*` from the authoritative audit commits in §4.2 via a dedicated doc-only commit (`git checkout <audit-sha> -- docs/auditor/...`), proving zero executable/config/D2 diff relative to `59464794fd54e29db7d9797b559d1651a4c18962`.
4. **Protected `main` Unchanged:** `origin/main` remains untouched at `6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e` (`main_unchanged=true`).

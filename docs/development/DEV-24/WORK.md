# DEV-24 Workplan — Core Functional Integration & Acceptance Candidate

- **Target Function:** `FC-CORE-FIRST` (`Task #19`, active level `FUNCTIONAL_TEST`)
- **Base Delivery (`DEV-23-CORRECTION-R1`):** `afc86c7ed631cb45df6992e76068418a487a5927` (`tree 241065f50c63b7bad68d81bda411e6fd2d2102c9`, Tested Source `85d71fa2b0e094cc5e417fe6bdfaf5b1d8c14300`, CI `47623109556`)
- **Working Branch:** `dev/dev-24-core-functional-integration`
- **Protected `main`:** `6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e` (`tree d301492afc437a58569fed40268efa3f147c8652`) — NEVER modified or merged without separate owner authorization.
- **Swarm:** `GENEZIS-Platform ROOT + S1-S10` only (zero subagents, zero extra sessions, strict 1-physical-file = 1-editor).

---

## 1. Weighted Milestones & Progress Weights (10 Streams × 10%)

| Stream | Role in DEV-24 | Weight | Exclusive Physical File Ownership |
|---|---|---|---|
| **S1** | Kernel transaction seam, CLI `serve` runtime wiring, DEV-01..09 & DEV-23 entrypoints | 10% | `crates/runtime/src/postgres/unit_of_work.rs`, `crates/runtime/src/core_ops/mod.rs`, `apps/core/src/main.rs`, `docs/development/DEV-24/stream-1/NOTES.md` |
| **S2** | **B23-04 Part 1:** Real DEV-10 `BootstrapAdmission` handler & bridge | 10% | `crates/runtime/src/identity/store.rs`, `crates/runtime/src/identity/audience.rs`, `crates/runtime/src/command_dispatch/{policy.rs,execution.rs,dispatcher.rs,identity_session.rs,registry.rs}`, `crates/runtime/src/core_ops/bootstrap_bridge.rs`, `docs/development/DEV-24/stream-2/NOTES.md` |
| **S3** | Session, MFA, Authority, Projects/Teams forwarding & access cookie exposure | 10% | `crates/runtime/src/project_team/demo.rs`, `crates/runtime/src/byob/demo.rs`, `crates/runtime/src/event_inbox/demo.rs`, `crates/runtime/src/effect_outbox/demo.rs`, `docs/development/DEV-24/stream-3/NOTES.md` |
| **S4** | Live HTTP wiring for real `BootstrapAdmission` & durable `WorkerAdmission`, BYOB custody release seam | 10% | `crates/runtime/src/byob/custody.rs`, `crates/runtime/src/core_ops/http_server.rs`, `docs/development/DEV-24/stream-4/NOTES.md` |
| **S5** | **B23-04 Part 2:** Real DEV-16/17 durable PostgreSQL Inbox/Outbox `WorkerAdmission` bridge | 10% | `crates/runtime/src/mfa/mod.rs`, `crates/runtime/src/effect_outbox/{mod.rs,authorization.rs,executor.rs,runner.rs}`, `crates/runtime/src/core_ops/worker_bridge.rs`, `docs/development/DEV-24/stream-5/NOTES.md` |
| **S6** | RuleSpec, causal budget, automation & kill-switch forwarding | 10% | `crates/runtime/src/rules/demo.rs`, `crates/runtime/src/rule_automation/demo.rs`, `docs/development/DEV-24/stream-6/NOTES.md` |
| **S7** | Support Tickets & `OP_CASE` scoped diagnostics forwarding | 10% | `crates/runtime/src/support_tickets/demo.rs`, `crates/runtime/src/op_case/demo.rs`, `docs/development/DEV-24/stream-7/NOTES.md` |
| **S8** | Privacy, export, restore barrier forwarding & live restore integration | 10% | `crates/runtime/src/privacy/demo.rs`, `docs/development/DEV-24/stream-8/NOTES.md` |
| **S9** | Unified 10-criterion `dev24_functional.rs`, updated `dev23_functional.rs` B23-04 checks, `run_functional.py` | 10% | `crates/runtime/tests/dev24_functional.rs`, `crates/runtime/tests/dev23_functional.rs`, `docs/development/DEV-24/run_functional.py` |
| **S10** | Pre-CI preflight, `CORE_ACCEPTANCE_MATRIX.md`, `MERGE_CANDIDATE_INVENTORY.md`, CI safe archival `results/functional-*/*`, `RUN_SUMMARY.md` | 10% | `docs/development/DEV-24/stream-10/{PREFLIGHT_REVIEW.md,RUN_SUMMARY.md}`, `docs/development/DEV-24/stream-10/results/functional-*/*`, `docs/development/DEV-24/{CORE_ACCEPTANCE_MATRIX.md,MERGE_CANDIDATE_INVENTORY.md}` |
| **ROOT** | Wave 0 canonical docs (`ENGINEER_PROMPT.txt`, `WORK.md`, `API_SEAMS.md`), integration, dependency resolution, `HANDOFF.md` | — | `docs/development/DEV-24/{ENGINEER_PROMPT.txt,WORK.md,API_SEAMS.md,HANDOFF.md}` |

---

## 2. Minimal Sufficient Core Integration Route (`A`..`J`)

- **Route A (Install, Migrate & Core Serve):** Reuse `--release genezis-core` (`artifact verify`, `config install` onto blank `postgres` / `dev24_core` DBs, `migrate plan|apply|status` with DEV-21 `OpAuthorityStore`, `genezis-core serve`, `/health/live`, `/health/ready`, `/app/`, `/v2/contracts/dev09.fixture.echo.v1`, clean POSIX `SIGTERM` drain).
- **Route B..I (Connected Core Product Journey over one shared `dev24_core` TLS PostgreSQL instance):**
  1. Apply non-public `dev10_identity` + `dev11_mfa` isolated schemas onto `dev24_core` AFTER verifying blank `config install`.
  2. Run **`B23-04` Part 1 (`BootstrapAdmission`)**: `POST /v2/bootstrap/admit` on live `--release genezis-core serve` executing real DEV-10 `identity_bootstrap_registration` + `execute_bootstrap`, persisting real rows in `dev10_identity.*` (`state='BOOTSTRAP'`, `purpose='BOOTSTRAP_RESTRICTED'`, `scope_kind='GLOBAL_OWNER'`), verifying negative sources (`tampered_signature`, `wrong_audience`, `wrong_reviewer`, `revoked_source`, `consumed_replay`, `tenant_application_wrong_purpose`) and closed readiness barrier (`RESTORE_LOCKED`).
  3. Run connected **`privacy::demo::DemoApp`** journey on `dev24_core` across Session/MFA/Authority/Projects/Teams (`DEV-10..13`), BYOB + synthetic Bot/Resource custody (`DEV-14..15`), **`B23-04` Part 2 (`WorkerAdmission`)** calling LIVE `--release genezis-core serve` `POST /internal/worker/admit` with real authenticated `DemoApp` access cookie against durable `dev11_mfa.state` / `dev11_mfa.audit` (`receive` -> dedup -> `consumers::process` -> `effect_outbox` `create`/`claim`/`start_send` + `CommitReceipt` -> `SyntheticExecutor` outside SQL -> `complete` + `UNKNOWN` preservation + closed readiness barrier check), RuleSpec + Causal Budget + Kill Switch (`DEV-18..19`), Support Tickets (`DEV-20`), `OP_CASE` + Scoped Diagnostics (`DEV-21`), and Privacy/Export/Deletion + Restore Barriers (`DEV-22-R1`, preserving `B22-01` & `B22-02` + live `serve` `RESTORE_LOCKED`/`reopen` without resurrection).
- **Route J (Operations, Regression & Preserved Boundaries):** Re-execute full DEV-23 operational scenarios (`dev23_functional` updated to validate real B23-04 handlers alongside preserved DEV-23 criteria 01..10) + native `0600` config socket + `release switch`/rollback + `ops budget` (`3000` RUB) + `ops launch-gates` + `--lib` domain unit/regression suites.

---

## 3. Protected Paths (Zero Edits)

- `Cargo.lock`, `Cargo.toml`, `apps/core/Cargo.toml`, `crates/runtime/Cargo.toml`, `vendor/`
- `docs/d2/v2/`
- `docs/development/DEV-10/migrations/001_isolated_identity_session.sql`, `docs/development/DEV-11/migrations/001_isolated_mfa.sql`
- `docs/development/DEV-23/HANDOFF.md`, `docs/development/DEV-23/CORRECTION_R1_HANDOFF.md`, `docs/development/DEV-23/stream-10/*`
- `origin/main` (`6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e`)

# DEV-23 WORK PLAN — CORE RUNTIME & OPERATIONAL COMMANDS

**Milestone:** Roadmap Task №18 (`FC-CORE-ARCH`, `FC-OPS-BUDGET`, `FC-OPS-LAUNCH-GATES`, `FC-DATA-RESTORE`) at `FUNCTIONAL_TEST`  
**Base Delivery:** `97e1954dd9d0874bed5e88a66bd7d52f65621033` (tree `fa9e50896f542aba233f31a1992d6cbf8119d3aa`, `DEV-22-CORRECTION-R1` PASS)  
**Branch:** `dev/dev-23-core-runtime-operations`  
**Protected `main`:** `6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e` (untouched)  
**Swarm:** `GENEZIS-Platform ROOT + S1-S10` (existing 10 streams only; NO subagents, NO 11th stream, NO child AI sessions)

## 1. Stream Weights & Physical File Ownership

One physical file = one editor. Shared wiring (`apps/core/Cargo.toml`, `crates/runtime/src/lib.rs`, `docs/development/DEV-23/{ENGINEER_PROMPT.txt,WORK.md,API_SEAMS.md,HANDOFF.md}`) is owned strictly by `ROOT` or the single assigned stream below.

| Stream | Weight | Scope | Exclusive Physical Files |
|---|---|---|---|
| **S1** | 10% | Build/release artifacts, actual SHA-256 verification, Ed25519 ReleaseAuthorization, compatibility, verifier integration | `crates/runtime/src/core_ops/artifacts.rs`, `docs/development/DEV-23/stream-1/NOTES.md` |
| **S2** | 10% | BlankDB installation, single-use signed installation permit, Phase0 (8 tables), BootstrapMetadata, privilege handover | `crates/runtime/src/core_ops/install.rs`, `docs/development/DEV-23/stream-2/NOTES.md` |
| **S3** | 10% | Migration commands (`plan`/`apply`/`status`), `core_ops/mod.rs`, `genezis-core` CLI wiring & `CLI_INTERFACE.md` | `crates/runtime/src/core_ops/migrate.rs`, `crates/runtime/src/core_ops/mod.rs`, `apps/core/src/main.rs`, `docs/development/DEV-23/CLI_INTERFACE.md` |
| **S4** | 10% | `serve` loopback HTTP/1.1 listener (`/health/live`, `/health/ready`, `/app/`, `/v2/contracts/{childID}`, Registry/Dispatcher call) + worker loop | `crates/runtime/src/core_ops/http_server.rs`, `docs/development/DEV-23/stream-4/NOTES.md` |
| **S5** | 10% | Unified `DOC-P04` readiness predicate (`Genesis` vs `PostCold`), process modes, `SIGTERM`/`SIGINT` graceful drain & exit codes | `crates/runtime/src/core_ops/readiness.rs`, `docs/development/DEV-23/stream-5/NOTES.md` |
| **S6** | 10% | Native Config (`CONFIG-NATIVE-V1`: `Read`, `Propose`, `Apply`, `Activate`, `Status`) over `0600` Unix socket + private FDs & OP authority | `crates/runtime/src/core_ops/config_native.rs`, `docs/development/DEV-23/stream-6/NOTES.md` |
| **S7** | 10% | Release controller (`RELEASE-SWITCH-V1`), shared host lock, `HostSwitchJournal`, atomic `HostReleasePointer`, compatible rollback | `crates/runtime/src/core_ops/release_controller.rs`, `docs/development/DEV-23/stream-7/NOTES.md` |
| **S8** | 10% | DEV-22-R1 restore integration, `RecoveryReadyAck`, 6-line 3000/3001 RUB budget calculator, operational launch gates | `crates/runtime/src/core_ops/restore_budget.rs`, `docs/development/DEV-23/stream-8/NOTES.md` |
| **S9** | 10% | Cohesive Rust & CI runner tests (`run_functional.py`, `dev23_functional.rs`) exercising live `genezis-core` processes, PG16.8 & HTTP probes | `docs/development/DEV-23/run_functional.py`, `crates/runtime/tests/dev23_functional.rs` |
| **S10** | 10% | Pre-CI static review & consistency audit (`PREFLIGHT_REVIEW.md`), safe bounded CI result archiving (`RUN_SUMMARY.md`, 3 safe files) | `docs/development/DEV-23/stream-10/PREFLIGHT_REVIEW.md`, `docs/development/DEV-23/stream-10/RUN_SUMMARY.md`, `docs/development/DEV-23/stream-10/results/functional-*/{CI_RUN_MANIFEST.json,RESULT_SUMMARY.json,functional.stdout.txt}` |
| **ROOT** | — | Branch setup, `ENGINEER_PROMPT.txt`, `WORK.md`, `API_SEAMS.md`, `apps/core/Cargo.toml`, `crates/runtime/src/lib.rs`, dispatcher 4-line helper if needed, CI dispatch, `HANDOFF.md` | — |

## 2. Ten Mandatory Functional Criteria

1. **Criterion 01 — Build & Artifacts:** Real `genezis-core` binary (`1.85.0 --locked`), real SHA-256 verification, Ed25519 `ReleaseAuthorization`, schema compatibility, tampered artifact rejection, independent trusted verifier.
2. **Criterion 02 — Installation:** Blank TLS PostgreSQL 16.8, single-use signed `InstallationPermit`, 8 Phase0 tables, `BootstrapMetadata`, `ConfigRevision 1 ACTIVE`, repeat permit rejection, zero Tenant/OP/JIT authority created.
3. **Criterion 03 — Migrations:** `migrate plan` (no-op DB), `migrate apply` (OP maintenance authority + exclusive lock + transactional SQL + `schema_migrations`), `migrate status`, repeat no-op without spurious DDL.
4. **Criterion 04 — Actual Serve & HTTP:** Real OS `genezis-core serve` subprocesses, HTTP 200 `/health/live`, conditional `/health/ready` (200 vs 503), static `/app/` artifact, 404 on missing asset (no SPA fallback on `/v2/`), real `Registry`/`Dispatcher` execution on `POST /v2/contracts/{childID}` (`X-Contract-Manifest: 2`).
5. **Criterion 05 — Readiness & Genesis:** Unified `DOC-P04` predicate across startup, ingress, worker, OP, bootstrap; `Genesis` opens without `RecoveryReadyAck`; missing/stale authority, clock skew `> 2s`, invalid config, or closed barrier stays `NOT_READY`.
6. **Criterion 06 — Shutdown & No External Effects:** `SIGTERM` triggers immediate `NOT_READY` drain, halts admission/leases/calls, preserves `UNKNOWN`, exits cleanly (`0`), representative error exit codes (`64`, `69`, `70`, `75`, `78`) verified, `external_effects_enabled=false`.
7. **Criterion 07 — Native Config:** `Read -> Propose -> Apply -> Activate -> Status` over `0600` Unix socket + private FDs; `Read`/`Propose` read-only; static `Apply` -> `PENDING_RESTART`; `Activate` requires fresh OP/JIT/approval/proof; tenant/missing OP authority denied.
8. **Criterion 08 — Release & Rollback:** `RELEASE-SWITCH-V1` with OP authority, `HostSwitchJournal` + atomic `HostReleasePointer`, compatible switch & rollback succeed, incompatible rollback denied (`78`), `UNKNOWN`/terminal requests never trigger repeat host action.
9. **Criterion 09 — Postcold Restore:** Reuses `DEV-22-R1` (`B22-01`/`B22-02` preserved), closes readiness in `RESTORE_LOCKED`/`REOPEN_PENDING`, checks all mandatory targets + generation + `RecoveryReadyAck`, opens only on full valid reopen without resurrecting revoked/deleted records or resetting to genesis.
10. **Criterion 10 — Budget, Launch Gates & Integrated Regression:** 6-line budget `3000 RUB` passes, `3001 RUB` fails, AI/API + taxes + legal separate; launch gates remain `NOT_READY` (`FUNCTIONAL_RUNTIME_READY` vs `PRODUCTION_OR_PILOT_NOT_READY`); DEV-20/21/22 regressions pass.

## 3. Preserved Deferred Scope & Blockers

- `B22-01 = RESOLVED`, `B22-02 = RESOLVED` (must never regress).
- `F14-01 = DEFERRED_TO_LATER_FUNCTIONAL_TEST`
- `F14-02 = DEFERRED_TO_LATER_FUNCTIONAL_TEST`
- `F17-02 = DEFERRED_TO_LATER_FUNCTIONAL_TEST`
- `F17-01 = DEFERRED_TO_STANDARD`
- `GUI_NOT_RUN = true`, `audit_2 = NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready = false`, `achieved_level = NONE`.
- Never edit `Cargo.lock`, `vendor/`, `docs/d2/v2/`, `docs/development/DEV-10..11/migrations/*.sql`, or `main`.

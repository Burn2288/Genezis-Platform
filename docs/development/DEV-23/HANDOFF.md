# DEV-23 ENGINEERING HANDOFF — CORE RUNTIME & OPERATIONAL COMMANDS

**Status:** `READY_FOR_DEV_23_AUDIT`  
**Roadmap Scope:** Task №18 (`FC-CORE-ARCH`, `FC-OPS-BUDGET`, `FC-OPS-LAUNCH-GATES`, `FC-DATA-RESTORE`) at `FUNCTIONAL_TEST`  
**Audit 2:** `NOT_REQUIRED_FOR_FUNCTIONAL_TEST`  
**Governance Flags:** `engineering_progress=100`, `criteria=10/10 PASS`, `production_ready=false`, `achieved_level=NONE`, `GUI_NOT_RUN=true`

---

## 1. Authoritative Git & CI References

| Artifact / Ref | Commit SHA | Tree SHA | Notes |
|---|---|---|---|
| **Base Delivery (`DEV-22-CORRECTION-R1`)** | `97e1954dd9d0874bed5e88a66bd7d52f65621033` | `fa9e50896f542aba233f31a1992d6cbf8119d3aa` | Exact accepted base (`DEV-22-R1` audit: `704eeb06128b78646403444a88744b6e133a9a58`) |
| **Protected `main` (CI Control Ref)** | `6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e` | `d301492afc437a58569fed40268efa3f147c8652` | Unchanged (`git rev-parse origin/main == 6a2ad0d6...`) |
| **Tested Source (`S23`)** | `d16b3fee162fceb3731964632d580b24750c9682` | `9ed93322e62df30f98ca4b79fc6e0a4ff187b33d` | Verified end-to-end on GitHub Actions CI run `47586217994` |
| **Working Branch** | `dev/dev-23-core-runtime-operations` | — | Post-Tested-Source commits contain strictly archived CI evidence & docs only (no self-SHA embedded) |

- **Passing GitHub Actions Run:** `https://github.com/Burn2288/Genezis-Platform/actions/runs/47586217994` (`run_label=dev23-functional-04`, `mode=functional`)
- **Passing Artifact:** `genezis-ci-functional-dev23-functional-04-47586217994-1`
- **Archived Safe Evidence:**
  - `docs/development/DEV-23/stream-10/results/functional-04/CI_RUN_MANIFEST.json`
  - `docs/development/DEV-23/stream-10/results/functional-04/RESULT_SUMMARY.json`
  - `docs/development/DEV-23/stream-10/results/functional-04/functional.stdout.txt`
  - `docs/development/DEV-23/stream-10/RUN_SUMMARY.md`
- **Prior Unsuccessful CI Attempts (preserved transparently in `RUN_SUMMARY.md`):**
  - `dev23-functional-01` (`47584219251`, `5a65f0e25a425b7dca21dd71cb947bb701f48f43`): `FAILED` at `unit-core` (`failure_class=ValueError`); resolved by adding bounded `DIAG_TAG_RE` diagnostic classification in `run_functional.py`.
  - `dev23-functional-02` (`47585208218`, `7f0697abd90c4ab2d00d3db1cd8b43917ea8aba4`): `FAILED` at `unit-core` (`E0716_main.rs_1330`); resolved by binding temporary `Vec<OsString>` locals in `apps/core/src/main.rs` tests.
  - `dev23-functional-03` (`47585573675`, `12f0513b4a8438068154688c968b34c72a75a2ed`): `FAILED` at `build-functional` (`E0599`, missing `sqlx::ConnectOptions` import in `crates/runtime/tests/dev23_functional.rs:387`, after passing `unit-core`, `unit-core-ops`, `regression-dev20-22`, `build-core`); resolved in `d16b3fee162fceb3731964632d580b24750c9682`.

---

## 2. Ten Functional Criteria Results (`47586217994`, `dev23-functional-04`)

All builds ran with pinned Rust `1.85.0 --locked` (`ZERO` edits to `Cargo.lock` or `vendor/`) and verified `unit-core` (`cargo +1.85.0 test -p genezis-core --locked`), `unit-core-ops` (`cargo +1.85.0 test -p genezis-runtime --lib core_ops --locked`), `regression-dev20-22` (`support_tickets::`, `op_case::`, `privacy::`), `build-core`, `build-functional`, and isolated TLS `postgres:16.8-alpine` + non-root (`10001:10001`) `debian:trixie-slim` functional probe execution (`183.84s`):

| # | Criterion | Status | Observed Verification |
|---|---|---|---|
| **01** | Build & Release Artifacts | **PASS** | Compiled `genezis-core` (`--locked`); built signed `rel-dev23-v1`, `rel-dev23-v2` (schema 2, rollback-compatible), and `rel-dev23-v3` (schema 3, rollback-incompatible) with real SHA-256 over binary/static/migrations/manifest & Ed25519 signatures; verified `artifact verify --release-root` & `artifact compatibility`; confirmed exit `78` (`RELEASE_INVALID`) on 1-byte tampered binary/static payload & unprovisioned trusted context fail-closed boundary. |
| **02** | Blank-DB Installation | **PASS** | Confirmed default `postgres` DB had `0` public tables prior to install; executed `genezis-core config install` over TLS `verify-full` with Ed25519 `InstallationPermit` under exclusive PG advisory lock `0x4745_4E45_5A49_5301`; verified all 9 operational tables (`8` Phase 0 tables + `recovery_control`), `bootstrap_metadata='INSTALLED'`, `config_revision(1, 'ACTIVE')`, `active_config=1`, `config_audit='INSTALL'`, `installation_permit_consumption` consumed once; confirmed ZERO Tenant Session / Owner Grant / OP Session / OP JIT authority created; confirmed repeat permit rejected without DB mutation. |
| **03** | Operational Migrations | **PASS** | Executed read-only `genezis-core migrate plan` (DB unchanged), denied `INSTALLER`/`TENANT_SESSION` authority (`78`), executed `genezis-core migrate apply` with OP `ConfigMigrate` `--auth-fd` under exclusive advisory lock `0x4745_4E45_5A49_5302`, verified `genezis-core migrate status`, and verified repeat `migrate apply` returns `no_op: true` (`applied_count: 0`) with no extra DDL. |
| **04** | Actual Core Serve & HTTP/1.1 | **PASS** | Spawned real `genezis-core serve` OS subprocesses (`--mode all`, `--mode ingress`, `--mode worker`); executed loopback TCP HTTP/1.1 requests: `GET /health/live` -> `200`, `GET /health/ready` -> `200`, `GET /app/` & `GET /app/assets/app.js` -> `200` static fixture, `GET /app/assets/missing.js` -> `404` JSON, `POST /v2/contracts/dev09.fixture.absent.v1` -> `404` JSON (no SPA fallback), `POST /v2/contracts/dev09.fixture.echo.v1` without valid adapter token -> denied JSON, and with `X-Contract-Manifest: 2` + valid `X-Functional-Session-Token` -> `200` executing real `RegistryCandidate`/`Dispatcher::dispatch_core_ops_functional`. |
| **05** | Unified Readiness & Genesis | **PASS** | Verified `DOC-P04` `evaluate_readiness` across `ProductStartup`, `ProductIngress`, `WorkerAdmission`, `OpEntry`, and `BootstrapAdmission`; confirmed `Genesis` opens without `RecoveryReadyAck`; verified worker mode blocks `/app/` and `/v2/` ingress; verified invalid config / mode mismatch / DB clock skew `> 2s` / closed barriers deny readiness across all surfaces. |
| **06** | Graceful Shutdown & No External Effects | **PASS** | Sent real POSIX `SIGTERM` to live `genezis-core serve` child process -> observed clean shutdown drain (`exit 0`), `external_effects_enabled=false`, admission/lease closure during drain, `UNKNOWN` preservation, and representative CLI error exit codes (`64`, `69`, `75`, `78`) plus drain-timeout `EXIT_TEMPFAIL=75` check. |
| **07** | Native Configuration (`CONFIG-NATIVE-V1`) | **PASS** | Served `0600` Unix socket via `--config-socket`; ran real CLI `config read|status|propose|apply|activate` with `0600` private request/auth files: confirmed `read`/`propose` leave `active_config=1`; rejected `TENANT_SESSION` (`78`); static `apply` recorded `PENDING_RESTART`; restarted `serve` confirming startup NEVER auto-activates `PENDING_RESTART`; rejected reused receipt; separate fresh OP `activate` (`OP_SESSION`, `OP_CASE`, `JIT`, independent approval, fresh `<=120s` proof) promoted v2 `ACTIVE`. |
| **08** | Release Switch & Compatible Rollback | **PASS** | Executed `genezis-core release switch --action prepare|execute` (`v1 -> v2`, `CONFIRMED`, atomic `HostReleasePointer`, durable `HostSwitchJournal`) & `release status`; verified compatible rollback (`v2 -> v1` -> `CONFIRMED`); rejected incompatible rollback (`v3 -> v1`, exit `78`, pointer preserved); tested `--simulate-crash` creating `UNKNOWN` journal that blocked repeat switch without altering host pointer. |
| **09** | Post-Cold Restore & Recovery Barriers | **PASS** | Reused DEV-22-R1 `privacy::restore` + `quorum` (`B22-01` & `B22-02` closed invariants intact) via `genezis-core recovery restore|reopen|status`; confirmed `RESTORE_LOCKED` (`fence >= 1`, `cold_restore_ever_started=true`) forces live `serve` `/health/ready` & `/v2/contracts/...` to `503 NOT_READY`; verified `--reset-to-genesis` denied (`78`); verified missing/stale `SignedRecoveryReadyAck` keeps readiness closed; verified full valid `reopen` opens post-cold readiness while suppressed deleted/revoked grants remain revoked and cold receipts are rejected for `ConfigApply`/`OP_CASE`/tenant authority. |
| **10** | Operations Budget, Launch Gates & Regressions | **PASS** | Executed `genezis-core ops budget`: 6-line infra baseline (`compute 1400 + storage 400 + backup 250 + diagnostics 200 + domain 150 + reserve 600 = 3000 RUB`) -> `within_cap: true` (`exit 0`); `3001 RUB` -> `within_cap: false` (`exit 78`); AI/API, taxes, and legal accounted separately without reducing infra total. Executed `genezis-core ops launch-gates`: distinct `FUNCTIONAL_RUNTIME_READY` vs `PRODUCTION_OR_PILOT_NOT_READY` (`NOT_READY` across all 7 real launch gates). Confirmed DEV-20/21/22 regressions & `apps/core/tests/cli.rs` pass. |

---

## 3. Executed Core Commands & Transport Probes

- **CLI binaries built & invoked directly as OS subprocesses:**
  - `genezis-core --help | --version`
  - `genezis-core artifact verify --manifest release.json ... [--release-root ...]`
  - `genezis-core artifact compatibility --release ... --current-schema ... [--from-release ...]`
  - `genezis-core config install --config ... --release ... --permit ... --db-ref-env ... --sslrootcert ...`
  - `genezis-core config read|status|propose|apply|activate [--socket ...] --request-fd ... --auth-fd ... [--db-ref-env ...]`
  - `genezis-core migrate plan|apply|status --release ... --db-ref-env ... [--auth-fd ...] --sslrootcert ...`
  - `genezis-core serve --mode all|ingress|worker ... --listen 127.0.0.1:<port> [--recovery-state ...] [--functional-session-adapter ...] [--config-socket ...]`
  - `genezis-core release switch --action prepare|execute ... [--simulate-crash]` & `genezis-core release status ...`
  - `genezis-core recovery restore|reopen|status --state ... [--snapshot ...] [--ack ...] [--ext-control ...] [--reset-to-genesis]`
  - `genezis-core ops budget --input ...` & `genezis-core ops launch-gates --input ...`
- **Loopback HTTP/1.1 probes executed via `TcpStream`:**
  - `GET /health/live`, `GET /health/ready`, `GET /app/`, `GET /app/assets/app.js`, `GET /app/assets/missing.js`, `GET /app/../release.json`, `POST /v2/contracts/dev09.fixture.absent.v1`, `POST /v2/contracts/dev09.fixture.echo.v1` (both without valid adapter token and with `X-Contract-Manifest: 2` + `X-Functional-Session-Token`).

---

## 4. Protected Paths, Swarm Roster & Preserved Governance Boundaries

- **Protected paths unchanged since `97e1954dd9d0874bed5e88a66bd7d52f65621033`:** `Cargo.lock`, `vendor/`, frozen `docs/d2/v2/`, `docs/development/DEV-10/migrations/*.sql`, `docs/development/DEV-11/migrations/*.sql`, and `main` (`6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e`).
- **Closed blockers preserved:** `B22-01 = RESOLVED`, `B22-02 = RESOLVED`.
- **Preserved deferred requirements (NOT marked PASS, NOT implemented in DEV-23):**
  - `F14-01 = DEFERRED_TO_LATER_FUNCTIONAL_TEST`
  - `F14-02 = DEFERRED_TO_LATER_FUNCTIONAL_TEST`
  - `F17-02 = DEFERRED_TO_LATER_FUNCTIONAL_TEST`
  - `F17-01 = DEFERRED_TO_STANDARD`
- **Synthetic adapters & boundaries:** Functional tests use synthetic test release signing seeds, synthetic installation permit/OP auth envelopes, loopback HTTP listener (`127.0.0.1`), `external_effects_enabled = false`, synthetic functional session adapter token, synthetic privacy/cold-restore fixtures, and an isolated TLS `postgres:16.8-alpine` container. Live Telegram provider, public deployment, real Mini App, real procurement, and production failover remain strictly unexecuted.
- **Swarm roster (`GENEZIS-Platform ROOT + S1-S10`):** Only the existing 10 streams `s1`–`s10` executed work on exclusive physical files; no 11th stream, nested swarm, or child AI agents were created.

---

**Next step awaits Главный аудитор №8 (`DEV-23` audit); DEV-24, Mini App, and `main` merge remain stopped pending explicit acceptance and authorization.**

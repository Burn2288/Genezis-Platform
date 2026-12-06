# DEV-24 Stream 1 Notes — Transaction Kernel Seam & DEV-01..09 / DEV-23 Entrypoint Map

- **Stream:** `s1` (Wave 1)
- **Base commit:** `a554074b13fe8578e610a88eef100fa71bcc2469` (`origin/dev/dev-24-core-functional-integration`)
- **Wave 1 owned files:**
  - `crates/runtime/src/postgres/unit_of_work.rs`
  - `docs/development/DEV-24/stream-1/NOTES.md`

---

## 1. Kernel Transaction Seam (`crates/runtime/src/postgres/unit_of_work.rs`)

- Preserved `UnitOfWork::begin_isolated(...)` under `#[cfg(all(feature = "dev07-isolated-harness", debug_assertions, target_os = "linux"))]` and `require_product_transaction_authority()` completely intact (fail-closed `AuthorityUnavailable`).
- Extracted private `#[cfg(target_os = "linux")] async fn begin_internal(connection, deadline)` executing:
  1. `BEGIN ISOLATION LEVEL READ COMMITTED`
  2. `SET LOCAL search_path=pg_catalog`
  with automatic rollback on failure and shared `TransactionBinding` / `Obligations` / `StorageAwait` cancellation poison guarantees.
- Added `#[cfg(target_os = "linux")] pub(crate) async fn begin_core_ops_functional(connection: PostgresConnection, deadline: Instant) -> Result<Self, TransactionError>` delegating to `begin_internal(...)` so release-built `genezis-core` (`--release --bin genezis-core --locked`) can open real PostgreSQL `IdentityUnitOfWork` transactions for `B23-04` Part 1 (`BootstrapAdmission`) and Part 2 (`WorkerAdmission`) without weakening production authority boundaries.

---

## 2. DEV-01..09 & DEV-23 Entrypoint Map for DEV-24 Journey A & J

### A. Foundational DEV-01..09 Runtime Entrypoints

| Milestone | Module / Crate Path | Entrypoint / Surface | Role in DEV-24 Journey A & J |
|---|---|---|---|
| **DEV-01** | `crates/runtime/src/config/mod.rs` | `config::from_bytes`, `StaticConfig::assert_process_mode`, `external_effects_enabled` | Static config validation in `genezis-core config install` and `genezis-core serve` (enforces `external_effects_enabled == false`, mode match). |
| **DEV-02** | `crates/runtime/src/release_authorization/mod.rs` | `TrustedIssuerRegistry::from_trusted_json`, `release_authorization::verify` | Ed25519 `ReleaseAuthorization` verification against external trust registry and UTC window. |
| **DEV-03** | `crates/runtime/src/release_integrity/mod.rs`, `release_verification/mod.rs` | `verify_integrity`, `verify_release` | Closed `ReleaseManifest` (17 fields), payload SHA-256 verification, canonical `MigrationPlan` digest. |
| **DEV-04** | `crates/runtime/src/release_filesystem/mod.rs`, `release_filesystem_verification/mod.rs` | `read_snapshot_rejecting`, `verify_filesystem_release_rejecting` | Linux `openat2` (`BENEATH \| NO_SYMLINKS \| NO_XDEV`) FD-anchored snapshot materialization. |
| **DEV-05** | `crates/runtime/src/installed_release_verifier/mod.rs` | `verify_installed_release`, `verify_installed_release_identity` | Root `0600` `/etc/genezis/release-verifier/context.json` custody verifier (`artifact verify` without `--release-root` & `artifacts::verify_with_trusted_context`). |
| **DEV-06** | `crates/runtime/src/secret_resolver/`, `effective_config/`, `config_snapshot/` | `secret_resolver`, `effective_config`, `config_snapshot` | Private secret resolution, effective config snapshot generation, zero secret echoing. |
| **DEV-07** | `crates/runtime/src/postgres/{mod.rs,startup.rs,unit_of_work.rs,transaction_audit.rs}` | `PostgresConnection`, `UnitOfWork::{begin_isolated, begin_core_ops_functional, run, commit, commit_session, commit_mfa, rollback}` | TLS PostgreSQL connection kernel, `READ COMMITTED` + `search_path=pg_catalog`, obligation/receipt-bound commits, cancellation socket destruction. |
| **DEV-08/09** | `crates/runtime/src/command_dispatch/{mod.rs,policy.rs,registry.rs,execution.rs,dispatcher.rs}` | `RegistryCandidate`, `Dispatcher::from_snapshot`, `dispatch_core_ops_functional`, `dispatch_identity_bootstrap` | Closed command registry and server dispatcher backing `POST /v2/contracts/{childID}` (`dev09.fixture.echo.v1`) and real `BootstrapAdmission` (`B23-04` Part 1). |

### B. DEV-23 Core Operations Entrypoints (`crates/runtime/src/core_ops` & `apps/core/src/main.rs`)

| Subsystem | Module & Key Rust Entrypoints | `genezis-core` CLI Command | Journey A / J Role |
|---|---|---|---|
| **Artifacts (`s1`)** | `core_ops::artifacts::{create_signed_test_release, verify_release_bundle, verify_with_trusted_context, check_release_compatibility}` + `core_ops::{cli_artifact_verify_bundle, cli_artifact_compatibility}` | `genezis-core artifact verify --manifest release.json --authorization AUTH --release-trust TRUST [--release-root DIR]`<br>`genezis-core artifact compatibility --release DIR --current-schema N [--from-release ID]` | Journey A: create/verify signed `--release genezis-core` bundle; tamper rejection (`78`); schema/rollback compatibility verification. |
| **Install (`s2`)** | `core_ops::install::{PHASE0_SQL, SignedInstallationPermit, execute_blank_db_install, build_pg_connect_options}` + `core_ops::cli_config_install` | `genezis-core config install --config CFG --release DIR --authorization AUTH --release-trust TRUST --permit FILE --db-ref-env ENV [--sslrootcert CA]` | Journey A: blank TLS PostgreSQL 16.8 install, 8 Phase 0 tables + `recovery_control`, single-use permit consumption, zero Tenant/OP/JIT authority created. |
| **Migrate (`s3`)** | `core_ops::migrate::{migrate_plan, migrate_apply, migrate_status, parse_migrate_auth_json}` + `core_ops::cli_migrate` | `genezis-core migrate plan\|apply\|status --release DIR --db-ref-env ENV [--auth-fd FD_OR_FILE] [--target-schema N] [--sslrootcert CA] [--op-authority-store FILE]` | Journey A: read-only `plan`/`status`, OP-authorized transactional `apply` under advisory lock (`0x4745_4E45_5A49_5302`), idempotent repeat no-op. |
| **Serve (`s4`, `s1`)** | `core_ops::cli_serve(CliServeParams)` -> `core_ops::http_server` (`BoundHttpServer`) | `genezis-core serve --mode ingress\|worker\|all --config CFG --release DIR --release-authorization AUTH --release-trust TRUST [--listen 127.0.0.1:PORT] [--db-ref-env ENV] [--sslrootcert CA] [--recovery-state FILE --recovery-trust FILE] [--op-authority-store FILE] [--deployment-id ID] [--functional-session-adapter FILE] [--config-socket SOCK]` *(Wave 2 adds `--bootstrap-secrets-dir`, `--byob-custody-root`)* | Journey A, B..I, J: live `--release genezis-core` OS subprocess serving `/health/live`, `/health/ready`, `/app/`, `/v2/contracts/{childID}`, plus DEV-24 `POST /v2/bootstrap/admit` and `POST /internal/worker/admit`, and clean POSIX `SIGTERM` drain. |
| **Readiness & Shutdown (`s5`)** | `core_ops::readiness::{EXIT_OK..EXIT_CONFIG, ProcessMode, AdmissionSurface, RecoveryMode, RecoverySnapshot, ReadinessInputs, evaluate_readiness, install_shutdown_handlers, ShutdownCoordinator}` | Unified server predicate across `serve`, `/health/ready`, `/v2/contracts/*`, `/v2/bootstrap/admit`, `/internal/worker/admit`, and `--config-socket` (`OpEntry`). | Journey A, B..I, J: unified `DOC-P04` gate (`Genesis` vs `PostCold`), `>2s` clock skew denial, `RESTORE_LOCKED`/`REOPEN_PENDING` closure, `SIGTERM` drain (`SHUTTING_DOWN_DRAIN`), `UNKNOWN` preservation. |
| **Native Config (`s6`)** | `core_ops::config_native::{ConfigNativeOp, FdOrPath, execute_native_config_client}` + `core_ops::cli_config_native` | `genezis-core config read\|status\|propose\|apply\|activate [--socket SOCK] --request-fd FD_OR_FILE --auth-fd FD_OR_FILE [--out-fd FD_OR_FILE] [--db-ref-env ENV] [--sslrootcert CA] [--op-authority-store FILE]` | Journey J: `CONFIG-NATIVE-V1` over `0600` Unix domain socket + private FDs; read-only `Read`/`Propose`, `PENDING_RESTART` on static `Apply`, fresh OP/JIT/approval/proof on `Activate`. |
| **Release Controller (`s7`)** | `core_ops::release_controller` + `core_ops::{cli_release_switch, cli_release_status}` | `genezis-core release switch --action prepare\|execute --releases-root DIR --pointer FILE --journal FILE --lock FILE --target-release ID --current-schema N --auth-fd FD_OR_FILE [--op-authority-store FILE] [--trust TRUST] [--operation-id ID]`<br>`genezis-core release status --journal FILE --pointer FILE --lock FILE` | Journey J: `RELEASE-SWITCH-V1` under host lock (`75`), `HostSwitchJournal` + atomic `HostReleasePointer`, compatible switch/rollback, incompatible rollback denial (`78`), `UNKNOWN`/terminal non-repeat. |
| **Restore & Budget (`s8`)** | `core_ops::restore_budget::{verify_authoritative_recovery_state, MONTHLY_INFRA_CAP_RUB, ...}` + `core_ops::{recovery_projection_to_snapshot, cli_recovery, cli_ops_budget, cli_ops_launch_gates}` | `genezis-core recovery restore\|reopen\|status --state FILE [--snapshot FILE] [--ack FILE] [--ext-control FILE] [--recovery-trust FILE] [--recovery-auth-fd FD_OR_FILE] [--deployment-id ID]`<br>`genezis-core ops budget --input JSON`<br>`genezis-core ops launch-gates --input JSON` | Journey I & J: `DEV-22-R1` restore integration (`B22-01`/`B22-02` preserved), `RecoveryReadyAck` verification, 6-line `3000`/`3001` RUB budget cap, independent launch gates (`PRODUCTION_OR_PILOT_NOT_READY`). |

---

## 3. Wave 2 Handoff Preview (`s1`)

In Wave 2 (after `s2`, `s4`, `s5` land `bootstrap_bridge`, `worker_bridge`, and `http_server` endpoints), `s1` will extend `crates/runtime/src/core_ops/mod.rs` and `apps/core/src/main.rs` with `--bootstrap-secrets-dir ABS_DIR` and `--byob-custody-root ABS_DIR` on `genezis-core serve` while preserving all existing CLI contracts and `apps/core/tests/cli.rs` assertions.

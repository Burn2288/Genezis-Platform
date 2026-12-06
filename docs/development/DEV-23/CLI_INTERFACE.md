# DEV-23 `genezis-core` CLI Interface (`CLI_INTERFACE.md`)

Authoritative command, flag, private FD/env input, JSON output, and exit-code contract for `genezis-core` (`apps/core/src/main.rs` + `crates/runtime/src/core_ops/mod.rs`).

## 1. Shared Security & Exit Code Rules

- **No secrets or DSNs in CLI argv:** PostgreSQL DSNs are passed strictly via the environment variable named by `--db-ref-env <ENV_NAME>` (alphanumeric + `_`, never a `postgresql://` string). OP auth envelopes, Cold Recovery signed operation auth tokens, and request payloads are passed via `--auth-fd` / `--recovery-auth-fd` / `--request-fd` (`<fd >= 3>` or a `0600` regular non-symlink file path).
- **Authoritative verification stores (DEV-23-CORRECTION-R1):**
  - `--op-authority-store ABS_FILE`: persisted `0600` DEV-21 `OpAuthorityStore` used for live server-side verification (`OpSession` -> `OpCase` -> `JitGrant` -> independent `OpApproval` -> `OpMutationReceipt` -> single-use `OpProof`) on `config`, `migrate apply`, `release switch`, and `serve` (`--config-socket` / `POST /v2/op/entry`).
  - `--recovery-trust ABS_FILE`: independent `ColdRecoveryTrustRegistry` (`GENEZIS_COLD_RECOVERY_CONTROL_V1`) required for authoritative recovery readiness (`serve` with `--recovery-state`) and all `recovery restore|reopen|status` operations.
  - `--recovery-auth-fd FD_OR_FILE`: private FD (`>= 3`) or `0600` file containing a domain-separated Ed25519 `SignedRecoveryOperationAuth` (`GENEZIS_COLD_RECOVERY_AUTH_V1`) verified against `--recovery-trust` on `recovery restore|reopen`.
  - `--deployment-id ID`: optional deployment identifier override verified against config/bundle/trust.
- **Path hygiene:** All `ABS_*` flags require normalized absolute POSIX paths (`/a/b`, no `..`, no `.`, no `\\`, no trailing `/`, no control chars). Malformed/unknown/duplicate/non-UTF8 flags exit `64` with fixed stderr (`genezis-core: unsupported arguments; see genezis-core --help.\nNo startup was performed.\n`) without echoing arguments.
- **Exit codes (sysexits):**
  - `0` (`EXIT_OK`): Success / clean `SIGTERM` or `SIGINT` shutdown
  - `64` (`EXIT_USAGE`): Usage / malformed CLI arguments
  - `69` (`EXIT_UNAVAILABLE`): Missing/unavailable dependency (DB connect, missing `--db-ref-env`, socket unavailable, missing auth FD, missing `--op-authority-store` on direct-DB `config`, `OP_ENTRY_NOT_READY`, non-Linux host)
  - `70` (`EXIT_SOFTWARE`): Internal software or SQL execution invariant failure
  - `75` (`EXIT_TEMPFAIL`): Exclusive lock contention (install, migrate, config, release) or shutdown drain timeout
  - `78` (`EXIT_CONFIG`): Invalid config, release manifest/signature/trust, compatibility/rollback denial, authority denial (`INSTALLER`/`TENANT_SESSION`/missing or replayed OP proof/missing `--op-authority-store` on `migrate apply` or `release switch`/missing or invalid `--recovery-trust` or `--recovery-auth-fd`), checksum mismatch, genesis reset denial, or budget over 3000 RUB cap

---

## 2. Information & Legacy Compatibility Commands

- `genezis-core --help | -h`: prints help text containing `"Usage: genezis-core --help | --version"` and `"readiness are not implemented"`, exits `0`.
- `genezis-core --version | -V`: prints `"genezis-core <version>\n"`, exits `0`.
- Legacy 5-flag `genezis-core serve --mode ... --config ... --release ... --release-authorization ... --release-trust ...` (without DEV-23 runtime flags): preserves DEV-07 fail-closed startup prerequisite path.

---

## 3. Operational Commands

### 3.1 `artifact verify`
```text
genezis-core artifact verify \
  --manifest release.json \
  --authorization NORM_PATH \
  --release-trust ABS_FILE \
  [--release-root ABS_DIR]
```
- Without `--release-root`: calls `installed_release_verifier::verify_installed_release` -> prints `RELEASE_VALID\n` (`0`) or stderr `genezis-core: RELEASE_INVALID\n` (`78`).
- With `--release-root`: calls `core_ops::artifacts::verify_release_bundle` (actual SHA-256 over binary/static/migrations/manifest + Ed25519 signature + trust) -> prints `VerifiedBundleSummary` JSON (`0`) or safe error code (`78`/`69`).

### 3.2 `artifact compatibility`
```text
genezis-core artifact compatibility \
  --release ABS_DIR \
  --current-schema N \
  [--from-release ID]
```
- Calls `core_ops::artifacts::check_release_compatibility` -> prints `CompatibilityReport` JSON (`0`) or safe error (`78`).

### 3.3 `config install`
```text
genezis-core config install \
  --config ABS_CFG \
  --release ABS_DIR \
  --authorization NORM_PATH \
  --release-trust ABS_TRUST \
  --permit ABS_FILE \
  --db-ref-env ENV_NAME \
  [--sslrootcert ABS_FILE]
```
- Executes blank-DB Phase 0 install under advisory lock `0x4745_4E45_5A49_5301` (`PgSslMode::VerifyFull` when `--sslrootcert` is provided).
- Prints `InstallOutcome` JSON (`state: "INSTALLED"`, `phase0_tables_created: 9`, `authority_created: { tenant_session: false, owner_grant: false, op_session: false, op_jit: false }`).
- Repeat permit or non-blank DB exits `78` without mutating DB; lock contention exits `75`.

### 3.4 `config read|status|propose|apply|activate`
```text
genezis-core config read|status|propose|apply|activate \
  [--socket ABS_SOCK] \
  --request-fd FD_OR_FILE \
  --auth-fd FD_OR_FILE \
  [--out-fd FD_OR_FILE] \
  [--db-ref-env ENV_NAME] \
  [--sslrootcert ABS_FILE] \
  [--op-authority-store ABS_FILE]
```
- At least one of `--socket` (`0600` Unix socket served by `serve --config-socket --op-authority-store ...`) or `--db-ref-env` is required.
- When running in direct-DB mode (without `--socket`), `--op-authority-store ABS_FILE` is mandatory (missing store fails closed with exit `69`, `OP_AUTHORITY_STORE_REQUIRED`). When running over `--socket`, the `serve` process verifies OP authority against its `--op-authority-store` AND evaluates `AdmissionSurface::OpEntry` (returning exit `69`, `OP_ENTRY_NOT_READY` when readiness is closed).
- `--request-fd` contains `ConfigNativeRequest` JSON (`op`, `request_id`, `target`, `parent_version`, optional `candidate_config`, optional `candidate_digest`, optional `apply_receipt_id`).
- `--auth-fd` (`fd >= 3` or `0600` file) contains `NativeOpAuthEnvelope` JSON (`auth_kind: "OP_SESSION"`, `principal_id`, `op_session_id`, `op_session_secret`, `op_case_id`, `jit_grant_id`, `independent_approval_id`, `proof_id`, `fresh_intent_proof_ts`, `bound_*`, `original_request_receipt_id`). Every operation is verified server-side against `OpAuthorityStore` via `core_ops::authority_port::verify_and_consume_op_operation` (mutating `apply`/`activate` consume single-use `OpProof`).
- `config status` accepts `op: "Status"` or `op: "Read"`; `propose`/`apply`/`activate` must match their respective `op`.
- Writes redacted `ConfigNativeResponse` JSON to `--out-fd` (if given) and stdout (unless `--out-fd 1`). Never echoes auth/session/JIT/proof secrets.

### 3.5 `migrate plan|apply|status`
```text
genezis-core migrate plan|apply|status \
  --release ABS_DIR \
  --db-ref-env ENV_NAME \
  [--auth-fd FD_OR_FILE] \
  [--target-schema N] \
  [--sslrootcert ABS_FILE] \
  [--op-authority-store ABS_FILE]
```
- Defaults `--target-schema` from `<release>/release.json` (`migration_target`/`schema_version`) when omitted; scans `<release>/migrations/*.sql` (ignoring helper `phase0.sql`).
- `plan` (read-only): prints `MigrationPlanReport` JSON `{ current_version, target_version, pending }`.
- `apply`: requires BOTH `--auth-fd` (`fd >= 3` or `0600` file) AND `--op-authority-store ABS_FILE` (missing either fails closed with exit `78`). `--auth-fd` contains `MigrateAuth` JSON (`principal_id`, `op_session_id`, `op_session_secret`, `op_case_id`, `jit_id`, `approval_id`, `proof_id`, `original_request_receipt_id`, `deployment_id`, opaque non-DSN `maintenance_db_ref`, secondary `operation_scope: "ConfigMigrate"`). Acquires advisory lock `0x4745_4E45_5A49_5302` (`75` on contention) BEFORE consuming single-use `OpProof` on the authoritative DB UTC clock, verifies applied checksums (`78` on mismatch), applies pending transactional migrations, and prints `MigrationApplyReport` JSON (`no_op: true, applied_count: 0` on repeat when up-to-date). Rejects `INSTALLER`, `TENANT_SESSION`, revoked/expired/replayed/wrong-deployment credentials with exit `78`.
- `status` (read-only): prints `MigrationStatusReport` JSON `{ current_version, target_version, in_progress, compatible, last_error_code }`.

### 3.6 `serve` (DEV-23 Runtime Mode)
```text
genezis-core serve \
  --mode ingress|worker|all \
  --config ABS_CFG \
  --release ABS_DIR \
  --release-authorization NORM_PATH \
  --release-trust ABS_TRUST \
  --db-ref-env ENV_NAME \
  [--listen 127.0.0.1:PORT] \
  [--sslrootcert ABS_FILE] \
  [--recovery-state ABS_FILE] \
  [--recovery-trust ABS_FILE] \
  [--op-authority-store ABS_FILE] \
  [--deployment-id ID] \
  [--functional-session-adapter ABS_FILE] \
  [--config-socket ABS_SOCK]
```
- Ordered startup:
  1. Parse & validate `StaticConfig` (`78` on error).
  2. Assert `--mode == config.process_mode` and `external_effects_enabled == false` (`78` on mismatch).
  3. Verify release bundle SHA-256 + Ed25519 authorization & trust (`78` on tamper); verify optional `--deployment-id` against config & bundle (`78` on mismatch).
  4. Resolve `--db-ref-env` and connect TLS PostgreSQL (`69` on error).
  5. Check `migrate_status`, DB clock skew (`abs <= 2s`), and `load_active_config_for_startup` (NEVER auto-activates `PENDING_RESTART`).
  6. Load initial authoritative recovery state: when `--recovery-state` is supplied, strictly verifies `RecoveryControlStore` against `--recovery-trust` via `restore_budget::verify_authoritative_recovery_state` (zero raw `RecoverySnapshot`/`RecoveryProjection` JSON fallback; missing/invalid `--recovery-trust` fails closed with `unverified_fail_closed()`). When omitted, reads DB `recovery_control`.
  7. Start live DB readiness probe worker (`LiveDbReadinessObservation`: live DB connectivity, schema compatibility, DB clock skew, and `recovery_control.cold_restore_ever_started` cross-check so swapping a Genesis file after cold restore fails closed) and wire `LiveReadinessState::with_authoritative_sources(...)`.
  8. Evaluate `AdmissionSurface::ProductStartup` and record the verdict in `ServeOutcome.startup_readiness`.
  9. Optionally bind `0600` Unix socket at `--config-socket` on a dedicated thread serving `CONFIG-NATIVE-V1` via `serve_bound_config_socket_with_gates` enforcing BOTH `--op-authority-store` and `AdmissionSurface::OpEntry`.
  10. Install POSIX `SIGTERM`/`SIGINT` handlers and serve loopback HTTP/1.1 across all unified DOC-P04 admission boundaries:
      - `GET|HEAD /health/live`: liveness (`200 LIVE`, `external_effects_enabled: false`).
      - `GET|HEAD /health/ready`: evaluates `ProductIngress` (`ingress`/`all`) or `WorkerAdmission` (`worker`) dynamically (`200 READY` or `503 NOT_READY` with closed reason codes).
      - `GET|HEAD /app/` (`ingress`/`all`): serves static release assets (traversal/symlink rejected).
      - `POST /v2/contracts/{childID}` (`ingress`/`all`): enforces `AdmissionSurface::ProductIngress` (`503 NOT_READY` when closed), then dispatches through compiled Registry/`Dispatcher`.
      - `POST /v2/op/entry` (`ingress`/`all`): enforces `AdmissionSurface::OpEntry` (`503 NOT_READY` when closed), then verifies active DEV-21 `OP_SESSION` (`op_session_id` + `op_session_secret`, optional `action`) against `--op-authority-store` (`200 OP_ENTRY_ALLOWED`, `401`/`403` on invalid/revoked/expired/wrong-deployment session).
      - `POST /v2/bootstrap/admit` (`ingress`/`all`): enforces `AdmissionSurface::BootstrapAdmission` (`503 NOT_READY` when closed, `200 BOOTSTRAP_ADMISSION_OPEN` when ready with valid non-empty JSON object).
      - `POST /internal/worker/admit` (`worker`/`all`): enforces `AdmissionSurface::WorkerAdmission` (`503 WORKER_ADMISSION_DENIED` when closed or draining) and executes bounded no-effect `event_inbox::model` / `effect_outbox::model` intake under `ShutdownCoordinator::try_acquire_lease_guard()` (`external_effects_enabled: false`, `UNKNOWN` preserved, zero external sends).
- On `SIGTERM`/`SIGINT`, transitions `/health/ready` and all admission endpoints immediately to `503 NOT_READY`, drains in-flight local requests and worker leases, stops and removes `--config-socket`, closes DB pools cleanly, prints `ServeOutcome` JSON (including `startup_readiness`), and exits `0` (`75` on drain timeout).

### 3.7 `release switch` & `release status`
```text
genezis-core release switch \
  --action prepare|execute \
  --releases-root ABS_DIR \
  --pointer ABS_FILE \
  --journal ABS_FILE \
  --lock ABS_FILE \
  --target-release ID \
  --current-schema N \
  --auth-fd FD_OR_FILE \
  --op-authority-store ABS_FILE \
  [--trust ABS_TRUST] \
  [--operation-id ID] \
  [--simulate-crash]

genezis-core release status \
  --journal ABS_FILE \
  --pointer ABS_FILE \
  --lock ABS_FILE
```
- Requires `--op-authority-store ABS_FILE` (missing fails closed with exit `78`, `OP_AUTHORITY_STORE_REQUIRED`).
- Uses exclusive `0600` lockfile (`75` on contention), allowlisted `--releases-root`, `ReleaseSwitchAuth` (`auth_kind: "OP_SESSION"`, verified live against `OpAuthorityStore` on OS `SystemTime::now()`, consuming single-use `OpProof` on `execute`), SHA-256/Ed25519 bundle & compatibility checks (`78` on incompatible rollback with pointer untouched), durable `HostSwitchJournal` (`NotSwitched`/`Confirmed`/`Unknown`), and atomic `HostReleasePointer`.
- `--simulate-crash` (with `--action execute`) stops right after `fsync`ing the `UNKNOWN` journal intent to test repeat-switch refusal without modifying the host pointer.

### 3.8 `recovery restore|reopen|status`
```text
genezis-core recovery restore|reopen|status \
  --state ABS_FILE \
  --recovery-trust ABS_FILE \
  [--recovery-auth-fd FD_OR_FILE] \
  [--snapshot ABS_FILE] \
  [--ack ABS_FILE] \
  [--ext-control ABS_FILE] \
  [--deployment-id ID] \
  [--reset-to-genesis]
```
- `--recovery-trust ABS_FILE` is required for `restore`, `reopen`, and `status` (missing/unverified trust fails closed with exit `78`, `RECOVERY_TRUST_REQUIRED`).
- `status`: strictly verifies `--state` against `--recovery-trust` via `restore_budget::verify_authoritative_recovery_state` (raw `RecoverySnapshot`/`RecoveryProjection` JSON or tampered state fails closed with exit `78`, `RECOVERY_STATE_UNVERIFIED`), then prints `{ projection, snapshot, invariants }` JSON (`0`).
- `--reset-to-genesis`: invokes `RecoveryControlStore::attempt_reset_to_genesis()` and fails closed with exit `78` (`GENESIS_RESET_FORBIDDEN`).
- `restore`: requires `--snapshot ABS_FILE` and `--recovery-auth-fd FD_OR_FILE` containing a signed Ed25519 `SignedRecoveryOperationAuth` (`operation: "restore"`, `target_binding: "<snapshot_id>"`, verified against `--recovery-trust` at OS UTC time). Missing/forged/expired/wrong-op/Installation/Tenant/OP tokens fail closed with exit `78` (`RECOVERY_AUTH_DENIED`). Executes post-cold restore with `case_id` & `lease_id` from the verified auth token, pins ACK trust key to `--recovery-trust`, persists locked state to `--state`, and prints restore JSON (`0`).
- `reopen`: requires `--recovery-auth-fd FD_OR_FILE` containing a signed Ed25519 `SignedRecoveryOperationAuth` (`operation: "reopen"`, matching `case_id` & `lease_id`, `target_binding: "<target_set_sha256>"` or `"<snapshot_id>"`). With `--ack ABS_FILE` verifies mandatory targets + Ed25519 `SignedRecoveryReadyAck` pinned to `--recovery-trust` and transitions to `Normal`; without `--ack` transitions to `ReopenPending` (readiness stays closed).

### 3.9 `ops budget` & `ops launch-gates`
```text
genezis-core ops budget --input ABS_JSON
genezis-core ops launch-gates --input ABS_JSON
```
- `ops budget`: evaluates 6 infra lines against `MONTHLY_INFRA_CAP_RUB = 3000` (keeping `ai_api_rub`, `taxes_rub`, `legal_rub` separate). Prints `BudgetEvaluationReport` JSON; exits `0` when `within_cap == true` (`<= 3000 RUB`) and exits `78` when `within_cap == false` (`> 3000 RUB`).
- `ops launch-gates`: evaluates independent operational launch gates (`operator`, `region`, `provider`, `real_spend`, `real_data`, `pilot_live_admission`, `external_effects`). Prints `LaunchGatesReport` JSON (`functional_runtime_status` vs `pilot_production_status`) and exits `0`.

# DEV-23 `genezis-core` CLI Interface (`CLI_INTERFACE.md`)

Authoritative command, flag, private FD/env input, JSON output, and exit-code contract for `genezis-core` (`apps/core/src/main.rs` + `crates/runtime/src/core_ops/mod.rs`).

## 1. Shared Security & Exit Code Rules

- **No secrets or DSNs in CLI argv:** PostgreSQL DSNs are passed strictly via the environment variable named by `--db-ref-env <ENV_NAME>` (alphanumeric + `_`, never a `postgresql://` string). OP auth envelopes and request payloads are passed via `--auth-fd` / `--request-fd` (`<fd >= 3>` or a `0600` regular non-symlink file path).
- **Path hygiene:** All `ABS_*` flags require normalized absolute POSIX paths (`/a/b`, no `..`, no `.`, no `\\`, no trailing `/`, no control chars). Malformed/unknown/duplicate/non-UTF8 flags exit `64` with fixed stderr (`genezis-core: unsupported arguments; see genezis-core --help.\nNo startup was performed.\n`) without echoing arguments.
- **Exit codes (sysexits):**
  - `0` (`EXIT_OK`): Success / clean `SIGTERM` or `SIGINT` shutdown
  - `64` (`EXIT_USAGE`): Usage / malformed CLI arguments
  - `69` (`EXIT_UNAVAILABLE`): Missing/unavailable dependency (DB connect, missing `--db-ref-env`, socket unavailable, missing auth FD, non-Linux host)
  - `70` (`EXIT_SOFTWARE`): Internal software or SQL execution invariant failure
  - `75` (`EXIT_TEMPFAIL`): Exclusive lock contention (install, migrate, config, release) or shutdown drain timeout
  - `78` (`EXIT_CONFIG`): Invalid config, release manifest/signature/trust, compatibility/rollback denial, authority denial (`INSTALLER`/`TENANT_SESSION`/missing OP proof), checksum mismatch, genesis reset denial, or budget over 3000 RUB cap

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
  [--sslrootcert ABS_FILE]
```
- At least one of `--socket` (`0600` Unix socket served by `serve --config-socket`) or `--db-ref-env` is required.
- `--request-fd` contains `ConfigNativeRequest` JSON (`op`, `request_id`, `target`, `parent_version`, optional `candidate_config`, optional `original_request_receipt_id`).
- `--auth-fd` (`fd >= 3` or `0600` file) contains `NativeOpAuthEnvelope` JSON (`auth_kind: "OP_SESSION"`, `principal_id`, `op_session_id`, `op_case_id`, `jit_grant_id`, `independent_approval_id`, `fresh_intent_proof_ts`, bindings).
- `config status` accepts `op: "Status"` or `op: "Read"`; `propose`/`apply`/`activate` must match their respective `op`.
- Writes redacted `ConfigNativeResponse` JSON to `--out-fd` (if given) and stdout (unless `--out-fd 1`). Never echoes auth/session/JIT secrets.

### 3.5 `migrate plan|apply|status`
```text
genezis-core migrate plan|apply|status \
  --release ABS_DIR \
  --db-ref-env ENV_NAME \
  [--auth-fd FD_OR_FILE] \
  [--target-schema N] \
  [--sslrootcert ABS_FILE]
```
- Defaults `--target-schema` from `<release>/release.json` (`migration_target`/`schema_version`) when omitted; scans `<release>/migrations/*.sql`.
- `plan` (read-only): prints `MigrationPlanReport` JSON `{ current_version, target_version, pending }`.
- `apply`: requires `--auth-fd` (`fd >= 3` or `0600` file) containing `MigrateAuth` JSON (`operation_scope: "ConfigMigrate"`, `auth_fd_verified: true`, opaque non-DSN `maintenance_db_ref`). Rejects `INSTALLER` or `TENANT_SESSION` with exit `78`. Acquires advisory lock `0x4745_4E45_5A49_5302` (`75` on contention), verifies applied checksums (`78` on mismatch), applies pending transactional migrations, and prints `MigrationApplyReport` JSON (`no_op: true, applied_count: 0` on repeat when up-to-date).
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
  [--functional-session-adapter ABS_FILE] \
  [--config-socket ABS_SOCK]
```
- Ordered startup:
  1. Parse & validate `StaticConfig` (`78` on error).
  2. Assert `--mode == config.process_mode` and `external_effects_enabled == false` (`78` on mismatch).
  3. Verify release bundle SHA-256 + Ed25519 authorization & trust (`78` on tamper).
  4. Resolve `--db-ref-env` and connect TLS PostgreSQL (`69` on error).
  5. Check `migrate_status`, DB clock skew (`abs <= 2s`), and `load_active_config_for_startup` (NEVER auto-activates `PENDING_RESTART`).
  6. Load initial recovery snapshot from `--recovery-state` (reloaded dynamically on every probe) or DB `recovery_control`.
  7. Optionally bind `0600` Unix socket at `--config-socket` on a dedicated thread serving `CONFIG-NATIVE-V1`.
  8. Install POSIX `SIGTERM`/`SIGINT` handlers and serve loopback HTTP/1.1 (`/health/live`, `/health/ready`, `/app/`, `/v2/contracts/{childID}` in `ingress`/`all`; health + bounded no-effect worker heartbeat in `worker`).
- On `SIGTERM`/`SIGINT`, transitions `/health/ready` immediately to `503 NOT_READY`, drains in-flight local requests, removes `--config-socket`, prints `ServeOutcome` JSON, and exits `0` (`75` on drain timeout).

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
  [--trust ABS_TRUST] \
  [--operation-id ID] \
  [--simulate-crash]

genezis-core release status \
  --journal ABS_FILE \
  --pointer ABS_FILE \
  --lock ABS_FILE
```
- Uses exclusive `0600` lockfile (`75` on contention), allowlisted `--releases-root`, `ReleaseSwitchAuth` (`auth_kind: "OP_SESSION"`), SHA-256/Ed25519 bundle & compatibility checks (`78` on incompatible rollback with pointer untouched), durable `HostSwitchJournal` (`NotSwitched`/`Confirmed`/`Unknown`), and atomic `HostReleasePointer`.
- `--simulate-crash` (with `--action execute`) stops right after `fsync`ing the `UNKNOWN` journal intent to test repeat-switch refusal without modifying the host pointer.

### 3.8 `recovery restore|reopen|status`
```text
genezis-core recovery restore|reopen|status \
  --state ABS_FILE \
  [--snapshot ABS_FILE] \
  [--ack ABS_FILE] \
  [--ext-control ABS_FILE] \
  [--reset-to-genesis]
```
- `status`: prints `{ projection, snapshot, invariants }` JSON (`0`).
- `--reset-to-genesis`: invokes `RecoveryControlStore::attempt_reset_to_genesis()` and fails closed with exit `78` (`GENESIS_RESET_FORBIDDEN`).
- `restore`: executes post-cold restore from `--snapshot` + external control root (`--ext-control`), persists locked state to `--state`, prints restore JSON (`0`).
- `reopen`: with `--ack ABS_FILE` verifies mandatory targets + Ed25519 `SignedRecoveryReadyAck` and transitions to `Normal`; without `--ack` transitions to `ReopenPending` (readiness stays closed).

### 3.9 `ops budget` & `ops launch-gates`
```text
genezis-core ops budget --input ABS_JSON
genezis-core ops launch-gates --input ABS_JSON
```
- `ops budget`: evaluates 6 infra lines against `MONTHLY_INFRA_CAP_RUB = 3000` (keeping `ai_api_rub`, `taxes_rub`, `legal_rub` separate). Prints `BudgetEvaluationReport` JSON; exits `0` when `within_cap == true` (`<= 3000 RUB`) and exits `78` when `within_cap == false` (`> 3000 RUB`).
- `ops launch-gates`: evaluates independent operational launch gates (`operator`, `region`, `provider`, `real_spend`, `real_data`, `pilot_live_admission`, `external_effects`). Prints `LaunchGatesReport` JSON (`functional_runtime_status` vs `pilot_production_status`) and exits `0`.

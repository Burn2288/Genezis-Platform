# DEV-23 API SEAMS — `crates/runtime/src/core_ops` & `genezis-core`

Canonical integration contracts for Streams S1–S10. All code compiles on Rust `1.85.0 --locked` with **ZERO edits to `Cargo.lock` or `vendor/`**.
Module visibility in `crates/runtime/src/lib.rs`:
```rust
#[cfg(target_os = "linux")]
pub mod core_ops;
```
No dependency on `axum`, `tower-http`, or `tokio::signal` (use `std::net::TcpListener`, `std::os::unix::net`, and POSIX `extern "C" { fn signal(sig: c_int, handler: usize) -> usize; }`).

---

## 1. Shared Exit Codes & Process Error Mapping (`s5`, reused by all)

| Code | Meaning | Constant |
|---|---|---|
| `0` | Success / clean SIGTERM/SIGINT shutdown | `EXIT_OK` |
| `64` | Usage / malformed CLI arguments (never echo paths/secrets) | `EXIT_USAGE` |
| `69` | Unavailable required dependency (DB connect, socket, secret/verifier) | `EXIT_UNAVAILABLE` |
| `70` | Internal software invariant failure | `EXIT_SOFTWARE` |
| `75` | Lock contention / migration lock / shutdown drain timeout | `EXIT_TEMPFAIL` |
| `78` | Config, release manifest/trust/signature, compatibility, or authority invalid | `EXIT_CONFIG` |

---

## 2. `core_ops::artifacts` (`s1`)

Reuses `crate::release_authorization`, `crate::release_verification`, `crate::release_filesystem`, `crate::release_filesystem_verification`, `crate::installed_release_verifier`.

- `pub struct CreatedReleaseBundle { pub release_dir: PathBuf, pub manifest_path: PathBuf, pub authorization_path: PathBuf, pub release_trust_path: PathBuf, pub verifying_key_hex: String, pub binary_sha256: String, pub static_index_sha256: String }`
- `pub fn create_signed_test_release(release_root: &Path, binary_source: &Path, release_id: &str, deployment_id: &str, channel: &str, schema_version: u64, compatible_rollback_from: &[&str], compat_min_schema: u64, compat_max_schema: u64, signing_seed: [u8; 32], now_utc: &str) -> Result<CreatedReleaseBundle, ArtifactOpsError>`
  - Copies `binary_source` to `<release_root>/bin/genezis-core`, writes synthetic static fixture `<release_root>/static/app/index.html` + `<release_root>/static/app/assets/app.js`, writes `<release_root>/migrations/0001_phase0.sql` & `release.json` with REAL `sha2::{Sha256, Digest}` hashes over exact bytes, and signs `<release_root>/release-authorization.json` with Ed25519 (`ed25519_dalek`) + creates `<release_root>/release-trust.json`.
- `pub fn verify_release_bundle(release_dir: &Path, auth_path: &Path, trust_path: &Path, now_utc: &str) -> Result<VerifiedBundleSummary, ArtifactOpsError>`
  - Reads actual bytes of binary, static assets, migrations, and `release.json`; verifies SHA-256 digests and Ed25519 signature via `release_trust`; rejects ANY modified payload byte (`Err(ArtifactOpsError::DigestMismatch)` / exit `78`).
- `pub fn verify_with_trusted_context(auth_path: &Path, trust_path: &Path) -> Result<VerifiedInstalledSummary, ArtifactOpsError>`
  - Calls `crate::installed_release_verifier::verify_installed_release(auth_path, trust_path)` for `/etc/genezis/release-verifier/context.json` (`st_uid == 0`, mode `0600`) when provisioned, or returns structured verifier failure (`exit 78` / `69`).
- `pub fn check_release_compatibility(current_schema: u64, target_manifest_path: &Path, current_release_id: Option<&str>) -> Result<CompatibilityReport, ArtifactOpsError>`
  - Verifies schema version bounds `[compat_min_schema, compat_max_schema]`, rollback compatibility rules (`compatible_rollback_from`), and rejects downgrade beyond supported schema window (`exit 78`).

---

## 3. `core_ops::install` (`s2`)

Exact Phase 0 operational tables from `docs/d2/v2/OPERATIONAL_STORAGE.md`:

- `pub const PHASE0_SQL: &str` defining the 8 tables:
  1. `schema_migrations(version BIGINT PRIMARY KEY, name TEXT NOT NULL, applied_at TIMESTAMPTZ NOT NULL DEFAULT now(), checksum TEXT NOT NULL, transactional BOOLEAN NOT NULL, applied_by_release TEXT NOT NULL)`
  2. `bootstrap_metadata(singleton BOOLEAN PRIMARY KEY DEFAULT TRUE CHECK (singleton), state TEXT NOT NULL, deployment_id TEXT NOT NULL, release_id TEXT NOT NULL, schema_version BIGINT NOT NULL, db_role TEXT NOT NULL, installed_at TIMESTAMPTZ NOT NULL DEFAULT now())`
  3. `installation_permit_consumption(permit_id TEXT PRIMARY KEY, permit_sha256 TEXT NOT NULL, deployment_id TEXT NOT NULL, config_version BIGINT NOT NULL, release_id TEXT NOT NULL, schema_version BIGINT NOT NULL, consumed_at TIMESTAMPTZ NOT NULL DEFAULT now())`
  4. `config_revision(version BIGINT PRIMARY KEY, state TEXT NOT NULL, canonical_sha256 TEXT NOT NULL, body_json JSONB NOT NULL, parent_version BIGINT, created_by_principal TEXT NOT NULL, op_case_id TEXT, receipt_id TEXT, created_at TIMESTAMPTZ NOT NULL DEFAULT now(), activated_at TIMESTAMPTZ)`
  5. `active_config(singleton BOOLEAN PRIMARY KEY DEFAULT TRUE CHECK (singleton), version BIGINT NOT NULL REFERENCES config_revision(version), updated_at TIMESTAMPTZ NOT NULL DEFAULT now())`
  6. `process_config_application(process_id TEXT PRIMARY KEY, process_mode TEXT NOT NULL, applied_version BIGINT NOT NULL REFERENCES config_revision(version), release_id TEXT NOT NULL, updated_at TIMESTAMPTZ NOT NULL DEFAULT now())`
  7. `config_audit(audit_id TEXT PRIMARY KEY, action TEXT NOT NULL, principal_id TEXT NOT NULL, op_case_id TEXT, target_version BIGINT, outcome TEXT NOT NULL, receipt_id TEXT NOT NULL, created_at TIMESTAMPTZ NOT NULL DEFAULT now())`
  8. `crypto_key_generation(purpose TEXT NOT NULL, generation BIGINT NOT NULL, state TEXT NOT NULL, created_at TIMESTAMPTZ NOT NULL DEFAULT now(), PRIMARY KEY (purpose, generation))`
  Plus operational runtime tables needed for DEV-23 (if not added by subsequent migrations): `recovery_control(singleton BOOLEAN PRIMARY KEY DEFAULT TRUE CHECK (singleton), state TEXT NOT NULL, generation BIGINT NOT NULL, fence BIGINT NOT NULL, case_id TEXT, lease_id TEXT, cold_restore_ever_started BOOLEAN NOT NULL DEFAULT FALSE, restored_target_set JSONB, updated_at TIMESTAMPTZ NOT NULL DEFAULT now())`.

- **Install Request & Permit:**
  - `#[derive(Serialize, Deserialize)] pub struct SignedInstallationPermit { pub permit_id: String, pub deployment_id: String, pub target_db_id: String, pub config_version: u64, pub release_id: String, pub schema_version: u64, pub issued_at: String, pub expires_at: String, pub signature_b64: String, pub public_key_b64: String }`
  - `pub struct InstallParams<'a> { pub config_path: &'a Path, pub release_dir: &'a Path, pub auth_path: &'a Path, pub trust_path: &'a Path, pub permit_json: &'a [u8], pub postgres_dsn: &'a str, pub sslrootcert: Option<&'a Path> }`
  - `pub async fn execute_blank_db_install(params: InstallParams<'_>) -> Result<InstallOutcome, InstallError>`
    - Verifies `StaticConfig`, `release` + signature + trust, Ed25519 `SignedInstallationPermit` matching `(deployment_id, config_version, release_id, schema_version)`.
    - Connects via `sqlx::postgres::PgPoolOptions` (TLS `verify-full` when `sslrootcert` supplied or standard TLS), acquires `pg_try_advisory_lock(0x4745_4E45_5A49_5301)`, checks DB is strictly BLANK (`information_schema.tables` in `public` is empty; rejects existing `bootstrap_metadata` / consumed `permit_id` without mutating state!).
    - Runs `PHASE0_SQL` in a single transaction, inserts initial `schema_migrations`, consumes `permit_id`, inserts `config_revision (version=1, state='ACTIVE')`, `active_config (version=1)`, `config_audit (action='INSTALL', principal='INSTALLER')`, `bootstrap_metadata (state='INSTALLED')`, `recovery_control (state='NORMAL', generation=0, fence=0, cold_restore_ever_started=FALSE)`.
    - Explicitly returns `authority_created: { tenant_session: false, owner_grant: false, op_session: false, op_jit: false }` and verifies DB contains ZERO tenant/OP/JIT rows.

---

## 4. `core_ops::migrate` (`s3`)

- `pub struct MigrateAuth { pub principal_id: String, pub op_case_id: String, pub jit_id: String, pub operation_scope: String, pub auth_fd_verified: bool, pub maintenance_db_ref: String }` (Note: `operation_scope == "ConfigMigrate"` for maintenance migrations; NEVER accepted from `INSTALLER` after bootstrap or from tenant sessions! Secrets/DSNs read from FD/env file descriptor — NEVER passed via CLI value or printed to stdout/stderr).
- `pub async fn migrate_plan(pool: &sqlx::PgPool, migrations_dir: &Path, target_version: u64) -> Result<MigrationPlanReport, MigrateError>` — READ-ONLY! Never mutates DB.
- `pub async fn migrate_apply(pool: &sqlx::PgPool, auth: &MigrateAuth, migrations_dir: &Path, release_id: &str, target_version: u64) -> Result<MigrationApplyReport, MigrateError>`
  - Checks `bootstrap_metadata.state` in `("INSTALLED", "READY", "MIGRATING")` and requires `auth.operation_scope == "ConfigMigrate"` + valid OP/maintenance ref (rejects `INSTALLER` or Tenant authority with exit `78`).
  - Acquires exclusive advisory lock (`pg_try_advisory_lock(0x4745_4E45_5A49_5302)`); contention returns `MigrateError::LockBusy` (exit `75`).
  - Verifies existing applied checksums against migration files, checks strict ascending sequence, executes pending transactional SQL files atomically, records in `schema_migrations`, updates `bootstrap_metadata.schema_version`. Repeat run returns `applied_count == 0` (`no_op = true`) without issuing DDL.
- `pub async fn migrate_status(pool: &sqlx::PgPool, expected_schema: u64) -> Result<MigrationStatusReport, MigrateError>` — READ-ONLY! Reports `current_version`, `target_version`, `in_progress`, `compatible`, safe redacted error state.

---

## 5. `core_ops::readiness` (`s5`)

Unified `DOC-P04` server predicate + graceful shutdown signal coordinator:

- `#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)] pub enum ProcessMode { Ingress, Worker, All }`
- `#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)] pub enum AdmissionSurface { ProductStartup, ProductIngress, WorkerAdmission, OpEntry, BootstrapAdmission }`
- `#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)] pub enum RecoveryMode { Normal, RestoreLocked, ReopenPending }`
- `#[derive(Serialize, Deserialize)] pub struct RecoverySnapshot { pub state: RecoveryMode, pub generation: u64, pub fence: u64, pub case_id: Option<String>, pub lease_id: Option<String>, pub cold_restore_ever_started: bool, pub all_mandatory_targets_verified: bool, pub completed_case_stored: bool, pub final_receipt_fence_matches: bool, pub valid_recovery_ready_ack_generation: Option<u64>, pub privacy_and_unknown_barriers_clear: bool }`
- `pub struct ReadinessInputs { pub config_valid: bool, pub cli_mode_matches_config: bool, pub release_verified: bool, pub secrets_resolved: bool, pub db_connected: bool, pub schema_compatible: bool, pub db_clock_skew_secs: i64, pub draining: bool, pub recovery: RecoverySnapshot, pub external_effects_enabled: bool }`
- `pub fn evaluate_readiness(inputs: &ReadinessInputs, surface: AdmissionSurface) -> ReadinessVerdict`
  - **Fail-closed rules:**
    - `inputs.draining == true` -> `NOT_READY` (`["SHUTTING_DOWN_DRAIN"]`) across ALL surfaces!
    - Missing/invalid config, mode mismatch, unverified release, missing secrets, disconnected DB, incompatible schema, or `db_clock_skew_secs.abs() > 2` -> `NOT_READY` with safe diagnostic codes (NO secrets/DSNs/paths!).
    - **Genesis rule:** Allowed iff `state == Normal && fence == 0 && case_id.is_none() && lease_id.is_none() && !cold_restore_ever_started`. Does NOT require `RecoveryReadyAck`.
    - **PostCold rule:** Whenever `cold_restore_ever_started || fence >= 1 || case_id.is_some() || lease_id.is_some() || state != Normal`:
      - If `state == RestoreLocked` or `ReopenPending` -> `NOT_READY` (`["RESTORE_BARRIER_CLOSED"]`) across ALL surfaces!
      - Even when `state == Normal`, `PostCold` requires: `fence >= 1 && completed_case_stored && all_mandatory_targets_verified && final_receipt_fence_matches && privacy_and_unknown_barriers_clear && valid_recovery_ready_ack_generation == Some(recovery.generation)`. Missing/stale `RecoveryReadyAck` keeps ALL surfaces `NOT_READY`!
- **POSIX Signal Drain Coordinator:**
  - `pub fn install_shutdown_handlers() -> Result<(), i32>` — registers `SIGTERM (15)` and `SIGINT (2)` setting `SHUTDOWN_REQUESTED: AtomicBool`.
  - `pub struct ShutdownCoordinator { pub drain_budget_secs: u64, pub external_effects_enabled: bool /* always false in DEV-23 */, ... }` with `begin_drain()`, `try_admit_request()`, `try_acquire_lease()`, `record_unknown_effect(id)`, `drain_complete(timeout)`.

---

## 6. `core_ops::restore_budget` (`s8`)

1. **Postcold Restore Integration (reusing `crate::privacy::restore` + `B22-01`/`B22-02`):**
   - Wraps `crate::privacy::restore` mandatory target set & DEV-22-R1 `RestoreControlState` + Ed25519 `SignedRecoveryReadyAck { generation, fence, case_id, target_set_sha256, unknown_effects_preserved, issued_at, issuer_id, signature_b64, public_key_b64 }`.
   - Enforces non-resettable `cold_restore_ever_started = true` (cannot return to genesis by wiping/copying backup flags).
   - Verifies `all_mandatory_targets_verified`, stale generation/fence rejection, revoked grants & deletion markers remain suppressed (never resurrected).
   - Saves/loads `RecoveryControlStore` JSON/DB projection for integration with `core_ops::readiness::evaluate_readiness`.
2. **Operations Budget Calculator (`docs/d2/v2/14_OPERATIONS.md`):**
   - `pub const MONTHLY_INFRA_CAP_RUB: u64 = 3000;`
   - Exact 6 infrastructure lines: `compute_rub`, `storage_rub`, `backup_rub`, `diagnostics_rub`, `domain_rub`, `reserve_rub`.
   - Separate uncounted lines: `ai_api_rub`, `taxes_rub`, `legal_rub` (stored separately; never offset/reduce infra sum).
   - Default baseline test fixture: `1400 + 400 + 250 + 200 + 150 + 600 = 3000 RUB` (`within_cap: true`); `3001 RUB` -> `within_cap: false`.
3. **Launch Gates Evaluator:**
   - Evaluates independent gates: `operator`, `region`, `provider`, `real_spend`, `real_data`, `pilot_live_admission`, `external_effects`.
   - Without real external authorizations/inputs, ALL pilot/production gates stay `NOT_READY`.
   - Reports explicit status pair: `functional_runtime_status = "FUNCTIONAL_RUNTIME_READY"` (when functional checks pass) and `pilot_production_status = "PRODUCTION_OR_PILOT_NOT_READY"`.

---

## 7. `core_ops::config_native` (`s6`)

Implements `CONFIG-NATIVE-V1` over a service-owned `0600` Unix domain socket (`std::os::unix::net::UnixListener` / `UnixStream`) AND private request/auth/output FD contract (`--request-fd`, `--auth-fd`, `--out-fd` or `--request`/`--auth-fd`/`--out-fd` files/pipes):

- Operations: `Read`, `Propose`, `Apply`, `Activate`, `Status`.
- Required auth envelope (`NativeOpAuthEnvelope` in `--auth-fd`, NEVER in CLI args or public logs):
  - `principal_id`, `auth_kind` (`"OP_SESSION"` required; `"TENANT_SESSION"` or missing rejected!), `op_session_id`, `op_case_id`, `jit_grant_id`, `independent_approval_id`, `fresh_intent_proof_ts` (must be within `120` seconds of `now`), `bound_action`, `bound_parent_version`, `bound_candidate_digest`, `bound_target`, `original_request_receipt_id`.
- Transitions in PostgreSQL (`config_revision`, `active_config`, `config_audit`, `process_config_application`):
  - `Read` / `Propose`: strictly READ-ONLY (`ConfigRead`/`ConfigPropose`), never updates `active_config`.
  - `Apply`: validates parent version + digest + `OP_CASE` + `JIT` + `IndependentApproval` + fresh `<=120s` intent proof; creates candidate revision with `state = "PENDING_RESTART"` (or dynamic if non-static); does NOT activate static restart-required settings!
  - Startup NEVER auto-activates a `PENDING_RESTART` candidate!
  - `Activate`: separate fresh OP authorization required; promotes `PENDING_RESTART` -> `ACTIVE` and updates `active_config` + `config_audit`.
  - `Status`: reports `active_version`, `pending_version`, `restart_required`, redacted audit trail.

---

## 8. `core_ops::release_controller` (`s7`)

Implements `RELEASE-SWITCH-V1` (`prepare`, `execute`, `status`):

- Strict allowlisted `temp_releases_root` and atomic `HostReleasePointer` symlink/file + create-once `fsync`ed `HostSwitchJournal`.
- Uses shared exclusive host controller flock/lockfile (`flock` or `O_CREAT | O_EXCL` lockfile; exit `75` on contention). NEVER performs host filesystem I/O inside an open SQL transaction!
- States: `NOT_SWITCHED`, `CONFIRMED`, `UNKNOWN`. Terminal `CONFIRMED`/`ABORTED` or `UNKNOWN` request CANNOT be re-executed blindly (returns error without touching host pointer).
- Verifies target release manifest & Ed25519 signature + `check_release_compatibility` before switch/rollback:
  - Compatible upgrade switch updates pointer + writes `CONFIRMED`.
  - Compatible rollback updates pointer + writes `CONFIRMED`.
  - Incompatible rollback is denied (`exit 78`), pointer unchanged, admission closed if rollback unsafe.

---

## 9. `core_ops::http_server` (`s4`)

Loopback HTTP/1.1 server using `std::net::TcpListener` + `tokio` / worker threads (ZERO new crates in `Cargo.lock`):

- Routes:
  - `GET /health/live` -> `200 OK` JSON `{"status":"LIVE","mode":"...","external_effects_enabled":false}` (returns `503` if shutdown fatally failed, or stays live until exit).
  - `GET /health/ready` -> Evaluates `core_ops::readiness::evaluate_readiness(..., ProductIngress)` dynamically! Returns `200 OK` JSON `{"status":"READY","surface":"ProductIngress","post_cold":bool}` when open; `503 Service Unavailable` JSON `{"status":"NOT_READY","codes":[...]}` when closed or during SIGTERM drain!
  - `GET /app/` & `GET /app/index.html` & `GET /app/assets/*` -> Serves verified files from `<release_dir>/static/app/...` (with strict path-traversal rejection & real Content-Type); missing `/app/assets/...` returns `404 Not Found` JSON `{"error":"ASSET_NOT_FOUND"}` (NO silent SPA fallback hiding missing assets!).
  - `POST /v2/contracts/{childID}` -> Requires header `X-Contract-Manifest: 2`; API errors ALWAYS return JSON (`400`/`401`/`404`/`503`), NEVER HTML SPA fallback!
    - Checks unified `evaluate_readiness(..., ProductIngress)` -> `503 NOT_READY` if barrier closed or draining.
    - Builds real `crate::command_dispatch::registry::RegistryCandidate` from `execution::fixture_registrations(false, false)` + `Dispatcher::from_snapshot(...)` and executes `childID` (e.g. `dev09.fixture.echo.v1`, version `1`) using real `Dispatcher`! In synthetic `FUNCTIONAL_TEST` mode with valid transport session adapter token, dispatches via `dispatch_core_ops_functional`; unauthenticated / malformed / forged actor requests fail closed inside `Dispatcher` (`400`/`401`/`403`/`404`).
- `serve --mode worker`: starts local health listener on `--listen` (no `/app/` or `/v2/` public ingress routes — those return `404`/`403` disabled in worker mode!), runs bounded no-effect worker heartbeat (`external_effects_enabled = false`), checks `WorkerAdmission`, handles `SIGTERM` clean drain & exit `0`.

---

## 10. `genezis-core` CLI Commands (`s3`, `apps/core/src/main.rs`)

Preserve existing `apps/core/tests/cli.rs` assertions (`--help` contains `"Usage: genezis-core --help | --version"` and `"readiness are not implemented"`, `config check` -> exit `64` without echoing args, `serve` / `serve --help` -> exit `64`).

Operational CLI commands:
- `genezis-core --help | -h | --version | -V`
- `genezis-core artifact verify --manifest release.json --authorization AUTH --release-trust ABS_TRUST [--release-root ABS_DIR]`
- `genezis-core artifact compatibility --release ABS_DIR --current-schema N [--from-release ID]`
- `genezis-core config install --config ABS_CFG --release ABS_DIR --authorization AUTH --release-trust ABS_TRUST --permit ABS_FILE --db-ref-env ENV_NAME [--sslrootcert ABS_FILE]`
- `genezis-core config status|propose|apply|activate --socket ABS_SOCK --request-fd FD_OR_FILE --auth-fd FD_OR_FILE [--out-fd FD_OR_FILE] [--db-ref-env ENV_NAME]`
- `genezis-core migrate plan|apply|status --release ABS_DIR --db-ref-env ENV_NAME [--auth-fd FD_OR_FILE] [--target-schema N] [--sslrootcert ABS_FILE]`
- `genezis-core serve --mode ingress|worker|all --config ABS_CFG --release ABS_DIR --release-authorization AUTH --release-trust ABS_TRUST [--listen 127.0.0.1:PORT] [--db-ref-env ENV_NAME] [--sslrootcert ABS_FILE] [--recovery-state ABS_FILE] [--functional-session-adapter ABS_FILE]`
- `genezis-core release switch --action prepare|execute --releases-root ABS_DIR --pointer ABS_FILE --journal ABS_FILE --lock ABS_FILE --target-release ID --current-schema N --auth-fd FD_OR_FILE [--trust ABS_TRUST]`
- `genezis-core release status --journal ABS_FILE --pointer ABS_FILE --lock ABS_FILE`
- `genezis-core recovery restore|reopen|status --state ABS_FILE [--snapshot ABS_FILE] [--ack ABS_FILE] [--ext-control ABS_FILE]`
- `genezis-core ops budget --input ABS_JSON`
- `genezis-core ops launch-gates --input ABS_JSON`

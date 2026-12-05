# DEV-23 Stream 2 (`s2`) Notes — Blank-DB Phase 0 Installation (`core_ops::install`)

## Exclusive Files Delivered
- `crates/runtime/src/core_ops/install.rs`
- `docs/development/DEV-23/stream-2/NOTES.md`

## Contract Alignment (`API_SEAMS.md` Section 3 & `docs/d2/v2/OPERATIONAL_STORAGE.md`)
1. **`PHASE0_SQL` (9 operational tables):**
   - Exact 8 Phase 0 tables: `schema_migrations`, `bootstrap_metadata`, `installation_permit_consumption`, `config_revision`, `active_config`, `process_config_application`, `config_audit`, `crypto_key_generation`.
   - Plus DEV-23 `recovery_control` singleton operational table initialized to `('NORMAL', generation=0, fence=0, cold_restore_ever_started=FALSE)`.
2. **Signed Single-Use Installation Permit (`SignedInstallationPermit`):**
   - Domain-separated (`GENEZIS_INSTALLATION_PERMIT_V1\0`) RFC 8785 canonical JSON payload via `serde_json_canonicalizer` binding `permit_id`, `deployment_id`, `target_db_id`, `config_version`, `release_id`, `schema_version`, `issued_at`, and `expires_at`.
   - Verified with `ed25519_dalek::VerifyingKey::verify_strict`, bounded lifetime `<= 3600s` (1h), checked against both local UTC time and authoritative PostgreSQL `now()`.
   - Includes `sign_installation_permit`, `permit_signing_bytes`, and `verify_installation_permit` helpers for Wave 2/3 CLI and functional integration.
3. **Fail-Closed Blank-DB Install (`execute_blank_db_install`):**
   - Validates `StaticConfig` (`crate::config::from_bytes`), cross-checks `deployment_id` and exact `PositiveInteger` `config_version == 1`, verifies non-symlink `release_dir`/`release.json`/`auth_path`/`trust_path`.
   - Connects via `sqlx::postgres::PgPoolOptions` + `PgConnectOptions::new_without_environment()` (TLS `PgSslMode::VerifyFull` with validated PEM CA when `sslrootcert` is supplied; default `PgSslMode::Require` otherwise).
   - Acquires exclusive session-scoped advisory lock `pg_try_advisory_lock(0x4745_4E45_5A49_5301)` (`InstallError::LockBusy` -> exit `75`) and always releases via `pg_advisory_unlock` before returning.
   - Asserts `public` schema has `0` tables before any write; on non-blank DB checks read-only whether `permit_id` is already in `installation_permit_consumption` (`PermitAlreadyConsumed` vs `DatabaseNotBlank`, exit `78`) without mutating state.
   - Executes `PHASE0_SQL` (`sqlx::raw_sql`) and initial rows (`schema_migrations` version 1 bound to `migrations/0001_phase0.sql` checksum when present, `installation_permit_consumption`, `config_revision` version 1 `ACTIVE` via `$3::jsonb`, `active_config` version 1, `config_audit` `INSTALL`/`INSTALLER`, `bootstrap_metadata` `INSTALLED`, `recovery_control` `NORMAL/0/0/FALSE`) in a single transaction.
   - Verifies post-install table set equals strictly the 9 expected operational tables and returns `authority_created: { tenant_session: false, owner_grant: false, op_session: false, op_jit: false }`.
4. **SQLx 0.8.3 `--locked` Compatibility:**
   - Zero new crates; zero `sqlx` `json`/`chrono` feature assumptions (`body_json` bound as `&str` with `$3::jsonb` cast; timestamps use PostgreSQL `now()`); all error displays redact DSNs, credentials, and filesystem paths.

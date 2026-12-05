# DEV-23 Stream 6 Notes — `CONFIG-NATIVE-V1` (`core_ops::config_native`)

**Owner:** `s6`  
**Base (`W1`):** `1c98aacbdf682f1af726ae0025e0ea239a297d04` (`dev/dev-23-core-runtime-operations`)  
**Exclusive Files:**
- `crates/runtime/src/core_ops/config_native.rs`
- `docs/development/DEV-23/stream-6/NOTES.md`

## Implemented Contract (`API_SEAMS.md` Section 7)

1. **Operations (`ConfigNativeOp`):** `Read`, `Propose`, `Apply`, `Activate`, `Status`.
2. **Private OP Auth Envelope (`NativeOpAuthEnvelope`):**
   - Read strictly from `--auth-fd` (FD `>= 3` duplicated via POSIX `dup(2)` to avoid closing caller FDs) or a non-symlink regular file with mode `& 0o077 == 0` (`0600`/`0400`).
   - Never accepted from CLI argv; `Debug` is fully redacted (`NativeOpAuthEnvelope([REDACTED])`); defense-in-depth `assert_response_redacted` blocks any auth material (`op_session_id`, `jit_grant_id`, `independent_approval_id`) from appearing in serialized output.
   - Enforces `auth_kind == "OP_SESSION"` (explicitly rejects `"TENANT_SESSION"`, empty, and `"INSTALLER"` principals), distinct principal vs independent approver (`SELF_APPROVAL_DENIED`), authoritative DB UTC proof freshness `<= 120s` (with `<= 5s` forward skew cap), and exact binding match on `(bound_action, bound_parent_version, bound_candidate_digest, bound_target)`.
3. **PostgreSQL Lifecycle (`config_revision`, `active_config`, `config_audit`, `process_config_application`):**
   - `Read` and `Propose` are strictly read-only (`SELECT` only; zero writes to `active_config` or `config_revision`). `Propose` validates candidate static config via `crate::config::from_bytes`, canonical RFC 8785 JSON/SHA-256, `parent_version + 1`, and classifies HOT vs STATIC vs FIXED keys (`BUILD_RUN_CONFIG.md` §9).
   - `Apply` acquires `pg_try_advisory_lock(0x4745_4E45_5A49_5303)` (`LockBusy` -> exit `75`), verifies OP authority + fresh receipt (`original_request_receipt_id` unused in `config_audit`/`config_revision`), rejects concurrent `PENDING_RESTART` candidates, and for static restart-required settings inserts `state = 'PENDING_RESTART'` + `config_audit` without touching `active_config`. Pure hot-key updates atomically promote via CAS.
   - `load_active_config_for_startup` reads strictly `active_config` (`state = 'ACTIVE'`) and reports any `PENDING_RESTART` revision without ever auto-activating it on startup.
   - `Activate` requires a separate fresh OP authorization (`bound_action == "Activate"`) and a fresh `original_request_receipt_id` distinct from the `Apply` receipt and all prior `config_audit` receipts. Inside one transaction under advisory lock + `FOR UPDATE`, it demotes previous `ACTIVE`, promotes `PENDING_RESTART` -> `ACTIVE`, updates `active_config(1)`, and inserts `config_audit (action = 'ACTIVATE')`.
   - **Phase 0 DDL compatibility note for S3/S9:** `PHASE0_SQL` in `crates/runtime/src/core_ops/install.rs` defines `config_revision.state CHECK (state IN ('VALIDATED', 'PENDING_RESTART', 'ACTIVE', 'REJECTED'))`. `config_revision_allows_superseded` inspects `pg_constraint` inside the transaction: if `'SUPERSEDED'` is permitted by the live table constraint (e.g., via subsequent migration), previous `ACTIVE` transitions to `'SUPERSEDED'`; on unmodified Phase 0 DDL, previous `ACTIVE` transitions cleanly to `'VALIDATED'` so only the newly activated candidate holds `'ACTIVE'` with zero CHECK-constraint violations. The exact resulting state is reported in `previous_active_state`.
   - `Status` is read-only and returns `active_version`, `active_digest`, `pending_version`, `pending_digest`, `restart_required`, `process_applications`, and bounded redacted `audit_summaries` (`LIMIT 32`).
4. **Transport (`0600` Unix Socket + Client/FD Runner):**
   - `bind_config_socket` / `serve_bound_config_socket` / `serve_config_socket` bind `std::os::unix::net::UnixListener`, enforce `0o600` permissions (rejecting symlinks/world-or-group modes), and serve bounded frames cleanly until `shutdown` atomic flag is set.
   - `execute_native_config_client` reads request/auth from `FdOrPath`, connects over the `0600` Unix socket (or direct TLS PostgreSQL fallback via `install::build_pg_connect_options`), verifies output redaction, and writes bounded JSON (`<= 16384` bytes) to `--out-fd` (`0600` if file path).
5. **Dependencies & Lockfile:** Zero changes to `Cargo.lock` or `vendor/`; uses only Rust 1.85 stdlib + existing workspace crates (`serde`, `serde_json`, `serde_json_canonicalizer`, `sha2`, `sqlx` dynamic queries without `json`/`chrono` features, `getrandom`, `tokio` `rt-multi-thread`/`time`).

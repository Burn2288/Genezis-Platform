# DEV-23-CORRECTION-R1 Stream 6 Notes — `B23-01` & `B23-04` (`core_ops::config_native`)

**Owner:** `s6`  
**Base (`R1-W1`):** `13563f26f7c5a1c29fbcf1226a0e377ddaed7304` (`dev/dev-23-core-runtime-operations`)  
**Exclusive Files:**
- `crates/runtime/src/core_ops/config_native.rs`
- `docs/development/DEV-23/stream-6/NOTES_R1.md`

## Remediation Summary

### 1. `B23-01` — Real DEV-21 Server-Side OP Authority Verification
- Extended `NativeOpAuthEnvelope` with `#[serde(default)] pub op_session_secret: String` and `#[serde(default)] pub proof_id: String` (both redacted in `Debug` and enforced by `assert_response_redacted`).
- `verify_native_op_auth` continues enforcing envelope shape/freshness/binding rules (rejecting `TENANT_SESSION`, empty `auth_kind`, `"INSTALLER"`, self-approval, stale `> 120s` proof, missing `op_session_secret`, missing `proof_id` on `Apply`/`Activate`, and mismatched `(action, parent_version, candidate_digest, target)`).
- Added `verify_server_op_authority`, wired into ALL five `CONFIG-NATIVE-V1` handlers (`Read`, `Propose`, `Status`, `Apply`, `Activate`) via `handle_config_native_request_with_authority`:
  - Requires `op_authority_store_path: Some(&Path)`; missing/unreadable `OpAuthorityStore` fails closed immediately with `OP_AUTHORITY_STORE_REQUIRED` / `EXIT_UNAVAILABLE (69)`.
  - Calls `super::authority_port::verify_and_consume_op_operation` against authoritative PostgreSQL UTC (`SELECT EXTRACT(EPOCH FROM now())::BIGINT`):
    - `Read | Status | Propose` -> `OpOperationalAction::ConfigRead` (`consume_proof = false`)
    - `Apply` -> `OpOperationalAction::ConfigApply` (`consume_proof = true`, bound to `expected_version = active_version` and `expected_intent_digest = candidate_digest`)
    - `Activate` -> `OpOperationalAction::ConfigActivate` (`consume_proof = true`, bound to `expected_version = active_version` and `expected_intent_digest = pending_candidate_digest`)
  - Cross-verifies returned `VerifiedOpAuthority.{principal_id, approver_principal_id}` and persists verified `principal_id`/`case_id`/`original_request_receipt_id` into `config_revision` and `config_audit`.
  - For `Apply` and `Activate`, DB lock/CAS/receipt-replay preconditions are checked BEFORE consuming the single-use `OpProof`, so contention (`LockBusy`) or replay never burns a valid fresh proof.
  - Added `pub op_authority_store_path: Option<PathBuf>` to `NativeClientParams` (used in direct-DB client mode; socket mode enforces the server's own trusted store path).

### 2. `B23-04` — Unified `AdmissionSurface::OpEntry` Readiness Gate on Config Socket
- Added `pub type OpEntryGate = Arc<dyn Fn() -> ReadinessVerdict + Send + Sync>`, `check_op_entry_gate`, `serve_bound_config_socket_with_gates`, and `serve_config_socket_with_gates`.
- Every incoming `CONFIG-NATIVE-V1` socket request evaluates `op_entry_gate` BEFORE dispatching to `handle_config_native_request_with_authority`; when `verdict.ready == false`, the server denies immediately with `ok: false`, `exit_code: 69`, `error_code: "OP_ENTRY_NOT_READY"`, and safe `readiness_codes` (`execute_native_config_client` maps this to `ConfigNativeError::NotReady("OP_ENTRY_NOT_READY")`).
- Preserved `serve_bound_config_socket` / `serve_config_socket` / `handle_config_native_request` as fail-closed wrappers (denying requests when no `OpAuthorityStore` is configured) so Wave 2 compiles cleanly before S3 wires the store and live `OpEntry` gate in Wave 3a.

### 3. Preserved Guarantees & Unit Tests
- No `chrono` wall-clock calls (`SystemTime::now()` + DB UTC only), zero `Cargo.lock`/`vendor/` changes, `0600` Unix socket + private FD (`dup(2)`) custody preserved, static `Apply` -> `PENDING_RESTART` (never auto-activated on startup), separate fresh `Activate` receipt + proof preserved.
- Added unit tests covering positive real DEV-21 `OpAuthorityStore` verification (`Read`, `Apply` consuming proof), negative denials (missing store, consumed proof replay, revoked `JitGrant`, revoked `OpSession`, missing `op_session_secret`/`proof_id`, self-approval, `TENANT_SESSION`), `OpEntry` gate closed vs open, and redaction of `op_session_secret`/`proof_id`.

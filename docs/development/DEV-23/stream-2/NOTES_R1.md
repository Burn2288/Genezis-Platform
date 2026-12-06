# DEV-23-CORRECTION-R1 Stream 2 (`s2`) Notes — `B23-01` & `B23-03` Authority Port

## Exclusive Files Delivered
1. `crates/runtime/src/op_case/model.rs` (surgical extension)
2. `crates/runtime/src/op_case/jit.rs` (deployment operational actions; DEV-21 `TenantCase` invariants preserved)
3. `crates/runtime/src/op_case/session.rs` (4 operational proof action/phase bindings + `authenticate_deployment_session`)
4. `crates/runtime/src/core_ops/authority_port.rs` (canonical DEV-23 OP & Cold Recovery authority port)
5. `docs/development/DEV-23/stream-2/NOTES_R1.md`

## Key Remediation Highlights
- **Surgical DEV-21 `op_case` Extensions (`B23-01`):**
  - Added `ConfigApply`, `ConfigActivate`, `ReleaseSwitch` to `OpJitAction`, and matching `OpProofAction`/`OpProofPhase` variants (`OpConfigApply`/`ConfigApply`, `OpConfigActivate`/`ConfigActivate`, `OpConfigMigrate`/`ConfigMigrate`, `OpReleaseSwitch`/`ReleaseSwitch`).
  - `OpCaseScope::Deployment` admits `[ConfigRead, ConfigApply, ConfigActivate, ConfigMigrate, ReleaseSwitch]` and continues to reject `DiagnosticsRead`. `OpCaseScope::TenantCase` continues to allow strictly `DiagnosticsRead` and rejects all config/migrate/release actions.
  - Added `authenticate_deployment_session` delegating to the exact same internal HMAC/revocation/TTL/roster/principal/factor/epoch verification as `authenticate_session` with `uow_binding: None`.
- **Canonical `core_ops::authority_port` (`B23-01` & `B23-03`):**
  - Persisted `0600` atomic non-symlink `OpAuthorityStoreFile` storing `OpCaseState` directly (ensuring identical JSON schema between default `genezis-core` and `--features dev07-isolated-harness` builds, while wrapping `MfaState` in memory for `op_case::jit` calls).
  - Full DEV-21 OP lifecycle helpers (`seed_synthetic_deployment_op_trust`, `establish_op_session`, `open_and_approve_deployment_jit`, `issue_operational_proof`, `revoke_op_grant`, `revoke_op_session`) plus canonical server verifiers (`verify_and_consume_op_operation`, `verify_active_op_session`) enforcing independent approver separation (`assert_distinct_independent_principals`), single-use proof consumption (`<= 120s`), and exact target/version/digest binding.
  - Separate Cold Recovery Control-Plane trust & Ed25519 `verify_strict` auth (`ColdRecoveryTrustRegistry`, `SignedRecoveryOperationAuth`, `write_cold_recovery_trust`, `load_cold_recovery_trust`, `sign_recovery_operation_auth`, `verify_recovery_operation_auth`) rejecting Installation permits, Tenant sessions, OP sessions, expired tokens, wrong operations, and wrong trust keys.
  - Zero `chrono::Utc::now()` usage; zero edits to `Cargo.lock`, `vendor/`, `docs/d2/v2/`, or other streams' files.

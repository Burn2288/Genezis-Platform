# DEV-23-CORRECTION-R1 SEAMS — B23-01..B23-04 REMEDIATION

Canonical R1 remediation contracts on branch `dev/dev-23-core-runtime-operations` starting from `1dc180cd8b55de03a9be84dd0532accdc573089c` (`tree 588a9e4d588db640bcf1c2aff658d85a7da81c4f`).
**Zero edits** to `Cargo.lock`, `vendor/`, frozen `docs/d2/v2/`, `docs/development/DEV-10..11/migrations/*.sql`, `docs/development/DEV-23/HANDOFF.md`, `docs/development/DEV-23/stream-10/results/functional-04/*`, or `main` (`6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e`).
**Zero `chrono::Utc::now()`** calls (`chrono` uses `std` only — always use `SystemTime::now()` / `DateTime::<Utc>::from(SystemTime::now())`!).

---

## 1. B23-01 & B23-03 — DEV-21 `op_case` Extension + `core_ops::authority_port` (`s2`)

### 1.1 Surgical DEV-21 `op_case` Extensions (`crates/runtime/src/op_case/{model.rs,jit.rs,session.rs}`)
- `op_case/model.rs`:
  - `OpJitAction`: add `ConfigApply`, `ConfigActivate`, `ReleaseSwitch` alongside `DiagnosticsRead`, `ConfigRead`, `ConfigMigrate`.
  - `OpProofAction`: add `OpConfigApply`, `OpConfigActivate`, `OpConfigMigrate`, `OpReleaseSwitch`.
  - `OpProofPhase`: add `ConfigApply`, `ConfigActivate`, `ConfigMigrate`, `ReleaseSwitch`.
- `op_case/jit.rs`:
  - In `open_case` / `request_jit`: `OpCaseScope::Deployment` accepts `[ConfigRead, ConfigApply, ConfigActivate, ConfigMigrate, ReleaseSwitch]` (still rejects `DiagnosticsRead`). `OpCaseScope::TenantCase` still rejects all config/migrate/release actions.
- `op_case/session.rs`:
  - `validate_action_binding`: allow `(OpConfigApply, ConfigApply)`, `(OpConfigActivate, ConfigActivate)`, `(OpConfigMigrate, ConfigMigrate)`, `(OpReleaseSwitch, ReleaseSwitch)`.
  - Add `pub(crate) fn authenticate_deployment_session(state: &mut OpCaseState, mac_key: &[u8], handle: &OpSessionHandle, now: i64) -> MfaResult<OpServerContext>` delegating to the exact same internal verification logic as `authenticate_session` with `uow_binding: None` (verifying HMAC secret, session revocation, TTL/idle TTL, active roster/principal/factor, epochs, auth_generation).

### 1.2 `crates/runtime/src/core_ops/authority_port.rs` (`s2`)
- Persisted `0600` atomic store `OpAuthorityStore`:
  - Wraps `crate::mfa::MfaState` (`mfa_state.op_case: OpCaseState` + `server_mac_key_hex: String` + `deployment_id: String`).
  - `pub fn seed_synthetic_deployment_op_trust(store_path: &Path, deployment_id: &str, now_secs: i64) -> Result<SeededOpDeployment, AuthorityPortError>`:
    - Calls REAL `op_case::identity::seed_synthetic_trust` with `Requester` (`requester_roster`, all config/migrate/release actions) and distinct `Authorizer` (`authorizer_roster`), imports active principals + factors, and saves `0600`.
  - `pub fn establish_op_session(store_path: &Path, roster_id: &str, provider_subject: &str, fingerprint: &str, assertion_id: &str, now_secs: i64) -> Result<EstablishedOpSession, AuthorityPortError>`:
    - Runs REAL `op_case::session::begin_login` + `op_case::identity::verify_provider_assertion` (`OpProviderAssertion`) + `op_case::session::establish_session` -> returns `{ session_id, session_secret, principal_id, roster_id, role }`.
  - `pub fn open_and_approve_deployment_jit(store_path: &Path, requester_session: &OpSessionHandleWire, authorizer_session: &OpSessionHandleWire, actions: &[OpOperationalAction], reason_code: &str, duration_secs: i64, now_secs: i64) -> Result<ApprovedOpJitBundle, AuthorityPortError>`:
    - Authenticates requester + authorizer via REAL `authenticate_deployment_session`, runs REAL `op_case::jit::open_case`, requester step-up (`begin_step_up` + `establish_proof` for `OpJitRequest`), `op_case::jit::request_jit`, authorizer step-up (`OpJitDecide`), `op_case::jit::decide_jit` (which enforces independent approver identity & creates genuine `OpMutationReceipt` rows!).
  - `pub fn issue_operational_proof(store_path: &Path, requester_session: &OpSessionHandleWire, action: OpOperationalAction, case_id: &str, target_id: &str, expected_version: u64, intent_digest: &str, now_secs: i64) -> Result<String, AuthorityPortError>`:
    - Runs REAL `authenticate_deployment_session` + `begin_step_up` + `establish_proof` returning `proof_id`.
  - `pub fn revoke_op_grant(store_path: &Path, actor_session: &OpSessionHandleWire, grant_id: &str, now_secs: i64) -> Result<(), AuthorityPortError>` and `pub fn revoke_op_session(store_path: &Path, session_id: &str, now_secs: i64) -> Result<(), AuthorityPortError>`.
- **Canonical Server Verifier:**
  - `pub struct OpOperationalCredentials { pub op_session_id: String, pub op_session_secret: String, pub op_case_id: String, pub jit_grant_id: String, pub approval_id: String, pub proof_id: String, pub original_request_receipt_id: String }` (redacted `Debug` — never logs secrets!).
  - `pub fn verify_and_consume_op_operation(store_path: &Path, action: OpOperationalAction, creds: &OpOperationalCredentials, expected_deployment_id: Option<&str>, expected_target_id: &str, expected_version: u64, expected_intent_digest: &str, authoritative_now_secs: i64, consume_proof: bool) -> Result<VerifiedOpAuthority, AuthorityPortError>`:
    - Authenticates `(op_session_id, op_session_secret)` via `authenticate_deployment_session` (rejects missing/wrong-secret/revoked/expired/idle-expired/inactive roster/principal/factor).
    - Checks `OpCase` (`Open`, unexpired, `OpCaseScope::Deployment { deployment_id }`, contains required action).
    - Checks `JitGrant` (`Active`, unexpired, matches `case_id`, `operator_principal_id == ctx.principal_id()`, contains required action).
    - Checks `OpApproval` (`Approved`, matches `grant_id`, `case_id`), AND runs `op_case::identity::assert_distinct_independent_principals` + verifies active authorizer principal & roster.
    - Checks `original_request_receipt_id` exists in `OpCaseState.receipts` and belongs to the verified grant (`grant.request_receipt_id` or `grant.decision_receipt_id`).
    - When `consume_proof == true` (or validating step-up proof for `Read`/`Propose` vs consuming on mutating `Apply`/`Activate`/`Migrate`/`Execute`): verifies `OpProof` exists in `OpCaseState.proofs`, `!consumed`, age `<= 120s`, unexpired, matches `(session_id, principal_id, factor_id, epochs)`, exact `OpActionBinding { action, phase, case_id, target_id, expected_version, intent_digest }`; if `consume_proof`, sets `proof.consumed = true` and atomically saves `OpAuthorityStore`.
  - `pub fn verify_active_op_session(store_path: &Path, session_id: &str, session_secret: &str, expected_action: OpOperationalAction, authoritative_now_secs: i64) -> Result<VerifiedOpSession, AuthorityPortError>`:
    - Authenticates active `OP_SESSION` against `OpAuthorityStore` for `OpEntry` socket / HTTP entry gates without minting fake authority.
- **Cold Recovery Control-Plane Trust & Signed Operation Auth (`B23-03`):**
  - `pub struct ColdRecoveryTrustRegistry { pub trust_domain: String /* "GENEZIS_COLD_RECOVERY_CONTROL_V1" */, pub deployment_id: String, pub issuer_id: String, pub key_id: String, pub public_key_b64: String }`
  - `pub struct SignedRecoveryOperationAuth { pub domain: String /* "GENEZIS_COLD_RECOVERY_AUTH_V1" */, pub operation: String /* "restore" | "reopen" */, pub deployment_id: String, pub case_id: String, pub lease_id: String, pub target_binding: String, pub issued_at_ts: i64, pub expires_at_ts: i64, pub issuer_id: String, pub key_id: String, pub signature_b64: String }` (redacted `Debug`).
  - `pub fn load_cold_recovery_trust(trust_path: &Path) -> Result<ColdRecoveryTrustRegistry, AuthorityPortError>`
  - `pub fn verify_recovery_operation_auth(auth_bytes: &[u8], trust_path: &Path, expected_operation: &str, expected_deployment_id: Option<&str>, expected_target_binding: Option<&str>, authoritative_now_secs: i64) -> Result<VerifiedRecoveryAuth, AuthorityPortError>`:
    - Rejects Installation permits, Tenant sessions, OP sessions, empty/corrupt inputs, expired tokens (against OS `authoritative_now_secs`), wrong operation, wrong trust key, or invalid Ed25519 `verify_strict` signature.

---

## 2. B23-02 — Authoritative Recovery Readiness (`s8`, `s4`, `s3`)

- **`crates/runtime/src/core_ops/restore_budget.rs` (`s8`):**
  - Add `pub fn verify_authoritative_recovery_state(state_path: &Path, recovery_trust_path: &Path) -> Result<RecoveryProjection, RestoreBudgetError>`:
    1. Strictly validates safe non-symlink paths for BOTH `state_path` and `recovery_trust_path`.
    2. Loads `ColdRecoveryTrustRegistry` from `recovery_trust_path` via `authority_port::load_cold_recovery_trust`.
    3. Strictly deserializes `RecoveryControlStore` (NEVER raw `RecoverySnapshot` or `RecoveryProjection` DTO JSON!).
    4. Exact Genesis check (`state == Normal && generation == 0 && fence == 0 && case_id.is_none() && lease_id.is_none() && !cold_restore_ever_started && required_targets.is_empty() && verified_ack.is_none() && !all_mandatory_targets_verified && !completed_case_stored && !final_receipt_fence_matches`) -> returns Genesis `RecoveryProjection` without `RecoveryReadyAck`.
    5. Any post-cold state (`cold_restore_ever_started || generation > 0 || fence > 0 || state != Normal`) MUST:
       - Require `privacy_storage_root`, `case_id`, `lease_id`, `target_set_sha256`, `required_targets` non-empty, `fence >= 1`.
       - Load authoritative `ExternalControlStore::load_strict(Path::new(&storage_root))` and verify `ext.current_restore_generation == store.generation`, `ext.current_restore_generation == store.fence`, AND `ext.lock_status` / completed case consistency!
       - Re-verify `compute_mandatory_target_set_sha256(&store.required_targets) == expected_target_set_sha256` and every mandatory target has verified/finalized watermark & 5-lane quorum (`evaluate_quorum(..., true)`) matching `store.generation`.
       - If `store.state == RecoveryStateKind::Normal`: require `store.verified_ack` is `Some(ack)`, verify `ack.public_key_b64 == trust.public_key_b64` AND `verify_recovery_ready_ack(&ack, store.generation, store.fence, case_id, expected_target_sha, &trust.public_key_b64)` succeeds cryptographically (`ed25519_dalek::VerifyingKey::verify_strict`), AND `unknown_effects_preserved` matches `store.unknown_effect_ids`! (Do NOT trust `store.pinned_ack_public_key_b64` over `recovery_trust_path`, and do NOT trust stored booleans without re-verifying quorum/targets/ACK!)
- **`crates/runtime/src/core_ops/http_server.rs` (`s4`) & `crates/runtime/src/core_ops/mod.rs` (`s3`):**
  - DELETE `RecoveryFileView` and raw `RecoverySnapshot`/`RecoveryProjection` JSON fallback completely.
  - `LiveReadinessState` carries BOTH `recovery_state_path: Option<PathBuf>` AND `recovery_trust_path: Option<PathBuf>`, PLUS optional live DB check closure (`Arc<dyn Fn() -> Result<LiveDbReadinessObservation, ()> + Send + Sync>`) checking live DB connectivity, clock skew `<= 2s`, schema compatibility, AND `recovery_control.cold_restore_ever_started` (so swapping a Genesis file when DB shows `cold_restore_ever_started == TRUE` fails closed!).
  - Missing/corrupt/untrusted recovery state or trust path returns fail-closed `RestoreLocked` (`NOT_READY`).

---

## 3. B23-04 — All 5 Unified Readiness Admission Boundaries (`s5`, `s4`, `s6`, `s3`)

1. `ProductStartup`: checked during `cli_serve` before binding/opening traffic.
2. `ProductIngress`: checked dynamically on `GET /health/ready` and `POST /v2/contracts/{childID}`.
3. `WorkerAdmission`: checked on every bounded worker iteration AND `POST /internal/worker/admit` in `http_server.rs`, executing real bounded no-effect `crate::event_inbox::model` / `crate::effect_outbox::model` work under `ShutdownCoordinator::try_acquire_lease()` (`external_effects_enabled = false`, `UNKNOWN` preserved, zero external sends; denied when `WorkerAdmission` is `NOT_READY`).
4. `OpEntry`: checked on EVERY `CONFIG-NATIVE-V1` request in `config_native::serve_bound_config_socket` (via `op_entry_gate: Option<Arc<dyn Fn() -> ReadinessVerdict + Send + Sync>>` wired from `LiveReadinessState` in `mod.rs`) AND `POST /v2/op/entry` verifying active DEV-21 `OP_SESSION` via `authority_port::verify_active_op_session` + `evaluate(AdmissionSurface::OpEntry)`.
5. `BootstrapAdmission`: checked on `POST /v2/bootstrap/admit` calling `live_state.evaluate(AdmissionSurface::BootstrapAdmission)` before allowing any bootstrap intake.

---

## 4. Updated CLI & Transport Contract (`s3`, `apps/core/src/main.rs`)

- Preserve 100% of `apps/core/tests/cli.rs` & `dev07_serve_tests`.
- Add optional flags cleanly without breaking existing invocations:
  - `--op-authority-store ABS_FILE` on `config read|status|propose|apply|activate`, `migrate apply`, `release switch`, `serve`
  - `--deployment-id ID` (optional override where needed, or inferred from config/trust)
  - `--recovery-trust ABS_FILE` on `serve` and `recovery restore|reopen|status`
  - `--recovery-auth-fd FD_OR_FILE` on `recovery restore|reopen`

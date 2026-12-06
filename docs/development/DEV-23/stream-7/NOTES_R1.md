# DEV-23-CORRECTION-R1 Stream 7 (`s7`) — `B23-03` Remediation Notes

## Exclusive Owned Files

1. `crates/runtime/src/core_ops/release_controller.rs`
2. `docs/development/DEV-23/stream-7/NOTES_R1.md`

Base commit: `13563f26f7c5a1c29fbcf1226a0e377ddaed7304` (`R1-W1`, branch `dev/dev-23-core-runtime-operations`).
Zero edits to `Cargo.lock`, `vendor/`, frozen `docs/d2/v2/`, `DEV-10`/`DEV-11` SQL, `HANDOFF.md`, `functional-04/*`, or any other stream's files.
Zero calls to `chrono::Utc::now()` (`std::time::SystemTime::now()` only).

## Summary of `B23-03` Remediation in `core_ops::release_controller`

### 1. Authoritative OS Clock (`SystemTime::now()`)
- Removed reliance on caller-supplied `ReleaseSwitchAuth.now_utc` as an authority/expiry clock.
- `prepare_release_switch`, `execute_release_switch`, and `execute_release_switch_simulate_post_intent_crash` compute authoritative UTC seconds directly from `std::time::SystemTime::now().duration_since(UNIX_EPOCH)` and format UTC timestamps via `DateTime::<Utc>::from_timestamp(ts, 0)`.
- `ReleaseSwitchAuth.now_utc` is now `Option<String>` (`#[serde(default)]`) and strictly ignored for expiry and freshness checks; optional `expires_at_utc` is validated strictly against the authoritative OS clock.

### 2. Live DEV-21 `OpAuthorityStore` Verification (`core_ops::authority_port`)
- Extended `ReleaseSwitchAuth` (preserving redacted `Debug` so `op_session_secret` and auth identifiers are never printed) with DEV-21 operational fields:
  - `deployment_id`, `op_session_id`, `op_session_secret`, `op_case_id`, `jit_grant_id`, `approval_id` (serde alias `independent_approval_id`), `proof_id`, `request_receipt_id` (serde alias `original_request_receipt_id`).
- Added required `op_authority_store_path: &Path` parameter to:
  - `prepare_release_switch(releases_root, pointer_path, journal_path, lock_path, op_authority_store_path, target_release_id, current_schema, auth, trust_override_path)`
  - `execute_release_switch(releases_root, pointer_path, journal_path, lock_path, op_authority_store_path, target_release_id, current_schema, auth, trust_override_path)`
  - `execute_release_switch_simulate_post_intent_crash(releases_root, pointer_path, journal_path, lock_path, op_authority_store_path, target_release_id, current_schema, auth, trust_override_path)`
- Verification binding enforced on BOTH `prepare` and `execute`:
  - `action = OpOperationalAction::ReleaseSwitch`
  - `expected_deployment_id = Some(auth.deployment_id.as_str())` (also verified to equal verified bundle `deployment_id`)
  - `expected_target_id = target_release_id`
  - `expected_version = current_schema.max(1)`
  - `expected_intent_digest = &bundle.release_manifest_sha256` (actual verified manifest SHA-256 from `verify_release_bundle`)
  - `authoritative_now_secs = os_now_secs`
- Proof consumption ordering:
  - `prepare_release_switch`: verifies live OP authority with `consume_proof = false`.
  - `execute_release_switch` (and post-intent crash injector):
    1. Verifies live OP authority (`consume_proof = false`) before acquiring lock.
    2. Acquires shared exclusive `HostControllerLock` (`LockBusy` -> exit `75`), checks `NotSwitched` journal, pointer CAS, bundle digest match, and schema/rollback compatibility.
    3. Re-verifies and atomically consumes single-use `OpProof` (`consume_proof = true`) immediately before writing durable `UNKNOWN` intent + atomic `HostReleasePointer` rename.
    - Guarantees `LockBusy`, `Unknown`, `Confirmed`, `Aborted`, or CAS failures never burn a valid proof, while revoking `JitGrant`/`OpSession` between `prepare` and `execute` blocks `execute` cleanly (`AuthorityDenied`, exit `78`).
- Missing/unreadable `op_authority_store_path`, revoked `OpSession`/`JitGrant`, self-approval, expired grant/session/proof, wrong `deployment_id`, wrong manifest digest, or reused `OpProof` all fail closed with `ReleaseSwitchError::AuthorityDenied` (`exit 78`).

### 3. Preserved `RELEASE-SWITCH-V1` Guarantees
- Shared exclusive `O_CREAT | O_EXCL` (`0600`) `HostControllerLock` (`LockBusy` -> `75`) across `prepare`, `execute`, and `release_controller_status`.
- Allowlist containment under `releases_root` (`..` and symlinks rejected).
- Durable `HostSwitchJournal` (`NotSwitched`, `Confirmed`, `Aborted`, `Unknown`) with `fsync`; atomic `HostReleasePointer` temp + `fsync` + `rename` + dir `fsync`.
- Compatible switch and compatible rollback succeed; incompatible rollback denied (`78`) with pointer untouched and `admission_closed_on_unsafe_rollback = true`.
- Terminal (`Confirmed`/`Aborted`) and `Unknown` states never execute a second host switch.
- Zero shell commands, zero SQL transactions held during host I/O.

## Unit Test Coverage (`crates/runtime/src/core_ops/release_controller.rs`)

1. `prepare_execute_upgrade_and_compatible_rollback_with_status` — live DEV-21 OP trust/sessions/JIT/proof upgrade + compatible rollback, `Debug` secret redaction, reused proof (`AuthorityDenied`) and fresh-proof repeat on `Confirmed` (`OperationAlreadyConfirmed`).
2. `revocation_between_prepare_and_execute_blocks_execute` — proves both `revoke_op_grant` and `revoke_op_session` between `prepare` and `execute` block `execute` (`AuthorityDenied`, `78`) leaving pointer untouched.
3. `expired_op_proof_and_session_rejected_against_os_clock_even_with_forged_now_utc` — proves expired proof (`>120s`) and idle-expired session (`>1800s`) are rejected against OS `SystemTime` even when payload `now_utc` claims earlier time, plus missing store and wrong manifest digest rejections (`78`).
4. `denies_incompatible_rollback_and_preserves_pointer_with_admission_closed` — unsafe rollback denied (`78`), pointer preserved, `Aborted` + `admission_closed_on_unsafe_rollback = true`, execute on aborted journal blocked.
5. `post_intent_crash_records_unknown_and_blocks_repeat_switch` — simulated post-intent crash leaves `Unknown` with pointer untouched and blocks both repeat `execute` and new `prepare`.
6. `rejects_traversal_bad_auth_tampered_artifact_and_lock_contention` — traversal (`78`), `TENANT_SESSION` & self-approval (`78`), lock contention (`75`) preserving unconsumed proof until lock release, and tampered binary (`78`).

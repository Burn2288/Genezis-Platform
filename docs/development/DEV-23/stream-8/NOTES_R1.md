# DEV-23-CORRECTION-R1 Stream 8 Notes — `B23-02` Authoritative Recovery Verification

Owner: `s8`  
Exclusive R1 files:
- `crates/runtime/src/core_ops/restore_budget.rs`
- `docs/development/DEV-23/stream-8/NOTES_R1.md`

## 1. `B23-02` Remediation Implemented

Added `pub fn verify_authoritative_recovery_state(state_path: &Path, recovery_trust_path: &Path) -> Result<RecoveryProjection, RestoreBudgetError>` inside `crates/runtime/src/core_ops/restore_budget.rs`:

1. **Strict Non-Symlink Regular File Validation:** Both `state_path` and `recovery_trust_path` are validated against empty paths, `..` traversal, parent symlinks, file symlinks, and non-regular files.
2. **Independent Trust Registry Pinning (`ColdRecoveryTrustRegistry`):** Loads `recovery_trust_path` (`trust_domain == "GENEZIS_COLD_RECOVERY_CONTROL_V1"`, non-empty `deployment_id`/`issuer_id`/`key_id`/`public_key_b64`, non-weak Ed25519 `VerifyingKey`). Never lets `store.pinned_ack_public_key_b64` override the independent `recovery_trust_path` key.
3. **Strict Authoritative `RecoveryControlStore` Deserialization:** Explicitly checks that all 19 authoritative `RecoveryControlStore` keys (`authority_state`, `privacy_state`, `required_targets`, `verified_ack`, `unknown_effect_ids`, `privacy_storage_root`, etc.) exist in the top-level JSON object before deserializing, preventing raw `RecoverySnapshot` or `RecoveryProjection` DTO JSON from ever passing via `#[serde(default)]`.
4. **Exact Genesis Verification:** Permits Genesis projection without `RecoveryReadyAck` strictly when all post-cold indicators are absent AND `privacy_state.restore_barrier` is `Normal` with `fence_token == 0` and empty `required_restore_targets` (contradictory history fails closed with `GenesisResetForbidden`).
5. **Full Post-Cold Re-Verification:** For any post-cold state:
   - Requires `cold_restore_ever_started == true`, `generation >= 1`, `fence >= 1`, non-empty `case_id`, `lease_id`, 64-hex `target_set_sha256`, non-empty `required_targets`, and safe `privacy_storage_root`.
   - Loads unrolled `ExternalControlStore::load_strict` and verifies `ext.current_restore_generation == store.generation`, `ext.fence_token == store.fence`, and `privacy_state.restore_barrier` generation/fence parity.
   - Recomputes `compute_target_set_sha256(&store.required_targets)` and checks exact parity with `target_set_sha256` and `privacy_state.restore_barrier.required_restore_targets`.
   - Re-evaluates every mandatory target's 5-lane quorum via `quorum::evaluate_quorum(&store.privacy_state, &ext, &req.required_watermark_id, true)` (`"confirmed": true`) plus exact current-generation `ConsumerLane::Restore` ACK with matching `manifest_digest`.
   - For `RestoreLocked` / `ReopenPending`: returns fail-closed locked/reopen `RecoveryProjection` (`valid_recovery_ready_ack_generation: None`, `privacy_and_unknown_barriers_clear: false`).
   - For `Normal`: requires full 5-lane confirmation on all targets, `privacy_state.restore_barrier` open (`Normal` + `ready_acknowledged`), `unknown_effect_ids` parity, `verified_ack` present with `ack.public_key_b64 == trust.public_key_b64`, cryptographic Ed25519 `verify_strict` via `verify_recovery_ready_ack`, and `valid_recovery_ready_ack_generation == Some(store.generation)`.

## 2. Preserved Invariants & Verification
- `B22-01` (`DELETION_PENDING` until 5th `RESTORE` ACK) and `B22-02` (multi-target mandatory restore quorum) remain 100% intact.
- `B23-03` (`RecoveryAuthorityKind` strictly requires `ColdRestoreController`, never accepting Tenant/Primary OP/cold-receipt escalation) remains 100% intact.
- Zero `chrono::Utc::now()` calls, zero new crates in `Cargo.lock`, zero imports of `super::authority_port` or `super::readiness` (safe parallel Wave 1 build).
- Added unit test `verify_authoritative_recovery_state_rejects_raw_dto_spoofed_booleans_and_wrong_trust` covering Genesis, raw DTO rejection, spoofed boolean rejection, locked/reopen projections, wrong-trust-key rejection, tampered ACK rejection, and full authoritative post-cold reopen.

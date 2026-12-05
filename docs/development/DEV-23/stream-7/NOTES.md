# DEV-23 Stream 7 (`s7`) — Release Controller (`RELEASE-SWITCH-V1`) Notes

## Exclusive Owned Files

1. `crates/runtime/src/core_ops/release_controller.rs`
2. `docs/development/DEV-23/stream-7/NOTES.md`

Base commit: `1c98aacbdf682f1af726ae0025e0ea239a297d04` (`origin/dev/dev-23-core-runtime-operations`).
Zero changes to `Cargo.lock`, `vendor/`, `docs/d2/v2/`, `DEV-10`/`DEV-11` SQL, or any other stream's files.

## Public API Summary (`genezis_runtime::core_ops::release_controller`)

### Error & Exit Code Taxonomy (`ReleaseSwitchError`)

| Variant | Safe Code | Exit Code |
|---|---|---|
| `LockBusy` | `RELEASE_SWITCH_LOCK_BUSY` | `75` (`EXIT_TEMPFAIL`) |
| `IoUnavailable` | `RELEASE_SWITCH_IO_UNAVAILABLE` | `69` (`EXIT_UNAVAILABLE`) |
| `InternalInvariant` | `RELEASE_SWITCH_INTERNAL_INVARIANT` | `70` (`EXIT_SOFTWARE`) |
| `InvalidInput`, `PathOutsideAllowlist`, `SymlinkNotAllowed`, `AuthorityDenied`, `ArtifactVerificationFailed`, `IncompatibleSchema`, `IncompatibleRollback`, `JournalInvalid`, `JournalNotPrepared`, `OperationAlreadyConfirmed`, `OperationAlreadyAborted`, `OperationUnknownBlocked`, `PointerMismatch` | Fixed uppercase code (`Display` never echoes paths/secrets) | `78` (`EXIT_CONFIG`) |

### Key Types

- `SwitchOutcomeState`: `NotSwitched`, `Confirmed`, `Aborted`, `Unknown` (`SCREAMING_SNAKE_CASE` serde).
- `ReleaseSwitchAuth`: validated OP authority envelope loaded via `load_auth_from_fd_or_path(fd_or_path)` (supports `/proc/self/fd/<n>` or non-symlink regular file; redacted `Debug`). Enforces `auth_kind == "OP_SESSION"`, non-empty `op_case_id`/`jit_grant_id`/`independent_approval_id`, optional `approver_principal_id != principal_id`, exact `bound_target_release`, and valid non-expired UTC timestamps.
- `HostReleasePointer`: single-file atomic release pointer (`generation`, `release_id`, allowlisted relative `release_dir`, verified manifest/binary SHA-256, schema window, `last_operation_id`).
- `HostSwitchJournal`: durable `fsync`ed switch journal tracking `prepared`, `intent_written`, `outcome`, `admission_closed_on_unsafe_rollback`, and safe `last_error_code`.
- `HostControllerLock`: shared exclusive `O_CREAT | O_EXCL` (`0600`) host lockfile guard with RAII cleanup (`Drop`) and contention mapped to `LockBusy` (exit `75`). Shared across `prepare`, `execute`, `status`, and `seed_initial_host_pointer`; never spans SQL transactions.
- Report DTOs: `ReleasePrepareReport`, `ReleaseExecuteReport`, `ReleaseStatusReport`.

### Entry Points for `s3` CLI & `s9` Functional Tests

- `load_auth_from_fd_or_path(fd_or_path: &str) -> Result<ReleaseSwitchAuth, ReleaseSwitchError>`
- `seed_initial_host_pointer(releases_root, pointer_path, lock_path, release_id, bundle, now_utc) -> Result<HostReleasePointer, ReleaseSwitchError>`
- `prepare_release_switch(releases_root, pointer_path, journal_path, lock_path, target_release_id, current_schema, auth, trust_override_path) -> Result<ReleasePrepareReport, ReleaseSwitchError>`
- `execute_release_switch(releases_root, pointer_path, journal_path, lock_path, target_release_id, current_schema, auth, trust_override_path) -> Result<ReleaseExecuteReport, ReleaseSwitchError>`
- `execute_release_switch_simulate_post_intent_crash(...) -> Result<ReleaseExecuteReport, ReleaseSwitchError>` (deterministic post-intent crash injector that writes durable `UNKNOWN` intent + `fsync` and stops before touching `HostReleasePointer`)
- `release_controller_status(journal_path, pointer_path, lock_path) -> Result<ReleaseStatusReport, ReleaseSwitchError>`

## Enforced Invariants

1. **Allowlist Containment:** `resolve_allowlisted_release_dir` validates `target_release_id` as a single safe path segment (`[A-Za-z0-9._-]`, no `..`), rejects symlinks at root/target, canonicalizes, and verifies `canon_target.parent() == Some(canon_root)`.
2. **Real Artifact & Compatibility Verification:** Both `prepare_release_switch` and `execute_release_switch` verify actual SHA-256 digests and Ed25519 signature via `super::artifacts::verify_release_bundle`, and verify schema/rollback compatibility via `super::artifacts::check_release_compatibility`. Incompatible rollback writes `Aborted` + `admission_closed_on_unsafe_rollback = true` without modifying `HostReleasePointer` and returns exit `78`.
3. **Crash-Safe Journal & Atomic Pointer:** `execute_release_switch` enforces `outcome == NotSwitched`, re-checks pointer CAS and prepared digests under the exclusive lock, persists `intent_written = true, outcome = Unknown` + `fsync` BEFORE atomically replacing `HostReleasePointer` (temp `0600` + `fsync` + `rename` + parent dir `fsync`), then persists `outcome = Confirmed` + `fsync`.
4. **No Blind Replay on Terminal / `UNKNOWN`:** `Confirmed`, `Aborted`, and `Unknown` journals can never execute a second host switch; `Unknown` also blocks new `prepare` attempts on that journal until resolved.
5. **Shared Exclusive Lock for Status:** `release_controller_status` acquires the exact same `HostControllerLock` as `prepare`/`execute` and never mutates the host pointer.

## Unit Test Coverage (`#[cfg(test)] mod tests`)

1. `prepare_execute_upgrade_and_compatible_rollback_with_status` — signed `rel-v1` -> `rel-v2` upgrade, repeat `Confirmed` rejection (`78`), compatible rollback `rel-v2` -> `rel-v1`, status verification.
2. `denies_incompatible_rollback_and_preserves_pointer_with_admission_closed` — unsafe rollback rejected (`78`), `HostReleasePointer` untouched, `Aborted` + `admission_closed_on_unsafe_rollback == true` persisted, execute on aborted journal blocked.
3. `post_intent_crash_records_unknown_and_blocks_repeat_switch` — simulated crash after durable intent leaves `Unknown` on disk with pointer untouched, blocking both repeat `execute` and new `prepare`.
4. `rejects_traversal_bad_auth_tampered_artifact_and_lock_contention` — `../outside` traversal (`78`), `TENANT_SESSION` & self-approval (`78`), tampered binary (`78`), exclusive lock contention on `prepare` & `status` (`75`), recovery once lock released.

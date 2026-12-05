# DEV-23 Stream 1 Notes — `core_ops::artifacts`

- **Owned files:** `crates/runtime/src/core_ops/artifacts.rs`, `docs/development/DEV-23/stream-1/NOTES.md`
- **Base commit:** `e475ea15ba4d558f2701b2e07b40a36a1c5eed85` (`dev/dev-23-core-runtime-operations`)
- **Toolchain target:** Rust `1.85.0` (edition 2024, `--locked`, zero new dependencies)

## Summary of Implementation

1. **`create_signed_test_release(...)`**
   - Copies the real binary (`binary_source`) into `<release_root>/bin/genezis-core` (mode `0755`).
   - Writes synthetic static assets (`static/app/index.html`, `static/app/assets/app.js`) alongside the canonical `ReleaseManifest` payload layout (`web/index.html`, `web/assets/app.js`, `web/vendor/telegram-web-app.js`, `migrations/phase0.sql`, contiguous numbered `migrations/0001_phase0.sql`..`migrations/<N>_schema.sql`, `LICENSES/LICENSE.txt`, `sbom.json`, `vendor-lock.json`, `release.json`).
   - Records `compatible_rollback_from`, schema compatibility bounds, and SHA-256/byte-length digests of `static/app/*` inside signed `sbom.json` so `release.json` remains 100% closed against `genezis_contracts::release_manifest::ReleaseManifest::parse` (exact 17 root fields).
   - Computes real SHA-256 digests over exact payload bytes, canonicalizes `release.json` and `MigrationPlan` via `crate::release_integrity::verify_integrity`, signs `release-authorization.json` with Ed25519 (`ed25519_dalek` over RFC 8785 canonical JSON without `signature`, URL-safe unpadded base64), and writes `release-trust.json` compatible with `crate::release_authorization::TrustedIssuerRegistry::from_trusted_json`.
   - Performs an in-memory self-verification pass through `crate::release_verification::verify_release` before writing to disk.

2. **`verify_release_bundle(...)`**
   - Walks `release_dir` with `fs::symlink_metadata` rejecting any symlink or special file.
   - Verifies exact payload bytes and digests via `crate::release_integrity::verify_integrity`, verifies `static/app/*` byte lengths and SHA-256 hashes against signed `sbom.json`, and verifies the Ed25519 signature, trust scopes, and validity window via `crate::release_verification::verify_release`.
   - Rejects any modified payload byte with `ArtifactOpsError::DigestMismatch` (exit `78`), invalid signatures with `ArtifactOpsError::SignatureInvalid` (exit `78`), and invalid trust registries with `ArtifactOpsError::InvalidTrustRegistry` (exit `78`).

3. **`verify_with_trusted_context(...)`**
   - Calls `crate::installed_release_verifier::verify_installed_release_identity(auth_path, trust_path)` for `/etc/genezis/release-verifier/context.json` (`st_uid == 0`, mode `0600`).
   - Maps unprovisioned context / time unavailability cleanly to `ArtifactOpsError::TrustedContextUnavailable` (exit `69`), and custody/trust/signature/change violations to `ArtifactOpsError::TrustedContextInvalid` (exit `78`).

4. **`check_release_compatibility(...)`**
   - Parses `target_manifest_path` (`ReleaseManifest::parse`) and verifies the SHA-256 integrity of companion `sbom.json`.
   - Enforces `[compat_min_schema, compat_max_schema]` bounds, allows blank-DB initial install (`current_schema == 0`, `current_release_id == None`), allows forward upgrades within bounds, allows schema rollbacks strictly when `current_release_id` is listed in `compatible_rollback_from` and within schema bounds, and rejects out-of-window or unlisted rollbacks/downgrades with exit `78`.

## Unit Tests Included

- `create_verify_and_detect_tampered_payload_bytes`: creates a signed bundle, verifies intact bundle, tampers a single byte of `static/app/index.html` and `bin/genezis-core`, asserts `DigestMismatch` (exit `78`).
- `compatibility_checks_upgrade_compatible_rollback_and_rejects_downgrade`: verifies blank install, upgrade `1 -> 2`, compatible rollback `2 -> 1`, unlisted rollback rejection (`RollbackNotAllowed`, exit `78`), and out-of-window downgrade rejection (`IncompatibleSchema`, exit `78`).
- `trusted_context_fails_closed_when_not_provisioned`: asserts fail-closed behavior and exit `69`/`78` mapping when `/etc/genezis/release-verifier/context.json` is not provisioned.

# Agreed minimal seam

S1 introduces crate-private VerifiedInstalledRelease (or equivalent closed type) with a redacted/nonrevealing identity accessor `deployment_id() -> &str` and a crate-private `verify_installed_release_identity(auth:&Path,trust:&Path) -> Result<VerifiedInstalledRelease>`. Identity is retained from the protected context used by the same verification operation and constructed only after final key/auth/time/pin checks. Existing public `verify_installed_release(auth,trust) -> Result<()>` is a compatibility wrapper around that one implementation. No second read/verifier, config override or production test bypass.

S4 compares exact identity with EffectiveConfig.deployment_id before calling secret resolution; mismatch fixed ReleaseInvalid. SecretPort may open its first config root; after binding the root is immutable for that port. Different root fails before open and preserves existing resolver/currentepoch/retiredhistory. Same root reuses resolver. Staticrestart requires new externally provisioned port; no reset/globalhistory subsystem.

S2/S3 external acceptance uses production public preparation/installed verifier/SecretPort plus actual isolated signed release, readonlyroot custody,UID10001 file roots and syscall evidence. Synthetic cfgtest ports alone are insufficient. S5 owns provisioning/invocation/output retention.

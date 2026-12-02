# Agreed minimal seam

S1 introduces crate-private VerifiedInstalledRelease (or equivalent closed type) with a redacted/nonrevealing identity accessor `deployment_id() -> &str` and a crate-private `verify_installed_release_identity(auth:&Path,trust:&Path) -> Result<VerifiedInstalledRelease>`. Identity is retained from the protected context used by the same verification operation and constructed only after final key/auth/time/pin checks. Existing public `verify_installed_release(auth,trust) -> Result<()>` is a compatibility wrapper around that one implementation. No second read/verifier, config override or production test bypass.

S4 compares exact identity with EffectiveConfig.deployment_id before calling secret resolution; mismatch fixed ReleaseInvalid. SecretPort may open its first config root; after binding the root is immutable for that port. Different root fails before open and preserves existing resolver/currentepoch/retiredhistory. Same root reuses resolver. Staticrestart requires new externally provisioned port; no reset/globalhistory subsystem.

S2/S3 external acceptance uses production public preparation/installed verifier/SecretPort plus actual isolated signed release, readonlyroot custody,UID10001 file roots and syscall evidence. Synthetic cfgtest ports alone are insufficient. S5 owns provisioning/invocation/output retention.


## Exact A2-02 error agreement

Chief selects existing SnapshotError::RestartRequired for a different root on an already bound SecretPort. secrets_root is STATIC and the selected correction enforces the restart boundary. Existing Display remains fixed CONFIG_RELOAD_REJECTED with no root/identity values. This adds no enum or public error channel. S3 external expectations for root-switch phases T02/T04 must expect exactly RestartRequired; ordinary missing-secret/resolver/revoke refusals retain their existing SecretUnavailable classes. S5 provisioning/driver output contract uses this same exact distinction. No any-error weakening and no production edit by a test owner.

S1 verified-identity source ecad16a7076bb178a75637cc4289429d24c78f96, evidence6cceb2ab62a161f2015071504cac777113f719f1; agreed API matches this published code.


## Native fixture time-bound requirement

Existing custody helper defaults to30s protected-context window. R2 real TTL60 acceptance necessarily spans that window. The R2 test-only operator fixture must provision a fresh current context with a protocol-valid positive window no longer than the existing300s maximum, e.g.250s, immediately before nativecaseexecution. Do not change production window checks, wall/monotonic consistency or signing authority. No productionclockoverride. Old default30s fixtures and old expiry negatives keep their original expectations. This is necessary actual fixture validity for the new long-running nativecase, not an exemption from time admission.

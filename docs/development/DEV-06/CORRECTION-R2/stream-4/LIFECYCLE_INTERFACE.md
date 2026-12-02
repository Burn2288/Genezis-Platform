# S4 R2 lifecycle interface

Public startup, SecretPort and SnapshotManager signatures are unchanged.

`prepare_startup` parses and validates EffectiveConfig, then invokes the single installed-release identity verifier from S1. It compares `VerifiedInstalledRelease::deployment_id()` with `config.deployment_id().as_str()` using exact string equality before calling `SecretPort::resolve_required`. No trim, case folding, Unicode normalization, second protected-context read or config-supplied trusted selection is introduced. Verification or mismatch returns fixed `ReleaseInvalid` / `RELEASE_INVALID` without identity values. The standalone verifier CLI remains S1-owned and compatible.

`SecretPort::mounted(epoch)` receives external epoch provisioning and starts unbound. The first successful `SecretResolver::open` binds the effective root and retained resolver; a failed open leaves the port unbound. Once bound, the same root reuses that resolver. A different root returns existing `SnapshotError::RestartRequired` (`CONFIG_RELOAD_REJECTED`) before any attempt to open it. This guard precedes dependency iteration, including missing-secret cases. It does not replace the resolver or change epoch/cache/retired history. A later failed secret resolution also retains the binding and resolver. Failed parse/release stages never reach resolution. `revoke` remains unchanged and updates the port epoch only after successful resolver revocation.

Changing secrets_root requires the existing STATIC drain/restart boundary. There is no reset, global retired history, local epoch generation or production authority constructor. A new port still needs external current epoch provisioning. No snapshot is returned on failed prepare; production activation remains unavailable and complete_startup still returns DependencyUnavailable. SyntheticDeployment and all synthetic success mechanisms are cfg(test) only.

S4 source owns only lifecycle.rs and lifecycle_tests.rs. The S1 dependency is imported without file editing. External S2/S3 cases must execute actual installed verifier and mounted resolver to qualify the production composition; unit synthetic release ports cannot replace that evidence.

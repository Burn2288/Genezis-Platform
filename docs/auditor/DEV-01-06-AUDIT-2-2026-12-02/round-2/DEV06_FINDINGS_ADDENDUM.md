# DEV-06 findings and correction acceptance

Exact subject `5652009cef9e0d66d74512387ded8331736a42de` / `046137e134def3af7785b6a9f917f03c0bd7012a`. Both findings are independent static source conclusions. Expected and predicted outcomes below are review results. Native execution for these cases is **NOT_RUN**.

## A2-01 · Deployment continuity at the release-to-secrets boundary

**Normative basis.** RELEASE_TRUST, Trusted release approval, binds ReleaseAuthorization and its signer scopes to the exact selected deployment. Its Finite documentary negatives deny wrong-deployment admission. BUILD_RUN_CONFIG §§3–4 puts release admission before secret resolution and identifies deployment_id as a static configuration value. DEV-06 ENGINEER_PROMPT §8 and REQUIREMENTS_MATRIX L01 bring that order into the package. Agreement between the protected release deployment and the config deployment is the cross-interface requirement inferred from these provisions. The standalone DEV-05 CLI has no config input and remains outside this finding.

**Public data flow.** `config_snapshot::prepare_startup` loads `EffectiveConfig`, which retains the parsed identity and exposes it via `deployment_id()`. Its `ReleasePort::Installed` passes authorization and release-trust paths to `verify_installed_release`. The latter builds `ExpectedSnapshot` from the protected context, including its deployment ID, and completes the filesystem, signature and final-time checks. The success value crossing back into the lifecycle is unit. The lifecycle then invokes its secret stage with the original config object. No deployment fact crosses the verifier seam for comparison.

| Synthetic correction acceptance case | Expected |
|---|---|
| Matching config and installed deployment IDs with current qualified material | Release prerequisite completes, secret stage may run, downstream ports remain unavailable. |
| Distinct valid config and installed deployment IDs with current qualified material | A fixed release-stage rejection. Secret stage invocation and secret data-open counts both equal zero. |

Use the existing synthetic installed-startup test fixture on a corrected candidate. Hold all non-identity inputs constant. Record returned result and guarded secret-stage observations. Frozen-source inference for the identity disagreement is that no comparison occurs before the secret stage. This evidence concerns preparation only.

## A2-02 · Retired authority carries across resolver replacement

**Normative basis.** BUILD_RUN_CONFIG §4 requires immediate eviction and denial of old authority after explicit revocation, with staged validation and atomic epoch activation on rotation. DEV-06 ENGINEER_PROMPT §7 includes revocation and §8 requires coordination of resolver and lifecycle. REQUIREMENTS_MATRIX I02 requires old-epoch refusal despite cache. API_SEAMS exports `SecretPort::mounted`, `SecretPort::revoke` and repeated `prepare_startup` over a mutable port. The finding applies within one reused port. It does not impose global persistence across process restarts or independently provisioned ports.

**Public data flow.** `SecretPort::mounted` retains the active epoch. `SecretPort::revoke` checks the expected current epoch and delegates retired-state maintenance to its current `SecretResolver`. `prepare_startup` resolves required secrets against the effective root. A root change replaces the stored resolver before the dependency loop completes. The new `SecretResolver` retains the active epoch but starts with empty retired history. Thus relevant retired state is lost even when root selection succeeds and a later required reference fails. The frozen implementation checks proposed epochs against the resolver-local state.

| Synthetic correction acceptance case | Expected |
|---|---|
| Same port and unchanged root after explicit retirement | Previously retired authority remains refused. |
| Same port and successful preparation with a different provisioned root | The prior retirement remains in force, or root replacement is rejected before changing the port. |
| Same port and later reference failure during preparation for a different root | Failed preparation leaves the previous retirement protections in force. |

Use benign fixture roots and a guarded result stream in a corrected lifecycle test. Observe public results, current-epoch continuity and retirement denial. The synthetic authority results and error labels suffice without retaining any resolved bytes. Frozen-source inference is loss of the old resolver's retired set on replacement.

## Evidence custody for correction acceptance

Record the corrected commit/tree, exact test names, expected and actual classified results, toolchain, timestamps and redacted observations. Reuse the current qualification for unaffected criteria. Neither native regression case was executed in this round.

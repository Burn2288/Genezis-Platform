# S1 A2-01 internal installed identity handoff

Code-only source ecad16a7076bb178a75637cc4289429d24c78f96, tree440fa3b9546b97a73e497c7049f05a1e9722429c. Base exact X6′c190b680ac0df28b59b3bb8a25030bcdb8ca5a6c. Only installed_release_verifier/mod.rs and tests.rs changed. This evidence is a separate delivery commit and does not change the qualified source subject retroactively.

`verify_installed_release_identity(auth,trust)` is crate-private and returns a closed `VerifiedInstalledRelease`; its crate-private `deployment_id()` borrows the exact protected context identity. Construction is after all old final pin/custody, time/elapsed and selected-key/auth rechecks. It moves the already parsed protected context field. No second read, config override or alternative verifier exists. Debug in compact/pretty formats is a constant redacted string. Public unit-returning entry point remains a one-call wrapper over the same implementation; CLI source is unchanged.

Rust/Cargo1.85.0: installed verifier component16/16 and core check exit0. Two expected unused-private-seam warnings remain until S4 integration; do not hide them with an artificial allow attribute. Existing manifests/lock/toolchain/apps/core are byte-identical to base. Logs and hashes are in RESULT.json.

The new private test fixture exercises exact accessor and redacted Debug plus both function signatures; it is not an installed custody success and not production authority. Real A/B mismatch-before-secrets and full CLI/regression qualification remain assigned to S2/S4/S5. No full qualification, independent audit conclusion, main change or DEV07.

OWN_SCOPE_COMPLETE for S1's component. Historical source/delivery/M/D2 remain untouched. Evidence-only delivery SHA is reported externally without recursive self-reference.

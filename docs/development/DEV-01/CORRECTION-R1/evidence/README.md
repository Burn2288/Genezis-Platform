# DEV-01-CORRECTION-R1 — S5 baseline and frozen-check preparation

Preparation baseline `a71eb3e0cbef12a4dc711a72eda8827dfb6470c7`. Only this new evidence/checker directory is owned/edited by S5. D2, auditor files, prior evidence, production code, main and chief integration branch remain unchanged. Personally executed, no additional AI agents/sessions/reviewers.

## Actual baseline

Old tested X `a32fd788b43bff19634e12fd5e50f46c78a7f331`, tree `b7d11f4d31e9325cfc65150d4fe3a4327bb34be4`.
New checker source `7dfcb83d1cd4d962acccee3ebaae3a17fa7fd867`, tree `7258752e95a65a97044c0b67ae1ea1c47443d324`.

Executed:

```sh
PYTHONDONTWRITEBYTECODE=1 python docs/development/DEV-01/CORRECTION-R1/evidence/run_checks.py \
 --repo /workspace/s5 \
 --source-sha a32fd788b43bff19634e12fd5e50f46c78a7f331 \
 --source-tree b7d11f4d31e9325cfc65150d4fe3a4327bb34be4 \
 --checker-sha 7dfcb83d1cd4d962acccee3ebaae3a17fa7fd867 \
 --mode baseline --output /tmp/dev01-r1-s5-baseline-7dfcb83 \
 --cargo-home /workspace/dev01-s5-tools/cargo \
 --rustup-home /workspace/dev01-s5-tools/rustup
```

Actual checker exit0 means **BASELINE_TWO_FINDINGS_REPRODUCED**, not loader conformance. Seven commands have actual=expected exit0: rustc/cargo version, Linux/glibc, `cargo +1.85.0 build -p genezis-runtime --locked`, external rustc harness compile and harness execution. Only old runtime was built; no corrected candidate release/workspace/CLI qualification was run. Fresh target/archive used, all1873old source files unchanged.

All12auditor inputs are copied byte-for-byte from the accepted audit package. No test expectations changed. `probe.rs` invokes actual `genezis_runtime::config::from_bytes` against the unchanged runtime rlib, outside the workspace. The sole interface adaptation from auditor harness is Display→Debug for printing config_version, allowing the approved PositiveInteger without imposing a Display API or changing accept/reject meaning.

Actual results:6/12 match static expectations;6/12 reproduce the two findings. R1-01: all3u64::MAX+1 documents rejected. R1-02: short/decimal/hex IPv4 same-origin documents accepted. Literal same origin rejected, genuinely separate origin accepted, baseline/decimal_one/scaled_one_400/scaled_one_fraction_400 accepted. Precise inputs, answers, command exits/log hashes, source/checker pins, environment controls and actual rlib/probe digests are in baseline/RESULT.json and14raw logs. Source-input schema shape claims in copied case metadata remain historical audit evidence; S5 outcome comes from actual Rust loader calls, not a Python substitute.

Rust/Cargo1.85.0, Linux6.18.57 x86_64 GNU, glibc2.41 observed. No product startup, DB, listener, provider, secret resolution, live data, deploy or purchase. No general security or bitwise reproducibility claim.

## Final X-prime gate — not executed

Chief must integrate the checker/probe/case/allowlist bytes and provide exact X-prime/tree. Invoke the checker from that exact source with `--mode final --checker-sha X_PRIME --source-sha X_PRIME --source-tree EXACT_TREE --qualification-authorized` and a new output directory. No final run is authorized merely by this preparation commit.

Final mode performs actual release workspace locked build, help/version/64 cases and workspace Rust tests, then compiles the external harness against the exact release runtime rlib and executes all12same finding cases. Both scaled400regressions remain mandatory. All12expected decisions must match. Actual successful test names are captured; no prior report is used as test success evidence. S2/S4 own exact PositiveInteger semantics/bounded ranges/URL lexical/parser regression tests; their new source and assertions must be reviewed with the integrated candidate before final declaration. This checker does not replace those Rust assertions or either independent audit.

artifact_paths.json enumerates15baseline and31future final paths. Final delivery adds only the31listed final files; existing inputs and historical baseline evidence cannot change after X-prime. Validate whole Git tree path/mode/blob equality from X-prime to delivery, plus each consumed source/checker/lock/fixture/test byte. Report delivery SHA/tree externally, avoiding self-SHA.

Current status: **BASELINE_REPRODUCED_CHECKER_READY_WAITING_CHIEF_X_PRIME**. OWN_SCOPE_COMPLETE not yet assigned because final qualification is pending. Independent audit1 remains CHANGES_REQUIRED, audit2=UNASSIGNED, achieved_level NONE. Five other DEV-01 criteria are historical accepted facts; this preparation does not relabel their source or assign overall READY/PASS.

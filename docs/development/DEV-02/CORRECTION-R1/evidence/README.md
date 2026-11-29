# DEV-02-CORRECTION-R1 — S5 original86probes and clean final preparation

Status **BASELINE_REPRODUCED_WAITING_CHIEF_X_PRIME**. Assignment source `4afd9298c37781dd11943d086cf8ba18213dfd65`, tree `f1cfdd95f272d3a475e9a693a65a3b923cd799ba`. Historical D2/DEV-01/R1/DEV-02/auditor evidence are unchanged. Only new CORRECTION-R1 fixtures/evidence are added by S5. No additional AI agents/sessions/reviewers used.

## Actual baseline

Tested old X2 `26e8928fe4932e0106ac1d029ed48d13c5ab0e4e`, tree `718c80eb70c343ee029965d7a4042670ef0d5782`. Checker source `e2b282f1c7aef7facef54ba2ce212381d9c44a6d`, tree `111e6c945f8297ed5a424e141f8b6554e528e82c`.

```sh
PYTHONDONTWRITEBYTECODE=1 python docs/development/DEV-02/CORRECTION-R1/evidence/run_checks.py \
 --repo /workspace/s5 \
 --source-sha 26e8928fe4932e0106ac1d029ed48d13c5ab0e4e \
 --source-tree 718c80eb70c343ee029965d7a4042670ef0d5782 \
 --checker-sha e2b282f1c7aef7facef54ba2ce212381d9c44a6d \
 --mode baseline --output /tmp/dev02-r1-s5-baseline-e2b282f \
 --cargo-home /workspace/dev01-s5-tools/cargo \
 --rustup-home /workspace/dev01-s5-tools/rustup
```

Checker exit0 means **BASELINE_7_MISMATCHES_REPRODUCED**, not component conformance. Seven actual commands returned0: Rust/Cargo versions, Linux/glibc, `cargo +1.85.0 build -p genezis-runtime --release --locked`, external Rust harness compile and execution. Fresh archive/target, all2064source file hashes unchanged. No corrected candidate/full workspace/CLI qualification was performed.

All86original audit cases and expectations in cases.jsonl are byte-identical to source4afd's auditor input. probe.rs, provenance and duration_oracle also remain byte-identical. Harness linked exact old runtime and serde_json release rlibs; no product source, manifest, lock or test instrumentation was modified. Actual86observation rows equal the auditor's original rows exactly:79matched/7mismatches. All five invalid leap inputs ACCEPT; both over604800intervals ACCEPT; the real1990leap exact-limit positive remains ACCEPT. Raw outputs, exact argv/exits, runtime/harness/library hashes and full input manifest are in baseline/RESULT.json and14logs.

The independent finite duration oracle (copied unchanged) gives604800seconds from1990-12-25 to1990-12-31T23:59:60Z,604800.0000000001 to that slot plus1e-10, and604801to following midnight. It uses RFC3339's explicit historic event and exact Fraction, not Chrono/POSIX as its truth oracle. This is no general current-time provider. The S4 normalizer/table remain its sole physical ownership; S5 does not edit those product files or broaden scope to time provisioning/network/startup.

## Final checker, only after exact chief X-prime

The new source-contained runner requires exact commit/tree/checker SHA and --qualification-authorized. Baseline mode can only target immutable old X2. Final mode requires checker_sha=source_sha and verifies all copied fixture bytes against immutable auditor source4afd.

Final first executes the **unchanged original DEV-02 runner from X-prime** in a fresh archive/target. Its actual source pin,17command exits,34raw logs and full RESULT are captured as a nested clean_regression; its historical format labels do not change the current audit state. It performs release workspace --locked, actual CLI and all current Rust tests, the151DEV02vectors, OpenSSL pinned vector, and12old external DEV-01 R1 probes. The new wrapper requires every original63Rust test name to have actually passed, not inherits prior outcomes. It additionally requires unsupported `artifact verify`=64, recompiles the unchanged auditor harness against the new release library, feeds **the same86case bytes**, checks every original expected response and requires86/86matched.

Invoke from exact X-prime only:

```sh
PYTHONDONTWRITEBYTECODE=1 python RUNNER_EXTRACTED_FROM_X_PRIME \
 --repo /workspace/s5 --source-sha EXACT_X_PRIME --source-tree EXACT_TREE \
 --checker-sha EXACT_X_PRIME --mode final --output NEW_SCRATCH_DIRECTORY \
 --cargo-home /workspace/dev01-s5-tools/cargo \
 --rustup-home /workspace/dev01-s5-tools/rustup --qualification-authorized
```

No new deps. Rust/Cargo1.85.0; baseline environment Linux6.18.57 x86_64 GNU/glibc2.41 recorded. Final environment and binary digest come from actual new execution; no universal reproducibility claim. All raw logs retain bytes including trailing blank lines.

artifact_paths.json enumerates15baseline paths and41future final paths (RESULT+40logs). After X-prime add only the41final paths; existing inputs, tests/checkers/fixtures, historical baseline and old evidence remain immutable. Verify whole Git path/mode/blob equality and consumed-byte hashes from X-prime to delivery, with actual remote SHA/tree reported outside artifacts to avoid self-SHA.

S5 preparation is not OWN_SCOPE_COMPLETE: final clean run awaits chief X-prime. DEV02.audit1 remains CHANGES_REQUIRED pending re-audit; audit2UNASSIGNED. No independent PASS/overall READY. No live/DB/startup/full artifact verifier/deployment or next package work.

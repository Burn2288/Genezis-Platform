# S5 DEV06 qualification program

Assignment base9faa5a302d0565a30c634a0612ebbe4a145cdcdd/tree
1bc13a65637d010266569d41e1f64b631a8c14a5. Full A–N scope from Chief's
published ENGINEER_PROMPT at7ad61fbdcc21e038d4b484c5d5db95c684672697 applies.
No DEV06B, subagents, extra AI sessions, reviewer or automatic auditor launch.

## Prepared independent inputs

`fixtures/generate.py` derives105 config vectors from the frozen schema and
accepted DEV01 fixture, plus23 filesystem scenarios and all52 classifications.
Expected outcomes come from the contracts, never from a product verdict. Fixture
source may contain public synthetic marker bytes. Those are not resolved outputs.

`crates/runtime/tests/dev06_config_runtime.rs` binds the accepted static loader:
corpus, every default/provenance,64KiB bounded read and redaction.
Effective/resolver/snapshot/startup consumers now follow Chief API_SEAMS.md
at b68ade3. Ten ordinary tests and three explicitly isolated tests are defined. This preparation is not full qualification.
`SEAM_REQUIREMENTS.md` records observed owner API mismatch and consumer needs.

The source matrix covers every group A–N and35 normative rows. Its actual column
remains NOT_RUN_ON_X until frozen qualification; generated REQUIREMENTS_RESULTS
will carry individual actual/evidence references. Missing dependencies are
UNAVAILABLE/NOT_RUN, never fake READY or a successful production integration.
Synthetic CAS/audit/epoch/release ports exist only inside labelled tests.

## Real filesystem prerequisites

`check_secret_environment.py --output NEW_DIR` provisions separate isolated
Docker volumes, writes original synthetic fixtures as UID0, assigns actual secret
UID10001/exact0600, then checks as UID10001 with all capabilities dropped. A real
child volume mount verifies openat2 NO_XDEV through EXDEV. No host /etc mutation,
setuid, UID/mode relaxation or fakeroot layer is used. It emits only metadata and
booleans and explicitly says product_resolver_executed:false.

Tool image uses the accepted DEV05 pinned Debian/Python/strace image. Production
resolver qualification later links the real S3 component and exercises these
same objects as UID10001; Python capability checks cannot replace it.

## Secret non-disclosure

Resolved values, copies and hashes must never be published. expose-style borrows
may return only predicates for assertions. Use assert!(predicate) with fixed case
IDs, never assert_eq! on actual secret bytes or formatted diagnostics. Do not
print refs/paths/values through Debug. The runner must inspect child output before
writing an artifact and suppress any unexpected private output. Syscall tracing
uses file/process/network categories without read/write data buffers. Setup and
fixture mutation are explicitly test-only operations, separate from product calls.

`privacy.py` checks both captured streams before either is persisted or hashed.
Known fixture bytes, their single-LF normalization and long repeated prefixes
are blocked with a fixed error. This supplementary guard does not replace
predicate-only tests or prove safety of arbitrary transformed diagnostics.
`fixtures/snapshot_cases.json` records18 independent J/K/L scenarios without
speculative Rust imports. These are plans, not executed product checks.

## Required final program

Before exact X, publish all program inputs separately from evidence. Final only
on Chief's fixed source/checker SHA/tree, with fresh source/target, Rust/Cargo1.85
locked release/workspace tests,209 accepted Rust names plus all new tests, and
unchanged DEV05-R1 runner semantics:89+9+31,66/35/151/12/86/106 and49.
Use Python3.12 venv --copies with the four accepted signing pins. Freeze an exact
output allowlist and per-requirement execution bindings before X. Verify every
source byte/mode/type and published blob, and raw log hashes. Reporting-only
additions do not trigger another expensive run. Source SHA and delivery SHA are
separate; RESULT never includes its own delivery SHA.

The real resolver suite checks23 fixture cases plus distinct version cache entries,
nested recovery, revoke and retired epochs. The second explicitly isolated test
checks actual TTL60s without extending on a cache hit, using a labelled test-only
writer and61s elapsed time. The ordinary cargo invocation deliberately reports all three
as ignored; check_secret_environment.py --runtime-binary BINARY --with-ttl must
execute them explicitly and require one passed test per invocation. Absence or
failure is UNAVAILABLE with nonzero exit, never environment-only success.

Host-built test binaries use copied host ABI libraries via an explicit loader in
the pinned Docker image. Runtime binary, libraries and helper inputs are hashed
as program/tool inputs, never as resolved secret outputs. The product container
still uses UID10001/read-only mounts/cap-drop ALL/network none. Fixture rotation
runs in a separate labelled test-only writer with its own writable volume mount.

## Source-only full runner, waiting for exact X

State: SOURCE_PROGRAM_PREPARED_WAITING_CHIEF_EXACT_X.
Use `python3 evidence/source_preflight.py` from this package to reproduce the
source-only checker checks. The fixed inventory currently has1435 publication
artifacts and47 explicit program inputs; the full Git tree is checked separately.

`run_checks.py` is the full outer qualification entrypoint. It requires Chief's
exact source SHA/tree, identical checker SHA and explicit qualification flag.
No qualification is authorized merely by publishing this source. Before X only
syntax, inventory, privacy/checker self-checks and `cargo test --no-run` were used.
The installed startup test has not yet been executed or assigned PASS.

The runner invokes unchanged DEV05-R1 final mode, preserving89+9+31 real CLI
cases,66 release variants,35 signed path controls,151 vectors,12 findings,
86 audit probes,106 UTC probes and49 directory probes. It verifies all209
accepted Rust successes by name/multiplicity, plus every discovered ordinary
test. Three isolated test names must be discovered and then executed explicitly.
The inherited chain provides a fresh source/target and Rust1.85 locked workspace
release build/test, without changing accepted DEV01–DEV05 programs or evidence.

`startup_suite.py` provisions five fresh isolated cases, using freshly generated
independent signed material from the accepted Ed25519/JCS source generator.
Real context is installed at the fixed production path, with actual root dev/ino
and a fresh30s UTC window. The actual installed verifier is called by
prepare_startup; no alternate verifier, successful release stub or candidate
execution is used. Secrets retain actual UID10001/0600. Startup runs as a test-only
UID0 custody operator with only DAC_OVERRIDE to read both UID0 registry and
UID10001 secret custody. Separate resolver tests run UID10001/cap-drop ALL.
All product mounts are read-only, network is disabled and the root filesystem is
read-only. Only test evidence has a writable volume; provisioning is separate.

Success and pilot-shaped cases must prepare an immutable snapshot, then report
all eight future dependency ports unavailable, fail complete_startup and refuse
public activation through unavailable authority ports. Config/release/secret
negative cases prove ordering through actual file syscall traces. Trace scope is
file/process/network with no read/write buffers. The verifier may read migration
bytes to verify them; it never executes the candidate or SQL. Extra exec/network,
file write or non-thread process creation attempts reject the case. Successful
CAS/audit/local snapshot mechanics remain the labelled cfg(test) S4 coverage;
there is no production success adapter or READY claim.

`qualification_matrix.py` binds all35 rows A–N to exact executed names and
isolated case results; absent evidence yields NOT_RUN and fails final status.
`artifact_paths.json` is the exact publication allowlist; scratch source, targets,
runtime binaries/libraries and tool copies remain private staging, with input
hashes recorded. `prepare_manifest.py --check` checks the frozen source inventory.
`verify_delivery.py` verifies all published blobs against separate source/delivery
SHAs and the raw artifact hashes without inserting a self-delivery SHA.

Invoke only after Chief fixes X (substitute exact approved values):

```sh
python3 docs/development/DEV-06/evidence/run_checks.py \
  --repo /workspace/s5 --source-sha "$DEV06_SOURCE_SHA" \
  --source-tree "$DEV06_SOURCE_TREE" --checker-sha "$DEV06_SOURCE_SHA" \
  --qualification-authorized --output /tmp/dev06-final-exact-x \
  --cargo-home /workspace/dev01-s5-tools/cargo \
  --rustup-home /workspace/dev01-s5-tools/rustup \
  --signing-python /workspace/dev05-s5-tools/signing-copies/bin/python
```

No final DEV06 qualification has been run. DEV01…05 audit_1 PASS remains
historical accepted state; DEV06 audit_1 PENDING, audit_2 DEFERRED,
achieved_level NONE. No Core READY, pilot launch, DB activation or DEV07 claim.

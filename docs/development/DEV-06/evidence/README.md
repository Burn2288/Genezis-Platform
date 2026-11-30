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
at b68ade3. Ten ordinary tests and two explicitly isolated tests are defined. This preparation is not full qualification.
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
writer and61s elapsed time. The ordinary cargo invocation deliberately reports both
as ignored; check_secret_environment.py --runtime-binary BINARY --with-ttl must
execute them explicitly and require one passed test per invocation. Absence or
failure is UNAVAILABLE with nonzero exit, never environment-only success.

Host-built test binaries use copied host ABI libraries via an explicit loader in
the pinned Docker image. Runtime binary, libraries and helper inputs are hashed
as program/tool inputs, never as resolved secret outputs. The product container
still uses UID10001/read-only mounts/cap-drop ALL/network none. Fixture rotation
runs in a separate labelled test-only writer with its own writable volume mount.

Full program, remaining real release/snapshot checks, syscall effect tracing and
the final allowlist are still pending. Matrix bindings name the remaining gaps. No final qualification has been run. DEV01…05 audit_1 PASS
remain historical accepted state; DEV06 audit_1 is PENDING, audit_2 DEFERRED,
achieved_level NONE. No Core READY, pilot launch, DB activation or DEV07 claim.

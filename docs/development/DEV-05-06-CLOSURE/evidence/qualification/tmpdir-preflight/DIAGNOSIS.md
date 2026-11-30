# S5 — metadata-sensitive TMPDIR: diagnosis and workflow-only proposal

## Established diagnosis

Run46537532409/job142267329136 failed in the deepest DEV02 `workspace_tests` with
exit101. Its raw guarded stdout has121 passed/1 failed in the runtime unit-test
binary and the assertion at `secret_resolver/linux/tests.rs:115`:
`!same(&before, &stat(root.as_fd()).unwrap())`. The source of this observation is
Chief's published diagnostics at `ac58eedc5ee0f4bcae5e89363c018330c924d0d3`, not a
new replay by S5. Diagnostic artifact15435183005 has GitHub-reported digest
`ad15aeb125e9ca05d9843bb96d905274ca34b7e84bfffb132533c926b9b6e7d7`.
The failure remains a failed qualification attempt.

The operation is creation/write of a regular child file, not chmod. Every field
selected by `same` was equal in that failed comparison. Directory st_size need not
change on entry creation; nlink normally does not change for a regular child;
mtime/ctime need not be distinct for immediate operations. Nanosecond fields are
not a guarantee of unique timestamp updates. This is the unsupported portable
assumption identified independently by S1 in commit080d71b; no product rule is
weakened or reinterpreted here.

The failing run records Linux6.8.0-1073-azure and glibc2.35. Original qualification
logs record Linux6.18.57 and glibc2.41. Neither record establishes the filesystem
magic or before/after Stat values of the original temporary directory. The old
workflow did not explicitly set TMPDIR; Rust uses an inherited TMPDIR or its Unix
default. The exact inherited value and filesystem for the failed process are not
proved by the published data. Do not label the failure 'ext4' or a measured kernel
tick/resolution without those observations. clock_getres would not establish
filesystem timestamp granularity either.

## Fixed, fail-closed infrastructure proposal — not yet accepted or run in CI

Declare a private `/dev/shm/genezis-dev06-<run>-<attempt>` tmpfs directory as the
qualification TMPDIR. Before exporting it, run one infrastructure probe on the
unaltered inherited default temp location for observation, then one probe on the
fixed selected tmpfs for admission. There is no filesystem selection loop,
fallback, delay, timestamp adjustment, retry or product-test rerun.

The standalone Rust1.85 probe uses actual `std::env::temp_dir`, a pinned directory
FD, fstatfs and MetadataExt fields corresponding to X6 `same`. It creates one fresh
ordinary child. Admission requires **tmpfs magic, a changed parent st_size, and
at least512 MiB available**, independent of whether timestamps happened to change.
The source test still runs unchanged and can fail normally in the subsequent
full qualification. If capability is absent, the preflight exits2, the workflow
stops before the product runner and the attempt remains unsuccessful/infra
unavailable. The fixed memory threshold is a scratch-resource prerequisite, not a
claim of measured peak compiler memory or product correctness.

The workflow exports TMPDIR only after successful admission. Inspection confirms
all unchanged X6 nested runners inherit TMPDIR; their filters remove CARGO/RUSTUP
variables and selected compiler flags, not TMPDIR. Target/source archives remain
on their explicit original disk paths. Docker-mounted production-like secret and
release custody paths, UID10001/0600, read-only mounts, versions, TTL and authority
rules are untouched.

This proposal supplies an explicitly checked temporary-filesystem capability. It
does **not** make the original assertion portable across Linux filesystems or
close S1's test-portability concern universally. Chief/auditor must decide whether
this declared qualification environment is acceptable. If a portable test-only
correction is preferred, it needs separately authorized new input provenance;
S5 does not edit X6, M, test expectations or product code.

## Actual local characterization and limits

`local-checks/RESULT.json` records three predetermined infrastructure cases, each
with one observation and zero product execution:

- Native Cloud default: parent size4096→4096; timestamps changed in that sample.
  This sample is not a guarantee or a substitute for the failed hosted VM.
- Isolated Linux tmpfs1GiB, UID1000/cap-drop ALL/network none: size40→60; strict
  capability preflight exited0. No product test was executed.
- Isolated tmpfs64MiB: size40→60, but capacity below the fixed threshold; exit2,
  explicit INFRASTRUCTURE_UNAVAILABLE. There was no fallback or retry.

These are local observations, not a hosted-runner preflight or a successful X6
requalification. The future job will record actual native/selected filesystem,
Rust temp resolution, capacity and all selected before/after metadata fields in
a separate `dev06-tmpdir-preflight-<run>-<attempt>` artifact. Both child streams
are guarded with X6 fixture_patterns before persistence. It is labelled
not-qualification; existing completeness gates/1435-artifact checks remain intact.

Actionlint, Python/YAML/bash syntax and preservation of every existing workflow
step are checked locally. No CI attempt, auditor branch update, full product suite,
source/test correction, main change or audit/merge approval is performed by S5.

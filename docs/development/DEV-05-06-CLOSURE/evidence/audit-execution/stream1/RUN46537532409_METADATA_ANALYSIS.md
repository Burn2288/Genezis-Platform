# X6 metadata test determinism — run46537532409

2026-12-01 Europe/Kiev. Read-only analysis; no tests/build/CI rerun and no X6/M modification.

## Exact source and observation boundary

Chief reports guarded CI diagnostics: workspace_tests, `secret_resolver::linux::tests::exact_service_custody_and_metadata_policy`, `linux/tests.rs:115`,121 passed/1 failed. The downloaded second-run diagnostics were not yet present in the fetched shared evidence branch when this report was prepared, so these observed CI details are explicitly attributed to Chief, not presented as an independently downloaded artifact.

Read exact X6 `ec2534650b3b61b9c6fa7c281153ac7987bee980` secret_resolver/linux.rs and linux/tests.rs, byte-identical to M. The failing code is:

```rust
let before = stat(root.as_fd()).unwrap();
host::write(t.0.join("new"), b"synthetic").unwrap();
assert!(!same(&before, &stat(root.as_fd()).unwrap()));
```

**Important correction:** this exact X6 operation is creation/write of a regular child file, not chmod. Earlier lines mutate synthetic local Stat fields to test owner/mode predicates; they do not chmod the actual root. Do not base remediation on the mistaken operation description.

## Root cause supported by source

`same` compares dev/ino/mode/uid/gid/nlink/rdev/size and mtime/ctime seconds+nanoseconds. It intentionally ignores atime. A new regular directory entry does not change parent dev/ino/owner/mode/rdev and ordinarily does not change parent nlink (unlike adding a subdirectory on conventional filesystems). Directory st_size is filesystem-dependent; Linux does not promise that adding one entry increases it. Therefore this test can depend entirely on the next mtime/ctime being distinct.

Nanosecond **fields** in Stat do not guarantee that each immediately consecutive operation produces a unique timestamp. Filesystem timestamp precision and kernel timestamp-update behavior can map two operations to the same stored timestamp. There is no synchronization, distinct-time precondition or explicit mutation of a guaranteed-different compared field in this test. It is not a deterministic specification of `same`.

Given the reported `!same` assertion failure, both compared Stat records were equal across every compared field by the implementation's own predicate. The exact filesystem type, actual field values and kernel timestamp-resolution mechanism were not included in the observation supplied here. Thus the invalid test assumption is established from source; attributing the actual run to a particular filesystem/kernel tick without those values would overstate the evidence. No compiler, Rust1.85 or cryptographic defect follows from this failure.

## Product significance and qualification

This is a **test determinism / qualification blocker**, not an infrastructure success and not evidence that the resolver accepts a wrong owner/mode or reads a symlink. The policy predicate assertions before line113 are deterministic synthetic-field tests. `same` faithfully compares the selected fields; replacing or weakening it to force success is incorrect.

Product metadata rechecks can detect observable differences, not promise that arbitrary concurrent directory/content mutation always yields unique metadata. Readonly/provisioned custody, pinned descriptors, actual byte/size/type/identity checks and authority epochs remain essential boundaries. This report does not extend an existing non-atomic snapshot guarantee or establish a new race exploit. A separate broader security claim of perfect mutation detection from timestamps alone would require correction, not an assertion that Linux timestamps are universal change counters.

A previous successful qualified run remains evidence that the exact source/tests passed in that recorded environment. It does not show that this test's unstated metadata assumption holds on every Linux runner; current failure prevents calling this replay complete. Never discard the failure, convert it to skip/PASS, rerun-until-green or assign audit acceptance from the older run.

## Minimal correct proposal (not applied)

Prefer a **test-only correction** replacing the implicit child-entry timestamp expectation with an explicit guaranteed-different metadata field on this private temp root. For example: retain original permissions, toggle one mode bit through a successful chmod on the same owned directory, fstat the pinned FD, assert the mode changed as requested and `same` rejects it, then restore permissions for cleanup. Choose a safe owner-controlled test mode; do not touch provisioned real secret roots or product custody rules. The mode difference makes the assertion independent of timestamp resolution. Optionally add pure Stat field-by-field comparator negatives to check timestamps and every identity/policy field without scheduling dependence.

If a real child-entry-change test is retained as additional environment characterization, explicitly record before/after fields and filesystem/kernel information and label its assumptions. An arbitrary sleep is not a portable correctness proof. Moving TMPDIR to a different filesystem can help characterize the environment but merely changing placement to make this assertion pass does not fix the test's unsupported guarantee.

No product code, Cargo pins, qualified source or frozen contracts need change for this minimal proposal. Since tests are tracked inputs, any accepted test revision must have a new exact checker/source provenance and relevant qualification; it must not be silently represented as an unmodified successful replay of X6/M. Chief/owner determines the authorized correction route. This report requests no automatic rerun or new stage.

## Previous triage update

The new Chief-supplied bottom failure supersedes the earlier ambiguous `steps16` hypothesis: workspace_tests is now the reported failing command. Lower-source step counts and the initial artifact alone did not establish that fact. S5's guarded nested diagnostics expose the missing evidence without changing product semantics. Release cross-review `5e5fbda694d47f45b05da3d87cb966c596aa5d14` remains a source-only report, not a passed CI or audit2 decision.

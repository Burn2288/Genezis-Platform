# S5 DEV04 qualification

Prepared against `502f9c900cae691f582f763152314909c146744d`, tree
`b5a95bd7da83ecca99233f7808a41c3f4bf4c8b5`. S5 owns only
`crates/runtime/tests/dev04_release_filesystem.rs` and DEV04 fixtures/evidence.
The product adapter and combined verifier belong to S3/S4. No additional AI
sessions, subagents or agent reviewers are used.

`run_checks.py` is final-only: chief must integrate all inputs and explicitly
select exact X4 commit/tree. The script itself must be included in X4. Run:

```text
PYTHONDONTWRITEBYTECODE=1 python docs/development/DEV-04/evidence/run_checks.py --repo REPO --source-sha X4 --source-tree TREE --checker-sha X4 --output NEW_SCRATCH --cargo-home CARGO_HOME --rustup-home RUSTUP_HOME --qualification-authorized
```

The unchanged source-contained DEV03-R1 runner extracts a fresh source/target,
uses Rust/Cargo 1.85.0, performs locked release build and workspace tests, then
actually reruns 12/86/106 probes and 35 signed controls with newly linked rlibs.
134 old Rust test names, all 66 old snapshot variants, 151 authorization vectors,
11 new integration test names and expected CLI exits 0/64 are required. Current
CLI `artifact verify` remains unsupported and must return 64; S5 does not implement it.
The immutable exact final allowlist has 51 files: RESULT plus 50 raw logs.
Publication is separate from execution; no self-SHA is embedded in RESULT.

The integration test covers 53 material DEV03 variants, all 35 signed path controls,
file/directory/absolute/escape symlinks, FIFO, socket, invalid UTF-8 filename,
unreadable file and unsearchable directory, file as root, directory as payload,
untrusted/missing context and authorization, migration declarations, actual 17MiB
bytes, immutable owned bytes after disk modification/unlink, and root-FD anchoring
after directory rename. Permission probes require nonroot execution. S3's private
unit tests must supply deterministic read mutation and kernel-read failure coverage;
the final workspace command includes them, without a public test bypass.

Linux capability checks require all four openat2 resolution flags and trusted
kernel procfs. They test symlink ELOOP, traversal and existing mount EXDEV, O_PATH
FIFO classification and pinned regular identity/actual data. This is a capability
check, not a substitute for adapter tests. The environment denies creation of a
new user/mount namespace (`/proc/self/uid_map` read-only). A deterministic adapter
test over a newly mounted temporary child cannot be claimed in this environment;
chief must disposition this limitation before final qualification.

The reader does not provide an atomic multi-file snapshot against a concurrent
writer. Caller selects an independently trusted root FD and external trust/context;
root provenance is not established by a signed candidate. openat2 and procfs are
fail-closed Linux prerequisites. No fallback, arbitrary path reopen, startup, SQL,
permits, live/deploy, D2/history changes or main edits are authorized here.

DEV03 remains `BLOCKED_INDEPENDENT_REPLAY`; engineering checks never assign
independent PASS, full product readiness or achieved level. Until X4 is explicitly
selected and the final runner succeeds, this is source preparation only.

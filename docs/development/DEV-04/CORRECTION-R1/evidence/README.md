# S5 DEV04-R1 qualification

Assignment base `8f965d55d6ef4ad07b34c1a013a9f2b0d3cee0d5`, tree
`722c6fd1d1bf577e090fbd7ff5f25409c3811a53`. Audit finding DEV04-R1-01:
the original filesystem adapter omits directory entries from the owned snapshot,
so empty literal reserved directories can disappear before the integrity gate.

S5 owns only new files beneath DEV04/CORRECTION-R1 fixtures/evidence. No product
implementation, frozen D2, existing checker, old test or evidence file changes.
Product traversal gate and its private tests belong to S3. Scope proposed through
Chief: S5 independently exercises the public reader and combined verifier with
unchanged signed P01_initial, while S3 verifies the traversal implementation and
equivalence of the exact existing literal component rule. No extra AI sessions,
subagents, agent reviewers or independent auditor execution.

## Material and expectations

`generate_cases.py` copies actual independently signed DEV03 P01_initial bytes,
external synthetic registry, selected context and trusted test time. It does not
sign new data or use the runtime as an expected-result oracle. Provenance pins
every original source input, generator and JSONL digest. The same 49 material
trees and exact harness are used in baseline and final:

- 12 negatives: each of `.env`, `node_modules`, `fixtures`, `credentials` at root,
  under web, and inside a deeper otherwise ordinary empty directory tree.
- 37 positives: unchanged P01 plus 12 near-name, case-distinct, Unicode-distinct
  directory components at the same three depths. Ordinary empty trees remain valid.

Baseline requires the old defect to reproduce: both reader and combined accept
all 49, with unchanged file-entry counts. Final requires both to reject exactly
the 12 reserved trees and accept the 37 controls. Combined failures must be the
fixed `InvalidFilesystem` category. The reader error is recorded without assuming
a new public error variant. No credential-content or DB dump classifier is added.

## Execution

The runner must be committed before execution; it checks its own exact Git bytes.
Baseline source is only old X4 `b59637172fe87cd5d60de4ed0901c64b9a19a09f`,
tree `a60abe62043590aed1f7ac8fc0c15088589b4630`. Its checker SHA is the separate
new S5 source commit. Baseline uses the unchanged old source-contained DEV04 runner
to execute clean locked release build and all 163 old tests; nested historical
scope-completion fields do not mean this correction is complete. Then an external
Rust harness links the fresh release rlibs and creates the 49 real temporary trees.

```text
PYTHONDONTWRITEBYTECODE=1 python RUNNER --repo REPO --source-sha SOURCE --source-tree TREE --checker-sha CHECKER --mode baseline --output NEW_SCRATCH --cargo-home CARGO_HOME --rustup-home RUSTUP_HOME
```

Final must wait for Chief's fixed X-prime. Use `--mode final
--qualification-authorized`, with SOURCE and CHECKER both exact X-prime containing
this runner, harness, fixtures and allowlist. Never run final against an interim
candidate. Rust/Cargo1.85.0, fresh source/target, all 163 old names, 66/35/151/12/86/106,
help/version0 and unsupported CLI/artifact verify64 remain required. No new fallback,
privileged mount namespace, SQL/startup/live/deploy/main or DEV05 work is included.

Baseline and final each have an explicit 55-path allowlist: RESULT and 54 raw logs.
Raw logs are preserved byte-for-byte; source SHA differs from delivery SHA, and no
self-SHA is embedded. Results include actual argv/exits, source file hashes,
fixture/harness/checker/library/binary hashes. Before publication recheck source
bytes and Git mode/type against the exact source tree, plus all log digests.

Independent Rust replay remains blocked; DEV03 audit_1 BLOCKED_INDEPENDENT_REPLAY,
DEV04 audit_1 CHANGES_REQUIRED, audit_2 UNASSIGNED. S5 engineering qualification
cannot assign independent PASS, merge readiness or achieved level.

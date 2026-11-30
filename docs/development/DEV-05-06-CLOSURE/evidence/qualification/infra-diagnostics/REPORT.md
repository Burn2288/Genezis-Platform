# Failed CI reporting gap — minimal diagnostic preparation

Base control M: `4c3f0cfe2bc5d3f4eca2a25d5696fc051088b96d`, tree
`6e463651be01d19db030affff3b3eef8b977489a`. Product/checker source remains X6
`ec2534650b3b61b9c6fa7c281153ac7987bee980`. This branch is diagnostic control
preparation only; it does not change either immutable object or a product input.

## Observed failed attempt

[Run46535177764](https://github.com/Burn2288/Genezis-Platform/actions/runs/46535177764),
[job142259091607](https://github.com/Burn2288/Genezis-Platform/actions/runs/46535177764/job/142259091607),
[artifact15434400647](https://github.com/Burn2288/Genezis-Platform/actions/runs/46535177764/artifacts/15434400647).
GitHub metadata reports34089 ZIP bytes and digest
`17707a7f67558d33791f35c83d70ca40a89c959a0f3aa666025f62906dbcca37`.
The job checks out exact M for control and exact X6 for qualification. Its visible
runner result is CHANGES_REQUIRED with1422 missing outputs; ordinary collection
correctly remains INCOMPLETE_REQUIRES_AUDITOR_REVIEW and the job exits1.

S5 read job logs and artifact metadata through the GitHub connector. The connector
produced an archive reference, but this Cloud network policy denied its download
host and api.github.com. S5 did not read or independently verify archive bytes.
The supplied partial-artifact observation (outer/legacy RESULT full_regression
exit1 and lower summary CHANGES_REQUIRED steps16 changed_source_files0) is credited
to Chief, not presented as an independent S5 ZIP inspection.

## Precisely established boundary, underlying cause unknown

Source-contained DEV06 calls DEV05-R1; that calls DEV05; DEV05 calls DEV04-R1.
DEV05 `run(full_regression)` captures its child's streams and asserts exit0 before
loading the child's RESULT or copying nested logs. Its failure therefore prevents
the lower RESULT/diagnostics from becoming ordinary parent outputs. The X6
publication allowlist cannot recover scratch files that were never copied upward.

The deepest *exposed* failed runner is DEV04-R1, not necessarily the origin of the
failure. The exact lower cause cannot be established from the available job log
and supplied partial result. No Rust/test/product defect, permissions failure or
infrastructure root cause is asserted without the missing lower diagnostics.
Existing failed evidence must remain labelled failed; no PASS is inferred.

## Minimal new diagnostic path

The existing workflow steps, trigger, permissions, source pins, main qualification
command and completeness collector remain byte/structure-identical. Two appended
failure-only steps call `collect_failure_diagnostics.py` and upload a separate
`dev06-failure-diagnostics-<run_id>-<run_attempt>` artifact. They do not dispatch a
run or create/update the protected auditor branch.

The helper examines only these fixed directories: output root, `legacy`, and
`legacy/regression` through seven repeated regression components. At each it may
copy only RESULT.json and bounded regular UTF8 `logs/<safe-name>.stdout.txt` or
`.stderr.txt`. It never recursively searches source/target/checker/binaries/material
or arbitrary case directories. Binary/FIFO/symlink inputs fail closed, byte counts
are bounded, and file metadata is rechecked. Known fixture patterns guard both
file names and bytes before destination writes or artifact hashes. Blocked outputs
produce metadata without content or content hashes. Raw CR/LF bytes are preserved.

DIAGNOSTIC_MANIFEST explicitly says NOT_QUALIFIED and diagnostic-only unsuccessful
attempt. Missing/blocked outputs remain unavailable/partial. Successful diagnostic
capture cannot turn the prior failing job green or satisfy any qualification gate.
The ordinary1435-artifact completeness gates are unchanged.

## Validation and handoff

Five offline helper safety tests passed, including deepest raw log retention,
private data/name rejection before writes/hashes, symlink/FIFO/binary denial,
resource bounds and denial of a success invocation or nested destination.
Actionlint1.7.7 passed (pinned release checksum verified; shellcheck disabled).
YAML trigger/permissions and bash syntax were checked without executing shell jobs.
Source/check hashes and guarded validation logs are in CHECKS.json and adjacent
files. No product suite, Docker qualification, new CI attempt, auditor or merge was
launched. Chief retains the failed attempt and decides whether/when a reviewed
new control commit may be used for an authorized attempt.

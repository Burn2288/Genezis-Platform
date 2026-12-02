# DEV06-AUD-F01 / DEV06-CORRECTION-R1 — S1 minimal-diff cross review

2026-12-01 Europe/Kiev. **OWN_SCOPE_COMPLETE_SOURCE_DIFF_REVIEW_NO_BLOCKER**. This assesses only the addressed S3 correction and its provenance; previous completed areas are not reopened. No product edits or full rerun by S1.

Baseline X6 `ec2534650b3b61b9c6fa7c281153ac7987bee980`. Corrected source X6′ `c190b680ac0df28b59b3bb8a25030bcdb8ca5a6c`, tree `cf917526c19ab5d30511f0b0923b73cab6dfeb69`. Separate S3 evidence delivery `02559dbfb45b78342733adca0c5a55ffe9fda618`; its actual tree is recorded in the accompanying JSON. Do not describe the corrected test execution as an unmodified X6/M replay.

## Exact delta and normative sufficiency

Git diff confirms exactly one changed path: `crates/runtime/src/secret_resolver/linux/tests.rs`. The complete production `linux.rs`, including `same()`, is byte-identical. All other X6 entries, including root/workspace manifests, lock/toolchain, frozen D2, historical code/evidence and accepted public API, remain unchanged. The S3 source has X6 as its baseline; the evidence delivery adds only its own addressed evidence directory.

The test sets its private Temp directory mode0700 **before** opening the pinned FD. A subsequent fstat explicitly checks0700. `same(before, repeated_fstat)` confirms that the unchanged selected object is accepted; `same` includes dev/ino and the FD remains live throughout. Successful chmod0750 is followed by fstat of that **same pinned FD**, explicit0750 and an explicit before/after mode inequality. `!same(before, after)` is then forced by a real changed mode field, regardless of timestamp granularity or directory entry size behavior. Mode0700 is restored on the normal path. Temp cleanup remains unchanged; a failed assertion still fails the test rather than manufacturing PASS.

Original synthetic owner/type/mode policy assertions are retained. The timestamp-dependent creation of a regular child is removed only from this assertion. No sleep, TMPDIR/filesystem workaround, retry-until-green, ignored test or relaxed comparator is introduced. This is sufficient for the finding's addressed assertion: it demonstrates rejection of a real guaranteed metadata change and acceptance of the stable initial metadata. It does **not** broaden metadata equality into a guarantee that every possible concurrent modification changes timestamps, nor does it test every `same` field. Those broader claims are not required to fix this single nondeterministic expectation.

The correction preserves BUILD_RUN_CONFIG secret custody and fail-closed checks because production policy/read/identity mechanisms do not change. It is an authorized qualification-test repair with its own source identity, not a normative D2 change or a production security-policy exception.

## Targeted evidence inspected, not rerun

Read S3 repeat.py, HANDOFF, RESULT and exact diff. Independently recomputed all **66** artifact digests listed in HANDOFF against Git blob bytes; all match. Parsed all30 raw targeted stdout files: each contains exactly the addressed successful test name and1 passed/0 failed. Resolver component stdout contains12 actual successful test names and12 passed/0 failed. RESULT contains31 commands, all exit0, source/tree exactly X6′, UID1000 and Cargo1.85.0. S3 records rustc1.85.0 in HANDOFF. This is verification of saved targeted evidence; it does not pretend that S1 independently executed Rust.

The repeat driver fixes30 executions in advance, stops at first nonzero and checks expected inventories; it is not retry-until-green. It has no subprocess timeout, a boundedness limitation of the local targeted driver rather than a false-PASS path: a hung test would fail to complete. Its final status explicitly leaves full CI pending. No correction to this auxiliary driver is necessary to accept the minimal source diff review.

## Decision and boundaries

No blocker identified for this exact minimal test-only correction. Full qualification on the newly fixed exact source remains S5's responsibility, followed by the assigned auditor decision. Do not inherit the historical full X6 qualification as if its test input were unchanged. Do not assign audit2 PASS or authorize main merge from this review.

S1 did not author the S3 diff, but previously recommended deterministic mode mutation and authored historical loader/build/module-export work. That participation is disclosed; this engineering cross review is not an independent auditor identity or whole-project acceptance.

Only this report and its JSON are published in S1's existing report branch. Main, D2 and historical X6/D6/M are not rewritten. No extra agents/sessions, full rerun or automatic auditor invocation occurred.

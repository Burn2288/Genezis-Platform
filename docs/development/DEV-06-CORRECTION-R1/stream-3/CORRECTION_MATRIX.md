# DEV06-AUD-F01: S3 addressed test-only correction

Source baseline X6: `ec2534650b3b61b9c6fa7c281153ac7987bee980`.
S3 source candidate: `c190b680ac0df28b59b3bb8a25030bcdb8ca5a6c`, tree
`cf917526c19ab5d30511f0b0923b73cab6dfeb69`. Its sole parent is exact X6 and its
sole changed path is `crates/runtime/src/secret_resolver/linux/tests.rs`.
Chief integrates the candidate; S3 does not assign final integrated X6′/D6′/M′.

| Requirement | Correction / evidence | Status |
|---|---|---|
| Qualification nondeterminism | Replace directory-entry creation/timestamp expectation with explicit0700→0750 mode mutation | Addressed test-only |
| Positive unchanged control | `same(before, fstat(same pinned FD))` before mutation | Explicit assertion |
| Deterministic negative | Both modes asserted, st_mode difference asserted, `!same(before, after)` via same pinned FD | Explicit assertions |
| Test cleanup | Restore owned directory mode0700 | Preserved |
| Coverage | UID/service0600/type policy assertions and every other test unchanged | Full sole-path/source diff proof |
| Production unchanged | `same`, SecretResolver and every other product file byte-identical | SOURCE_EQUALITY.json |
| Target repetitions | Fixed30 separate cargo test executions, exact full test name, no retries | 30/30 passed |
| Adjacent component coverage | Exact source, all12 resolver tests | 12/12 passed |
| Ordinary environment | Rust/Cargo1.85.0, UID1000, normal std temp directory; no sleeps, TMPDIR override, skip or lucky-retry loop | Recorded |
| Full qualification | S5's full CI on Chief-integrated source | Pending outside S3 |

Historical finding (not overwritten or relabeled):
[run46537532409, job142267329136](https://github.com/Burn2288/Genezis-Platform/actions/runs/46537532409/job/142267329136),
reported runtime121 passed/1 failed at line115. This reference and finding were
supplied by Chief/auditor; S3 does not claim independent replay of that failed CI.
The old control relied on directory timestamp metadata changing after file
creation. The correction observes an explicit mode difference and therefore does
not depend on timestamp granularity or scheduling.

Reproduce from a checkout at the exact source candidate:

```sh
python /path/to/evidence/repeat.py --cargo /path/to/cargo-1.85 --output /new/output/directory
```

Run from the candidate checkout. `repeat.py` can be read from the separate evidence
delivery. It stops on the first failure and never retries;30 is the predeclared
execution count. `results/` contains every stdout/stderr and exit code. This is
addressed engineering evidence, not full CI, audit PASS, main merge authorization
or proof that all filesystem environments have been qualified.

Progress by the assigned correction weights: baseline10 + diff25 + targeted20 +
S3 publication/handoff10 =65%; full CI35 remains pending with S5. Closure25% is
the Chief-provided state, not recomputed by this stream. No product, D2 or main
changes or further development are authorized or performed by this result.

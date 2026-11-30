# S2 — bounded cross-review of other-author runtime components

Exact X6 `ec2534650b3b61b9c6fa7c281153ac7987bee980`, tree `c7b66b4970b93c7e907778cf18e05d4d1dd427c1`, is unchanged in immutable merge subject M `4c3f0cfe2bc5d3f4eca2a25d5696fc051088b96d`, tree `6e463651be01d19db030affff3b3eef8b977489a`.

Six additional public-API probes and two snapshot mechanism race tests matched expected outcomes. No product discrepancy was reproduced within this scope. **This is not audit2 PASS**, production READY, merge authorization or exhaustive certification. S2 authored contracts/effective_config and excludes both from independent coverage here; their types are only supporting dependencies of the foreign runtime.

## Normative and source-derived review

Frozen BUILD_RUN_CONFIG §3/4, especially lines36/38, and §9 lines102–108 require complete atomic snapshots, current authority/audit, fail-closed errors, protected immutable references, UID10001/0600, TTL60s and denial of old epochs regardless of cache. RELEASE_TRUST lines7–15 require current external approval and verification of actual payload bytes without path/symlink substitution. Per-file blobs and SHA256 are in CROSS_REVIEW.json; all reviewed files match X6 and M.

| Other-author component | Reasoning from actual X6 source | New evidence / boundary |
| --- | --- | --- |
| release_filesystem/mod.rs | select uses BENEATH/NO_SYMLINKS/NO_MAGICLINKS/NO_XDEV. reopen classifies pinned objects before data access. check_pin compares metadata and pathname reselection. Traversal returns owned bytes; temporary OwnedFd values close on errors. Directory enumeration reopens the pinned directory rather than sharing the caller cursor. | F01/F02 support cursor independence and error cleanup, not signature authority. |
| installed_release_verifier/{mod,time}.rs | Fixed context and independently provisioned root/registry, root-owned0600 custody and read-only registry. Actual digest/revision, path/inode separation and final context/registry/root/auth pins are checked. AUTH_FILE read uses pinned size plus one detection byte without an artificial protocol cap. Success follows final real UTC window/monotonic-skew checks and verified.recheck_at. | Source review only in this addition. Existing DEV05/R1 custody/expiry suites remain prior evidence; no new installed CLI or live-expiry execution is claimed. |
| secret_resolver/{mod,linux}.rs | new pins an owned root rather than retaining the caller descriptor number. Read classifies each component and exact UID10001/0600 regular file, then verifies size, metadata and reselection. Wrong epoch is refused before cache lookup. Cache is fresh only below60s; insertion occurs only after successful read and rejects IO consuming the full TTL. revoke validates current/retired epochs before mutation, clears cache and retains history. | R01–R04 extend root-FD lifetime, failed reads and epoch-history coverage. Actual TTL is reused from prior evidence. |
| config_snapshot/{cell,lifecycle,change,policy}.rs | Writer lock covers expected-Arc check, authority result and complete pointer replacement. Stale writer is refused before assignment; poisoned locks fail unavailable. Production AuthorityPorts has no success constructor; success exists only under cfg(test). Startup preserves parse→release→secret order and all eight downstream ports remain unavailable. | Two external mechanism tests race writers with existing cfg(test) authority only. No DB/audit commit is claimed. S2's field/version implementation is not certified by this review. |

## Prior evidence retained, not repeated

M contains CONTRACT_CHECKS.md and evidence/contract-checks/SUMMARY.json: fourteen prior engineering groups, including real TTL before/after60s, revoke/custody, failure preservation, serial publication/readers, unavailable startup and redaction. All31 declared prior artifact hashes were recalculated and matched. Runtime/contracts/lock/D2 objects are exactly X6. These remain prior evidence, not fourteen newly independently executed cases, and are not relabelled an audit verdict.

## New corner cases and observations

| ID | Distinct experiment / expected outcome | Actual |
| --- | --- | --- |
| R01 | Create resolver from selected root A, close caller FD, open root B and prove numeric FD reuse. First resolution must still read A through the owned pin. | MATCH |
| R02 | A classified regular file descriptor cannot serve as root directory. | MATCH |
| R03 |64 valid revocations; reject wrong-expected/same-epoch operations, retain current access, refuse every prior epoch for resolution and reactivation.2080 retired epoch pairs checked. | MATCH |
| R04 | Invalid UTF8 fails. A separate test writer repairs the same file while the product retains a read-only mount. Immediate retry with the same current reference/epoch succeeds; failure is not negatively cached. | MATCH |
| F01 | Exhaust caller's actual directory cursor, then call real read_snapshot twice. Both calls must contain both expected relative entries. | MATCH |
| F02 |256 rejected symlink-bearing traversals leave the process open-FD count unchanged.256 is an experiment count, not a new implementation cap. | MATCH |
| S01 |Two competing initializers of the same empty SnapshotCell: one success and one Stale, complete selected pair;64 rounds. | Invariant held |
| S02 |Two competing replacements using the same previous Arc: one success and one Stale, complete winning pair and unchanged old Arc;64 rounds. | Invariant held |

All13 recorded execution/setup/cleanup steps exited0. Public probes use production library APIs. Snapshot probes import unchanged X6 cell.rs by path and use its existing test-only synthetic authority. Only the two new cross_two_ tests run; embedded prior cell tests are filtered.

Docker readers run UID10001:10001, all capabilities dropped, network disabled, rootfs/data read-only. Only a separate control volume is writable for test IPC. Provisioning and R04 repair run in separate labelled test-only writer containers; no product IO/owner/mode/clock override is introduced. Host ABI libraries use an explicit copied loader because host glibc2.41 differs from bookworm; binary/library hashes and pinned base/image identity are recorded. Both owned Docker volumes were removed.

## Reproduction and artifacts

Published probe source `aaa9d4cc155ed93cd59ac01d2e859a7e41609533`, tree `4d0c32743ff5121bdd24ad8f171c6e29d91f6945`. With a clean exact-X6 checkout, Rust/Cargo1.85.0, Docker and cached pinned dependencies:

```sh
python3 -B docs/development/DEV-05-06-CLOSURE/evidence/audit-execution/stream2/probes/run.py \
  --source /absolute/clean-X6-checkout --output /absolute/new-results-directory \
  --cargo /absolute/rust1.85/cargo
```

Set CARGO_HOME/RUSTUP_HOME to the actual1.85 installation as needed. The runner creates a separate temporary crate, links exact public runtime/contracts paths and imports unchanged cell.rs for the labelled mechanism tests. Every resolved package/version/source tuple must exist in X6 lock except the new external probe package; initial lock creation is offline, race execution locked/offline. This is not a full release/workspace regression and changes no qualified code/lock.

results/RESULT.json records actual commands, exit codes, durations, source objects, image/binary/ABI identities and raw artifact hashes. Both subprocess streams are checked for known synthetic secret bodies before either is written or hashed; no resolved values or their content hashes are recorded. Source fixtures are deliberately synthetic. This supplementary guard does not prove absence of arbitrary transformed leaks. No extra production network/exec syscall trace is claimed for these probes; prior full-run traces remain separate evidence.

## Bounded conclusion

The inspected FD lifetimes, epoch-before-cache checks, failure-cache insertion ordering and local snapshot serialization are supported by exact source and the new observations. No minimal product correction is proposed because no normative discrepancy was reproduced. Interleaving coverage is finite; external durable CAS/audit, credential-consumer authority and full installed-verifier replay are outside these additions. Formal audit2 and exact-candidate merge authorization remain separate decisions. Product, D2, main and immutable M were not modified.

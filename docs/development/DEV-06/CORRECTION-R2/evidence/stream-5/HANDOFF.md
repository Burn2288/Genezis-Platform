# S5 — R2 source and focused native handoff

Status: SOURCE_AND_FOCUSED_ACCEPTANCE_HANDOFF_FULL_CI_PENDING.
Engineering participant evidence only; no independent audit verdict or READY.

## Exact source, separate evidence

Proposed X6doubleprime source:5ea7d559705d36c132706d2bafbe35579a091a76,
tree b6c88b29f7a08f45c95902fd7b4b1ef78d8c1bc6,
branch dev/dev-06-r2-stream-5. Chief selects the exact qualification subject.
This source is based on exact X6prime c190b680, with S1/S2/S3/S4 source commits
integrated personally by S5. No report commits from their branches are included.
Reports and guarded evidence are on dev/dev-06-r2-stream-5-evidence, separately.
Do not qualify the evidence branch as source.

SOURCE_DIFF_VERIFICATION.json checks all6878 Git input hashes,18 changed entries,
6860 unchanged baseline entries. Production edits are exactly S1 installed verifier
mod.rs and S4 lifecycle.rs. Four Rust test files and12 qualification driver/input
files comprise the other changes. Baseline DEV01–05 documents, frozen D2 and
F01 tests.rs blob1cb33fdd are unchanged. Final source has no pycache/binary/scratch
entries. A transient accidentally staged interpreter cache was excluded before
this source cut. Historical X/D/M/Mprime objects remain unchanged.

S1's ecad16a and integrated4e78917 have identical full trees. S3's85d3156 fixes
the published root error seam to S4's RestartRequired; no cross-owner edits were
made by S5. Existing dev06_config_runtime.rs needed no change. S5 adjusted its
external startup fixture to match the independently provisioned deployment and
removed protected context from provisioning logs, without taking it from config.

## Actual focused evidence

Rust/Cargo1.85.0, locked compile/inventory. Actual inventory:257 ordinary,
262 discovered,5 isolated names. The three new ordinary component tests passed.
All254 historical ordinary names and209 accepted names remain with multiplicity.
The full driver requires exact actual inventory equality and those historical
multisets, rather than relabelling skipped new tests as ordinary successes.

The frozen final fixture drivers ran9 A201 invocations (matched/mismatch,
invalid and expired with both matching/mismatching configs, exact whitespace,
trim mismatch and Unicode mismatch) plus1 A202 lifecycle covering T01–08.
All10 passed. Five adapted historical installed-startup cases passed too.
A201 verifies the actual standalone release verifier and installed lifecycle;
rejection traces contain no secrets-root access. A202 uses physically real,
separately mounted readonly UID10001/0700 roots and0600 files. Its native timestamp
markers and strace -ttt prove no B selection during refused preparations,
cache hits without data reopen, real61s expiry/reload, ordinary/recovery version
separation and post-revoke reload. No read/write payload tracing is used.
All15 tracees retain actual production context/root/clock checks, no READY,
network/write-open/non-thread child/candidate/SQL execution. No fake ports.

The final focused execution started at1d62b4a. Source5ea7d55 changes only
r2_contract.json metadata and verify_delivery.py privacy checking afterward;
all runtime drivers and Rust inputs are identical. import_focused.py proves
that applicability. Immutable binary hashes are checked at every invocation.
The earlier development attempts are superseded, not qualification evidence.

431 allowlisted focused files were privacy-checked before copying/hashing.
No signing material, binary/library copies or scratch source was published.
HANDOFF.json hashes the machine reports and raw evidence. The source full
allowlist has1737 files, hence1736 raw output hashes after a successful full CI.

## Chief continuation

Use source5ea7d55 and its exact tree only after reviewing the prepared source and
S2 control. run_checks.py now invokes both new binaries and all10 isolated cases,
retains the old7 isolated invocations/5startup cases and35 A–N rows, and emits
14 R2 acceptance rows. New total isolated invocations:17. Full source input count
is6878; actual ordinary/discovery denominators are257/262, not254/257.
The mandatory89 CLI+9 audit+31 extra and66/35/151/12/86/106/49 regressions remain
unchanged driver requirements. Existing signing/tool dependency pins are retained.
S2 must adapt source-pinned collector denominators/allowlist to these exact inputs;
S5 did not edit S2 workflow/control files.

No local full legacy qualification or CI dispatch occurred. Focused matrix marks
A2-01-T06 PENDING_FULL_CI, rather than borrowing a historical legacy PASS. Chief
launches the sole full source-pinned CI. After actual success, S5 can verify its
Git-published artifacts and applicability; Chief seals D6doubleprime/Mdoubleprime.
PR/main/D2/frozen Mprime were not edited; DEV07 remains unopened. Independent
Auditor2 and Auditor1 make their own decisions. Global closure is not READY.

## Progress

S5 source/fixture/focused handoff: ████████████████████100%.
Full source-pinned R2 qualification: ░░░░░░░░░░░░░░░░░░░░0%, not launched by S5.
Global R2 weighted percent/change: not assigned; weights await Chief's clarified
instruction. S1/S2/S3/S4 current weighted percentages were not supplied to S5;
their source contributions are identified exactly above, without invented rates.

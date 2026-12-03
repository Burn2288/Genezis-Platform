# C2 postprocess collector fix / bounded read-only handoff

Code Source `5ca0e847c2363a4f799565dd32a721eee0eba2be`, tree
`bcf7b4dd2ef4267fb6345c306e3975ba7658ff24`, exact parent frozen Source C2
`184a89c53557f676407c2e6328dbc9571a63876e` / tree
`8cb53d605cdf86bb27a6b9c06df9c9fef33e9981`.
Branch: `dev/dev-09-s5-collector-report`. This carrier adds only the new
`docs/development/DEV-09/stream-5/evidence/postprocess-c2-01/` evidence prefix.
Do not treat the verifier Source or carrier as an executed product Source C3.

Official evidence: GitHub run47159649900/job144443251020,
artifact15754262387 `dev09-PARTIAL-47159649900-1`, ZIP SHA256
`4f1157ac8344ed9c55d1cae848ad7658f65702099453b0aaf30f8f073539f892`.
Downloaded through the GitHub connector. ZIP digest/paths/types/duplicates,
canonical exact-C2 binding, finite manifest and all10375 payload hashes plus
producer hashes and privacy were independently checked. Missing ONLY
REQUIREMENTS_RESULTS.json, SELF_CHECK.json, SOURCE_DIFF_VERIFICATION.json.
Original immutable producer RESULT remains PARTIAL / KeyError. C1 inner cause
remains UNKNOWN. C2 metadata copies here are original bytes, not rewritten output.

Exact unmodified C2 requirement_rows reproduced KeyError('ordinary_names') after
mandatory unchanged old_collect verification. DEV08 returns a compact manifest,
not its validated raw RESULT. The fix ignores that compact return value, retains
the mandatory old_collect and adapter-proof assertion, then reads actual counters
from validated regression/RESULT.json. Only this new DEV09 collector changes;
all old programs, fixtures, expectations, runtime and full success status/guards
are unchanged. INPUT_EQUIVALENCE.json proves all41694 C2 entries except this one
collector are identical to the verifier Source; four simulated input deltas
(runtime, fixture, old program, Cargo.lock) are rejected. Future candidates must
be rechecked, not assumed applicable.

Read-only corrected requirement_rows against actual C2 repo/binding/raw evidence
produced A–Q PASS rows and R=NOT_RUN, all source_sha=C2. Full actual Counters:
ACTUAL_COUNTERS.json (354 regression ordinary;193 isolated;57 module;43 native).
These are retained C2 execution facts, not rerun results. Eight meaningful negative
probes reject corrupted ordinary/isolated counters, false retained status, missing
module success, inconsistent native FACTS, private-boundary false exit, mismatched
inventory source, and original PARTIAL as success. TAMPER_RESULTS.json preserves
assertion sites; the old counters fail semantic consistency assertions before
hash checks. Tampering occurs solely in a disposable copy. Original payload
hashes were rechecked after all probes; original source and verifier code are clean.

External trace verifies3884 successful execve calls limited to the Python/env
entrypoint, git metadata, and the unchanged legacy receipt-summary validator.
No product/native/module/legacy test bodies, cargo/rustc, database or container
execution. READ_ONLY_COMMANDS.json, raw trace, stdout/stderr and COMMANDS.json bind
actual utility execution. The initial local harness intentionally allowed only
git and stopped on the required unchanged legacy_summary child; its stderr is
retained. The final harness explicitly permits only that read-only summary helper
in addition to git. No old semantic function or source guard is overridden.

REPORTING_ONLY_PROPOSAL.md is a proposal only: separate immutable execution and
verifier subjects, explicit byte applicability, immutable original PARTIAL,
separately labeled derived reports, dedicated approved reporting verifier/schema
and negative controls. Existing full collector still rejects original PARTIAL;
this work does not generate a fake complete RESULT, absent historical SELF_CHECK,
Delivery result, C3/control/freeze/CI, or full DEV09 PASS. Chief decides the exact
follow-up protocol. achieved_level=NONE; production_ready=false.

HASHES.json enumerates every other file in this finite prefix; Git binds HASHES
without a self-hash cycle. S5 bounded correction complete; IDLE after publication.
Only five existing AI streams; no subagents/new sessions/delegation. Main/D2/DEV08
and frozen C1/C2/control refs unchanged. Overall DEV09 remains Chief-reported88%.

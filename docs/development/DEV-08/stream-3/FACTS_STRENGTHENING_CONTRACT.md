# Exact engineering patch contract (not independent audit)

Patch: FACTS_STRENGTHENING.patch, only stored under S3 ownership. Target is
`docs/development/DEV-08/qualification/dev08_native_facts.py` at exact S5
fa9a6fe9f3aff095b0c66e4d180d86ff6610afb4 (fetch by existing S5 branch).
Target blob0aa523bc715d4324fae2d5c6d57824d4d9be233c;
base SHA256 e40c75458355e44aed8ee0b23eb8e59c40e9334e2d603c7e3d4a0c0a780c6405;
result text SHA256 29287a3ec4ad539cd4f18e18e8c910cbfac1b876c19642b05c16ed967c8cfb29.
Generated from exact Git bytes; target file NOT edited/applied. No test, collector,
CI or native execution performed. S5 alone applies/adapts its owned file and Chief
pins new source/control before full qualification. Old proof/history stays immutable.

## Two exact strengthened assertions

1. At existing operator-after/final comparison (base lines42–46), reuse existing
   observer.unchanged(control_after,after) for operator actions revoke/delete/
   restore-denial/expire-receipt. This checks the full decoded snapshot (all six
   tables plus database identity), not merely authority or row counts. Existing
   operator-before→operator-after isolation checks remain untouched. Seed-version
   operator cases intentionally excluded: their continuation legitimately mutates.
   Error-kind expectations remain unchanged. No result accepted with modified
   timestamps/expiry/result/ledger/record/receipt/audit/event after a denied replay.

2. Replace error commit_status membership (base line25) with an exact mapping:
   ordinary noncommit errors→NotAttempted; CommitNotConfirmed→NotConfirmed;
   CommitRejected→Rejected; CommitConfirmedCleanupFailed→Confirmed. Preserve the
   existing exact expected_errors Counter (line23), exact outcome key set and ACK
   scenario-specific outcome assertion (line32). Confirmed-cleanup error cannot be
   mislabeled NotAttempted: S1 explicitly preserves confirmed commit knowledge.
   No new outcome/error kind or fallback PASS; unknown nonterminal kinds must still
   match the case's existing expected_errors and carry NotAttempted.

Latest public S1 inspected: ddfcda89ee0f551ab43b7d4d2bb3008027642183,
unit_of_work.rs:365–383 implements definitive PG rejection as CommitRejected /
Rejected and cleanup after acknowledged commit as CommitConfirmedCleanupFailed /
Confirmed. This is why both terminal mappings are explicit. At S5 fa9a6fe9,
native_cases.json ends with L-commit-ack-loss (lines981 onward); neither cases nor
driver has a deferred-rejection case/setup. S1 isolated facade at ddfcda89 also
has no deferred-rejection fault. Thus a NEW deferredReject scenario cannot be
asserted executed or assigned a guessed case name here. When its actual source is
published, its expected_errors must be CommitRejected, observed status Rejected,
full unchanged transactional state after denial, no successful output; this patch
already enforces that typed status without changing case semantics. Do not force
NotAttempted on an actual definitive COMMIT rejection.

## Raw-history applicability

S5 fa9a6fe9 publishes preparation/schema-smoke evidence, not native
`cases/*/stdout.txt` packages in its Git tree. This assignment did not receive an
exact later native delivery SHA. Therefore no claim that historical raw packages
pass these strengthened assertions is made, and no raw inconsistency is concealed
or repaired. Current source contracts predict the exact statuses above; actual
raw consistency is UNVERIFIED in this no-execution reading. If old raw has a
noncommit error with Rejected/NotConfirmed/Confirmed or a changed denied-replay
snapshot, the new collector MUST reject it; preserve that old proof and report the
specific mismatch, never rewrite outputs/expected errors for PASS. Full-freeze
checks will bind the new collector source and actual new outputs.

## Minimal normal-replay snapshot hook proposal — NOT implemented

For G-original-replay only (existing create→update→replay): add its request
pause_before_group=2. Existing Native test already honors this phase barrier before
executing the third group. Driver currently enters its release branch only for
operator_action, so adding pause alone would deadlock and is NOT a complete fix.

S5's minimal coordinated change:

- Extend the existing bounded phase-ready wait/release flow to also recognize this
  one normal replay case without fabricating an operator_action. No product hook,
  extra connection system, transaction fault or mutation needed.
- At phase2 ready, both previous facade calls have returned and closed their UOWs.
  Capture observer.snapshot_sql() into `cases/G-original-replay/replay-before.json`
  through the existing privileged read-only observer/Guard; do not modify the DB.
  Release the existing control/release-2 file immediately afterward. This does not
  hold a SQL transaction across the external filesystem barrier.
- Final after.json remains the existing post-backend-absence complete snapshot.
  Facts G-original-replay additionally require unchanged(decode(replay-before),after)
  alongside the existing original-receipt/version1 and two-set/version2 assertions.
- Add exactly that file/read-log to source-defined inventory and program hashes;
  update the existing bounded native package tamper controls to reject modified
  replay expiry/created_at/updated_at and changed result/atomic-set facts. Do not
  replace existing checks or invent a general snapshot/clock subsystem.

This closes ordinary replay nonextension/immutability using existing infrastructure.
It does not claim exact7day boundary, UNIQUE-wait or changed-expected-version gaps
were executed/closed by this two-hunk patch.

State: patch+contract supplied, no foreign source changes, S3 stops after publish.
No new audit/implementation percentage claimed. Last local DEV08 bar10%
[██░░░░░░░░░░░░░░░░░░], delta0; S3 prior65% [█████████████░░░░░░░]
with this engineering patch task COMPLETE; peers' current statuses not reassessed.
Main/D2/old proofs unchanged; no DEV09/merge/deployment/new agents/sessions.

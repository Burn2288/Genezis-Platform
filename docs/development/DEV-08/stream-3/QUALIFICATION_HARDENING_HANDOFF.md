# S3 transferred qualification hardening — implemented source

Chief explicitly transferred sole editing of qualification/dev08_native_facts.py
and dev08_selfcheck.py to S3; S5 must not edit those two files concurrently.
Exact consumed source:53321a298cf214848d6a342cb950089f0875f3f1 /
39e9e84f346df286ccf6e5faf6e97ffe646512e2; S5 carrier815feb779fd82ee16294dcbd045a46f1e3b824a6.
S3 existing branch continued, source53321a29 merged without historical rewrite.

**Implementation commit2134437bba7262a5752fbcd24a5a03d84d07d665, tree
7685f76548c10dbbea7990222b9b63e17766a778.** Its production-program delta is only
the two newly transferred Python files. Third file is own static evidence JSON.
Chief can cherry-pick this implementation commit after the same S5 base; earlier
proposal patches are historical and must NOT be applied again on top.

Rebased from exact current blobs, not blind patch application:
- S5's already-strict error commit_status mapping preserved byte-for-byte.
- All33 case definitions including L-deferred-commit-rejection / actual
  CommitRejected→Rejected semantics are untouched (S3 edits no fixtures).
- Full operator-after==after for revoke/delete/restore-denial/expire-receipt.
- observe-only requires full operator-before==operator-after==after.
- New4-field backend probes: exact0-based attempts/counts, finite non-bool
  elapsed/timeout, monotonic cumulative<=5s(+2us rounding only), timeout>0<=1s
  and<=remaining based on previous elapsed; timeout<1 also checks inferred
  start consistency. No intermediate zero before final zero;1..60 records.
- Exact single safe DEV08_UOW_TIMING marker for L-deadline/L-cancellation only,
  matching mode/scope, unsigned elapsed_us<2000000/bound_us2000000. No other
  case may emit one. Existing typed errors/no-success/atomic-set checks retained.

Every SQL/product implementation and old accepted program remains unchanged.
This checker requires the coordinated S4 driver/inventory/G-observe-only change
from d22ff8f4ffdaf44ea5765127be7be03684fc7676 and S1 native timing change from
bc286a53253ad9565bb0d50e4bba24c47e6f6d16 (or their owner-applied exact successor
bytes). They are not applied by S3 to foreign files. S5 integrates its wrapper and
Chief freezes the resulting actual source/control. Old2-field probes/no-marker
raw intentionally do not qualify under this NEW contract. Never retrofit old raw.

## Mandatory tamper names for S5 full collector wrapper

Source exports `MANDATORY_HARDENING_TAMPER_NAMES` (13 additions) and
`MANDATORY_FULL_TAMPER_NAMES` (old24+new13=37 declared full-mode names). Full
selfcheck requires exact length AND name set, no duplicates/skips/extras. These
are source-defined required controls, NOT37 executed passes in this publication.
Targeted subset runs only controls whose actual cases exist, never claims the
full mandatory set; its existing subset-not-full rejection remains separate.

S5's current collector at53321a29 hardcodes24. That check MUST be updated by its
owner before freeze to the exact37-name contract below (or import this source
constant from the same frozen repo), preserving all existing status/false-
product_tests_reexecuted and raw checks. Do not relax to len>=37 or check only a
small selected subset. S3 did not edit the S5-owned collector wrapper.

Full mandatory list:

```text
wrong-source
wrong-tree
wrong-status
duplicate-case
missing-case
raw-test-failed
extra-exec
listener
wrong-database
truncated-authority-column
forged-facts-count
runtime-root
backend-left
cleanup-false
wrong-pg-version
missing-output
extra-output
lost-update-version
payload-corruption
partial-audit
wrong-scope-join
wrong-safe-result-version
ack-not-held
false-confirmed-after-ack-loss
wrong-commit-knowledge
replay-timestamp-extension
exceeded-cleanup-budget
cleanup-timeout-over-cap
cleanup-timeout-over-remaining
cleanup-nonfinite-elapsed
cleanup-attempt-sequence
missing-uow-timing-deadline
forged-uow-timing-deadline
missing-uow-timing-cancellation
forged-uow-timing-cancellation
duplicate-uow-timing-deadline
unexpected-uow-timing
```

New controls mutate only a PRIVATE COPIED package during future selfcheck; no live
DB/native reexecution. Wrong commit knowledge preserves error kind but changes
status. Replay extension moves created/updated/expiry together1hour, preserving
7day interval, requiring the new full replay snapshot equality to reject it.
Cleanup controls separately probe total budget, query cap/remaining, NaN and attempt
sequence. Timing controls remove/forge at-bound/duplicate/introduce an unexpected
marker. Text edits require actual bytes changed, so missing markers do not produce
vacuous tamper successes. Existing24 mutation controls are not rewritten.

## Checks actually performed and limits

`ast.parse` on the exact two edited files: exit0 each. `git diff --check`: exit0.
Raw base/new source hashes and precise peer proposal SHAs are recorded in
QUALIFICATION_HARDENING_STATIC.json. No Python module import/selfcheck/collector,
unit/native/test/CI run. No PASS/actual tamper count inferred from AST parsing.
No DB/Docker resources created; no cleanup result invented. All historical outputs
unchanged; new full-freeze checks must execute on matching new source/proof.

Probe remaining-accounting limit is unchanged from the accepted proposal contract:
S4 serializes query END time, not START; previous-end bound is conservative for
capped1s queries. The actual driver computes the strict absolute remaining budget;
checker does not falsely compare allocated timeout to remaining AFTER a query.

Assigned source+static delivery complete. DEV08 last locally confirmed10%
[██░░░░░░░░░░░░░░░░░░],delta0; S3 prior65% [█████████████░░░░░░░]
with this handoff COMPLETE. S1/S2/S4/S5 state/percent not reassessed. No independent
audit verdict; main/D2/DEV09/deployment unchanged. No new agents/sessions/reviewers.

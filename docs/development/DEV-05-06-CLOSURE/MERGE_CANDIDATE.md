# DEV-01–DEV-06 — merge candidate preparation

**CLOSURE-S5-PRIVACY-01 — CLOSED (reporting correction).** S3 correction
`f640427653899a32838b3f4d6815c3c9ef4eed95` removes the unsafe raw log from the
current tree and labels its edited copy explicitly. Original log SHA, exact line
replacement, unchanged actual probe records, guard tests and safe build are checked
in [PRIVACY_CLOSURE.json](evidence/integration/PRIVACY_CLOSURE.json). No product
requalification was performed or required by Chief. The historical witness is
retained without values. The edited copy is never represented as raw evidence.

The final technical binding is in
[evidence/integration/final/CANDIDATE_CHECKS.json](evidence/integration/final/CANDIDATE_CHECKS.json),
with [separate applicability](evidence/integration/final/EVIDENCE_APPLICABILITY.json)
and [Draft PR body](evidence/integration/final/DRAFT_PR_BODY.md) for Chief.
Only `READY_FOR_FINAL_AUDIT_AND_MERGE_REVIEW` is permitted. GATE-02/03/04/06
remain pending; audit applicability/final owner authorization and merge are not
granted by S5. Initial snapshot-3af97f2 is historical and is superseded by this
final technical binding after all stream refs were integrated through Chief.

S5 prepares the candidate and evidence bindings. Chief integrates the five existing
streams and creates the Draft PR. This document and the checker never authorize or
perform a merge, launch an auditor/workflow, change product code/D2/main or start DEV07.

## Exact anchors

| Object | Commit | Tree |
|---|---|---|
| Current observed main | c40fefe4fd4641304b2aeb902df1263f8fd292a0 | ee49cf1f2ec4f3f7ee55418943aa5d10cc6beb61 |
| DEV05 source X5 | 5a80dd16efa837bbdf9c073a362a269621fbea07 | 598886ef1082480deccf4d12d28f6a618ec309e7 |
| DEV05 delivery D5 | 389691da75e27c15cf8dd07607af4fa87228184c | 15083acc704246c55178cdd431717f327f0c01e1 |
| DEV06 source X6 | ec2534650b3b61b9c6fa7c281153ac7987bee980 | c7b66b4970b93c7e907778cf18e05d4d1dd427c1 |
| DEV06 delivery D6 | 88bbec838000f2a39eebfb95d84ad554b3348327 | 2933bf22ee78f572cae42579d263d5e9de3740a7 |

Frozen D2 subtree: `edc8f929ceea476e7a3a269e6417b69d10247f5f`.
The inspected candidate is recorded by exact SHA/tree in each generated
`CANDIDATE_CHECKS.json`; report delivery commits are separate from that candidate.
The current main binding is rechecked remotely both before and after each run.
A changed main requires a refreshed review, not a silent rebase or merge.

## Reproducible read-only checks

`evidence/integration/check_candidate.py` verifies:

- exact anchor trees and ancestry, including current main as candidate ancestor;
- preservation of every D6 Git leaf by blob/mode/type, plus every original X6 leaf;
- all6871 qualified source SHA256s against the stored original source manifest;
- all1435 original evidence artifacts,1434 recorded raw hashes and the RESULT blob;
- 254 ordinary Rust successes including all209 accepted names/multiplicities,
  three isolated test names, five startup cases and all35 A–N rows;
- 89+9+31 CLI/probe controls and66/35/151/12/86/106/49 regressions;
- the existing private-output guard on published artifact bytes, without printing
  resolved values or computing hashes of resolved secret values;
- a clean checking worktree, only closure/workflow additions, and stream-document
  presence and pinned source-ref ancestry/content identity. S1 package/report
  hashes, S2 preparation/source/log hashes, S3 probe inputs/14 groups/log hashes
  and S4 normative/historical-verdict hashes are verified when integrated.

It reads Git objects and historical qualification results. It does not rerun tests
or convert engineering evidence into an independent audit verdict. Its reports
identify which stream documents remain pending Chief integration.

Run from a clean committed source worktree, using a fresh output directory:

```sh
PYTHONDONTWRITEBYTECODE=1 python3 \
  docs/development/DEV-05-06-CLOSURE/evidence/integration/check_candidate.py \
  --repo /workspace/s5 --candidate EXACT_INSPECTED_COMMIT \
  --main-sha c40fefe4fd4641304b2aeb902df1263f8fd292a0 \
  --output /tmp/closure-exact-candidate
```

Optional `--stream-refs FILE.json` accepts a mapping of stream names to published
commits and records their exact trees/ancestry. Presence of a document alone is
never treated as its audit acceptance.

## Outputs and applicability

- `CANDIDATE_CHECKS.json`: inspected candidate/main, technical preservation,
  per-artifact hashes, stream integration and required gates.
- `EVIDENCE_APPLICABILITY.json`: exact X6→D6→candidate identity proof and limits.
- `DRAFT_PR_BODY.md`: exact main/candidate review body for Chief; no PR creation.
- `CANDIDATE_FILES.json` and `DELTA_MAIN.json`: full exact candidate composition and
  change list against the bound current main, including closure additions.
- `SHA256SUMS.json`: report hashes, excluding its own hash to avoid self-reference.

The qualification applies to unchanged product/checker inputs, supported by exact
Git identity and original hashes. Closure-only reporting does not justify another
expensive qualification run. A final closure head must receive a fresh candidate
binding after Chief integrates all source refs. Both actual auditor verdicts still
need separate applicability review for that exact final head. An S5 report delivery
is not automatically the owner-approved merge candidate.

## Merge gates remain explicit

GATE-01 and GATE-02 evidence is owned by S1 and S2. S5 verifies preserved engineering
qualification and integrates their published reports through Chief.

GATE-03 requires actual `PASS_FOR_DEV_06_SCOPE` from the first auditor. GATE-04
requires a separately identifiable independent second auditor's positive verdict
covering all included DEV01–DEV06 scope. An existing engineering stream is not the
second auditor. GATE-05 requires final candidate content and both audit-applicability
reviews. GATE-06 requires owner permission for that exact candidate. GATE-07 is not
performed by S5 in this assignment. No engineering checker fabricates these gates.

Current state: technical final-review preparation, not `READY_FOR_MAIN_MERGE` or completed
closure. No product-wide FUNCTIONAL_TEST, Core READY, pilot launch or DB activation
is claimed. Historical audit statuses are retained with their original source;
only actual new verdicts may advance them.

## Initial inspected binding

Source candidate `3af97f269ab1e8946e6bed6d905fc7f64c8bdf7a` was checked against
main `c40fefe4fd4641304b2aeb902df1263f8fd292a0`. The report is in
[evidence/integration/snapshot-3af97f2/CANDIDATE_CHECKS.json](evidence/integration/snapshot-3af97f2/CANDIDATE_CHECKS.json).
All6871 original source hashes and1435 qualification artifacts are preserved;
S1's six package anchors and18 report hashes also verify. S2/S3/S4 documents were
not yet integrated at that inspected SHA. This is a preparatory binding, not the
final closure candidate or permission to merge. The separately generated
[Draft PR body](evidence/integration/snapshot-3af97f2/DRAFT_PR_BODY.md) must be
refreshed by Chief after all stream refs are integrated.

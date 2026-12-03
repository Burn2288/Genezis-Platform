# DEV-07 S5 final source and targeted handoff

S5 source and targeted evidence are delivered for Chief review and X7 freeze. Full qualification is NOT_RUN, not an audit PASS. The detailed machine result is `RESULT.json` beside this file.

- Implementation source: `94ad25822fbfaaa596c18827951f07ed5bb5547e`, tree `76991d86e891c9a96c6afa599212cbba16eff38e`, branch `dev/dev-07-stream-5`.
- Composed proposal: `984d3f608da6649f396734241820975a32109626`, tree `88e7a064c0e58eb18f61e130fd503788cec0e17e`, branch `dev/dev-07-s5-composed-targeted`. Product files match Chief `12c70597`; S5 did not edit product files.
- Evidence: `8bce134ac32a2d93b365cd95404c9c24c8c4081c`, tree `0db7ebfad783d1a8c5448286d684cefdcc562b04`, branch `dev/dev-07-stream-5-evidence`, path `docs/development/DEV-07/evidence/stream-5/targeted-final`.

Evidence bundle has detailed HANDOFF/RESULT, 3,754 independently rechecked artifact hashes, all final composed input entries, guarded raw outputs, failed attempts, actual commands/exits/timing where captured, cleanup receipts and FREEZE_PROPOSAL.json. No binary/private fixture/signing key/DSN/scratch source is published. Raw test output trailing blank lines are preserved as evidence, not normalized to silence whitespace lint.

## Chief findings addressed

ENV-01 now passes env to the child and verifies PG*/HOME/sentinel in actual Rust. The old unchallenged ambient result is invalidated. IMPORT-04 uses a fresh process for unchanged DEV06 imports/verify_legacy, with cheap actual-receipt preflight before expensive work. CONTROL-03 uses proposed separate approved-control push branch, immutable action SHAs, persist-credentials:false, exact control/source/program/workflow bindings and guarded failure stage; authenticated TCP SQL checks actual PG160008 readiness. COLLECT-02 independently checks unique IDs, exact row source/tree/evidence/expectations, complete Git inputs and output hashes, actual raw inventories/execution counters, unchanged 35+14 evaluators, old native/new cases/SQLSTATE/traces/cleanup, with 11 tamper selfchecks. Future S2 operator receipts now include exact source/tree/binary digest. FIXTURE-05 retains ordered timestamps and actual positive I-max PASS without weakening product validation.

Seven corrected actual PG16.8 cases passed on source `6afb5c574587e544c7c93971bcfec89c02dca770`/tree `073f0332480ffbde82ecb6ff6b78b8b40a3b9c9b`: ambient, two signed suffix cases, three Core CLI cases, and I-max. Source-to-proposal input applicability is documented. Across development attempts all66 new cases have passing observations; those multiple subjects are not presented as final-X7 qualification. S2 operator's prior actual pass is retained with explicit operator/non-TLS and source-record limitations, not rerun while waiting. The old composed E0063 blocker is resolved by S4; actual build-11 exits0.

Actual inventories: default288=281ordinary+7ignored; feature289=281ordinary+8ignored. All previous257 ordinary names/multiplicity are preserved. This is actual --list discovery, not a claim all281 ran. The fresh import preflight validates the accepted receipt and confirms historical5 names/17 raw executions; no new legacy full run occurred. Source plan contains68 requirements across A–R. All68 reused legacy program bytes and frozen D2 remain unchanged. Final labelled container/volume/network queries are empty.

## Next action

Chief reviews this handoff, integrates exact X7 and regenerates the proposal on that exact source, freezes external control and approves/pushes the one control branch. S5 has not dispatched full CI. Actual full qualification, final collector/X7-to-D7 applicability, first and independent second audits remain pending. Achieved level NONE; production_ready=false; DEV08 not authorized; no main change, deployment or merge.

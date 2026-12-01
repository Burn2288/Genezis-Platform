> HISTORICAL PARTIAL — superseded by FINAL_REVIEW.md and FINAL_GIT_REVIEW.json.

# S5 — DEV06-R1 integration review, artifact content pending

Engineering participant review only. This is not an independent auditor's verdict
or audit2. The auditor instruction in DEV-06/CORRECTION-R1 is authoritative.

## Exact source and exclusion

Historical X6 `ec2534650b3b61b9c6fa7c281153ac7987bee980` and corrected X6prime
`c190b680ac0df28b59b3bb8a25030bcdb8ca5a6c`, tree
`cf917526c19ab5d30511f0b0923b73cab6dfeb69`, have6871 entries each. Exactly the
approved tests.rs blob changes;6870 entries, all production files, dependencies,
fixtures, original runners and frozen D2 are identical. The integrated tree at
`5f173d31ec2a524ed779edfd2ae1116da96c54e0` contains those exact corrected bytes.

S3 uses explicit0700, pinned FD before, positive same, chmod0750, actual mode and
mode-difference assertions, negative same and restore0700. Existing policy checks
remain. S5 independently verified66 S3 artifact hashes,30 actual targeted success
lines and12 resolver-test successes. These were read, not rerun by S5.

The earlier S5 proposal `95007d60f5899632f2ca340dceacfc0372be91a8` is **EXCLUDED BY
AUDITOR DECISION DEV06-AUD-F01**. Its tmpfs workflow/helper is neither merged nor
used. No TMPDIR workaround, sleep, skip or lucky replay is an accepted correction.
Historical proposals and failed runs remain history, not qualification evidence.

## Full CI conditions

Only the already-started run46539878509/job142275464716 is in scope. Expected
control is `8f5bf11b16348102347a5e9873ed7de081af0f63`; S2's source adaptation is
reviewed separately from X6prime. No D6prime is required before that run can finish.

Actual success must include254 ordinary Rust tests (all209 accepted+45 new),
257 discovered including3 isolated names, actual resolver and TTL executions,
5 installed startup cases,35 PASS A–N rows,89 CLI+9 audit+31 extra and the
66/35/151/12/86/106/49 regressions. All1435 allowlisted files and1434 raw hashes,
6871 source-input hashes, actual exits and diagnostic privacy must verify.
Skipped/partial/failing job or a successful upload alone does not satisfy this.

`verify_published_ci.py` reads a Chief-published Git artifact bundle containing
RUN_CONTEXT.json, REVIEW_MANIFEST.json and evidence/. It verifies source/control/
run identity, the unchanged collector's actual-result contracts, all artifact and
source hashes,129 legacy raw traces and5 startup raw traces. Every data output is
guarded before copying/hashing. It executes no product/CI. A missing/mismatched
input yields a PARTIAL review rather than PASS. Downloaded ZIP metadata and bytes
must remain distinguished; if Cloud download is unavailable Chief publishes the
safe artifact bytes so S5 can verify Git objects without inventing inspection.

After actual success, Chief seals D6prime and creates Mprime. S5 then checks exact
source blob/mode/type preservation and evidence applicability to those separately
identified trees. Neither an old D6/M nor a pending CI is relabelled as the new
qualified delivery. Historical failed runs remain failed and addressable.

Current progress follows Chief: correction55%, overall closure25%; no additional
credit for an in-progress CI. No source/CI/PR/main/D2 changes, new execution,
additional sessions or agents by S5. Audit1 R1 re-audit, audit2 and exact-candidate
owner merge permission remain external gates. DEV07 is not started.

## Actual CI update

GitHub reports run46539878509/job142275464716 completed successfully, including
full qualification, count/hash checks and guarded publication. Failure-only steps
were skipped as expected. ACTUAL_CI_JOBS.json preserves the observed job/steps.
ACTUAL_CI_STATUS.json records artifact15436860609 and GitHub archive digest.
The workspace could not retrieve ZIP bytes; no archive hash or content inspection
is claimed. Chief integration remained5f173d3 when checked, without the new bundle.
The next required input is Chief's exact Git publication of guarded artifact bytes,
then separately sealed D6prime and Mprime. No qualification rerun is requested.
The prior55%/25% values are Chief-supplied historical checkpoints, not a new
completion estimate. S5 and overall completion remain PARTIAL; other streams'
current progress is not independently known here. No independent audit PASS.

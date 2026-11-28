# M1 historical mismatch disposition

Immutable subject: fdaed342252a3ea2b382304b9e1ba84c1c9fbb54, materialized at `/tmp/s5-m1-fdaed34`, SOURCE_MANIFEST609 entries. This is a finite source-vector/event/UX snapshot review, not the105-feature semantic review, cleanroom run or independent acceptance PASS. Runtime remains NOT_RUN and implementation NONE. Historic current reports are preserved.

All11 old source-vector failures remain: same exact case keys and canonical value hashes at their JSON pointers; current schemas still reject these published positives. Full old/new source pins, file/case/value hashes, schema refs and diagnostics are in M1_SOURCE_VECTOR_DISPOSITION.json.

| Historical check | Exact case | Current disposition |
| --- | --- | --- |
| 26 | CR-01.resource.update.v1:CONFIGURE:complete branch | STILL_FAILING |
| 44 | CR-01.initial_spaces.publish.v1:shared configuration CAS supplied | STILL_FAILING |
| 46 | CR-01.resource.update.v1:shared configuration CAS supplied | STILL_FAILING |
| 48 | CR-14.assurance.read.v1:retain historical BOUNDLOCAL_MUTATION | STILL_FAILING |
| 50 | CR-14.assurance.read.v1:retain historical BOUNDEXTERNAL_OPERATION | STILL_FAILING |
| 52 | CR-14.assurance.read.v1:retain historical EXPIREDLOCAL_MUTATION | STILL_FAILING |
| 54 | CR-14.assurance.read.v1:retain historical EXPIREDEXTERNAL_OPERATION | STILL_FAILING |
| 56 | CR-14.assurance.read.v1:retain historical REVOKEDLOCAL_MUTATION | STILL_FAILING |
| 58 | CR-14.assurance.read.v1:retain historical REVOKEDEXTERNAL_OPERATION | STILL_FAILING |
| 64 | A01-ENROLLMENT-PENDING | STILL_FAILING |
| 65 | A01-ENROLLMENT-VERIFIED | STILL_FAILING |

Three cases omit shared configuration CAS; six historical proof bindings contain the opposite forbidden binding ID; two factor-enrollment records omit invited_permit_id/admission_kind. These are source fixture expectation failures, not evidence of product behavior. No values were repaired to make the review pass.

The exact23 old stale UX request/result snapshots are now fixed individually. M1_UX_SNAPSHOT_DISPOSITION.json joins operation+definition, compares embedded definitions and verifies referenced peer schema bytes equal the integrated source. This equality does not establish UI behavior or authoritative writer/storage closure.

ST-215 event previous_state ABSENT now validates against the current union ABSENT|OVERFLOW. ModerationWindowActive.v1 still appears twice; the duplicate-ID defect remains even though schemas are identical. Independent full finite event helper rerun produced252 catalog entries/751 schema controls/0 mismatches/1 duplicate gap and exit1. M1_EVENT_DISPOSITION.json preserves the exact old fixture hash and replay.

Reproduce from `/workspace/s5`:

```sh
python docs/d2/v2/evidence/stream-5/checks/check_m1_historical_disposition.py --root /tmp/s5-m1-fdaed34 --history docs/d2/v2/evidence/stream-5 --repo /workspace/s5 --output-dir docs/d2/v2/evidence/stream-5
python docs/d2/v2/evidence/stream-5/checks/check_event_controls.py --root /tmp/s5-m1-fdaed34 --source-sha fdaed342252a3ea2b382304b9e1ba84c1c9fbb54 --source-manifest /tmp/s5-m1-fdaed34/SOURCE_MANIFEST.json --fixtures docs/d2/v2/evidence/stream-5/M1_EVENT_CONTROLS.json --output docs/d2/v2/evidence/stream-5/M1_EVENT_SCHEMA_VALIDATION.json
```

The disposition command exits0 when the exact review completes; its rows intentionally retain failures. The event command exits1 because duplicate event ID remains. Exit0 of a disposition writer is not document conformance.

Source-vector helper strict behavior was corrected: own finite counts remain separate; strict now propagates invoked base failures and gaps, and base source-byte mismatches reject in every mode. Reports record explicit exit_reasons and exit_code. A stale or absent field/internal fixture input is a base-input finding, not automatically a source-vector bug. Authoritative M1 base-input paths and the final strict run are recorded below when frozen.


Final coherent base inputs were explicitly confirmed by the examples owner: `examples/M1_FIELD_VECTORS.json`, byte-identical current `FIELD_VECTORS.json`, `examples/M1_INTERNAL_PROTOCOL_VECTORS.json`, main `--m1 --strict`, and mandatory `evidence/stream-5/M1_CONTROL_PLANE_RESULT.json`. Wrapper forwards M1/strict/operational flags and optional full-state/internal/result binding inputs; M1 requires explicit field/internal/operational inputs. No legacy-scope fallback is declared M1.

```sh
python docs/d2/v2/evidence/stream-5/checks/check_source_vectors.py --root /tmp/s5-m1-fdaed34 --source-sha fdaed342252a3ea2b382304b9e1ba84c1c9fbb54 --source-manifest /tmp/s5-m1-fdaed34/SOURCE_MANIFEST.json --field-fixtures /workspace/s5/docs/d2/v2/examples/M1_FIELD_VECTORS.json --internal-fixtures /workspace/s5/docs/d2/v2/examples/M1_INTERNAL_PROTOCOL_VECTORS.json --m1 --strict --operational-report /workspace/s5/docs/d2/v2/evidence/stream-5/M1_CONTROL_PLANE_RESULT.json --output docs/d2/v2/evidence/stream-5/M1_CURRENT_SOURCE_VECTOR_VALIDATION.json
```


Invocation history is explicit: the first strict attempt exposed a base checker boolean-metadata exception, narrowly corrected by its owner. The next absolute-path invocation ran from `/workspace` and produced Git/relative-input lookup failures; those are invocation errors, not changed source bytes. Final event and source-vector commands run with working directory `/workspace/s5`. Event replay has0 provenance failures and retains the real duplicate-ID gap. Attempts are separately recorded in M1_SOURCE_VECTOR_BASE_ATTEMPT_1/2.json; no earlier erroneous lookup result is promoted to a source finding.


Final corrected-cwd strict result:1477 exact published source-vector schema cases,14 expectation mismatches,12 retained semantic-narrative gaps; source-vector provenance failures0. This includes all97 published internal rows as582 request/result/error positive/negative cases, rather than dropping their current row format. Historic11 remain unchanged. The additional3 case mismatches are R1_BRANCH_VECTORS /vectors/12 PROTECTION complete branch and /vectors/14 activation duration (the same value twice), plus R1_FOCUSED_VECTORS /vectors/21 STORAGE-evaluation_reservation requiring zero action_units/event_units/compute_refunded. They are three cases, not three distinct behaviors or authority defects. Exact source refs/value hashes/diagnostics are in M1_ADDITIONAL_SOURCE_VECTOR_MISMATCHES.json, reproducibly derived by the disposition checker after the wrapper report exists. No further semantic investigation was performed.

The invoked current M1 base reports11588 finite instance checks,0 failures,62 gaps and0 source-byte mismatches. Its62 gaps remain explicit (57 property-only full-context gaps,3 named-negative proof gaps,2 duplicate-event diagnostics). Mandatory operational subreport and generated fixture hashes are pinned in the base report/input inventory. Wrapper exit1 reasons are SOURCE_VECTOR_EXPECTATION_MISMATCH, STRICT_SOURCE_VECTOR_GAPS and STRICT_BASE_GAPS. A strict failure is intentionally preserved; own14 source-case mismatches are not conflated with base62 gaps, and the two duplicate-event diagnostics do not imply two unique duplicate IDs.

Freeze outcome: bounded M1 historical disposition complete, CHANGES_REQUIRED. Historical current reports remain unchanged; this review does not establish product/runtime/SQL/crypto execution or independent PASS. Run the final wrapper first, then rerun the disposition command to regenerate the exact three-case appendix. All commands require working directory `/workspace/s5`.

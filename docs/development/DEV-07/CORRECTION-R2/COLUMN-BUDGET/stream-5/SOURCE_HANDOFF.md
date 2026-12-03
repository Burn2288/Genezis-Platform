# DEV-07 COLUMN-BUDGET — S5 SOURCE_HANDOFF

S5 has completed its assigned engineering component for DEV07-A1-03 / DEV07-A2-03 under approved DISPOSITION-256. Work was performed personally in the existing stream. No agents, new AI sessions or reviewers were created. S5 stops after this delivery. Chief integration and one locked full qualification remain pending; this component is not a declaration of READY_FOR_DEV_07_COLUMN_BUDGET_REAUDIT or audit PASS.

## Exact Git roles

| Role | Commit | Tree |
| --- | --- | --- |
| Approved bootstrap | `a3768920d8241759d85cac9ebe00bcc91361ff69` | `89861590e5c89f96458f34d4f811f8d3a1430abd` |
| S5 stable implementation | `0bec9a69d9cbf145aa1241bbcd8ef47fddd5eb69` | `d29b4bc6389bd1d0a5bed1f41c7534c0e4fad5f5` |
| S3 production/unit source | `78878f2d663fb202cc11074fe7a547eb9cb753ef` | `0b35b2458ad9a1b9d2848d19088557c61b669c00` |
| Actual targeted execution | `9049a24683656f063be5e5bbdb82ea5f107a0d78` | `594c164cd345d6695c53b92bfaebc3bd6e40df4f` |
| Final temporary composition / discovery / proposal | `dfc0af37633b9a817e9ab22ff2e03792688cafba` | `63bc78624a1212aa91d01045ceb6f4fc4f19dac4` |
| Evidence carrier | `fceb67cc12295dd28e2908c434da7d2057e75b18` | `e34ff98a4e787af8d12b2ee9f01f32173ae36eca` |

Branches: `dev/dev-07-cb-stream-5` (S5 supply) and `dev/dev-07-cb-s5-targeted` (ordinary Git temporary composition). No temporary composition is represented as qualified source. S3 reporting `3ee5bf54d6836289ffc0327239f64dc21c341c60` has the same two production/unit blobs as the source above. All 39 consumed program hashes in the final proposal match S5 bytes and the final composition. Evidence/report commits add no consumed program changes.

After the actual native run, only `r2_collect.py` changed: it counts the five new calls while parsing validated raw receipts rather than deriving their count from stage definitions. Product, native target, SQL fixtures and suite bytes are identical between actual and final compositions. The final collector/selfcheck was rerun read-only on the original exact actual subject. Its outputs retain that subject; no native execution or historical result is relabelled.

## Actual signed PostgreSQL pair

Exactly two new cases executed once on disposable PostgreSQL 16.8, server160008, using the existing signed release verifier, migration executor and native target. Total: 5 actual native calls — three for the positive case and two for the negative. Neither the old eight admission cases nor R1 T01 was replayed.

- `R2-columns256`: 256 unique short nullable INTEGER columns c000 through c255. Actual result Applied. Raw proof checks the entire ordered list of 256 ordinals, names, types and nullability, as well as all catalog column names and byte lengths, signed SQL checksum / APPLIED ledger and same database identity. Startup reports PrerequisitesVerified / DatabaseAuthorityUnavailable, ready=false and snapshot_published=false. Read-only catalog/constraints/ledger/marker before and after startup are byte-equal.
- `R2-columns257`: 257 columns c000 through c256. Actual result UnsupportedSql, genuine release_verified=true. Explicit proof is table absent and zero APPLIED rows. Full catalog/constraints/ledger/marker before/admission/after are byte-equal. Native stdout is 1 passed / 0 failed for each stage.

`SOURCE_ORDER.json` and source excerpts separately show the exact source's shared validator, its >256 rejection with UnsupportedSql, both wrapper-to-parser links and the execution order: fixture_sql before connection_mut, BEGIN, acquire and raw_sql. This is static control-flow evidence, not an inference from unchanged snapshots. The actual source matches S3's accepted-for-integration implementation; no observer/parser/API/authority change was made by S5.

## Strict collection and full-wrapper readiness

Targeted subset is source-bound and accepts only the exact two new IDs, without duplicates. Full mode without subset requires all ten cases, with exact unique IDs and matching signed/source/raw facts. Targeted results cannot be accepted as full results. Existing checks and original eight definitions/expectations remain intact.

The final collector accepted 2 cases / 5 raw invocations. Its selfcheck rejected 21 controls, including old source/tree/status/signature/startup/listener/unchanged-state checks, missing/duplicate IDs, invalid subsets, targeted-as-full, column count, truncated name, changed type and refusal absence/state mutations. Selfchecks do not reexecute product tests.

Full-wrapper source, pinning and finite inventory are prepared, not executed: 39 consumed programs, 6,322 exact success outputs, old requirement rows 68+21+8 unchanged and 2 new column-budget rows in a separate `COLUMN_BUDGET_REQUIREMENTS_RESULTS.json`. New rows have explicit NOT_RUN entries on incomplete qualification. Old rollback fixture, SqlFailed assertions and old native target are unchanged.

Actual sealed historical R2 input is derived from delivery `b91be4675ccf70f134b605b4b01882f2efe8fa1a:docs/development/DEV-07/CORRECTION-R2/evidence/final/RESULT.json`, with raw result SHA recorded. It retains 289 ordinary names with multiplicity, 11 isolated names and 155 per-name calls. The new input is `COLUMN-BUDGET/stream-5/HISTORICAL_R2_ACCEPTED_INVENTORY.json`, included in program hashes. The older R1 sealed input 286/136 is unchanged.

Accounting is explicit: subtract only the 5 validated new raw calls to compare with historical R2 155; subtract the complete R2 receipt (old19+new5=24) to compare with historical R1 136. Full prospective total is160, with dev07_r1_composition84; these prospective counts are not claimed as a completed full run. `RETENTION_ACCOUNTING_CHECK.json` checks this wrapper arithmetic separately.

Default/feature discovery on final temporary composition exited0: default299 =290 ordinary+9 ignored; feature301 =290 ordinary+11 ignored. The exact old289 Counter and all old11 names are retained; the single additional ordinary name is S3's 256/257 unit. Listing tests is not execution of290 ordinary tests. S3 supplied its separate successful scoped unit evidence; S5 did not repeat it or run full CI.

## Evidence, changes and integrity

Raw package: `docs/development/DEV-07/CORRECTION-R2/COLUMN-BUDGET/evidence/stream-5/targeted/`.

It contains 204 exact files: `HASHES.json` covers the other203. `raw/` contains all163 finite targeted files, including actual commands/UTC/durations/exits, signed public bindings, native stdout/stderr/syscalls, database facts and cleanup. `verification/` contains the final collector/selfcheck, exact argv/exits/timing and collector SHA. `observations/` contains compile/discovery outputs and the final freeze proposal. Source applicability, order excerpts, changed-file inventory and a complete18,408-input Git manifest bind the final temporary composition. Build preparation/cache handling is stated explicitly in BUILD_CONTEXT.json; only the freshly compiled composed artifact was executed.

Every published byte passed Guard before persistence and hashing. Original run guards registered private values before raw publication. No credentials, signing keys, private material, binaries or scratch source are published. Original cleanup confirms private staging absent, owned network absent and11 resource absence checks. Final read-only inventory shows no containers or volumes and only standard Docker networks.

Prior targeted evidence is immutable: all639 exact files /638 hashes were checked unchanged. Protected files and old definitions were checked byte-for-byte; see SOURCE_APPLICABILITY.json and CHANGED_FILES.json. Main remains remote `06dd02ce55f27cd5c202ab285d6942adb286bc2a`, frozen D2 remains `edc8f929ceea476e7a3a269e6417b69d10247f5f`. Historical X/D/H/C refs were not rewritten.

S5 implementation changes exactly these ten paths:

1. `CORRECTION-R2/COLUMN-BUDGET/stream-5/HISTORICAL_R2_ACCEPTED_INVENTORY.json`
2. `CORRECTION-R2/fixtures/r2_cases.json`
3. `CORRECTION-R2/qualification/r2_collect.py`
4. `CORRECTION-R2/qualification/r2_inventory.py`
5. `CORRECTION-R2/qualification/r2_suite.py`
6. `qualification/collect.py`
7. `qualification/freeze_proposal.py`
8. `qualification/inventory.py`
9. `qualification/receipts.py`
10. `qualification/run.py`

All paths above are relative to `docs/development/DEV-07/`. Evidence/report additions remain within S5's COLUMN-BUDGET ownership. The only other composed implementation paths are S3-owned migration.rs and migration_tests.rs. S5 did not edit those, inspection/startup/connection, native tests, R1 programs/fixtures, phase0, Cargo/vendor/CLI or the existing rollback fixture.

## Chief continuation and progress

Integrate the S5 implementation, evidence and this report with S3's source. Regenerate/freeze exact final integrated source/tree and control; the supplied proposal names the temporary composition and is PROPOSED_REQUIRES_CHIEF_FREEZE. Chief alone runs one full locked qualification, creates the exact control/delivery/reporting tuple and unified final handoff. No qualified CI result, final control or re-audit readiness is claimed here. Two separately identified audit PASS results are still required before M7 or READY_FOR_MAIN_MERGE.

Current correction evidence supports60% (10 baseline +25 S3 unit/implementation +25 signed S5):
[████████████░░░░░░░░]60%.

S1 [░░░░░░░░░░░░░░░░░░░░] stopped/not assigned.
S2 [░░░░░░░░░░░░░░░░░░░░] stopped/not assigned.
S3 [████████████████████] assigned component delivered/stopped.
S4 [░░░░░░░░░░░░░░░░░░░░] stopped/not assigned.
S5 [████████████████████] assigned component delivered/stopping.

Integration/collector acceptance15 and full locked CI/evidence/delivery25 remain Chief work. S5 does not self-award these milestones. No merge, deployment, M7 or DEV08. achieved_level=NONE; production_ready=false. S5 stops after publishing this handoff.

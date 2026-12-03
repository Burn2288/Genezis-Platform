# DEV-07-R2 — FINAL AUDIT 1 VERDICT

Дата: 2026-12-02.

Автор: CHIEF_AUDITOR — ChatGPT.

Verdict: CORRECTIONS_REQUIRED.

## Exact subjects

X7″:
813d076e37b9b51ade8d54b5d6ab25a479af830e

Tree:
4031fedd292f19bfde170e5cdbfbce3ff1a579c9

D7″:
b91be4675ccf70f134b605b4b01882f2efe8fa1a

Tree:
4a28023d710c61a73a3d56311beae85274824271

H7″:
14be55c9a41fccd3d03669e8d73166ea2be69e62

Tree:
6f51378afa70a841433c36c907dadcc7b4ef457f

C7″:
62d4879805a55b5ae3a649d5d049d0e381597cae

Tree:
bb5fbf45ba78fda12ef0c37cc6025214c28ac9f0

## Accepted findings

DEV07-A2-01 = CLOSED.

DEV07-A2-02 identifier-length discrepancy = CORRECTED.

Shared parser admission, identifier63/64-byte boundaries, duplicate identifier controls and multiple inline primary-key controls are accepted within qualified evidence.

## New blocking finding

ID: DEV07-A1-03.

Status: OPEN / CONFIRMED_STATIC.

Source:
crates/runtime/src/postgres/migration.rs
validate_fixture_effects()

Source:
crates/runtime/src/postgres/inspection.rs
lines673 and876.

The common parser does not enforce the observer's256-column limit.

The observer rejects a physical table exceeding256 columns and rejects an expected effect exceeding256 columns.

A signed additive statement with257 distinct supported columns can therefore pass the current executor admission while remaining outside the supported startup observation contract.

Normative basis: DEV07 §§8–9, R1 execution/inspection consistency, directive62093 requirement to reconcile remaining representability restrictions.

No new native reproduction was performed by Audit1.

Required disposition: reconcile this existing admission/observation boundary without weakening inspection limits or expanding production authority.

## Independently verified

All four commit/tree pairs and X→D→H ancestry.

Complete recursive Git trees without truncation.

18402 qualified entries preserved exactly by path/mode/type/blob.

6230 output-only additions.

24632 delivery entries preserved in H.

34 separate H additions.

Frozen D2 subtree unchanged.

Main unchanged.

CI46971323445, job143786511442, actual success.

Official artifact15655089727 digest:
a45ccd4b4ddc426da1e5ebd22a26aca936034597890b4d6f0906d1b23c4b3a17

36 qualification stages with expected results.

289 ordinary names, all286 prior names with multiplicity preserved.

136 previous isolated executions plus19 new.

68+21+8 requirement rows.

6229 published output hashes match the delivery inventory.

R1 scope/executor control flow preserved by source comparison.

M-rollback before/after catalog-ledger observations equal.

Preexisting SECOND preserved.

Executed rollback SQL checksum matches the published signed mapping.

## Limits

Audit1 did not independently replay PostgreSQL tests, recompute every blob's SHA256, download and hash the full ZIP or regenerate private signature materials.

Program pins and complete raw execution evidence were not independently recomputed in full.

The relation-second PostgreSQL error line was not independently confirmed in the inspected server-log excerpt.

Targeted historical execution provenance and late collector readback remain engineering evidence, not new independent native execution.

Historical R1 PASS remains immutable and is not transferred automatically.

## Final state

DEV07-A1-03 = OPEN.

DEV-07-R2.audit_1 = CORRECTIONS_REQUIRED.

DEV-07-R2.audit_2 = PENDING_INDEPENDENT_VERDICT.

DELIVERY_INTEGRITY = PASS.

MERGE_APPLICABILITY = NOT_ASSIGNED.

M7 = NOT_CREATED.

achieved_level = NONE.

production_ready = false.

DEV-08 = NOT_AUTHORIZED.

Main/frozen D2/qualified objects must remain unchanged.

Final verdict:
CORRECTIONS_REQUIRED.

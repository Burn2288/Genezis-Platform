# DEV-07 R1 · Independent Audit 2 verdict

**CORRECTIONS_REQUIRED**. Author `Genezis_Platform_Independent_Auditor_2`, the existing owner-appointed audit-only session. No DEV-07 engineering or first-auditor authorship. Previous decisions and the scope addendum remain historical evidence.

| Subject | Commit | Tree |
|---|---|---|
| X7′ | cc43428ff1c55999766e86fcdd38be54cc31920c | c3ae0979714e15fb866f028d056f9d6b27ca97bf |
| D7′ | 37475a897ad9530fb14b7baf5d0c22b39a9f347e | 10636c3788bd918309dbcf68e9ce2928fc9d72b7 |
| H7′ | afda13fe2ba76b7a2e8f623f3b22ad9dac4151d9 | 0b169beb9a5a6137903cf80c0290848aa958fc67 |
| C7′ | d3d4ac1adb492ea5fdf1528d1a23d94368427f51 | 91482318aec74d001ec0828ff5b68243ed733659 |

## DEV07-A2-01 · Original scenario corrected

The original false refusal of a correctly migrated catalog is resolved for the qualified additive fixture. The shared session fence is acquired before the repeatable-read read-only transaction. Exact phase0, marker and privileges remain independently checked. The verifier retains the signed APPLIED prefix and derives expected table effects from its authenticated SQL. The catalog observation is bound to the same owned connection and transaction. The validator requires an exact relation set and compares physical structure before reporting prerequisite progress. Rollback, checked unlock and consuming close precede the positive progress result. They share the original absolute startup deadline. Cancellation releases the owned client connection, with eventual backend disconnect rather than synchronous backend release.

The published R1-T02 raw logs and runner show real installed verification, committed version 1 with the additional table, then `PrerequisitesVerified / DatabaseAuthorityUnavailable / exit 69` on that same database. The source and case records include unknown, missing, malformed and future relations, bad checksum/sequence, phase0/identity/privilege and range refusals, live lock, cancellation, deadline and read-only comparisons. This closes the originally reproduced scenario. The related execution-to-inspection boundary below prevents positive acceptance of the overall correction.

## DEV07-A2-02 · Executable identifiers can make the committed prefix unverifiable

**Open. Static source finding corroborated by the existing unit assertion and documented PostgreSQL behavior.** DEV-07 ENGINEER_PROMPT §§8–9 require transactional application of the selected plan and read-only verification of the committed ledger and compatible schema. R1's positive composition must derive and recognize the physical effects of the same accepted bytes. The executor should fail before committing any step whose effects the supported observation grammar cannot represent exactly.

In `migration.rs:808`, `fixture_sql` uses only `parse_fixture_sql`. The table and column token handling there has no byte-length check. The isolated executor runs these bytes at line 960 and commits at line 968 after ledger inspection, which checks history and checksums without deriving physical effects. In contrast, `supported_effects` at line 55 rejects names over 63 bytes, and `verify_applied_prefix` calls it after an APPLIED row exists. `migration_tests.rs:249` expressly asserts that an overlength ASCII fixture identifier passes `fixture_sql` and fails `supported_effects`. For an otherwise valid single-table statement, standard PostgreSQL 16 truncates such a name and can commit successfully. Startup then rejects the signed SQL with `UnsupportedSql`, mapped to `MigrationInvalid`. This is a preparation false refusal following a committed incompatible effect. Production DDL authority and READY remain closed. [PostgreSQL 16 identifier rules](https://www.postgresql.org/docs/16/sql-syntax-lexical.html#SQL-SYNTAX-IDENTIFIERS)

Corrective acceptance should cover the 63-byte and 64-byte boundaries for both table and column names in the existing disposable signed fixture, using an otherwise valid statement. A representable step should continue to compose with startup. An unrepresentable step should leave the catalog and ledger unchanged, or both paths should apply the same explicitly accepted normalization and verify its physical result. Preserve the existing SQL-error rollback proof. I did not perform a new native execution for this finding.

## Scope and evidence

The independent read-only check verified all four commit/tree pairs, frozen D2, preservation of 17,725 source entries in D7′, exact 5,809 output additions and preservation of all 23,534 D7′ entries in H7′ with 31 additions. It checked the 31 external program pins and workflow hash, result/control checksum, all 34 step exits, raw 286 ordinary successes and all 281 historical names with multiplicity, 11 isolated names/136 invocations, 68 A–R and 21 R1 accepted rows, and hashes of the three focal T02 artifacts. No claim is made of recomputing every new output byte hash or the ZIP digest. GitHub independently returned success for job 143692135200 and linked artifact 15642918055 to C7′ with digest `a8dc37f78df56941fba288a7c98e11bc61ecba907145a53203fae7e5e975f16e`. [Full qualification](https://github.com/Burn2288/Genezis-Platform/actions/runs/46945405177) · [Independent check](R1_CHECK.json)

The R1 product diff affects only inspection, migration, startup and their tests. Prior findings on A–D and F–H remain applicable within the previously stated limits because the dependencies, vendor code, connection adapter and phase0 SQL are unchanged. E and I–L retain read-only observation, bounded lock/state checks and the exact marker/privilege guards in the corrected flow. M–N retain atomic positive and rollback evidence for the qualified scenarios, with DEV07-A2-02 open on executor admission consistency. O–P retain authority/no-READY denials and the corrected T02, with the boundary blocked by DEV07-A2-02. Q–R retain the pinned CI/collector records, successful privacy/cleanup and historical regressions. Engineering native evidence is reused with its provenance. No product test was rerun by this auditor.

Re-review the shared execution/inspection boundary and exact correction evidence. No full package PASS or merge applicability is awarded. Main, frozen D2, production readiness, achieved level NONE and the DEV-08 authorization state are unaffected.

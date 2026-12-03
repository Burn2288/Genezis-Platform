# DEV-07 R2 · Independent Audit 2 verdict

**CORRECTIONS_REQUIRED**. Author `Genezis_Platform_Independent_Auditor_2`, existing owner-appointed audit-only session. I did not implement DEV-07 or take part in first-auditor decisions.

| Subject | Commit | Tree |
|---|---|---|
| X7″ | 813d076e37b9b51ade8d54b5d6ab25a479af830e | 4031fedd292f19bfde170e5cdbfbce3ff1a579c9 |
| D7″ | b91be4675ccf70f134b605b4b01882f2efe8fa1a | 4a28023d710c61a73a3d56311beae85274824271 |
| H7″ | 14be55c9a41fccd3d03669e8d73166ea2be69e62 | 6f51378afa70a841433c36c907dadcc7b4ef457f |
| C7″ | 62d4879805a55b5ae3a649d5d049d0e381597cae | bb5fbf45ba78fda12ef0c37cc6025214c28ac9f0 |

## Addressed findings and rollback

DEV07-A2-01 remains corrected for the qualified original same-database case. R2 leaves the R1 owned observation scope, pre-snapshot fence, deadline, checked cleanup and production apply denial unchanged. DEV07-A2-02's identifier defect is closed for X7″/D7″. Both paths use the existing parser and its shared effect validation. That validation checks identifier byte length, duplicate normalized names and multiple inline primary keys. Preflight invokes the parser before obtaining a transaction. The exact R1 test diff changes the two fixture-accept expectations in the one disclosed historical test, preserves its name and other assertions, and adds three tests. The native cases exercise 63- and 64-byte table and column boundaries, successful signed execution and startup on the same database, and no catalog or ledger change on refusal.

The altered M-rollback fixture contains distinct first/second statements. The operator precreates only the second. The server error names the second relation. Raw before and after catalog/ledger streams are byte-identical. The ledger remains empty, the first is absent and the second remains present. I recomputed the public signed mapping's SQL hash and matched the full CI execution binding's step checksum and plan digest to it. The preserved harness expects SqlFailed. The targeted admission subject `d9525e55` and targeted rollback subject `f707d4c5` are earlier executions. Temporary composition `6c980cc1` and the later read-only collector are distinct from the final native qualification on X7″. The public fresh mapping verifies recorded material bindings and carries no historical T01 replay. Its private signature inputs were not republished, so I did not reverify those signatures. The X7″ native result independently records the actual installed verification path.

## DEV07-A2-03 · Catalog column budget is absent from pre-execution admission

**Open. Static finding on X7″/D7″.** DEV-07 ENGINEER_PROMPT §§8–9 and the R2 correction require the accepted executor effects to compose with inspection of the same committed database. The shared validator must account for the actual observer domain before accepting an executable step.

`migration.rs:59–78` checks name length, duplicate names and primary-key count. The parser appends each column and calls that validator after parsing, with no bound on columns per table. In `inspection.rs:673`, physical capture enforces a maximum of 256 columns. `applied_table_matches` independently rejects effects above 256 at line 876. The isolated executor runs the admitted SQL and can commit an APPLIED ledger row. PostgreSQL 16 supports up to 1,600 columns per table. An otherwise valid fixture table of 257 uniquely named, short, nullable integer columns fits PostgreSQL's bound but exceeds the exact startup capture bound. Startup fails at catalog observation, before reaching prerequisites verified. This is the same commit-to-observation class of mismatch as the original finding, at a distinct boundary. It affects the isolated executor's composability and does not grant production authority. [PostgreSQL 16 limits](https://www.postgresql.org/docs/16/limits.html)

The required corrective check is a 256/257-column pair in the existing disposable signed fixture. The upper supported boundary must compose through read-only startup. An effect beyond the retained catalog budget must be refused before transaction, lock or SQL, or be supported by a consistently revised bounded observer. Preserve the existing rollback, unknown-object and unavailable-authority controls. No new native replay was run for this finding.

## CI, binding and applicability

GitHub independently confirmed run 46971323445/job 143786511442 success and artifact 15655089727 bound to C7″. The official ZIP digest is `a45ccd4b4ddc426da1e5ebd22a26aca936034597890b4d6f0906d1b23c4b3a17`. I compared provider metadata and reviewed the separate read-only collector record. I did not download and recompute the ZIP digest. The pre-CI path readback correction is separate from product execution. [Qualification](https://github.com/Burn2288/Genezis-Platform/actions/runs/46971323445)

My read-only check verified all four commit/tree pins, exact preservation of 18,402 X7″ records in D7″, 6,230 output additions matching the published inventory, and preservation of all 24,632 D7″ entries in H7″ with 34 additions. The external control stays separate. I recomputed 38 program pins, source/control workflow digest, control-binding digest and selected native log digests. I compared the 36 step outcomes, 289 ordinary passes with the prior 286-name counter, 136 retained and 19 new isolated executions, and 68 + 21 + 8 rows. The engineering CI ran the product. I did not repeat that execution or the historical T01. [Independent machine check](R2_CHECK.json)

The product diff comprises one production migration file and two test files. The prior normative dispositions for dependencies, TLS, roles, phase0, standalone ledger/lock, R1 fence/cleanup, and authority boundaries remain applicable to the unchanged inputs and are corroborated by the full CI regression. DEV07-A2-03 prevents a positive decision on the complete migration/startup composition in M–O. This verdict applies to the exact qualified pair, with H7″ and C7″ supplying reporting and control evidence. No M7 applicability, readiness to merge, production readiness or DEV-08 authorization is awarded.

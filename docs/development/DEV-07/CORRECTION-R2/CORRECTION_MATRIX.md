# R2 source-defined acceptance, not execution results

| Criterion62093 | Required actual evidence |
| --- | --- |
| 1 | Signed supported63-byte table identifier commits without truncation and composes with actual startup on same DB |
| 2 | Signed64-byte table identifier rejected before mutation; full catalog/ledger unchanged |
| 3 | Signed supported63-byte column identifier commits and composes with same-DB startup |
| 4 | Signed64-byte column identifier rejected before mutation; full catalog/ledger unchanged |
| 5 | Same real installed verifier/isolated executor/startup path; PrerequisitesVerified→DatabaseAuthorityUnavailable, no READY |
| 6 | Refusal never leaves partial table/column/IN_PROGRESS/APPLIED writes; independent before/after facts |
| 7 | Actual SQL-error rollback still runs; original M-rollback outcome/assertions unchanged; fixture mapping explicit |
| 8 | All286 ordinary names with multiplicity,11 isolated names,136 required previous invocations,68 original rows/66 cases,21 R1 rows/60 R1 invocations,35+14 rows/legacy counters, HELP/F01/A201/A202/privacy/cleanup retained; new counts from actual discovery |

Also inspect every existing supported_effects representability restriction (duplicate columns/tables, multiple PK, identifier length) and prove executor/observer admission agrees. No new SQL grammar/normalization. Do not rerun R1 historical T01 or unchanged standalone studies; one new full locked source-pinned qualification after integrated targeted acceptance is mandatory.

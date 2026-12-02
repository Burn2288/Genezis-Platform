# DEV07-A2-01 correction acceptance definition

This is the immutable requirement definition, not an execution result. Actual outcomes and exact source roles will be published in ACCEPTANCE_RESULTS.json after execution. Scope is the confirmed finding in ENGINEER_PROMPT.txt, §§4–6; original DEV-07 §§5/8/9 and I/M/O; frozen BUILD_RUN_CONFIG §§3/6 and OPERATIONAL_STORAGE.

| ID | Required actual observation | Primary implementation/evidence owners |
| --- | --- | --- |
| R1-T01 | Exact historical X7; actual signed additive SQL commit and APPLIED row; original startup refusal before ledger compatibility on the same DB. No substitute seed. | S5, Chief source-role verification |
| R1-T02 | Corrected same-DB executor→physical object→APPLIED→verified prefix/range→PrerequisitesVerified→DatabaseAuthorityUnavailable. READY false. | S2/S3/S4; S5 actual execution |
| R1-T03 | Unknown additional relation denied. | S2/S3; S5 |
| R1-T04 | Expected applied migration object missing despite APPLIED row: deny. | S2/S3; S5 |
| R1-T05 | Supported type/required-field/constraint drift denied even with matching relation name. | S2/S3; S5 |
| R1-T06 | Object from a future signed, unapplied step denied. | S2/S3; S5 |
| R1-T07 | Correct physical objects but checksum/sequence lineage invalid: deny. | S3/S4; S5 |
| R1-T08 | Real concurrent transaction holds normative migration lock; no false prerequisites on changing/inconsistent state. No synthetic bool. | S1 cross-review, S3/S4; S5 |
| R1-T09 | Blank/unknown-nonempty/bad-phase0/wrong-deployment/wrong-checksum/invalid-privilege/stale/incompatible states remain closed. | S2/S3/S4; S5 |
| R1-T10 | Startup read-only before/after facts: no DDL, ledger mutation, snapshot publication, listeners, READY or admission. Temporary fencing cleaned up. | S1 cross-review, S4; S5 |

The old 281 ordinary names/multiplicity, eight isolated names, 17 historical executions, 66 original DEV-07 cases, 68 A–R rows, 35+14 old rows and all 89/9/31/66/35/151/12/86/106/49 counts remain mandatory. New denominators derive from real discovery. Privacy/cleanup and DEV06 F01/A2-01/A2-02 remain closed. Qualification is on one actual frozen corrected source, with external control; delivery preserves every qualified entry and adds only actual allowlisted outputs. Reporting is separate.

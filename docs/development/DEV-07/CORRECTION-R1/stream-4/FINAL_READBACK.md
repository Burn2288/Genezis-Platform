# S4 final factual readback — DEV-07-CORRECTION-R1

AGREED. Actually fetched `origin dev/dev-07-correction-r1` and read all three files below through `git show` at exact public commit `557c1fbaac6f743c1f4699dac91c40009c5bea50`. Hashes are calculated over the exact Git blob bytes, without newline conversion.

| Input under docs/development/DEV-07/CORRECTION-R1/ | Git blob | SHA256 |
| --- | --- | --- |
| `API_APPROVAL.md` | `0508e330268243137c85c5dca202a700bb5ed2d1` | `c9e2d9a0bdd2756f9e7542d32a7515ea6273dfaa05ed10f1edf4eaa88c53286b` |
| `API_SEAMS.md` | `bbea97a742c9e58d102de78caa420f33c8d768b6` | `b3fac706d57a4bfd09cb3a50ccccbca25c44c00b68897bfa9d4f0c8d278e5194` |
| `CHIEF_T01_VERIFICATION.json` | `7fdd8aff0dd795816158e680ea40a089e6671481` | `db5b281fb457bac5c2dd5d5180a4179d8589252c8862afe03de808918107ee01` |

No semantic mismatch with S4 COMMON_SEAM_AGREEMENT at `670381f298ffaae8850ab4b5c835c19fc00739c9`. The prior unavailable-input note is resolved by this actual readback; no fetch of a short SHA as a ref was used. API_APPROVAL.md is the reconciled decision; API_SEAMS.md explicitly retains its historical proposal only for provenance.

S4 confirms all six decisions: S3-owned connection and exact borrowed release in SchemaObservation; private scope binding and retained prefix; async begin(connection, release, absolute deadline); S2 collect → preserve early base/profile/identity/checksum/restore denials using base_inspection → S3 verify/store prefix → S2 consume/validate bound catalog; shared session try-fence on the unchanged key before BEGIN; one original30s budget from connect through rollback/checked unlock/consuming close. PrerequisitesVerified occurs only after successful close. No release getter, detached proof, second transaction or new authority is needed. Exact S3/S2 signatures, effect types and existing fixed error mapping in API_APPROVAL.md are accepted. Real privilege failures remain failures; only deferred catalog completeness may be discharged. Cancellation owns/drops the socket; actual backend cleanup still requires S1 review and S5 measurement.

Read CHIEF_T01_VERIFICATION.json: CHIEF_ACCEPTED_R1_T01_ENGINEERING_REPRODUCTION,155 artifact hashes,14873 historical entries,7026 unique blob SHA256 checks,three raw stages,same-database real signed executor,old refusal preserved,cleanup verified. Accept Chief's engineering reproduction decision with its stated limits: no new native execution, corrected qualification or independent PASS is claimed by this readback. No PostgreSQL replay was performed.

Only this document is added. Production/tests/SQL/CI remain untouched pending Chief's separate explicit implementation message; startup.rs/optional startup_tests.rs remain S4's sole implementation paths. No new AI sessions/subagents; main,frozenD2,lifecycle/CLI/HELP and historical product inputs unchanged. Chief's announced25% (+10 pp) gate update remains for Chief to confirm after this delivery; S4 does not pre-claim implementation or qualification credit.

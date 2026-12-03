# S4 DEV-07 — final engineering handoff

**OWN_SCOPE_COMPLETE · targeted engineering, not full X7 qualification or audit.**

Source `b9fa9ae82d7df4acd23224a1e0e550771df61e6a` / tree `5f56bb561b056fc8d102ca5991edbed47af9c5b8`.
Branch `dev/dev-07-stream-4`. Base is accepted main06dd02ce via bootstrap9b28081. Source and qualification drivers were committed before execution; this delivery adds reports/raw evidence only. Compiler/fixture/PG-harness input equality is proved in [APPLICABILITY.json](../evidence/stream-4/final/APPLICABILITY.json), with SHA256/path/mode/type/blob inventory in INPUTS.json. Earlier passing contracts checks remain applicable by exact input identity, not by a new invented execution.

## Implemented

- Exact schema_min/max, canonical plan, phase0 bytes/checksum and **complete** numbered SQL bytes/checksum inventory, including applied prefix, flow from the same already verified snapshot through VerifiedIntegrity -> VerifiedRelease -> closed VerifiedInstalledRelease. No second read/verifier and no parser/authorization weakening. ManifestInteger comparison remains exact beyond u64.
- SelectedInstalled asserts the CLI manifest equals the protected selected release_root/release.json before secrets. Exact deployment binding A2-01 remains before any secret resolution. The retained SecretPort root/current epoch/retired history A2-02 remain unchanged on failed preparation or DB checks. No reset/global history/local authority generation.
- Resolved values retain Field tags; S1 receives the already resolved DatabaseRef value. One async continuation reuses accepted sync prepare_startup, then real S1TLS connection -> S2runtime observations/privileges/identity -> S3ledger/schema/migration-state checks. Shared30s connect/inspect/close budget, explicit ordinary close and owned-driver cancellation fallback.
- DB Connected and PrerequisitesVerified are observations. Missing signed DB-source/current authority stays explicit DatabaseAuthorityUnavailable; further epochs/privacy/restore, Registry/modules/listeners/CAS/mandatory audit remain closed. complete_startup never grants READY. Startup executes no DDL/migration.
- Actual normative serve CLI invokes this SAME chain. Existing artifact verify API and CLI verb remain. No provisioned current secret epoch/DB policy is fabricated from config/env/argv: ordinary serve honestly returns NOT_READY. Public connection-policy inputs are not authority. No HTTP/listener or migrate CLI introduced.

## Executed checks

| Check | Actual result |
|---|---|
| Lifecycle unit tests, all eight historical names plus three new cases |11/11, exit0|
| Preserved private identity fixture test |1/1, exit0|
| Core parser tests, all three historical names plus serve parser |4/4, exit0|
| Actual Core CLI ordering, mode/config/usage/no-echo/help/version cases |9/9|
| Locked offline Core release build, after final S2 source import |exit0; incremental component build, not clean full qualification|
| Real production-rlib PostgreSQL16.8 startup harness |12/12, all application NOT_READY|
| Earlier exact integer + accepted manifest tests, unchanged inputs |1/1 +15/15, exit0, preserved by input proof|

Real PG uses S5-owned Environment6df91004 and immutable `postgres@sha256:e75c0253ec375a157657c75bbb1705a8bbdd844d5f258973f9e3eb33cfcd9e33`, actual server_version_num160008, synthetic TLS and credentials. No cfg(test) release/secret success port is linked into the native probe. The custody process is UID0+DAC_OVERRIDE as in the accepted prior isolated startup fixture, with UID10001/0600 secrets; this is not production service-UID qualification.

Actual scenarios: schema0 after successful TLS/connection; deployment mismatch; protected manifest assertion; expired authorization; wrong credential; unavailable DB; missing connection-policy authority; pinned-root failed preparations and retired history; compatible ledger -> PrerequisitesVerified -> DB authority unavailable; IN_PROGRESS without live matching lock -> denial; checksum drift -> denial; actual Core serve ->69 with unavailable provisioning. Native probe exit0 means assertions passed, never application admission. The compatible fixture executes literal S2 phase0 under an explicit isolated admin, with its actual checksum signed into the same release; APPLIED ledger rows are labelled **conditional synthetic history**, not evidence of migration SQL execution or authorized installation. Eight physical tables remain after read-only startup; none existed before explicit fixture DDL.

## Historical test mapping and failed attempts

[IDENTITY_TEST_MAPPING.json](../evidence/stream-4/final/IDENTITY_TEST_MAPPING.json) and identity-test-setup.diff prove the installed test file differs only by two private required setup fields. Exact test name, Unicode ID/equality, Debug/pretty Debug redaction and both fn-signature assertions are unchanged. Release field is a real verify_release result over the existing signed DEV03P01 fixture; shared helper is cfg(test) only. No ignored/deleted assertion, unsafe zeroed value or positive production constructor.

All failures are retained: first runtime9/11 (new fixture inventory expectation and non-exact1e30 setup corrected); early composition module-registration exit101 in historical checkpoint; PG attempts2/3 before product checks (old S5 init-server race); attempt4 with early S2 source; attempt5 with overlapping conditional migration timestamps, correctly rejected by S3. Imported S5 readiness/S2 owner fixes and corrected sequential fixture timestamps produced final12/12. No production check or expected refusal was weakened. Attempt1's earlier9/9 is historical, not added to the final denominator.

Every PG attempt has CLEANUP_COMPLETE, with absence checks for its own containers/volumes/network/private staging. Dynamic privacy guard ran before log persistence; final generic secret/token/DSN/private-key/email scan also passed. Private keys/passwords/DSNs are not archived or hashed. Raw commands/exits/logs, ABI hashes, case outputs, cleanup records and artifact manifest are under `../evidence/stream-4/final/`.

## Chief / S5 integration

Consume final source, preserving latest owner imports S1bf3cd5e/ca35f850/2f138f94/c7dc04f5/e0313fc3/ae47c5a1; S2 **804812ad**; S3d4fc88d7/47cbbe78; S5Environment **6df91004** (older c42 startup readiness races). S4 production/owned test paths are the approved nine original paths plus narrowly assigned installed verifier tests; metadata3-path extension and identity-test assignment are Chief312c4c4/b0d77973. Other owner files were imported unchanged, not edited by S4.

S5/Chief must still freeze exact X7 and run complete real DB/constraints/locks/transactions/TLS matrix plus all accepted257ordinary names, five isolated names/17executions,35+14acceptance rows,89CLI/9audit/31extra and required legacy regressions. These counts are **not claimed by this component report**. S4's targeted root-history witness does not replace syscall-specific R2 cases. Both independent audits, X7/D7 and later merge permission remain Chief-controlled. No READY_FOR_DEV_07_AUDIT for the whole package is assigned here.

S4: ████████████████████ **100% (+5pp from95%)**. Confirmed complete: implementation, meaningful targeted tests, real PG startup observations, preserved-fixture mapping and separate evidence handoff. Own blockers/remainder: none. Shared qualification/audits pending. Main/frozenD2 unchanged; achieved_levelNONE, production_ready=false; DEV08 not started. S4 stops at this handoff.

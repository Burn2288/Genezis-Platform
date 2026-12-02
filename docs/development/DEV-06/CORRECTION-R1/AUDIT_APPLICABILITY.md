# Audit applicability — DEV06 R1

DEV01–05 accepted audit1 decisions remain their exact scoped historical decisions, listed in ../../DEV-05-06-CLOSURE/AUDIT_SCOPE_MATRIX.md. They do not automatically certify every later composition. Scope ledger identifies all later changed product paths; additional S1/S2/S4 reviews and the actual full regression on X6prime address those paths for auditor assessment.

For DEV06 R1, 6870/6871 X6 entries are identical; the sole changed file is cfg(test) linux/tests.rs. Every production file, frozen D2, toolchain, lock, checker and fixtures is unchanged. S1 reviewed the test diff and30 exact executions; S4 verified source equality and transferred only unchanged-input evidence. The original failing test result and historical workflow identities are not transferred as a new success.

Full CI46539878509 executes X6prime, not the documentation/evidence merge commit. Applicability to Mprime requires exact preservation of every X6prime input and every1435 raw result blob; all candidate differences must be restricted to delivered evidence and reviewed control workflow files. A separate final comparison is recorded in the published final-integrity/run-46856371488/INTEGRITY_RESULT.json and full tree matrix.

First auditor R1 decision PASS_FOR_DEV_06_SCOPE applies to exact X6prime/D6prime/Mprime; see docs/auditor/DEV-06-REAUDIT-2026-12-02/FINAL_AUDITOR_VERDICT.md. Second auditor has not been appointed; Chief, engineers and first auditor cannot impersonate the second auditor. No SECOND_AUDIT_VERDICT.md is created. Both verdicts must identify exact scope and be reassessed against Mprime before main merge. No FUNCTIONAL_TEST or production readiness is asserted.

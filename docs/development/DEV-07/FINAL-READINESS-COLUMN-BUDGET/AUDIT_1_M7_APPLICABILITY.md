# DEV-07 — AUDIT 1 exact M7 applicability

Date: 2026-12-03
Author: CHIEF_AUDITOR / AUDIT_1 / ChatGPT GPT-6.2
Decision: PASS_APPLICABLE_TO_EXACT_M7
Original verdict: PASS_FOR_DEV_07_SCOPE, author message 7a43a172-4f5b-4bf1-bbf7-aff7c3212dcc / block 94721; publication e62d579673735a7ca18f93b94c90a6610a068602.

Exact M7: ef35f58c8d635cf7af7df969bd63dd57a923b7ea
Tree: 8469aac530d9547a8c3395fcc753841fee5a2dba
Parents: 06dd02ce55f27cd5c202ab285d6942adb286bc2a and e62d579673735a7ca18f93b94c90a6610a068602.

## Independently performed checks
Fetched complete recursive Git trees directly via GitHub API; all four returned truncated=false. Compared every non-tree entry by path, mode, type, blob SHA against M7.
- X 083a7bf08b01f37f74dd3c6ec0cf0f215856ab69 / 490b1e3f657a3102d35a16743a77173e8013020e: 18626/18626 unchanged, zero mismatches; 6367 additions.
- D 1c690db9d1c9cf7ba795167351a268b48de39545 / f5f1474e0dc6eeb60d602d8fd49316e998b20ed2: 24948/24948 unchanged, zero mismatches; 45 additions.
- H 13d5c994b8a2b65de951254e1e64cfbd53be1fb6 / b587a2af261e391239f09afcf8fa714c41824e40: 24983/24983 unchanged, zero mismatches; 10 additions.
- M7: 24993 entries.
H-to-M7 additions exactly:
docs/auditor/DEV-07-COLUMN-BUDGET-AUDIT-1/CLOSURE_DIRECTIVE.txt
docs/auditor/DEV-07-COLUMN-BUDGET-AUDIT-1/FINAL_AUDITOR_VERDICT.md
docs/auditor/DEV-07-COLUMN-BUDGET-AUDIT-1/PUBLICATION_PROVENANCE.json
docs/auditor/DEV-07-COLUMN-BUDGET-AUDIT-1/SOURCE_MESSAGE.txt
docs/auditor/DEV-07-COLUMN-BUDGET-AUDIT-2/COLUMN_BUDGET_CHECK.json
docs/auditor/DEV-07-COLUMN-BUDGET-AUDIT-2/COLUMN_BUDGET_VERDICT.md
docs/auditor/DEV-07-COLUMN-BUDGET-AUDIT-2/check-column-budget.cjs
docs/development/DEV-07/FINAL-CLOSURE-COLUMN-BUDGET/CANDIDATE_INPUT_APPLICABILITY.json
docs/development/DEV-07/FINAL-CLOSURE-COLUMN-BUDGET/CANDIDATE_REPORT.md
docs/development/DEV-07/FINAL-CLOSURE-COLUMN-BUDGET/SELFCHECK_CLARIFICATION.json

All seven audit files individually compared by blob SHA with their respective original publications e62d579673735a7ca18f93b94c90a6610a068602 and a663f179e053f30724116870e7f3f84c48ed8725; all match. Original Audit1 snapshot retained unchanged.

Read actual external control binding at ed9ab7cf273b7782c251a27fddfefb55750640e9: exact source/tree match, 39 program_sha256 paths. All 39 paths retain identical path/mode/type/blob identity in X and M7. This establishes preservation of the previously qualified program bytes, not a fresh SHA256 recomputation of each pin. Workflow blob 05cb69f67aa1349ee89a8fb780ff755db35088e3 identical in actual control and M7, also identical between X and M7. Actual control_binding.json absent at its active path in M7; control commit is not an ancestor (GitHub compare diverged). External control remains external.
Read actual D RESULT: source 083a7bf08b01f37f74dd3c6ec0cf0f215856ab69, control ed9ab7cf273b7782c251a27fddfefb55750640e9, run 47072881360. Original run/job 144136521278/attempt 1 remains evidence of X, not a run on M7.

Independently read targeted and full selfcheck raw stdout and compared label sets: 21 versus 20; targeted-only targeted-not-full; full-only none. Confirmed source r2_collect.py line 73 condition subset is not None. Reporting clarification accepted, no product defect.

Main branch and candidate branch heads confirmed as stated before publication. Frozen D2 subtree edc8f929ceea476e7a3a269e6417b69d10247f5f identical in X/D/H/M7.

## Decision and limitations
Original PASS applies to exact M7 by full preservation of qualified inputs and evidence. No new product or consumed program changes. Inherited DEV-07/R1/R2 scope only. No new compilation, native replay, CI run or artifact ZIP rehash performed. No new SHA256 recomputation of 39 pins; byte identity established using Git object identities and original qualification binding. No broader scope or production readiness inferred.
AUDIT_1_M7=PASS_APPLICABLE_TO_EXACT_M7.
AUDIT_2_M7 requires its own separate addendum. No READY_FOR_MAIN_MERGE until both addenda; no merge authority. Candidate stays frozen; this addendum is published only on existing audit branch. Main/D2/qualified tuple unchanged. achieved_level=NONE; production_ready=false; deployment and DEV08 prohibited.

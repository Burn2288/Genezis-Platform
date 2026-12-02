# DEV-06-CORRECTION-R1

| Criterion | Result | Evidence |
|---|---|---|
| DEV06-AUD-F01 | Corrected test only | X6prime c190b680; SOURCE_DIFF_VERIFICATION.json |
| Immutable production and D2 | Confirmed, 6870 unchanged source entries | S1/S4 reviews |
| Targeted repeat executions | 30/30 exact test; resolver12/12 | stream-3 raw stdout/stderr and manifest |
| Exact-source full CI | Success run46539878509, job142275464716 | ci/run-46539878509 |
| Full legacy and new counts | 254 ordinary, 3 isolated,5 startup,35 requirements; all previous counts retained | ../evidence/final/RESULT.json and collector manifest |
| Output custody | 1435 allowlisted files,1434 output hashes, zero missing/mismatches | REVIEW_MANIFEST and raw files |
| Previous failures | Preserved runs46535177764/46537532409 | closure audit-execution evidence |
| tmpfs proposal | Excluded, not applied | control8f5bf11 workflow; no TMPDIR override |
| Independent auditor1 | Pending R1 decision | No engineering PASS substitution |
| Independent auditor2 | BLOCKED_AUDITOR_2_INDEPENDENCE | Owner appointment required |
| Main merge | Not run | Both audits and exact-candidate owner permission required |

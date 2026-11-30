# S2 — DEV06CORRECTIONR1 control binding

Prepared control source `8f5bf11b16348102347a5e9873ed7de081af0f63`, tree `6f915c205912aec9c3c4b09c1ed2ee514d2b7b70`, from audit-execution base `78210c0f99d84bda07d6b9da367eaa17fb438ff9` / `a554dd0140ab0cfc3e206f409da3398e4e19df8f`. It changes only workflow, collector and collector tests. Product/D2 and the S5 diagnostic helper/tests are untouched.

The workflow pins S3's source candidate `c190b680ac0df28b59b3bb8a25030bcdb8ca5a6c`, tree `cf917526c19ab5d30511f0b0923b73cab6dfeb69`. S3 identifies it in handoff `02559dbfb45b78342733adca0c5a55ffe9fda618`. Chief designates the final X6′ and controls the CI launch; S2 has not launched CI or created the auditor branch.

## Non-circular graph

1. HEAD and source tree must equal the exact corrected source pins; checkout must be clean and D2 unchanged.
2. Historical X6 `ec253465...` / tree `c7b66b49...` and D6 `88bbec83...` / tree `2933bf22...` remain exact immutable objects. All6871 original X6 path/mode/type/blob entries must still be present identically in historical D6.
3. Corrected source must have exactly the same6871 path names. The sole metadata delta is `crates/runtime/src/secret_resolver/linux/tests.rs`, mode100644/type blob, exactly `b88766045d4232c8eaf79beb99513ca66068f317` → `1cb33fdd673f93fdf90ac1aa921851f942ce72f5`. Any other blob/mode/type change or added/removed path rejects.
4. Future D6′ is deliberately not a preflight input. It cannot exist with actual successful new CI outputs before this run. Historical D6 must not be checked as if it preserved the new test blob. New outputs must name the corrected source/checker/tree and their SOURCE_INPUTS must match the corrected tree. Old D6 output metadata therefore rejects as corrected qualification.

M `4c3f0cfe...` / tree `6e463651...` remains immutable. No D6′ or M′ is manufactured by this change; Chief/S5 will publish them only after the actual full successful run and the applicable review gates.

## No weakened qualification gates

254 ordinary tests, all209 accepted names, three isolated tests, five startup cases,35 A–N rows,1435 required outputs and1434 output hashes remain required. Raw exits/log hashes, unavailable production authority/READY=false, path/regular-file/privacy guards and auditor/merge gates stay intact. `validate_results`, `allowed_paths`, `read_regular`, `digest` and normal collector `main` are byte-identical to base.

The trigger still matches only `auditor/dev06-approved-qualification`, not this stream/integration branch. Checkout/action/tool pins remain strict. Rust1.85, Python3.12 venv--copies and the source qualification runner remain unchanged.

## S5 helper preservation

`collect_failure_diagnostics.py` and its five tests remain byte-identical to base. Its old fixed source guard would reject corrected HEAD. The workflow now loads that unchanged helper through a small collector-owned identity adapter: first `verify_source` enforces the entire exact corrected graph, then the adapter requires the helper's original historical pins and rebinds only X6/TREE to the approved corrected pins. Original helper `main` then performs its existing exact HEAD/tree/privacy-input checks against the corrected checkout.

No FD traversal, caps, log selection, privacy behavior or failure-only manifest semantics are replaced or bypassed. The adapter rejects on a failed source gate or unexpected helper pins. It ensures failure diagnostics identify the actual corrected source; it does not pretend a new failure belongs to historical X6. Successful qualification completeness remains a separate unchanged collector gate.

## Actual preparation checks

-20 collector tests passed: the prior10 result/privacy gates use clearly labelled historical fixtures;10 new graph/adapter tests check sole exact delta, no future-D dependency, extra changes/paths/modes/types/wrong blobs, historical delivery preservation, refusal of old outputs as new, and fail-closed diagnostic binding.
-All5 unchanged S5 tests passed.
-Actionlint1.7.7, YAML/event/pins, bash syntax and inline adapter Python AST passed.
-Read-only graph verification and real helper identity binding passed on an actual clean corrected-source checkout. No qualification runner or helper collection was invoked by that check.

Raw logs and exact identifiers are in CONTROL_CHECKS.json. This is control preparation, not successful CI, D6′ delivery, an audit PASS or merge permission. Historical failures/evidence remain unchanged.

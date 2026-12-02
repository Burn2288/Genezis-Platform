# S2 — R2 exact control and native acceptance review

S2 own scope is complete: control preparation and review of published native A201 evidence. Full CI, T06 legacy execution, deliveries/merge subjects and independent audit decisions remain pending outside this handoff. No full CI was started by S2.

## Exact objects

- Product source X6″: `5ea7d559705d36c132706d2bafbe35579a091a76`, tree `b6c88b29f7a08f45c95902fd7b4b1ef78d8c1bc6`.
- S5 focused evidence: `15f76fd7a3c750ee21c31fe6a05267f219c1d753`.
- S2 external test source: `2facd5ed86164630202428ba7ce0b3a2252d6867`; that file is byte-identical in X6″.
- **Separate control source:** `e915438dedcf5c5becef1385a6839e55740990c1`, tree `cf4810cbc5686a090da628b3d8be76888d7be260`, branch `dev/dev-06-r2-control-stream-2`, based on audit-execution `1c9f3c847e71d52e8abd78a48e9b9238e11f4fa0`. It changes only workflow/collector/tests and a static reviewed binding manifest, not product X6″.
- Historical baseline X6′ `c190b680ac0df28b59b3bb8a25030bcdb8ca5a6c` / `cf917526c19ab5d30511f0b0923b73cab6dfeb69`; qualified D6′ `9a4a228a68ade0fac5896c57de201175dd2f12d7` / `14c8a35cfc2a7f0b2abecbaa0696d1d1e1a84b06` remain exact immutable references.

Chief reviews the control source and triggers the single full qualification through the existing fixed auditor branch. Pushes to this S2 branch do not trigger it. Main, D2, historical X/D/M and frozen M′ remain unchanged.

## Strict source and output binding

`r2_source_binding.json` freezes all18 reviewed path/mode/type/blob deltas from c190 to5ea, including7 additions:6871 baseline entries →6878 source entries. A new, removed, differently moded/typed or unlisted changed object rejects. The old F01 test-file blob is retained; no resolver implementation or unrelated code enters the delta.

Preflight verifies historical c190→D6′ preservation against those exact historical trees, then verifies the approved delta to5ea. **Future D6″ is not an input**: it may be formed only after actual successful CI. Historical D6′ cannot stand in for new result/source-input metadata.

Actual frozen denominators:

| Required set | Count |
| --- | --- |
| Ordinary successes |257 |
| Discovered tests |262 |
| Isolated test names |5 =3 old +2 new |
| Old startup cases |5 |
| New native R2 invocations |10 =9 A201 +1 A202 |
| Original A–N rows |35 |
| New acceptance rows |14 =6 A2-01 +8 A2-02 |
| Required output files |1737 |
| Output hashes excluding RESULT.json |1736 |
| Program inputs in the S5 source |54 |

A count alone cannot preserve history. The collector reads **the actual qualified raw workspace log in exact D6′**, checks its frozen SHA256 and original result hash/name list, then holds all254 names with Counter multiplicity against new raw successes. The209 accepted names are compared with the historical source list and retained with multiplicity too. The new source's historical254 list must equal that raw baseline, not merely have254 entries. Actual discovered inventory minus the exact five isolated names must equal the257 raw ordinary successes, including all new ordinary tests.

All89 CLI +9 audit +31 extra controls and66/35/151/12/86/106/49 counts remain mandatory. The1737 allowlist retains all1435 original paths; source artifacts, exact input metadata, all raw output hashes, exit records and missing/blocked failures remain required. Original35 rows are re-evaluated from the pinned matrix and actual passed/dependency evidence. The14 new rows must equal the pinned explicit A201/A202 bindings, including T06's real legacy evidence. All13 expected outer runner steps must be present once with exit0 and matching raw log hashes.

## Actual Git S5 evidence review

All444 declared S5 handoff hashes and431 focused-result hashes were checked (these sets overlap; they are not875 distinct executions). Focused execution started at `1d62b4a9dcdf601f9ed6c742067173facf946d94`; comparison with5ea confirms only r2_contract metadata and read-only delivery-verifier changes afterwards. All Rust and native driver inputs are unchanged. The S2 test file also matches the originally published source.

The collector's additional case verifier was applied read-only to the **actual** published ten-case stdout/stderr/syscall evidence:

- A201: nine explicit isolated executions each have one real passed test, independently valid config and the expected standalone release predicate. matched/exact_whitespace prepare with no READY; all seven mismatch/invalid/expired cases reject. Positive root opens make negative no-access evidence non-vacuous. All fixed context reads are observed; root A appears only in prepared cases and root B never appears. Whitespace and Unicode exactness cases match the published S2 test semantics.
- A202: exact ordered23 native phases and conservative1µs-expanded strace windows prove no root-B access during T02/T04, while a fresh-root-B preflight is a positive control. Cache-hit phase avoids secret key opens, expiry is at least60s from initial load and below60s since the hit, and ordinary/recovery version2 reads are observed. The complete T01–T08 marker and native passed test are present.
- All ten enforce real UID10001 secret custody, read-only roots, no candidate execution, zero network/write calls and a single expected executable invocation. The actual isolated process UID0/DAC_OVERRIDE is the existing accepted installed-custody model; no product UID/root/time bypass was added.
- All five prior startup native stdout results and closed outcomes were also checked. S5 separately reports three new ordinary component passes.

This supports S2's T01–T05 evidence review and the new native case/phase bindings. **T06 remains pending the complete CI legacy run**; focused evidence has no full R2_ACCEPTANCE_RESULTS and is deliberately rejected by the full qualification validator. Nothing in this review manufactures a successful full result or D6″.

## S5 privacy helper and failure-only path

The S5 diagnostic helper and its tests are byte-identical to the control base. Its original historical pins are rebound by the existing narrow identity adapter only after the new exact source graph passes. Its FD traversal, output bounds, privacy checks and failure-only statuses are unchanged. Unexpected helper pins reject before override.

Normal collector privacy/staging main AST is identical except for final summary counts; no missing/blocked condition, regular-file/path guard or guard-before-write/hash operation was removed. Source privacy helpers and synthetic fixture rules are unchanged. Inherited public signed release fixture artifacts remain in the original allowlist; resolved secret values, runtime binaries/tools/targets and temporary new material outside the reviewed list are not staged.

## Preparation checks and reproduction

-23 offline collector tests pass, including same-total historical-name replacement, missing ignored/new native cases, bad source/mode/type/path, mismatch secret-open injection, A202 phase-root injection, short TTL, extra exec/network/write, focused-not-full rejection and privacy blocking.
-All5 unchanged S5 helper tests pass.
-Actionlint1.7.7, YAML/exact auditor push/ref/action SHA pins, bash syntax and inline adapter Python AST pass.
-Read-only exact source graph, original qualified254 raw list and native evidence review pass. X6″ checkout remains clean.

For offline checks, prepare clean checkouts of exact5ea and evidence15f and set `R2_CONTROL_SOURCE` / `R2_CONTROL_EVIDENCE` to their paths, then run `python3 -B docs/development/DEV-05-06-CLOSURE/evidence/qualification/test_collect_outputs.py`. Some validator unit cases construct PASS text **only in memory** as explicitly labelled test data; it is never published as qualification output. Real native evidence checks read the pinned Git evidence directly. No product test/CI rerun is performed by these offline checks.

CONTROL_REVIEW.json and the raw preparation logs bind these results. Independent audit closure, successful full qualification and exact-owner merge permission remain separate gates; no READY or audit PASS is assigned here.

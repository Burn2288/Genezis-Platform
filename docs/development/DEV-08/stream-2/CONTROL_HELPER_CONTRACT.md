# Metadata-only C8 preparation helper

`prepare_control_binding.py` implements the fa9a6fe9 four-inventory contract, superseding the older three-argument proposal example in CONTROL_LAUNCH_PLAN. It invokes the proposal CLI from the supplied exact final X8, then separately reconstructs/compares the complete expected proposal using that source's metadata functions. It never imports a test/driver/runner/collector entry point or calls Git push/Actions/test/discovery/qualification commands. Only read-only Git and Python metadata subprocesses are used.

## Chief invocation after final integrated source freeze

```sh
python3 -B <helper-carrier>/docs/development/DEV-08/stream-2/prepare_control_binding.py \
  --repo <pristine-final-X8-checkout> --source <exact-40hex-X8> \
  --default-inventory <external-raw-default-all.stdout> \
  --feature-inventory <external-raw-feature-all.stdout> \
  --default-ignored <external-raw-default-ignored.stdout> \
  --feature-ignored <external-raw-feature-ignored.stdout> \
  --chief-approval-ref <fresh-published-Chief-approval-reference> \
  --output <existing-external-directory>/control_binding.json
```

Source must be HEAD at that exact commit, with no staged/unstaged/untracked changes. Source D2 subtree must match edc8f929ceea476e7a3a269e6417b69d10247f5f. The active DEV08 control_binding.json and old forbidden DEV07 qualification/control_binding.json must not be in X8. Input files and new output must resolve outside source AND Git metadata; the output parent must already exist and output cannot exist/symlink. The helper never creates a control file inside source, commits anything or launches the approved-qualification branch.

Chief supplies actual full raw inventories already obtained on X8. Helper parses the SAME `name: test` lines as S5, without dropping/uniquing names. It does not run discovery or independently prove where four text captures were generated. Fresh approval binds their SHA256s and X8/tree; Chief must review their actual provenance. An approval reference is an explicit operator assertion, not cryptographic identity verification or new product authority.

## Checks before frozen status

- Fixed accepted REGRESSION_BASELINE SHA256, baseline e235e7c6, full original290 ordinary Counter, exact original feature/combined isolated Counter11, ignored subsets and unchanged160 execution map through complete retained control. Ordinary originals must remain in both default and feature ordinary inventories; duplicates are preserved.
- Complete legacy control is deep-copied/compared, including all requirements/history/inventories and exact68+21+8+2 rows, original39 byte maps and source-derived legacy artifact allowlist. No abbreviated child/control is accepted.
- Actual exact-source old_pins/new_pins, full required new runtime/facade/integration source entries, unique native cases,16 A–P requirement definitions and exact finite full_paths including feature-only ordinary effects. Sets are derived from final X8, not frozen at fa9's historical path count. No source/runtime execution is needed.
- Exact bytes of executable metadata inputs are checked against Git BEFORE calling proposal, including the pinned old programs. Ignored/untracked metadata shadows/pycache are rejected; source is never cleaned or mutated to make it pass. Python bytecode writes/optimization/environment path injection are disabled. This is for reviewed trusted Chief source, not a sandbox for arbitrary Python repositories.
- Consumed maps are nonempty, normalized relative paths with regular nonsymlink files and actual SHA256. Source and maps are rechecked before output. Raw proposal must exactly match the full expected fa9-contract object; a different future proposal schema requires explicit metadata-helper reconciliation, not silent fallback.

Only after successful checks, both parent.status and regression_binding.status become FROZEN_FOR_SINGLE_QUALIFICATION. Child approval and parent qualification_authority receive the same fresh Chief record containing the supplied reference, exact X8/tree, all four input SHA256s and historical_approval_not_reused=true. Historical source/control/requirements remain provenance, not reused approval. No C8 commit ID or binding self-hash is included. C8 SHA is obtained by Chief after the later external commit; this helper does not create C8 or change main.

The exact-source CLI needs a temporary proposal file, so all four inventory snapshots and the proposed JSON are staged in an external TemporaryDirectory under the output parent and removed on success/error. No other persistent artifact is written. The final target is created exclusively (no overwrite,0600), flushed/fsynced; partial target is removed on write failure. Exit0 prints EXTERNAL_C8_METADATA_PREPARED_NOT_LAUNCHED with X8/tree/output. Metadata failures exit1 and leave no approved final binding. Stdout is preparation state only, not test/qualification/PASS evidence.

## Published verification and limits

Only AST/syntax parsing of the helper and embedded validator was performed for this task; neither the helper nor any source proposal was executed. No actual X8 binding is generated here because Chief performs the operation after integration/freeze. No tests, discovery, CI, product run or full qualification were launched. Workflow/qualification/fixtures and runtime source are unchanged. Helper+contract are the only new S2 paths in this change. Existing S2 native acceptance remains pending independently; this is engineering launch preparation, not an audit or readiness claim. Five existing streams only; no extra sessions/agents, main/merge/deployment/DEV09.

## Windows CPython3.12 portability follow-up

Checkout-root comparison uses `Path(git --show-toplevel).resolve() == repo` rather than slash-sensitive string equality. Output creation uses `getattr(os, 'O_NOFOLLOW', 0)` with the existing resolved-external checks, symlink rejection and O_CREAT|O_EXCL; absent Windows O_NOFOLLOW does not enable overwrite of an existing target. `baseline` is the actual fixture key, verified by JSON reads in both the current checkout and fa9a6fe9 (value e235e7c64d75cbc8a2023b845ddb889b8168989c); no key change needed. Only helper/contract changed. Helper and embedded validator were AST-parsed, not executed; no Windows runtime qualification is claimed. Chief supplies the pristine LF checkout as specified.

## Final tamper-control schema reconciliation

S5 actual publication `189ee0212fdd1b4df398dff27dbbc524057d4da4` adds parent field `native_tamper_controls` via dev08_common.native_tamper_controls(). The independently reconstructed helper proposal now includes this exact field and imports that metadata function from the final X8. This supersedes the fa9-only expected object shape; the four-inventory CLI and all prior baseline/fresh-approval/external-output checks remain unchanged.

Before accepting a proposal, the helper reads S3's `MANDATORY_HARDENING_TAMPER_NAMES` and `MANDATORY_FULL_TAMPER_NAMES` assignments as restricted literal AST metadata from the same X8 selfcheck source, without importing/executing selfcheck. It requires unique names and exact sorted equality with S5's declared metadata list. Both dev08_common.py and dev08_selfcheck.py must be present in new_program_sha256, whose actual source bytes are checked. All declared names then remain unchanged through proposed→frozen status/approval preparation and are consumed by S5 run/collector's exact named receipt checks. There is no `len>=37`, hardcoded37 or selected-subset acceptance in this helper.

Static AST/literal inspection of S3 `2134437bba7262a5752fbcd24a5a03d84d07d665` and S5 `189ee021` confirms identical declared full sets (currently37 unique names:24 original+13 hardening). This is not37 executed tamper passes. The helper and embedded validator were AST-parsed; no helper/proposal/selfcheck/product/test/CI ran and no C8 binding was produced.

One read-only Git-blob inspection encountered an actual platform failure before edits: `exec_command failed: CreateProcess { message: "Rejected(\"Failed to create unified exec process: exec-server transport disconnected; failed to resume exec-server session: recovery timed out after 45s\")" }`. A subsequent normal readiness check/read succeeded. No permission bypass/new environment/session or qualification was used to work around it; affected operation was source inspection only.

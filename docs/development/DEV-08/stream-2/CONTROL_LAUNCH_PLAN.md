# DEV08-INT02 — external qualification control launch plan

Engineering preparation only. S2 read Git objects, workflow and runner/collector source; no tests, generator imports, qualification, GitHub Actions dispatch, control-branch creation or push were executed. Only this S2-owned document is published. S5/Chief retain ownership of workflow, qualification and fixtures. No independent audit or product-readiness claim.

## Exact inspected input and current blocker

S5 source `9c5694964d8522b8a6d6f32315897dc99efda047`, tree `0f1d99ef804c9d65d61f39b3cb9188aa5f802507`.

| Path | Actual SHA256 at inspected source |
| --- | --- |
| .github/workflows/dev08-qualification.yml | 3802d7dea2f242b63413334cf3b5f17fbe0e1de0057ae09e35cd46746fa6a9a2 |
| docs/development/DEV-08/qualification/dev08_control_proposal.py | 40fe00e3b07a2849f7ebc871537e2380ca84e681a936eb6375ef8c2e2ff14cc5 |
| docs/development/DEV-08/qualification/dev08_run.py | e959a37069d5230a47abec01443865bfacd2b9be68b0f3e9771675d4701af81d |
| docs/development/DEV-08/qualification/dev08_collect.py | b113e4f23dfaf74ab44e925400a8c9f031fa18304e566c61f08b7263d76d7edb |
| docs/development/DEV-08/qualification/dev08_common.py | 6c6b9cbbaf95ee6ef627fb08593c010f9ed0ca2863c340b6f87a0d067f09990d |
| docs/development/DEV-08/fixtures/native_cases.json | 1c213e5014286a3d32888fec66404ad57079de16e3d50b352dc890ace6f3159d |

At9c569496 the workflow has only workflow_dispatch and its job requires inputs.qualification_authorized. It cannot bootstrap the missing default-main workflow registry through dispatch alone; the Chief-reported registry absence is the INT02 premise, not an API check S2 ran. Git tree inspection confirms the workflow is absent at exact main e235e7c64d75cbc8a2023b845ddb889b8168989c. Main must remain unchanged.

9c569496 is S5 program source, NOT a frozen integrated X8. The new_pins path selection finds22 entries there and only postgres/mod.rs among the new runtime storage paths: actual unit_of_work.rs/isolated.rs, record_version.rs, cas.rs, idempotency.rs and transaction_audit.rs must come from their owner integration before freeze. Current native case input has32 cases; requirement definitions are16 A–P; retained regression artifact list is6322 and retained program map39 entries. These are inspected snapshot facts, not arbitrary quotas for a later revised X8; all final lists must be derived from that exact X8.

## Proposed minimal workflow patch (S5 applies before X8 freeze)

Add one branch-exact push trigger, limited to the external binding path. Retain manual inputs/interface and all existing validation/runner/collector/action pins. Adapt the job/checkout/environment/concurrency so push does not get skipped for missing manual inputs. Do NOT use pull_request, workflow_run, broad auditor/**, main, or arbitrary source chosen by an event payload.

```diff
--- a/.github/workflows/dev08-qualification.yml
+++ b/.github/workflows/dev08-qualification.yml
@@
 on:
+  push:
+    branches:
+      - auditor/dev08-approved-qualification
+    paths:
+      - docs/development/DEV-08/control_binding.json
   workflow_dispatch:
@@
-  group: dev08-frozen-${{ github.repository }}-${{ inputs.control_sha }}
+  group: dev08-frozen-${{ github.repository }}-${{ github.event_name == 'push' && github.sha || inputs.control_sha }}
@@
-    if: ${{ inputs.qualification_authorized }}
+    if: ${{ (github.event_name == 'push' && github.ref == 'refs/heads/auditor/dev08-approved-qualification' && github.event.deleted == false) || (github.event_name == 'workflow_dispatch' && inputs.qualification_authorized) }}
@@
-      DEV08_CONTROL_SHA: ${{ inputs.control_sha }}
-      DEV08_CONTROL_PATH: ${{ inputs.control_path }}
+      DEV08_CONTROL_SHA: ${{ github.event_name == 'push' && github.sha || inputs.control_sha }}
+      DEV08_CONTROL_PATH: ${{ github.event_name == 'push' && 'docs/development/DEV-08/control_binding.json' || inputs.control_path }}
@@
-          ref: ${{ inputs.control_sha }}
+          ref: ${{ env.DEV08_CONTROL_SHA }}
```

Keep contents:read, persist-credentials:false, cancel-in-progress:false, pinned actions, existing path/40hex/status/tree/hash validations and three-way workflow-byte equality. No main registration step. A push is an executing action, authorized only later by Chief after freeze; this plan does not authorize/run it. Restricted branch write access is an operational prerequisite for trusted Chief control, not something proved by its auditor/ name. That name confers no audit identity or PASS.

## Exact separation: X8, C8 and results

1. S5 implements the patch on its owned workflow and publishes it. Chief integrates final actual S1–S5 source and verifies INT01 exact legacy discovery. Freeze **X8** and tree **T8** only after the integrated inputs are complete. No concrete X8 is assigned by this plan.
2. Generate/inspect the external proposal from a pristine checkout of X8, using X8's own metadata programs and actual X8 discovery inventories. Do not generate against9c569496 and relabel it. Chief reviews all maps/lists, grants the single full integrated run and changes both proposal statuses to FROZEN_FOR_SINGLE_QUALIFICATION with fresh Chief approval.
3. Put the binding only at `docs/development/DEV-08/control_binding.json` in a new **C8 external control commit**, based on X8. That direct root DEV08 JSON belongs to Chief and lies outside new_pins' qualification/fixtures scan. It must be absent from X8. Also keep the old forbidden in-source path docs/development/DEV-07/qualification/control_binding.json absent, as the unchanged old runner requires. No RESULT/HANDOFF placeholder or generated evidence is added to X8.
4. C8 differs from X8 only by the external binding (plus separately approved nonconsumed control metadata if concretely necessary). The patched workflow is already in X8, so copy/retain its exact identical bytes in C8. Do not patch it only on C8: the current workflow explicitly compares X8's new_program_sha256[workflow], C8 checkout workflow, and the blob at actual GITHUB_WORKFLOW_SHA. Any different copy fails before qualification.
5. Commit C8, then obtain its real commit SHA from Git. Publish that C8/source tuple for review. Once separately authorized to launch, push precisely C8 to refs/heads/auditor/dev08-approved-qualification. Do not push this branch as a dry run. No force/rewrite/history spoof is required. If the branch already exists, Chief resolves a normal exact control-history update before launch; do not silently force it.
6. On that push github.sha is the actual C8; DEV08_CONTROL_SHA selects it automatically. The workflow checks out C8 into control and exact X8 into source. Do not set GITHUB_SHA to X8 or an old control; truthful workflow/control context remains C8, source/result fields remain X8/T8. No dispatch API call is needed for this primary path. Manual dispatch remains merely the existing interface if registration independently becomes available.

This avoids all self-reference: X8 includes no binding and no hardcoded X8/C8 SHA in its workflow; the later binding contains X8/T8/maps computed from those immutable bytes; C8's own SHA is learned after its commit and supplied by the push event, never embedded in the binding whose bytes determine C8. Its actual binding SHA256 can be computed afterwards and retained in external launch metadata/result; it is not a field hashing its own file.

## Complete external binding contract

Use the exact output schema of X8's dev08_control_proposal.propose and dev08_run.preflight, not a competing hand-written abbreviated manifest. The following is a field contract/template, NOT a frozen executable JSON instance:

| Binding field | Exact value/source rule |
| --- | --- |
| status | FROZEN_FOR_SINGLE_QUALIFICATION, after actual Chief review |
| source / tree | exact40hex X8 / T8; actual Git commit/tree, baseline descendant |
| baseline | e235e7c64d75cbc8a2023b845ddb889b8168989c |
| old_program_sha256 | all39 baseline map entries; every raw byte agrees with immutable retained programs and X8 |
| new_program_sha256 | complete X8 new_pins map, no omissions/foreign source hashes; include patched workflow |
| regression_binding | complete deep copy of existing retained control, updated as below |
| native_case_ids | unique exact source-defined IDs from X8 fixtures/native_cases.json, not producer output |
| requirement_ids / requirements | source-defined16 A–P IDs and exact definitions/evidence requirements |
| artifact_paths | exact sorted dev08_inventory.full_paths(X8, child artifact_paths); finite expectation before execution, not observed outputs |
| native_build_cfg / native_feature | dev08_real_qualification / dev07-isolated-harness |
| qualification_authority | fresh exact-source Chief freeze/run authority; no reused historical approval |
| production_ready / achieved_level | false / NONE |

new_pins enumerates every tracked file under DEV08 qualification/ and fixtures/, the new integration Rust target, workflow, unit_of_work.rs and its owned subdirectory, record_version.rs, cas.rs, idempotency.rs, transaction_audit.rs and postgres/mod.rs. No pycache/pyc/compiled objects/keys may be tracked in the consumed list. **X8/T8 bind the whole source**, including unchanged Cargo/lock/vendor/contracts/connection/startup and other bytes not individually listed in new_pins. The baseline input hash anchors original290 names/11 isolated names/160 calls,39 program bytes and historical control/result provenance. File-mode/type/blob entry preservation for the later delivery remains Chief's integrity step; do not confuse a subset hash map with the whole tree.

The nested regression_binding must retain ALL existing legacy requirements/IDs, r1/r2/column-budget definitions, historical inventories and6322 artifact paths from the verified baseline. Change source/tree to X8/T8, status to FROZEN_FOR_SINGLE_QUALIFICATION, program_sha256 to unchanged old_pins, default_inventory/feature_inventory to actual X8 discovery lists and approval to a fresh Chief authorization of this run. Preserve historical_source/control fields as provenance. Historical child workflow_sha256 is retained legacy metadata, not a substitute for the new DEV08 workflow hash. Do not replace old program bytes or old names/counts to make a run pass. Exact isolated Counter11 before explicit cfg is mandatory; new native target is compiled separately.

At the inspected snapshot, the read-only proposal CLI is:

```text
python3 <X8>/docs/development/DEV-08/qualification/dev08_control_proposal.py
  --repo <pristine-X8-checkout> --source <X8-40hex>
  --default-inventory <actual-X8-default-discovery.stdout>
  --feature-inventory <actual-X8-feature-discovery.stdout>
  --output <external-new-proposal.json>
```

This returns PROPOSED_REQUIRES_CHIEF_FREEZE, NOT authority to run. The proposal script does not grant the missing final freeze by itself. These commands are documented for Chief/S5; S2 did not execute them or perform any discovery for this task.

## Existing launch and collect interfaces to retain

After checking source/whole-tree, old/new byte maps, complete child binding, cases/definitions/output inventory and pristine checkout, the patched workflow uses the existing exact interfaces:

```text
python3 source/docs/development/DEV-08/qualification/dev08_run.py
  --repo source --binding control/docs/development/DEV-08/control_binding.json
  --output <RUNNER_TEMP>/dev08-actual --qualification-authorized

python3 source/docs/development/DEV-08/qualification/dev08_collect.py
  --repo source --binding control/docs/development/DEV-08/control_binding.json
  --output <RUNNER_TEMP>/dev08-actual --stage <RUNNER_TEMP>/dev08-published
```

Runner executes the unchanged old full API on X8 with the nested external binding, copies only verified finite legacy outputs, then separately builds --test dev08_transaction_real with the existing feature and `--cfg dev08_real_qualification --check-cfg=cfg(dev08_real_qualification)`. It runs real new native cases, private API compile-denial probes and non-product tamper selfchecks. This is not S2's diagnostic direct-SQL probe. Collector independently checks semantic DB facts, exact old invocation map, source/native binary/tools identity, immutable finite outputs, hashes/privacy/cleanup and no readiness. Only guarded staged files are uploaded; no raw private working directory. Preserve all actual exit/raw artifacts on a failed attempt without granting success or blind rerun.

The runner currently refuses before execution for a missing runtime path, wrong tree/map, dirty/untracked source, incomplete frozen child or case/output mismatch. Workflow also asserts remote main remains exactly e235e7c6… and rejects mismatch; do not relax or update that guard without Chief resolving a concrete changed baseline. The whole process must retain production_ready=false/achieved_level=NONE. A run's producer completion flag alone is not independent acceptance or permission to merge/deploy/DEV09.

## Readiness / remaining owners

INT02 is ready as a patch+binding plan, not implemented or launched by S2. S5 applies the single workflow patch and republishes its owned source. Chief integrates/pins X8, produces/reviews external C8 and authorizes its one launch after all gates. Registry/default-main absence does not authorize changing main. Every byte changed after freeze in a consumed workflow/runner/helper/schema/source requires a new source/control freeze and affected qualification; report-only carriers alone do not rerun product tests. S2 stops after publishing this plan as requested; prior S2 native acceptance status is not changed by this planning task. No CI/test/product/tool sessions or extra agents were launched.

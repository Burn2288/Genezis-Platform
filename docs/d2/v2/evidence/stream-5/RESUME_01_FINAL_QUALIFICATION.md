# S5 final documentary readback — CHANGES_REQUIRED

Source X: `9c89d83d7708ea303274be99ff2c93da91119c8c`, tree `75cc399a47e8899cb9e868391e25d01cfe8cd444`. Raw snapshot1226 Git files; no later source substituted. The source-contained authorized11-step runner stopped at step1 with exit1. Steps2…11 were NOT_RUN. S5 OWN_SCOPE_COMPLETE/overall READY/independent PASS are not assigned.

## Exact input finding S5-X-NEGATIVE-ANNOTATION-01

The frozen `examples/RESUME_01_INTERNAL_INPUTS.json` annotates incidental schema-valid changes between current full positives and older full negative examples as intended structural rejections. The strict checker correctly cannot prove111 such named negatives:

| Procedure | Request | Result |
|---|---:|---:|
| IP-jit-grant.write.v1 |42|9|
| IP-bootstrap-nomination.write.v1 |49|11|

Vectors57 and78, negative_request/negative_result mutations, are the affected input locations. Their positives validate and their full negatives reject; the error is the asserted intent of every diff, not permissive product schemas. Isolated single-diff counterexamples remain schema-valid (for example, changing target_id from grant1/nomination1 to x). Exact pointers/errors/current input hash and minimal cases are in FINAL_USED_INPUTS.failed_input_finding; all111 diagnostics remain in FINAL_SOURCE.base.json. Affected source helper: generate_field_controls.py changes() annotates replacements indiscriminately as enum_or_type_at_changed_pointer.

Required new-source correction: preserve the original source negatives/history and strict expectations; distinguish incidental valid/semantic differences from actual intended schema-invalid paths, or author minimal same-positive-base structural negatives. No schema weakening, expected-result flip or diagnostic suppression. X inputs, scripts, fixtures, plan and registries were not edited. A corrected frozen source/new chief command is required before retry.

## Executed evidence and limits

Step1 performed12940 schema instances with0failures, including1397 field controls/8391 full cases,102 internal controls and299 full transition instances. Main strict scope retained111 intended-negative gaps. Source vector1756checks had0mismatches/gaps;12 narrative models76finite predicates+20typed witnesses had0mismatch. Those bounded successes do not override the main gap or complete the11-step plan.

Actual step1 union dependency capture is complete; the independent post-run byte/resource/import verification returned unchanged=true/0changes and is embedded in FINAL_USED_INPUTS. Source selection/discovery was separately audited:977 selected inputs,0missing; this metadata audit did not resume later semantic steps. Final Relations/Omissions explicitly record NOT_RUN. Source actual imports/code/resources, including optional FormatChecker dependencies, are in FINAL_USED_INPUTS.executed_environment. No capture/report was used as a semantic oracle for this run.

Only the seven preapproved S5 report outputs are published. Delivery commit/tree and exact X→delivery selected-input equality are reported after publication, avoiding a self-SHA. Chief still owns fresh actual-delivery manifest/index/link/whole-Git checks; no source packaging proof is inherited to delivery.

Personal execution in the existing S5 chat; zero additional AI sessions/subagents/reviewers. All420 achieved levels remain NONE. Product/handlers/runtime/live/SQL/crypto/provider/host/deploy/main NOT_RUN. No new percentage or independent PASS. Report-only failure checkpoint; no claim of final completion.

# Final normative integration · S3 response to S4

Sources — S4 `cebb159cc75b0bdb80811b357aa56dd73c06d82f` (initial review IDs originally published in `bb6fd7e1859ae65c09a5914e1d195bda63b8f2e6`) and unified PROPOSED S1 `937782b`. Existing accepted invariants remain mandatory; numeric candidates require owner disposition. The six new child operations close accepted lifecycle coverage and do not add product features outside auth/privacy/handle scope.

| Exact finding | Concrete response | Verification |
| --- | --- | --- |
| D2-W3-S4-01 | CR-14 establish succeeds only ACTIVE proof; challenge has independent CAS revision. Each approve/revoke/JIT/recovery/browser operation uses its own state domain. assurance.read returns record_kind with state conditionally constrained to its own automaton. step_up_proof entity now contains actor/session/challenge/intent/audience, individual session/membership/binding epochs, target command/scope/version, intent digest, operation_id and issued/expiry/revoke fields. BOUND requires nonnull Operation link. Authority remains server-derived. | Closed schema fields match DATA_DICTIONARY55 entities/601 fields, 119 request/result/error schema examples validated. Source proof cannot be reused for another Operation, expiry/revoke checked before send. |
| D2-W3-S4-02 | Profile publish now accepts only published_fields plus visibility EXPLICIT_CONTEXT/context_ids1…32. PUBLIC/TENANT_MEMBERS removed from current publication DTO/entity visibility. Create requires opt_in/notice, updates allow explicit null cleanup. Delete immediately closes public visibility, returns cleanup state DELETION_PENDING, profile_state DISABLED, operation_id and privacy_epoch; completed cleanup becomes DELETED independently of operational identity. | Private/default and other-context denial are semantic vectors NOT_RUN. All wire examples validate. Profile update example commits input display_name Demo and matching result Demo, version2/privacy_epoch2. Publication example explicitly starts with stored Demo v1. |
| D2-W3-S4-03 | Canonical alias map covers S4 shorthand and field translation. Added factor.enrollment.begin, approval.revoke, jit.decide, jit.revoke, recovery.decide, handle.reissue.review under their CR families. Existing factor.enroll now completes verified enrollment via enrollment_id/receipt and returns ACTIVE factor/version1 plus enrollment_version CAS+1. Approval request uses evaluate purpose APPROVAL_REQUEST, target_version and intent digest; decision requires actual approval_id. JIT request has explicit actions/resource_ids; browser handoff has original challenge, one-time state and trusted completion receipt, returns adapter receipt only. | Each new child has request/result/error schemas, capability/assurance, exact state, transaction, replay semantics, examples. No duplicated complete endpoint or implicit privilege recovery. New total119. Alias routing uses canonical contract and never trusts client actor/scope. |
| D2-W3-S4-04 | Shared current candidate is receipt/admission replay horizon7d, challenge300s/proof120s/approval900s/JIT1800s; backup30d, diagnostics14d, Operation30d/security90d and deletion/revocation marker at least37d plus any outstanding restore/queue window. Root quotas use action-intent units and current limitsVersion; schema grammar/actions imported from S4 without edits. | Own §08 references same C-INTEGRATED-1 numbers, entity schemas generated from data dictionary. DATA/DELIVERY record GC prerequisites. Proposed values are distinguished from accepted existence of controls; owner/legal choices remain open. |

## New exact child IDs

- CR-14.assurance.factor.enrollment.begin.v1
- CR-14.assurance.approval.revoke.v1
- CR-14.assurance.jit.decide.v1
- CR-14.assurance.jit.revoke.v1
- CR-14.assurance.recovery.decide.v1
- CR-16.handle.reissue.review.v1

Canonical completion is CR-14.assurance.factor.enroll.v1. Browser completion remains CR-14.assurance.browser.complete.v1 and returns CONFIRMED_ADAPTER_RESPONSE with consumed handoff; only CR-14.assurance.establish.v1 produces proof. Reissue review approves eligibility evidence only; cooldown must also expire, and a distinct atomic claim creates new generation.

## Validation

FINAL_NORMATIVE_VALIDATION.json and FINAL_NORMATIVE_VECTORS.json contain178 meta-valid schemas,119 valid requests,119 valid results,119 valid errors, and119 invalid examples for each of those three classes. All357 positives accepted and357 negatives rejected by JSON Schema2020-12 with FormatChecker/local refs. Full local reference/JSON-pointer walk resolves912 references. JSON Schema tests shape, not transaction correctness or business authorization. Semantic-negative/runtime/live remain NOT_RUN. Prior CONT-SEM-08 all113 evidence stays pinned to its original scope; six additions are separately covered here. No new child processes in this pass.

Delete integration clarification: persisted Profile DELETION_PENDING is the authoritative immediate visibility deny. response.profile_state DISABLED is a visibility-only projection alias for S4 semantics, never an alternative persisted deletion state. Completed cleanup persists DELETED.

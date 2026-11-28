# D2 W3 · Stream 2 contract reconciliation

Reviewed Stream 1 9dc96ccdf3ce7e74eb894c0a18357edf6d889461, initial UX 4854aac8928db27c28f319b52611407a65bb47fd and Stream 3 f771fb40b98c79b986659e4ef2fff26c29bc6081. Stream 1 candidate preserves accepted scope and material owner decisions. The review does not approve those decisions.

| Finding | Response | Status |
|---|---|---|
| S2-W3-01 P2 · proposed child names diverged | Renamed policy→rule, stepup→assurance, team grants→capability, access revoke→grant revoke and onboarding draft naming. Forty-two catalog actions now resolve to exact S3 operations with embedded typed request/result definitions, pinned schema links, capability, assurance, errors and tx. | Resolved in UX_ACTIONS.csv and documents |
| S2-W3-02 P1 · seven support actions absent | Escalate, availability, diagnostic link, assignee list, message list, resolve and start-review have no operation in S3. Marked GAP_NO_CANONICAL_OPERATION. S3 must define exact contracts or agree a lossless mapping with Support owner. | Open S3 integration |
| S2-W3-03 P1 · ticket state mismatch | S3 exposes OPEN/ASSIGNED/WAITING/CLOSED; §07 proposes separate review/resolution stages. Need one authoritative lifecycle and exact mapping before implementation. No silent collapsing in UX. | Open S2/S3 |
| S2-W3-04 P2 · initial field lists were screen-level unions | Replaced action request/result fields with exact canonical schema definitions. Added explicit precedence and corrected envelope input/scope, INVALID_REQUEST and BUDGET_EXCEEDED naming. Initial prose examples need canonical fixture replacement. | Partially resolved; example rebinding open |
| S2-W3-05 P2 · catalog gaps beyond named operations | Entitlement/preferences/form analytics local aliases require explicit migration to published operations and full error/state mapping. Child IDs alone do not settle candidate numeric/visibility policies. | Open integration |

Checks performed: parsed canonical COMMAND_CATALOG and all 42 referenced JSON schemas; checked operation membership and exact schema extraction. Product semantic execution remains NOT_RUN. No children launched for this W3 pass. Previous two D2 children completed.

## Closure against S3 9720ae525083b09fd1fd00689d11ae1c5ed2f861

S2-W3-02 resolved: all seven ticket operations now exist and all 49 UX actions resolve. S2-W3-03 resolved: §07 canonical operation table consumes the new review/resolve lifecycle and semantics, including restriction CAS and separate external UNKNOWN. S2-W3-04 resolved for ticket examples: all 14 ticket operations have request/result examples copied from the exact canonical catalog, 28 fixtures validated against JSON Schema 2020-12 and local common references. Exact typed inputs replace local field aliases in the ticket action table. General non-ticket candidate examples still require integration review. S2-W3-05 remains broader integration work outside these seven gaps.

All schema URLs and embedded definitions in UX_ACTIONS.csv now target this new S3 SHA. Changes are confined to Stream 2 documents. No new children launched. Runtime semantic scenarios remain NOT_RUN.

## Final S5 schema synchronization

Canonical source 4e43eeeabc664fecfcaf3f8424825004a45682a7. Compared all 49 request and 49 result definitions structurally and all 147 request/result/error schema references. Corrected definitions: [["CR-14.assurance.evaluate.v1", "result"], ["CR-13.submission.correct.v1", "result"], ["CR-13.submission.delete.v1", "result"]]. All 98 definitions now equal canonical $defs exactly; references pin the same SHA and fragment. Operation errors, capability/assurance and transaction descriptions refreshed from the same catalog. This is document equality verification, with runtime NOT_RUN. No children launched; previous children completed.

# Сквозные документальные traces X-01…X-12

Все значения синтетические. Каждая запись содержит exact request, отдельный server-derived context, guards, transaction set, event, ожидаемый result/error, UI outcome и schema-invalid мутацию. Внешний эффект не включён в локальную транзакцию. Operation UNKNOWN означает возможную отправку с недостаточным подтверждением. Время в fixture — синтетические часы.

| ID | Сценарий | Критерии |
| --- | --- | --- |
| [X-01](X-01.json) | Owner bootstrap and BYOB | A-05,A-31,A-55 |
| [X-02](X-02.json) | Assign Admin and owner transfer | A-07,A-08,A-55,A-60 |
| [X-03](X-03.json) | First entry and onboarding | A-01,A-16,A-22 |
| [X-04](X-04.json) | Known user in another audience | A-02,A-04,A-06 |
| [X-05](X-05.json) | Additional private resource | A-20,A-21,A-31 |
| [X-06](X-06.json) | Concurrent decisions and uncertain effect | A-09,A-10,A-17,A-18,A-60 |
| [X-07](X-07.json) | Form correction deletion and attribution | A-22…25,A-30,A-38 |
| [X-08](X-08.json) | Profile and competing handle claims | A-33,A-56,A-57 |
| [X-09](X-09.json) | Rule causal cycle and quotas | A-32,A-37,A-59,A-64 |
| [X-10](X-10.json) | Appeal and case-bound OP diagnostics | A-27,A-35,A-39,A-61,A-68 |
| [X-11](X-11.json) | Restore after deletion and revocation | A-30,A-31,A-36,A-65 |
| [X-12](X-12.json) | Entitlements locale and presentation | A-53,A-54,A-66,A-67 |

S5-03 initial candidate remains subject to cross-review against Stream 3 canonical schemas and Stream 4 protocols. No JSON field named metadata:any or executable handler is used. These fixtures are documentary conformance input; this initial slice does not claim final field-level completeness of every operation in all 18 families. Ticket close/reopen, pagination/export and secondary actions require additional vectors against the complete canonical operation catalog during integration.

[Documentary validation](../evidence/stream-5/EXAMPLE_VALIDATION.md)

W3 canonical alignment uses Stream 3 f771fb40b98c79b986659e4ef2fff26c29bc6081. [All 94 operation conformance fixtures](CANONICAL_CONFORMANCE.json) use pinned canonical schema refs. [Exact remaining gaps](../evidence/stream-5/EXAMPLE_GAPS.csv). Eleven primary X DTOs are canonical; X-11 remains internal restore. Preliminary candidate schemas are retained as labelled history.

Final canonical revision 4e43eeeabc664fecfcaf3f8424825004a45682a7 supersedes earlier S3 conformance counts. All 113 operations indexed in CANONICAL_CONFORMANCE.json. Field vectors cover 343 original fields with mapped action-intent names and exact current constraints. Remaining unresolved rules schema and semantic gaps are explicit in evidence.

Continuation semanticVectors in each X JSON use checkpoint base9e73ab718a0baf8576f64db90a4c05e3d8ce2a57. Each includes positive, negative and concurrent prestate/request/write-set/outcome/recovery/UI. [Verification](../evidence/stream-5/CONTINUATION_SEMANTIC_VALIDATION.md).

Final119 multi-step traces: [MULTISTEP_X_TRACES.json](MULTISTEP_X_TRACES.json). Exact latest validation: [FINAL_MULTISTEP_VALIDATION](../evidence/stream-5/FINAL_MULTISTEP_VALIDATION.md).

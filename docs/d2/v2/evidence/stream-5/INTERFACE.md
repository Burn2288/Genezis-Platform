# D2-CORRECTION-R1 · интерфейс трассировки потока 5

Основание — аудит `ea3167e`, subject `3564b6bc4273e6098aec05bdac487e7b91ca189b`. Владелец делегировал принятие рекомендованных документарных решений главному инженеру. Принятые таким способом design choices ссылаются на конкретный decision record и автора CHIEF_ENGINEER_UNDER_OWNER_DELEGATION; старое PROPOSED не переносится как вечный blocker. Реальные значения deployment inputs требуют источника и launch gate.

## Два канонических результата

`REQUIREMENTS_TRACEABILITY.csv` сохраняет исходные requirement IDs и добавляет отдельную строку каждой из 105 accepted feature IDs. Новые ключевые поля — `feature_id`, `source_input`, `source_authority`, `writer_operation`, `writer_procedure`, `storage_fields`, `storage_constraint`, `read_operation`, `read_model_fields`, `transition_ids`, `transaction_set`, `acceptance_vector`, `schema_refs`, `design_decision_ids`, `verification_state`, `exact_dependency`. Пары entity.field и JSON Pointers задаются буквально; общий A-ID не является доказательством writer/source.

`FIELD_ACCEPTANCE_MATRIX.csv` сохраняет FIELD IDs v1, добавляет точный field source/producer, public-to-internal call chain, storage keys/constraints, read projection и field-level acceptance. Новые сущности enrollment/bootstrap, durable consumer/evaluation/reservation, initial-space policy и migration campaign получают отдельные строки после принятого S3 dictionary. Старые IDs не переиспользуются для другого поля.

Для закрытия нужны actual canonical v2 artifacts S3/S4/S2. Первоначальная строка имеет DRAFT_DEPENDENCY, конкретный missing artifact/field и исходное audit ID. Она становится DOCUMENTED_VERIFIED лишь после проверки source → authority → reachable writer → typed storage → allowed state → readable output → precise documentary vector. Schema-valid fixture отдельно от semantic-negative expected outcome; runtime NOT_RUN.

## Существенные проверки R1

- A01 — zero-factor first owner способен получить ограниченный bootstrap admission и FactorEnrollment store без цикла proof-before-first-factor. Приглашение/permit/recovery имеет writer, version, expiry и consume/revoke.
- A02 — local-only publish связывает proof с local mutation receipt; внешний Operation отсутствует и не выдумывается для удовлетворения FK.
- A03 — persisted states, legal transitions, status projection и event payload совместимы для всех stateful entities.
- A04 — единый tenant/global-owner scope имеет schema/SQL identity и exact ACK mapping; RESTORE либо согласованный consumer, либо отдельный typed barrier.
- A05 — per-consumer application, evaluation dedup, reservation/lease/commit evidence и compute/action quotas имеют durable keys и один crash/retry protocol.
- A06 — антифлуд имеет source event, key/window/dedup/late/reset producer и typed rule fact; первый и шестой одинаковые сообщения дают разные определённые исходы.
- A07 — initial_space_ids сохраняется в versioned policy, читается после restart, фиксируется для admission и не переписывает уже выданные grants.
- A08 — migration campaign/cohort/cursor/progress содержит durable plan/start/pause/resume/finish и readback.
- A09/A10 — build/config/run dependencies и один operational profile принимаются по делегации и связаны с типизированными deployment inputs.

## Reference-review refinement

`storage_fields` now contains actual baseline dictionary references only. Early conceptual targets are retained in `draft_target_concepts_not_canonical_refs`, explicitly outside canonical field evidence. The `canonical_*_refs_json` arrays contain only actual public operation/schema/internal protocol/dictionary/state references; `trace/check_route_references.py` resolves these exact arrays without parsing narrative or historical names. A reference-resolution result is distinct from semantic sufficiency. Current dispositions:50 baseline reference associations for review only,55 exact correction dependencies. All199 preserved rows are individually classified. Historical v1 field case counts are `baseline_executed_schema_cases`; current-v2 execution remains0 until corrected fixtures are actually checked.

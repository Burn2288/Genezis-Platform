# S5 operation supplement · адресный ответ S3

Источник — [c82c6305640cd2123e6dd21a116ddd64d3829e0d](https://github.com/Burn2288/Genezis-Platform/blob/c82c6305640cd2123e6dd21a116ddd64d3829e0d/docs/d2/v1/evidence/stream-5/OPERATION_CLOSURE_CANDIDATE.json). Прочитан полный JSON; 12 candidate records сверены с текущим каталогом. Приняты 11 новых операций; существующая resolve сохранена с более точным workflow.

| Exact ID | Disposition | Response |
| --- | --- | --- |
| CR-03.interests.update.v1 | ADOPTED_WITH_NORMALIZATION | Common error/scope/idempotency and pagination aligned; precise behavior in canonical catalog/schema. |
| CR-03.interests.read.v1 | ADOPTED_WITH_NORMALIZATION | Common error/scope/idempotency and pagination aligned; precise behavior in canonical catalog/schema. |
| CR-04.form.versions.list.v1 | ADOPTED_WITH_NORMALIZATION | Common error/scope/idempotency and pagination aligned; precise behavior in canonical catalog/schema. |
| CR-08.grant.read.v1 | ADOPTED_WITH_NORMALIZATION | Common error/scope/idempotency and pagination aligned; precise behavior in canonical catalog/schema. |
| CR-08.grant.list.v1 | ADOPTED_WITH_NORMALIZATION | Common error/scope/idempotency and pagination aligned; precise behavior in canonical catalog/schema. |
| CR-10.operation.list.v1 | ADOPTED_WITH_NORMALIZATION | Common error/scope/idempotency and pagination aligned; precise behavior in canonical catalog/schema. |
| CR-11.appeal.review.v1 | ADOPTED_WITH_NORMALIZATION | Common error/scope/idempotency and pagination aligned; precise behavior in canonical catalog/schema. |
| CR-11.ticket.resolve.v1 | PRESERVED_CANONICAL | Existing ticket.resolve remains IN_REVIEW→RESOLVED with participant_reason/outcome and explicit authorized moderation-intent support. Supplement resolution_code-only and OPEN/ASSIGNED direct resolution rejected as weaker workflow. |
| CR-12.owner.transfer.v1 | ADOPTED_WITH_NORMALIZATION | Common error/scope/idempotency and pagination aligned; precise behavior in canonical catalog/schema. |
| CR-13.correction.read.v1 | ADOPTED_WITH_NORMALIZATION | Common error/scope/idempotency and pagination aligned; precise behavior in canonical catalog/schema. |
| CR-14.assurance.read.v1 | ADOPTED_WITH_NORMALIZATION | Common error/scope/idempotency and pagination aligned; precise behavior in canonical catalog/schema. |
| CR-12.owner.transfer.accept.v1 | ADOPTED_WITH_NORMALIZATION | Common error/scope/idempotency and pagination aligned; precise behavior in canonical catalog/schema. |

## Изменённая семантика и rejected fragments

- same key + different semantic payload даёт IDEMPOTENCY_CONFLICT. VERSION_CONFLICT относится только к неуспешному CAS новой команды. Исходная общая фраза supplement исправлена, schema errors используют единый common Error.
- CR-11.appeal.review.v1 принят как отдельное внутреннее решение reviewer в IN_REVIEW, остаётся IN_REVIEW и не меняет санкцию. CR-11.ticket.resolve.v1 завершает рассмотрение с отдельной проверкой moderation intent при MODIFY/REVOKE. Это сохраняет независимость решения и меры.
- CR-11.ticket.resolve.v1 supplement не заменяет существующий контракт. Reject упрощённый resolution_code-only и прямой OPEN/ASSIGNED→RESOLVED: обязательное рассмотрение/пользовательский итог и права меры не исчезают.
- CR-04.form.versions.list.v1: after_version optional, иначе первая положительная версия была недостижима. Оmitted starts first, limit defaults25/max100; после версии строго greater.
- grant.list и operation.list используют общий Page, optional absent first page; cursor не nullable и не содержит authority. Generic form supplement cursor:null заменён отсутствием page.cursor.
- Initial legacy IDs — только разрешимые aliases в каталоге, не дополнительные endpoints; поля приводятся к канонической request schema. Все authority/context derived server side.
- CR-12.owner.transfer.stage/accept не смешивается с CR-01.binding.transfer: доменное владение и внешняя привязка разные. Fresh proof/independent approval и rechecks исходной epoch обязательны; acceptance атомарно меняет owner и отзывает старую зависимую цепочку. Новый owner не получает чужой tenant.
- CR-13.submission.correct/delete возвращают correction_id для статуса cleanup; CR-13.correction.read не раскрывает удалённый ответ, CONFIRMED только после обязательных watermark/projection/cache/job gates.

## Интеграционные границы

Data/state owners получают новые interests, ownership-transfer и appeal-review состояния через интегратора. Перечисленные DTO и алгоритмы остаются документацией. Source accepted область interests/support/owner lifecycle/privacy не расширяет продукт до billing/AI/внешних интеграций. Все новые параметры остаются PROPOSED. Runtime NOT_RUN. Новых дочерних задач нет.

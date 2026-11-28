# D2 · смысловая трассировка потока 5

Статус **INITIAL_CANDIDATE_WITH_DEPENDENCIES**. [Матрица](../../REQUIREMENTS_TRACEABILITY.csv) сохраняет 69 ID принятого D1 и добавляет 89 кандидатов дочерних операций. Их семейства CR-01…18 сохраняют прежний смысл. Новая дочерняя запись имеет статус PROPOSED, который относится к декомпозиции и имени операции. Принятое обязательство, например lifecycle Profile или strong admin authentication, сохраняет исходный нормативный приоритет.

Основание — [принятый D1 v2](https://github.com/Burn2288/Genezis-Platform/tree/cff2e1bce49084af8aed615217e292dd752ca9ed/docs/d1/v2), [пакет D2](https://github.com/Burn2288/Genezis-Platform/tree/f0d28357a1d5912b86778ead93d6ebbc6d172101/docs/auditor/D2-CONTRACT-MANIFEST-2026-11-28), [проверенные нормы EX-01…09](https://github.com/Burn2288/Genezis-Platform/blob/3516eb4c6c9bd5ae500489d87fc3ab6a779dc6fd/docs/auditor/D1-REVIEW-2026-11-27-R1/BASELINE_EXCERPTS.md) и [архивная производная](https://github.com/Burn2288/Genezis-Platform/blob/cff2e1bce49084af8aed615217e292dd752ca9ed/docs/d1/v2/evidence/r1/VERIFIED_SOURCE_LEDGER.md).

## Чтение колонок

- Первые 14 колонок сохраняют формат D1. `d1_document_section` закрепляет прежнее место нормы, `document_section` ведёт к принятому потоком формату текущей приёмки. Исторические строки U-10/11 продолжают описывать прежний D1 и служат процессной исходной нормой.
- `operation_ids_candidate` задаёт конкретные предложенные имена и зависимости. Для исходной строки список включает применимую семью целиком и задаёт множество проверки декомпозиции. Точная связь requirement→subset child operations уточняется после получения каталога Stream 3. Наличие имени в списке не означает завершённую спецификацию DTO.
- `data_contract` перечисляет агрегаты/проекции, которые нужно сверить с data dictionary. Это указатель на данные, а не определение полей. `state_contract` содержит proposed стабильное имя state machine для сопоставления с STATE_TRANSITIONS.
- `ux_binding` сохраняет принятый UX ID и явно требует action ID из D2-S2. Capability остаётся scoped действием. Pending-маркер означает отсутствие канонического машинного ID в полученном срезе.
- `x_trace_ids` связывает требования со сквозными X-01…12. `implementation_level_key` связывает исходное требование или семейство с матрицей трёх уровней. При объединении функций необходимо явное отношение many-to-one, сохранённое интегратором.
- `schema_binding_status`, `dependency_packages` и `coverage_status` делают недостающий формальный результат видимым. После интеграции строка получает ссылки на канонические request/result/error/entity schema IDs и JSON Pointer каждого существенного поля.

## Обязательная проверка при синхронизации

| Проверка | Ожидаемый результат |
| --- | --- |
| Source → norm | Каждая принятая функция исходного FEATURE_CATALOG имеет исходное требование либо отдельную новую строку с точным source и статусом. Пожелания F-18…25 сохраняют отдельный предложенный этап. |
| Norm → child contract | Для каждого принятого чтения и мутации указано точное семейство, имя, версия, владелец, schema ID и result/error. Отдельно проверить ticket list/assign/reply/close, операции профиля, owner transfer, configuration/locale/entitlement и ограниченную диагностику. |
| Contract → field | Каждое поле request/result/entity имеет JSON Pointer, тип, ограничение, владельца, происхождение и criterion. Клиентский selector не становится authority. Поля audit, causal root, epoch и retention также входят в проверку. |
| Contract → state/tx | У каждой мутации есть допустимое исходное состояние, expected version, транзакционные записи, idempotency scope и event. Admission, local commit и внешний эффект имеют отдельные исходы. |
| State → UI | Все ожидания, конфликты, отказы, cancel/timeout, недоступность и UNKNOWN имеют отображаемый read model. Неподдерживаемая Telegram возможность ведёт к определённому fallback. |
| UI → acceptance/level | Каждый action ID покрыт позитивной и применимой отрицательной пробой, concurrency/replay и тремя конечными уровнями. Schema-valid semantic denial сохраняет runtime NOT_RUN. |

## Первоначальные пробелы

1. Stream 3 должен утвердить имена дочерних операций и allocation расширений внутри семейств. В частности moderation restrictions не следует молча превращать в AccessGrant, а OP JIT не следует считать полномочием обычного tenant owner.
2. Stream 1 передаёт полный atomic FEATURE_CATALOG и Q/P-R1 decision register. Унаследованные 69 строк покрывают D1, однако полнота поля/функции D2 пока не доказана. Материальные OPEN отражаются в зависимых schemas и fixtures как PROPOSED.
3. Stream 2 связывает экран, поле, validator и точный action. Stream 4 подтверждает capability/assurance/approval/JIT и privacy. Указатель на прежнюю роль не подтверждает эту связь в новой версии.
4. Все request/result/error/events schemas и storage contracts требуются для field-level resolution. До их получения матрица не заявляет schema conformance или sufficiency PASS.
5. Пока нет общего интеграционного SHA, D2-S5-04 и финальная полнота D2-S5-01 остаются предметом W3. В текущем срезе выполнены исходная декомпозиция и карта явных зависимостей.

## Документальные проверки

Проверены CSV parse, 158 уникальных requirement IDs, сохранность всех 69 исходных ID и формулировок нормы, формат 89 уникальных дочерних IDs `CR-xx.name.v1`, диапазоны семейств, присутствие всех A-01…60 в унаследованных ссылках и покрытие X-01…12 в карте. Сами контракты в этой подзадаче не исполнялись. Продуктовый runtime и live evidence не создавались.

Формат сверяется с [COORDINATION](https://github.com/Burn2288/Genezis-Platform/blob/4fa9944d015b194c39c29a2e0ae09fdd5b18734c/docs/d2/v1/COORDINATION.md). Opaque IDs до 128 символов, positive integer versions, UTC timestamps и JSON Schema 2020-12 относятся к обязательным проверкам кандидата. Этот индекс не дублирует определения схем.

Изначально выявлены расхождения draft examples с декомпозицией: stageBinding/bindResource, assignAdmin/inviteCapability, readCommunityHome/getCommunityHome, createAppeal/createTicket. Это требует единого выбора operation ID со Stream 3. `CR-17.reconcileRestore.v1` нельзя считать согласованной операцией Registry: восстановление относится к storage/operation protocol и нуждается в отдельном назначении владельцем каталога. Замечание передано владельцу examples. Такие несовпадения сохраняют статус draft и не допускают заявления общей schema/semantic conformance.

Ответ редактора examples в текущем срезе: readCommunityHome заменён getCommunityHome, восстановление вынесено в INTERNAL.restoreReconcile.v1. StageBinding, assignAdmin и createAppeal обозначают отдельные предложенные lifecycle действия и требуют расширения или согласования общего каталога, а не механического переименования в другую команду.

## W3 · сверка конкретного каталога

Проверен COMMAND_CATALOG на `f771fb40b98c79b986659e4ef2fff26c29bc6081`: **94 операции**. Число 73 не соответствует этому дереву. На том же SHA проверены DATA_DICTIONARY (468 полей) и STATE_TRANSITIONS (61 переход). FEATURE_CATALOG на `9dc96cc` содержит 140 функций; каждый их requirement_id присутствует в исходных 69 строках. Это подтверждает сохранение связанного нормативного ID, но отдельная функция ещё требует точного child/field/vector binding. UX_ACTIONS на `4854aac` содержит 49 действий.

Из 89 первоначальных кандидатов 72 получили ссылку на канонический operation ID. Семь сопоставлений read/list/resume/guidance/validate требуют отдельного доказательства достаточности семантики и помечены `CANDIDATE_COVERAGE_REQUIRES_SEMANTIC_PROOF`. Остальные 17 остаются `MISSING_DISTINCT_OPERATION`. В каталоге найдены ещё 28 операции, которых не было среди первоначальных 89 дочерних строк. Их требуется привязать к точной норме/feature и criterion. В [OPERATION_GAPS.csv](OPERATION_GAPS.csv) всего 120 строк, включая обе стороны разницы. Сохранённые `OP-<old-id>` являются provenance первоначального предложения; исполняемое имя при наличии сопоставления находится в `contract_or_event_id`. Несколько прежних меток могут указывать на один каталог, поэтому число строк не доказывает число отдельных API.

[FIELD_TRANSITION_GAPS.csv](FIELD_TRANSITION_GAPS.csv) содержит 428 открытых записей. Автоматическая часть выявляет UX-поля, отсутствующие как точное имя в request definition, и мутации без явного перехода по action ID. Эти записи требуют проверки вложенного JSON Pointer владельцем схемы. Остальные записи перечисляют field-level acceptance mapping для всех содержательных полей DATA_DICTIONARY, кроме общих id/version/tenant_id. Они отражают незавершённую трассировку поля до тестового вектора. Они не заявляют, что поле отсутствует в схеме или контракт ошибочен.

Проверка схемы поля по поиску имени — начальный индикатор. Окончательное закрытие требует разрешения $ref/JSON Pointer и сравнения типа, обязательности, границ и authority. Канонические schema request/result/error пути подставлены в дочерние строки, когда каталог содержит соответствующую операцию. Переходы подставлены только при точном совпадении action ID; отсутствие перехода сохранено явно. Матрица сохраняет незавершённые зависимости для исходных строк, которые требуют many-to-many уточнения по FEATURE_CATALOG. До закрытия этих записей полная D2-S5-01 sufficiency не заявляется.

Дополнительно три family-level записи BUSINESS_ERROR_SEMANTICS_OPEN требуют конкретных business error discriminants CR-14/16/18. Общий набор из семи ошибок admission не закрывает assurance expiry/approval, handle collision и safe registry outage, а также evaluator budget/recursion/disable. Требуется точный result/error schema и UI mapping каждого исхода.

## Продолжение W3 · конкретизация 17 операций

Повторно прочитаны FEATURE_CATALOG на `a7e813696f712ca7599e9b2d39f39ff411db0b7f`, UX_ACTIONS на `621c871ca7a92c121efdebfd5e5518bb8058c505` и 94 операции S3 на `f771fb40b98c79b986659e4ef2fff26c29bc6081`. Слой locale/reduced_motion preferences не содержит interests, поэтому подмена ими локальных интересов отклонена. Список форм не эквивалентен read версии по submission. Допуску нужны самостоятельные scoped чтения, а ticket resolution не должен возвращать OPEN.

Для 11 из первоначальных 17 операций подготовлен [OPERATION_CLOSURE_CANDIDATE.json](OPERATION_CLOSURE_CANDIDATE.json) с точными request/result/error schemas, authority, транзакцией, concurrency/replay и отрицательными критериями. Owner transfer дополнен отдельным адресным acceptance, поэтому supplement содержит **12 типизированных контрактов**. Они остаются PROPOSED и требуют принятия владельцем S3 и согласования S4. Их опубликованное наличие не присваивает им статус канонического контракта.

Остальные шесть получили предметный disposition: issueChallenge — часть canonical assurance.evaluate; createApproval — intent/evaluate плюс отдельное approve, с требованием исправить typed result; reissue eligibility — внутренний CAS cooldown/review; registry descriptor read — доверенный build/registration port; causal quota reserve — атомарная часть evaluator; disableRule — канонический CR-09.rule.disable.v1. Для внутренних процедур описаны входы, authority и результат в `internal_dispositions`. Это закрывает вопрос расположения процедуры, а семантическое подтверждение и согласование каталога остаются у S3/S4.

Итоговый operation ledger содержит **120 записей**: 11 `TYPED_SUPPLEMENT_PENDING_S3_ADOPTION`, 3 `INTERNAL_PROCEDURE_DISPOSITION`, 3 `CANONICAL_COMPOSITION_SEMANTIC_REVIEW`, 72 ранее сопоставленных candidate/review записей, 28 канонических операций без первоначальной child-row привязки и 3 business-error gap. Проверено отсутствие оставшихся `MISSING_DISTINCT_OPERATION`. Field-level ledger из 428 записей продолжает редактировать главный инженер. Все 12 новых JSON Schema проверены Draft202012Validator.check_schema; продуктовые проверки NOT_RUN.

## Сверка обновления S3 · 9720ae5

Новый каталог на `9720ae525083b09fd1fd00689d11ae1c5ed2f861` содержит **102 операции**. Проверены фактические request/result/error определения для `CR-11.ticket.resolve.v1` и `CR-01.binding.read.v1`. Приняты три связи первоначальных операций: resolveTicket и reviewAppeal теперь используют canonical ticket.resolve; getBinding использует отдельный binding.read вместо прежнего list-кандидата. В ticket.resolve различаются ANSWERED/UPHELD/MODIFY/REVOKE; изменения меры требуют restriction_id/version и moderation_intent, а результат RESOLVED возвращает nullable operation_id. Это заменяет прежние отдельные схемы resolve/appeal. Старые предложения сохранены в supplement со статусом SUPERSEDED_BY_CANONICAL_9720AE5 и точной картой различий полей. В binding.read проверены binding_id, binding_state/epoch, три права, guard_capable/assigned и nullable checked_at без custody material.

После этой сверки operation ledger содержит **126 строк**. Три исходных операции приняты по фактической canonical схеме. Из 11 первоначальных supplement-кандидатов девять ожидают принятия S3; с дополнительным transfer acceptance остаётся десять новых typed proposal schemas. Это interests update/read, form versions list, grant read/list, operation list, owner transfer stage/acceptance, correction status и assurance status. Их поля проверены как самостоятельный typed candidate, но аналогичного канонического определения в новом каталоге нет. Шесть внутренних/composed dispositions сохраняются. В каталог добавились support start_review/escalate/link_diagnostic/list_messages/list_assignees/get_availability; им созданы отдельные записи requirement/vector binding. Generic business error enum теперь содержит специфические assurance/handle/Registry/evaluator коды. Прежние три ошибки переведены в проверку точного outcome/state/UI mapping; сам пропуск кодов больше не заявляется.

## Финальный срез операций · 4e43eee

Сверены S3 `4e43eeeabc664fecfcaf3f8424825004a45682a7` (**113 операций**), UX `a7627628738cde41615fd87917bfcdcd4832170e` и candidate `d47a107c2cdbbc1dea4a24b19840c582dba247bd`. Все **12 supplement-контрактов** теперь присутствуют в каноническом каталоге. Для каждой операции прочитаны действительные `$defs/request`, `$defs/result`, `$defs/error` из схем S3. В supplement сохранены inspected canonical types и точные SHA-ссылки; старые proposal schemas являются историей выбора. Текущие authority, tx и error semantics определяются каталогом S3; собственное прежнее обозначение изменённого idempotency payload как VERSION_CONFLICT уступает общей норме IDEMPOTENCY_CONFLICT.

В том числе `CR-11.appeal.review.v1` снова разрешён как самостоятельная каноническая операция IN_REVIEW без изменения санкции. Прежнее временное объединение reviewAppeal с ticket.resolve заменено точным ID. `ticket.resolve` имеет другой допустимый эффект, включая отдельно авторизованный moderation-owner commit plan. `CR-12.owner.transfer.accept.v1` подтверждает адресного получателя и атомарно меняет owner/epoch; binding transfer остаётся отдельным процессом.

OPERATION_GAPS содержит **127 записей**. Строки 11 первоначальных supplement-кандидатов теперь CANONICAL_ADOPTED_4E43EEE. Дополнительное transfer acceptance связано отдельной newly-canonical записью. Отсутствующих внешних операций из исходных 17 больше нет: 11 реализованы в канонической спецификации, шесть имеют описанный internal/composed disposition. В этих шести нельзя требовать отдельного публичного API по одному существованию draft имени. Для claim reissue остаётся внутренняя проверка cooldown/review; для quota — транзакционная часть evaluator; descriptor read относится к доверенному Registry port; issue/approval creation относятся к assurance lifecycle; disable — CR-09.

Открытые записи operation ledger теперь относятся к семантическому many-to-many связыванию первоначальных name candidates, новым каноническим операциям и точным business-outcome/state/UI векторным соответствиям. Наличие schema и разрешимого имени само по себе их не закрывает. Полномочия и owner decision candidate не объявлены принятыми за владельца. Отдельно сохраняется внешний блокер S4 auto-review, сообщённый главным инженером. Поток 5 не создаёт схемы S4 и не объявляет этот процесс завершённым. Field ledger и matrix vectors в этом проходе не редактировались.

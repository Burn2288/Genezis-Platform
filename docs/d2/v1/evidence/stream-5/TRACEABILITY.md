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

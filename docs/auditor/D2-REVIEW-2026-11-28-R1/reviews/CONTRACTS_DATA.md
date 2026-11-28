# Независимая предметная проверка D2: контракты, данные и доставка

Subject: `3564b6bc4273e6098aec05bdac487e7b91ca189b`, `docs/d2/v1/`.
Проверяющий: `/root/d2_contracts_data_audit`. Дата: 2026-11-28 UTC.

Это часть единого независимого аудита. Product runtime, Telegram live и реализация не запускались. Прочитаны канонические §§03/08/09/10, соответствующие фрагменты §§11/12/13/14, каталоги операций/протоколов/событий, физический словарь, переходы и выбранные полные schemas. Отсутствие тестов продукта не является замечанием к документационной стадии. Не утверждаю полное ручное прочтение всех 388 файлов или всех 119 операций.

## Итог

**CHANGES_REQUIRED в проверенной области.** Формальная детализация существенно выросла, однако несколько обязательных путей не замыкаются между нормативным поведением, API, автоматами и физическими записями. Успех JSON Schema conformance не доказывает эту замкнутость.

Ниже четыре основных P1-пакета и один дополнительный auth-пакет, который целесообразно объединить с находками security-аудита. Это документарные дефекты, не утверждение о реализованных уязвимостях.

## CD-01 · P1 · Обязательные privacy ACK не представимы в текущих типах

**Точные основания**

- `09_DATA.md:943–958`: DDL `privacy_store_ack` разрешает subsystem `RESTORE`; нормативный текст требует RESTORE checkpoints перед возобновлением backup-derived чтений/работ.
- `schemas/privacy_store_ack.entity.schema.json#/properties/subsystem` (строки 44–50) и `schemas/privacy_watermark.entity.schema.json#/properties/required_consumers/items/properties/subsystem` разрешают только SOURCE, PROJECTION, JOBS, CACHE. RESTORE отклоняется в обеих схемах.
- `10_DELIVERY_STATES.md:133–140`: scope ACK — tenant либо protected global-owner scope, требуется точный watermark/target/manifest quorum.
- `privacy_watermark.entity.schema.json#/properties/tenant_id` разрешает NULL; глобальные Profile/Handle не имеют tenant-owner в физических таблицах. Но `privacy_store_ack.entity.schema.json#/properties/tenant_id` (25–29) и DDL требуют ненулевую строку.
- `INTERNAL_PROTOCOLS.json`: protocol `IP-privacy-store-ack.write.v1`, `writes[field=tenant_id].assignment` = `resolved watermark tenant` (2932). Альтернативное отображение global-owner scope в sentinel/partition не определено.

**Контрпримеры**

1. После restore нужно запечатать обязательного RESTORE consumer. Ни manifest member, ни его ACK не проходят каноническую схему, хотя §09 требует такой checkpoint.
2. Для допустимого watermark с `tenant_id=null` его точный ACK должен повторить тот же scope. NULL запрещён, а произвольный tenant нарушает exact-scope условие. Нельзя завершить этот документированный global-owner путь без нового проектного решения.

Оба результата проверены локальным `Draft202012Validator` по точным property schemas: watermark null — true; ACK null — false; RESTORE manifest/ACK — false. Это проверка документов, не выполнение privacy worker.

**Исправление и приёмка**

Единый тип Scope для tenant/global owner и его SQL uniqueness/FK/authority правила; единый перечень subsystem; одинаковая семантика в seal, ACK admission, completion event, restore и read gate. Если RESTORE должен быть отдельным барьером вместо member — это явно описывается и DDL/текст/схемы приводятся к одному варианту. Добавить полностью типизированные traces tenant purge, global profile delete и store-generation restore, включая чужой scope/старый ACK/недостающего consumer. Сохранить fail-closed и независимость operational UID.

## CD-02 · P1 · Durable протоколы требуют записей, не связанных с физической моделью

**Основания**

- `10_DELIVERY_STATES.md:29,120` требует durable marker `(consumer_id,event_id)` в той же транзакции с доменным эффектом; §11 ingress и `STATE_TRANSITIONS.csv` ST-081 повторяют это. `09_DATA.md:690` включает applied marker в TX-10.
- `13_RULESPEC.md:74–87` задаёт Evaluation unique `(tenant,rule,ruleVersion,eventId,mode)`, CausalRootLedger с maxUnits/reservedUnits/maxEvents/reservedEvents/expiresAt и Plan с evaluation identity; §10:37,88 требует evaluation lease, reservation ID, transaction commit marker и plan/outbox references для recovery.
- Физический `causal_root` содержит лишь id/version/timestamps/tenant/provenance/depth_limit/intent_limit/intents_reserved/state; `rule_evaluation` — root/rule-version/parent/depth/cost_units/plan/state. Нет физического eventId/mode dedup key, reservation identity/status/amount/lease и consumer application mapping. `INTERNAL_PROTOCOLS.json` для causal-root обещает dedup `(root,evaluation_id)`, но не задаёт его durable хранение/ключ; inbox-протокол также не вводит consumer marker.
- В `DATA_DICTIONARY.csv` нет отдельной сущности consumer application/reservation, а existing generic idempotency/event/JSON records не имеют нормативного mapping, который реализует эти конкретные записи. Авторитетный inventory в §09 прямо объявлен исчерпывающим.

**Контрпримеры**

1. Один event обслуживают read-model и runner. Первый consumer committed, процесс падает до второго. Единственная inbox.state=APPLIED не выражает, кто именно уже применил событие; per-consumer запись/ключ не заданы.
2. По §10 предварительно зарезервирован максимум N для evaluation, затем crash до plan commit. После перезапуска сумма `intents_reserved` не содержит владельца/величину reservation и её commit status; предусмотренный алгоритм освобождения «ровно один раз по evaluation ID» не может быть восстановлен из явно описанных записей.
3. §13 предлагает вычисление до единого quota/plan commit, а §10 описывает отдельную reservation/lease recovery. Если выбран первый вариант, необходимо снять конфликт и определить, где/как учитываются STOPPED/NO_MATCH и shared computational budget. Простое имя `intents_reserved` этот выбор не делает.

**Исправление и приёмка**

Закрыть физическое отображение consumer markers, evaluation dedup, root cost/action budgets и reservation/plan/lease/commit evidence. Допустимо использовать существующие таблицы, но нужны точные keys, fields, uniqueness, writers, atomic set, version/CAS, GC и restore. Нельзя заполнять пробел произвольным JSON без закрытой схемы. Нужны документальные traces duplicate after partial fan-out, simultaneous root reservations, crash before/after commit, orphan reconciliation, late replay after root GC. Каждый шаг должен ссылаться на конкретную сохранённую запись, а не на неназванный marker.

## CD-03 · P1 · Настройка стартовых пространств имеет вход API, но не замкнутый путь хранения

**Основания**

- `01_MANIFEST.md:53`, U-09 — owner задаёт стартовый набор пространств.
- `schemas/CR-01.resource.update.v1.schema.json:28–49`: обязательные `entry_mode` и `initial_space_ids` (до 100 opaque IDs).
- В `COMMAND_CATALOG.json` эта операция имеет transaction `Resource CAS + policy version + audit + idempotency` и защищённую публикацию конфигурации.
- Физический resource не имеет имени, entry mode или набора стартовых пространств. mode представлен в entry_policy, но `initial_space_ids` и его объявленного отображения нет в DATA_DICTIONARY/DDL/INTERNAL_PROTOCOLS.
- Schemas Resource/Community/EntryPolicy закрыты; `form_version.schema` также закрыта и содержит только form_version/rules_text/choices, поэтому скрыто положить настройку туда нельзя.
- `IP-entry-policy.write.v1` (`INTERNAL_PROTOCOLS.json:2786–2885`) допускает caller только internal.community.configure; coordinator описывает project.create/binding.stage и защищённую form/rules публикацию, без явного связывания с resource.update.

**Контрпример**

Owner сохраняет валидный `initial_space_ids=[space_A,space_B]`, получает успешную новую версию. После рестарта система принимает следующего участника. Документы не определяют, из какой authoritative revision считать этот набор и как выдать/не выдать начальные grants; нет и точного read-back контракта этой сохранённой настройки. Выполнить U-09 исключительно по документам нельзя без нового storage/transaction решения.

**Исправление и приёмка**

Задать versioned owner policy с ресурсами, eligibility/visibility/tenant проверкой, mapping из resource.update, чтением, начальным grant generation и политикой изменения для уже начатого onboarding. Проверить save → read → restart → новый участник; изменение default набора не должно молча менять ранее выданные права. Отдельно замкнуть entry-mode publish на канонический internal writer.

## CD-04 · P1 · Миграция старых участников отсутствует в физической модели и закрытом автомате

**Основания**

- `FEATURE_CATALOG.csv`: `FC-ENTRY-MIGRATION`, scope/normative ACCEPTED; `06_ONBOARDING.md:95–103` описывает cohort, известный охват, льготу/исключения и управляемую миграцию.
- `08_CONTRACTS.md:101–104` и четыре CR-06.migration.* schemas формализуют plan/start/pause/resume; принимают/возвращают migration_id, version, lifecycle state.
- В 630 physical fields нет migration aggregate/cohort/progress record и нет явного mapping в другую сущность. В 36 internal protocols нет migration writer; во всех 97 STATE_TRANSITIONS нет ни одной migration operation или machine.
- `10_DELIVERY_STATES.md:5` запрещает неперечисленные переходы; `:96` одновременно требует PLANNED/RUNNING/PAUSED/RUNNING. Каноническая `CR-06.migration.plan` result schema `#/$defs/result/properties/result/properties/state` (87–89) требует DRAFT. Исторический CONT_SEM_08_POSTSTATE_MAP также содержит PLANNED, но основной актуальный §10 не помечает это как заменённый вариант.

**Контрпример**

После успешного plan вернулись migration_id/version=1/state=DRAFT. start требует CAS существующего aggregate, но не определены запись/ключ, её cohort snapshot и допустимый исходный state. Реализация по §10 должна отклонить неперечисленный переход; реализация по каталогу должна запустить bounded jobs. Возобновление после рестарта и запрет повторной санкции не имеют durable основы.

**Исправление и приёмка**

Полный migration aggregate и snapshot membership/cohort, schema/DDL/retention, канонический автомат с разрешёнными переходами, progress/cursor и per-subject jobs/Operations, read model, отмена/пауза и replay. Выбрать один DRAFT/PLANNED термин. Traces plan → start → partial progress → pause → restart → resume и concurrent pause/dispatch; отправленные эффекты остаются независимыми UNKNOWN/confirmed Operations. Проверить отсутствие массовой санкции для UNKNOWN coverage.

## CD-05 · P2 / объединить с auth lifecycle · Local-only consumption proof не имеет явного stored binding

`10_DELIVERY_STATES.md:80` требует BOUND с `bound_mutation_id` либо `bound_operation_id`; локальная мутация не требует external Operation. `13_RULESPEC.md:45` прямо говорит, что publication не имеет external effect/operation ID. CR-09.rule.publish result действительно не имеет operation_id.

Однако StepUpProof entity/DDL содержит только operation_id. В schema `additionalProperties=false`, и `allOf` (210–229) требует BOUND → nonnull operation_id; bound_mutation_id отсутствует. Не объявлено, что operation_id может быть local intent ID, и не описан lifecycle локальной Operation без outbox. `09_DATA.md` связывает operation_id именно с Operation, с UNIQUE proof_one_operation.

Это не доказанный обход авторизации: возможная безопасная реализация существует. Но инженеру нужно самостоятельно выбрать новый binding model, что противоречит цели полного манифеста. Требуется дискриминированный binding LOCAL_MUTATION/EXTERNAL_OPERATION либо единая явно описанная Mutation/Operation модель с точными ссылками и replay. Документальные случаи: local publish consumes once, same-key replay, second key denied, no spurious Telegram effect. Можно включить в общий auth-state/storage corrective package.

## Дополнительное подтверждение для общей state-находки root

BotBinding `11_TELEGRAM_REGISTRY.md` допускает progression REVOKED/SUSPENDED, в то время как ST-006 и disconnect result требуют DISABLED. Binding transfer возвращает STAGED, но его action не имеет строки STATE_TRANSITIONS при blanket deny неперечисленных переходов. Не отдельный finding здесь: root объединит с auth/enrollment/migration vocabulary.

## Положительные результаты и ограничения

- Основной field dictionary совпадает с DDL по составу 630 полей при учёте ALTER и compact-column syntax. Проверка не подтверждает исполнение SQL migration или все constraints.
- Correct separation local admission / possible send / observation, no blind retry on UNKNOWN, fencing limit, reauthorization on replay и immutable historical receipt сформулированы содержательно.
- Exact ACK revision/store generation/manifest keys стали существенно конкретнее; проблема CD-01 — границы представимости, а не отсутствие самого инварианта.
- Локальная машина не подменяет внешний факт; ancestor R1 PASS не присвоен D2; runtime/live честно NOT_RUN.
- Точные поля request/result/error и ссылки 119 operations дают прочную основу, но перечисление операций и refs не закрывает пропущенные физические lifecycle пути.

Локальные контрпроверки: `d2_contracts_focused_checks.py`, результаты `d2-contracts-focused-results.json`. Там сохранены точные schema observations и перечни fields; это audit tooling, не продуктовая реализация.

## Предложение по шкале полноты

При прежней строгой дискретной шкале: DOC-03=0.50 (существенная формализация, но отсутствуют обязательные физические records/mappings), DOC-04=0.75 (большой typed candidate, без финальной semantic приёмки), DOC-05=0.50 (пропущенная Migration и конфликтующие vocabulary), DOC-06=0.50 (ясные инварианты, незамкнутые durable recovery records/ACK domains). Это оценка достаточности спецификации, не доля труда. Root может объединить её с остальными областями; финальное 1.00 сейчас не обосновано.

Новое делегирование позволяет инженеру принять рекомендуемые параметры в согласованных границах и обновить decision register, но не заполняет отсутствующие контракты задним числом. Новый общий запрос владельцу по каждому PROPOSED не нужен. Разработка по-прежнему ждёт отдельной команды.

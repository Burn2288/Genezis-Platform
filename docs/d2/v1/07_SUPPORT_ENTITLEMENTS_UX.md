# Поддержка, тарифные возможности и локализация

D2 · UX-контракты Stream 2 · кандидат на интеграцию. Покрытие D2-S2-05, D2-S2-06, D2-16, D2-18, X-10 и X-12 в части этих экранов. Нормы O-03/O-04, O-05.TICKETS, O-05.DIAGNOSTICS, O-05.FREEMIUM, AUTH-01, REG-01 остаются действующими. D1 подтвердил обязательность базовых обращений и freemium, раздельные права на диагностику и дневной порядок поддержки. Значения тарифов, ограничения и сроки ниже имеют статус PROPOSED. Типы, ID и коды ниже описывают требования к UX-проекциям и проектную привязку к Core. Stream 3 владеет формальными схемами и транспортом, Stream 4 — capability/assurance и ревизией ограничений, Stream 1 — нормативным статусом и решениями. [Требования D2](../../auditor/D2-CONTRACT-MANIFEST-2026-11-28/CHIEF_ENGINEER_PROMPT.txt) · [Принятый D1, Core](../../d1/v2/08_CORE_AND_API_CONTRACTS.md) · [Данные и апелляции](../../d1/v2/11_DATA_PRIVACY_AND_ABUSE.md)

## Обращения и апелляции

### Экраны и навигация

| Экран и аудитория | Вход, поля и действие | Состояния и возврат |
| --- | --- | --- |
| UX-TICKET-LIST · заявитель или участник | Community Home → «Поддержка». Собственные обращения в выбранном сообществе, видимый номер, категория, состояние, время последнего обновления, «Создать обращение». Фильтр «Все / открытые / завершённые»; загрузка продолжения по курсору. | Загрузка; «Обращений пока нет»; «Не удалось обновить» с повтором. Из карточки — назад в список с тем же фильтром. При смене audience или выходе очищаются результаты и курсор. |
| UX-TICKET-NEW · субъект с допустимым обращением | Категория `HELP`, `COMPLAINT` либо `APPEAL`. Описание, целевой ресурс из проверенного маршрута, при апелляции — собственная видимая мера. Пользователь может открыть форму из уведомления о мере, экрана ограничения или поддержки. Дополнительные вложения и свободные ссылки на диагностические объекты требуют отдельного решения о необходимости и доступе. | «Отправляем» → номер и открытая карточка. При подтверждённом отказе поле ошибки связано с вводом, черновик остаётся в текущей сессии. При потерянном ответе — «Проверяем, зарегистрировано ли обращение» и повтор того же намерения. Если уже есть открытая апелляция на ту же меру и пользователь её видит, предлагается открыть её и дополнить. |
| UX-TICKET-STATUS · автор | Состояние, категория, отправленные и видимые ответы, пользовательская причина решения, отметка о времени последнего обновления. «Ответить» и «Открыть снова» видны по `allowedActions`. Для апелляции — решение и отдельный блок внешнего исполнения. | Список сообщений загружается независимо. Закрытое обращение доступно на чтение по действующей политике хранения. Скрытый, удалённый и чужой ID дают одинаковую страницу «Обращение недоступно». Утрата допуска к чату сама по себе не закрывает разрешённый путь помощи. |
| UX-TICKET-QUEUE · Community Owner, Admin, Moderator с правом на конкретную очередь | «Поддержка команды» → допустимые очереди → карточка. Фильтры по состоянию, типу и назначению. Видимы ссылки на обращения, их возраст и назначение в пределах scope. Назначение — выбор допустимого сотрудника из полученной сервером страницы кандидатов. | «Нет доступных обращений», «Очередь обновляется», конфликт назначения с безопасным обновлением карточки. При отзыве права данные и карточка исчезают, переход ведёт на разрешённый экран. |
| UX-TICKET-REVIEW · назначенный сотрудник либо scoped supervisor | Принимает в работу, пишет внешне видимый ответ, назначает или эскалирует по праву, фиксирует решение, закрывает или открывает снова. У апелляции показаны конкретная мера, видимая причина, последний подтверждённый статус, допустимые варианты решения. Опциональный указатель на EVIDENCE разрешается отдельным чтением. | При конфликте версии показывается новое состояние и предлагается осознанно применить изменения заново. Черновик ответа не исчезает при сетевом сбое. Пересмотр меры может требовать step-up; после возврата заново читаются версия меры, обращения и scope. |
| UX-OP-TICKET-CASE · Platform Operator | Отдельный эксплуатационный контур → разрешённый кейс → запрос доступа: цель, case selector и требуемая проекция. Экран усиленной проверки и, где требуется, одобрения. После выдачи — таймер и ограниченное представление именно этого кейса. | При отсутствии MFA, подходящего JIT, обязательного audit, при истечении или отзыве — безопасный отказ и очистка проекции. Операторская роль не открывает список tenant-ticket, ответы, доказательства или персональные данные. |
| UX-SUPPORT-HOURS · субъект с путём поддержки | В списке и после отправки отображается версия расписания, зона времени и ближайшее подтверждённое дневное окно. При недоступных сведениях — «Часы поддержки уточняются». | Вне окна обращение принимается при доступном Core. Время ближайшего окна не является обещанием времени ответа. При отсутствии канала уведомления статус доступен при возврате в Mini App. [A-35 и A-39](../../d1/v2/14_ROADMAP_AND_ACCEPTANCE.md) |

### Контракты действий и чтений

Поля в таблице обязательны, кроме обозначенных `?`. Общий конверт, формат непрозрачных ID, `Version`, `Instant`, `Cursor`, идемпотентность и transport status определяются реестром Core. Для UX `Version` — монотонная ревизия в данном агрегате, `Instant` — серверный RFC 3339 timestamp с зоной. Поля текста — Unicode plain text, без исполнения HTML/Markdown, после проверки на непустое значение, с сохранением разрешённых переводов строк. Кандидат ограничений: текст обращения/ответа 1–4 000 Unicode code points, краткая пользовательская причина 1–500, выборка по умолчанию 20, максимум 100 элементов. Дефолты и normalize переносит Stream 3 в единый словарь. Непрозрачный cursor привязан к scope, фильтрам и устойчивой сортировке; после истечения или смены фильтра читается первая страница. `?` означает отсутствие поля, `null` допустим только при явно заданной операции очистки.

| Child ID v1 (PROPOSED) | Вход/предусловие | Роль, результат и ожидаемая ошибка |
| --- | --- | --- |
| Operation | Canonical request input | Result fields and semantics |
|---|---|---|
| CR-11.ticket.create.v1 | {"type":"object","properties":{"community_id":{"type":"string","minLength":1,"maxLength":128},"kind":{"type":"string","enum":["HELP","COMPLAINT","APPEAL"]},"body":{"type":"string","minLength":1,"maxLength":4000},"restriction_id":{"type":"string","minLength":1,"maxLength":128},"topic_resource_id":{"type":"string","minLength":1,"maxLength":128}},"required":["community_id","kind","body"],"additionalProperties":false,"allOf":[{"if":{"properties":{"kind":{"const":"APPEAL"}}},"then":{"required":["restriction_id"]},"else":{"not":{"required":["restriction_id"]}}}]} | Create OPEN plus initial protected message atomically. APPEAL requires restriction_id for own visible measure, HELP/COMPLAINT forbid restriction_id. At most one active own appeal per restriction episode, return existing permitted reference. No extra ticket fields copied to audit. |
| CR-11.ticket.assign.v1 | {"type":"object","properties":{"ticket_id":{"type":"string","minLength":1,"maxLength":128},"assignee_id":{"type":"string","minLength":1,"maxLength":128},"reason_code":{"type":"string","minLength":1,"maxLength":128}},"required":["ticket_id","assignee_id","reason_code"],"additionalProperties":false} | Assignment requires assignee within tenant. Applicant replies only own ticket. Closing appeal never silently lifts sanction; separate authorized command required. |
| CR-11.ticket.reply.v1 | {"type":"object","properties":{"ticket_id":{"type":"string","minLength":1,"maxLength":128},"body":{"type":"string","minLength":1,"maxLength":4000}},"required":["ticket_id","body"],"additionalProperties":false} | Assignment requires assignee within tenant. Applicant replies only own ticket. Closing appeal never silently lifts sanction; separate authorized command required. |
| CR-11.ticket.close.v1 | {"type":"object","properties":{"ticket_id":{"type":"string","minLength":1,"maxLength":128}},"required":["ticket_id"],"additionalProperties":false} | Close resolved ticket with visible outcome. Telegram notification delivery does not gate local closure; CLOSED retains read rights per retention. |
| CR-11.ticket.reopen.v1 | {"type":"object","properties":{"ticket_id":{"type":"string","minLength":1,"maxLength":128},"body":{"type":"string","minLength":1,"maxLength":4000}},"required":["ticket_id","body"],"additionalProperties":false} | Reopen by author or scoped supervisor with message; preserve prior outcome, never restores or withdraws sanction automatically. |
| CR-11.ticket.read.v1 | {"type":"object","properties":{"ticket_id":{"type":"string","minLength":1,"maxLength":128}},"required":["ticket_id"],"additionalProperties":false} | Own or assigned scoped queue; redacted diagnostics require independent diagnostic right. |
| CR-11.ticket.list.v1 | {"type":"object","properties":{"view":{"type":"string","enum":["OWN","QUEUE"]},"community_id":{"type":"string","minLength":1,"maxLength":128},"state_filter":{"type":"string","enum":["OPEN","ASSIGNED","IN_REVIEW","RESOLVED","CLOSED"]},"kind":{"type":"string","enum":["HELP","COMPLAINT","APPEAL"]},"assignee_id":{"type":"string","minLength":1,"maxLength":128},"page":{"$ref":"common.schema.json#/$defs/Page"}},"required":["view","community_id"],"additionalProperties":false} | Own or assigned scoped queue; redacted diagnostics require independent diagnostic right. |
| CR-11.ticket.start_review.v1 | {"type":"object","properties":{"ticket_id":{"type":"string","minLength":1,"maxLength":128}},"required":["ticket_id"],"additionalProperties":false} | Only assignee with current reviewer right or scoped supervisor. Same actor cannot gain broader moderation authority from review status. |
| CR-11.ticket.resolve.v1 | {"type":"object","properties":{"ticket_id":{"type":"string","minLength":1,"maxLength":128},"participant_reason":{"type":"string","minLength":1,"maxLength":500},"outcome":{"type":"string","enum":["ANSWERED","UPHELD","MODIFY","REVOKE"]},"restriction_id":{"type":"string","minLength":1,"maxLength":128},"restriction_version":{"type":"integer","minimum":1},"moderation_intent_id":{"type":"string","minLength":1,"maxLength":128}},"required":["ticket_id","participant_reason","outcome"],"additionalProperties":false,"allOf":[{"if":{"properties":{"outcome":{"enum":["MODIFY","REVOKE"]}}},"then":{"required":["restriction_id","restriction_version","moderation_intent_id"]}}]} | HELP/COMPLAINT requires ANSWERED. APPEAL UPHELD does not mutate restriction; MODIFY/REVOKE require restriction_id/version and server-validated moderation intent, separate capability/proof where applicable. Restriction CAS conflict aborts whole local decision; external effect separately UNKNOWN. Never direct write foreign module. |
| CR-11.ticket.escalate.v1 | {"type":"object","properties":{"ticket_id":{"type":"string","minLength":1,"maxLength":128},"target_queue_id":{"type":"string","minLength":1,"maxLength":128},"reason_code":{"type":"string","minLength":1,"maxLength":128}},"required":["ticket_id","target_queue_id","reason_code"],"additionalProperties":false} | Target queue same tenant and allowed scope; OP case separate minimized record without tenant content or automatic JIT. |
| CR-11.ticket.link_diagnostic.v1 | {"type":"object","properties":{"ticket_id":{"type":"string","minLength":1,"maxLength":128},"operation_id":{"type":"string","minLength":1,"maxLength":128}},"required":["ticket_id","operation_id"],"additionalProperties":false} | Check current diagnostic projection access independently at link and every dereference. Store pointer only; no raw payload copy. |
| CR-11.ticket.list_messages.v1 | {"type":"object","properties":{"ticket_id":{"type":"string","minLength":1,"maxLength":128},"page":{"$ref":"common.schema.json#/$defs/Page"}},"required":["ticket_id"],"additionalProperties":false} | Stable keyset by message sequence; server visibility filter hides staff identities per policy. |
| CR-11.ticket.list_assignees.v1 | {"type":"object","properties":{"ticket_id":{"type":"string","minLength":1,"maxLength":128},"page":{"$ref":"common.schema.json#/$defs/Page"}},"required":["ticket_id"],"additionalProperties":false} | Candidate must have current queue rights. Assignment rechecks eligibility at commit. |
| CR-11.ticket.get_availability.v1 | {"type":"object","properties":{"community_id":{"type":"string","minLength":1,"maxLength":128}},"required":["community_id"],"additionalProperties":false} | Unknown schedule returns UNAVAILABLE and null next window. Daytime only, next window never promises answer deadline. |


`allowedActions[]` — подсказки из разрешённой проекции с известной версией. Сервер заново выводит actor, tenant, community, resource и audience из проверенной сессии, маршрута и записи. Capability-шаблон соотносится с канонической матрицей по смыслу, без доверия клиентскому полю роли. OP reading идёт через отдельный порт JIT и audit и возвращает минимальную проекцию. Сотрудник сообщества видит обращение, назначение и доказательства только в назначенном scope. Неавторизованное чтение по произвольному ID не раскрывает наличие объекта. `FORBIDDEN` допустим для отказа в действии над уже видимым объектом. Классы `TEMPORARILY_UNAVAILABLE`, `VERSION_CONFLICT`, `INVALID_STATE`, `NOT_FOUND`, `FORBIDDEN`, `IDEMPOTENCY_CONFLICT` являются входами в общий реестр ошибок.

### Транзакции, повторы и внешняя неопределённость

- Для каждой мутации атомарно записываются CAS ревизии, данные обращения или сообщения, минимальный audit, исход идемпотентности и внутренний факт/outbox для разрешённых проекций. При создании уникальный ключ workflow кандидата на апелляцию проверяется в той же транзакции. Если audit обязателен и недоступен, запись и внешний эффект не создаются.
- Событийные проекции от владельца Support: `TicketCreated`, `TicketAssigned`, `TicketReplyAdded`, `TicketReviewStarted`, `TicketReviewed`, `TicketClosed`, `TicketReopened`, `TicketEscalated`, `TicketEvidenceLinked` (имена новых отдельных событий PROPOSED). Core event metadata сохраняет версию агрегата и корреляцию. Проекции читают в порядке версии и дедуплицируют. В общем audit/event нет тел сообщений, свободного пользовательского текста, сырого диагностического evidence, секретов и OP credentials. Protected ticket storage обрабатывается по собственному lifecycle и политике retention Q-13.
- Ключ повтора scoped к проверенным actor, tenant, audience и action revision. Материал сравнения включает цель и смысловой payload, включая исходную ожидаемую версию. Тот же ключ/тело возвращает результат только после свежей проверки доступа и без повторной записи. Тот же ключ с изменившимся payload → `IDEMPOTENCY_CONFLICT`. Сохраняется срок из канонического Core policy и документа о retention. После потери ответа UI сначала читает статус/карточку и повторяет тот же ключ. После явно истёкшего окна запрашивает сверку перед новым намерением.
- Решение по апелляции и команда модерации имеют раздельные scopes и владельцев. Для MODIFY/REVOKE candidate предполагает один локальный согласованный commit для решения, намерения модерации и его durable связки, без прямой записи в таблицу чужого модуля. Если канонический Core использует асинхронную saga, карточка обязана показывать принятое решение и отдельное состояние обработки намерения, а согласование версий и повторы фиксируются в формальном контракте. Решение само по себе не меняет Telegram и не снимает другие меры. Worker проверяет актуальность права и proof по каноническому contract перед внешней отправкой. При возможном прежнем эффекте или потере подтверждения ждёт сверки `UNKNOWN`.
- Сбой до commit возвращает исходный статус на read path. После commit потерянный ответ восстанавливается повтором либо карточкой. При отсутствии авторитетного read path экран показывает временную недоступность; пользовательский текст остаётся черновиком в текущей сессии при сохранённом scope. Смена аккаунта/audience, выход, отзыв и завершение auth-сессии очищают локальный черновик и чувствительные проекции. При restart/restore тикеты, указатели и OP grants подчиняются watermark/restore gates Core. JIT, отзыв и недействительные ссылки нельзя восстановить из исторической проекции.

### X-10 · Пример

Синтетические ссылки `tA`, `c7`, `m41`, `case9`, `r14`, `o52` обозначают локальные ссылки fixture, их wire-формат устанавливает Core. Пользователь с действующей сессией `tA/c7` открывает собственную меру `r14@3` на экране ограничения. `CR-11.ticket.create.v1` получает `communityRef=c7, kind=APPEAL, body="Проверьте меру", restrictionRef=r14`, отдельный ключ повтора. Результат `m41@1 OPEN`. Сотрудник уполномоченной очереди назначает допустимого reviewer на `m41@1` → `@2 ASSIGNED`. Reviewer начинает разбор `@2 → @3 IN_REVIEW`; старый экран при следующей мутации с `expectedVersion=2` получает `VERSION_CONFLICT`. Ответ создаёт сообщение и `@4`. Отдельный reviewer с требуемым правом и assurance решает `@4` на `r14@3` → `@5 RESOLVED`, намерение изменения меры и `o52`, если внешнее изменение необходимо. Close после видимого итога → `@6 CLOSED`. Если `o52` находится в `UNKNOWN`, автор видит решение и «Уточняем, применено ли изменение в Telegram»; самостоятельная действующая мера остаётся в силе. При `case9` с OP JIT отдельный оператор видит только разрешённую redacted проекцию. Отсутствие MFA либо audit, попытка прочитать чужую проекцию, истечение или отзыв `case9` приводят к отказу и отсутствию раскрытия. Закрытие/отзыв case инвалидирует дальнейшие JIT-чтения согласно ownership policy.

Отрицательные векторы — APPEAL без обязательной ссылки получает ошибку формы; APPEAL с невидимой мерой и случайным ID одинаково отклоняется; повтор `CR-11.ticket.assign.v1` с другим адресатом при прежнем ключе не меняет назначение; отзыв reviewer между показом карточки и нажатием запрещает запись; OP не получает ответ при отсутствии audit. Смысловые векторы D2 имеют статус NOT_RUN.

## Freemium, entitlement и quota

O-05 сохраняет базовый доступ, защиту и tickets при любой конфигурации. Scope, capabilities, активная ревизия, assurance и текущие ограничения проверяются отдельно от тарифного условия. Предлагается серверная политика `BASE` с обязательными функциями и синтетический вариант `EXPANDED` для ограниченного расширения. Метки не задают продаваемый тариф или цену. Платёжная интеграция, checkout, способ коммерческого подключения и production-числа требуют самостоятельного решения владельца. Технические пределы вычисления, anti-abuse и бюджета RuleSpec остаются отдельными ограничениями при любом плане. [O-05 и A-53](../../d1/v2/14_ROADMAP_AND_ACCEPTANCE.md)

| Экран | Аудитория, поля и действие | Состояния и переход |
| --- | --- | --- |
| UX-PLAN-LIMITS | Владелец/делегат с плановым scope → «Возможности и лимиты». Текущая конфигурация, время действия, включённые возможности, использовано/лимит/зарезервировано, единица измерения и время замера. Список объектов с превышением доступен только в пределах права на сами объекты. | Загрузка; базовый план; активное расширение; «Лимит достигнут»; «Часть настроек приостановлена»; «Данные о лимитах временно недоступны». Назад — к исходному действию. Участник видит необходимые причины и допустимый следующий путь, без тарифных или пользовательских данных tenant. |
| UX-PLAN-BLOCK | В редакторе правил или другом ограниченном действии UI получает из Core безопасный код отказа и актуальную возможность продолжения. | `ENTITLEMENT_REQUIRED` → доступные базовые действия и разрешённый переход в план; `QUOTA_EXCEEDED` → уменьшить использование, подождать окончания окна только если оно подтверждено, или обратиться к владельцу; `VERSION_CONFLICT` → обновить и показать изменившиеся условия. При недоступной авторитетной квоте расширяющая мутация приостановлена, существующие разрешённые данные остаются доступны по проверкам Core. |
| UX-PLAN-TRANSITION | Владелец/допущенный оператор видит ожидаемые последствия смены, вступление в силу, затронутые конфигурации, условия возобновления и версию. Смена плана — доверенное административное действие либо тестовая fixture, с ролью и assurance, разрешёнными канонической политикой. | До commit информационный preview. После — новая версия и список разрешённых следующих действий. Сохранённые расширенные настройки при понижении защищены от расширяющих изменений. Допустимые чтение, отключение, удаление и уменьшение использования сохраняются. После восстановления права владелец проверяет и явно возобновляет приостановленные конфигурации. |

### Требования к Core-проекциям

Имена следующих действий являются UX-алиасами PROPOSED до назначения семейства в Core. Formally wire types, authority и events входят в единые схемы Stream 3.

| UX-алиас | Клиентский ввод и результат | Ограничение |
| --- | --- | --- |
| ReadPlanEntitlements | Селектор текущего trusted tenant, опционально `featureKeys[]` из allowlist. Ответ: `planKey, entitlementVersion, effectiveAt, asOf`; по feature — `availability: ENABLED/DISABLED`, опциональные `quota:{unit, used, reserved, limit, windowEndsAt?}` с целочисленными неотрицательными значениями. Отсутствующий `quota` означает неприменимость счётчика, не отсутствие защитных лимитов. | `PlanEntitlementRead` в активном scope. Используется серверная проекция с меткой свежести. При недоступности авторитетного состояния показывается ограниченная информативность без обещания доступа. |
| PreviewPlanChange | `targetPlanKey, expectedEntitlementVersion`. Результат: версия политики, время предполагаемого вступления в силу, допустимые диапазоны изменений, counts и разрешённые к показу ссылки на затронутые объекты. | Scoped authority на смену плана. Preview не создаёт reservation, entitlement, оплату или внешний эффект. |
| ChangePlanEntitlements | `targetPlanKey, expectedEntitlementVersion, reasonCode` и ключ мутации. Результат: новая ревизия, effective time и безопасное summary; готовность зависимых проекций отображается отдельно. | Только доверенное действие, разрешённое authority/assurance. Версия устарела — `VERSION_CONFLICT`, неизвестный продуктовый вариант — ошибка поля. Participant и обычный owner без выданного полномочия смены получают безопасный отказ. |
| EvaluatePlanEntitlement | Внутренний scoped вход: action/feature, tenant и resource из Registry, expected entitlement epoch при зависимом повторе, требуемая величина в единицах канонического счётчика. | Результат allow/deny и безопасный код для UI. Проверка тарифа следует за авторизацией и до мутации. Резервация или расход проводятся с фактическим изменением по семантике соответствующего счётчика, без отдельного browser endpoint для освобождения. |

Кандидат для проектирования — `CUSTOM_RULE_SLOTS`, счётчик активных **дополнительных** пользовательских правил в tenant. Дефолтные базовые меры в счётчик не входят. Синтетические значения для X-12: BASE=1, EXPANDED=3. При write quota запрашивается резерв под одну активируемую единицу по текущей версии и выполняется CAS entitlement version, затем в одной авторитетной локальной транзакции фиксируются доменное изменение, использование резерва, результат повтора и audit/outbox. Два параллельных сохранения последнего слота дают один успех и один `QUOTA_EXCEEDED`. Резерв асинхронной работы, если его требует Core, привязан к операции, lease/fencing и журналу фактической обработки. Reconciliation освобождает только подтверждённый неиспользованный резерв, а истечение срока само по себе не доказывает отсутствие внешнего эффекта. `PlanEntitlementsChanged` обозначает доменный факт (имя PROPOSED), не факт оплаты.

При уменьшении лимита кандидатом является приостановка дополнительных активных слотов сверх нового лимита. Сохраняется приоритет настройки по серверному порядку, детерминированному канонической версией области, с предлагаемым разрешением равенства по `activatedAt, ruleRef`. Обновление плановой ревизии вступает в силу раньше чтения запаздывающей проекции, Registry/evaluator сверяют текущий доступ перед обработкой. Неотправленные действия расширения старой эпохи останавливаются. Возможные прежние Telegram-эффекты идут в сверку. Существующие санкции, grants на основной доступ, открытые tickets и их данные не меняются только из-за плана. Источник и время обновления проекции доступны пользователю. При восстановлении большую квоту можно использовать после проверки текущего права и публикации/возобновления через обычный scoped flow.

## Язык, режим и доступность

| Экран / UX-алиас | Вход, право и результат | Ошибки и применение |
| --- | --- | --- |
| UX-PREFERENCES · ReadLocalePreferences | Текущий actor и scope из сессии. Проекция `version, explicitLocale?:ru/en, effectiveLocale:ru/en, localeSource`, `editorMode:SIMPLE/ADVANCED` при доступном редакторе. | Нет пользовательского выбора → используется допустимый язык Telegram-клиента, затем язык сообщества, затем `ru` в синтетическом candidate. Default/fallback согласовать со Stream 1. Неподдерживаемая локаль Telegram проходит fallback. |
| UX-PREFERENCES · UpdateLocalePreferences | `expectedVersion`, tagged intent `SET(ru/en)` или `RESET`; ключ мутации. Действие только для собственных настроек. Результат — новая версия, выбранный и фактически применённый язык. | Устаревшая версия обновляет карточку, неподдерживаемая локаль в явном выборе получает ошибку поля. При недоступной сети подтверждённое значение сохраняется. |
| UX-PREFERENCES · UpdateEditorMode | `expectedVersion, mode:SIMPLE/ADVANCED` и ключ мутации только для пользователя с доступом к редактору. | Возвращает новую версию представления. Переключение сохраняет rule ID, опубликованную ревизию и общий RuleSpec. Если сложное условие не проецируется в SIMPLE, пользователь видит сводку с предложением открыть ADVANCED. Модель и права остаются прежними. |

Применённая локаль выбирает сообщения интерфейса и форматирует время с явно видимой зоной при показе расписания. Код ошибки, ID выбора, версия правила и часовой пояс источника сохраняют смысл при смене языка. Авторский контент, ответы пользователя и текст правила показываются в исходном виде. Если в сообществе есть явные RU/EN варианты описания/правил, отображаются вариант и применённый fallback. Аудит предпочтений содержит actor, scope и новую версию без текста обращений. Предпочтение приходит из единого read model, setup сообщества использует отдельное право на его контент.

| Смысл | RU | EN |
| --- | --- | --- |
| OPEN | Обращение открыто | Ticket open |
| RESOLVED | Решение принято | Decision recorded |
| CLOSED | Обращение закрыто | Ticket closed |
| UNKNOWN исполнения | Уточняем, применено ли изменение | Checking whether the change was applied |
| QUOTA_EXCEEDED | Лимит достигнут | Limit reached |
| Неизвестное расписание | Часы поддержки уточняются | Support hours are being confirmed |
| Запрещённое чтение | Обращение недоступно | Ticket unavailable |

При загрузке и изменении статуса экран объявляет результат через доступный статусный блок. Ошибка связана с полем и попадает в краткое оглавление ошибок, фокус уходит к первому проблемному полю. Текстовые причины доступны независимо от цвета/иконки. Элементы «Назад», «Отменить» и «Повторить» доступны с клавиатуры и на узком экране, критическое подтверждение показывает объект и действие. Проверяются увеличение текста, длинные RU/EN строки и сохранение маршрута/ввода при смене языка. Смена tenant/audience скрывает прежний scoped контент.

### X-12 · Пример

В tenant `tA` синтетический EXPANDED `entitlementVersion=7`, используются три слота. Смена в BASE с `expectedEntitlementVersion=7` и валидным полномочием создаёт версию 8 и приостанавливает два заранее определённых правила. Пользователь читает свою сохранённую конфигурацию или уменьшает использование по scope. Попытка добавить слот возвращает `QUOTA_EXCEEDED` без изменения правила, счётчика или эффекта. Восстановление EXPANDED с версией 8 даёт версию 9. Уполномоченный автор может возобновить выбранную редакцию через тот же серверный flow; автор без права публикации получает отказ при наличии слота. Смена `ru→en` и `SIMPLE→ADVANCED` меняет вид и язык интерфейса. Version RuleSpec, проход preview/execute и действующие санкции остаются прежними, пока отдельное доменное действие их не меняет. Семантические векторы NOT_RUN.

## Приёмка и решения

| Область | FUNCTIONAL_TEST | STANDARD | HIGH_PRODUCTION |
| --- | --- | --- | --- |
| Tickets и апелляции · A-27, A-39, X-10 | Синтетический автор и scoped reviewer проходят создание, назначение, ответ, решение и закрытие. Публично видно разделение решения и смоделированного внешнего исхода. Сделать отрицательную пробу другого tenant. | Пройти lifecycle с версионированной пагинацией, отзывом доступа, переносом очереди, эскалацией и уведомлением/fallback в согласованном дневном окне. Проверить конфликт двух рецензентов, независимую меру и отказ при JIT/MFA/audit-сбое. | В модели нагрузки и отказов обработать конкурентные replies и assign/review, отказ аудита, restore/watermark и отзыв OP-кейса; проверить отсутствие повторного эффекта и утечек в audit/export. |
| Статус поддержки и OP · A-35, A-55, A-60 | Синтетическое расписание и тестовые JIT-gates демонстрируют дату окна, пределы видимости и отказ без MFA/audit. | Согласованный график и операционный канал, реальные утверждённые auth-проверки для допустимой тестовой среды, истечение/отзыв при открытом экране. | Проверить недоступность зависимости и отказ по умолчанию, скрытие устаревших проекций после оповещения и restore. |
| Entitlements и preferences · A-53, X-12 | Синтетический переключатель BASE/EXPANDED и RU/EN, демонстрация расхода/отказа/восстановления с сохранёнными данными и неизменной RuleSpec. | Реальное хранение версии, атомарный последний слот, проверка отзыва после enqueue, ограниченный UI для сохранившихся данных и локализованные состояния. | Конкуренция, lease/fencing, смена версии во время отправки, reconcile/restore, стресс приоритетного сбоя без обхода базовой защиты. |

Открытые вопросы для интегратора.

- Q-13/Q-20 — расписание, ответственный, срок хранения, окно повторного открытия, правила скрытия и коррекции. Кандидат для fixture — условное дневное окно и reopen в течение 7 суток. До пилота требуются конкретные значения, зона времени и проверка указателей аудита после expiry/delete. Организационная и правовая стороны подлежат отдельному подтверждению.
- Принятому минимуму tickets соответствует предложенный workflow без вложений. Scope самостоятельного закрытия, внутренняя заметка, внешние оповещения и разграничение назначения/апелляции требуют согласования. Рекомендация — закрытие командой с видимым итогом, повторное открытие при допустимом новом сообщении и приоритет отдельного проверяющего, если он доступен и это разрешено политикой.
- Q-17/новый freemium choice — согласовать обязательный базовый каталог, разрешённые расширения, лимиты, порядок снижения и роль change-plan с Stream 1 и владельцем. Платежи, цена и провайдер остаются отдельным решением. X-12 использует только синтетические параметры для проверки UX-состояний.
- Stream 3/4 должны согласовать дочерние операции CR-11, точные поля/errors/events, JIT case API/права, атомарную границу Support/Moderation и поведение при части операции, квоты/очередность, locale preference IDs. Без точной схемы примеры являются семантическими векторами; проверки handler, runtime и live Telegram имеют статус NOT_RUN.


## Канонические wire-примеры W3

Источник S3 9720ae525083b09fd1fd00689d11ae1c5ed2f861. Поля таблицы выше и wire-примеры заменяют прежние локальные обозначения walkthrough. Полные result/error схемы закреплены в UX_ACTIONS.csv.

### CR-11.ticket.create.v1

```json
{
  "request_id": "demo_request_id",
  "scope": {
    "tenant_id": "demo_tenant_id"
  },
  "input": {
    "community_id": "demo_community_id",
    "kind": "HELP",
    "body": "demo_body"
  },
  "idempotency_key": "demo_idempotency_key",
  "expected_version": 1
}
```

```json
{
  "request_id": "demo_request_id",
  "result": {
    "ticket_id": "demo_ticket_id",
    "version": 1,
    "state": "OPEN"
  },
  "correlation_id": "demo_correlation_id"
}
```

### CR-11.ticket.assign.v1

```json
{
  "request_id": "demo_request_id",
  "scope": {
    "tenant_id": "demo_tenant_id"
  },
  "input": {
    "ticket_id": "demo_ticket_id",
    "assignee_id": "demo_assignee_id",
    "reason_code": "demo_reason_code"
  },
  "idempotency_key": "demo_idempotency_key",
  "expected_version": 1
}
```

```json
{
  "request_id": "demo_request_id",
  "result": {
    "ticket_id": "demo_ticket_id",
    "version": 1,
    "state": "OPEN"
  },
  "correlation_id": "demo_correlation_id"
}
```

### CR-11.ticket.reply.v1

```json
{
  "request_id": "demo_request_id",
  "scope": {
    "tenant_id": "demo_tenant_id"
  },
  "input": {
    "ticket_id": "demo_ticket_id",
    "body": "demo_body"
  },
  "idempotency_key": "demo_idempotency_key",
  "expected_version": 1
}
```

```json
{
  "request_id": "demo_request_id",
  "result": {
    "ticket_id": "demo_ticket_id",
    "message_id": "demo_message_id",
    "version": 1,
    "state": "OPEN"
  },
  "correlation_id": "demo_correlation_id"
}
```

### CR-11.ticket.close.v1

```json
{
  "request_id": "demo_request_id",
  "scope": {
    "tenant_id": "demo_tenant_id"
  },
  "input": {
    "ticket_id": "demo_ticket_id"
  },
  "idempotency_key": "demo_idempotency_key",
  "expected_version": 1
}
```

```json
{
  "request_id": "demo_request_id",
  "result": {
    "ticket_id": "demo_ticket_id",
    "version": 1,
    "state": "CLOSED"
  },
  "correlation_id": "demo_correlation_id"
}
```

### CR-11.ticket.reopen.v1

```json
{
  "request_id": "demo_request_id",
  "scope": {
    "tenant_id": "demo_tenant_id"
  },
  "input": {
    "ticket_id": "demo_ticket_id",
    "body": "demo_body"
  },
  "idempotency_key": "demo_idempotency_key",
  "expected_version": 1
}
```

```json
{
  "request_id": "demo_request_id",
  "result": {
    "ticket_id": "demo_ticket_id",
    "version": 1,
    "state": "OPEN"
  },
  "correlation_id": "demo_correlation_id"
}
```

### CR-11.ticket.read.v1

```json
{
  "request_id": "demo_request_id",
  "scope": {
    "tenant_id": "demo_tenant_id"
  },
  "input": {
    "ticket_id": "demo_ticket_id"
  }
}
```

```json
{
  "request_id": "demo_request_id",
  "result": {
    "ticket_id": "demo_ticket_id",
    "display_ref": "demo_display_ref",
    "version": 1,
    "kind": "HELP",
    "state": "OPEN",
    "created_at": "2026-11-28T00:00:00Z",
    "updated_at": "2026-11-28T00:00:00Z",
    "allowed_actions": [],
    "participant_outcome": null,
    "operation_id": null
  },
  "correlation_id": "demo_correlation_id"
}
```

### CR-11.ticket.list.v1

```json
{
  "request_id": "demo_request_id",
  "scope": {
    "tenant_id": "demo_tenant_id"
  },
  "input": {
    "view": "OWN",
    "community_id": "demo_community_id"
  }
}
```

```json
{
  "request_id": "demo_request_id",
  "result": {
    "items": [],
    "next_cursor": null
  },
  "correlation_id": "demo_correlation_id"
}
```

### CR-11.ticket.start_review.v1

```json
{
  "request_id": "demo_request_id",
  "scope": {
    "tenant_id": "demo_tenant_id"
  },
  "input": {
    "ticket_id": "demo_ticket_id"
  },
  "idempotency_key": "demo_idempotency_key",
  "expected_version": 1
}
```

```json
{
  "request_id": "demo_request_id",
  "result": {
    "ticket_id": "demo_ticket_id",
    "version": 1,
    "state": "IN_REVIEW"
  },
  "correlation_id": "demo_correlation_id"
}
```

### CR-11.ticket.resolve.v1

```json
{
  "request_id": "demo_request_id",
  "scope": {
    "tenant_id": "demo_tenant_id"
  },
  "input": {
    "ticket_id": "demo_ticket_id",
    "participant_reason": "demo_participant_reason",
    "outcome": "ANSWERED"
  },
  "idempotency_key": "demo_idempotency_key",
  "expected_version": 1
}
```

```json
{
  "request_id": "demo_request_id",
  "result": {
    "ticket_id": "demo_ticket_id",
    "version": 1,
    "state": "RESOLVED",
    "operation_id": null
  },
  "correlation_id": "demo_correlation_id"
}
```

### CR-11.ticket.escalate.v1

```json
{
  "request_id": "demo_request_id",
  "scope": {
    "tenant_id": "demo_tenant_id"
  },
  "input": {
    "ticket_id": "demo_ticket_id",
    "target_queue_id": "demo_target_queue_id",
    "reason_code": "demo_reason_code"
  },
  "idempotency_key": "demo_idempotency_key",
  "expected_version": 1
}
```

```json
{
  "request_id": "demo_request_id",
  "result": {
    "ticket_id": "demo_ticket_id",
    "version": 1,
    "state": "OPEN"
  },
  "correlation_id": "demo_correlation_id"
}
```

### CR-11.ticket.link_diagnostic.v1

```json
{
  "request_id": "demo_request_id",
  "scope": {
    "tenant_id": "demo_tenant_id"
  },
  "input": {
    "ticket_id": "demo_ticket_id",
    "operation_id": "demo_operation_id"
  },
  "idempotency_key": "demo_idempotency_key",
  "expected_version": 1
}
```

```json
{
  "request_id": "demo_request_id",
  "result": {
    "ticket_id": "demo_ticket_id",
    "version": 1,
    "link_id": "demo_link_id"
  },
  "correlation_id": "demo_correlation_id"
}
```

### CR-11.ticket.list_messages.v1

```json
{
  "request_id": "demo_request_id",
  "scope": {
    "tenant_id": "demo_tenant_id"
  },
  "input": {
    "ticket_id": "demo_ticket_id"
  }
}
```

```json
{
  "request_id": "demo_request_id",
  "result": {
    "items": [],
    "next_cursor": null
  },
  "correlation_id": "demo_correlation_id"
}
```

### CR-11.ticket.list_assignees.v1

```json
{
  "request_id": "demo_request_id",
  "scope": {
    "tenant_id": "demo_tenant_id"
  },
  "input": {
    "ticket_id": "demo_ticket_id"
  }
}
```

```json
{
  "request_id": "demo_request_id",
  "result": {
    "items": [],
    "next_cursor": null
  },
  "correlation_id": "demo_correlation_id"
}
```

### CR-11.ticket.get_availability.v1

```json
{
  "request_id": "demo_request_id",
  "scope": {
    "tenant_id": "demo_tenant_id"
  },
  "input": {
    "community_id": "demo_community_id"
  }
}
```

```json
{
  "request_id": "demo_request_id",
  "result": {
    "policy_version": 1,
    "time_zone": null,
    "window_state": "OPEN",
    "next_window_start": "2026-11-28T00:00:00Z"
  },
  "correlation_id": "demo_correlation_id"
}
```

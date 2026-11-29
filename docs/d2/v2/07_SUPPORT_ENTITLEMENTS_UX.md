# Поддержка, тарифные возможности и локализация

Область O-03/O-04, O-05.TICKETS, O-05.DIAGNOSTICS, O-05.FREEMIUM, AUTH-01 и REG-01. Пользовательская поверхность — Mini App; чувствительная эксплуатационная диагностика открывается в отдельном контуре OP. Этот раздел задаёт поведение экранов и связывает его с Core. Типы запроса, результата и ошибки определяет соответствующий файл схемы по ID операции; поля transport payload берутся из `#/$defs/request`, `#/$defs/result`, `#/$defs/error`. Показанные версии и ссылки в сценариях обозначают синтетические фикстуры. [Схемы R1 Stream 3](https://github.com/Burn2288/Genezis-Platform/tree/a59c7f980ec550147647bdef509dbd779c8259a9/docs/d2/v2/schemas)

## Обращения, жалобы и апелляции

| Экран | Кто и что видит | Действия и результаты |
| --- | --- | --- |
| UX-TICKET-LIST | Заявитель или участник с разрешённым маршрутом поддержки. Свои обращения в текущем сообществе, видимый номер, категория, состояние, дата обновления. | Фильтр по виду и состоянию, постраничное чтение. Пустой список предлагает создать обращение. Назад из карточки сохраняет фильтр и позицию. |
| UX-TICKET-NEW | Категория `HELP`, `COMPLAINT` либо `APPEAL`, текст; для апелляции — собственная видимая мера. Ссылка из экрана ограничения открывает форму в том же scope. | Сохранение возвращает номер и `OPEN`. Ошибка у соответствующего поля. Потерянный ответ переводит форму в «Проверяем, зарегистрировано ли обращение»; повторяет исходное намерение с тем же ключом. При уже открытой видимой апелляции на ту же меру предлагает открыть её и дополнить. |
| UX-TICKET-STATUS | Автор. Состояние, видимые сообщения, пользовательский итог, время обновления. Для апелляции — отдельно решение и статус внешнего исполнения, если есть разрешённая ссылка. | Ответ в OPEN/ASSIGNED/IN_REVIEW/RESOLVED без изменения стадии; в CLOSED только разрешённое повторное открытие до ответа. Скрытый, удалённый, чужой и неизвестный ID дают одинаковый экран «Обращение недоступно». Ограничение чата само по себе не прекращает доступный маршрут помощи. |
| UX-TICKET-QUEUE | Owner, Admin или Moderator с правом на соответствующую очередь. Видимые карточки, возраст и назначение. | Фильтры по категории, состоянию и назначению; выбор сотрудника из серверной страницы кандидатов. При отзыве права очищает очередь, карточку и курсоры. |
| UX-TICKET-REVIEW | Текущий сотрудник или scoped supervisor. Видимые сообщения и основание конкретной меры, минимальная диагностическая ссылка при независимом праве чтения. | Назначить, принять в работу, ответить (включая RESOLVED без reopen), эскалировать, записать пересмотр, зафиксировать итог, закрыть. При конфликте версии перечитывает карточку, сохраняет текст черновика в той же сессии и предлагает заново подтвердить изменение. |
| UX-OP-TICKET-CASE | OP с отдельной identity. Видит конкретный разрешённый case и его диагностическую проекцию после проверки MFA, JIT и audit. | Запрашивает scoped доступ по case/цели. Показ обратного отсчёта, завершение или отзыв. Закрытие case, истечение JIT либо сбой обязательного audit закрывают чтение и очищают проекцию. |
| UX-SUPPORT-HOURS | Любой субъект с данным путём поддержки. Текущие часы, зона и ближайшее подтверждённое окно. | Вне окна обращение принимается Core, когда он доступен. Полученный номер и состояние можно проверить после возврата в Mini App. При отсутствии достоверных часов отображается «Часы поддержки уточняются». |

Защищённые данные доступны после повторной проверки сервером сессии, tenant, community, resource и bot audience. Разрешённые UI-действия являются подсказками из актуальной проекции. При отзыве полномочия или выходе из scope сервер прекращает чтение и мутацию, а Mini App очищает защищённый экран и связанный с ним локальный черновик. При ограниченной сети показывает состояние связи и ранее подтверждённое действие с временем; новая команда не считается сохранённой до подтверждения результата или восстановления квитанции.

### Сопоставление экранов с Core

| Команда или чтение | Вызов с экрана | Guard, результат и аудит |
| --- | --- | --- |
| `CR-11.ticket.list.v1`, `CR-11.ticket.read.v1`, `CR-11.ticket.list_messages.v1` | OWN/QUEUE; карточка и отдельная страница сообщений. | OWN привязан к автору, QUEUE — к разрешённым очередям. Курсор имеет scope и фильтры исходного списка. Список сообщений содержит только допустимый plain text. Скрытая карточка возвращает `NOT_FOUND`. |
| `CR-11.ticket.create.v1` | Категория и текст, ссылка на меру для APPEAL. | Core выводит автора из сессии и проверяет scope ссылки. Первый message, `OPEN`, факт `TicketCreated.v1`, аудит и квитанция фиксируются в одном локальном commit. Недопустимая ссылка не раскрывает меру. |
| `CR-11.ticket.list_assignees.v1`, `CR-11.ticket.assign.v1` | Страница кандидатов и подтверждение назначения. | Назначение проверяет право исполнителя, пригодность выбранного кандидата и текущую ревизию. Открытое обращение становится `ASSIGNED`. Переназначение ответственного сохраняет `ASSIGNED` либо `IN_REVIEW` соответственно; пока переход из текущего состояния не согласован в Core, карточка не показывает действие. UI показывает назначение после commit. |
| `CR-11.ticket.start_review.v1`, `CR-11.ticket.reply.v1` | «Взять в работу» и «Ответить». | Старт `ASSIGNED → IN_REVIEW`. Кнопка «Ответить» доступна в OPEN, ASSIGNED, IN_REVIEW и RESOLVED при текущем праве автора/сотрудника; создаёт сообщение и новую версию, сохраняя исходное состояние, включая RESOLVED. Reopen для ответа в RESOLVED не нужен. В CLOSED сначала требуется разрешённый reopen. Проекция запрашивает свежие разрешённые действия. |
| `CR-11.appeal.review.v1` | Назначенный проверяющий фиксирует `UPHOLD/CHANGE/LIFT` и причину. | Сохраняет решение пересмотра и версию, обращение остаётся `IN_REVIEW`. Мера и внешние эффекты не меняются. |
| `CR-11.ticket.resolve.v1` | Видимый пользователю итог. Для HELP/COMPLAINT — `ANSWERED`, для апелляции — `UPHELD/MODIFY/REVOKE` в соответствии с сохранённым пересмотром. | `IN_REVIEW → RESOLVED`. При изменении меры требуется отдельное право модерации, её текущая версия и assurance. Core проверяет решение пересмотра и переданное намерение. Локальная транзакция сохраняет итог, запись владельца модерации и durable intent согласно формальному контракту; удалённый эффект имеет отдельную Operation. |
| `CR-11.ticket.close.v1`, `CR-11.ticket.reopen.v1` | Команда закрывает после доступного итога; автор или scoped supervisor открывает закрытое с новым сообщением не позднее чем через 7 суток после закрытия при действующем retention. | `RESOLVED → CLOSED → OPEN` при применимых guards. Старый итог сохраняется в истории. Повторное открытие не отменяет прежнее действие модерации. |
| `CR-11.ticket.escalate.v1` | Выбрать доступную очередь и причину, подтвердить текущую версию. | Только допустимая очередь tenant в разрешённом scope. Перенос сохраняет обращение, очищает прежнее назначение, возвращает `OPEN`. Для OP нужна отдельная минимизированная запись кейса. |
| `CR-11.ticket.link_diagnostic.v1`, `CR-10.diagnostics.read.v1`, `CR-10.operation.read.v1` | Привязать разрешённую Operation, открыть проекцию диагностики либо состояние исполнения. | Link и dereference требуют самостоятельного права. Хранится указатель, без копирования скрытого содержимого. Показ времени и источника наблюдения. `UNKNOWN` остаётся до сверки; пользователь видит доступное решение независимо от внешнего состояния. |
| `CR-14.assurance.jit.request.v1`, `CR-14.assurance.jit.decide.v1`, `CR-14.assurance.read.v1`, `CR-14.assurance.jit.close.v1`, `CR-14.assurance.jit.revoke.v1` | OP case и видимые действия уполномоченных участников выдачи. | Проверяются отдельная identity, phishing-resistant MFA, case, цель, scope, границы операций, срок, необходимое одобрение и доступность аудита. Запрос возвращает `PENDING` и срок, без доступа к диагностике. Независимый approver фиксирует `ACTIVE` либо `REJECTED`. Статус читается через kind `JIT` по возвращённой ссылке. Уполномоченное завершение из `ACTIVE` даёт `CLOSED`, отзыв из `PENDING/ACTIVE` даёт `REVOKED`, истечение JIT или срока кейса даёт `EXPIRED`. Выдача и каждое чтение требуют открытого актуального кейса, действующего `ACTIVE` с нужными действиями и ресурсами и доступного обязательного аудита. При закрытии кейса доступ закрывается сразу, в том числе до обновления показанного статуса JIT. |
| `CR-11.ticket.get_availability.v1` | Отрисовать часы и следующий старт в разделе поддержки. | `policy_version` и `window_state` обязательны; `time_zone` и `next_window_start` — обязательные nullable ключи. Рабочая конфигурация возвращает `UTC`, для `CLOSED` — следующую границу UTC с суффиксом `Z`, для `OPEN` — `next_window_start=null`. Если действующее назначение дежурного отсутствует либо его нельзя проверить, `UNAVAILABLE` и `next_window_start=null`; `time_zone=null` только при недоступной зоне. |

Операции изменения используют CAS своей ревизии и исходный ключ повтора. При действующем праве повтор того же намерения возвращает прежнюю квитанцию, изменённое намерение с тем же ключом получает конфликт идемпотентности. Повторно авторизуется и возврат квитанции. `VERSION_CONFLICT` после устаревшего экрана не создаёт второго сообщения, перехода или внешнего эффекта. Общий аудит сохраняет минимальные ссылки, код и ревизию; текст обращения, сырые доказательства, секреты и OP credentials хранятся только согласно их отдельным политикам видимости или исключаются из сбора. При восстановлении проверяются гарантии revocation/deletion и store generation до выдачи проекций. [Контракты subject](https://github.com/Burn2288/Genezis-Platform/blob/3564b6bc4273e6098aec05bdac487e7b91ca189b/docs/d2/v1/08_CONTRACTS.md)

### Дневное окно и восстановление

Операционный профиль Q-20 указывает окно `[07:00,15:00)` UTC с понедельника по пятницу. Сервер вычисляет статус по доверенному текущему времени; UTC фиксирован, клиентская зона только форматирует дополнительное представление. У окна нет перехода на летнее время. `next_window_start` полезен при `CLOSED`, а при `UNAVAILABLE` не отображается. Время начала следующей смены не задаёт срок ответа по обращению. Дежурный subject, назначение смены и маршрут эскалации заполняются эксплуатационными входами; отсутствие действующего назначения даёт `UNAVAILABLE` независимо от совпадения времени с окном. Приём обращений решается независимо по авторизации и готовности Core. [Реестр параметров](decisions/PARAMETER_REGISTRY.md) · [Q-20](decisions/Q-20.md)

| Ситуация UTC | Ожидаемый результат |
| --- | --- |
| Назначение проверено, понедельник 06:59:59 | `CLOSED`, следующее окно понедельника 07:00. |
| Назначение проверено, понедельник 07:00:00 и 14:59:59 | `OPEN`. |
| Назначение проверено, понедельник 15:00:00 и 16:00:00 | `CLOSED`, следующее окно вторника 07:00. |
| Назначение проверено, пятница 15:00:00 и воскресенье 12:00 | `CLOSED`, следующее окно понедельника 07:00. |
| Понедельник 07:00:00, дежурный не назначен; либо расписание недоступно | `UNAVAILABLE`. При авторизованном работающем Core обращение можно зарегистрировать. |
| Последняя пригодная копия 00:00, отказ того же дня 14:00 | Возраст пригодной точки восстановления 14 ч, укладывается в RPO 24 ч. |
| Пропущено задание, возраст последней пригодной точки 38 ч | RPO нарушен, событие фиксируется в эксплуатации; экран не обещает полноту восстановленных данных. |

Зашифрованный snapshot создаётся ежедневно в 00:00 UTC, скользящее хранение 30 дней. RPO — интервал между моментом отказа и последней подтверждённой пригодной точкой восстановления. RTO — не более четырёх рабочих часов, суммируемых только внутри дневных окон от авторитетной записи объявления инцидента до подтверждённой безопасной готовности после restore barriers. Пример: отказ в пятницу 14:00 UTC и готовность в понедельник 10:00 UTC дают 1 + 3 = 4 рабочих часа. Готовность в понедельник 10:01 нарушает цель. До прохождения проверки восстановления защищённые чтения и команды показывают «Временно недоступно». [Коррекция профиля A10](../../auditor/D2-REVIEW-2026-11-28-R1/reviews/SCOPE_UX_OPERATIONS.md#scope-ops-02--the-alleged-common-operations-profile-still-has-contradictory-backup-and-support-targets)

### X-10 · Контрольный путь

Автор в `tA/c7` открывает собственную меру `r14@3` и создаёт `m41@1 OPEN`. Назначение → `@2 ASSIGNED`; начало разбора → `@3 IN_REVIEW`; ответ → `@4`. Пересмотр `LIFT` на согласованном scope → `@5 IN_REVIEW`. Финализирующий `REVOKE` с текущими версиями обращения и меры, разрешённым intent и действующим proof → `@6 RESOLVED` и `o52`, если нужен внешний эффект. Закрытие после записанного итога → `@7 CLOSED`. Старый экран с `expected_version=2` получает `VERSION_CONFLICT`, без изменения состояния и исходящего эффекта. Если `o52` остаётся `UNKNOWN`, пользователь читает решение и «Уточняем, применено ли изменение». Параллельная самостоятельная санкция сохраняется. OP обращается к `case9` через действующий JIT. Без MFA, аудита либо после отзыва case не получает проекцию. Чужой tenant не получает ни карточку, ни факт её существования.

## Freemium и лимиты

O-05 сохраняет базовые механизмы безопасности и обычные обращения. Entitlement не выдаёт capability и не заменяет проверку scope, assurance и активных ограничений. В действующем проектном наборе план `FREE` допускает один управляемый primary resource и десять одновременно опубликованных правил. `LIMITED` и `SUSPENDED` — значения формальной проекции плана. Точные доступные возможности и значения квот берутся из версии плана и scoped EntitlementGrant. Выдача и смена конфигурации проходят через доверенные внутренние команды, с сохранением причины, ревизии, аудита и квитанции. Пользовательская поверхность показывает доступный план и фактическое использование; интерфейс оплаты отсутствует.

| Поверхность | Контракт и поведение |
| --- | --- |
| UX-PLAN-LIMITS | `CR-03.entitlements.read.v1` читает `plan`, `version`, `usage` в проверенном tenant. Раздел показывает включённые возможности и подтверждённое использование в понятных единицах. При недоступной авторитетной проекции экран объясняет, что лимиты временно недоступны. Можно вернуться к исходному действию. |
| Дополнительный ресурс или публикация правила | Доменный контракт сначала проверяет scope, capability и применимый proof, затем policy epoch и квоту. Отказ не создаёт ресурс, публикацию или внешний эффект. Сообщение показывает, какое следующее действие допустимо: уменьшить использование, открыть план с соответствующим правом либо обратиться к владельцу. |
| Снижение лимита | Сохраняются данные, доступные чтения, разрешённый экспорт и возможность безопасно уменьшить использование. Увеличение сверх лимита блокируется. Затронутая автоматизация приостанавливается до проверенного выбора; уже действующие независимые санкции оставлены под их собственным lifecycle. |
| Восстановление доступа | После расширения квоты владелец видит сохранённые записи и может заново активировать допустимую конфигурацию обычным авторизованным действием. Операции старого entitlement epoch не переотправляются. Неясные внешние эффекты рассматриваются через Operation/reconciliation. |

Учёт ведётся по tenant, контролируемой возможности и окну счётчика. Атомарный commit связывает изменение доменного объекта, допустимый учёт квоты, receipt и аудит. Из двух конкурентных действий на последнюю единицу проходит одно. Резерв асинхронного потребления использует актуальную ревизию, принадлежность операции и fencing. Сверка освобождает лишь подтверждённо неиспользованный резерв. Отказ по entitlement не отменяет технические пределы evaluator, anti-abuse и policy limits. [Внутренние протоколы subject](https://github.com/Burn2288/Genezis-Platform/blob/3564b6bc4273e6098aec05bdac487e7b91ca189b/docs/d2/v1/INTERNAL_PROTOCOLS.json)

## Язык, режим редактора и доступность

`CR-02.preferences.read.v1` и `CR-02.preferences.update.v1` читают и меняют собственные настройки `locale: ru/en`, `reduced_motion` и ревизию. Помощник выбора языка применяет сохранённый выбор; для первого посещения используется поддерживаемый язык контекста, затем допустимая настройка сообщества и `ru`. Текст обращения, пояснение пользователя и правило сохраняются в исходном виде. Язык интерфейса определяет сообщения и формат отображения времени; коды и даты Core сохраняют значение. При конфликте версия перечитывается, при сетевой ошибке сохраняется последнее подтверждённое предпочтение.

SIMPLE и ADVANCED — режимы представления одного редактора и RuleSpec. Переключение сохраняет текущую область, редактируемую ревизию и несохранённый ввод. Часть правила, которую SIMPLE не может редактировать, отображается кратко с действием «Открыть в расширенном режиме». Режим редактора не отправляется как поле preferences wire. Опубликованную версию меняет только обычный авторизованный контракт правил.

| Состояние | RU | EN |
| --- | --- | --- |
| `OPEN` | Обращение открыто | Ticket open |
| `RESOLVED` | Решение принято | Decision recorded |
| `CLOSED` | Обращение закрыто | Ticket closed |
| Неизвестный внешний эффект | Уточняем, применено ли изменение | Checking whether the change was applied |
| Лимит исчерпан | Лимит достигнут | Limit reached |
| Часы неизвестны | Часы поддержки уточняются | Support hours are being confirmed |
| Чтение недоступно | Обращение недоступно | Ticket unavailable |

Поле имеет программно связанную подпись и ошибку. После невалидной отправки фокус переходит к первому проблемному полю. Изменение статуса объявляется доступным текстом; цвет и иконка дополняют текст. Навигация, повтор и подтверждение работают с клавиатуры и узкого экрана. Длинные RU/EN строки, увеличение текста и reduced motion входят в приёмку.

### X-12 · Контрольный путь

В синтетическом tenant `tA` действует расширенная ревизия 7 с допустимыми 12 одновременными публикациями, используются 11. Доверенная внутренняя смена на `FREE` с ожидаемой ревизией 7 фиксирует версию 8. Данные 11 публикаций сохраняются, автоматизация сверх квоты ожидает проверенного выбора. Попытка новой публикации возвращает лимит без расхода и эффекта. После расширения возможности на версии 9 правомочный автор может заново активировать выбранную ревизию. Автор без права публикации получает отказ независимо от наличия свободной единицы. `ru → en` через preferences и `SIMPLE → ADVANCED` на локальном представлении меняют интерфейс; версия опубликованной RuleSpec и результат оценки того же события сохраняются.

## Будущая приёмка

| Сценарий | FUNCTIONAL_TEST | STANDARD | HIGH_PRODUCTION |
| --- | --- | --- | --- |
| Обращения, апелляции и диагностика | Синтетический X-10, создание, назначение, ответ, решение, закрытие; отрицательный чужой scope и явный симулированный UNKNOWN. | Пагинация, отзыв доступа между чтением и записью, переоткрытие, независимая мера, дневное окно, отсутствие MFA/audit и отзыв OP case. | Конкурентные ответы и решения, сбой обязательного аудита, восстановление после отзыва, повтор Operation, отсутствие защищённых полей в диагностике. |
| Тариф и язык | Синтетический X-12, отказ превышения, сохранность данных, восстановление и RU/EN с единой серверной RuleSpec. | Реальный учёт версии и последней квоты, проверка после enqueue, чтение/уменьшение при снижении лимита, RU/EN и доступность. | Конкуренция, fencing резервов, восстановление, проверка отсутствия старых эффектов и обхода базового контроля. |
| Дневное окно и backup | Фиксированные синтетические времена из таблицы и сценарий известной пригодной копии. | Документированная проверка границ, расчёта RTO/RPO и пригодности копии в допустимой тестовой среде. | Пропущенная копия, восстановление через выходные, проверка метрики и деградации проекций, restore barriers и отсутствие нарушений scope. |

Приёмка runtime по этим векторам имеет статус `NOT_RUN`.

## Подтверждение CE-R1-OPS-01

Инцидент в пятницу 14:00 UTC расходует один рабочий час до 15:00; оставшиеся три часа отсчитываются в понедельник 07:00–10:00 UTC. Целевой срок восстановления — понедельник 10:00 UTC. В 15:00:00 UTC окно уже CLOSED, включая саму границу. Отсутствующий назначенный доступный дежурный отображается отдельным признаком staffing_available=false/unknown и сообщением «Ответственный сейчас недоступен», даже если календарное окно OPEN. Календарное расписание не доказывает фактический ответ или восстановление.

## Отдельный OP native handoff

OP_NATIVE в §05 задаёт transport и10 exact контрактов S4 cd4096b. Tenant ticket не выдаёт deployment ConfigMigrate, а deployment OpCase не создаёт tenant-content consent. Для tenant-targeted диагностики сохраняется узкий OperatorCase и отдельное право чтения, actor разрешается из OP principal/session realm. Первый login, собственный revoke, case/JIT, независимый authorizer и auth-fd используют native CLI/provider FIDO2. Потерянный session secret не возвращается через ticket или session ID; redacted evidence проверяется отдельно при открытии.


## Точные смысловые границы текущих support и entitlement проекций

Категория обращения, queue identity, reviewer/решение, пользовательский итог, closed_at и ссылка на Operation должны читаться из объявленного authoritative source, а не выводиться по одному state или id. Для HELP/COMPLAINT результат ANSWERED, для APPEAL — UPHELD/MODIFY/REVOKE; решение о мере и её внешнее исполнение различны. Diagnostic link хранит только разрешённый pointer; отсутствие diagnostics.read закрывает его содержимое даже при ticket.read. Текущая роль без действующего grant не открывает очередь.

Финитная квота отображает фактические used/limit и только объявленную единицу/окно. Явный авторизованный MANUAL unbounded grant должен иметь типизированную UNBOUNDED проекцию; null не показывается как0 и не заменяется вымышленным большим числом. Concurrent/nonwindowed quota не получает придуманную дату reset. Текущая nullable limit проекция уже представлена: NULL выводится «Без ограничений / Unlimited» только в разрешённой MANUAL ветви, а NULL resets_at означает отсутствие даты reset. Это не новое право клиента. Новый MANUAL grant не может выдаваться из selector/string пользователя.

## Холодное восстановление без primary

COLD_NATIVE в §05 — отдельная operational поверхность из S4 b32429d. Ticket/tenant role/installation не запускают этот private controller. При недоступном primary пользователь видит временную недоступность, а не OP login через tenant UI. Независимые recovery requester/authorizer и custody authority восстанавливают изолированный target с fence/lease/barriers; только доверенный final ready acknowledgment открывает readiness. Дневной RTO продолжает учитывать время ожидания внутри окна; факт назначения дежурного остаётся отдельным.


## Current common-source durable support and entitlement binding

Ticket create/read/list bind actual kind and owner fields. Queue, review decision/reason, participant_outcome, resolved_at, closed_at, operation_id and diagnostic_links are authoritative Ticket fields under SEMANTIC_SOURCE_CORRECTIONS.md/SEMANTIC_STORAGE.sql.md. Reopen reads retained closed_at; no invented timestamp alias. Assign OPEN→ASSIGNED, ASSIGNED→ASSIGNED and IN_REVIEW→IN_REVIEW uses current CAS; reassignment does not erase review state. Reply is allowed in OPEN/ASSIGNED/IN_REVIEW/RESOLVED and retains that state; CLOSED requires explicit reopen. Current reply input has explicit visibility PUBLIC/STAFF_ONLY, legacy omission defaults PUBLIC. Fresh UI always sends the selected value. STAFF_ONLY additionally requires current scoped ticket.resolve and reply authority through the protected staff grant chain; list_messages repeats those filters even for a guessed message ID. Create/reopen messages are PUBLIC; selected visibility does not change ticket state or grant authority. Diagnostic links append a bounded same-tenant actual Operation locator with separate authorization at creation and dereference; they never confer log access. Appeals persist review/outcome, while sanction changes require a separately authorized real moderation command.

entitlements.read usage.limit=NULL displays «Без ограничений / Unlimited», only for the approved MANUAL branch. A finite zero means no allowance. resets_at=NULL means no displayed reset date for concurrent/nonwindowed stock; never fabricate tomorrow or map NULL to zero. resources_per_tenant counts all STAGED/ACTIVE/DISABLED slots under the tenant lock. Downgrade blocks growth and never removes existing resources. Commercial unlimited does not remove security or RULES2 budgets.

The trusted producer is MOD06.config.entitlement.publish.v1: verified signed initial DEFAULT configuration or approved OP ConfigApply bound to exact policy/configuration digests for later DEFAULT/PLAN/MANUAL changes; then named plan/grant/entitlement coordinators and owner writers. Tenant UI cannot issue that authority. Missing policy blocks automation admission while basic security, support and identity remain independently available. Actual procurement/provider/staff/operator values remain deployment inputs, with no runtime claim.


### D2-RESUME-01: actual producer readback

Current common source110ad669ccc18c992d1ff87a97052574f197bb06 includes byte-exact S4 private673a987 and actual bootstrap/OP_CASE producer joins. S1 build/readiness41bf4b678613ebe764b8507af6bf57a8914f2726 supplies the matching config/readiness boundary. [Producer readback](evidence/streams/stream-2/resume/PRODUCER_READBACK.json) records seven bootstrap owner sources, actual Grant/Approval/proof/read joins and exact unchanged-input applicability for the nine prior schema witnesses; those cases were not rerun. All146 Registry actions are pinned to actual current definitions; eight private bootstrap adapters and cold ports remain outside that denominator. Two literal protocol refs remain absent in this actual tree: PrivateCookieFrame and SessionRestoreResult. They are recorded as S2-SESSION-CODEC-REF and S2-RESTORE-RESULT-REF in the existing59-row evidence, not silently promoted from WIP. Available producer/UOW readback is complete; total S2 completion remains PARTIAL until these two schema refs resolve. Runtime/levels NONE, independent PASS not assigned.


## Private case read versus ordinary support

Published S4 673a987 OP_CASE status and diagnostics are the distinct OP_CASE_NATIVE path in05. Own/support tenant ticket reads do not convert their Cookie session into OpSession or assign an operator case. Status of the actual assigned case remains reachable ABSENT/PENDING without an already ACTIVE grant. Diagnostic content separately requires exact independently approved product grant/current scopes; operation filter and result row operation_id may be NULL and never imply a fake Operation. Diagnostic read failure/audit outage never exposes a body or changes ticket state. A support message/link is neither JIT approval nor permission to read tenant user content. Full private definitions and actual common110ad669 producer/readback now exist; no blanket OP_CASE producer dependency remains. Two normal-session/restore codec references are tracked separately.

Ordinary unavailable-primary UI offers safe unavailability/support, not a substitute cold authorization path. Initial genesis NORMAL/fence0/NULL case+lease does not need a nonexistent ready ACK. Post-cold NORMAL needs the exact retained completed case/current-generation target ACK and all current barriers; old cookies/nonces/receipts are invalidated before ordinary access. Runtime and actual staffing/provider/reviewer deployment facts remain unfilled.

# 04. Общий язык, идентификаторы и совместимость

**Действующий словарь D2 R1.** Представление и допустимые значения задают [контракты](08_CONTRACTS.md), [данные](09_DATA.md) и [автоматы](10_DELIVERY_STATES.md). Силу решений и границы делегации определяет [реестр](02_DECISIONS.md).

## Авторитетные объекты

| Термин | Значение |
| --- | --- |
| Tenant | Граница владения, изоляции и полномочий. «Проект» — пользовательское представление конфигурации Tenant. |
| Community | Область CommunityMembership, правил, формы и политики входа. Один logical primary Resource на Community, первоначально STAGED/UNVERIFIED_TELEGRAM; PRIMARY выводится из Community.primary_resource_id. Остальные пространства требуют отдельного scoped grant, а новое Community — отдельного Membership и оформления. |
| TelegramResource | Подтверждённая внешняя Telegram coordinate; текущий CE22 admission поддерживает BASIC_GROUP/SUPERGROUP/CHANNEL. Logical Resource до проверки имеет UNVERIFIED_TELEGRAM/null coordinate; ACTIVE registration и действующий control evidence различаются. |
| Space | Позиция каталога Community Home. Может ссылаться на раздел Mini App, тему форума или отдельный Telegram-ресурс. Тип определяет гарантии. |
| BotBinding | Эксклюзивная BYOB-привязка бота к Tenant. Binding epoch разделяет старые и текущие входящие события и операции. Custody хранит секрет отдельно. |
| InternalIdentity | Минимальная рабочая идентичность для разрешённой цели. |
| ProviderBinding | Проверенная связь InternalIdentity с аккаунтом провайдера в разрешённой области доверия. |
| TenantSubjectBinding | Локальный субъект Tenant для заявок, членства и мер. |
| Profile | Добровольная запись пользователя с явной публикацией и областью видимости. Операционное участие имеет собственный жизненный цикл. |
| HandleReservation | Авторитетный резерв нормализованного имени в глобальном namespace с версией нормализации и поколением выдачи. Имя не служит principal. |
| Actor / Principal / Subject | Actor — серверно аутентифицированный инициатор. Principal — аутентифицируемая сторона. Subject — тот, на кого направлено действие. Actor может быть локальным субъектом, оператором или доверенной системой. |
| Role / Capability / CapabilityGrant | Role задаёт шаблон обязанностей. Capability называет разрешаемое действие. CapabilityGrant задаёт делегированную область, субъект, срок и отзыв. |
| Platform Operator (OP) | Отдельная эксплуатационная identity с отдельной assurance, минимальной областью case-bound JIT и обязательным аудитом. |
| Session / Challenge / StepUpProof | Session связывает проверенную identity с областью и эпохой. Challenge ограничивает проверку конкретным обменом. Proof подтверждает свежую assurance, полномочия на действие проверяются отдельно. Один proof привязывается к одному допущенному действию. |
| FactorEnrollment / FactorRegistration | Enrollment проводит отдельный lifecycle первого или последующего добавления фактора. Registration обозначает подтверждённую запись credential, полученную при завершении enrollment. Источник состояний и переходов — §10. |
| Approval / JITGrant | Approval фиксирует согласие уполномоченной стороны. JITGrant даёт минимальную временную область. Каждый объект проверяется отдельно от Session и Proof. |
| CommunityMembership | Локальное служебное участие в конкретном Community. |
| OnboardingSubmission | Конкретная попытка оформления с версией формы, правилами и ответами. |
| AccessRequest / AccessGrant | Заявка на участие или Space и отдельное локальное разрешение с основанием, сроком и отзывом. |
| AcquisitionEvidence | Наблюдаемое приглашение, разрешённый сервером код кампании и самоотчёт. Каждый вид имеет собственное происхождение, качество и время. |
| RuleSpec / ModerationRestriction | RuleSpec задаёт версионированную политику. Restriction — конкретная мера с областью, источником, временем и собственным lifecycle. |
| Entitlement / Quota | Entitlement разрешает возможность по плану. Quota ограничивает использование. Capability и пределы evaluator проверяются отдельно. |
| SupportTicket | Обращение или апелляция с автором, ответственной стороной, ограниченной видимостью сообщений и свидетельств. |
| Operation / OperationAttempt | Operation хранит намерение и наблюдаемый результат. Для внешнего эффекта Attempt соответствует попытке доставки или сверки, где применяются lease и fencing. Локальный commit проверяется по его собственному authoritative результату. |
| PrivacyWatermark / Consumer ACK | Watermark удерживает минимальный контроль удаления и отзыва для scoped или глобального объекта. ACK фиксирует durable завершение своей задачи определённым потребителем. Глобальный Profile/Handle сохраняет GLOBAL область, имитация tenant ID недопустима. Restore сверяет обязательные потребители и актуальные watermarks до безопасной выдачи. |
| Migration cohort / cursor | Cohort фиксирует набор участников для разрешённой миграции, cursor отслеживает прогресс устойчивой очереди. Повтор и пауза не меняют исход уже начатой независимой внешней операции. |
| AuditEvent | Минимальный журнал решения и контекста. Приватные payload и секреты обрабатываются отдельно. |

## Наблюдения, проекции и исторические термины

| Термин | Правило |
| --- | --- |
| TelegramMembershipObservation | Внешнее наблюдение по субъекту и ресурсу с источником, временем и свежестью. Оно может быть UNKNOWN. Локальный допуск имеет отдельное состояние. |
| External observation / Domain fact / Intent | Observation сообщает, что удалось увидеть во внешней системе. Domain fact фиксирует состоявшееся локальное изменение. Intent запрашивает действие и отслеживается до результата. |
| Community Home / ACTIVE / диагностика | Производные представления. ACTIVE вычисляется для конкретного интерфейса из подходящих локальных и внешних фактов. UI сохраняет различие между ожидаемым, отозванным и неизвестным. |
| Step-up / dual approval | Повышение assurance отдельного actor и подтверждение второй независимой стороной. Совместная необходимость определяется нормой действия. |
| SIMPLE / ADVANCED | Два представления единого RuleSpec с общими evaluator, API и моделью прав. |
| Campaign link / action confirmation | Кампания может иметь повторно используемый маршрут. Одноразовое подтверждение связано с проверенным намерением операции. |
| D1 v2 / CR families | Исторические термины и семейства CR-01…CR-18 сохраняются для происхождения. Конечные контракты D2 имеют стабильные ID и явное соответствие родителю. |

## Пространства идентификаторов

- U, O, B, AUTH, HANDLE, REG, RULE-BOUND и SCOPE обозначают требования. Q и P-R1 обозначают вопросы решений. F-01…F-25 сохраняют рыночные записи. FC-* обозначает атомарную функцию, A и X обозначают будущую проверку и трассу, D2-Sn-mm обозначает пакет работ.
- Опубликованный ID сохраняет смысл, включая исключённые и заменённые элементы. При декомпозиции CR вводятся дочерние ID, а соответствие хранится в каталоге контрактов. Alias имеет единственную явную каноническую цель и не увеличивает покрытие. Команды, чтения, события, ошибки и переходы имеют собственные пространства ID.
- Domain ID — непрозрачный тип. Внутренние tenant_id, resource_id и actor_id существуют в отдельных пространствах. Формат хранения и wire закрепляется общей схемой. Клиент использует ID как селектор. Сервер выводит authority через session или доверенный ingress и проверенный маршрут.
- Внешние IDs Telegram изолированы по типу объекта и проверяемой области. Преобразования сохраняют точность и знаковость. Эксклюзивность бота проверяется по его внешней identity в соответствующем namespace. Изменение TelegramResource требует внутреннего Resource ID и проверки связанной цели.
- Idempotency key ограничен одним semantic intent в scoped окне, event ID служит дедупликации факта, correlation связывает обработку, causation указывает непосредственную причину. Causal root объединяет ограничиваемую цепочку. Идентификаторы не дают прав.
- Время наблюдения, приёма и commit задаётся отдельными полями. Моменты на wire представлены в UTC по RFC 3339. PostgreSQL хранит серверные instants в timestamptz согласно §09. Для продолжительности задаётся единица. Unknown, незаданное поле и null различаются правилами конкретного DTO.

## Версии и совместимость

| Версия | Применение |
| --- | --- |
| Contract version | Пара ID и версии выбирает зарегистрированную форму запроса, ответа и ошибок. Неподдерживаемый вариант даёт явный отказ. |
| Event schema version | Producer выставляет версию события. Consumer декодирует поддерживаемую форму. Неизвестная версия уходит в управляемый quarantine с scoped причиной без вызова эффекта. |
| Aggregate version | Монотонная версия авторитетной записи для compare-and-set. Устаревшая версия даёт VERSION_CONFLICT и повторное чтение в разрешённом scope. |
| Policy / form / RuleSpec revision | Закрепляет правила интерпретации решения, формы или оценки. Старые ответы остаются понятными после замены редакции. |
| Epoch / generation / fence | Epoch инвалидирует старые сессии, полномочия или credential-контекст. Generation отделяет повторную выдачу имени. Fence блокирует продолжение работы потерявшим lease исполнителем. |
| Projection revision / as-of | Производная версия и время, на которые отражены факты. Отставание проекции не повышает полномочия. |

Совместимое расширение требует проверки всех поддерживаемых чтецов схемы. Добавление optional поля в ответ может быть совместимым при явно разрешённых неизвестных полях и сохранении смысла старых полей. Смена типа, смысла, обязательности, authority, наблюдаемой ошибки или атомарности требует новой версии. Для закрытого типа добавление поля требует новой версии либо явной negotiation.

Перед выводом версии из эксплуатации регистрируются срок поддержки, потребители, миграция и rollback. Adapter или upcaster переводит представление с сохранением ID факта, причинности и результата. Replay строит состояния и проекции с исходной причинностью. Новый допустимый dispatch использует актуальные epochs, идемпотентность, ограничения удаления и права; повтор исторического факта сам по себе эффекты не выпускает. Перестроение проекций применяет водяные знаки удаления и отзыва.

Schema-invalid нарушает формальную схему. Semantic-negative имеет правильную форму и нарушает условие авторизации, состояния или предметной области. D2 проверяет синтаксис и фиксирует ожидаемое семантическое поведение. Его подтверждение требует будущего runtime-теста.

## Чтение каталога функций

В FEATURE_CATALOG scope_class задаёт роль строки, normative_status задаёт силу нормы. ACCEPTED представляет исходную принятую норму. Обязательные операции принятой функции сохраняют ACCEPTED. EXTENSION/PROPOSED допустимы только для нового необязательного поведения с отдельным основанием. Смысл выбранного механизма или параметра связан с decision ID. Отсутствие фактического deployment input не меняет нормативный статус функции. DELIVERY описывает обязательство поставки. MARKET_REFERENCE и LATER_OPTIONAL хранят F-* как контекст и очередь. Эти строки перекрывают отдельные FC-функции и учитываются в прогрессе однократно. SUPERSEDED сохраняет прежнее положение с актуальным наследником, REJECTED фиксирует исключение.

ACCEPTED_UNDER_OWNER_DELEGATION обозначает документарный выбор главного инженера в переданных полномочиях. DEPLOYMENT_INPUT обозначает фактическое значение с типом, доверенным источником и проверкой перед будущим gate. OPEN используется для предмета, который реально требует отдельного решения. REPORTED_BY_SOURCE обозначает сообщение источника, NOT_PROVEN — предел проверки. Нормативный статус, статус работы и статус доказательства имеют независимые значения.

## Сборка, выпуск и эксплуатационные термины

| Термин | Значение |
| --- | --- |
| Source revision / dependency lock | Source revision — Git commit/tree, общий для backend, Mini App и миграций. Dependency lock закрепляет разрешённый транзитивный граф конкретной toolchain. |
| Release manifest / artifact digest | Manifest связывает source revision, toolchain, locks, выходные артефакты и границы совместимости. Digest подтверждает точные байты. Идентификатор выпуска не подменяет содержимое артефакта. |
| Liveness / readiness | Liveness относится к жизнеспособности процесса. Readiness относится к безопасности обслуживания конкретного runtime role при фактических config, схеме и доступности зависимостей. Процедуру и wire определяет §14. |
| RPO / RTO | RPO ограничивает потерю данных по последней пригодной копии. RTO считает рабочее время восстановления по принятому UTC окну поддержки до готовности после reconciliation. |
| Operational target / measured evidence | Target — установленный критерий. Measured evidence — датированное наблюдение конкретного выпуска, метода и среды. Дневной профиль и цели восстановления определены в [§14](14_OPERATIONS.md). |

## Интеграционное уточнение CE-R1-02/03

FactorEnrollment начальное persisted state PENDING, завершение VERIFIED; permit — ISSUED. Видимость не создаёт alias нового persisted state. OtherNote ограничен120 Unicode scalars. Draft retention7d считается от последнего успешного write, чтение не обновляет clock.

## CE-R1-16 · согласованный custody baseline

Канонический custody baseline выбран главным инженером по делегации: два Registry child CR-01.custody.intake.v1 и CR-01.custody.status.v1, POST /v2/contracts/{child}, manifest2. SECRET_INTAKE — bounded nonlogging body boundary; generic handlers не принимают raw token. MOD03 — единственный writer restricted domain ciphertext schema в той же authoritative PostgreSQL DB. До getMe сохраняется encrypted PENDING, original_request_id и безопасный статус; getMe вне SQL проверяет только bot identity, затем VERIFIED receipt. Binding stage/rotation потребляют purpose-bound receipt CAS атомарно с binding/epoch/audit/outbox, не обращаясь к provider внутри SQL. Статус восстанавливает исход неизвестного ответа без повторной передачи token.

CUSTODY-LEDGER-1 — независимая current nonce/key-generation/revocation authority за пределами SQL snapshot и SQL transaction. Только custodian ReserveNonce/Encrypt/Seal с current generation/fence; KEK WRAP_ONLY, PRODUCT_DEK не выходит в приложение. Domain ciphertext и receipt могут участвовать в локальной SQL transaction, внешний reserve/seal не участвует и требует orphan reconciliation. Отдельная custody DB S4 хранит journal/wrapped DEK, а не альтернативный product token payload. S4 post-getMe-first и отдельные AD routes superseded этим выбранным intake. Реальные refs/instance/keys остаются typed deployment inputs.

## OP namespace

OP_DEPLOYMENT — authority deployment control plane, не tenant/GLOBAL_OWNER selector. OpPrincipal/Factor/Session — независимо импортированная pre-enrolled FIDO2 identity/session. OpProof — одноразовая exact-intent strong assertion; OpCase — immutable deployment target/actions; OpJit/OpApproval — requester/independent authorizer grant с current epochs. OpMutationReceipt/OpExecutionReceipt — исторический local outcome, не credential. External OpAuthorityHead/OpAnchorPin — current out-of-band trust/revoke/restore generation; локальный snapshot не authority для их восстановления. `op serve` — процесс в том же модульном монолите, не11йлогический модуль.

## Термины завершающей source сверки

| Термин | Действующее значение |
| --- | --- |
| ResourceControlAttempt | MOD01 durable T0 admission/outcome с actor/provider/session/epochs/proof receipt, original request locator, semantic MAC/version, deadline30s/fence; raw token/ciphertext отсутствуют. |
| ResourceControlEvidence | MOD01 VERIFIED observation <=300s от actual MOD03 four-read result и current source deadlines; не custody credential и не бессрочная dispatch authority. |
| CANDIDATE_TOKEN control source | SECRET_INTAKE isolated ephemeral handle; потеря процесса→UNKNOWN, без resume token. Последующая custody submission отдельна. |
| EXISTING_BINDING control source | Exact ACTIVE same-tenant bot/version/binding+credential epochs, current external credential authority; T1 может добавить R2 relation без нового owner grant. |
| resources_per_tenant | Concurrent stock всех STAGED/ACTIVE/DISABLED; current signed entitlement под Tenant lock, finite/default либо explicit approved MANUAL unbounded; не daily window. |
| OP_CASE | Actor dispatch lane четырёх tenant-case JIT children, current OpPrincipal/session + MOD07 assigned case; body TENANT выбирает target, не actor realm. OP_AUTH deployment lane отдельна. |
| Genesis readiness | Только independent external NORMAL/fence0/caseNULL/leaseNULL до любого cold lease; trust/config/schema/current-head обязательны, restore ACK ещё не существует. После lease требуется retained case/current-generation ACK. |
| Lease issuance version | Immutable RecoveryLease.case_version approved snapshot; не current RecoveryCase progress row CAS. |

Источник: S3 d8cd637/S4 34f4a80; exact refs и source dependencies в [final review](evidence/r1/stream-1/FINAL_ARCHITECTURE_PEER_REVIEW.md). Термины не назначают implementation level.

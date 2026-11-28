# 03. Архитектура GENEZIS

**D2-S1-03 · кандидат для рецензии Stream 3 и Stream 4.** Rust modular monolith, порядок CORE FIRST и десять исторических границ имеют статус ACCEPTED. Имена Rust-компонентов, механика внутренних портов и топология ниже имеют статус PROPOSED. Точные DTO, DDL и автоматы определяют пакеты Stream 3, семантику полномочий, RuleSpec и privacy — Stream 4. Публикация этого документа не разрешает реализацию.

## 1. Топология и состав

Один Rust workspace, один выпуск backend и одна authoritative транзакционная база. Кандидат на хранилище — PostgreSQL в одном primary регионе. Один backend artifact собирает адаптер HTTP, Telegram ingress, диспетчер Core и исполнителя очереди в composition root. Процесс может запускать роль приёма или исполнения посредством конфигурации одного билда. Первоначальный пилот может выполнять обе роли в одном процессе. Разделение ролей при росте нагрузки сохраняет одну транзакционную базу, контракты и границы модулей. Rust-границы ниже пригодны для реализации пакетами или закрытыми модулями workspace. Десяти самостоятельных deployment, баз и очередей не требуется.

В браузере работает отдельный статический Mini App artifact. Он обращается к HTTP boundary и получает только DTO проекций с указанием состояния и актуальности. Он не хранит credentials бота, не формирует authoritative actor, scope или статус Telegram и не вызывает Telegram Bot API. Core входит в первый рубеж, UX подключается после его независимой приёмки.

Секретный контур хранит материал BYOB credentials отдельно от прикладных записей. MOD-03 хранит ссылку на версию секрета и разрешает её только в доверенном Telegram egress. Конфигурация запуска содержит ссылки и разрешённые origins, endpoint targets и пределы очередей. Чтение прикладной БД, audit API и роль tenant owner не открывают разрешение читать значение секрета. Фактические провайдер custody, параметры резервирования и эксплуатационные лимиты определяются candidate эксплуатационного пакета.

## 2. Владелец записей, операций и границ

| Историческая граница | Rust boundary, предлагается | Авторитетные записи и действия | Разрешённые входы и выходы |
| --- | --- | --- | --- |
| MOD-01 Tenant Core | tenant_core | Tenant, Community, TelegramResource, политика допустимости привязки бота к tenant и права конфигурации проекта. Управляет register/bind/rotate/disconnect/transfer и effective entitlements/quotas tenant в принятой области. | Публикует TenantScope, BindingSnapshot и EntitlementSnapshot. Запрашивает у MOD-03 проверенные evidence о bot/resource и staged credential reference через coordinator; выдаёт egress снимок активной привязки. |
| MOD-02 Identity/Auth | identity_auth | InternalIdentity, ProviderBinding, TenantSubjectBinding, Profile, HandleReservation, Session, Challenge, StepUpProof, scoped Grant на действия команды, Approval, OP/JIT, security/revocation epoch. Участвует в replay и удалении собственных записей. | Trusted session verification, ScopedSubject, current PDP, proof-consume и JIT ports. Принимает проверенные наблюдения MOD-03 через Core. Выдаёт минимальный профиль только для разрешённой аудитории. |
| MOD-03 Telegram adapter и custody | telegram_adapter | Проверка Telegram ingress/session evidence и текущих прав, TelegramMembershipObservation, дедуп-идентификаторы транспорта, BotBinding, его lifecycle, исключительная активная привязка, binding/credential epochs, staged secret refs и связь refs с binding epoch. Внешний Telegram send и разбор reply. | Принимает inbound Telegram и передаёт нормализованное наблюдение durable inbox MOD-06. Принимает только scoped, fenced, single-attempt dispatch permit от MOD-06. Никогда не принимает клиентскую команду как приказ Telegram. |
| MOD-04 Community Management и tickets | community_management | OnboardingPolicy/version, OnboardingSubmission, CommunityMembership, наблюдаемая атрибуция, server campaign и self-report как отдельные записи, AccessRequest, AccessGrant, SupportTicket, сообщения и appointments. Настройка локали сообщества и scoped пользовательские предпочтения хранятся с владельцем соответствующего aggregate. | Обрабатывает формы, права участия, рассмотрение, обращения и апелляции. Через проверенный port получает ресурс, external observation и scoped entitlement. Передаёт доменные события и разрешённые intent в MOD-06. |
| MOD-05 Rule Engine | rule_engine | RuleSpec/version, публикация и kill switch, ModerationCase и ModerationRestriction по самостоятельным причинам. Дескрипторы из фиксированного набора predicates и actions. | Оценивает проверенное scoped событие и bounded causal context. Возвращает complete plan. Применение плана проходит Registry, бюджет и эффекты MOD-06. Preview использует ту же семантику и не меняет durable state. |
| MOD-06 Event Processing | event_processing | Durable inbox/outbox, Offset/Dedup, причинная квота исполнения, Operation, OperationAttempt, Lease/Fence, correlation и результат. Владеет доставкой и retry/reconciliation. | Принимает typed event/intent от владельцев. Ведёт Core UnitOfWork coordination и effect gate. Вызывает только закрытые порты внешних адаптеров. Подтверждённые наблюдения возвращает модулю-владельцу для изменения domain state. |
| MOD-07 Redacted Audit | redacted_audit | Append-only AuditEvent с redacted decision/effect references, DiagnosticProjection, checkpoints. | Запись минимального обязательного аудита в той же транзакции. Scoped read после PDP, с JIT при применимости. Projection rebuild из разрешённых событий и актуальных privacy guards. |
| MOD-08 API DTO | api_contracts | Версионированные схемы, Command Registry descriptor/transport binding, validated selector, typed errors. Диспетчер принимает команды. | Нормализует вход, строит server context через MOD-01/02/03, выполняет admission и вызывает handler, которому Registry выдаёт только заявленные порты. HTTP/Telegram route один и тот же policy entry. |
| MOD-09 UI | mini_app | View state сессии интерфейса, locale selection и временный draft в разрешённых пределах. | Читает Core DTO. Мутации только через MOD-08. Скрытие кнопки и cached read остаются удобством UI. |
| MOD-10 locale | locale | Версии каталога RU/EN, ключи ошибок, тексты уведомлений и deterministic fallback. | Чистый read port для MOD-08/09, template resolver для разрешённых уведомлений. Утверждённый пользовательский текст остаётся в владеющем aggregate. |

`AccessGrant` MOD-04 относится к участию и пространствам. Grant MOD-02 относится к внутреннему scoped действию. Telegram administrator — отдельное наблюдение MOD-03. Три записи не предоставляют права друг друга. Предметный модуль формирует ограниченный event или intent, однако состояние попытки, отправки и её результата принадлежит MOD-06.

## 3. Допустимые зависимости и порты

```mermaid
flowchart LR
UI["MOD-09 Mini App"] --> HTTP["MOD-08 Registry and admission"]
TG["Telegram"] --> AD["MOD-03 Telegram adapter"]
AD --> E["MOD-06 inbox / effects"]
E --> HTTP
HTTP --> T["MOD-01 Tenant"]
HTTP --> I["MOD-02 Identity and Auth"]
HTTP --> C["MOD-04 Community"]
HTTP --> R["MOD-05 Rule Engine"]
HTTP --> A["MOD-07 Redacted Audit"]
HTTP --> L["MOD-10 locale"]
E -->|effect permit| AD
AD -->|credential resolved inside adapter| TG
```

Стрелки показывают runtime-вызовы. Rust-зависимости направлены к contract types и небольшим trait/API портам. Composition root связывает реализации. Цикл доставки MOD-03 → MOD-06 → MOD-08 → MOD-03 проходит проверку контекста и durable event; между пакетами реализаций compile-time cycle не допускается.

| Порт | Реализатор и потребитель | Семантика |
| --- | --- | --- |
| ResolveScope | MOD-01 → MOD-08/MOD-06 | Проверяет selectors в контексте сессии, выдаёт TenantScope и привязки с версиями. External identifiers используются внутри MOD-03 и routing. |
| VerifyActor, CheckPermit, ConsumeProof | MOD-02 → MOD-08/MOD-06 | Возвращает server-minted principal и scoped grant с версиями. ConsumeProof доступен только UnitOfWork и связывает proof с одной мутацией. |
| VerifyProviderEvidence, CheckTelegramRights | MOD-03 → admission/egress | Выдаёт bounded по scope снимок фактических доказательств с provenance и временем. Недостаточные доказательства приводят к запрету защищённой операции или сверке возможного эффекта. |
| ScopedRepository | Владелец aggregate → свой handler и доверенный transaction coordinator | Scope, ключ aggregate и expected version явны. Другие modules получают minimal queries или typed command, без общего repository/SQL handle. |
| EnqueueIntent, AcceptEvent, GetOperation | MOD-06 → admitted handlers и scoped queries | Запись intent/event в UnitOfWork. Validate kind, producer, version, root, target scope и operation link. Чтение Operation проходит текущую видимость. |
| RecordRequiredAudit, ReadDiagnostic | MOD-07 → UnitOfWork и scoped query | Запись redacted audit в integrity path. Диагностика выдаётся по capability и, где требуется, JIT конкретного кейса. |
| DispatchTelegram | MOD-03 → private executor MOD-06 | Scoped one-attempt permit с operation ID, attempt ID, lease fence, binding epoch и текущей разрешённой целью. AD выбирает credential внутри port. |
| RenderLocale | MOD-10 → MOD-08/09 и исполнитель уведомлений | Локализация versioned key для RU/EN. Коды контрактов и смысл действия стабильны при смене языка. |

Feature handlers не получают transport client, runtime secrets, необработанный ingress, общий transaction connection или право выдавать capability. Разрешение на SQL-операцию обеспечивается закрытым storage implementation и статически заданными портами. Предлагаемая дополнительная защита для tenant-owned записей — composite tenant FK/unique constraints и проверяемые storage queries с обязательным tenant predicate. Браузерные селекторы не участвуют в выборе tenant вне повторной проверки ResolveScope. OP identity и JIT не наследуют полномочия tenant.

## 4. Транзакционные границы

У каждой команды один business owner. Координатор может передать нескольким владельцам scoped доступ к одной SQL-транзакции по объявленному atomic set. Каждый владелец пишет только свои таблицы и получает typed input. Ни один такой set не удерживается во время сетевого вызова.

| Atomic set | Участвующие владельцы | Единый результат commit |
| --- | --- | --- |
| Приём мутации | MOD-08 admission → business owner + MOD-02 proof + MOD-06 dedup/outbox + MOD-07 audit | Проверенные authoritative epoch и expected version; reservation ключа идемпотентности; одноразовая связь proof с Operation или доменной мутацией; записи владельца; event/intent/Operation при необходимости; обязательный аудит. Ошибка откатывает набор целиком. |
| Изменение команды, owner, bot binding | MOD-01/MOD-02 + MOD-06/07 | Уникальность актуальной привязки, смена owner/binding/authorization epoch, отзыв старой области, событие и аудит. Создание staged credential и проверка Telegram происходят отдельно. Активируется только уже проверенная версия. Неиспользованный staged ref подлежит очистке. |
| Onboarding и запрос доступа | MOD-04 + MOD-06/07 | Submission хранит версии правил и формы. Решение заявки проверяет одну ожидаемую версию, создаёт/меняет scoped grant и фиксирует намерение сверить внешнее участие при необходимости. |
| Публикация/запуск правила | MOD-05 + MOD-06/07 | Публикация создаёт одну неизменяемую версию и переключает active pointer. Успешная runtime evaluation сохраняет полный план и атомарно резервирует общую causal quota. Незавершённая evaluation durable intent не выдаёт. |
| Profile/Handle claim, release, delete | MOD-02 + MOD-06/07 | Authoritative unique claim или release, версия Profile, generation reservation и immediate withdrawal marker. Очистка проекций выполняется после commit и проверяет generation и актуальность запрета. |
| Приём Telegram наблюдения | MOD-03 + MOD-06 | Дедуп транспорта, scope/binding epoch и минимальный payload/pointer commit до подтверждения доставки. Нормализация, classification и application используют durable processing offset. Устаревшие epochs не открывают новый scoped эффект. |
| Подготовка попытки и закрытие | MOD-06 + MOD-07, текущие authoritative reads владельцев | Уникальная попытка с fence/epoch и audit подготовлена durable до I/O. Позднее подтверждение либо новый observation сохраняются отдельной транзакцией. Устаревший fence не меняет текущую Operation. |

Кандидат на реализацию конкуренции — unique keys и CAS по ожидаемой версии, блокировка рядов для cross-record инвариантов и quota counter. Порядок блокировок внутри атомарного набора фиксируется storage pack по scope, владельцу и ID. Transaction retry допустим до отправки при повторной валидации. Один semantic idempotency key связывается с одним payload и исходным результатом. Повтор возвращает только актуально разрешённую видимость результата, после отзыва scope — общий отказ. Доменный apply публикует версию aggregate, consumer дедуплицирует событие по producer/event ID; пропуски версий приводят к retry/rebuild по принадлежащей происхождению проекции.

## 5. Жизненный цикл эффекта и восстановление

1. Registry собирает доверенные descriptors до приёма запросов, отклоняет конфликт и оставляет неизвестные операции за пределами dispatch. Диспетчер проверяет размер, версию и схему, восстанавливает trusted scope, проверяет capability, assurance/approval/JIT, идемпотентность и ожидаемую версию.
2. Business owner фиксирует локальный факт или меняет локальное решение и ставит Operation с намерением внешнего эффекта. UI отдельно получает локальный исход и внешний статус.
3. Worker берёт lease с возрастающим fence. Перед выдачей dispatch permit сверяются scope, право на действие, binding/session/policy epochs, proof, версия RuleSpec и kill switch, действующие ограничения, права бота, TTL и пригодность стейта для повтора. При отзыве до выдачи permit прекращается неотправленная попытка. Возможная прежняя отправка остаётся UNKNOWN. Если gate нельзя подтвердить, новый внешний вызов не начинается.
4. Только MOD-03 выполняет Telegram I/O. Durably записанная подготовка и результат не делают отправку частью SQL-транзакции. Между последней проверкой и внешним принятием возможна гонка отзыва. Локальный fence останавливает новые попытки и запись устаревшего результата, но не отзывает уже отправленный Telegram запрос. В этой границе применяется сверка и при необходимости отдельное безопасное компенсирующее решение.
5. При однозначном ответе сохраняются outcome и источник. Если транспорт, процесс или хранилище теряют подтверждение после потенциальной отправки, следующая обработка переводит результат в UNKNOWN и пытается сверить внешнее состояние по документированному наблюдению. Неидемпотентное действие с неподтверждённым исходом не исполняется вслепую. Для просроченного lease с возможной отправкой повышение fence даёт право на сверку, а не на повторную отправку.
6. При восстановлении из backup ingress и dispatch стартуют закрытыми. Сначала применяются актуальные watermarks удаления/отзыва, затем сверяются active binding epochs, owned scopes, checkpoint журнала и незавершённые попытки. Проекции строятся заново с проверкой видимости и поколения. До разрешения расхождений чувствительные операции остаются остановленными. Исторический replay воспроизводит факты в проекцию, но не создаёт внешние эффекты либо право доступа сам по себе.

Обязательная диагностика содержит correlation, owner/module, действие и класс результата. Credentials, raw initData, ответы анкеты, содержание тикета и данные скрытого профиля не попадают в общую диагностику. Tickets и JIT связывают разрешённые ссылки на redacted evidence с конкретным кейсом.

## 6. Источники, проверки и зависимости рецензии

Архитектурные границы и CORE FIRST продолжают D1 v2. Restore, advisory выбор хранилища, структура Rust и портовая детализация остаются D2 candidate. Они не свидетельствуют о восстановлении или тестировании старого checkout. Независимый PASS D1 относится к адресным коррекциям. [D1 v2 Core](../../d1/v2/08_CORE_AND_API_CONTRACTS.md) · [D1 v2 Recovery](../../d1/v2/09_STATES_AND_RECOVERY.md) · [D1 re-audit](../../auditor/D1-REAUDIT-2026-11-28-R1/AUDIT_REPORT.md)

- Stream 3 сверяет таблицу ownership, разрешённые зависимости и atomic sets с API, Registry, DDL, recovery и BYOB evidence. Опорные gates D2-04/05/06/07/08/11/12/13.
- Stream 4 сверяет proof/approval, privacy, RuleSpec и OP/JIT. Опорные gates D2-09/10/14/15/18/19. Решения Q-01, Q-10, Q-12 и P-R1-01…04 могут уточнить параметры портов и scope; принятые инварианты при этом сохраняются.
- Stream 5 проверяет, что A-04/05/06/07/09/10/16/17/18/19/29/31/55…60 и X-traces ссылаются на нужные границы. Сценарии deny/fail-closed, конфликт версий, сбой аудита и неопределённый Telegram исход остаются будущими испытаниями. [D2 gates](../../auditor/D2-CONTRACT-MANIFEST-2026-11-28/ACCEPTANCE_GATES.csv)

### Маршрутизация семейств CR

Имена операций ниже задают семантическое соответствие. Wire ID, схемы и поддерживаемые версии ведёт каталог Stream 3. Действия внутри одного семейства регистрируются отдельно с собственной декларацией authorizer и разрешёнными портами.

| Семейство | Дочерние действия, предлагаемые имена | Владелец результата |
| --- | --- | --- |
| CR-01 | RegisterProject, BindResource, StageBinding, ActivateBinding, RotateBinding, TransferBinding, DisconnectBinding | MOD-01. MOD-03 владеет custody и проверенным evidence. |
| CR-02 | EstablishTelegramSession, ResumeTrustedBrowserSession | MOD-02, с verification evidence MOD-03 при Telegram audience. |
| CR-03 | GetPublicCommunityHome, GetScopedCommunityHome | MOD-04, compose из минимальных проекций MOD-01/03/06. |
| CR-04 | StartOnboarding, ResumeOnboarding | MOD-04. |
| CR-05 | SubmitSourceAnswer | MOD-04. |
| CR-06 | RequestCommunityAccess, RequestSpaceAccess | MOD-04. |
| CR-07 | ApproveRequest, DeclineRequest, OverrideRequestDecision | MOD-04. |
| CR-08 | GrantAccess, RevokeAccess, ExpireAccess | MOD-04. |
| CR-09 | SaveRuleDraft, PreviewRule, PublishRule, RollbackRule, DisableRuleVersion | MOD-05. |
| CR-10 | GetOperationStatus, ListVisibleOperations | MOD-06. |
| CR-11 | CreateTicket, GetTicket, ListTickets, AssignTicket, ReplyTicket, ResolveTicket, CloseTicket, ReopenTicket, ReviewAppeal | MOD-04. MOD-07 владеет redacted diagnostic projection. |
| CR-12 | InviteTeamMember, AcceptInvitation, AssignCapability, RevokeCapability | MOD-02. |
| CR-13 | CorrectSubmission, DeleteSubmission | MOD-04. Privacy rules применяются при cleanup и restore. |
| CR-14 | EvaluateRequiredAssurance, CreateChallenge, EstablishStepUpProof, SubmitApproval, RequestCaseJit, RevokeCaseJit | MOD-02. |
| CR-15 | CreateProfile, ReadProfile, UpdateProfile, PublishProfile, UnpublishProfile, DeleteProfile | MOD-02. |
| CR-16 | CheckHandleAvailability, ClaimHandle, ReleaseHandle, ReviewReissue | MOD-02. |
| CR-17 | RegisterTrustedDescriptors, ResolveCommandDescriptor, AdmitCommand | MOD-08. Dispatch создаёт UnitOfWork с MOD-06 и scoped ports из декларации. |
| CR-18 | EvaluateRuntimeRule, EvaluatePreviewRule | MOD-05; MOD-06 владеет durable quota reservation runtime. |

## W3 · согласование хранения

MOD-01 разрешает изменение конфигурации и проверяет tenant policy; MOD-03 единолично изменяет BotBinding и выполняет lifecycle под этой политикой. TX-01 координирует binding CAS, epoch, audit, idempotency и outbox одной локальной транзакцией. Секрет и внешний Telegram-эффект за пределами SQL commit. Слово ownership для MOD-01 означает полномочие tenant, а физический authoritative writer BotBinding — MOD-03. [Срез данных Stream 3](https://github.com/Burn2288/Genezis-Platform/blob/f771fb40b98c79b986659e4ef2fff26c29bc6081/docs/d2/v1/09_DATA.md)

## Continuation 01 · операционное и физическое владение

Сверка 113 операций на 9e73ab718a0baf8576f64db90a4c05e3d8ce2a57 уточняет семейную карту. CR-01 binding mutation имеет admission owner MOD-01, запись BotBinding изменяет только MOD-03 через порт в общей транзакции. CR-01.binding.read.v1 принадлежит MOD-03. CR-10.operation.list.v1 — MOD-07 как проекция; остальные operation actions — MOD-06. CR-10.diagnostics.read.v1 координирует MOD-06, а аудит/projection читает через MOD-07. CR-12.owner.transfer.v1 и accept — MOD-01; team/capability — MOD-02.

CR-17.registry.register.v1 и dispatch.v1 имеют координирующего owner MOD-06, как в текущем каталоге. MOD-08 владеет форматом/валидацией descriptor и transport mapping; MOD-06 — зарегистрированным manifest и execution UnitOfWork. Регистрация проходит валидатор MOD-08 и общий authorization MOD-02. Предыдущая семейная строка MOD-08 означает владельца интерфейса, а не второго владельца registration state.

[Покомандный срез](evidence/streams/stream-1/CURRENT_OPERATION_OWNERSHIP.csv) сохраняет 113 точных ID и owner; семейная карта выше служит навигацией.

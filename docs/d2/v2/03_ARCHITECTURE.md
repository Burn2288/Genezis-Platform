# 03. Архитектура GENEZIS

**Действующая архитектура D2 R1.** Rust modular monolith, CORE FIRST и десять логических модулей сохраняются. Целевой backend опирается на один PostgreSQL primary. Источник принятых по делегации решений и их области — [реестр решений](02_DECISIONS.md). Поля, полномочия и автоматы определяют [контракты](08_CONTRACTS.md), [данные](09_DATA.md), [доставка](10_DELIVERY_STATES.md), [Registry](11_TELEGRAM_REGISTRY.md) и [Auth/Privacy](12_AUTH_PRIVACY.md).

## 1. Топология и состав

Один Cargo workspace, один выпуск backend для Linux x86-64, одна authoritative product PostgreSQL база. Независимая custody authority и её external_cold records находятся за отдельной эксплуатационной границей и не входят в product snapshot. Composition root одного backend executable подключает HTTP, Telegram ingress, Registry и executor. Ingress принимает команды и устойчиво фиксирует вход, worker исполняет намерения, совместный профиль обслуживает обе роли. При разделении процессов на них распространяются общая схема БД, один release ID, один config contract и одинаковые границы авторизации и reconciliation. Отдельный broker и отдельные deployment для MOD-01…10 не входят в целевую топологию.

Mini App — статический артефакт MOD-09, подключаемый после независимой приёмки Core. В браузер поступают разрешённые DTO и публичный frontend bundle. MOD-03 разрешает версионный BYOB secret reference внутри доверенного адаптера. Секреты custody и БД хранятся за отдельной границей разрешения. Browser bundle, диагностика и доменные handlers получают только пригодные для их области сведения.

### 1.1. Контракт артефактов

| Артефакт / владелец | Вход | Выход и следующий потребитель |
| --- | --- | --- |
| Исходная ревизия / release engineering | Допущенная будущая реализация target workspace, одинаковый Git commit/tree для Core, Mini App и схем; закреплённые toolchains и транзитивные locks | Clean checkout, проверенный на tracked changes и соответствие dependency/release policy. Этим checkout питаются обе сборки. |
| Backend / Core release | Workspace `apps/core`, domain+adapter layers, transport contracts, versioned migrations и lockfile принятого toolchain | Linux x86-64 executable одной версии для ingress и worker, target Linux/container delivery, digest артефакта. Совместимость с schema revision объявляется в метаданных выпуска. |
| Mini App / MOD-09 | `apps/mini-app`, закреплённый frontend toolchain/lockfile, статические ассеты и публичные контракты Core, locale catalog MOD-10 | Статический bundle с собственным digest. Его entry и immutable assets публикуются в одном выпуске; runtime принимает только совместимую пару API/bundle. Входы сборки полностью публичны. |
| Миграции / MOD-06 + владелец БД | Упорядоченные SQL revisions из исходной ревизии, schema checksums, ожидаемая и целевая ревизии | Миграция ведёт журнал применённых ревизий и checksums. Процесс runtime проверяет совместимость и готовность схемы. Применение миграции — отдельное действие release, выполняемое уполномоченной ролью. |
| Конфигурация и secret reference / эксплуатация | Версионированная схема и конкретный launch profile, типизированные deployment inputs, secret refs с границами доступа | Проверенная runtime config; значения refs доступны только заявленному потребителю. Подлинные назначения людей, домены, секреты, инфраструктура и подтверждённая смета заполняются на установленном deployment gate. |
| Release manifest / release engineering | Commit/tree, toolchain и lock digests, backend/bundle digests, manifests migration checksums, config/schema compatibility | Неизменяемый набор происхождения и заявленной совместимости для synthetic boot, upgrade, readiness и rollback. Реальные digest вычисляются будущей сборкой из фактических байтов. |

Каноническое описание команд, названий файлов, lock generation/check, frontend serving, precedence конфигурации, resolver, мигратора, HTTP health/readiness и exit semantics ведёт [эксплуатационный пакет](14_OPERATIONS.md). Архитектурная проверка D2-A09 проходит по цепочке: clean checkout → проверка идентичности build inputs → два артефакта и release manifest → synthetic config с изолированным хранилищем и запрещённым live egress → мигратор → startup и readiness → upgrade и rollback на совместимый выпуск. Каждое пересечение границы передаёт release ID/schema revision, а на ошибке совместимости affected admission остаётся закрытым. Успешный старт, измерения и rollback требуют будущего запуска.

## 2. Владелец записей, операций и границ

| Историческая граница | Логическая Rust-граница | Авторитетные записи и действия | Разрешённые входы и выходы |
| --- | --- | --- | --- |
| MOD-01 Tenant Core | tenant_core | Tenant, Community, TelegramResource, политика допустимости привязки бота к tenant и права конфигурации проекта. Управляет register/bind/rotate/disconnect/transfer и effective entitlements/quotas tenant в принятой области. | Публикует TenantScope и EntitlementSnapshot. Запрашивает у MOD-03 evidence о bot/resource, BindingSnapshot и staged credential reference через coordinator. |
| MOD-02 Identity/Auth | identity_auth | InternalIdentity, ProviderBinding, TenantSubjectBinding, Profile, HandleReservation, Session, Challenge, StepUpProof, scoped Grant на действия команды, Approval, OP/JIT, security/revocation epoch. Участвует в replay и удалении собственных записей. | Trusted session verification, ScopedSubject, current PDP, proof-consume и JIT ports. Принимает проверенные наблюдения MOD-03 через Core. Выдаёт минимальный профиль только для разрешённой аудитории. |
| MOD-03 Telegram adapter и custody | telegram_adapter | Проверка Telegram ingress/session evidence и текущих прав, TelegramMembershipObservation, дедуп-идентификаторы транспорта, BotBinding, его lifecycle, исключительная активная привязка, binding/credential epochs, staged secret refs и связь refs с binding epoch. Внешний Telegram send и разбор reply. | Принимает inbound Telegram и передаёт нормализованное наблюдение durable inbox MOD-06. Принимает только scoped, fenced, single-attempt dispatch permit от MOD-06. Никогда не принимает клиентскую команду как приказ Telegram. |
| MOD-04 Community Management и tickets | community_management | OnboardingPolicy/version, OnboardingSubmission, CommunityMembership, наблюдаемая атрибуция, server campaign и self-report как отдельные записи, AccessRequest, AccessGrant, SupportTicket, сообщения и appointments. Настройка локали сообщества и scoped пользовательские предпочтения хранятся с владельцем соответствующего aggregate. | Обрабатывает формы, права участия, рассмотрение, обращения и апелляции. Через проверенный port получает ресурс, external observation и scoped entitlement. Передаёт доменные события и разрешённые intent в MOD-06. |
| MOD-05 Rule Engine | rule_engine | RuleSpec/version, публикация и kill switch, ModerationCase и ModerationRestriction по самостоятельным причинам. Дескрипторы из фиксированного набора predicates и actions. | Оценивает проверенное scoped событие и bounded causal context. Владеет измерением bounded signal anti-flood и scoped состоянием окна согласно RuleSpec и DDL. Возвращает complete plan. Применение плана проходит Registry, бюджет и эффекты MOD-06. Preview использует ту же семантику и не меняет durable state. |
| MOD-06 Event Processing | event_processing | Durable inbox/outbox, Offset/Dedup, причинная квота исполнения, Operation, OperationAttempt, Lease/Fence, correlation и результат. Владеет доставкой и retry/reconciliation. | Принимает typed event/intent от владельцев. Владеет активным Registry, execution UnitOfWork и effect gate. Вызывает только закрытые порты внешних адаптеров. Подтверждённые наблюдения возвращает модулю-владельцу для изменения domain state. |
| MOD-07 Redacted Audit | redacted_audit | Append-only AuditEvent с redacted decision/effect references, DiagnosticProjection, checkpoints. | Запись минимального обязательного аудита в той же транзакции. Scoped read после PDP, с JIT при применимости. Projection rebuild из разрешённых событий и актуальных privacy guards. |
| MOD-08 API DTO | api_contracts | Версионированные схемы, Command Registry descriptor/transport binding, validated selector, typed errors. Transport admission принимает команды. Активный Registry и выполнение принадлежат MOD-06. | Нормализует вход, строит server context через MOD-01/02/03, выполняет admission и вызывает handler, которому Registry выдаёт только заявленные порты. HTTP/Telegram route один и тот же policy entry. |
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

Feature handlers не получают transport client, runtime secrets, необработанный ingress, общий transaction connection или право выдавать capability. Разрешение на SQL-операцию обеспечивается закрытым storage implementation и статически заданными портами. Защита tenant-owned записей включает composite tenant FK/unique constraints и проверяемые storage queries с обязательным tenant predicate. Браузерные селекторы не участвуют в выборе tenant вне повторной проверки ResolveScope. OP identity и JIT не наследуют полномочия tenant.

## 4. Транзакционные границы

У каждой команды один business owner. Координатор передаёт указанным владельцам scoped доступ к одной SQL-транзакции по объявленному atomic set. Каждый владелец пишет только свои таблицы и получает typed input. Ни один такой set не удерживается во время сетевого вызова.

| Atomic set | Участвующие владельцы | Единый результат commit |
| --- | --- | --- |
| Приём мутации | MOD-08 admission → business owner + MOD-02 proof + MOD-06 dedup/outbox + MOD-07 audit | Проверенные authoritative epoch и expected version; reservation ключа идемпотентности; одноразовая связь proof с Operation или доменной мутацией; записи владельца; event/intent/Operation при необходимости; обязательный аудит. Ошибка откатывает набор целиком. |
| Изменение команды, owner, bot binding | MOD-01/MOD-02/MOD-03 + MOD-06/07 | Уникальность актуальной привязки, смена owner/binding/authorization epoch, отзыв старой области, событие и аудит. Создание staged credential и проверка Telegram происходят отдельно. Активируется только уже проверенная версия. Неиспользованный staged ref подлежит очистке. |
| Onboarding и запрос доступа | MOD-04 + MOD-06/07 | Submission хранит версии правил и формы. Решение заявки проверяет одну ожидаемую версию, создаёт/меняет scoped grant и фиксирует намерение сверить внешнее участие при необходимости. |
| Публикация/запуск правила | MOD-05 + MOD-06/07 | Публикация создаёт одну неизменяемую версию и переключает active pointer. EXECUTE до interpreter резервирует durable compute upper bound; успешное completion после compute сохраняет полный план и атомарно резервирует action/event quota. Незавершённая evaluation durable intent не выдаёт. |
| Profile/Handle claim, release, delete | MOD-02 + MOD-06/07 | Authoritative unique claim или release, версия Profile, generation reservation и immediate withdrawal marker. Очистка проекций выполняется после commit и проверяет generation и актуальность запрета. |
| Приём Telegram наблюдения | MOD-03 + MOD-06 | Дедуп транспорта, scope/binding epoch и минимальный payload/pointer commit до подтверждения доставки. Нормализация, classification и application используют durable processing offset. Устаревшие epochs не открывают новый scoped эффект. |
| Подготовка попытки и закрытие | MOD-06 + MOD-07, текущие authoritative reads владельцев | Уникальная попытка с fence/epoch и audit подготовлена durable до I/O. Позднее подтверждение либо новый observation сохраняются отдельной транзакцией. Устаревший fence не меняет текущую Operation. |

Конкуренцию регулируют unique keys и CAS по ожидаемой версии, блокировка рядов для cross-record инвариантов и quota counter. Порядок блокировок внутри атомарного набора фиксируется storage pack по scope, владельцу и ID. Transaction retry допустим до отправки при повторной валидации. Один semantic idempotency key связывается с одним payload и исходным результатом. Повтор возвращает только актуально разрешённую видимость результата, после отзыва scope — общий отказ. Доменный apply публикует версию aggregate, consumer дедуплицирует событие по producer/event ID; пропуски версий приводят к retry/rebuild по принадлежащей происхождению проекции.

## 5. Жизненный цикл эффекта и восстановление

1. Registry собирает доверенные descriptors до приёма запросов, отклоняет конфликт и оставляет неизвестные операции за пределами dispatch. Диспетчер проверяет размер, версию и схему, восстанавливает trusted scope, проверяет capability, assurance/approval/JIT, идемпотентность и ожидаемую версию.
2. Business owner фиксирует локальный факт или меняет локальное решение и ставит Operation с намерением внешнего эффекта. UI отдельно получает локальный исход и внешний статус.
3. Worker берёт lease с возрастающим fence. Перед выдачей dispatch permit сверяются scope, право на действие, binding/session/policy epochs, proof, версия RuleSpec и kill switch, действующие ограничения, права бота, TTL и пригодность стейта для повтора. При отзыве до выдачи permit прекращается неотправленная попытка. Возможная прежняя отправка остаётся UNKNOWN. Если gate нельзя подтвердить, новый внешний вызов не начинается.
4. Только MOD-03 выполняет Telegram I/O. Durably записанная подготовка и результат не делают отправку частью SQL-транзакции. Между последней проверкой и внешним принятием возможна гонка отзыва. Локальный fence останавливает новые попытки и запись устаревшего результата, но не отзывает уже отправленный Telegram запрос. В этой границе применяется сверка и при необходимости отдельное безопасное компенсирующее решение.
5. При однозначном ответе сохраняются outcome и источник. Если транспорт, процесс или хранилище теряют подтверждение после потенциальной отправки, следующая обработка переводит результат в UNKNOWN и пытается сверить внешнее состояние по документированному наблюдению. Неидемпотентное действие с неподтверждённым исходом не исполняется вслепую. Для просроченного lease с возможной отправкой повышение fence даёт право на сверку, а не на повторную отправку.
6. При восстановлении из backup ingress и dispatch стартуют закрытыми. Сначала применяются актуальные watermarks удаления/отзыва, затем сверяются active binding epochs, owned scopes, checkpoint журнала и незавершённые попытки. Проекции строятся заново с проверкой видимости и поколения. До разрешения расхождений чувствительные операции остаются остановленными. Исторический replay воспроизводит факты в проекцию, но не создаёт внешние эффекты либо право доступа сам по себе.

Обязательная диагностика содержит correlation, owner/module, действие и класс результата. Credentials, raw initData, ответы анкеты, содержание тикета и данные скрытого профиля не попадают в общую диагностику. Tickets и JIT связывают разрешённые ссылки на redacted evidence с конкретным кейсом.

## 6. Маршрутизация контрактов

Источник точного operation ID, admission owner и descriptor — [COMMAND_CATALOG](COMMAND_CATALOG.json). Источник физического writer и ключей — [DATA_DICTIONARY](DATA_DICTIONARY.csv), а разрешённых sync/transaction интерфейсов — [INTERNAL_PROTOCOLS](INTERNAL_PROTOCOLS.json). Семейства CR задают навигацию; для каждого вызова проверяется конкретный дочерний контракт. В одном вызове могут участвовать admission owner, отдельный writer агрегата и координатор доставки. Каждый сохраняет собственную ответственность.

| Контуры | Владелец допуска и authoritative writer |
| --- | --- |
| CR-01 проект, ресурсы и привязка | MOD-01 управляет проектом и отвечает за допуск binding mutations. MOD-03 единственный writer BotBinding, эксклюзивности, lifecycle и epochs. Чтение binding — MOD-03. TX-01 связывает CAS, epochs, audit, idempotency и outbox в одном SQL commit. |
| CR-02, CR-12, CR-14…16 identity, команда и auth | MOD-02. Transfer/accept owner относится к MOD-01. MOD-03 даёт verification evidence для Telegram audience. |
| CR-03…08, CR-11, CR-13 Community, onboarding, access, support | MOD-04. MOD-03 поставляет разрешённые внешние наблюдения. MOD-07 владеет redacted diagnostic projection обращения. |
| CR-09, CR-18 RuleSpec и bounded evaluation | MOD-05. MOD-06 владеет durable causal quota и доставкой принятых intents. |
| CR-10 операция и диагностика | MOD-06 владеет Operation и попыткой, координирует diagnostics read через MOD-07. Operation list принадлежит MOD-07 как проекция. |
| CR-17 Registry | MOD-06 владеет регистрацией, активным manifest и execution UnitOfWork. MOD-08 владеет форматом/валидацией descriptors и transport mapping. MOD-02 выполняет общую авторизацию. |

## 7. Эксплуатационная граница

Принятая ревизия задаёт ежедневную зашифрованную копию в 00:00 UTC и хранение 30 суток. RPO ≤24 ч по последней пригодной копии. Поддержка работает понедельник–пятница 07:00–15:00 UTC, интервал включает начало и исключает конец. RTO ≤4 рабочих часов этого окна измеряется до завершения reconciliation по принятому runbook. Готовность зависит от проверенного восстановления и применения текущих privacy/revocation watermarks. Типизированные deployment inputs и полная семантика инцидента закреплены в [эксплуатационном пакете](14_OPERATIONS.md).

Происхождение границ MOD-01…10, принятый CORE FIRST и основание R1 сохраняются в [D1 v2 Core](../../d1/v2/08_CORE_AND_API_CONTRACTS.md) и [аудите D2 R1](../../auditor/D2-REVIEW-2026-11-28-R1/AUDIT_REPORT.md). Стратегия и границы использования исторического кода закреплены в [ADR Core](decisions/CORE-STRATEGY.md).

## CE-R1-EVAL-01 · действующий протокол

До interpreter EXECUTE создаёт durable fenced reservation верхней границы10000 compute units при root100000. Active evaluation key не запускается повторно. Штатное completion переводит hold в measured debit и возвращает только доказанно неиспользованный остаток. После compute целый action<=8/event<=32 plan резервируется и фиксируется атомарно с outbox. Ambiguous crash списывает весь upper bound, даёт STOPPED и запрещает automatic rerun; late fence отклоняется. PREVIEW не создаёт runtime root/outbox. Численные пределы не повышены. [Полный ADR](https://github.com/Burn2288/Genezis-Platform/blob/784eee09b69491c995af8999cef5b4540f735212/docs/d2/v2/decisions/CE-R1-EVAL-01.md). MOD-05 исполняет только выданный reserve, MOD-06 владеет reservation/lease/fence и commit, MOD-07 audit.

## Operational inventory внутри MOD01…10

Operational records образуют дополнительный deployment-scoped inventory, не одиннадцатый модуль. MOD-06 владеет Phase0Installer/MigrationCoordinator: SchemaMigration, BootstrapMetadata, InstallationPermitConsumption и ProcessConfigApplication через фиксированные порты install/migrate/apply-process-state. MOD-01 ConfigController владеет ConfigRevision/ActiveConfig через config-propose/apply/status ports; проверка authority MOD-02, redacted ConfigAudit writer MOD-07 участвует в той же transaction. MOD-03 KeyCustodian владеет CryptoKeyGeneration и внешним CUSTODY-LEDGER-1 через reserve/encrypt/seal/retire ports; MOD-06 EncryptionCoordinator координирует, но не пишет чужие таблицы напрямую. Secret bytes за пределами SQL records. Эти operational records дополняют исчерпывающий product inventory S3 с явным scope deployment и отдельными правами.

Artifact graph: installer input — release manifest/config plus independent installation trust/permit and separate mounted installer DB ref; migration получает только installer authority; serve/controller использует runtime database_ref и никогда installer role. После READY отключение installer не меняет runtime config digest. Точные CLI/codec/permissions определяет S4 OPERATIONAL_STORAGE/BUILD_RUN_CONFIG. При отсутствующем typed locator миграции переход в READY запрещён до уточнения интерфейса.

Manifest2 transport /v2/contracts и declared Registry ports сохраняются для public product operations. Installation CLI не является неограниченным public handler и не присваивает tenant права. Nonce uniqueness не является вероятностным claim: durable allocation before encryption и restore key rotation обязательны.

## CE-R1-16 · согласованный custody baseline

Канонический custody baseline выбран главным инженером по делегации: два Registry child CR-01.custody.intake.v1 и CR-01.custody.status.v1, POST /v2/contracts/{child}, manifest2. SECRET_INTAKE — bounded nonlogging body boundary; generic handlers не принимают raw token. MOD03 — единственный writer restricted domain ciphertext schema в той же authoritative PostgreSQL DB. До getMe сохраняется encrypted PENDING, original_request_id и безопасный статус; getMe вне SQL проверяет только bot identity, затем VERIFIED receipt. Binding stage/rotation потребляют purpose-bound receipt CAS атомарно с binding/epoch/audit/outbox, не обращаясь к provider внутри SQL. Статус восстанавливает исход неизвестного ответа без повторной передачи token.

CUSTODY-LEDGER-1 — независимая current nonce/key-generation/revocation authority за пределами SQL snapshot и SQL transaction. Только custodian ReserveNonce/Encrypt/Seal с current generation/fence; KEK WRAP_ONLY, PRODUCT_DEK не выходит в приложение. Domain ciphertext и receipt могут участвовать в локальной SQL transaction, внешний reserve/seal не участвует и требует orphan reconciliation. Отдельная custody DB S4 хранит journal/wrapped DEK, а не альтернативный product token payload. S4 post-getMe-first и отдельные AD routes superseded этим выбранным intake. Реальные refs/instance/keys остаются typed deployment inputs.

## Operational inventory revision · 2bf8cbb

S4 inventory содержит8 application operational tables, S3-owned custody_nonce_counter projection, внешние custody tables/typed signed records и остальные operational types по OPERATIONAL_INVENTORY. Число типов17 не равно числу SQL tables и не вводит модуль. NonceAllocation как второй SQL allocator удалён. custody_nonce_counter — только подписанная проекция external highwatermark, never allocation authority. Единственный allocation writer — MOD03 custodian CUSTODY-LEDGER-1, координатор MOD06 обращается через fixed ports.

До исполнения любого candidate binary/SQL installed trusted verifier из independently provisioned host baseline проверяет signed ReleaseAuthorization, внешнюю immutable release-trust registry и реальные manifest/plan/phase0 bytes. Candidate bundle не поставляет trust root или verifier authority. Installation-trust отдельно удостоверяет InstallationIssuer/permit; release-trust удостоверяет ReleaseSigner/deployment/channel. После initial phase0/migration READY последующий upgrade/rollback требует свежую release authorization/full plan и maintenance authority, не старый file hash. RELEASE_TRUST §Exact digest and plan является нормой pre-execution admission.

## Отдельный OP control plane · OP-ENTRY-V1

Один выбранный backend artifact имеет отдельный режим `op serve`, listener/origin/TLS и OP_AUTH Registry lane `/v2/op/contracts/{exact child}` manifest2. Список берётся из опубликованного OP_CONTRACTS, не жёсткого denominator. Tenant ingress/worker можно остановить для product migration, сохранив OP process; product process_mode не открывает скрытый OP listener. OP compatibility gate — op_auth_schema_version1, current trust/head/audit/primary DB, не временно несовместимая product schema.

MOD02 owns separate OpPrincipal/Factor/Challenge/AuthRequest/AssertionUse/Session/Proof/Case/Jit/Approval/MutationReceipt via fixed owner ports; MOD07 owns OpAudit; MOD06 owns signed OpSchemaMeta installation and guarded OpExecutionReceipt migration UOW. MOD03 owns independent external OpAnchorPin/AuthorityHead/TrustRevision custody ports. Ни один Op record не alias TenantSubjectBinding, tenant Session, CapabilityGrant или tenant StepUpProof. OP_DEPLOYMENT scope остаётся отдельным, generic TENANT/GLOBAL_OWNER union не расширяется. Registry descriptor validates exact OP_AUTH child, origin and actor realm; no arbitrary handler/SQL execution.

Pre-enrolled external FIDO2 provider supplies typed signed nonce/audience/deployment/RP/UV assertion via fixed authenticated register/status/fetch; provider client/broker keys/roster/root anchors independently provisioned typed inputs. Two OpTrustAuthority signatures against immutable external pin import trust; install/release/tenant identities не являются этой authority. Local login imports principal+factor+session under challenge/assertion uniqueness/audit receipt transaction. Каждая protected step имеет новый exact proof; независимый authorizer grants JIT, а auth-fd только переносит private handle/selectors, не выдаёт grant.

Local op_private и schema_migrations/product SQL используют одну primary PG transaction domain для атомарного proof/DDL/receipt. External OP trust head находится вне product snapshots. Поэтому остановка product processes не означает недоступность primary DB: OP может работать в первом случае и fail-closed во втором. Primary DB outage блокирует local login/case/JIT/audit; current external authority alone не заменяет потерянные session/proof records. После восстановления current external auth_generation/revocations применяются до reopening и отбрасывают restored sessions. Полномочия cold restore задаёт отдельная текущая норма COLD-RESTORE-V1 ниже; она не использует недоступные локальные OP records.

[OP source](https://github.com/Burn2288/Genezis-Platform/blob/cd4096ba08bf4c8bb325a7682feb438eb55160f8/docs/d2/v2/OP_SECURITY.md) · [Records/DDL](https://github.com/Burn2288/Genezis-Platform/blob/cd4096ba08bf4c8bb325a7682feb438eb55160f8/docs/d2/v2/OP_STORAGE.md) · [S3 integration delta](https://github.com/Burn2288/Genezis-Platform/blob/cd4096ba08bf4c8bb325a7682feb438eb55160f8/docs/d2/v2/OP_S3_DELTA.md)

## Cold restore source disposition

OP-RECOVERY-01 замкнут отдельным cold-only controller из surviving custody, без local OP prerequisite. MOD03 владеет external_cold trust/control/lease authority через фиксированные custodian ports, MOD02 проверяет отдельные external FIDO2 recovery proofs, MOD06 выполняет fenced fixed target restore coordinator, MOD07 redacted receipt audit. Target SQL marker и external receipt — разные commits с exact readback, UNKNOWN не публикуется. FINALIZE/ready.ack закрывают generation/privacy/consumer barrier. Это deployment recovery в существующих десяти модулях, не новый продуктовый logical module.

[Полный source](https://github.com/Burn2288/Genezis-Platform/blob/b32429d07bd99ed9bd5a1184bd885f2258651f5c/docs/d2/v2/COLD_RESTORE.md) · [Peer review](evidence/r1/stream-1/COLD_RECOVERY_PEER_REVIEW.md). Прежний текст о pending cold authorization заменён этой нормой. Published S3 d8cd637 прочитан в завершающей сверке ниже; точные оставшиеся canonical dependencies перечислены там.

## Завершающая сверка Resource/OP/cold · S3 d8cd637 / S4 34f4a80

Точные source refs, counterexamples и границы — [личный final peer readback](evidence/r1/stream-1/FINAL_ARCHITECTURE_PEER_REVIEW.md). Эта секция уточняет действующие owner/ready rules; числа в исторических inventory sections обозначают прежние source cuts.

MOD01 создаёт logical PRIMARY Resource STAGED/UNVERIFIED_TELEGRAM/null chat/control вместе с project preparation без существующего token/control/custody. FIRST_OWNER активирует Tenant независимо от application BotBinding; verified platform ProviderBinding actor остаётся отдельным prerequisite. resource.control.verify CANDIDATE_TOKEN: isolated ephemeral token→T0 Attempt/proof receipt→MOD03 four bounded reads→fenced T1 Evidence/ACTIVE Resource. Candidate не сохраняется ciphertext и не превращается в custody автоматически. После fresh evidence ordinary custody intake получает отдельно переданный token; getMe bot должен совпасть. getMe не удостоверяет власть человека.

resource.register создаёт SECONDARY в том же Tenant/Community, CAS Community.version и serialized stock всех STAGED/ACTIVE/DISABLED под Tenant lock/current signed resources_per_tenant entitlement. Finite FREE1 не допускает R2 без законного изменения entitlement. Только TENANT-wide binding.manage; R1 grant недостаточен. EXISTING_BINDING exact ACTIVE same-tenant/version/epochs позволяет проверить R2 и добавить уникальный BindingResource; unchanged BotBinding version, no new owner grant/Tenant/Community/membership/policy/OwnerTransfer. MOD01 — Resource/Attempt/Evidence writer; MOD03 — provider observation/BotBinding/custody writer; MOD02 — authority; MOD06 — UOW; MOD07 — audit.

Product Registry сохраняет `/v2/contracts` manifest2. Два exact SECRET_INTAKE child имеют разные policies: custody.intake выдаёт sealed_handler_input с encrypted pending; resource.control.verify выдаёт только ephemeral handle для bounded read-only verification. Ни один normal handler не видит raw token. Deprecated only-custody lane/count text в S3 требует точного согласования (DEP-SECRET-LANE), не расширения arbitrary registration.

Canonical S3 OP10 — OP_DEPLOYMENT/OP_AUTH `/v2/op/contracts`, private origin/session/records, upstream ports/inventory. Четыре existing tenant-case JIT child имеют OP_CASE actor adapter и явный operational OpPrincipal join; TENANT/GLOBAL_OWNER остаются target scopes, не OP role. MOD07 trusted case assignment, fresh provider proof/independent approver и current external head обязательны; deployment ConfigMigrate не создаёт tenant authority. Signed ConfigApply/initial installation config через MOD06.config.entitlement.publish.v1 является точным source Plan/default/manual publication; bundle ref+digest в config не создают циклический digest или client plan setter.

Readiness принимает точный S4 34f genesis branch: NORMAL/fence0/no case/no lease при независимых trust/config/schema/current-head gates не требует несуществующий restore ACK. После любого lease/fence>=1 NORMAL сохраняет completed case и exact current-generation target ACK. REOPEN_PENDING требует нового target invalidation/privacy/sealed consumer/UNKNOWN barrier ACK. Head/control mirror обновляется в одной внешней custody transaction; product backup не сбрасывает history/fence. Lease.case_version — immutable issuance snapshot; progress CAS отдельно. Canonical S3 безусловный ACK текст — DEP-GENESIS до переноса уже опубликованного S4 delta. Полный cold review не повторён и не расширен на потерю самой custody authority.

Все105accepted функций,10modules иCORE FIRST сохранены. Source-level updates не означают runtime/SQL/crypto/visual execution, приёмку или freeze. Полный105feature/15cleanroom disposition содержит дополнительные dependencies вне14central cases; unresolved requirements не исключены из scope.

## D2-RESUME-01 — только затронутые маршруты

S1 source base7000614147ee37b1b3ea297880a5f8a4b232acf3/tree b5c3be19cf5bfc235b4940d45354f15fb871f20e; прежний bounded review7afde5e сохранён и не перезапускается. Действующий общий остаток DOC-P01…P08 находится только в CORRECTION_MAP (chief sole editor). [S1 affected edges](evidence/r1/stream-1/RESUME_ARCHITECTURE_EDGES.json) связывают accepted function→component→input/output→dependency→finite criterion по DOC-P03/P04/P05/P07; это не новый общий backlog.

BUILD_RUN_CONFIG §7 задаёт clean empty-primary install/migrate/privilege handover→actual bootstrap/control→same-tenant R2→restart→upgrade/rollback→cold путь. Seeded domain harness явно условный. Точная bootstrap TELEGRAM receipt/ProviderBinding до ACTIVE application binding и private OP_CASE readers ожидают semantic source S4/canonical S3: раннее утверждение d8 о готовом platform prerequisite само не закрывает DOC-P01/P02. Immutable source refs и интерфейсный delta — [RESUME_INTERFACE_DELTA](evidence/r1/stream-1/RESUME_INTERFACE_DELTA.json).

Product drain выключает ingress/worker/all; independent compatible op serve сохраняется при доступном primary. Primary loss требует cold authority вне local op_private; target marker и external receipt не образуют распределённый commit. Signed release authorization проверяет independently installed verifier до запуска candidate. Config/static activation и host pointer switch не присваивают новый module или tenant right. Все OP/config схемы и inventories меняет S4, common product wires — S3; S1 не расширяет closed auth codec текстовым предположением.

OPS-DAILY-UTC-1,3000RUB boundary,10logical modules иCORE FIRST сохранены. Local document updates не равны окончательному readback интегрированного source; требуется предоставленный chief exact SHA/paths. Runtime/live/SQL/crypto NOT_RUN, achieved levels NONE; source qualification остальных функций не возобновлялась.

## S4 actual source673a987 — bootstrap/readiness readback

DOC-P01 now has a published S4 semantic producer: independently provisioned policy/client/origin → nonce-bound RS256/profile.id verification → candidate identity reservation → scoped installed nomination issuer/reviewer assignment → private bind → existing restricted-session root's atomic consume. BUILD_RUN_CONFIG/14_OPERATIONS/OPERATIONAL_STORAGE include required policy ref/digest and exact genesis/post-cold predicate. No application binding/seed/token inference or new S1 security authority. S3 canonical source/caller/schema/UOW inclusion still requires actual readback.

DOC-P02 S4 defines exact private OP_CASE CR-14.assurance.jit.read.v1 and CR-10.op.case.diagnostics.read.v1; status is own assigned case/current source and can precede ACTIVE JIT. Diagnostics additionally needs actual ACTIVE product grant/APPROVED approval/source chains, both approved subsets/current privacy/audit, never deployment ConfigRead or empty-resource wildcard. Existing owner reads remain. S1 does not implement or broaden these private schemas.

S4 actual source still leaves exact config nonmigration native codec, inventory op-auth projection and release-switch authority/receipt requests open; no blanket closure from new bootstrap/cold publication. Source hashes/dispositions and requested next inputs are in own RESUME_S4_ACTUAL_READBACK.json. OPS-DAILY-UTC-1/3000RUB/CORE FIRST remain unchanged, runtime NOT_RUN.

## Actual S4 native interface closure — f8db843

S1-CONFIG-AUTH: actual CONFIG-NATIVE-V1 now binds five native ports to closed request/FD/result and existing current OP case/JIT/independent approval/proof, current config/schema/release and safe mutation receipt replay. STATIC activation has its own fresh ACTIVATE admission; ConfigMigrate legacy arm remains unchanged. S1-PROCESS-MODE: S4 inventory now matches existing op-auth DDL/schema and records the accepted campaign mapping without competing Config authority. S1-RELEASE-SWITCH: existing ConfigApply RELEASE_SWITCH uses bounded fixed host prepare/execute/status with monotonic single-file pointer CAS and durable journal; evidence-only SQL confirm is not SQL-host atomicity. Both manifests must support current schema; use a bridge-compatible release before an otherwise incompatible migration. UNKNOWN retains host reservation/product stop. BUILD_RUN_CONFIG/OPERATIONAL_STORAGE/14_OPERATIONS now include these actual mappings directly.

These are current source-level resolutions of the three scoped requests, not independent runtime evidence or overall READY. Actual common source110ad669 bootstrap/OP_CASE/readiness inclusion is read back only on affected owner edges; S3 full fixtures and reverse S4 review are distinct remaining checks. Ten modules/CORE FIRST and accepted105 functions unchanged; no child agent/session was used.

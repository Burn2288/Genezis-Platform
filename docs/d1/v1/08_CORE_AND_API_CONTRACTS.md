# 08. Core и API-контракты

**S3-04 · проект D1 · PROPOSED.** Очередность CORE FIRST. Mini App вызывает контракты Core, которые также применяются к командам через другие разрешённые поверхности. Rust modular monolith остаётся архитектурным ориентиром. Выбор хранилища, транспортного API и топологии зависит от сверки принятых ADR.

## 1. Владение данными и направления вызовов

Это логическая карта проектируемого среза. Кодовые границы задают интерфейсы владения и разрешённые связи. Проекции для чтения не получают права менять первичные записи.

| Контур | Единственный логический владелец записи | Вход и результат |
| --- | --- | --- |
| Управление проектом и ресурсами | Tenant scope, Community scope, Resource binding, BYOB binding, epoch привязки | Проверенная команда владельца → подготовленная или активная конфигурация и событие смены версии |
| Identity | InternalIdentity, ProviderBinding, TenantSubjectBinding, optional Profile/Handle | Проверенный provider context → scoped subject; при смене bot audience проверка выполняется заново |
| Authorization | Назначения ролей и capabilities, revocation/version | Actor + action + resource + текущие ограничения → allow/deny и версия политики |
| Onboarding | CommunityMembership, версия правил и анкеты, OnboardingSubmission, наблюдаемый контекст и отдельный самоотчёт | Scoped submission → версия, факт завершения, условия для дальнейшего решения |
| Участие и допуски | AccessRequest/Grant | Решение с версией → локальное решение, целевой допуск и при необходимости запрос Operation |
| Модерация | RuleSpec, ModerationRestriction по источникам причин | Наблюдаемое событие или операторская команда → решение, изменение ограничения и намерение сверить Telegram |
| Telegram gateway | Inbox входящих наблюдений, TelegramMembershipObservation с происхождением и coverage | Проверенный update → наблюдение; запрошенный эффект остаётся отдельной Operation |
| Исполнение | Operation, outbox, попытки и доказательства подтверждения | Разрешённое намерение → попытка, известный исход либо UNKNOWN |
| Support | Ticket, review, назначение и состояние | Обращение либо пересмотр → scoped ticket и ссылка на допустимые диагностические сведения |
| Audit/проекции | Аудит действий, redacted diagnostics, представления для чтения | События владельцев → проекции с датой актуальности и безопасными ссылками |

Проектный адаптер Telegram хранит ссылку на секрет BYOB в отдельном секретном контуре и выбирает его по текущей привязке. Клиентский контекст, read-model и журнал не становятся источником полномочий. У Community, Resource и Tenant отдельные идентификаторы. Пока Q-01 открыт, новый управляемый scope получает собственное оформление и набор прав. Для Q-12 допустимый повторный subject связывается только после подтверждения нового bot audience и по узкой цели, без выдачи перечня чужих членств и без обязательного Profile/Handle.

### Соответствие историческим границам

Публичный реестр аудитора относит MOD-01…MOD-10 к SRC-12 (MODULE_BOUNDARIES), но перечисляет только диапазон. MOD-01, MOD-02, MOD-03, MOD-04, MOD-05, MOD-06, MOD-07, MOD-08, MOD-09 и MOD-10 имеют статус **MISSING_EVIDENCE** для точного сопоставления имени, владельца, интерфейса и зависимостей. Строки выше не присваивают исторические IDs. После получения проверенной производной сравнить для каждого ID владельца данных, разрешённые направления вызовов и scoped corrections, зарегистрировать расхождения и закрепить источник на commit.

SRC-10/11 сообщают о ранних std-only in-memory crates genesis-types, genesis-identity, genesis-tenant-core и genesis-foundation. Shared IDs/DTO, Identity, Tenancy и координация Core выше — направления сравнения по названиям, а не утверждение API crates. Сообщение о S1-B относится к in-process сценарию одной настройки. Durable store, сетевой API, Command Registry и runtime остаются предметом проверки. По публичному реестру сохраняются BYOB O-01, базовая модерация и tickets O-05, CORE FIRST и добровольный профиль. [Реестр аудитора, §§2, 4–5](../../auditor/D1-2026-11-27/SOURCE_REGISTER.md)

## 2. Общий конверт и доверие

- Команда имеет versioned contract ID, request ID, actor intent, ожидаемую версию изменяемого ресурса и ключ идемпотентности для мутации. Сервер вычисляет actor, tenant, bot audience, resource scope, role/capability, policy version и binding epoch. Идентификатор в URL выбирает цель для проверки.
- Ключ повтора ограничен tenant, actor, типом команды и целью. Повтор того же семантического payload возвращает сохранённый результат после повторной проверки видимости. Повтор ключа с другим payload даёт `IDEMPOTENCY_CONFLICT`. Конкурирующие разные команды используют optimistic concurrency по версии агрегата. Доверенный системный actor проходит отдельную capability-проверку.
- Результат команды различает подготовку локального решения и внешний эффект. Возвращаются актуальная локальная версия, безопасный результат и при необходимости `operation_id`. Общие ответы включают `UNAUTHENTICATED`, `FORBIDDEN` или одинаково оформленный `NOT_FOUND` для скрытого объекта, `VERSION_CONFLICT`, `INVALID_CONTEXT`, `EXPIRED`, `TEMPORARILY_UNAVAILABLE`. Клиент получает диагностический correlation ID без секретов.
- Событие включает event ID, contract/version, tenant and resource scope, aggregate/version, correlation/causation IDs и время регистрации. Provider observation дополнительно содержит источник, время наблюдения и scope привязки. Публичные диагностические проекции используют безопасные коды и минимальные scoped ссылки. Raw credentials, initData и ответы анкеты в них не попадают.
- Перед внешней отправкой перепроверяются actor capability, decision version, независимые ограничения, deadline, binding epoch и доступные факты о правах бота. Изменение между проверкой и отправкой остаётся возможным и ведёт к reconciliation.

## 3. Каталог контрактов

Имена условны, транспорт выбирается после восстановления Core. Во всех строках действуют общий конверт, область видимости и проверка версий.

| Contract ID / команда | Вход и серверная authority | Сохранённый итог, событие и частный отказ |
| --- | --- | --- |
| CR-01 RegisterProject / BindResource | Название проекта, ожидаемая версия, ссылка на предъявленный секрет или заявленный Resource, доказательства управления. Сервер проверяет создание или capability владельца, исключительную BYOB-привязку и фактические Telegram prerequisites | Проект и staged binding → `ProjectRegistered` / `BindingActivated` после подтверждения. `BINDING_CONFLICT`, `TELEGRAM_RIGHTS_UNCONFIRMED`; при неизвестности привязка ожидает проверки |
| CR-02 EstablishSession | Подписанный Telegram контекст или отдельно разрешённый доверенный вход, целевой Resource. Сервер выбирает ожидаемую bot audience по binding, валидирует подпись, свежесть и состояние контекста, переустанавливает scoped session | `SessionEstablished`, минимальный tenant subject. Для другой audience контекст отклоняется; подтверждённый бот-источник webhook и browser session являются разными основаниями |
| CR-03 GetCommunityHome | Community/Resource route; сервер разрешает публичное описание и затем формирует отдельно авторизованную персональную проекцию | Версии описания и правил, доступные действия, актуальность состояния. Отсутствие права на личную часть не раскрывает её существование |
| CR-04 StartOrResumeOnboarding | Scoped subject и целевой Resource; сервер проверяет доступную политику входа и текущую стадию | Возобновление той же попытки либо новая по явной политике; фиксированная версия анкеты и правил, `OnboardingStarted` |
| CR-05 SubmitSourceAnswer | Submission ID, expected version, версия анкеты, choice IDs и разрешённые поля. Сервер проверяет subject и доступные опции исходной редакции | `OnboardingSubmitted`; самоотчёт отдельно от observed invite/context и server-resolved campaign. Неизвестность сохраняется. Завершение формы не подтверждает membership |
| CR-06 RequestAccess | Вступление или дополнительный Resource, expected policy version. Сервер проверяет допустимый путь, scope и eligibility | `AccessRequested` с видом запроса и связями; повтор возвращает уже открытую заявку в той же области. Отказ `NOT_ELIGIBLE` |
| CR-07 DecideRequest | Request ID, expected version, решение, reason code. Сервер проверяет решающего и право owner override в своём scope; allow автоматического actor следует за утверждённой политикой | `AccessDecided` и при необходимости `OperationRequested`. Override — новое версионированное решение с причиной и ссылкой на прежнее; конфликтующие решения проигрывают CAS |
| CR-08 ChangeGrant | Grant ID/target, выдача, отзыв или expiry, expected version, причина. Сервер проверяет capability и границы выданного права | `GrantChanged`, отдельное пожелание и фактическая Telegram observation; отзыв блокирует старые queued effects. Эффективная санкция сохраняется |
| CR-09 PublishModerationPolicy | RuleSpec и expected version; сервер проверяет управление правилами и поддерживаемость каждой меры: scope, trigger, условия, исключения, приоритет, срок, уведомление, audit | `PolicyPublished`. Preview не вызывает эффекта. Откат публикует новую версию; SIMPLE/ADVANCED используют одну семантику. `UNSUPPORTED_EFFECT` при неподдерживаемом обещании |
| CR-10 GetOperationStatus | Operation ID; сервер ограничивает чтение scope и capability | State, reason, последнее подтверждение, актуальность и допустимое действие. UNKNOWN отображается до разрешения неопределённости |
| CR-11 CreateTicket / ReviewTicket | Тип, scoped subject, допустимые ссылки на санкцию или Operation, expected version при пересмотре. Сервер проверяет права автора, назначенного проверяющего и redaction | `TicketCreated` / `TicketReviewed`; статус, назначение и мотивированный итог, защищённые поля. Допуск к диагностике проверяется отдельно. Санкция меняется через самостоятельную авторизованную команду |

Связи для traceability. U-03 → CR-02/04/05, U-04 → CR-01 и §2, U-05 → CR-07, U-06 → CR-09/11, U-07/08 → CR-04/08/10 и матрица Telegram, U-09 → CR-06/07/08. [Источники U/Q](../../auditor/D1-2026-11-27/PRODUCT_BRIEF_AND_SOURCE_ALIGNMENT.md) · [Telegram](07_TELEGRAM_CAPABILITIES.md) · [Состояния и восстановление](09_STATES_AND_RECOVERY.md)

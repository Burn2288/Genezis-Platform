# Дорожная карта разработки GENEZIS

**Версия плана:** 1, организационное обновление DEV-01 от 2026-11-29 UTC. **Статус:** разработка разрешена владельцем; активен [первый ограниченный пакет DEV-01](docs/development/DEV-01/ENGINEER_PROMPT.txt). Инженерные результаты ещё не приняты; все достигнутые продуктовые уровни остаются NONE.

**Принятая контрактная база:** D2 delivery `5d1c3262e936c5a2bb3f8cdb1743cee099103842`, независимо принятый аудиторским commit `5b4cd341bfb829abb09da851877c41a6587d1d2e`. Новая стадия — `DEVELOPMENT_AUTHORIZED_CONTROLLED_PACKAGES`; прежнее ожидание команды выполнено [прямым распоряжением владельца](docs/auditor/OWNER_DIRECTIVES/2026-11-29_START_DEVELOPMENT_DEV_01.md). Сама принятая документация остаётся замороженной.

Это оглавление реализации: **что делать → после чего → где читать точный контракт → как подтвердить результат**. Полные нормы остаются в D2. Карта не переписывает принятое ТЗ, не расширяет обязательный scope и не присваивает готовность коду.

## Как пользоваться

- Выбрать номер в таблице и открыть карточку с результатом, зависимостями, документацией и feature IDs.
- Из карточки перейти в исходные контракты, затем найти связанные операции и критерии FUNCTIONAL_TEST в матрице уровней. Все нормативные ссылки закреплены на принятом SHA.
- После команды на разработку аудитор выдаёт ограниченный пакет из этой карты; инженер распределяет его между пятью существующими самостоятельными потоками и собирает один итог. Субагенты и дополнительные ИИ-сессии запрещены.
- Весь список — план проекта, а не одно поручение. Следующие пакеты остаются примерно вдвое меньше прежнего крупного D2-RESUME-01. Карточка сложной функции может выполняться несколькими ограниченными проходами; её номер сохраняется.
- Два независимых аудиторских отчёта могут покрывать один пакет из нескольких задач, если каждый номер, уровень и точный scope явно перечислены. Не требуется создавать отдельные агентные процессы ради каждой строки списка.

## Оглавление задач — номера от 1 до 36

| № | Задача и карточка | Раздел пути |
| ---: | --- | --- |
| 1 | [Выбрать исходную базу и ограниченный первый пакет](docs/roadmap/TASKS.md#task-1) | Исходная база и каркас |
| 2 | [Создать собираемый каркас Core](docs/roadmap/TASKS.md#task-2) | Исходная база и каркас |
| 3 | [Реализовать транзакционную основу и аудит](docs/roadmap/TASKS.md#task-3) | Исходная база и каркас |
| 4 | [Реализовать Registry и общую диспетчеризацию](docs/roadmap/TASKS.md#task-4) | Контракты, identity и полномочия |
| 5 | [Реализовать рабочую идентичность и сессии](docs/roadmap/TASKS.md#task-5) | Контракты, identity и полномочия |
| 6 | [Реализовать MFA, step-up и восстановление доступа](docs/roadmap/TASKS.md#task-6) | Контракты, identity и полномочия |
| 7 | [Реализовать серверную модель полномочий](docs/roadmap/TASKS.md#task-7) | Контракты, identity и полномочия |
| 8 | [Реализовать первый проект, владельца и команду](docs/roadmap/TASKS.md#task-8) | Контракты, identity и полномочия |
| 9 | [Подключить BYOB-бота и ресурсы](docs/roadmap/TASKS.md#task-9) | BYOB, события и эффекты |
| 10 | [Реализовать смену, отключение и передачу привязки](docs/roadmap/TASKS.md#task-10) | BYOB, события и эффекты |
| 11 | [Реализовать приём событий и наблюдаемые факты](docs/roadmap/TASKS.md#task-11) | BYOB, события и эффекты |
| 12 | [Реализовать очередь эффектов и UNKNOWN](docs/roadmap/TASKS.md#task-12) | BYOB, события и эффекты |
| 13 | [Реализовать язык правил и ограниченный evaluator](docs/roadmap/TASKS.md#task-13) | Правила, поддержка и эксплуатационная основа |
| 14 | [Реализовать причинные бюджеты и остановку мер](docs/roadmap/TASKS.md#task-14) | Правила, поддержка и эксплуатационная основа |
| 15 | [Реализовать серверные обращения поддержки](docs/roadmap/TASKS.md#task-15) | Правила, поддержка и эксплуатационная основа |
| 16 | [Реализовать OP_CASE и безопасную диагностику](docs/roadmap/TASKS.md#task-16) | Правила, поддержка и эксплуатационная основа |
| 17 | [Реализовать приватность, экспорт и барьеры восстановления](docs/roadmap/TASKS.md#task-17) | Правила, поддержка и эксплуатационная основа |
| 18 | [Собрать тестовый запуск и эксплуатационные команды Core](docs/roadmap/TASKS.md#task-18) | Правила, поддержка и эксплуатационная основа |
| 19 | [Принять Core перед началом Mini App](docs/roadmap/TASKS.md#task-19) | Рубеж приёмки Core |
| 20 | [Создать оболочку Mini App и ролевые стартовые экраны](docs/roadmap/TASKS.md#task-20) | Mini App и вход в сообщество |
| 21 | [Добавить управление проектом, командой и ботами в Mini App](docs/roadmap/TASKS.md#task-21) | Mini App и вход в сообщество |
| 22 | [Добавить страницу сообщества и формы вступления](docs/roadmap/TASKS.md#task-22) | Mini App и вход в сообщество |
| 23 | [Добавить источник трафика и его показатели](docs/roadmap/TASKS.md#task-23) | Mini App и вход в сообщество |
| 24 | [Добавить строгий и гибкий вход, guard и fallback](docs/roadmap/TASKS.md#task-24) | Mini App и вход в сообщество |
| 25 | [Добавить очередь заявок и решения владельца](docs/roadmap/TASKS.md#task-25) | Mini App и вход в сообщество |
| 26 | [Добавить стартовые пространства и дополнительные доступы](docs/roadmap/TASKS.md#task-26) | Mini App и вход в сообщество |
| 27 | [Добавить миграцию существующих участников](docs/roadmap/TASKS.md#task-27) | Mini App и вход в сообщество |
| 28 | [Добавить ручную модерацию и совместное действие мер](docs/roadmap/TASKS.md#task-28) | Модерация, профиль и остальные функции V1 |
| 29 | [Добавить редакторы правил и управление версиями](docs/roadmap/TASKS.md#task-29) | Модерация, профиль и остальные функции V1 |
| 30 | [Добавить антиспам, антимат, антифлуд и защиту новичков](docs/roadmap/TASKS.md#task-30) | Модерация, профиль и остальные функции V1 |
| 31 | [Добавить интерфейс поддержки и апелляций](docs/roadmap/TASKS.md#task-31) | Модерация, профиль и остальные функции V1 |
| 32 | [Добавить добровольный профиль и его приватность](docs/roadmap/TASKS.md#task-32) | Модерация, профиль и остальные функции V1 |
| 33 | [Добавить глобальный Handle и повторную выдачу](docs/roadmap/TASKS.md#task-33) | Модерация, профиль и остальные функции V1 |
| 34 | [Добавить freemium, квоты и изменение плана](docs/roadmap/TASKS.md#task-34) | Модерация, профиль и остальные функции V1 |
| 35 | [Принять первый целостный функционально-тестовый билд](docs/roadmap/TASKS.md#task-35) | Целостный билд и обратная связь |
| 36 | [Разобрать первый билд с владельцем и выбрать следующий ограниченный этап](docs/roadmap/TASKS.md#task-36) | Целостный билд и обратная связь |

## Правила нумерации

Номера сквозные: **1, 2, 3 … 36**, без нулевой задачи и без повторного начала нумерации в разделах. Номер — постоянный идентификатор карточки. Переименование и перестановка очередности не меняют его. Зависимости определяют разрешённый порядок выполнения; независимые части выбранного пакета могут идти параллельно в существующих потоках.

Новая отдельно принятая задача получает следующий свободный номер: 37, 38 и далее. Отменённая карточка сохраняет номер и причину; номера не переиспользуются. При разделении работы исходный номер сохраняет историю, а новые самостоятельные задачи добавляются в конец с явными зависимостями. Идентификаторы FC/CR/A — ссылки на исходное ТЗ, их не перенумеровывают вместе с дорожной картой.

## Три уровня и статус работы

**Первая цель — весь согласованный FUNCTIONAL_TEST scope.** Промежуточная демонстрация части функций допустима с честной областью; первый целостный билд по задаче 35 включает все 105 принятых продуктовых функций. Mini App начинается после независимой приёмки Core в задаче 19.

Три уровня используются как отдельное поле, а не вместо состояния задачи:

| Поле | Смысл |
| --- | --- |
| Состояние работы | Не начато → в работе → передано на аудит → ожидает merge → завершено; при блокере — блокировано с причиной. |
| Целевой уровень | Сейчас FUNCTIONAL_TEST; позднее STANDARD или HIGH_PRODUCTION для отдельно выбранного объёма. |
| Достигнутый уровень | Сейчас NONE. Повышается только по доказательствам приёмки соответствующего уровня. |

Полные критерии и разрешённые имитации определяет [матрица уровней][levels]. Самостоятельно снимать её обязательные инварианты нельзя. Дорогие дополнительные сценарии следующего уровня не добавляют в текущий пакет без основания. После первого билда владелец оценивает результат; затем для соответствующих функциональных карточек на тех же номерах планируются отдельные ограниченные проходы STANDARD/HIGH_PRODUCTION. Они не создают второй список с повторными номерами и не запускаются автоматически. Если возникает новая функция, применяется правило добавления номера.

Для статуса **«Завершено как [Функционально-тестовый уровень]»** нужны два отдельно идентифицируемых независимых аудита реализации и подтверждённое включение проверенного содержимого в main. Авторская проверка и два сообщения одного аудитора не заменяют эту пару. Документарный PASS D2 не засчитывается как аудит реализованного продукта.

## Что хранить при выполнении карточки

В записи результата указываются номер задачи, версия scope, requirement/feature IDs, выбранные критерии, target/achieved level, текущий статус, commit/tree, ограничения и имитации, обе аудиторские ссылки и merge SHA. Формат этих полей принят в [программе приёмки][acceptance]. В карточке нужен короткий актуальный статус и ссылка на такой результат; полные логи хранятся в GitHub отдельно.

Каждый содержательный мини-отчёт инженера показывает шкалу и процент **текущего пакета**, изменение с прошлого отчёта, завершённый результат, текущую работу, остаток и блокер. Процент определяется заранее выбранными весами результатов, а не числом сообщений или файлов. Общая готовность документации и готовность реализации оцениваются отдельно. Доля закрытых карточек сама по себе не является взвешенным процентом готовности проекта.

## Карта документации и полнота

| Что искать | Где читать |
| --- | --- |
| Состав, приоритет, принятые решения | [Манифест][scope] · [Функции][features] · [Решения][decisions] |
| Модули, данные и API | [Архитектура][architecture] · [Поля][fields] · [Публичные операции][commands] · [Внутренние процедуры][internal] |
| Состояния и внешние эффекты | [Переходы][states] · [События][events] · [Протоколы доставки][delivery] |
| UX и пользовательские пути | [UX][ux] · [Экраны][screens] · [Действия][actions] · [Onboarding][onboarding] |
| Identity, доступ и приватность | [Auth/privacy][auth] · [Полномочия][caps] · [OP_CASE][opintegration] |
| Правила и модерация | [RuleSpec][rules] · [Telegram/Registry][telegram] |
| Сборка и эксплуатация | [Build/run][build] · [Operations][operations] · [Cold restore][cold] |
| Критерии выполнения | [Приёмка][acceptance] · [Три уровня][levels] · [Трассировка][trace] |

[Карточки всех задач](docs/roadmap/TASKS.md) · [Соответствие 105 функций задачам](docs/roadmap/FEATURE_COVERAGE.json) · [Проверка структуры и ссылок](docs/roadmap/VALIDATION.json).

FEATURE_COVERAGE — производный навигационный индекс. Одно требование может относиться к backend, интерфейсу и интеграции в разных карточках; это не несколько разных функций. Наличие ссылки устанавливает покрытие плана, но не выполнение. Предложения, market references, rejected/superseded и optional extensions не превращаются в обязательную разработку. Accepted product scope берётся по `scope_class=ACCEPTED`, отдельно от организационных delivery-записей.

Даты и трудозатраты пока не назначены: их следует оценивать для конкретного разрешённого пакета с учётом доступной среды и выбранных критериев. Roadmap v1 — навигационное предложение порядка; подробные контракты D2 и ограничения текущего разрешённого пакета сохраняют силу.

[scope]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/01_MANIFEST.md
[features]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/FEATURE_CATALOG.csv
[decisions]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/02_DECISIONS.md
[strategy]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/decisions/CORE-STRATEGY.md
[architecture]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/03_ARCHITECTURE.md
[ux]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/05_UX.md
[onboarding]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/06_ONBOARDING.md
[support]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/07_SUPPORT_ENTITLEMENTS_UX.md
[contracts]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/08_CONTRACTS.md
[commands]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/COMMAND_CATALOG.json
[internal]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/INTERNAL_PROTOCOLS.json
[data]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/09_DATA.md
[fields]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/DATA_DICTIONARY.csv
[delivery]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/10_DELIVERY_STATES.md
[states]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/STATE_TRANSITIONS.csv
[events]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/EVENT_CATALOG.json
[telegram]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/11_TELEGRAM_REGISTRY.md
[admission]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/RESOURCE_ADMISSION.md
[auth]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/12_AUTH_PRIVACY.md
[caps]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/CAPABILITY_MATRIX.csv
[rules]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/13_RULESPEC.md
[operations]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/14_OPERATIONS.md
[build]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/BUILD_RUN_CONFIG.md
[opstorage]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/OPERATIONAL_STORAGE.md
[opsecurity]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/OP_SECURITY.md
[opintegration]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/OP_INTEGRATION.md
[cold]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/COLD_RESTORE.md
[release]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/RELEASE_TRUST.md
[acceptance]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/15_ACCEPTANCE.md
[levels]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/IMPLEMENTATION_LEVEL_MATRIX.csv
[trace]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/REQUIREMENTS_TRACEABILITY.csv
[actions]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/UX_ACTIONS.csv
[screens]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/SCREEN_CATALOG.csv
[firstowner]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/evidence/streams/stream-3/resume-01/FIRST_CONTROL_BOOTSTRAP_BRIDGE.json
[examples]: https://github.com/Burn2288/Genezis-Platform/blob/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2/examples/INDEX.md

## Текущий пакет разработки

DEV-01: задачи1–2 в явно ограниченной части — baseline, минимальный workspace, используемые общие типы, статическая проверка конфигурации и CLI. Полный запуск с БД, миграциями и принятым startup protocol остаётся последующим объёмом задачи2. Задача2 и FC-CORE-ARCH не закрываются по одному факту компиляции.

Второй независимый аудитор пока UNASSIGNED. [Полное задание](docs/development/DEV-01/ENGINEER_PROMPT.txt) явно уточняет подготовительную зависимость: baseline/полномочия/scope разрешают начать кандидат, а назначение и результат второго аудитора необходимы до окончательной приёмки/merge. Сам список36 задач не является разрешением запустить их все.

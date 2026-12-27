# CURRENT ENGINEERING AUTHORITY

## FUNCTIONAL_TEST DEVELOPMENT AUTONOMY

**FT_DEVELOPMENT_AUTONOMY=ENABLED** — [распоряжение владельца](docs/auditor/OWNER_DIRECTIVES/FT_DEVELOPMENT_AUTONOMY_01.md) действует для явно поставленных владельцем задач FUNCTIONAL_TEST до изменения или отмены.

**Постоянные правила.** ROOT координирует только пять существующих потоков Codex S1–S5 без субагентов. Один файл ведёт один редактор. ROOT назначает и перераспределяет файлы, устраняет зависимости и согласует интерфейсы. Обмен проектными материалами и заданиями между ROOT и S1–S5 разрешён. Результаты передаются через GitHub проекта. Обычная работа включает создание веток, коммиты, push без force, PR, cherry-pick, разрешение конфликтов, интеграционные merge в feature-ветку и публикацию результата с сохранением истории. Проверки адресные, общая сборка у ROOT. Изолировать конкретные блокеры и продолжать доступную работу.

**Сейчас.** [FT-UI-INTEGRATION-R3](docs/development/FT-UI-INTEGRATION-R3/GENEZIS-R3-GOAL.md) в `feat/ft-product-transformation-01`. Карта 428 ID, знаменатель 402. Сохранять реальные полномочия, серверные операции, защиту данных и Frozen D2. Не публиковать секреты, приватные данные и эксплуатационные конфигурации. Без изменения main, VDS, DNS, сторонних сервисов, реальных ботов и настроек Telegram. Без размещения, Remote Play и полевой приёмки. Не выполнять необратимые операции и не удалять пользовательские данные.

**Будущие уровни.** STANDARD и HIGH_PRODUCTION требуют отдельного поручения. Не переносить их требования в текущий FT. production_ready=false, achieved_level=NONE, billing_payments_enabled=false.

## Исторические распоряжения и завершённые задания

Ниже сохранены исходные записи, включая прежние пометки Current. Схема AntiGravity S1–S10, планы DEV, локальные списки файлов, этапные запреты, лимиты запусков и процедуры аудита относятся к своим заданиям. Они не назначают новую работу и не отменяют действующее разрешение ROOT. Продуктовые контракты, аудиторские результаты и отложенные обязательства сохраняются.

# GENEZIS — обязательный порядок работы агентов

## Current — FT-CONTINUOUS-OPERATION-01

[Директива v1](docs/auditor/OWNER_DIRECTIVES/FT_CONTINUOUS_OPERATION_v1.md) действует только для выделенного режима operator-v1.

## FT-SINGLE-OWNER-ACTIVATION-01

[Узкое исключение первой установки v1](docs/auditor/OWNER_DIRECTIVES/FT_SINGLE_OWNER_ACTIVATION_v1.md) действует только в явно выбранном профиле.

## Current — FT-INITIAL-TRUST-CLOSURE-01

[Директива v1 и исключительное владение файлами](docs/auditor/OWNER_DIRECTIVES/FT_INITIAL_TRUST_CLOSURE_v1.md). Приоритет только для FT-P01–03, без изменений обычного pilot.

## Current — FT-SIMPLIFIED-PROVISIONING-01

[Директива v1 и назначение файлов](docs/auditor/OWNER_DIRECTIVES/FT_SIMPLIFIED_PROVISIONING_v1.md) действуют до предыдущих распоряжений в части нового задания. Только существующие S1–S5 и ROOT.

## FT-STARTUP-FINAL-CONFIRMATION — 2026-12-12

[Поручение](docs/auditor/OWNER_DIRECTIVES/2026-12-12_FT_STARTUP_FINAL_CONFIRMATION.md) имеет отдельный лимит в один запуск ROOT. S1 ведёт проверку HTTP в startup target, S4 ведёт fixture, runner, workflow и комплект для VDS. Только существующие Core 16610359313, web и migrations. Продукт не пересобирать. После запуска остановиться. Main, VDS, Cloudflare, реальные секреты и Frozen D2 не менять.

## Current — FT-STARTUP-RESCUE-02, 2026-12-12

Owner transmitted Chief9's new directive, superseding RESCUE-01's stop and 1+1 limit for this task only. Base `1c54373f14a5c09b4c26701173547d76aafdec18`. Goal: start the existing product, FUNCTIONAL_TEST only. Existing Stream1, Stream4 and Stream5 personally execute; no new chats/subagents. S2/S3 IDLE. One file, one editor; results via GitHub.

S1 owns runtime/startup paths and read-only inventory of all fixed startup branch codes. S4 exclusively edits both Rust/Python diagnostic filters, shared fixture, startup target/workflow/runner and environment setup. S5 read-only evaluates the existing accepted DEV01–36 synthetic preview for owner-local or closed access; owns only its narrow preview assessment. ROOT integrates and reports. Verify diagnostic completeness against actual startup branches BEFORE executing startup; retain all genuine fixed codes including ARTIFACT_* and TRUSTED_CONTEXT_INVALID, never raw private trace/credentials. Reuse existing verified release; rebuild Core/web only for demonstrated necessity.

At most THREE targeted startup iterations TOTAL under RESCUE-02, including failed attempts. Continuous bounded diagnosis → specific cause → minimal fix → startup confirmation is authorized without repeated auditor dispositions. Address confirmed config/start order/diagnostic/environment/deployment input compatibility or minimal product startup defects within ownership. Do not weaken trust/readiness/auth gates, invent authority, alter Frozen D2 or create subsystems. Short component checks, never full functional CI4 or historical qualification. Stop the affected direction for substantial new architecture. ROOT records each exact source/tree/run and remaining iteration budget.

Targets CORE_STARTED=true, CORE_READY=true, MINI_APP_HTTP_AVAILABLE=true with actual HTML/assets; short user smoke if inputs available. S5 may assess existing closed synthetic preview, never real bots/synthetic authority/public privileged endpoints or real Telegram PASS, no permanent server. Main/VDS/Cloudflare/real secrets unchanged; no deployment/merge without separate owner decision. Final truthful READY_FOR_CONTROLLED_FUNCTIONAL_DEPLOYMENT_REVIEW, READY_FOR_ISOLATED_OWNER_PREVIEW, BLOCKED_WITH_IDENTIFIED_ROOT_CAUSE or BLOCKED_ROOT_CAUSE_UNDETERMINED; avoid documentation instead of execution. Preserve prior evidence and progress until actual new result. Full scope: [directive](docs/auditor/OWNER_DIRECTIVES/2026-12-12_FT_STARTUP_RESCUE_02.md).

## Current — FT-STARTUP-RESCUE-01, 2026-12-11

Owner explicitly resumes this NEW bounded task under [Chief9 directive](docs/auditor/OWNER_DIRECTIVES/2026-12-11_FT_STARTUP_RESCUE_01.md). FAST FUNCTIONAL CLOSURE remains closed with3/3 full runs consumed; no fourth full functional CI is permitted. Reuse verified release48617983071/archive SHA256ed83511fb6ad7224f185d3ed6f46a6525843549c21ae5a89e28a3efc557fcd3a; no rebuild without an actual product-code need.

ROOT uses only existing physical Stream1 and Stream4 concurrently. One isolated startup diagnostic iteration and one confirmation after a demonstrated minimal correction. Inspect actual process exit/state, safe startup cause, DB/config/migration/trust/file access and the actual readiness endpoint contract; do not infer cause from timeout or blindly extend it. Short smoke only: Core readiness, Mini App served/openable, DB availability and supported login/interface path or its specific external prerequisite. No full security/browser suite, new architecture, historical qualification, new agents/sessions or permanent infrastructure. Existing Codex Cloud or a minimal diagnostic CI job is allowed only if needed, using existing release.

Preserve ownership: Stream1 existing runtime/startup paths; Stream4 existing shared fixture/runner/release setup. Stream4 additionally owns only `docs/development/LIVE-ACTIVATION-01/run_startup_rescue.py` if a small standalone release-only diagnostic entry is necessary; no general new CI framework. ROOT owns FT_STARTUP_RESCUE_REPORT.md. Other streams IDLE. No disabled readiness/auth gates, fake authority/SQL authority seeds or exposed privileged synthetic endpoints. Substantial implementation/contract changes require one consolidated disposition and stop.

Single consolidated optional startup-smoke ownership: Stream4 may use `crates/runtime/tests/live_activation_startup_rescue.rs` to reuse the existing fixture with the already-built Core, and `.github/workflows/ft-startup-rescue.yml` only if a minimal isolated job is necessary because the existing Cloud environment cannot run it. One small entry/target, no Core/Mini App rebuild, security/browser suite or full functional workflow invocation. Existing protected CI remains unchanged. These files serve only the one diagnostic and one confirmation allowed above, not a new qualification system.

Final report distinguishes READY_FOR_CONTROLLED_FUNCTIONAL_DEPLOYMENT_REVIEW, READY_FOR_ISOLATED_OWNER_PREVIEW, BLOCKED_WITH_IDENTIFIED_ROOT_CAUSE or BLOCKED_ROOT_CAUSE_UNDETERMINED. Main/VDS/Cloudflare/real secrets/Frozen D2 unchanged; no deployment/merge/STANDARD/HIGH_PRODUCTION/DEV37. Preserve80% until actual new results; transfer report to Chief9 and stop.

## Priority reset — FAST FUNCTIONAL CLOSURE, 2026-12-11

Owner/Chief9 [directive](docs/auditor/OWNER_DIRECTIVES/2026-12-11_FUNCTIONAL_TEST_PRIORITY_RESET.md) resumes only the remaining FUNCTIONAL-LIVE-ACTIVATION-01 work from preserved checkpoint64a6464c. It supersedes earlier additional implementation/qualification depth and the owner pause for this finite closure. Preserve completed Wave0–3 and historical80%; do not inflate progress because scope is simplified.

Run the existing functional CI after prepared mock startup fix: ONE primary run and at most TWO targeted corrective full runs, maximum THREE new full functional runs under this directive. Count failed/diagnostic full runs too; after three without PASS stop automatic work and submit actual state/options. Fix only FT-BLOCKER affecting launch, authorized access, main function/data persistence/owner testing or immediate limited-deployment safety. Record FT-NONBLOCKING and DEFERRED_TO_STANDARD_OR_HIGH_PRODUCTION without implementing them. A substantial new development requirement needs one consolidated auditor disposition, not a chain of ownership deviations. Do not weaken existing tests or invent PASS.

Only ROOT plus five EXISTING physical Codex chats, personally executing their tasks; no new chats/subagents/AI sessions/automations. Idle streams stay IDLE. One file one editor, GitHub results. No repeated recovery/Wave0–3, architecture programs, historical DEV01–36 requalification or expanded matrix. Existing B01–B09/R1/R2 and Frozen D2 preserved; no fake authority/SQL bypass/public synthetic privileged endpoints.

Final minimal delivery: HANDOFF.md, RESULT.json, FUNCTIONAL_TEST_DEFERRED_REGISTER.md; exact Tested Source/Delivery SHA/tree, actual CI/release links/checksum, available/unavailable/unverified functions, external provisioning conditions, minimal controlled-launch plan and owner FT01–15 checklist. One Chief9 audit; stop before merge/deployment. main/VDS/Cloudflare/real secrets unchanged; no STANDARD/HIGH_PRODUCTION/DEV37. production_ready=false; achieved_level=NONE; audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST; real Telegram GUI remains NOT_RUN until actual owner testing.

Источник: прямое распоряжение владельца от 2026-11-28 UTC. Действует для всего проекта до явного изменения владельцем.

## Пять самостоятельных потоков, без субагентов

Главный инженер координирует только существующие потоки:

- Genezis_Platform_Stream 1
- Genezis_Platform_Stream 2
- Genezis_Platform_Stream 3
- Genezis_Platform_Stream 4
- Genezis_Platform_Stream 5

Каждый поток сам выполняет всю порученную ему работу. Потокам **запрещено создавать, запускать, возобновлять или поручать работу дочерним ИИ-агентам и дополнительным агентным сессиям**. Главный инженер не создаёт дополнительные уровни исполнителей ниже этих пяти потоков и не запускает дополнительные потоки для обхода запрета. Название «задача», «worker», «reviewer» или иная оболочка не создаёт исключения, если фактически запускается другой ИИ-исполнитель.

Планировать крупные целостные задания: один основной связный результат на поток в одном проходе. Внутренний чек-лист допустим; обязательная декомпозиция на 30 автономных пакетов отменена. Число задач не является целью и не должно порождать дополнительные процессы. Инженер объединяет результаты завершённых назначенных потоков в один итоговый handoff.

Обычные инструменты, поиск, валидаторы и неагентные процессы не запрещены этим правилом. Аудиторская роль остаётся отдельной; организация нового дополнительного роя для обхода ограничения недопустима.

Это распоряжение заменяет прежнее разрешение на дочерних агентов и прежнее требование численного деления на 30 пакетов. Делегированное инженеру право принимать рекомендованные решения **не позволяет отменять или ослаблять этот запрет**. Изменение возможно только по новому явному распоряжению владельца.

## Передача распоряжений и переход

Следующие промпты инженеру передаются целиком в теле ответа, в одном удобно копируемом блоке. Ключевые новые правила должны быть внутри промпта; ссылка на GitHub их не заменяет. GitHub сохраняет документы, артефакты и историю решений.

Уже запущенный текущий проход по распоряжению владельца ожидается до завершения, без принудительного прерывания или перезапуска. Новая схема применяется при следующем назначении работ. Перед ним инженер переносит этот AGENTS.md и полное распоряжение в актуальную рабочую ветку и передаёт правило каждому потоку непосредственно в его задании.

Сохраняется документационная стадия: после полной приёмки документации — DOCUMENTATION_FROZEN_WAITING_OWNER_DEVELOPMENT_COMMAND. Разработка требует отдельной явной команды владельца.

Полная запись: [распоряжение владельца](docs/auditor/OWNER_DIRECTIVES/2026-11-28_NO_SUBAGENTS.md).

## D2-RESUME-01 — активное распоряжение 2026-11-29

Владелец возобновил только остаток документарной подготовки, не весь D2-R1 заново. Пауза c30fb709d4d3e1bbddb64187d5ccaf55d049313b снята только для документации. Полный текст нового задания: [D2-RESUME-01](docs/auditor/OWNER_DIRECTIVES/2026-11-29_D2-RESUME-01.txt). Контрольный source c30fb709d4d3e1bbddb64187d5ccaf55d049313b/tree edfb273d51a6431e2a05284c9f69c94ec186808b; WIP e0777cfa792a884062cfe9397a687d69dad029dd/tree a24dee775ae84e3ceac76a88b4b989a1c39dea89 требует пофайлового disposition, не слепого merge.

Единый текущий реестр остатка DOC-P01…DOC-P08 — раздел D2-RESUME-01 в docs/d2/v2/CORRECTION_MAP.md. Отчёт паузы и прежние source-cut reports сохраняются как история, не текущий запрет разрешённой документарной работы. Исправные результаты не пересоздавать; отсутствие ответа в чате не означает повреждения файлов. Новые идеи вне принятого scope — отдельные предложения.

Единственные редакторы: S1 — architecture/source/decisions и BUILD_RUN_CONFIG.md,14_OPERATIONS.md,OPERATIONAL_STORAGE.md; S2 — UX/onboarding/support UX,UX_ACTIONS.csv,SCREEN_CATALOG.csv; S3 — COMMAND_CATALOG,INTERNAL_PROTOCOLS,DATA_DICTIONARY,STATE_TRANSITIONS,EVENT_CATALOG,capability/state/event/result bindings,CAPABILITY_MATRIX,product/common schemas и product fixtures; S4 —12_AUTH_PRIVACY.md,13_RULESPEC.md,private OP/cold/custody security contracts/inventories/schemas,RELEASE_TRUST.md и точный OP_S3_DELTA; S5 — acceptance/trace/field matrices,document checkers/evidence. Chief — INDEX/CHANGELOG/current correction registry/manifest/process/applicability/final handoff. Изменение чужого физического файла передавать точным diff от SHA его единственному редактору через chief; не создавать конкурирующие версии. S4 владеет полным смысловым результатом bootstrap/OP_CASE/cold, S3 включает его в общие физические файлы.

Source SHA проверки и delivery SHA с отчётами различать. Применимость доказывать неизменностью всех использованных входов, включая checker scripts/fixtures/dependencies; при изменении входа повторять затронутые проверки. Не встраивать self-SHA и не делать бесконечную полную регрессию ради добавленного отчёта. Все уровни реализации NONE; продуктовая реализация/runtime/live/deployment/покупки/main push/merge запрещены.

1. ОБЯЗАТЕЛЬНЫЙ ПРИНЦИП ВЗАИМОДЕЙСТВИЯ

Аудитор даёт задание и критерии независимой приёмки.
Главный инженер распределяет его между ПЯТЬЮ СУЩЕСТВУЮЩИМИ независимыми потоками:
— Genezis_Platform_Stream 1;
— Genezis_Platform_Stream 2;
— Genezis_Platform_Stream 3;
— Genezis_Platform_Stream 4;
— Genezis_Platform_Stream 5.

Каждый поток — отдельный облачный чат. Каждый лично выполняет свою часть целиком. Без исключений запрещены создание, запуск, возобновление и использование субагентов, дополнительных облачных агентов, параллельных ИИ-сессий и «ревьюеров» внутри потока. Название worker, task, reviewer или иной оболочки запрет не меняет. Инженер также не создаёт шестой поток, резервный рой или дополнительные уровни исполнителей.

Обычные инструменты, поиск, компиляторы схем и неагентные валидаторы разрешены в пределах документарной задачи.

Инженер лично:
— передаёт каждому потоку цель, точный исходный SHA, область ответственности и критерий завершения;
— включает этот принцип и запрет дополнительных ИИ-исполнителей непосредственно в текст каждого назначения;
— собирает выводы как в процессе, так и после завершения работы;
— разрешает зависимости и противоречия, даёт адресные исправления и курирует их до завершения;
— интегрирует результаты всех пяти потоков, проверяет итог и передаёт аудитору один общий отчёт.

Промежуточный отчёт потока не равен его окончательному завершению. Общего READY не бывает, пока хотя бы один назначенный поток не завершил свою часть или остаётся существенный блокер. При реальном блокере передаётся честный PARTIAL, а не выдуманное завершение.

Один поток получает один крупный связный результат. Внутренние чек-листы допустимы. Обязательное дробление на 30 автономных задач отменено окончательно. Исторические строки учёта не являются планом запуска процессов.


## Текущее состояние после независимой приёмки D2 — 2026-11-29

Последующее решение аудитора: **PASS_FOR_D2_DOCUMENTATION_SCOPE** для delivery `5d1c3262e936c5a2bb3f8cdb1743cee099103842`, tree `9e27a78d40c98dffa9462df21bb58e5072623ead`. [Заключение и границы](docs/auditor/D2-REAUDIT-2026-11-29/AUDIT_REPORT.md). Документарная готовность принятого объёма —100%; реализация остаётся NONE.

**DOCUMENTATION_FROZEN_WAITING_OWNER_DEVELOPMENT_COMMAND.** Приведённое выше D2-RESUME-01 теперь историческое завершённое задание. Оно больше не разрешает возобновлять потоки, пересоздавать документацию или повторять квалификацию. Текущий раздел заменяет его прежний активный статус. Разработка требует отдельной явной команды владельца; main push/merge, deployment и покупки этим решением не разрешены.

Новое постоянное [распоряжение владельца](docs/auditor/OWNER_DIRECTIVES/2026-11-29_HALF_SCOPE_AND_TASK_PROGRESS.md):

- Следующие отдельно разрешённые задания — примерно вдвое меньше прежнего крупного фронта по трудоёмкости и контрактному охвату; остальная половина не запускается автоматически.
- Каждый мини-отчёт инженера при активной задаче содержит шкалу/процент именно текущего задания, изменение с прошлого отчёта, подтверждённое завершение, текущую работу, остаток и блокер. Основание — заранее определённые взвешенные результаты, не число файлов или сообщений. Независимая приёмка показывается отдельно.
- Аудитор задаёт работу; инженер распределяет и лично курирует пять существующих самостоятельных потоков; каждый поток выполняет свою часть лично. Запрет субагентов, дополнительных ИИ-сессий и шестого потока сохраняется без исключений. Обычные неагентные инструменты разрешены.
- Полный промпт и ключевые правила передаются в теле сообщения одним копируемым блоком. GitHub хранит артефакты и доказательства.
- Делегированные рекомендованные решения и передача уже выданных разрешений сохраняются в прежних границах; актор CHIEF_ENGINEER_UNDER_OWNER_DELEGATION. Эта делегация не снимает остановку и не позволяет обходить технические ограничения.

Аудиторский пакет меняет организационный AGENTS.md, но сохраняет принятые docs/d2/v2 побайтово. Манифест D2 продолжает описывать свой точный delivery; сам аудиторский пакет имеет отдельный манифест. Новая команда разработки должна явно выбрать исходный baseline и ограниченный первый этап.


## Разработка разрешена владельцем — DEV-01, 2026-11-29

Владелец явно разрешил начать разработку и запросил первое задание инженеру. Последнее [распоряжение](docs/auditor/OWNER_DIRECTIVES/2026-11-29_START_DEVELOPMENT_DEV_01.md) исполняет прежнее условие отдельной команды и заменяет состояние ожидания старта. Текущая стадия: **DEVELOPMENT_AUTHORIZED_CONTROLLED_PACKAGES**. Принятая документация D2 остаётся замороженной нормативной базой.

Активное задание: [DEV-01 — полный промпт инженеру](docs/development/DEV-01/ENGINEER_PROMPT.txt). Разрешены только подготовительная часть задачи1 и первый ограниченный проход задачи2: Cargo workspace, минимальные используемые типы, статическая конфигурация, CLI и относящиеся проверки/публикации. Полный runtime, БД, доменные функции и Mini App в этот пакет не входят. Не надо вновь просить разрешение владельца на сам старт или уже порученные действия. Следующий пакет задаёт аудитор после handoff; вся дорожная карта автоматически не запускается.

Только пять существующих самостоятельных потоков. Каждый выполняет работу лично, без субагентов, дополнительных ИИ-сессий, агентных reviewers или шестого потока. Полное распределение физических файлов и единственный редактор lockfile заданы в DEV-01; прежнее владение файлами завершённой документационной коррекции не переносится автоматически на код.

В каждом содержательном мини-отчёте обязательны шкала и процент DEV-01, изменение с предыдущего отчёта, подтверждённый результат, текущая работа, остаток и блокер. Независимый PASS не выводится из100% инженерного выполнения.

Второй независимый аудитор реализации пока UNASSIGNED. Это блокирует окончательную приёмку/merge, но не подготовку кандидата. Для начала задачи2 достаточны закреплённые baseline/полномочия/scope; задача1 не закрывается полностью при незаполненном приёмочном условии. S5 выполняет инженерную проверку и не заменяет независимого аудитора.

DEV-01 заканчивается READY_FOR_DEV_01_AUDIT либо честным PARTIAL. Main в этом проходе не изменяется. achieved_level остаётся NONE до положенных независимых аудитов и подтверждённого merge. Live Telegram, deployment, покупки и реальные данные не разрешены этим пакетом. Изменять accepted docs/d2/v2 и присваивать готовность полного Core/FC-CORE-ARCH нельзя.

## Активное назначение DEV-02

Главный аудитор закрыл DEV-01 и R1 в их объёме. Действует ограниченный пакет [DEV-02](docs/development/DEV-02/README.md) для проверки ReleaseAuthorization в синтетическом контуре. Его база, граница доверия и физическое владение приведены в описании пакета. Для прогресса применяется шкала DEV-02. Принятая D2, сохранённые результаты DEV-01/R1, правила пяти существующих потоков и условие двух независимых аудитов сохраняются.

## Активное назначение DEV-03

DEV-01 и DEV-02 приняты Главным аудитором в их ограниченном объёме. Действует [DEV-03](docs/development/DEV-03/README.md) для проверки release snapshot и плана миграций в синтетическом контуре. Применяется шкала DEV-03 и правило пяти существующих самостоятельных потоков. Новый этап начинается по отдельному назначению аудитора. Полная задача 2 и достигнутый уровень остаются открытыми.

## Порядок дальнейшей разработки

По распоряжению владельца от 2026-11-30 выполняем задания последовательно, по одному, согласно дорожной карте. Согласованный объём сохраняется полностью. Деление задания на дополнительные этапы требует указания владельца. DEV-04 выполняется в исходном объёме, вариант DEV-04A отменён. [Текущее назначение DEV-04](docs/development/DEV-04/README.md).

## Постоянный формат инженерной отчётности

Во всех последующих заданиях каждый содержательный промежуточный и итоговый отчёт содержит одну общую шкалу и по шкале для каждого из пяти существующих потоков. Шкала состоит из 20 сегментов по 5 п.п. и использует символы █ и ░. Показать точный числовой процент и изменение общего процента с предыдущего отчёта. Заполнять только подтверждённые полные сегменты. Рассчитывать общий процент по весам критериев задания. Включать подтверждённо завершённое, текущую работу, остаток и блокеры. Статусы независимого аудита указываются отдельно.

Текущее назначение — [DEV-05](docs/development/DEV-05/ENGINEER_PROMPT.txt).

## Текущее назначение DEV-06

DEV-01…05.audit_1=PASS. Владелец разрешил полный DEV-06 согласно docs/development/DEV-06/ENGINEER_PROMPT.txt. Только пять существующих потоков, владение согласно OWNERSHIP.md. audit_2=DEFERRED до общей приёмки, achieved_level=NONE. DEV-07 требует отдельного распоряжения.


## Постоянное правило второго независимого аудита — 2026-12-02

[Прямое распоряжение владельца](docs/auditor/OWNER_DIRECTIVES/2026-12-02_AUDIT_2_EXECUTION_AND_FINAL_MERGE.md) действует для каждого последующего DEV. Главный инженер лично организует и обеспечивает фактический второй независимый аудит без повторного запроса разрешения владельцу, предоставляет нормативные входы/исходники/доказательства, курирует адресные замечания и получает отдельное опубликованное заключение. Первый аудит сохраняется за Главным аудитором. Инженер не присваивает себе независимый PASS. Подготовка пакета не заменяет фактическое рассмотрение.

Второй аудитор должен быть отдельно идентифицирован и независим от авторства проверяемой реализации и первого аудитора. Нельзя выдавать инженерные crosschecks за независимый аудит без установленной независимости. При объективной невозможности установить независимость главный инженер документирует конкретные проверенные причины и доступные способы устранения; ответственность за организацию остаётся у него.

Последовательность закрытия: инженерное выполнение → первый аудит → необходимые коррекции → второй независимый аудит → итоговая применимость → отдельное разрешение владельца на точный кандидат → merge и проверка main. Следующий DEV автоматически не запускается; накопление пакетов без второго аудита и merge требует прямого решения владельца.

Ровно пять существующих инженерных потоков, без субагентов, дополнительных облачных ИИ-сессий и шестого потока. Возобновлять только предметно необходимые потоки. Не назначать авторов независимыми аудиторами собственной работы. Frozen D2 и квалифицированные продуктовые входы сохраняются; изменение кода требует конкретного замечания.

Текущий объём второго аудита — все DEV01–06 и их композиция в frozenMprime5652009cef9e0d66d74512387ded8331736a42de/tree046137e134def3af7785b6a9f917f03c0bd7012a. Все первые аудиты PASS, общий closure55%. Материалы второго аудита публикуются отдельно от Mprime. Итоговые SECOND_AUDIT_REPORT/VERDICT создаются только после фактического независимого заключения. Mainmerge возможен только послеGATE04/05 и отдельного владельческого разрешения на этот кандидат. DEV07 запрещён, achieved_levelNONE.


## Постоянное разрешение на отдельную роль audit2 —2026-12-02

[Новое прямое распоряжение владельца](docs/auditor/OWNER_DIRECTIVES/2026-12-02_PERMANENT_INDEPENDENT_AUDIT_2_AUTHORIZATION.md), данное в ответ на вопрос об одной выделенной аудиторской ИИ-сессии, разрешает Главному инженеру по запросу Главного аудитора фактически проводить второй независимый аудит на постоянной основе. Для этой цели разрешена одна отдельно идентифицированная audit-only роль GENEZIS_Platform_Independent_Auditor_2, независимая от разработки и первого аудитора. Узкое исключение относится только к этой контрольной роли; пять инженерных потоков сохраняются, дополнительные инженерные/внутренние аудиторские сессии, субагенты и делегирование запрещены. Новое разрешение снимает прежний запрет именно для выделенной роли audit2. Второй аудитор самостоятельно рассматривает точный scope и публикует собственные выводы; инженер не назначает себе PASS. Никакого автоматического разрешения merge/DEV07 данное правило не создаёт.

## DEV-07 — активное разрешённое задание 2026-12-02

DEV01–06 CLOSED/MERGED: main06dd02ce55f27cd5c202ab285d6942adb286bc2a/tree99dc22c5391b864486bed72c5f06ebc3d7515489. Последующее прямое распоряжение владельца разрешает DEV-07 PostgreSQL Foundation & Migration Infrastructure целиком по docs/development/DEV-07/ENGINEER_PROMPT.txt. Прежние строки DEV07 NOT_AUTHORIZED относятся к закрытому предыдущему циклу и заменены этим разрешением. DEV08 NOT_AUTHORIZED.

Только пять существующих потоков S1–S5, без субагентов/новых ИИ-сессий/шестого потока; отдельная существующая Independent Auditor2 остаётся audit-only. Единственный редактор каждого файла — OWNERSHIP.md. До исходных правок сверить D2 и согласовать typed API_SEAMS.md; новые API не создают authority. Главный инженер интегрирует, фиксирует X7/D7 и организует оба независимых аудита. S5 — инженерная квалификация, не независимый аудит. Main/frozenD2 не менять, deployment/merge запрещены до отдельной команды. Все передачи через GitHub. Никаких production данных/credentials. Закрытые F01/A201/A202 сохранить.

## DEV-08 — current authorized assignment, 2026-12-03

DEV-01–07 closed and merged. Active task: docs/development/DEV-08/ENGINEER_PROMPT.txt, complete assigned Transaction Foundation / UnitOfWork scope. Earlier DEV08 prohibitions and historical audit-every-stage merge instructions are superseded only as stated here.

Exactly five EXISTING engineering streams. Each performs its own work personally. No subagents, extra AI sessions, hidden reviewers, workers, sixth stream or layered delegation. Ordinary scripts, compilers, containers and CI allowed. Chief actively delegates independent implementation, normative review and evidence preparation, coordinates architecture, ownership, integration and quality. Do not duplicate work or keep agents busy without useful scope. This rule is permanent for subsequent DEV tasks. Include it directly in every stream assignment.

One physical file has one editor. See OWNERSHIP.md; shared API seams coordinated before integration. GitHub is the only results bridge. Main and frozen D2 immutable in DEV08. No deployment, DEV09 or automatic scope expansion. Missing installer/authority/startup prerequisites remain missing; production stays fail-closed. Isolated checks cannot fabricate product authorization.

Reports start with DEV progress bar of 20 segments plus exact percent and delta, then all five stream bars and ACTIVE/BLOCKED/IDLE/COMPLETE states. Award only verified results using weights 10 baseline/normative/seams,20UoW,15CAS,15idempotency,20audit consistency,20integration/qualification/delivery. Engineering100 does not imply independent PASS.

New owner regulation: DEV08–11 engineering qualification and Chief Auditor subject review; comprehensive second independent audit and accumulated integration at DEV12,18,24 and every six stages thereafter. Exact accepted revisions retained. DEV12 merge requires both audits, applicability and separate owner permission. No interim DEV08 main merge. Existing contract requirements retained. achieved_level=NONE; production_ready=false.

## DEV-09 current authorized assignment — 2026-12-03

Owner supplied docs/development/DEV-09/ENGINEER_PROMPT.txt: DEV08 accepted in limited scope for development continuation; begin DEV09 Registry and Command Dispatch Foundation. This supersedes historical DEV09 bans for this exact scope; do not rewrite frozen DEV08 status or claim a final PASS. Base H8 3bc87d5bd23a82f466fd85f2f1be389467006e9e preserves qualified X8 and D8/H8 evidence. Working branch dev/dev-09-registry-dispatch. Main/frozenD2/frozenDEV08refs unchanged.

Exactly FIVE EXISTING independent engineering streams; each personally executes its own work. No subagents, extra AI/cloud sessions, hidden reviewers/workers, sixth stream or delegation. One file one editor, OWNERSHIP.md. Chief coordinates seams and integration. GitHub only results bridge. No reduced scope, falsified expectations, production authority, raw SQL/direct-send handler bypass. Existing missing identity/session/MFA/installer prerequisites stay absent and fail-closed. Closed synthetic isolated tests only under existing nondefault debug/Linux boundary. Preserve DEV01–08 regressions and semantic meaning. No merge/deployment/production/DEV10. No audit2 until DEV12 comprehensive gate.

DEV09 weights:10 baseline/normative/ownership/seams;20Registry;20Dispatcher;20policy;15contracts/DEV08 integration;15qualification/delivery. Reports use20segment bars, exactpercentage/delta andS1–S5 status.100engineering is not independentPASS. achieved_levelNONE;production_readyfalse.


## DEV-10 current authorized assignment - 2026-12-03

Owner docs/development/DEV-10/ENGINEER_PROMPT.txt authorizes bounded Identity and Session Foundation. DEV09 accepted PASS_FOR_DEV_09_SCOPE_CONTINUATION; base fullH9 727ee179. Preserve DEV08/09 evidence and historical C2FAILED/PARTIAL/C3readonly provenance. Main/frozenD2/DEV09refs unchanged. Exactly five EXISTING streams personally; no subagents/additional AI/cloud sessions/reviewers/sixth stream/delegation. One file one editor OWNERSHIP; Chief API_SEAMS/integration. GitHub only. New product changes require actual DEV10 tests, no retained-only substitute. Preflight runner/collector/nested results/paths/imports/inventory/failure diagnostics before expensive CI. No old test/fixture/validator weakening, synthetic production authority, MFA/stepup/recovery/owneractivation/fulltenantauth/BYOB/liveTelegram/MiniApp/deployment/DEV11/merge/audit2. DEV12 comprehensive gate unchanged. Weights10baseline,20identity,15audience,25session,15integration,15qualification/delivery; regular20segment progress plus allfive states. achievedNONE;production_readyfalse.

## Приоритетное распоряжение владельца — 2026-12-04: FUNCTIONAL_TEST first build

Действует [новое распоряжение владельца](docs/auditor/OWNER_DIRECTIVES/2026-12-04_FUNCTIONAL_TEST_FIRST_BUILD.md). Оно заменяет прежние правила в части глубины FUNCTIONAL_TEST, количества аудиторов и ближайшего merge. Первый уровень — изолированный целостный тестовый билд для проверки функционала и UX, а не production hardening. С DEV-11 Главный аудитор назначает минимально достаточные функциональные пакеты; углублённые проверки откладываются явно, без фиктивного PASS. Для FUNCTIONAL_TEST достаточно одного независимого аудита; STANDARD/HIGH_PRODUCTION сохраняют два. DEV-10 завершить без перезапуска, провести упрощённую приёмку и после PASS слить накопленные DEV-08–10 в main по данному разрешению владельца; только затем назначать DEV-11. Остальные постоянные правила, frozen D2, пять потоков и запрет субагентов сохраняются. Прежние строки о двух обязательных аудитах FUNCTIONAL_TEST и ближайшем DEV-12 merge в этой части заменены.

## DEV-11 — active authorized assignment, 2026-12-04

DEV-01–10 closed and merged; baseline d50824b915e1841bbabf2b3b8ad8e5992c678826. Owner authorizes [DEV-11](docs/development/DEV-11/ENGINEER_PROMPT.txt): minimal functioning MFA, step-up, approval, recovery and browser test client under simplified FUNCTIONAL_TEST. Earlier DEV-11/MFA prohibitions are superseded for this scope. Ownership and bounded integration are in [WORK.md](docs/development/DEV-11/WORK.md). Exactly the five existing streams personally; no subagents/additional AI sessions/sixth stream. GitHub only. Preserve frozen D2 and existing results. One necessary integrated functional run; no industrial hardening or full-history requalification. One independent Chief Auditor; audit2 NOT_REQUIRED for FUNCTIONAL_TEST. Next merge boundary DEV-12; no main merge or automatic DEV-12. production_ready=false; achieved_level=NONE.

## DEV-12 — active authorized assignment, 2026-12-04

DEV-11 accepted PASS_FOR_DEV_11_FUNCTIONAL_TEST_SCOPE, audit1 PASS, audit2 NOT_REQUIRED_FOR_FUNCTIONAL_TEST. Owner authorizes [DEV-12](docs/development/DEV-12/ENGINEER_PROMPT.txt), minimal server authority under the priority 2026-12-04 FUNCTIONAL_TEST regulation, from accepted DEV-11 delivery24f4e7f8bfa7e31826a338e337ca8709a9a5e735/tree5f99cbf117f4bd852196d067aa577b822197b9ce. This supersedes historical DEV-12 prohibitions and former second-audit requirements for this level. Working branch dev/dev-12-authority; main d50824b9 unchanged before acceptance. [Ownership and finite scope](docs/development/DEV-12/WORK.md). Exactly five existing independent streams personally; no subagents/additional AI sessions/reviewers/sixth stream/delegation. GitHub only. Preserve DEV-11, prior tests/results and frozen D2. One connected ten-criterion functional run, no full-history qualification or industrial hardening. Prepared synthetic projects/users/resources allowed; actual project/team creation belongs to its next assignment. One Chief Auditor; audit2 NOT_REQUIRED_FOR_FUNCTIONAL_TEST. After positive acceptance prepare DEV-11–12 integration; no automatic DEV-13 or production deployment. production_ready=false; achieved_level=NONE.

## DEV-11–12 — accepted; final merge preparation, 2026-12-04

Owner confirms PASS_FOR_DEV_11_FUNCTIONAL_TEST_SCOPE and PASS_FOR_DEV_12_FUNCTIONAL_TEST_SCOPE, audit1 PASS, audit2 NOT_REQUIRED_FOR_FUNCTIONAL_TEST. Accepted accumulated candidate d399bb2378a3778f778c2964fc1791b37e1ba9d2/treecf8accdabfc85996a4bd36878dc3bd9a8b5dbf74. [Actual audit record](docs/auditor/DEV-11-12_FINAL_MERGE/AUDIT_RECORD.md) and [merge status](docs/auditor/DEV-11-12_FINAL_MERGE/MERGE_STATUS.md). Only documentary preparation is active; all five streams remain IDLE. No runtime/test/dependency/schema edits, product tests, repeated qualification, second audit or attempt to bypass full-trace publication restrictions. Publish exact merge candidate/tree; change main only after owner permission for that candidate and verify final HEAD/tree. Then report DEV11–12=CLOSED_MERGED to Chief Auditor and await new assignment. DEV-13 not authorized. production_ready=false; achieved_level=NONE.

## DEV-13 — active authorized assignment, 2026-12-04

DEV-01–12 accepted and CLOSED_MERGED at main578a60b25d9b5e857f6d31ac5f2b941e80f85bb3/tree660f37a68531300e656f1af2bb63559c441b341e. Owner authorizes [DEV-13](docs/development/DEV-13/ENGINEER_PROMPT.txt): actual first project, independently confirmed/factor-backed owner activation, invitations/acceptance/team and individual authority under the priority simplified FUNCTIONAL_TEST regulation. This supersedes historical DEV-13 bans and previous merge-preparation-only restrictions for this scope. [Ownership and boundaries](docs/development/DEV-13/WORK.md); branch dev/dev-13-project-team. Exactly five existing independent streams personally; no subagents/extra AI sessions/reviewers/sixth stream/delegation. GitHub artifacts; main/frozen D2 unchanged. No pre-created ready project/team substitution; prepared synthetic users/providers allowed. Reuse DEV-08–12, one connected minimal functional run, no broad requalification or bypass of existing publication blocks. One Chief Auditor, audit2 NOT_REQUIRED_FOR_FUNCTIONAL_TEST. Next comprehensive merge boundary DEV-18; no automatic DEV-14, full BYOB/live Telegram/Mini App/deployment. production_ready=false; achieved_level=NONE.

## DEV-14 — active authorized assignment, 2026-12-04

DEV13 accepted PASS_FOR_DEV_13_FUNCTIONAL_TEST_SCOPE at c8d92f94/treeae6c06ed. Owner authorizes docs/development/DEV-14/ENGINEER_PROMPT.txt: bounded BYOB custody/binding/resources under simplified FUNCTIONAL_TEST. This supersedes historical DEV14/BYOB bans for this exact synthetic scope. Ownership/seams: docs/development/DEV-14/WORK.md. Exactly five existing independent streams personally; no subagents/extra sessions/sixth stream/delegation. GitHub artifacts. Main/frozen D2/prior accepted records preserved. Synthetic token/provider/resources only, no real secrets/users/live Telegram/production. Actual existing Identity/Session/MFA/Registry/Dispatcher/UOW/Authority; no second auth or PG subsystem. One connected ten-criterion functional run, no historical requalification/industrial custody/adversarial/load/rare-failure expansion. One Chief audit, audit2 NOT_REQUIRED_FOR_FUNCTIONAL_TEST; next merge DEV18; no automatic DEV15 or binding rotation/disconnect/transfer. production_ready=false; achieved_level=NONE.


## DEV-15 — active authorized assignment, 2026-12-04

DEV14 accepted PASS_FOR_DEV_14_FUNCTIONAL_TEST_SCOPE at6c036d07/tree123aace4. Owner authorizes docs/development/DEV-15/ENGINEER_PROMPT.txt: bounded BYOB rotate/disconnect/transfer under simplified FUNCTIONAL_TEST. Historical DEV15/lifecycle bans superseded for exact synthetic scope. Ownership/seams: docs/development/DEV-15/WORK.md. Exactly five existing independent streams personally; no subagents/extra sessions/sixth stream/delegation. GitHub only. Continue accumulated DEV13–14, preserve main/frozenD2/accepted evidence. Reuse existing Identity/Session/MFA/Authority/Registry/Dispatcher/UOW and BYOB; no second auth/PG subsystem. Synthetic-only disposable isolated custody without industrial encryption/ledger; no real tokens/users/production/live Telegram/deployment. One connected ten-criterion run; no broad historical/security/load/rare-failure qualification. One Chief audit; audit2 NOT_REQUIRED_FOR_FUNCTIONAL_TEST. Next merge DEV18; no automatic DEV16. production_ready=false; achieved_level=NONE.


## DEV-16 — active authorized assignment, 2026-12-04

DEV15 accepted PASS_FOR_DEV_15_FUNCTIONAL_TEST_SCOPE at3ba077ae/tree18913c13. Owner authorizes docs/development/DEV-16/ENGINEER_PROMPT.txt: bounded synthetic Event Ingress, Inbox and observable facts under simplified FUNCTIONAL_TEST. Historical DEV16 prohibitions superseded for exact scope. Ownership/seams: docs/development/DEV-16/WORK.md. Exactly five existing independent streams personally; no subagents/extra sessions/sixth stream/delegation. GitHub only. Continue accumulated DEV13–15; preserve main/frozenD2/accepted evidence. Reuse Registry/Dispatcher/UOW/Identity/Session/Authority/BYOB, same PG aggregate, no second auth/PG subsystem. Current binding/resource resolved server-side at receive and NEW consumer effects; bot/update dedup, per-consumer markers/results, distinct observed facts; no Update-created authority or fake external success. Synthetic-only isolated disposable profile; no real users/secrets/live Telegram/production/deployment. One connected ten-criterion run; no industrial queues/security/load/rare-failure/full-history expansion. No external effect queue (next task). One Chief audit; audit2 NOT_REQUIRED_FOR_FUNCTIONAL_TEST. Next merge DEV18; no automatic DEV17. production_ready=false; achieved_level=NONE.


## DEV-17 — active authorized assignment, 2026-12-04

DEV16 accepted PASS_FOR_DEV_16_FUNCTIONAL_TEST_SCOPE at146b1595/tree468fe025. Owner authorizes docs/development/DEV-17/ENGINEER_PROMPT.txt: bounded synthetic Outbox, Effects and UNKNOWN under simplified FUNCTIONAL_TEST. Historical DEV17/effect-queue bans superseded for exact scope. Ownership/seams: docs/development/DEV-17/WORK.md. Exactly five existing independent streams personally; no subagents/extra sessions/sixth stream/delegation. GitHub only. Continue accumulated DEV13–16, preserve main/frozenD2/accepted evidence. Reuse Registry/Dispatcher/UOW/Identity/Session/Authority/BYOB/Inbox and same PG aggregate; no second auth engine. Current pinned initiating authority and binding/resource checks before send; atomic action/outbox, durable attempts/fences; executor outside SQL; confirmed synthetic/definite no-application/UNKNOWN distinct. No automatic success/retry for possible sends, no unsent cancellation rewriting UNKNOWN. Synthetic-only disposable isolated profile; no real users/secrets/live Telegram/production/deployment. One connected ten-criterion run; industrial leases/scaling/concurrency/security/load/rare-failure/full-history work deferred. One Chief audit; audit2 NOT_REQUIRED_FOR_FUNCTIONAL_TEST. No automatic DEV18 or merge before DEV18 acceptance. production_ready=false; achieved_level=NONE.


## DEV-18 — active authorized assignment, 2026-12-04

DEV17 accepted PASS_FOR_DEV_17_FUNCTIONAL_TEST_SCOPE at18112735/treee73945d6. Owner authorizes docs/development/DEV-18/ENGINEER_PROMPT.txt: bounded RuleSpec/evaluator under simplified FUNCTIONAL_TEST. Historical DEV18 prohibitions superseded for exact scope. Ownership/seams: docs/development/DEV-18/WORK.md. Exactly five existing independent streams personally; no subagents/extra sessions/sixth stream/delegation. GitHub only. Continue accumulated DEV13–17; preserve main/frozenD2/accepted evidence. Canonical schema and RULES-2 numeric limits apply to accepted formats, real local units/deadline/allocation guards, allowlisted warn/review/restrict and bounded RE2-compatible regex. Existing Registry/Dispatcher/UOW/events/current server contexts, no client authority or evaluator I/O/secret/code-execution ports. PREVIEW never queues effects/sends or modifies original observed facts. No automatic stateful detectors/anti-flood/distributed quotas/industrial evaluator/full-history qualification. One connected ten-criterion run; one Chief audit, audit2 NOT_REQUIRED_FOR_FUNCTIONAL_TEST. After actual DEV18 PASS prepare document-only accumulated DEV13–18 merge candidate with accepted audits, preserving product files; exact READY_FOR_MAIN_MERGE, fast-forward ONLY after owner's permission on that candidate. No extra industrial merge checks/audit2; no automatic DEV19. production_ready=false; achieved_level=NONE.

## DEV-18 accepted bounded scope; accumulated merge gate — 2026-12-04

Chief audit a7ecb34bd0462df2b6bbfd89143eb0fca4e630f6 accepts delivery14e3ac186c7ae7f3eac0e349aafb36c7dad84441/tree2ce90287671c3461f71529370b5539779f5bb8a1 as PASS_FOR_DEV_18_BOUNDED_FUNCTIONAL_TEST_SCOPE, ten criteria PASS. Same connected scenario: two retained failures, concrete raw-preserving decode fix, necessary functional03 confirmation PASS; no more tests after PASS. Five existing streams100 IDLE. Audit2 NOT_REQUIRED. Actual audit explicitly withholds READY_FOR_MAIN_MERGE pending F14-01/F14-02/F17-01/F17-02, absent from owner's published DEV18 task. See docs/auditor/DEV-13-18_FINAL_MERGE/AUDIT_RECORD.md for exact conclusions and remaining scope. Preserve accepted Source/product/tests/dependencies/schemas and six original reports. Await owner direction to authorize that four-item closure or explicitly defer it; do not silently expand DEV18 or label PARTIAL as READY. Main578a60b3 unchanged; no merge without separate owner approval of exact final candidate, no DEV19. production_ready=false; achieved_level=NONE.



## DEV-13–18 merge gate — Chief Auditor correction, 2026-12-04

The four F14-01, F14-02, F17-01, F17-02 cases mentioned in docs/auditor/DEV-13-18_FINAL_MERGE/AUDIT_RECORD.md are NOT extra prerequisites for this merge. The later [Chief Auditor correction](docs/auditor/DEV-13-18_FINAL_MERGE/GATE_CORRECTION_2026-12-04.md) governs this narrow disposition: three cases deferred to later FUNCTIONAL_TEST and stale lease/fence adversarial case to STANDARD. None is PASS. Accepted DEV13–18 product and original audit reports remain unchanged. Engineer may prepare document-only READY_FOR_MAIN_MERGE on the exact candidate; main fast-forward needs separate owner approval. Do not run further product qualification just for merge or start DEV19 automatically.

## DEV-19 — active owner-authorized assignment, 2026-12-05

DEV01–18 accepted and CLOSED_MERGED at main77fd56309a22e07ee6363128e3b69d2c8b1195ee/treee6551e070e509be009301e7bb89565f1ffffc8b3. Owner authorizes docs/development/DEV-19/ENGINEER_PROMPT.txt: Causal Budget, Atomic Plan and Kill Switch under priority simplified FUNCTIONAL_TEST. Historical DEV19 bans superseded for this exact synthetic scope. Branch dev/dev-19-causal-budget, ownership/seams docs/development/DEV-19/WORK.md. Exactly five EXISTING independent streams personally; NO subagents/additional AI sessions/reviewers/sixth stream/delegation. GitHub only. Reuse accepted Inbox/Outbox/RuleSpec/evaluator/Registry/Dispatcher/UOW/current Session/Authority/BYOB and same PG aggregate. Real durable local reservation before evaluation, whole-plan-or-zero atomic E2/Outbox, stable causal/evaluation dedup, current kill epochs before unsent execution; UNKNOWN preserved. RULES-2 bounds apply to implemented route. No production/live Telegram/real data/secrets/distributed industrial quotas/detectors/full-history qualification. Four deferred F14/F17 items remain deferred, not PASS, not DEV19. One connected ten-criterion run, one Chief audit, audit2 NOT_REQUIRED_FOR_FUNCTIONAL_TEST. Preserve main/frozenD2/prior accepted records. Next accumulated mergeDEV24; no automatic DEV20. production_ready=false; achieved_level=NONE.

## DEV-20 — active owner-authorized assignment, 2026-12-05

DEV19 accepted PASS_FOR_DEV_19_FUNCTIONAL_TEST_SCOPE at78eb9f3a59715ea2e70fea8df79f61d66830c009/tree7f4385d2854b8fea8053949d252cbf171375895e, audit e3d10ac49d6af3b46c93f00e121cea269816425e. Owner authorizes docs/development/DEV-20/ENGINEER_PROMPT.txt: Support Tickets and Lifecycle under simplified FUNCTIONAL_TEST. Historical DEV20 bans superseded for this exact synthetic scope; branchdev/dev-20-support-tickets, ownership/seams WORK.md. Exactly five EXISTING streams personally; NO subagents/extra AI sessions/reviewers/sixth stream/delegation. GitHub only. Reuse current Session/Authority/Registry/Dispatcher/same PG aggregate UOW; durable ticket/messages/history/versions/current OWN/QUEUE visibility and explicit scoped staff grants, valid lifecycle and hours. APPEAL authorized basis persists, case decisions never pretend external execution. No OP_CASE/fullJIT/GUI/notification/tariff/industrial/full-history expansion. Four deferred F14/F17 remain deferred, nonePASS/notDEV20. One connected ten-criterion run and one Chief audit, audit2 NOT_REQUIRED; main/frozenD2/prior results unchanged. NextmergeDEV24, no automaticDEV21. production_ready=false; achieved_level=NONE.


## ANTIGRAVITY SWARM — ROOT + S1–S10

Приоритетное прямое распоряжение владельца от 2026-12-05 (ANTIGRAVITY-MIGRATION-02). Заменяет прежнее ограничение пятью облачными потоками Codex и действует для всей последующей работы в Google Antigravity до нового явного распоряжения владельца. Все исторические разделы выше сохраняются как запись истории и не удаляются.

- **Один главный инженер `ROOT`:** координатор роя в Antigravity. Только `ROOT` создаёт, настраивает и координирует инженерные потоки, назначает физическое владение файлами, согласует реальные интерфейсы/seams, интегрирует подтверждённый код, фиксирует `Source`/`tree` перед прогоном и отвечает за итоговую поставку (`HANDOFF`).
- **Максимум десять самостоятельных инженерных потоков:** пул строго ограничен именами **`s1`**, **`s2`**, **`s3`**, **`s4`**, **`s5`**, **`s6`**, **`s7`**, **`s8`**, **`s9`**, **`s10`** (`S1–S10`). Дополнительные инженерные потоки сверх `s1`–`s10` и пробные агенты запрещены.
- **Категорический запрет вложенного ИИ-делегирования у потоков:** каждому потоку `s1`–`s10` запрещено вызывать `swarm` (`add` и др.), `invoke_subagent`, запускать вложенные рои, дочерних ИИ-агентов, дополнительных помощников и ИИ-проверяющих. Каждый поток выполняет порученную часть лично; обычные неагентные инструменты (компилятор, валидаторы, скрипты) разрешены в пределах задания.
- **Незадействованные потоки остаются `IDLE`:** потоки без активного задания остаются в состоянии `waiting`/`IDLE` без создания искусственной работы; `kill` не используется для обычной паузы.
- **Один физический файл — один назначенный редактор:** владение фиксируется `ROOT` до параллельной работы в рамках конкретного DEV-пакета.
- **GitHub — единый источник инженерных артефактов:** все ветки, исходники, безопасные сводки и handoff передаются через GitHub (`https://github.com/Burn2288/Genezis-Platform`).
- **Среда исполнения CI:** владелец утвердил GitHub Actions (GitHub-hosted Linux runner, изолированный `workflow_dispatch`, Rust/Cargo `1.85.0`, существующие `Cargo.lock`, `vendor/*` patches, Python 3, Docker, OpenSSL, изолированный PostgreSQL test contour) без production secrets и без публикации приватных traces/значений.
- **Независимая приёмка:** выполняется внешним Главным аудитором в ChatGPT (`Аудитор Genezis_Platform 7`). Инженер и потоки не присваивают себе независимый `PASS`.
- **Текущий уровень и границы:** действует приоритетная политика `FUNCTIONAL_TEST` (`audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`). Сохраняются отложенные требования `F14-01`, `F14-02`, `F17-02` (`DEFERRED_TO_LATER_FUNCTIONAL_TEST`) и `F17-01` (`DEFERRED_TO_STANDARD`), ни один не `PASS`. Следующий рубеж слияния — `DEV-24`. `DEV-21=NOT_STARTED`, `production_ready=false`, `achieved_level=NONE`. Переход к новым DEV запрещён без отдельного задания Главного аудитора.

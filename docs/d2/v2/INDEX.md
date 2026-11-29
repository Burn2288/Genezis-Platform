# GENEZIS D2/v2 — контрактный манифест

Статус `RESUME_IN_PROGRESS`: владелец возобновил только остаток документации по [D2-RESUME-01](../../auditor/OWNER_DIRECTIVES/2026-11-29_D2-RESUME-01.txt). Исходный сохранённый пакет c30fb709d4d3e1bbddb64187d5ccaf55d049313b не запускается заново целиком. Единый текущий остаток DOC-P01…DOC-P08 — [CORRECTION_MAP](CORRECTION_MAP.md#d2-resume-01--единый-реестр-остатка). [Отчёт паузы](PAUSE_HANDOFF_2026-11-29.md) и ранний [интеграционный журнал](INTEGRATION_REVIEW.md) сохраняют историю source cuts, не самостоятельный текущий запрет разрешённой документарной работы. READY ещё не установлен.

## Текущий нормативный слой

Организационные ограничения определяются [корневым AGENTS.md](../../../AGENTS.md) и [распоряжением владельца](../../auditor/OWNER_DIRECTIVES/2026-11-28_NO_SUBAGENTS.md), exact source `8f8a08cf593b5a858bf1b907b5c8930bc57c5a71`: только пять существующих самостоятельных потоков; создавать, запускать, возобновлять или назначать работу дочерним ИИ-исполнителям запрещено. Новая прямая команда владельца о паузе2026-11-29 заменила прежнее ожидание продолжения текущего прохода. Все потоки остановлены; следующие задания возможны только после явного возобновления и содержат полное действующее правило в теле сообщения. Прежние30 work-package rows сохраняют историю и проверяемые требования, но не требуют30 автономных задач или новых процессов. Исторические17 дочерних контекстов не являются планом дальнейшей организации. Делегация проектных решений не отменяет запрет субагентов или текущую паузу.

| Область | Читать |
| --- | --- |
| Scope, приоритет и происхождение | [01 Manifest](01_MANIFEST.md), [Source register](SOURCE_REGISTER.md), [каталог функций](FEATURE_CATALOG.csv) |
| Принятые решения и архитектура | [02 Decisions](02_DECISIONS.md), [03 Architecture](03_ARCHITECTURE.md), [04 Glossary](04_GLOSSARY.md), [Core strategy](decisions/CORE-STRATEGY.md), [параметры](decisions/PARAMETER_REGISTRY.md) |
| Пользовательские пути | [05 UX](05_UX.md), [06 Onboarding](06_ONBOARDING.md), [07 Support](07_SUPPORT_ENTITLEMENTS_UX.md), [actions](UX_ACTIONS.csv), [screens](SCREEN_CATALOG.csv) |
| API, данные и протоколы | [08 Contracts](08_CONTRACTS.md), [09 Data](09_DATA.md), [10 Delivery](10_DELIVERY_STATES.md), [11 Telegram/Registry](11_TELEGRAM_REGISTRY.md) |
| Машинные каталоги | [public commands](COMMAND_CATALOG.json), [internal protocols](INTERNAL_PROTOCOLS.json), [events](EVENT_CATALOG.json), [fields](DATA_DICTIONARY.csv), [transitions](STATE_TRANSITIONS.csv), [automata](AUTOMATA_INVENTORY.csv) |
| Auth, privacy и правила | [12 Auth/privacy](12_AUTH_PRIVACY.md), [13 RuleSpec](13_RULESPEC.md), [capabilities](CAPABILITY_MATRIX.csv) |
| Сборка и эксплуатация | [14 Operations](14_OPERATIONS.md), [Build/run/config](BUILD_RUN_CONFIG.md), [операционное хранение и установка](OPERATIONAL_STORAGE.md) |
| Независимая OP-авторизация и аварийное восстановление | [OP security](OP_SECURITY.md), [OP storage](OP_STORAGE.md), [OP contracts](OP_CONTRACTS.json), [cold restore](COLD_RESTORE.md), [cold storage](COLD_RESTORE_STORAGE.md), [cold ports](COLD_RESTORE_PORTS.json) |
| Приёмка и примеры | [15 Acceptance](15_ACCEPTANCE.md), [три уровня](IMPLEMENTATION_LEVEL_MATRIX.csv), [требования](REQUIREMENTS_TRACEABILITY.csv), [поля](FIELD_ACCEPTANCE_MATRIX.csv), [примеры](examples/INDEX.md) |

Дополнительные принятые решения главного инженера: [compute reservation](decisions/CE-R1-EVAL-01.md), [первичный MFA](decisions/CE-R1-AUTH-01.md), [первый MFA приглашённых ролей](decisions/CE-R1-AUTH-02.md). Их автор — `CHIEF_ENGINEER_UNDER_OWNER_DELEGATION`. [Прямое подтверждение полномочий на публикации](decisions/OWNER_PUBLICATION_AUTHORITY.md) сохраняет точный текст владельца и разрешение технического отказа после проверки первичного human-источника.

## Доказательства и история

[Changelog коррекции](CHANGELOG.md) сопоставляет D2/v2 с проверенным subject и отделяет выполненные изменения от оставшихся интеграционных проверок.

[Карта коррекции A01–A10/O-01/GOV-01](CORRECTION_MAP.md) показывает нормативные артефакты и текущий рубеж проверки каждого замечания; промежуточная карта не присваивает closure или независимый PASS.

Корневой [CURRENT_D2R1_RECOVERY_TASK.md](../../../CURRENT_D2R1_RECOVERY_TASK.md) — ненормативный checkpoint Stream4, exact source `b32429d07bd99ed9bd5a1184bd885f2258651f5c`. Он сохранён для происхождения cold-recovery поставки; её текущая peer-проверка и каноническая интеграция не выводятся из статуса этого исторического задания.

Корневой [CURRENT_D2R1_TASK.md](../../../CURRENT_D2R1_TASK.md) сохраняется побайтово как task-checkpoint Stream4 из `cd4096ba08bf4c8bb325a7682feb438eb55160f8`. Это источник процессного evidence той поставки, не текущее задание главному инженеру и не нормативный статус всего проекта. Действующие организационные инструкции задаёт AGENTS.md, а текущую готовность — этот INDEX и единый итоговый handoff. Component manifests читаются на указанных source cuts; общий MANIFEST проверяет актуальную интегрированную поставку.

[Повторная проверка оригиналов главным инженером](evidence/chief/SOURCE_RECHECK.md) отделяет проверку всех211 архивных payloads от текущего предметного перечитывания. [Воспроизведение исходного аудита](evidence/chief/BASELINE_REPRODUCTION.json) относится к историческому subject3564b6b, а не к прохождению исправленного кандидата. [Интерфейс документарных проверок](evidence/stream-5/CHECK_INTERFACE.md) определяет schemas, refs, полные записи, typed joins, календарные controls и ограничения выводов.

Каталоги `evidence/` и ранние интерфейсные срезы служат provenance и историей рецензий. Они не задают параллельные текущие параметры вместо нормативных разделов и принятых решений. Изменение current contract требует синхронизации полного графа source→actor/assurance→UI/input→contract→writer/store→state/TX→outcome→read→acceptance. Общий A-ID, совпадающее имя поля или число файлов не закрывают эту цепочку.

[D2/v1](../v1/INDEX.md), D1, checkpoint и аудиторские пакеты сохраняются. Последняя независимая оценка около65% относится к subject3564b6b; новый процент главный инженер не назначает.

## Граница этапа

Все implementation levels остаются `NONE`; product/runtime/live `NOT_RUN`. Конфигурационные команды, SQL, UX и build invocations — спецификация будущей реализации. Реальные имена ответственных, credentials, домены, оплаченный provider и live measurements остаются типизированными deployment inputs с проверками и рубежами заполнения. Документарный выбор не подменяет их фактическое наличие.

Полный готовый кандидат передаётся как `READY_FOR_D2_REAUDIT`, без самостоятельного независимого PASS. После окончательной независимой приёмки документации — `DOCUMENTATION_FROZEN_WAITING_OWNER_DEVELOPMENT_COMMAND`; следующая разработка требует отдельной явной команды владельца.

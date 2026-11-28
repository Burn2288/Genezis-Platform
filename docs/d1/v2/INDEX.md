# GENEZIS D1 v2 · коррекция R1

Целевая документация платформы управления Telegram-сообществами. Последовательность поставки — Core, его проверка, затем Mini App. Реализация требует новой явной команды владельца с областью работ. [Карта v1 → v2](CHANGELOG_R1.md).

| Порядок чтения | Артефакты |
| --- | --- |
| Источники и решения | [Реестр](01_SOURCE_REGISTER.md), [принятая база](02_BASELINE_AND_DECISIONS.md), [решения и конфликты](15_OPEN_DECISIONS_AND_CONFLICTS.md) |
| Пользовательские сценарии | [Продукт](03_PRODUCT_SPEC.md), [домен](04_DOMAIN_MODEL.md), [пути пользователей](05_USER_JOURNEYS.md), [Mini App](06_MINI_APP_SPEC.md) |
| Технические контракты | [Telegram](07_TELEGRAM_CAPABILITIES.md), [Core/API](08_CORE_AND_API_CONTRACTS.md), [состояния и восстановление](09_STATES_AND_RECOVERY.md), [идентичность и права](10_IDENTITY_AND_PERMISSIONS.md), [данные и злоупотребления](11_DATA_PRIVACY_AND_ABUSE.md) |
| Эксплуатация и поставка | [Модерация и рынок](12_MODERATION_AND_MARKET.md), [эксплуатация](13_OPERATIONS_AND_NFR.md), [план и приёмка](14_ROADMAP_AND_ACCEPTANCE.md) |
| Доказательства | [Traceability](REQUIREMENTS_TRACEABILITY.csv), [закрытие 30 пакетов](FINAL_CLOSURE_MATRIX.csv), [первичные нормы R1](evidence/r1/VERIFIED_SOURCE_LEDGER.md), [покрытие архива](evidence/SOURCE_INVENTORY.csv), [валидация](evidence/VALIDATION.md), [манифест](evidence/MANIFEST.json), [передача аудитору](AUDITOR_HANDOFF.md) |

Сценарии A-01…A-60 описывают будущую приёмку. Источники и развилки Q-01…Q-22 сохранены. Файлы `evidence/streams/`, `COORDINATION_BASELINE.md` и прежние заметки интеграции сохранены как исторические срезы v1. Их статусы и манифесты относятся к исходным коммитам. Актуальное состояние пакетов и дочерних задач находится в [матрице закрытия](FINAL_CLOSURE_MATRIX.csv) и [передаче](AUDITOR_HANDOFF.md).

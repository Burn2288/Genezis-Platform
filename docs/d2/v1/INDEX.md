# GENEZIS D2 · инженерный манифест

Candidate полного принятого проекта. Обязательные нормы сохранены, конкретные рекомендации имеют статус PROPOSED до решения уполномоченного лица. Разработка следует отдельной команде владельца. [Карта D1 → D2](CHANGELOG.md).

| Область | Канонические артефакты |
| --- | --- |
| Нормы и решения | [Манифест](01_MANIFEST.md), [источники](SOURCE_REGISTER.md), [каталог функций](FEATURE_CATALOG.csv), [решения](02_DECISIONS.md), [candidate](decisions/DESIGN_CANDIDATE.md) |
| Архитектура | [Модули](03_ARCHITECTURE.md), [типы и язык](04_GLOSSARY.md) |
| Пользовательский опыт | [UX](05_UX.md), [onboarding](06_ONBOARDING.md), [поддержка](07_SUPPORT_ENTITLEMENTS_UX.md), [действия](UX_ACTIONS.csv), [экраны](SCREEN_CATALOG.csv) |
| Формализация | [Контракты](08_CONTRACTS.md), [данные](09_DATA.md), [состояния и доставка](10_DELIVERY_STATES.md), [Telegram/Registry](11_TELEGRAM_REGISTRY.md), [команды](COMMAND_CATALOG.json), [события](EVENT_CATALOG.json) |
| Приёмка | [Будущие критерии](15_ACCEPTANCE.md), [три уровня](IMPLEMENTATION_LEVEL_MATRIX.csv), [трассировка](REQUIREMENTS_TRACEABILITY.csv) |
| Безопасность и эксплуатация | [Auth и privacy](12_AUTH_PRIVACY.md), [полномочия](CAPABILITY_MATRIX.csv), [RuleSpec](13_RULESPEC.md), [эксплуатация](14_OPERATIONS.md) |
| Источники истины | [Схемы](schemas/), [внутренние процедуры](INTERNAL_PROTOCOLS.json), [полевой словарь](DATA_DICTIONARY.csv), [переходы](STATE_TRANSITIONS.csv), [полевые критерии](FIELD_ACCEPTANCE_MATRIX.csv) |
| Решения владельца | [Пакет выбора](decisions/OWNER_DECISION_PACKET.md), [исторический Core](decisions/CORE_STRATEGY.md) |
| Передача и проверки | [Handoff](AUDITOR_HANDOFF.md), [30 пакетов](FINAL_CLOSURE_MATRIX.csv), [24 gates](evidence/ACCEPTANCE_GATES.csv), [валидация](VALIDATION.md), [машинный индекс](MACHINE_READABLE_INDEX.json), [манифест](MANIFEST.json) |

Проверенный D1 v2 имеет PASS_FOR_D1_CORRECTION_SCOPE. Его исторические доказательства не присваивают D2 независимой приёмки. Продуктовые semantic-negative, runtime и live имеют статус NOT_RUN.

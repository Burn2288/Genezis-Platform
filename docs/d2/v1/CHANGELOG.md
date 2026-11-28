# D1 v2 → D2. Карта версии

Принятая адресная D1 v2 закреплена на cff2e1bce49084af8aed615217e292dd752ca9ed. Полный D2 начат по f0d28357a1d5912b86778ead93d6ebbc6d172101. Промежуточный checkpoint сохранён на 9e73ab718a0baf8576f64db90a4c05e3d8ce2a57. Продолжение аудитора закреплено на 076f5ce6a2c33482077fbbe70976656d24dfc212.

| D1 v2 | Каноническая D2 |
| --- | --- |
| 01_SOURCE_REGISTER, 02_BASELINE | SOURCE_REGISTER, 01_MANIFEST, FEATURE_CATALOG |
| 03_PRODUCT_SPEC, 04_DOMAIN_MODEL | 01_MANIFEST, 03_ARCHITECTURE, 04_GLOSSARY, 09_DATA, DATA_DICTIONARY |
| 05_USER_JOURNEYS, 06_MINI_APP | 05_UX, 06_ONBOARDING, 07_SUPPORT_ENTITLEMENTS_UX, SCREEN_CATALOG, UX_ACTIONS |
| 07_TELEGRAM_CAPABILITIES | 11_TELEGRAM_REGISTRY |
| 08_CORE_AND_API_CONTRACTS | 08_CONTRACTS, COMMAND_CATALOG, EVENT_CATALOG, INTERNAL_PROTOCOLS, schemas |
| 09_STATES_AND_RECOVERY | 10_DELIVERY_STATES, STATE_TRANSITIONS, 09_DATA |
| 10_IDENTITY_AND_PERMISSIONS, 11_DATA_PRIVACY | 12_AUTH_PRIVACY, CAPABILITY_MATRIX, internal protocols и entity schemas |
| 12_MODERATION_AND_MARKET | 13_RULESPEC и нормативные категории FEATURE_CATALOG. Рыночные предложения имеют отдельный scope. |
| 13_OPERATIONS_AND_NFR | 14_OPERATIONS |
| 14_ROADMAP_AND_ACCEPTANCE | 15_ACCEPTANCE, IMPLEMENTATION_LEVEL_MATRIX, examples |
| 15_OPEN_DECISIONS | 02_DECISIONS, decisions/DESIGN_CANDIDATE, decisions/OWNER_DECISION_PACKET |

U-01…U-11, Q-01…Q-22, A-01…A-60, CR-01…CR-18 и AUTH-01/HANDLE-01/REG-01/RULE-BOUND-01 сохраняют происхождение. CR-семейства раскрыты в дочерние операции. Внутренний server writer не становится публичным endpoint. Новые ID имеют отдельные определения.

N-01 закрывается явным разделением сообщений исполнителей о чтении и независимой проверки байтов/норм. N-02 закрывается канонической навигацией D2; исторические промежуточные отчёты в evidence сохраняют свой subject SHA. N-03 различает аудиторский пакет R1 и инженерную коррекцию, даты новых проверок имеют UTC/offset.

Отказы публикации S4 сохранены как история. Проверенный publication candidate прошёл source review, затем был опубликован после прямого разрешения владельца в Stream 4. Последующие проверенные документальные изменения были разрешены владельцем там же. Актуальные статусы — FINAL_CLOSURE_MATRIX и текущий ledger интеграции, прежние BLOCKED-строки отражают свои исторические срезы.

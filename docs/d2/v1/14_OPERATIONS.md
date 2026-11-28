# Эксплуатация, custody и восстановление

D2-S4-05/06. Документарный candidate C-S4-OPS-1, параметры PROPOSED. Нормы ACCEPTED из O-02…O-05, SEC-03/06, TB-09 и D1 v2. Источники закреплены на f0d28357a1d5912b86778ead93d6ebbc6d172101, принятый D1 — cff2e1bce49084af8aed615217e292dd752ca9ed. [Пакет D2](../../auditor/D2-CONTRACT-MANIFEST-2026-11-28/CHIEF_ENGINEER_PROMPT.txt) · [Ledger](../../d1/v2/evidence/r1/VERIFIED_SOURCE_LEDGER.md). Параметры требуют согласования Q-13/Q-14/Q-16/Q-20. Измерения эксплуатации ещё не проводились.

## Целевой candidate сборки и конфигурации

PROPOSED: один Rust modular monolith, один PostgreSQL 16 primary, один изолированный secret store, одна primary region. Десять логических модулей сохраняют scoped ports, tenant-ключи и отдельные полномочия, даже при общем процессе. PROPOSED target baseline: Rust 1.85.0, PostgreSQL 16.8, Tokio 1.43.0, serde 1.0.218, serde_json 1.0.139, sqlx 0.8.3 и rustls 0.23.23. Это воспроизводимый кандидат для оценки совместимости, без утверждения актуальности security patch level. Перед отдельным разрешённым этапом реализации проверить advisories и совместимость восстановленных исходников; исправление patch version оформляется новой dependency revision и lockfile. Lockfile и toolchain manifest фиксируют точные транзитивные версии и digest. Product artifact содержит commit/tree, dependency lock hash, schema version, rules schema version и reproducible build digest. Неподтверждённый исторический checkout не считается исходником сборки.

| Config key | Тип, candidate и валидация | Применение |
| --- | --- | --- |
| deployment_id, region_id | opaque string 1…128 | Обязательны при загрузке; не клиентские selectors. |
| config_version | integer >=1 | CAS публикации. Откат создаёт новую версию. |
| db_secret_ref, bot_secret_store_ref | opaque string 1…128 | Ссылки на закрытый контур, без значений в конфигурационной выдаче. |
| ingress_max_bytes | integer 65536 | Отказ INPUT_TOO_LARGE до парсинга. |
| queue_per_tenant | integer 1000 | Admission отклоняется QUEUE_FULL до принятия мутации с эффектом. |
| worker_concurrency | integer 4, range 1…16 | Общий лимит, fairness по Tenant. |
| max_attempts | integer 5, range 1…10 | Только доказанно повторяемые эффекты. UNKNOWN идёт на reconciliation. |
| retry_seconds | [1,5,30,120,600] | Respect внешнего retry-after. Deadline и proof проверяются заново. |
| audit_required | boolean true | SEC-03 защищённые действия запрещены при недоступной записи аудита. |
| external_effects_enabled | boolean false default | Включение требует отдельного допуска среды; не обход scope и proof. |
| support_window | string UTC interval, candidate Monday–Friday 07:00–15:00 UTC | Q-20 утверждает часы и ответственного до live-пилота. Праздники и escalation owner задаются отдельным календарём. |

Admission резервирует место очереди в той же транзакции, что мутация, audit и outbox intent. Конкурентное исчерпание квоты откатывает весь transaction set с QUEUE_FULL. Проверка глубины до транзакции служит подсказкой и не разрешает принять мутацию без места для её обязательного эффекта.

Неизвестный обязательный key, неверный тип, ссылка на отсутствующий секрет или несовместимая версия запрещают активацию новой config. Предыдущая корректная версия продолжает применяться, если её секреты и epoch действительны. Readiness показывает безопасный код CONFIG_INVALID. Config update и audit фиксируются одной локальной транзакцией, секретные значения туда не входят.

Release-процедура будущей реализации: проверить исходный commit и dependency lock; создать artifact в изолированной сборке; проверить schema compatibility и миграцию на синтетической копии; сформировать release manifest; получить предусмотренные два независимых аудита и merge evidence для заявленного уровня; оператор с JIT выбирает artifact digest и config revision; остановить admission несовместимых мутаций; применить отдельно версионированную миграцию; активировать artifact; проверить health/readiness и безопасные синтетические probes; открыть admission после проверки epochs. Ошибка до переключения сохраняет старую версию. После изменения схемы rollback возможен лишь к artifact с заявленной совместимостью; иначе forward-fix и закрытый admission. Удалённые данные и отозванные grants не возвращаются rollback.

## Наблюдаемость и точные записи

DiagnosticRecord имеет required поля record_id, correlation_id, deployment_id, component (opaque strings <=128), occurred_at (RFC3339 UTC), severity (INFO/WARN/ERROR), code (allowlist enum), config_version (positive integer), result (SUCCEEDED/DENIED/STOPPED/UNKNOWN). tenant_id/resource_id/operation_id/attempt_id nullable opaque strings, только если scoped запись требует их. Допустимый enum code: CONFIG_INVALID, INPUT_TOO_LARGE, QUEUE_FULL, STORAGE_UNAVAILABLE, AUDIT_UNAVAILABLE, STEP_UP_REQUIRED, STEP_UP_EXPIRED, JIT_EXPIRED, JIT_REVOKED, APPROVAL_REQUIRED, BINDING_REVOKED, TELEGRAM_RIGHTS_UNCONFIRMED, EXTERNAL_OUTCOME_UNKNOWN, RULE_BUDGET_EXCEEDED, RULE_RECURSION_BLOCKED, RULE_DISABLED, RESTORE_WATERMARK_UNAVAILABLE, OPERATION_SUCCEEDED. Расширение enum требует новой версии диагностического контракта. labels ограничены именованными полями, свободное metadata отсутствует. Эксплуатационная агрегированная проекция исключает tenant content. Поле actor_ref доступно только scoped audit. Токены, initData, proof, challenge, сырые conversation payload, ответы анкет и fingerprint запрещены.

PROPOSED retention: эксплуатационные записи 14 суток, security audit 90 суток, закрытые Operation/attempt 30 суток; Q-13 и профильная проверка обязательны до реальных данных. Удаления и privacy watermarks удерживаются минимум весь срок существования backup плюс 7 суток, без удалённых полей. Метрики используют низкую cardinality component/code/result, без user/handle/UID labels.

| Метрика | Сигнал и действие candidate |
| --- | --- |
| oldest_pending_seconds | >60 s в течение 5 min — предупреждение; >300 s — admission внешних мутаций приостановлен по affected scope. |
| queue_depth / limit | >80% 5 min — предупреждение; 100% — QUEUE_FULL без принятия. |
| unknown_operations | Любой UNKNOWN старше 15 min создаёт case; автоматического replay нет. |
| audit_write_failures | Любая ошибка блокирует защищённые мутации и OP/JIT до восстановления записи. |
| rule_budget_stops | 3 остановки одной версии за 5 min — предложенное auto-disable и review; опубликованное правило не удаляется. |
| restore_age / restore_duration | RPO <=1 h, RTO <=4 h дневного окна — предложенные цели. Измерять по последней пригодной копии и времени до завершения reconciliation. |
| local_read_latency | p95 <=1 s при 1 Tenant, 2 Resource и 20 синтетических одновременных сессиях. Внешнее ожидание измеряется отдельно. |

## Runbooks

Каждый запуск runbook создаёт Case с case_id, reason_code, affected scope, assigned OP, started_at, approved_action, expected_version и результатом. OP использует отдельную identity, phishing-resistant MFA и case-bound JIT. Истечение, отзыв, отсутствие нужного approval или сбой MFA/аудита блокируют следующий шаг.

| Случай | Последовательность и критерий выхода |
| --- | --- |
| Потеря DB | Закрыть admission мутаций, остановить новые внешние отправки, отметить readiness STORAGE_UNAVAILABLE. Незавершённые попытки с возможной отправкой сохранить UNKNOWN после восстановления. Проверить durable commit и outbox до возобновления. |
| Таймаут Telegram | Зафиксировать attempt UNKNOWN и время возможной отправки; запретить слепой retry; выполнить доступный read-back. Совместимое наблюдение закрывает исход попытки; отсутствие достаточного наблюдения оставляет case открытым. |
| Потеря прав бота | Приостановить scope, поднять binding epoch при отзыве, уведомить владельца безопасным кодом. Восстановить только после подтверждения новых прав, текущего actor capability и reconciliation. |
| Компрометация секрета | Заблокировать credential version и задания старого epoch, закрыть доступ secret reader, пройти утверждённую ротацию у провайдера, предъявить новый секрет через закрытый поток. Проверить идентичность бота, активировать новое поколение атомарно с audit. Возможные старые эффекты сверить. |
| Rule runaway | Kill switch по rule/version; остановить неотправленные планы, сохранить budget/causal diagnostic. Уже отправленные меры не отменять автоматически. Исправить новой версией, preview по тем же лимитам, publish со step-up. |
| Переполненная очередь | Ограничить admission по Tenant, сохранить fairness и deadline tasks. Не удалять принятые записи ради места. После снижения глубины проверить proof, deadline и версии каждой Operation. |

Backup candidate: encrypted snapshot каждый час, rolling retention 30 дней (PROPOSED) в отдельном контуре; ключ backup отдельно от payload и DB. Restore выполняется в изолированном контуре с effects_enabled=false. Проверить digest, manifest и schema; восстановить данные; применить актуальные deletion/privacy watermarks, session/membership/binding epochs, JIT/proof revocations, handle generation и disabled rule versions из авторитетного журнала; перестроить проекции и инвалидировать кэши; классифицировать незавершённые attempts; сверить внешние UNKNOWN; только затем открыть чтения и admission. Если авторитетный журнал недоступен, затронутые чтения и эффекты закрыты. Restore не восстанавливает удалённый UID из tombstone и не выдаёт прежние ссылки новому владельцу handle. Будущий сценарий A-57/A-60 проверяет это до пилота.

## Secret custody и threat map

BYOB token хранится только в secret store по secret_ref/credential_version, с отдельным правом адаптера чтения одного binding. Owner вводит секрет по защищённому каналу, UI возвращает безопасное обозначение бота. Сам token не доказывает владение проектом. Secret store выдаёт значение только адаптеру в текущем binding epoch, запрещает чтение из аналитики, логов, export и OP aggregate diagnostics. На отключении revoke local reference и provider credential по допустимому внешнему пути; неизвестный внешний результат сохраняет UNKNOWN. Старые версии недоступны задачам после epoch change. Backup секретов имеет отдельное шифрование, доступ и срок; сырые tokens отсутствуют в docs/examples.

| Угроза | Owner контроля и mitigation | Будущий критерий / уровень |
| --- | --- | --- |
| Подмена Tenant/Resource | Core PEP/PDP строит context сервером и ограничивает ports | A-04/A-58, FUNCTIONAL_TEST на синтетике; STANDARD с реальным хранилищем. |
| Credential leak и захват BYOB | Adapter/Identity проверяют владение отдельно, secret refs, rotation и epochs | A-31 и negative log/export probes; STANDARD до реальных credentials. |
| Replay после отзыва proof/JIT | Identity/runner проверяют authoritative state перед эффектом | A-55/A-60; STANDARD. |
| Raid/false positive | Moderation: scoped bounded windows, manual review, независимые меры и appeal | A-19/A-59; FUNCTIONAL_TEST synthetic, STANDARD client checks. |
| Recursive rules/ReDoS | MOD-05 bounded evaluator, causal quotas и kill switch | A-59; STANDARD, расширенный fuzz/нагрузка HIGH_PRODUCTION. |
| Restore privacy regression | Data/Identity применяют watermarks до выдачи | A-57, STANDARD; независимый disaster drill HIGH_PRODUCTION. |
| OP misuse | Operations отдельная identity, phishing-resistant MFA, case-bound JIT и обязательный audit | A-55/A-60, STANDARD до tenant data. |

## Бюджет и решения владельца

ACCEPTED O-02: потолок 3000 RUB за календарный месяц включает hosting, DB/objects, backup, diagnostics, месячную долю домена и резерв. AI/API, налоги и legal отдельно. Candidate allocation PROPOSED: compute 1400, storage 400, backup 250, diagnostics 200, domain 150, reserve 600 RUB. Сумма 3000, это рамка выбора без ценовой котировки и без разрешения тратить. До закупки нужны актуальные предложения, оператор, регион РФ-first, провайдер и условия обработки данных. Дневная поддержка сохраняется; Q-20 выбирает часы и ответственного. При прогнозе превышения лимита оператор приостанавливает расширение пилота и передаёт смету владельцу.

FUNCTIONAL_TEST допускает только согласованный синтетический контур и явные mock integrations, с демонстрацией runbooks по документальным vectors. STANDARD требует измеренных restore/latency/custody проверок и отдельных live-gates. HIGH_PRODUCTION добавляет нагрузку, fault combinations, disaster drill и конечный threat review. Каждый уровень будущей реализации требует двух отдельных аудитов и merge evidence. Нынешний документ не присваивает достигнутый runtime level. После окончательной приёмки документации действует DOCUMENTATION_FROZEN_WAITING_OWNER_DEVELOPMENT_COMMAND.


Shared PROPOSED capacity supersedes the initial one-Tenant example:10 tenants,5 ingress events/s, burst25/s for60s, local decision p95<=500ms, RTO4h, RPO1h. Support candidate10:00–18:00 in a configured published local zone on weekdays; deployment must provide explicit IANA zone before activation. Rolling backup30d remains PROPOSED. Initial UTC07:00–15:00 is only a possible zone conversion and has no independent authority.

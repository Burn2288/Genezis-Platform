# Эксплуатация, custody и восстановление

D2-S4-05/06, D2-R1 A09/A10. Нормативный профиль OPS-DAILY-UTC-1 принят CHIEF_ENGINEER_UNDER_OWNER_DELEGATION 2026-11-28 UTC. [Полная сборка и запуск](BUILD_RUN_CONFIG.md). Нормы ACCEPTED из O-02…O-05, SEC-03/06, TB-09 и D1 v2. Источники закреплены на f0d28357a1d5912b86778ead93d6ebbc6d172101, принятый D1 — cff2e1bce49084af8aed615217e292dd752ca9ed. [Пакет D2](../../auditor/D2-CONTRACT-MANIFEST-2026-11-28/CHIEF_ENGINEER_PROMPT.txt) · [Ledger](../../d1/v2/evidence/r1/VERIFIED_SOURCE_LEDGER.md). Действующий операционный реестр ниже заменяет прежние hourly/RPO1h/local10–18 варианты v1; остальные design decisions фиксируются интегратором по делегации. Измерения эксплуатации ещё не проводились.

## Сборка и конфигурация

Канонические toolchains, outputs, CLI, loader, secret resolver, migration, health и rollback находятся в [BUILD_RUN_CONFIG](BUILD_RUN_CONFIG.md) и его двух схемах. Эта ссылка заменяет старую неполную таблицу конфигурации. Admission резервирует квоту очереди атомарно с мутацией, аудитом и outbox; при QUEUE_FULL вся транзакция откатывается.

## Наблюдаемость и точные записи

DiagnosticRecord имеет required поля record_id, correlation_id, deployment_id, component (opaque strings <=128), occurred_at (RFC3339 UTC), severity (INFO/WARN/ERROR), code (allowlist enum), config_version (positive integer), result (SUCCEEDED/DENIED/STOPPED/UNKNOWN). tenant_id/resource_id/operation_id/attempt_id nullable opaque strings, только если scoped запись требует их. Допустимый enum code: CUSTODY_CAS_CONFLICT, CUSTODY_CAPACITY, RESTORE_LOCKED, CRYPTO_NONCE_ALLOCATION_FAILED, CONFIG_INVALID, CONFIG_RELOAD_REJECTED, CLOCK_UNSAFE, RELEASE_INVALID, SCHEMA_INCOMPATIBLE, MIGRATION_RUNNING, RESTORE_BARRIER_CLOSED, SECRET_UNAVAILABLE, INPUT_TOO_LARGE, QUEUE_FULL, STORAGE_UNAVAILABLE, AUDIT_UNAVAILABLE, STEP_UP_REQUIRED, STEP_UP_EXPIRED, JIT_EXPIRED, JIT_REVOKED, APPROVAL_REQUIRED, BINDING_REVOKED, TELEGRAM_RIGHTS_UNCONFIRMED, EXTERNAL_OUTCOME_UNKNOWN, RULE_BUDGET_EXCEEDED, RULE_RECURSION_BLOCKED, RULE_DISABLED, RESTORE_WATERMARK_UNAVAILABLE, OPERATION_SUCCEEDED. Расширение enum требует новой версии диагностического контракта. labels ограничены именованными полями, свободное metadata отсутствует. Эксплуатационная агрегированная проекция исключает tenant content. Поле actor_ref доступно только scoped audit. Токены, initData, proof, challenge, сырые conversation payload, ответы анкет и fingerprint запрещены.

Selected retention under delegated design: эксплуатационные записи 14 суток, security audit 90 суток, закрытые Operation/attempt 30 суток; Q-13 выбран в реестре решений; профильная проверка применимости обязательна до реальных данных. Удаления и privacy watermarks удерживаются минимум весь срок существования backup плюс 7 суток, без удалённых полей. Метрики используют низкую cardinality component/code/result, без user/handle/UID labels.

| Метрика | Сигнал и действие candidate |
| --- | --- |
| oldest_pending_seconds | >60 s в течение 5 min — предупреждение; >300 s — admission внешних мутаций приостановлен по affected scope. |
| queue_depth / limit | >80% 5 min — предупреждение; 100% — QUEUE_FULL без принятия. |
| unknown_operations | Любой UNKNOWN старше 15 min создаёт case; автоматического replay нет. |
| audit_write_failures | Любая ошибка блокирует защищённые мутации и OP/JIT до восстановления записи. |
| rule_budget_stops | 3 остановки одной версии за 5 min — выбранное auto-disable и review; опубликованное правило не удаляется. |
| restore_age / restore_duration | RPO <=24 h; RTO <=4 рабочих часа внутри установленного окна поддержки. Измерять по последней пригодной копии и времени до завершения reconciliation. |
| local_read_latency | p95 <=500 ms при 10 Tenant, 5 входящих events/s и всплеске25/s до60s. Внешнее ожидание измеряется отдельно. |

## Runbooks

Обычный postREADY runbook использует case с case_id, reason_code, affected scope, assigned OP, started_at, approved_action, expected_version и результатом через опубликованные OP owners. При полной потере primary первоначальную authority и recovery case создаёт независимый COLD_RESTORE controller, не отсутствующая local OP session/JIT. OP использует отдельную identity, phishing-resistant MFA и case-bound JIT. Истечение, отзыв, отсутствие нужного approval или сбой MFA/аудита блокируют следующий шаг.

| Случай | Последовательность и критерий выхода |
| --- | --- |
| Потеря DB | Закрыть admission мутаций, остановить новые внешние отправки, отметить readiness STORAGE_UNAVAILABLE. Незавершённые попытки с возможной отправкой сохранить UNKNOWN после восстановления. Проверить durable commit и outbox до возобновления. |
| Таймаут Telegram | Зафиксировать attempt UNKNOWN и время возможной отправки; запретить слепой retry; выполнить доступный read-back. Совместимое наблюдение закрывает исход попытки; отсутствие достаточного наблюдения оставляет case открытым. |
| Потеря прав бота | Приостановить scope, поднять binding epoch при отзыве, уведомить владельца безопасным кодом. Восстановить только после подтверждения новых прав, текущего actor capability и reconciliation. |
| Компрометация секрета | Заблокировать credential version и задания старого epoch, закрыть доступ secret reader, пройти утверждённую ротацию у провайдера, предъявить новый секрет через закрытый поток. Проверить идентичность бота, активировать новое поколение атомарно с audit. Возможные старые эффекты сверить. |
| Rule runaway | Kill switch по rule/version; остановить неотправленные планы, сохранить budget/causal diagnostic. Уже отправленные меры не отменять автоматически. Исправить новой версией, preview по тем же лимитам, publish со step-up. |
| Переполненная очередь | Ограничить admission по Tenant, сохранить fairness и deadline tasks. Не удалять принятые записи ради места. После снижения глубины проверить proof, deadline и версии каждой Operation. |

Backup OPS-DAILY-UTC-1: encrypted snapshot ежедневно в 00:00 UTC, rolling retention 30 дней в отдельном контуре; ключ backup отдельно от payload и DB. Restore выполняется в изолированном контуре с effects_enabled=false. Проверить digest, manifest и schema; восстановить данные; применить актуальные deletion/privacy watermarks, session/membership/binding epochs, JIT/proof revocations, handle generation и disabled rule versions из авторитетного журнала; перестроить проекции и инвалидировать кэши; классифицировать незавершённые attempts; сверить внешние UNKNOWN; только затем открыть чтения и admission. Если авторитетный журнал недоступен, затронутые чтения и эффекты закрыты. Restore не восстанавливает удалённый UID из tombstone и не выдаёт прежние ссылки новому владельцу handle. Будущий сценарий A-57/A-60 проверяет это до пилота.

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

ACCEPTED O-02: потолок 3000 RUB за календарный месяц включает hosting, DB/objects, backup, diagnostics, месячную долю домена и резерв. AI/API, налоги и legal отдельно. Candidate allocation PROPOSED: compute 1400, storage 400, backup 250, diagnostics 200, domain 150, reserve 600 RUB. Сумма 3000, это рамка выбора без ценовой котировки и без разрешения тратить. До закупки нужны актуальные предложения, оператор, регион РФ-first, провайдер и условия обработки данных. Поддержка Monday–Friday [07:00,15:00) UTC; фактический назначенный ответственный задаётся typed deployment input. При прогнозе превышения лимита оператор приостанавливает расширение пилота и передаёт смету владельцу.

FUNCTIONAL_TEST допускает только согласованный синтетический контур и явные mock integrations, с демонстрацией runbooks по документальным vectors. STANDARD требует измеренных restore/latency/custody проверок и отдельных live-gates. HIGH_PRODUCTION добавляет нагрузку, fault combinations, disaster drill и конечный threat review. Каждый уровень будущей реализации требует двух отдельных аудитов и merge evidence. Нынешний документ не присваивает достигнутый runtime level. После окончательной приёмки документации действует DOCUMENTATION_FROZEN_WAITING_OWNER_DEVELOPMENT_COMMAND.


## OPS-DAILY-UTC-1 — единый нормативный реестр

| Параметр | Выбранное значение и измерение |
| --- | --- |
| Backup | Ежедневно в00:00 UTC, encrypted consistent snapshot. Snapshot manifest содержит DB checkpoint, schema/config revision, creation UTC, encryption key version, SHA-256 и verification result. Retention30 суток от creation UTC. Failed snapshot не считается пригодным. |
| RPO |24 elapsed hours между incident time и последним восстановимым checkpoint. Ошибка daily backup немедленно создаёт alert/case; цель нарушена, если возраст последней пригодной копии >24h. Поздний успех не стирает breach. |
| Support | Monday–Friday [07:00,15:00) UTC, без DST и без преобразования IANA local zone. Holiday exclusions отсутствуют в выбранном профиле. User locale влияет только на отображение. |
| RTO |4 working hours, считаются только пересечения elapsed incident interval с support windows до завершения restore barriers и readiness. Вне окна clock рабочего RTO приостановлен, incident elapsed отдельно виден. |
| Capacity |10 Tenant, sustained5 ingress events/s суммарно, burst25/s до60s,20 одновременных сессий, local decision p95<=500ms без внешнего ожидания. Target, не измеренный результат. |
| Availability | Tickets принимаются durable вне часов при доступном сервисе; ответ человека ожидается в следующем окне. Локальный status доступен независимо от смены оператора; отсутствие runtime availability не обещается как SLA. |

Пограничные vectors: Friday14:30 UTC incident →30min recovery work до15:00, затем Monday07:00–10:30 даёт ровно4h, elapsed68h. Monday07:00 OPEN, Monday15:00 CLOSED, Sunday12:00 CLOSED. Snapshot00:00, потеря23:59 соответствует RPO24h; последняя копия вчера00:00 при incident сегодня01:00 нарушает RPO. Support не обещает24/7. Все даты в машинах — RFC3339 UTC.

Стоимость выбранного режима включает30 daily копий, а не720 hourly копий. Смета3000 RUB остаётся потолком; реальная котировка и размер backup проверяются до закупки. Недостаточность тарифа вызывает уменьшение согласованного pilot footprint либо новое документированное решение, без молчаливого ухудшения privacy/security.

## Snapshot eligibility and RPO clock

00:00 UTC is the scheduled consistency-cut request, not proof of a usable backup. Each backup record stores scheduled_at, consistency_cut_at, completed_at, verified_at, checksum and status PENDING/VERIFIED/FAILED. Only a VERIFIED copy whose manifest/digest and restore prerequisites are usable qualifies for RPO. At incident declaration, loss exposure is incident_at minus latest usable consistency_cut_at, never minus upload completion time. A delayed, missed or failed daily backup can breach24h and generates an incident; schedule alone gives no acceptance. Restore/GC guards survive all still-admissible backups and unresolved Operations even beyond minimum retention.

Operational persistence, phase-zero installer, role boundaries and guarded nonce allocation use [OPERATIONAL_STORAGE](OPERATIONAL_STORAGE.md); this inventory is exhaustive for operational state.


## RETRY-INDEXED-1 — canonical retry profile

CHIEF_ENGINEER_UNDER_OWNER_DELEGATION selected the canonical profile in the current correction. It supersedes RETRY-BOUNDED-1 eight-attempt full-jitter variant and all earlier retry alternatives. Static max_attempts default5 includes initial attempt, range1…10 with hard maximum10. retry_seconds is exactly[1,5,30,120,600]. For retry index k=1…max_attempts−1 use delay array[min(k,5)−1]; indices>5 repeat600. No jitter is added. Thus default5 attempts schedules four retry delays1,5,30,120; configured6 attempts additionally uses600.

Wait=max(indexed_delay,provider retry_after remaining seconds). A provider floor may exceed600 and does not extend deadline/proof. Persist attempt_count, selected delay and next_eligible_at so restart/config changes do not resample or reset counters. Valid relative provider delay anchors to received_at UTC; absolute delay uses authoritative UTC; invalid delay routes manual review. If next_eligible_at>=deadline, expire without send.

Only a definite non-application with retryable contract result permits retry. Before scheduling and sending, recheck deadline, proof/JIT/approval, rights, current session/binding/policy epochs, target revision and kill switch. UNKNOWN never creates another send; reconcile first. Exhaustion records safe terminal cause and case, preserving attempts. New lease, restart, upgrade and config update do not reset total.

Fixtures: omitted max_attempts→5;5 accepted;10 accepted;11 rejected; retry1→1s;retry5→600s;retry9→600s;provider floor900→wait900;UNKNOWN→zero automatic retries. S3 §10 at766a681 still shows previous eight/jitter wording and must be synchronized to this chief-selected contract.

## First separate OP entry and migration authority

The reachable entry is [OP_SECURITY](OP_SECURITY.md) OP-ENTRY-V1, not installation receipt, tenant Telegram login or restricted owner enrollment. Native CLI uses private initiator/session FDs, external forced FIDO2+UV, exact allowlisted roster and current external authority head. REQUESTER opens a case and requests JIT; a distinct AUTHORIZER logs in and approves the exact target/action with fresh proof. Requester then obtains fresh ConfigMigrate proof and OpAuthFdEnvelope for the signed plan/current schema step. OP-only `op serve` remains available while product processes are drained. No generic tenant data permission follows from an OP session or deployment JIT.

Each new migration SQL transaction needs its own fresh current frame/proof, live independent approval/JIT/epochs and release/maintenance permission gates; expiry/revoke rolls back an in-flight uncommitted step. Same receipt/prefix resolves lost response, no repeated completed SQL. Recovery uses dual external signed roster/identity-epoch replacement and new verified FIDO2, never lost-factor claimant/installation bypass. Host trust/provider/people are validated deployment inputs; D2 does not create or test real accounts. Full finite vectors and negative predicates are OP_BOUNDARY_VECTORS.json.


## Independent cold recovery — OP-RECOVERY-01

OP-RECOVERY-01 uses COLD_RESTORE.md rather than a lost local OP Case/JIT. Native recovery serve/challenge/proof/case open/lease approve/apply/status provide independent two-person authorization and external receipts. Restore chunks<=64MiB/60s, explicit900s leases, fresh proofs on resume; no automatic JIT/proof extension. Finalize advances generation and holds REOPEN_PENDING until current target privacy/consumer/OP-invalidation/UNKNOWN acknowledgment. RPO24h/rolling30d/RTO4 accumulated support hours unchanged; authorization waiting in support window counts, breaches persist.


## Current S3 resource and configuration binding

The selected product command set is the exact accepted COMMAND_CATALOG/CAPABILITY_MATRIX pair, not a fixed count. Prior d8cd637143 and saved WIP144 are observations of different source cuts. RESOURCE_ADMISSION separates logical setup from actual Telegram control; DOC-P01 still requires the S4 semantic receipt/writer and S3 canonical inclusion before first-control reachability is closed. DOC-P02 OP_CASE readers likewise require their own exact private contracts; deployment OP login does not supply tenant-case reads.

Static entitlement_policy_ref and entitlement_policy_sha256 bind immutable EntitlementPolicyBundle bytes inside the approved configuration digest, with no circular config hash inside the bundle. MOD06.config.entitlement.publish.v1 is fixed trusted current-config activation, exact source plan-policy-source.schema.json PublishRequest/Result/error. Initial DEFAULT follows verified installation config; later PLAN/MANUAL changes require existing ConfigApply OP case/proof/JIT/approval and current configuration authority. NULL unlimited only from an explicitly approved MANUAL directive; platform resource management cannot sign or invent it. Archive exact policy bytes90d plus referenced/restore horizon; current policy/head overrides restored entitlement projections. Resolver verifies digest, strict private file version and signed config authority before activation; no client-selected feature or arbitrary publisher.

Cold restore can replay only already independently approved exact configuration/policy bytes through fixed reconciliation, never create a new MANUAL/unlimited directive or obtain general ConfigApply from a cold receipt. Missing current policy/config authority keeps readiness closed. Backup config/plan rows do not supersede current independently approved policy/revocation facts. RPO/RTO remain unchanged and unmeasured.

## D2-RESUME-01: handover и измерение восстановления

Основной будущий clean-start/upgrade/rollback маршрут находится в BUILD_RUN_CONFIG §7; seeded доменный harness не является clean-room доказательством. Product maintenance останавливает ingress/worker/all, сохраняя compatible op serve; потеря primary закрывает local OP и требует independent cold entry. Genesis NORMAL/fence0/no case/no lease не требует ACK несуществующего restore; после любого cold lease требуется предусмотренная COLD_RESTORE current-generation/target ACK цепочка. Canonical включение DOC-P04 проверяется на новом source S4/S3, не объявлено закрытым только этим текстом.

RTO включает ожидание human approval, ключей, пригодной копии, target reconciliation и ReadyAck внутри окна Mon–Fri[07:00,15:00)UTC. Friday14:00→Monday10:00 даёт4 рабочих часа; Sunday00:00→Monday07:00 даёт0 рабочих часов, но elapsed incident duration сохраняется. RPO измеряется от пригодного verified cut, не от расписания или даты файла; missing/unverified latest snapshot не даёт автоматическое соблюдение24h. Поздний успешный restore/backup не стирает зафиксированное нарушение. Таймеры не продлевают proof/JIT/cold lease. Бюджет3000RUB/календарный месяц и отдельное procurement authorization сохранены.

## DOC-P03/P05 operational source consistency

Operational source files/rows are inert unless current ACTIVE config and the actual admitting READY/applied process select their verified ref/digest under the same generation. Config/mapping replays preserve original publication provenance and prior touch campaign/revision pairs; they never bypass current config/restore/privacy checks. A configured unavailable or corrupt source input closes its admission. No configured mapping or unmatched trusted route yields UNKNOWN, distinct from a failed configured-source verification. Source retention is90d plus all linked config/touch/backup/replay holds; no invitation secret or person-level source dossier is introduced. Source storage is specified once in OPERATIONAL_STORAGE, physical inventory by S4, common consumers by S3. OPS-DAILY-UTC-1/3000RUB/Core-first remain unchanged.

## DOC-P01 policy provisioning / actual readiness handover

Required STATIC bootstrap_telegram_policy_ref and bootstrap_telegram_policy_sha256 use the type/source/validation/required-moment/absence table in BUILD_RUN_CONFIG. Provision the actual registered platform Telegram client/origin, current verifier/nomination issuer roles/scopes/keys and distinct reviewer registry through trusted deployment input; no application BotBinding, seed UID or token/getMe substitutes. Config owner verifies canonical policy hash before activation, MOD02 repeats current policy/signature/nonce/profile.id/identity/epoch checks before consume. Incomplete/missing/expired/hash-mismatched policy closes ordinary bootstrap/readiness as specified, never creates a new issuer/root or skips review. No raw JWT/private key enters runbook/audit/diagnostics. Publication673a987 is documentary authority, not evidence of actual provider setup.

## DOC-P04 — exact ordinary readiness from S4 673a987

One predicate applies to product startup/worker, OP entry, ordinary bootstrap and OP_CASE readers. First require independently current OpAnchorPin/OpAuthorityHead/RecoveryControl, matching valid policy/profile/current auth_generation, safe clock, existing verified installation/config/release/schema/current key/privacy/audit prerequisites and no unresolved restore/migration barrier. Missing current authority or state!=NORMAL denies; NORMAL alone is insufficient.

- Genesis: NORMAL AND fence=0 AND case_id=NULL AND lease_id=NULL, with consistent never-restored history. No RecoveryReadyAck exists or is required. Any fence0 with nonnull case/lease or contradictory history is invalid, not fallback genesis.
- Post-cold: NORMAL AND fence>=1 AND retained COMPLETED case/exact restored target, current-generation signed RecoveryReadyAck/exact final receipt+fence and current privacy/consumer/key/UNKNOWN/OP-invalidation evidence. Missing/wrong/stale evidence denies. RESTORE_LOCKED/REOPEN_PENDING deny even with an old ACK. Head/control generation mirrors update together in custody or readiness closes. Policy update/product snapshot cannot reset fence/history into genesis.

Cold reconciliation also terminalizes restored unconsumed bootstrap context/admission/provider receipt generations and preserves consumed source bindings. A restored nonce/receipt cannot issue another Session; a cold receipt grants no ordinary OP_CASE diagnostic access. Cold proof/lease/ticket/marker/readback semantics remain S4-owned; product DB and external authority commits are separate. RPO24h/backup30d/RTO4 accumulated Mon–Fri07–15UTC hours and effects=false launch boundary remain unchanged.

## Actual native config/release runbook — CONFIG-NATIVE-V1 / RELEASE-SWITCH-V1

Use BUILD_RUN_CONFIG's fixed config read/propose/apply/activate/status and release switch/status command/port/codec tables with --request/--auth-fd/--out-fd. No tenant cookie/install receipt/OS ownership fallback. STATIC pending config needs fresh current independent ACTIVATE proof/JIT/approval; startup/replay cannot activate it. Once activation commits it is durable; process failure is NOT_READY, not fabricated SQL rollback. Every process proves its own applied snapshot/heartbeat before convergence.

Host release switch has separate SQL prepare, independently durable journal+single-file pointer/generation CAS and evidence-only SQL confirmation. Original authority caps host execution at commit+5s or earlier source expiry; expired retries read evidence only. UNKNOWN stops product/new host reservations; status needs current authenticated visibility, exact old/new journal/pointer/prepare and never starts host action. Bridge release covering old+new schema precedes an otherwise incompatible migration; rollback never discards accepted data or selects a binary outside actual schema range. OP control plane/original ConfigMigrate stay available through product drain and before native additive tables are installed. No new public command/service role or cross-resource atomicity is claimed. Existing normal genesis/post-cold/nonce/bootstrap and campaign guards, OPS-DAILY-UTC-1,3000RUB and Core-first remain unchanged.

## S4 reverse readback clarification — shared host lock

Host STATUS/confirmation and EXECUTE share the SAME exclusive host-switch lock. While holding it, EXECUTE rereads actual PREPARED state/current authorization before journal/replace; STATUS reads journal/pointer and commits its evidence-only SQL terminal/UNKNOWN update before releasing it. A terminal NOT_SWITCHED row is never executable by a delayed controller. Host lock may span the bounded SQL evidence update, but no SQL transaction/row lock spans host file I/O. Failure to acquire lock/complete current source or status commit yields UNKNOWN and retains reservation; it cannot permit a second writer. This serializes absent-effect conclusion with possible late execution rather than relying on an unlocked pointer observation.

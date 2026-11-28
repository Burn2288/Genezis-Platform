# D2-CORRECTION-R1 · документарный clean-room walkthrough

Исполнитель `/root/d2_acceptance`, отдельный от авторов предметных пакетов потоков 1–4. Объект проверки — текущие канонические v2 документы и синтетические fixtures. Это предметная рецензия контрактов и способов сборки; команды будущего продукта здесь не исполняются. `runtime_status=NOT_RUN`. Итоговый проверенный SHA и время UTC фиксируются после завершения синхронизации.

## Приёмочный маршрут

| Шаг | Что должен найти независимый reader | Проверяемый исход | Текущее основание |
| --- | --- | --- | --- |
| 1. Пустой checkout и scope | INDEX, выбранная стратегия Core, source layout и artifact ownership | Доступные документы задают один backend/Mini App состав; исторический код и будущая реализация различаются | Исходный аудит D2-A09; ранний S1 BUILD закрепляет Rust monolith/PostgreSQL single primary и отдельную сборку Mini App |
| 2. Toolchains и inputs | Конкретные backend/frontend toolchain coordinates, dependency/lock policy и target OS/architecture | Reader не выбирает ещё один stack или package manager; будущие lock hashes получают определённым процессом | Ожидает полный S4 build pack; отсутствие в раннем срезе не считается закрытием A-77 |
| 3. Build backend и UI | Точная command signature, cwd, required files, environment, artifact names/paths и serving contract | Один expected output set и exit semantics; никаких фиктивных выполненных build/provenance результатов | Требуется canonical §14 build/run/config interface |
| 4. Config и secrets | Config schema, required/default/precedence, static/hot distinction, secret-ref resolver и typed deployment inputs | Missing/bad input закрывает старт; секрет не попадает в браузер/log/example. Synthetic contour имеет конечные безопасные значения | Owner delegation разрешает design choice, фактические credentials/provider остаются inputs |
| 5. Migrate | Invocation, schema revision, lock/exclusivity, forward/backward compatibility и interrupted recovery | Старое приложение не принимает incompatible storage; failed migration удерживает admission | Требуется точный S4/S3 контракт, а не общая фраза «выполнить миграции» |
| 6. Synthetic start | Роли ingress/worker/static assets, config loading и startup order | Process modes имеют named exit codes; readiness после storage/migration/required consumer barriers | Runtime не запускается; reader сверяет команды и ожидаемые ответы |
| 7. Bootstrap | No factor → independent permit → enrollment/challenge → factor → proof → owner activation | Permit/enrollment имеют typed records и consume/revoke; нет круговой зависимости и не создаётся лишняя external Operation | S3 early LOCAL_MUTATION/EXTERNAL_OPERATION и VERIFIED; финальные schemas должны подтвердить A-69/70/71 |
| 8. Defaults и admission | Save/read initial-space policy, restart, frozen revision и deterministic grants | Ресурс другой области отклонён; current default revision не меняет уже frozen onboarding | S3 early InitialSpacePolicy; A-75 |
| 9. Delivery и moderation | Consumer fan-out, durable evaluation/reservation/cost/action budgets, anti-flood detector, causal own update | Каждая crash-cut имеет committed data и единственный safe retry; no-partial-plan и общий auth path | S3 early consumer_application/evaluation/reservation; S4 должен определить window/clock/dedup/suppression; A-73/74 |
| 10. Migration | DRAFT campaign, known cohort snapshot, cursor/progress, CAS start/pause/resume/finish | Restart не возвращает обработанные items; unknown coverage не создаёт полный список Telegram members | S3 early MigrationCampaign; A-76 |
| 11. Health/upgrade/rollback | Exact liveness/readiness routes или command interface, response body/codes, artifact compatibility и rollback sequence | Failed readiness не открывает admission; downgrade не читает несовместимую schema; rollback outcome однозначен | Полный S4 pack требуется для документального закрытия A-77 |
| 12. Restore | Backup/recovery point, deletion/revocation/rule/binding watermarks, exact ACK scope и sealed generation quorum | До открытия jobs/reads воспроизводится актуальная политика; unknown effect сверяется, stale ACK не закрывает barrier | S3 early TENANT/GLOBAL_OWNER scope и RESTORE membership; A-72/65 |
| 13. Unified OPS | Одна revision schedule/RPO/RTO/support/capacity, отображаемая в UI | Часы окна и возраст backup дают одинаковый результат в decisions/runbooks/examples | S1 OPS-1: daily00 UTC, RPO24h, rolling30d, weekdays[07,15) UTC, RTO4 working hours |

## Конечные календарные пробы A-78

Все даты синтетические UTC, календарь Gregorian, праздники отсутствуют. RTO отсчитывается от объявления инцидента, а backup age — от consistent recovery point. Поле объявления инцидента и timestamp фактической утраты не смешиваются.

| Ввод | Ожидаемый результат |
| --- | --- |
| Monday 2026-11-30T06:59:59Z | Support CLOSED; следующий старт 07:00:00Z |
| Monday 2026-11-30T07:00:00Z | Support OPEN |
| Monday 2026-11-30T14:59:59Z | Support OPEN |
| Monday 2026-11-30T15:00:00Z | Support CLOSED; открытие Tuesday 2026-12-01T07:00:00Z |
| Saturday 2026-11-28T10:00:00Z | Support CLOSED; следующее окно Monday 2026-11-30T07:00:00Z |
| Incident declared Friday 2026-11-27T14:00:00Z | RTO deadline Monday 2026-11-30T10:00:00Z: 1 рабочий час пятницы +3 понедельника |
| Incident declared Monday 2026-11-30T16:00:00Z | RTO deadline Tuesday 2026-12-01T11:00:00Z: вне окна текущего дня бюджет не расходуется |
| Loss Monday 2026-11-30T14:00:00Z, recovery point 2026-11-30T00:00:00Z | Backup age14h, RPO24h соблюдён |
| Loss Monday 2026-11-30T00:00:01Z, latest successful point Sunday 2026-11-29T00:00:00Z | Age24h1s, RPO нарушен; scheduled filename не заменяет успешную копию |
| Retention cutoff 2026-12-29T00:00:00Z, point2026-11-29T00:00:00Z | Age30d, вне rolling retention; старый point может быть удалён по GC только с соблюдением policy и restore/hold constraints |

## Пробелы раннего среза

Ранние интерфейсы опубликованы для параллельной работы, а не для итогового подтверждения полноты. До финального walkthrough нужны canonical команды build/start/migrate/health/rollback, config schema и secret-ref semantics S4; физические records и current schema refs S3; operation/UI mapping S2. Каждый фактический вопрос reader фиксируется как finding и закрывается изменением канонического текста. Эта запись будет дополнена точными файлами и результатом после публикации пакетов.

Источники ранней синхронизации: S1 `46f7f02` / `docs/d2/v2/evidence/r1/stream-1/EARLY_DECISION_MAP.md`; S3 `0cc3cfd` / `docs/d2/v2/evidence/streams/stream-3/EARLY_INTERFACE.md`. Итоговая рецензия должна использовать полные SHA, а не сокращения, и финальные канонические артефакты.

## Ранняя проверка достижимости S3 candidate

Прочитан `a1213d13d6110090381242c4b8e7f57738fe8b47`, `docs/d2/v2/evidence/streams/stream-3/INTERFACE_CANDIDATE.md`. Он задаёт восемь новых публичных ID и цель127 операций. Эти интерфейсы дают достижимые имена следующего шага; окончательные fields/schema/TX будут проверены отдельно.

| Путь | Разрешимый интерфейс candidate | Проверяемое соответствие A |
| --- | --- | --- |
| Нет tenant/BYOB → restricted session | CR-02.bootstrap.session.establish.v1; trusted provider_assertion_receipt_id/audience; restricted GLOBAL_OWNER session | A-69: нет циклического требования session, зависящей от ещё не подключённого бота |
| Initial permit | CR-14.bootstrap.admit.v1; staged project, signed nomination/control_review, независимые verified subjects | Permit разрешает FIRST_FACTOR enrollment, не activation/config/tenant reads |
| Enrollment | Existing CR-14.assurance.factor.enrollment.begin.v1, discriminant FIRST_FACTOR/ADDITIONAL/RECOVERY; persisted ISSUED→VERIFIED/EXPIRED/REVOKED | A-69/71: additional-factor proof и recovery authorization не смешиваются с first enrollment; финальный enum ISSUED отличается от старого PENDING и должен быть единым во всех типах |
| Recovery | recovery.decide + CR-14.assurance.recovery.authorization.read.v1 | Два независимых reviewer records и один limited authorization до reenrollment |
| Local publish | LOCAL_MUTATION{mutation_receipt_id} XOR EXTERNAL_OPERATION{operation_id} | A-70: нет фиктивной внешней Operation для локальной policy version |
| Defaults | CR-01.initial_spaces.publish.v1/read.v1 + existing resource.update coordinator | A-75: один writer immutable policy/items, frozen revision admission |
| Migration | Existing plan/start/pause/resume + CR-06.migration.read.v1/cancel.v1/finish.v1 | A-76: DRAFT/RUNNING/PAUSED/COMPLETED/CANCELLED/EXPIRED и authoritative cohort/cursor |

Wire interface candidate — X-Contract-Manifest:2 и POST /v2/contracts/{child ID}; child CR-xx.name.v1 semantic IDs сохраняются. В финальных examples/schema требуется проверить manifest version, `$id` и request/result соответствие именно v2. Эта ранняя проверка не утверждает существование ещё не переданных entity schemas или catalog127.

## Текущий результат независимого прохода по интерфейсным основаниям

Прочитан chief `94f91d93dea8766845c2ff9eeab0e44c09b78508`, `docs/d2/v2/INTEGRATION_FOUNDATIONS.md`. Operational profile CE-R1-OPS-01 совпадает с календарными пробами. Важное редакционное расхождение обнаружено до тиражирования schemas: chief foundation задаёт enrollment PENDING/VERIFIED/EXPIRED/REVOKED, S3 candidate `a1213d13d6110090381242c4b8e7f57738fe8b47` — ISSUED/VERIFIED/EXPIRED/REVOKED. Finding CRW-STATE-01: интегратор и S3 выбирают один persisted enum и синхронизируют create/result/read/event/transition; считать оба допустимыми без explicit projection нельзя. A-69/71 не навязывают альтернативный enum.

Нормативное решение CE-R1-OPS-01 задаёт RTO от регистрации инцидента. Термин incident declaration в раннем S1 срезе должен обозначать тот же timestamp; момент фактической утраты нужен отдельно для backup age. Вычисление двух RTO deadline проверено конечной календарной арифметикой Python: Friday2026-11-27T14:00Z→Monday2026-11-30T10:00Z и Monday2026-11-30T16:00Z→Tuesday2026-12-01T11:00Z. Это проверка документационного расчёта.

### Проверка X-01…X-12 и принятых105 функций

| Trace | Смысловое условие и cross-layer failure mode | Результат текущего прохода |
| --- | --- | --- |
| X-01 | Restricted bootstrap не зависит от ещё не существующего tenant/bot; каждый receipt/permit/enrollment имеет независимый authority, writer и expiry | Имя public пути дано S3 candidate. Нужны actual127 catalog/entity/TX refs и signed-review deployment trust anchor; A-69/71 |
| X-02 | Enrollment grant не переносит права transfer; proof связан с одним mutation/Operation, approval своим intent; derived grant revoke не удаляет независимое основание | XOR binding выбран. Нужны post-state BOUND local receipt и replay exact-key/changed-payload; A-70/71 |
| X-03 | Обязательные defaults должны пройти UI save→policy rows→readback→freeze→grant writer; Home не объявляет Telegram success по форме | InitialSpacePolicy direction задан. Нужны физический join frozen revision/items, eligibility и одна idempotent admission TX; A-75 |
| X-04 | Другой bot audience требует новой проверки; global-owner scope не даёт глобальный список membership; public handle не principal | Норма сохранена. Проверить discrimination типы и защищённый owner_ref на actual schema/SQL/protocol, safe not-found и read visibility; A-72 |
| X-05 | Запрос приватного чата, expiry/revoke и начальный grant независимы; policy defaults не ретроактивны | Требуется явный post-state/read-model и отдельный UNKNOWN удаления, без mass reset прежних grants; A-21/31/75 |
| X-06 | CAS и receipts атомарны с решением; local publish не создаёт внешнюю Operation; после возможной отправки lease expiry не доказывает отсутствие эффекта | Early binding protocol согласован по направлению. Нужны exact records до/после commit/reply loss/lease retry, no blind resend; A-70/73 |
| X-07 | Choice IDs и frozen version не переосмысливаются; tenant purge и global delete имеют representable exact ACK scope | S3 выбирает TENANT/GLOBAL_OWNER и RESTORE membership. Нужны sealed quorum counters/consumer generations и correction/delete/read statuses; A-72 |
| X-08 | Profile withdrawal отдельно от operational identity; generational reservation исключает старые links/replays; restore deny до cleanup quorum | Identity норма сохранена. Нужны global-owner ACK positive, stale revision/generation negative и replay после reissue; A-57/72 |
| X-09 | История сообщений должна иметь producer; один и тот же текст разных message ID — два сообщения. Event redelivery — один. Preview не расходует durable action quota. | Detector направление определено. Нужны window clock/bounds, late-event policy, retention/suppression и consumer/evaluation/reservation records для каждой crash-cut; A-73/74 |
| X-10 | OP role не даёт case content без current case JIT/factor/audit; support schedule отдельно от наличия дежурного | OPS-1 clock выбран. Нужны JIT case revoke/replay и availability projection UNKNOWN duty assignment; A-68/78 |
| X-11 | Restore применяет deletion/revocation/binding/rule generations до read/jobs; RESTORE включён в sealed membership; один inbox state не заменяет per-consumer checkpoint | Требуются actual ACK/schema enum/keys и durable consumer markers с GC predicates; A-72/73/65 |
| X-12 | Entitlement downgrade не стирает данные, locale не меняет canonical IDs, SIMPLE не упрощает ADVANCED, migration progress сохраняется при restart | Нормы сохранены. Нужны actual source→writer→read-model maps для каждой accepted config/locale/plan функции; A-66/67/76 |

Файл `FEATURE_COVERAGE.csv` содержит105 accepted product rows, а уровень реализации учитывает315 accepted level rows. Их смысловая пригодность проверяется через source_input/source_authority/writer_operation/writer_procedure/storage_fields/read_model/transition/transaction/acceptance, а не только одинаковый feature ID. На момент данного прохода строки честно имеют DRAFT_DEPENDENCY: нет оснований повышать их до семантически закрытых без actual v2 schemas/records/protocols. Coverage rows про defaults, migration, auth bootstrap, privacy ACK, anti-flood и restore должны ссылаться на A-69…78 и exact X corrections. Доставка этих интерфейсов не закрывает весь105 scope автоматически; интеграционный checker и рецензент проверяют каждую строку.

### Рекомендации финальной синхронизации

- CRW-STATE-01 — выбрать enrollment PENDING либо ISSUED в едином persisted vocabulary и показать projection mapping только при необходимости.
- CRW-DATA-01 — заменить ссылки раннего candidate actual127 операций, entity/schema/DDL/port/transaction references перед выводом о закрытии A-69…76.
- CRW-BUILD-01 — выполнить второй pass по полному S4 pack. Точное отсутствие входа сейчас — backend/frontend coordinates и build outputs; config precedence/secret resolution; start modes/args; migration/compatibility; health/readiness/exit; rollback commands. Во время первого pass reader не изобретал их.
- CRW-TRACE-01 — свести105 coverage rows и78 A cases с actual current artifact refs. Не объявлять generic acceptance ID доказательством конкретного writer/storage join.

Статус этого независимого интерфейсного walkthrough — **DOCUMENTARY_FINDINGS_RECORDED_PENDING_FINAL_PACK_SYNC**. Содержательный проход по X и выбранным решениям выполнен. Полный clean-source build/run walkthrough будет выполнен по переданному конечному пакету; текущий отчёт не присваивает независимый PASS. Новых дочерних задач исполнитель не запускал.

[Конкретные X01…12 request/result/prestate и crash/replay разборы](WALKTHROUGH_X_CASES.md) воспроизводят исходные контрольные fixtures и показывают точные корректирующие assertions. Их известные v1 дефекты явно атрибутированы; финальные v2 schemas не подменяются предположением.

## Предметное чтение полного S1 `4b3737beefd3cfac161c052d4533f71c1ce6b110`

Получено44 файла в отдельный read-only snapshot `/tmp/s5-s1full`. Содержательно перечитаны текущие01–04, ADR CORE-STRATEGY, решения Q-01…22/P-R1-01…04/D2-D01…03, реестр параметров и их связь с архитектурой артефактов. Это фактическое чтение опубликованных производных. Новое чтение оригинального ZIP этим не заявляется.

### Что однозначно решено

- `01_MANIFEST` сохраняет primary нормы BYOB, scoped identity, optional Profile/Handle, tickets, strong admin/OP MFA, bounded evaluator и CORE FIRST. Делегированные choices имеют отдельный статус и автора; deployment facts не приписаны владельцу.
- `CORE-STRATEGY` принимает target-first новую реализацию после отдельной команды разработки. Historical checkout остаётся MISSING_EVIDENCE/REPORTED_BY_SOURCE; reuse допускается только после licence/provenance/compatibility triage. Это замкнутый документарный выбор, а не бесконечное ожидание checkout.
- `03_ARCHITECTURE §1.1` даёт шесть artifact boundaries: source revision, backend, Mini App, migrations, config/secrets, release manifest. У каждого есть owner/input/output. Backend один Linuxx86-64 Cargo workspace, PostgreSQL primary, ingress/worker release; Mini App статический bundle с отдельным digest. Общие commit/tree и release/schema compatibility проходят в следующий слой. Будущие hashes не подделаны.
- Архитектура MOD-01…10 и scoped ports отделяет business admission от физического writer. BotBinding пишет MOD-03 под координацией MOD-01/06; grants участия — MOD-04, служебные grants — MOD-02; Registry/runtime — MOD-06, descriptor format — MOD-08. Generic handler не получает SQL connection, credential или transport client.
- `PARAMETER_REGISTRY D2R1-PARAM-1` согласован с Q-16/Q-20 и D2-D03: verified daily00UTC snapshot,30d retention,RPO24 elapsed h,RTO4 accumulated weekday[07,15)h. Старые hourly/RPO1h и local10–18 прямо названы историей. Minimum watermark37d не разрешает GC при pending/UNKNOWN/replay/restore/ACK.
- Q-04 выбирает optional OTHER text120 Unicode scalars; Q-13 draft7d с последней активности. Q-03 grace14calendar days и manual known cohort activation; Q-07 frozen defaults; Q-12 opt-in linking с fresh proofs обеих сторон. Отсутствие linkage proof даёт separate subject, а не owner decision blocker.

Параметры перенесены в acceptance PV-01…10 с точными boundary predicates. Значения не выданы за измеренный продуктовый результат. Общая ссылка на registry сохраняет один source of truth.

### Разрешённые и оставшиеся зависимости

| Finding/вопрос | Результат проверки полного S1 |
| --- | --- |
| CRW-CORE-01, недоступный checkout | Закрыт на уровне design choice: selected B target-first, матрица reuse/adapt/replace/unknown и будущий gate заданы. Факт checkout остаётся неизвестным. |
| CRW-OPS-01, противоречивые расписания/RPO | В пределах S1 найден один действующий профиль, полномочия и supersession прописаны. Требуется та же revision в S4 config, S2 projection, S3 enum/DTO и fixtures. |
| CRW-PARAM-01, OTHER120/draftTTL | Значения найдены явно, acceptance больше не использует неопределённое поле или TTL от создания. Final schemas проверяются против scalar120 и last_activity7d; при другом bound это semantic discrepancy, даже если fixture schema-valid. |
| CRW-STATE-01, enrollment PENDING/ISSUED | S1 полный пакет не задаёт окончательный persisted enum для enrollment; ранняя chief foundation PENDING всё ещё отличается от S3 candidate ISSUED. Требуется один final state vocabulary с publication evidence. Это не снято ссылкой на архитектуру. |
| CRW-BUILD-01, exact build/run/config | Архитектурный набор артефактов замкнут, но конкретные commands/toolchain versions/loader/health routes/exit codes сознательно принадлежат S4 §14. Полный S1 не содержит их заменяющего определения, поэтому clean-source walkthrough до boot не объявлен завершённым. |

Существенного нового конфликта выбранных S1 параметров с проверенными первичными инвариантами в рассмотренных областях не выявлено. Юридические сроки и факты реального запуска по-прежнему требуют типизированного deployment evidence. Отдельный вопрос собственно нормативного допустимого слоя: выбранный30d backup явно supersedes исторический35d проектный срок и сохраняет37d ledger minimum; privacy/legal deployment gate и запрет опасного GC сохранены. Это явное ограниченное решение по делегации, не молчаливое сокращение принятого privacy требования.

Точные источники полного S1: [architecture](https://github.com/Burn2288/Genezis-Platform/blob/4b3737beefd3cfac161c052d4533f71c1ce6b110/docs/d2/v2/03_ARCHITECTURE.md), [Core strategy](https://github.com/Burn2288/Genezis-Platform/blob/4b3737beefd3cfac161c052d4533f71c1ce6b110/docs/d2/v2/decisions/CORE-STRATEGY.md), [decisions](https://github.com/Burn2288/Genezis-Platform/blob/4b3737beefd3cfac161c052d4533f71c1ce6b110/docs/d2/v2/02_DECISIONS.md), [parameter registry](https://github.com/Burn2288/Genezis-Platform/blob/4b3737beefd3cfac161c052d4533f71c1ce6b110/docs/d2/v2/decisions/PARAMETER_REGISTRY.md).


## Решения chief CE-R1-02/03 и проверка распространения

Прочитан `64422c0`, `docs/d2/v2/INTEGRATION_REVIEW.md`. CE-R1-02 разрешает раннее CRW-STATE-01: persisted enrollment **PENDING→VERIFIED/EXPIRED/REVOKED**, **ISSUED** используется для permit. Вопрос выбора закрыт главным инженером по делегации; остаётся проверить распространение на S3/S4 DTO/DDL/events и S2 UI/fixtures. Ранние цитаты ISSUED выше сохраняют происхождение обнаруженного расхождения и не являются текущей нормой.

CE-R1-03 уточняет TTL: семь суток с **последней успешной записи draft**; read и replay прежнего результата не продлевают. OtherText ограничен120 Unicode scalars. Acceptance PV-01/02 обновлён по этому решению. Расхождение раннего S2 OtherText160/from-creation должно исчезнуть из нового канонического DTO/UX, а не считаться допустимой альтернативой. Окончательная проверка сравнивает actual schema bounds и writer assignment last-write, а не только prose.

Дополнительно CE-R1-04 требует достижимые migration preview и ручную enforcement authorization; отсутствие этих действий в127 каталоге является конкретным integration finding до публикации окончательного пути. CE-R1-05 требует достижимый initial-session→staged-project до первого proof; bootstrap admit не может принимать ссылку на объект, который нельзя создать без того же proof. Эти два условия включаются в A-69/A-76 и проверку full X-01/migration fixture.

S1 downstream delta `a349558716bc67861007fba6dc10d7a5d59278ce` прочитан сравнением с полным4b3737b: glossary/registry теперь прямо фиксируют CE-R1-02/03 (PENDING enrollment, ISSUED permit, OtherNote120, draft last-write7d без продления read), Q-13 сохраняет запреты unsafe GC. В текущем §15 ссылка на registry обновлена на этот SHA. Выбор CRW-STATE-01 теперь закреплён также предметным владельцем S1; downstream S3/S4 propagation проверяется отдельно. Accepted105 review S1 перечисляет accountable packages, но не выдаёт schema/protocol parity ещё не переданных S3/S4 за факт.

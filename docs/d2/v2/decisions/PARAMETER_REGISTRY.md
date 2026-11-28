# Канонический реестр проектных параметров D2R1

Ревизия `D2R1-PARAM-1`. Значения приняты для проектирования и будущей приёмки по делегации. Операционные цели подлежат проверке на уполномоченном этапе. Временные длительности в секундах и сутках отсчитываются в UTC, если строка явно задаёт накопленные рабочие часы или календарные дни. [Реестр решений](../02_DECISIONS.md)

## OPS

[Q-16](Q-16.md) · [Q-20](Q-20.md) · [D2-D03](D2-D03.md)

| Параметр | Значение и проверка |
| --- | --- |
| Snapshot | Один ежедневный зашифрованный снимок, начало по графику в 00:00 UTC. Предикат пригодности требует завершённой проверки снимка. Rolling retention 30 суток. |
| RPO | ≤24 непрерывных часов. Разница между моментом потери авторитетного состояния и точкой времени новейшего пригодного состояния, доступного для восстановления. Просроченная/пропущенная копия сигнализирует риск; подходящая точка 00:00 при потере в 14:00 даёт 14 часов. |
| Дневное окно | Понедельник–пятница, `[07:00,15:00)` UTC. IANA timezone пользователя влияет только на отображение. 07:00 в понедельник — OPEN; 15:00 в понедельник, 16:00 в будний день и 09:00 в субботу — CLOSED. Ticket admission и асинхронная очередь сохраняются вне окна при доступности сервиса. |
| RTO | ≤4 накопленных рабочих часов дневного окна. Начало — авторитетная UTC-запись объявления инцидента. Часы идут только на пересечении с окном UTC и останавливаются после готовности к безопасному обслуживанию и прохождения restore barriers. Инцидент в пятницу 14:00 UTC с восстановлением в понедельник 10:00 UTC даёт 4 рабочих часа. При failed restore или stale/missing restore barrier сервис остаётся закрытым для небезопасных операций; clock продолжает накапливаться в дневном окне. |
| Capacity | Single-primary, 10 tenant, штатный ingress 5 событий/с, всплеск 25 событий/с на 60 с. Цель p95 внутреннего локального решения ≤500 мс на штатной нагрузке, без времени внешнего Telegram-эффекта. |
| Бюджет | Принятый предел начального пилота 3000 RUB/месяц в исходной области. Одна primary и ежедневное копирование ограничивают стартовые compute/storage расходы, но полный budget test включает хранение/передачу backup и эксплуатационные зависимости по фактическим ценам будущего контура. Отсутствует подтверждённая смета или разрешение на расходы. |

## AUTH

[P-R1-01](P-R1-01.md) · [D2-D01](D2-D01.md)

| Параметр | Значение |
| --- | --- |
| Strong challenge TTL | 300 секунд |
| One-intent, one-use strong proof TTL | 120 секунд |
| Independent approval TTL | 900 секунд |
| Case-bound OP JIT TTL | до 1800 секунд и в пределах approval/case authority |
| Idempotency/replay horizon | 7 суток; при pending/UNKNOWN внешний marker сохраняется дольше до сверки |

## HANDLE

[P-R1-02](P-R1-02.md)

| Параметр | Значение |
| --- | --- |
| Claim normalization v1 | 3–24 ASCII символа, первая ASCII буква, остальное ASCII буквы, цифры, underscore; lowercase canonical, зарезервированные значения отклоняются. |
| Claim rate | До 5 запросов за 60 секунд на проверенного субъекта. |
| Release/reissue | Cooldown 30 суток; reissue меняет generation, старые ссылки сохраняют привязку к старому generation. |
| Profile visibility | PRIVATE по умолчанию с пустым набором context IDs; EXPLICIT_CONTEXT требует 1–32 уникальных допустимых контекста и published_fields из display_name/bio/handle. |

## RETENTION

[Q-13](Q-13.md)

| Объект | Обычный предел и триггер |
| --- | --- |
| Незавершённый черновик | 7 суток с последней активности. |
| Идентифицируемый атрибуционный ответ | До 90 суток после выхода или замены ответа. |
| Redacted diagnostics | До 14 суток с записи. |
| Закрытый ticket и завершённая санкция | До 90 суток после окончания окна апелляции. |
| Operation/attempt | 30 суток после закрытия; unresolved эффекты не считаются закрытыми. |
| Security audit | 90 суток после завершения. |
| Profile cleanup | До 24 часов с запроса, выдача закрывается немедленно. |
| Backup | 30 суток, см. OPS. |
| Deletion/revocation ledger | Не менее 37 суток, то есть backup retention + 7 суток; только необходимые guard данные. Restore требует прохождения канонического барьера и актуального поколения перед readiness. |

Профильная проверка обязательна перед обработкой реальных данных. Она может уточнить сроки и исключения через новую ревизию нормативного профиля.

## RULE

[Q-14](Q-14.md) · [P-R1-04](P-R1-04.md)

| Параметр | Значение |
| --- | --- |
| Input / rule JSON | 65536 / 32768 UTF-8 bytes |
| Expression | 128 nodes, depth 8, до 16 правил за evaluation |
| Statically accepted actions | до 16 на правило; root action quota применяется отдельно |
| Regex | До 256 UTF-8 bytes pattern, до 4096 UTF-8 bytes проверяемого поля; bounded Rust regex без look-around/backreferences |
| Text | До 8192 Unicode scalars, сохраняется независимый предел regex field |
| Evaluation | 10000 units / 10 ms / 1 MiB |
| Root | depth 4, до 32 generated events, 100000 units и 8 action intents; whole-plan atomic reservation |
| Default review | >5 наблюдаемых сообщений за 10 секунд на субъект и ресурс, напоминание через достижимый путь до одного за 24 часа на субъект и Community. |

Новый предел допустим после обновления limitsVersion и сверки schema, preview, runtime semantics и векторов. Локальные tenant/resource quotas определяет RuleSpec, который не может расширить root limits.

## PRODUCT

[Q-03](Q-03.md) · [Q-04](Q-04.md) · [D2-D02](D2-D02.md)

| Параметр | Значение |
| --- | --- |
| Legacy grace | 14 календарных дней после уведомления, ручная активация проверенной когорты. |
| Other note | До 120 Unicode scalars, опционально при включении поля. |
| FREE | 1 управляемый primary resource, 10 одновременно опубликованных правил; без платёжной интеграции. |

## Входы будущего запуска

Реестр фиксирует смысл входов. Формат файла, wire names, источники precedence и разрешение secret references задаёт эксплуатационная спецификация.

| Вход | Тип, источник и обязательная проверка | Ответственный и рубеж |
| --- | --- | --- |
| Bootstrap authority / independent approver / recovery reviewers | Проверенные principal references из актуального реестра полномочий; связаны с назначением и версией. Раздельность субъекта, approver и требуемых reviewers проверяется по authoritative identity. | Security/Operations до выдачи bootstrap permit или начала recovery. |
| Support operator / смена | Scoped operator principal и назначение смены с периодом действия; контроль case/audit authority. Пустая смена не объявляется обслуживаемой. | Ответственный Support до объявления рабочего контура. |
| Browser origin и RP ID | Проверенный HTTPS origin и подходящий доменный RP ID; exact match с зарегистрированным origin и связь с выбранным контуром. | Security/Operations до начала enrollment. |
| Credentials и custody | Обязательная ссылка на секрет с типом, scope и version; проверяются разрешимость, соответствие binding, ротация и отсутствие значения в browser/audit. | Operations до активации каждого binding или процесса, которому нужен credential. |
| Инфраструктура и смета | Подтверждённый inventory размещения, доступные storage/compute и смета со временем и единицами тарифа; проверяется принятая область и потолок пилота. | Operations и уполномоченный владелец бюджета до отдельных provisioning и расходов. |
| Правовая применимость | Ссылка на заключение профильного специалиста с областью, датой и сроком актуальности; сопоставление реальным обработкам, срокам и размещению. | Ответственный privacy/legal до обработки реальных данных. |
| Historical checkout | Канонический repository reference, commit/tree SHA, право доступа и повторного использования; воспроизводимая read-only сверка, если получен законный доступ. | Core owner до любого reuse по CORE-STRATEGY. |
| Live evidence | Ссылка на утверждённый тест, точную версию, timestamp, среду и обезличенный результат; отсутствие результата сохраняется как NOT_RUN. | Два отдельно назначаемых аудитора при будущей продуктовой приёмке соответствующего уровня. |

## Условия неухудшения retention и восстановления

37 суток — минимальный горизонт watermark, а не автоматическое разрешение GC. Удаление запрещено, пока существует покрываемый backup, незавершённый restore/replay, pending/UNKNOWN effect, неполный sealed consumer manifest или неподтверждённый ACK поколения. GC выполняет авторитетный writer после доказательства, что ни один разрешённый snapshot/receipt/job не может воскресить удалённое состояние; выдаёт scoped audit с horizon и последней проверенной generation. Недоступность доказательства сохраняет запись и закрытый read/effect gate.

Исторический вариант35d backup сохранён источниками; по делегации выбран30d rolling для одного конечного общего профиля и ограниченного бюджета хранения. Это явный supersession проектного срока, не переписывание первичной истории и не сокращение37d minimum privacy ledger. Цены не измерены; до расхода обязательна смета в потолке3000RUB и подтверждённые deployment inputs.

RPO24h — измеряемая цель по последнему завершённому и проверенному snapshot. Само наступление00:00 или начало задания не подтверждает пригодность. При failed verification/missing snapshot read model показывает RPO_AT_RISK либо RPO_BREACHED по возрасту последней пригодной копии; восстановление не обещает24h, если такой копии нет. Неуспешный restore сохраняет закрытые gates и escalation.

Нормативное уточнение CE-R1-02/03: FactorEnrollment PENDING→VERIFIED/EXPIRED/REVOKED; ISSUED относится к bootstrap permit. OtherNote максимум120 Unicode scalars. Draft7d от последнего успешного write, read не продлевает.

## Уточнение CE-R1-EVAL-01

До interpreter EXECUTE создаёт durable fenced reservation верхней границы10000 compute units при root100000. Active evaluation key не запускается повторно. Штатное completion переводит hold в measured debit и возвращает только доказанно неиспользованный остаток. После compute целый action<=8/event<=32 plan резервируется и фиксируется атомарно с outbox. Ambiguous crash списывает весь upper bound, даёт STOPPED и запрещает automatic rerun; late fence отклоняется. PREVIEW не создаёт runtime root/outbox. Численные пределы не повышены. [ADR](https://github.com/Burn2288/Genezis-Platform/blob/784eee09b69491c995af8999cef5b4540f735212/docs/d2/v2/decisions/CE-R1-EVAL-01.md). При конфликте раннего compute-before-reserve текста действует этот порядок.

Anti-flood: sliding receive-time (t-10s,t], threshold6 distinct messages/subject/resource, suppression1/24h. Fixed buckets — SUPERSEDED; Q-14 содержит boundary rationale. Newcomer/raid manual bounded lifecycle сохраняет scoped expiry/отзыв и права.

## Приоритет CE-R1-AUTH-01/02

Первый owner: nominee плюс ONE независимый authorized reviewer, два различных actor refs; lost-all recovery: TWO независимых reviewers. Permit ISSUED TTL<=300s и не позже минимального source expiry; enrollment PENDING. Zero-factor invited Admin/Moderator/owner-transfer recipient получает только INVITED_FIRST_FACTOR от current independently approved addressed invitation/transfer, без fake STAGED/recovery. Permit не выдаёт capability/accept/activation; после factor требуется обычный fresh proof и guarded action. Recheck source version/issuer epoch/approval/expiry на issue/begin/completion; revoke до completion запрещает её, revoke после factor не удаляет независимый личный factor. [AUTH01](https://github.com/Burn2288/Genezis-Platform/blob/b3f1d53e58640ae070975534d27e00540d4675e3/docs/d2/v2/decisions/CE-R1-AUTH-01.md) · [AUTH02](https://github.com/Burn2288/Genezis-Platform/blob/b3f1d53e58640ae070975534d27e00540d4675e3/docs/d2/v2/decisions/CE-R1-AUTH-02.md). Эта точная спецификация уточняет предыдущие формулировки о двух verified subjects.

Retry current: default max_attempts5 включая initial, hard10, delays seconds[1,5,30,120,600], honor Retry-After и deadline/proof/epoch. UNKNOWN не повторяется слепо. Старые8 attempts/1..300 SUPERSEDED.

## CE-R1-CUSTODY-01 retention

Принято главным инженером по делегации, не личный выбор владельца: candidate validity<=300s от creation; receipt expires=min(publication+300s,intake expiry); orphan/failed/revoked purge scan<=60s, hard live candidate purge deadline creation+360s. Activated credential исключён из orphan purge и живёт по binding/credential epoch. Nonsecret tombstone>=37d плюс unresolved/allowed restore references. Immutable encrypted backup horizon30d честно сохраняется;360s не обещает выборочное удаление из backup. Старые24h orphan retention SUPERSEDED. [ADR](https://github.com/Burn2288/Genezis-Platform/blob/5ab1c8abdded9347c9df9afc81d1693b2ea48848/docs/d2/v2/decisions/CE-R1-CUSTODY-01.md).

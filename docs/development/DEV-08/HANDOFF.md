# DEV-08 — Transaction Foundation / Unit of Work

READY_FOR_DEV_08_AUDIT. Engineering100%; DEV08.audit_1=PENDING_AUDIT. Это инженерная квалификация и передача Главному аудитору, без самостоятельного независимого PASS.

| Объект | Commit | Tree |
| --- | --- | --- |
| Qualified Source X8 | e8a22ce080bfe4d1b26ee39d0d0433a7d3e2fbf8 | 07a5ef6662aa1005bf488fde21fe86684a7d6011 |
| Raw Delivery D8 | 70a01699765f7bbe3175d11499cdeaba8924389f | 753b4a84f1c919533974c390e7dccab3d9296074 |
| External Control C8 | b09fdcea2bfed220e4d510d78b06457707618b80 | 080b642128768cb168030418262b12b1d6b91ba2 |

Reporting carrier H8 — данный отдельный commit; его точные SHA/tree передаются внешним сообщением без self-SHA цикла. Репозиторий Burn2288/Genezis-Platform. Ветки: dev/dev-08-source-c1, dev/dev-08-delivery, dev/dev-08-handoff; control: auditor/dev08-approved-qualification. Применимость по точным объектам, не будущему HEAD ветки. Предварительный b6d4254e и его metadata model сохранены без запуска; квалифицирован только указанный X8.

## Реализация и границы

UoW владеет соединением/фиксированным READ COMMITTED/абсолютным deadline и consuming commit; sealed completion obligations не допускают commit без требуемого audit/result. CAS использует точный логический PositiveInteger и проверяемую проекцию PG bigint, без wrap/lost update. Semantic claim предшествует созданию/изменению; replay требует свежей eligibility и возвращает исходный безопасный receipt/result. Mutation, idempotency result, receipt, audit и event связаны одной транзакцией. Отказ обязательного audit откатывает весь набор. Private infrastructure и синтетические данные не дают product/OP authority.

Отсутствующие production installer/Registry/Identity/OP prerequisites сохранены: активный реальный PG-контур изолирован существующим nondefault debug/Linux feature, product authority остается fail-closed. Это назначенный фундамент, не завершение всего Task2/3 и не Telegram/deployment readiness.

33 фактических native cases включают настоящий COMMIT/rollback/drop, concurrency/CAS/idempotency, numeric boundaries, audit refusal и exact same-TX joins. Durable COMMIT с удержанным TLS ACK дает CommitNotConfirmed/NotConfirmed без safe output; новая авторизованная попытка возвращает исходный receipt без повторной mutation/expiry extension. Отдельный настоящий deferred COMMIT rejection дает CommitRejected/Rejected и unchanged state. Полные шесть таблиц сравниваются до/после обычного и запрещенного replay; timestamps не могут продлеваться незаметно.

Timing измеряет execute_fixture после установления соединения: фиксированные deadline/cancellation paths должны дать ожидаемый отказ и elapsed<2s. Это engineering upper bound, не hard realtime и не отдельное доказательство reached-sleep stage. Backend observer имеет общий5s monotonic budget, каждый query/process ограничен remaining и максимум1s. PG16.8 disposable profile явно подтверждает client_connection_check_interval=100ms, роль/TLS/custody и cleanup; не заявляется мгновенная синхронная отмена сервера при Drop или универсальная production SLA.

## Фактическая квалификация и сохранность

Один завершенный полный locked CI: https://github.com/Burn2288/Genezis-Platform/actions/runs/47113224446, job144277225023, artifact15725001748, conclusion success. ZIP SHA256: 8b09ee3c0c26556e7c1687667cfeb924d91380ae88112be2778199fa147b59c6. Официальный digest проверен; exact-source collector выполнен read-only и воспроизвел CI manifest. Продуктовые проверки этим readback не повторялись.

Предыдущий незавершенный запуск47111479585/job144271088110 на source e7da725af1834bb63df1e0fa9bf07620dda6418b/control f3e97405c668c2b746da801d5402fdf5c19096ee отменен Chief после обнаружения DEV08-INT-03: collector неверно сравнивал пути разных checkout/машин. Официальные cancelled metadata/logs сохранены отдельно; collection/upload были skipped, полного PASS и подтвержденного cleanup для той попытки не заявляется. Исправлен только переносимый collector boundary с девятью metadata negative controls; текущие исходные объекты/квалификация новые, старые refs/objects не переписаны.

Ordinary:308 default +2 feature-only =310; все прежние290 именных multiplicities сохранены. Старые11 isolated names/160 calls сохранены; новые33 native calls отдельно, суммарно193. Матрицы16 A–P и прежние68+21+8+2 PASS; DEV01–06 counts/35+14 rows/DEV07 256–257 и все старые39 программы сохранены. Точные per-name counters, legacy counts и rows — ACCEPTANCE_RESULTS.json и evidence/final. Все37 обязательных read-only tamper controls отвергаются, без повторного исполнения продукта.

Ранние36 development native invocations, PARTIAL и failed attempts сохранены в S5 evidence с исходными subjects/profiles; они не переатрибутированы финальному X8. Старые child labels — историческая область wrapper, не новое product/audit разрешение. Финальная квалификация выполнена на точном X8/C8 с новым source-bound control.

D8 сохраняет все28184 Source entries и добавляет только8099 фактических allowlisted outputs. H8 сохраняет все D8 entries и добавляет отдельные отчеты. Проверены path/mode/type/blob и consumed hashes; SOURCE_DIFF_VERIFICATION.json и evidence/control отделяют внешние inputs от Source. Main e235e7c64d75cbc8a2023b845ddb889b8168989c и frozen D2 edc8f929ceea476e7a3a269e6417b69d10247f5f неизменны.

Все пять существующих потоков IDLE; их результаты интегрированы. Новые агенты/субагенты/ИИ-сессии/reviewers не создавались. Предметная проверка — существующий Главный аудитор; комплексный audit2 и merge на DEV12 по отдельному допуску. Audit2=UNASSIGNED; achieved_level=NONE; production_ready=false. Main merge, deployment и DEV09 не выполнялись.

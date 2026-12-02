# DEV-07 — единый инженерный handoff

Статус: **READY_FOR_DEV_07_AUDIT**. Инженерная работа — **100%**. Все пять существующих инженерных потоков остановлены. Независимые AUDIT_1 и AUDIT_2 пока PENDING; инженерные проверки не являются их решениями.

| Объект | Commit | Tree |
| --- | --- | --- |
| Квалифицированный X7 | `47b4d2a5f5d2adaad8f8f586b62a15f5de82e567` | `6a89495e5dc7c401b50ce5126d136a142660d9ea` |
| Минимальная поставка D7 | `a992803db40bfaf3d5b60085b69389079acf885f` | `0328fbea9bf3d09703d59d2ec9cde69a8cfdcadf` |
| Внешний контроль C7 | `5c4c6b66041321c535ca8f27e7c4d23684a4b9c9` | `3284e49890572ac8f29f75ba4d506443528a1926` |

Репозиторий: https://github.com/Burn2288/Genezis-Platform . Source — `dev/dev-07-qualification-fix`; delivery — `dev/dev-07-delivery`; control — `auditor/dev07-approved-qualification`. Все проверки и решения применять к точным SHA, а не к будущему состоянию ветки.

Фактический CI: https://github.com/Burn2288/Genezis-Platform/actions/runs/46917495160 . Job `143589443631`, attempt 1, conclusion **success**, включая read-only collector. Artifact `15627001385`; ZIP SHA-256 `cffddc2cfe87ef55b11a8ea38f96a96b85e84cafd6e7649470cdd06aa89be29c`. Официальный digest сверён с полученным ZIP; повторный read-only запуск неизменённого collector воспроизвёл тот же CI review manifest. Локальный readback использует реальный CPython 3.12.16 через стандартный Windows venv launcher; продуктовые тесты им повторно не выполнялись.

D7 содержит **ровно 14 873 неизменённых входа X7 и 4 730 фактических allowlisted outputs**, всего 19 603 Git-записи. Отличие от X7 — исключительно добавление `docs/development/DEV-07/evidence/final/`. Для каждого входа сохранены path/mode/type/blob и SHA-256; для каждого raw output проверены Git blob и SHA-256. Доказательство: `evidence/qualification-run-46917495160/APPLICABILITY.json`, полный output inventory — `DELIVERY_OUTPUTS.json`, полный qualified input inventory — `evidence/final/SOURCE_INPUTS.json`.

Этот отдельный reporting carrier добавляет handoff, API metadata, raw job log, control-role inputs, readback receipts и финальный статус без изменения D7. Его commit указывается во внешнем сообщении передачи, чтобы избежать self-SHA цикла. Все исходные квалифицированные README/RESULT/HANDOFF/matrices сохранены как prequalification snapshots; текущий итог находится в **FINAL_RESULT.json** и данном **FINAL_HANDOFF.md**. Новая отчётность не подменяет квалифицированные входы и не требует повторной дорогой квалификации.

## Фактическое покрытие

- 281 обычный Rust-тест; все прежние 257 имён и их multiplicity сохранены.
- Все восемь обнаруженных isolated-имён выполнены. Старые пять имён имеют ровно 17 требуемых запусков; новый PG matrix — 55 native invocations, S1 real TLS test — 1, S2 operator — 1. Operator test обозначен отдельно и не является TLS admission.
- Все 68 требований A–R прошли: 66 новых фактических DB/native/CLI-сценариев плюс locked build и полная регрессия. `evidence/final/REQUIREMENTS_RESULTS.json` сохраняет нормативное основание, scope, expected/actual, exit, evidence, точные source/tree и imitations.
- Сохранены и фактически проверены прежние 35 A–N и 14 R2-строк; 89 CLI, 9 audit probes, 31 extra controls; 66 DEV03 variants, 35 path controls, 151 DEV02 vectors, 12 findings, 86 audit controls, 106 UTC cases, 49 DEV04 R1 directory controls. Старые программы, pins и ожидаемые результаты не менялись.
- PostgreSQL 16.8 (`server_version_num=160008`) и pinned image; фактические TLS/credential/ambient negatives, privilege/catalog observations, буквальные восемь phase-zero таблиц, schema-zero denial, ledger history/drift/gap/duplicate/status/range checks, реальные advisory locks, атомарность SQL+ledger и rollback, signed-plan suffix, startup ordering/NOT_READY, traces и cleanup. Все runtime/installer/operator ограничения остаются явно обозначенными в исходном задании и raw evidence.

## Границы и сохранность

Production DB source/installation/maintenance authority не создаётся. Production DDL и admission закрыты при отсутствии будущего полномочия; isolated debug harness не является авторизованным Phase0Installer. Приложение не получает READY/listeners/serve admission. Полные ConfigController, durable CAS, UnitOfWork, product/OP/custody/cold migration tables, mandatory audit subsystem и Telegram/Mini App не включены. Пакет не объявляет завершёнными все roadmap tasks №2/№3.

SQLx 0.8.3 имеет явную локальную patch revision: только exclusive configured CA roots и additive options constructor без ambient defaults. Проверены официальные archives и 204 включённых upstream файла; это не unmodified upstream claim. Cargo lock сохраняет прежние координаты кроме обоснованного bitflags 2.13.2→2.9.4 для необходимого SQLx/serde разрешения. Подробности и SHA — в `evidence/CHIEF_OFFICIAL_CRATE_REVIEW.json`, `CHIEF_SQLX_MINIMAL_DIFF.patch`, `CHIEF_LOCK_REVIEW.json`.

Единственная адаптация старого identity-test setup — два обязательных приватных поля через фактическую synthetic installed verification; исходные assertions и имя сохранены. Полное сравнение старого файла и source mapping опубликованы в S4 evidence/CHIEF_S4_REVIEW. Отдельная последняя HELP-коррекция возвращает старую фразу, не меняя тест.

Первый source `bd5757b3c60ff042a54d7b6fafef45d80116d77c`, control `7bd5d9d72f58bc4c3867668b636bcd69c8c91137`, failed CI `46912365618` и оригинальные diagnostics сохранены в `evidence/qualification-attempt-1/`. Причина воспроизведена на том же source: прежний HELP assertion. S4 исправил ровно одну строку; S5 добавил bounded сохранение глубоких failure logs до flattening и доказал его на actual failed child и negative partial selfcheck. Новая полная квалификация проведена вследствие этих материальных изменений, а не ради отчётности или случайной повторной попытки.

Main подтверждён неизменным: `06dd02ce55f27cd5c202ab285d6942adb286bc2a`. Frozen D2 tree: `edc8f929ceea476e7a3a269e6417b69d10247f5f`. Наблюдение remote refs и состояния пяти потоков опубликовано рядом с qualification metadata. Private fixtures, DSN, passwords, private TLS/signing material, source scratch и исполняемые тестовые binaries не включены в outputs. Фактические cleanup receipts и privacy checks сохранены.

## Запрос обоим существующим независимым аудиторам

Получить два самостоятельных заключения по **одним и тем же X7/D7/C7 и всему первоначальному DEV-07 scope**, с проверкой применимости evidence и сохранности старых регрессий. Инженерный статус 100% и CI success не подменяют независимый PASS. Если для самостоятельного решения нужен дополнительный адресный replay, указать точный scope; его организацию владелец разрешил на постоянной основе.

Не создавать дополнительных агентов/сессий/reviewers, не использовать S5 как второго аудитора и не редактировать квалифицированный продукт/тесты. При конкретных замечаниях адресная коррекция выполняется после распоряжения Главного аудитора. После двух положительных заключений Chief сформирует точный merge candidate и докажет применимость обоих аудитов к нему. Фактический merge требует **отдельного разрешения владельца** на конкретный кандидат.

DEV-01–DEV-06 CLOSED/MERGED; DEV-07 merge NOT_MERGED; `achieved_level=NONE`, `production_ready=false`, DEV-08 NOT_AUTHORIZED. Deployment не выполнялся.

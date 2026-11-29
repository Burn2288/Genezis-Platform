# DEV-03. Целостность release snapshot

База `71c2a6cd592db5027d84ff147ec9cb209fd3b11c`, tree `275ec8e08e88280ab613f9c4545d37aaadb252e1`. [DEV-02 принят после R1](../../auditor/DEV-02-REAUDIT-2026-11-30-R1/AUDIT_REPORT.md). Применяются [RELEASE_TRUST](../../d2/v2/RELEASE_TRUST.md), [BUILD_RUN_CONFIG](../../d2/v2/BUILD_RUN_CONFIG.md) и [schema release-manifest](../../d2/v2/schemas/release-manifest.schema.json).

Решения приняты актором `CHIEF_ENGINEER_UNDER_OWNER_DELEGATION`.

- Поставщик передаёт список файлов с относительными Linux-путями, типами и байтами. Компонент отклоняет дубликаты, alias, коллизии файл/префикс и запрещённые типы. Извлечение архива, работа с файловой системой и защита от гонок относятся к будущему установленному verifier.
- `release.json` проверяется по закрытой схеме и хешируется в RFC 8785. JSON Schema integer и допустимость точной числовой канонизации проверяются отдельно. Размер проверяется по байтам snapshot; подписанный план следует ограничениям чисел ReleaseAuthorization.
- `vendor-lock.json` проверяется отдельным `vendor_lock_sha256`. Frozen schema исключает этот корневой путь из `manifest.files`, хотя BUILD_RUN_CONFIG включает его в раскладку. Backend/frontend lock digests остаются в подписанном манифесте, проверка отсутствующих исходных lockfile относится к build provenance.
- Для `assets_sha256` используются файлы `web/assets/**`. Строка состоит из UTF-8 пути относительно `web/`, NUL, lowercase hex SHA-256 и LF. Строки упорядочены по байтам пути, включая LF после последней строки. Контрольные символы в путях отклоняются для однозначной кодировки. Независимый fixture фиксирует ожидаемые байты и digest.
- План включает проверенные последовательные шаги из независимого `from_schema` до цели, сортируемые по числу. Phase0 проверяется отдельно. Транзакционность — явное объявление, связанное с подписанным планом. Исполнение и анализ SQL вынесены за границу.
- Подписанная авторизация проверяется принятым verifier DEV-02. Ожидаемый deployment/channel, выбранные release/source и from_schema передаются отдельно. Выход подтверждает содержимое snapshot в контексте текущего вызова. Host provenance, ELF, установка, SQL и startup остаются вне пакета.

| Поток | Физическое владение |
| --- | --- |
| S1 | Root Cargo.toml, Cargo.lock, toolchain/build |
| S2 | crates/contracts/** |
| S3 | crates/runtime/src/release_integrity/**, runtime manifest/export и при необходимости apps/core/** |
| S4 | crates/runtime/src/release_verification/** |
| S5 | crates/runtime/tests/dev03_release_integrity.rs, fixtures/**, evidence/** |

Главный инженер владеет организационными указателями, интеграцией и итоговым отчётом. Работают пять существующих потоков, каждый выполняет свою часть лично. Дополнительные ИИ, субагенты и агентные reviewers не используются.

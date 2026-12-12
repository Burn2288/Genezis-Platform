# Установка operator-v1 для FUNCTIONAL_TEST

[Исключения и границы](../../auditor/OWNER_DIRECTIVES/FT_SIMPLIFIED_PROVISIONING_v1.md) · [План и откат](FT_CONTROLLED_LAUNCH_PLAN.md)

Только после отдельного разрешения владельца на размещение. Не подключать публичный вход до локальной проверки. Использовать отдельный Linux x86_64 контур, свободные loopback-порты и чистую PostgreSQL 16. При конфликте UID, каталогов, сети или портов остановиться. Не менять соседние службы.

## Подготовка

1. Сверить commit, хеши и доверенный источник поставки независимо от скачанного архива. Не переносить в установку тестовые ключи, БД и данные подтверждающего запуска.
2. В закрытом операторском контуре подготовить собственные TLS, доверенные ключи, recovery/OP, policy и реестры с согласованными ACTIVE revision, digest и точным HTTPS origin. Использовать канонический JSON. Ключи подписи держать вне каталога приложения.
3. Ввести через защищённые файлы токен бота, session MAC, данные PostgreSQL и заранее сверенный числовой Telegram ID владельца. Не передавать значения через Git, argv или журнал. Каталог секретов 0700, файлы 0600, владелец UID 10001. В ft_allowlist первоначально оставить только этот ID.

## Подписание и размещение файлов

Использовать сохранённые binaries после сверки SHA256SUMS и PROVENANCE.json, web из [исходного архива](https://github.com/Burn2288/Genezis-Platform/actions/runs/48617983071/artifacts/16438178623) SHA256 `ed83511fb6ad7224f185d3ed6f46a6525843549c21ae5a89e28a3efc557fcd3a`. CI kit подписан одноразовым ключом и запрещён для VDS.

В закрытом каталоге создать inputs.json (0600). Поля абсолютных путей repo, core, base_helper, web, phase0, schema10, schema11, schema3, operator_key указывают на чистый checkout, два ELF, каталог web, migrations/phase0.sql, единственные SQL в docs/development/DEV-{10,11}/migrations, migrations/20261210_identity_bootstrap.sql и приватный Ed25519 PEM соответственно. Добавить deployment_id, новый release_id, source_commit, source_tree и числовой source_epoch из git show -s --format=%ct. Не копировать приватный ключ на VDS.

На узле подготовить PRIVATE (root, 0700) с ft.pilot.json, pg-ca.crt, recovery.json, recovery-trust.json, op-authority.json, ft.env (GENEZIS_DB_DSN, без переопределения профиля) и secrets/ с owner_telegram_user_id/1, ft_allowlist и штатными credentials. До установки входы принадлежат root, после копирования секретами владеет UID 10001. В config задать assets_dir и migration_dir относительно физического ROOT_RELEASE как абсолютные пути runtime/web и signed/migrations.

```sh
# Подписывающий контур, Node и GNU tar
bash scripts/release/ft_package.sh "$INPUTS_JSON" "$KIT"
# После защищённой передачи дерева KIT на узел, из доверенного checkout
bash deploy/vds/ft_install.sh "$KIT" "$EXTERNAL_PUBLIC_KEY" "$PRIVATE"
ROOT_RELEASE=$(readlink -e /opt/genezis-platform/current)
BASE_HELPER="$ROOT_RELEASE/operator/genezis-ft-base"
BASE_SHA256=$(cut -d' ' -f1 "$BASE_HELPER.sha256")
CONFIG=/var/lib/genezis-platform/config/ft.pilot.json
AUTHORIZATION=/var/lib/genezis-platform/config/ft-release-authorization.json
TRUST=/etc/genezis/release-trust/registry.json
CA=/var/lib/genezis-platform/config/pg-ca.crt
```

Продолжать только после FT_FILES_INSTALLED_NOT_STARTED. При частичной установке остановиться и сверить созданные пути с исходной описью. Запрещено затирать предыдущую установку. Проверить отсутствие конфликта с существующим unit и оценить CAP_DAC_READ_SEARCH до допуска на общий хост.

## Однократное создание Base

Из защищённой копии репозитория на точном commit поставки выполнить от root. Переменные ниже задают абсолютные пути, идентификаторы и контрольную сумму из доверенного канала. DB_REF содержит только версионную ссылку на credential обслуживания. База должна быть отдельной и пустой.

```sh
export GENEZIS_FT_PROFILE=operator-v1
sh deploy/vds/ft_base.sh --helper "$BASE_HELPER" --helper-sha256 "$BASE_SHA256" \
  --config "$CONFIG" --authorization "$AUTHORIZATION" --release-trust "$TRUST" \
  --db-ref "$DB_REF" --host "$PGHOST" --port "$PGPORT" --database "$PGDATABASE" --ca "$CA"
```

Ожидать schema 3 и INSTALLED. При неопределённом результате commit остановиться и проверить историю миграций. Повторно на этой базе инициализатор не запускать. Оставить helper в закрытом operator/ и убрать доступ Core к maintenance credential. Не вносить вручную READY, роли или записи подтверждения.

## Контролируемый запуск и отзыв

После Base выполнить штатную активацию конфигурации с действительными recovery/OP, политиками и серверными реестрами по [плану](FT_CONTROLLED_LAUNCH_PLAN.md). Если входов или штатной активации нет, остановиться. Окно verifier до 300 секунд. Перед проверкой или запуском в пределах часового разрешения выполнить `bash deploy/vds/ft_install.sh --refresh-context "$KIT" "$EXTERNAL_PUBLIC_KEY" "$PRIVATE"`. За пределами срока требуется новое подписанное разрешение. Не отключать контроль времени или read-only mounts.

После одобрения выполнить `systemctl daemon-reload` и `systemctl start genezis-ft.service`. Проверить на 127.0.0.1:18080 live, ready, HTML, ресурсы и /v2/runtime с ft_operator_profile. При отказе остановить только genezis-ft.service. Не открывать внешний доступ без отдельного решения.

Первый вход выполняет заранее указанный владелец через подписанные Telegram WebApp данные. Проверить серверную роль owner и отсутствие запроса bootstrap. Для отзыва атомарно заменить ft_allowlist файлом с теми же правами без соответствующего ID. Пустой список закрывает доступ всем. Проверить отказ с прежней cookie и при новом входе. Не сбрасывать назначение и не менять owner credential для передачи прав.

production_ready=false · achieved_level=NONE. Реальный Telegram, постоянная работа после истечения доверенных входов и сосуществование на VDS требуют проверки на этапе разрешённого запуска.

## Результат первой изолированной проверки

[Запуск 48970473178](https://github.com/Burn2288/Genezis-Platform/actions/runs/48970473178) · [JSON](https://github.com/Burn2288/Genezis-Platform/actions/runs/48970473178/artifacts/16614374892) · [бинарники](https://github.com/Burn2288/Genezis-Platform/actions/runs/48970473178/artifacts/16615690313) · [тестовый комплект](https://github.com/Burn2288/Genezis-Platform/actions/runs/48970473178/artifacts/16615530705)

Сценарий 1/1, SCENARIO_FAILED, exit 101, cleanup_ok=true. Source 447d91ab40a982438a605f409487f581081aaa2b, tree 5afd90bed2e219f7ddaf346a66df1cb980410c16. SHA256 архива 89ded9c2004f3686ee7bfbf4be2b1e772489d35e481b587bef8e790f9f4a78e1. Скачать артефакты в пределах семи дней.

Создание Base через операторский API и подготовка Core дошли до prepare_complete. Применялись изолированные OP-входы fixture. Установка unit на хост, операторские входы VDS и настоящий Telegram не проверялись.

Единый блокер — FT_OWNER_OBSERVER_FAILED. Первый SELECT сценария требовал dev10_identity.telegram_application до первого допуска. Таблица создаётся только при подтверждённом admission (identity/store.rs, telegram_application) и отсутствует в исходных миграциях. SQLSTATE в отчёте отсутствует. Исправление наблюдателя после запуска учитывает отсутствие таблицы только до входа. Проверка сессии, отказ постороннему, интерфейс владельца, закрытие и отзыв остаются неподтверждёнными. Повторного запуска не было. Допуск к размещению не заявлен.


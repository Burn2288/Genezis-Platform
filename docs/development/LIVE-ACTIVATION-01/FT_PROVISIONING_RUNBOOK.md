# Установка operator-v1 для FUNCTIONAL_TEST

Актуализация FT-PROVISIONING-FINAL-CONFIRMATION / DOMAIN UPDATE от 2026-12-12, база `49626f0f`. Единственный публичный origin — `https://genezis-platform.jcmir.ru`, Mini App — `https://genezis-platform.jcmir.ru/app/`, WebAuthn RP ID — `genezis-platform.jcmir.ru`. Эти параметры заменяют прежние адреса в текущих инструкциях; исторические отчёты и их результаты сохраняются. Туннель не используется. Документ не подтверждает DNS, IPv4, сертификат, прохождение финального сценария или размещение: это ещё предстоит проверить.

[Исключения и границы](../../auditor/OWNER_DIRECTIVES/FT_SIMPLIFIED_PROVISIONING_v1.md) · [План и откат](FT_CONTROLLED_LAUNCH_PLAN.md)

Только после отдельного разрешения владельца на размещение. Не подключать публичный вход до локальной проверки. Использовать отдельный Linux x86_64 контур, свободные loopback-порты и чистую PostgreSQL 16. При конфликте UID, каталогов, сети или портов остановиться. Не менять соседние службы.

## Действия владельца: адрес, DNS и Telegram

До разрешённого размещения владелец выполняет следующий чек-лист и передаёт инженеру только подтверждённые параметры, без секретов:

1. Проверить назначенный VDS публичный IPv4 в панели провайдера и сетевой конфигурации узла. `82.47.160.192` — только предварительный кандидат, не подтверждённый адрес для записи DNS. При выборе дополнительного IPv4 подтвердить его назначение и маршрутизацию на том же VDS.
2. Проверить делегирование `jcmir.ru`: NS у регистратора, ответ публичного DNS и SOA/авторитетный ответ зоны должны согласоваться. Панель REG.RU является местом изменения A только если обслуживает действительную авторитетную зону. Если NS у другого DNS-провайдера — править соответствующую зону там; NS ради приложения не менять.
3. После проверки NS создать только A `genezis-platform` → подтверждённый IPv4, TTL 300–600 секунд. Проверить существующие записи именно этого имени: не оставлять конфликтующий CNAME или неподтверждённый AAAA. Другие имена, NS и работающие сервисы не менять. Проверить A у авторитетного NS и минимум двух независимых рекурсивных резолверов; дождаться согласования ответов.
4. Подтвердить один из путей HTTPS из [README](../../../deploy/vds/README.md): совместимый существующий SNI router либо дополнительный выделенный IPv4 на том же VDS, когда Xray не занимает wildcard `:443`. Несовместимый router и wildcard Xray — блокер, а не разрешение перенастроить VPN.
5. Выпустить сертификат только DNS-01 для `genezis-platform.jcmir.ru` в отдельном контуре ACME. TXT `_acme-challenge.genezis-platform.jcmir.ru` добавить у фактического авторитетного DNS-провайдера. Не использовать HTTP-01/TLS-ALPN-01, не занимать 80/443 для challenge, не менять nginx-certbot. Ключ остаётся на узле в защищённом хранилище. При ручном DNS-01 заранее назначить ответственного за продление и повторный TXT challenge.
6. Владелец `@GenezisPlatformBot` после подтверждения HTTPS задаёт в BotFather URL меню/Main Mini App `https://genezis-platform.jcmir.ru/app/` и согласует domain `genezis-platform.jcmir.ru` там, где он требуется настройками Telegram. Токен передаётся только через защищённый файл, не в переписку/Git/argv. Зафиксировать свой числовой Telegram ID для owner credential и начального допуска.

## Действия инженера/оператора: подготовка

1. Сверить commit, хеши и доверенный источник поставки независимо от скачанного архива. Не переносить в установку тестовые ключи, БД и данные подтверждающего запуска.
2. В закрытом операторском контуре подготовить собственные TLS, доверенные ключи, recovery/OP, policy и реестры с согласованными ACTIVE revision, digest и точным HTTPS origin. Параметры `public_origin` и единственный `allowed_browser_origins` — `https://genezis-platform.jcmir.ru`; `webauthn_rp_id` — `genezis-platform.jcmir.ru` (без схемы и пути). В активных policy/OP/CORS/Telegram-настройках не оставлять прежние origin или тестовые callback. Не придумывать отдельный публичный OP-домен: использовать только поддерживаемый контракт с этим origin, а несовместимость вынести ROOT как блокер. Перед подписанием и активацией пересчитать связанные digests/ACTIVE bindings штатным способом; строковая подмена после подписи недопустима. Использовать канонический JSON. Ключи подписи держать вне каталога приложения.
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
CONFIG=/var/lib/genezis-platform/operator/ft.pilot.json
AUTHORIZATION=/var/lib/genezis-platform/operator/release-authorization.json
TRUST=/etc/genezis/release-trust/registry.json
CA=/var/lib/genezis-platform/operator/pg-ca.crt
export GENEZIS_FT_BASE_DRIVER="$ROOT_RELEASE/scripts/release/ft_base.py"
```

Продолжать только после FT_FILES_INSTALLED_NOT_STARTED. При частичной установке остановиться и сверить созданные пути с исходной описью. Запрещено затирать предыдущую установку. Проверить отсутствие конфликта с существующим unit и оценить CAP_DAC_READ_SEARCH до допуска на общий хост.

## Однократное создание Base

Из защищённой копии репозитория на точном commit поставки выполнить от root. Переменные ниже задают абсолютные пути, идентификаторы и контрольную сумму из доверенного канала. DB_REF содержит только версионную ссылку на credential обслуживания. База должна быть отдельной и пустой.

```sh
export GENEZIS_FT_PROFILE=operator-v1
sh "$ROOT_RELEASE/deploy/vds/ft_base.sh" --helper "$BASE_HELPER" --helper-sha256 "$BASE_SHA256" \
  --config "$CONFIG" --authorization "$AUTHORIZATION" --release-trust "$TRUST" \
  --db-ref "$DB_REF" --host "$PGHOST" --port "$PGPORT" --database "$PGDATABASE" --ca "$CA"
```

Для S5 использовать именно root-owned копии `operator/` выше; runtime-копии в `config/` принадлежат UID 10001 и не проходят проверку защищённых входов driver. Ожидать `FT_BASE_INITIALIZED=true`, schema 3 и INSTALLED. При неопределённом результате commit остановиться и проверить историю миграций. Повторно на этой базе инициализатор не запускать. Оставить helper в закрытом operator/ и убрать доступ Core к maintenance credential. Не вносить вручную READY, роли или записи подтверждения.

## Контролируемый запуск и отзыв

После Base выполнить штатную активацию конфигурации с действительными recovery/OP, политиками и серверными реестрами по [плану](FT_CONTROLLED_LAUNCH_PLAN.md). Если входов или штатной активации нет, остановиться. Окно verifier до 300 секунд. Перед проверкой или запуском в пределах часового разрешения выполнить `bash deploy/vds/ft_install.sh --refresh-context "$KIT" "$EXTERNAL_PUBLIC_KEY" "$PRIVATE"`. За пределами срока требуется новое подписанное разрешение. Не отключать контроль времени или read-only mounts.

После одобрения выполнить `systemctl daemon-reload` и `systemctl start genezis-ft.service`. Проверить на 127.0.0.1:18080 live, ready, HTML, ресурсы и /v2/runtime с ft_operator_profile. При отказе остановить только genezis-ft.service. Не открывать внешний доступ без отдельного решения. До и после каждого разрешённого шага сравнить состояние существующих Xray/VPN, nginx-certbot, ai-shop и tunnel reserve; не перезапускать их. PostgreSQL слушает только loopback/изолированную сеть, например `127.0.0.1:55433:5432`, без публичного 5432, без общего network/volume и без DSN в выводе. Проверить отсутствие конфликтов портов/подсетей до создания БД.

## Локальные, внешние проверки и GUI владельца

Инженер сначала проверяет локально: `/health/live` и `/health/ready` возвращают 200 при действительных доверенных входах; `/app/` даёт HTML и каждый реально указанный в нём ресурс — 200; `/v2/runtime` указывает `environment=pilot`, `ft_operator_profile=true`, synthetic-возможности выключены. Передавать корректный Host/Origin `https://genezis-platform.jcmir.ru`, где это требуется контрактом. Не заменять readiness одним успешным TCP соединением. Провал любого gate закрывает маршрут.

После отдельного разрешения на маршрут инженер с внешней сети проверяет DNS, SAN/цепочку/срок HTTPS-сертификата без `-k`, HTML `/app/`, ресурсы и `/v2/runtime` на единственном origin. Proxy сохраняет Host/Origin, cookies, CSRF, query и путь, не кеширует auth/API, не подменяет серверную authority и не публикует DB, OP-служебные listener или fixture endpoints. Запросы synthetic-маршрутов должны быть недоступны без выдачи полномочий. Пример и команды в [README](../../../deploy/vds/README.md) — будущие операторские действия, в этой редакции они не выполнялись.

Владелец открывает Mini App из `@GenezisPlatformBot` в Telegram, выполняет реальный WebApp вход, подтверждает роль owner, рабочий интерфейс и одно выбранное основное действие с последующим чтением результата. Инженер отдельно подтверждает отказ неразрешённому ID и после согласованного отзыва — отказ прежней сессии и повторному входу без передачи владения. Не выкладывать initData, cookie, CSRF, токены, ID или содержимое действий в публичный отчёт; передать только статусы и обезличенные результаты. Действия с отзывом владельца заранее согласовать с ним, сохранить возможность операторского восстановления allowlist без сброса постоянного owner marker.

Реальный Telegram GUI считается `NOT_RUN`, пока владелец физически не выполнил этот чек-лист. При откате остановить только GENEZIS unit и его отдельный proxy, закрыть только новый маршрут; БД и секреты сохранить. Не выполнять общий `docker compose down`, массовый restart nginx/Xray или автоматический повтор Base. Возврат на прежний Core возможен только после проверки совместимости Base и разрешения оператора.

Первый вход выполняет заранее указанный владелец через подписанные Telegram WebApp данные. Проверить серверную роль owner и отсутствие запроса bootstrap. Для отзыва атомарно заменить ft_allowlist файлом с теми же правами без соответствующего ID. Пустой список закрывает доступ всем. Проверить отказ с прежней cookie и при новом входе. Не сбрасывать назначение и не менять owner credential для передачи прав.

production_ready=false · achieved_level=NONE. Реальный Telegram, постоянная работа после истечения доверенных входов и сосуществование на VDS требуют проверки на этапе разрешённого запуска.

## Сохранённое свидетельство: первая изолированная проверка

Следующий раздел — исторический результат до DOMAIN UPDATE. Его source, артефакты и отказ не изменены; он не является результатом нового финального сценария. Финальный запуск выполняет и фиксирует только ROOT.

[Запуск 48970473178](https://github.com/Burn2288/Genezis-Platform/actions/runs/48970473178) · [JSON](https://github.com/Burn2288/Genezis-Platform/actions/runs/48970473178/artifacts/16614374892) · [бинарники](https://github.com/Burn2288/Genezis-Platform/actions/runs/48970473178/artifacts/16615690313) · [тестовый комплект](https://github.com/Burn2288/Genezis-Platform/actions/runs/48970473178/artifacts/16615530705)

Сценарий 1/1, SCENARIO_FAILED, exit 101, cleanup_ok=true. Source 447d91ab40a982438a605f409487f581081aaa2b, tree 5afd90bed2e219f7ddaf346a66df1cb980410c16. SHA256 архива 89ded9c2004f3686ee7bfbf4be2b1e772489d35e481b587bef8e790f9f4a78e1. Скачать артефакты в пределах семи дней.

Создание Base через операторский API и подготовка Core дошли до prepare_complete. Применялись изолированные OP-входы fixture. Установка unit на хост, операторские входы VDS и настоящий Telegram не проверялись.

Единый блокер — FT_OWNER_OBSERVER_FAILED. Первый SELECT сценария требовал dev10_identity.telegram_application до первого допуска. Таблица создаётся только при подтверждённом admission (identity/store.rs, telegram_application) и отсутствует в исходных миграциях. SQLSTATE в отчёте отсутствует. Исправление наблюдателя после запуска учитывает отсутствие таблицы только до входа. Проверка сессии, отказ постороннему, интерфейс владельца, закрытие и отзыв остаются неподтверждёнными. Повторного запуска не было. Допуск к размещению не заявлен.


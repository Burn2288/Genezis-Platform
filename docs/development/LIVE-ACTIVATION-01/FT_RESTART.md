# FT context: непрерывная работа и восстановление mounts

Текущий порядок — **FT-CONTINUOUS-OPERATION-01 v1**, база S2 `92f4686b`. Только явно выбранные `GENEZIS_FT_PROFILE=operator-v1` и `GENEZIS_FT_CONTINUOUS=1`. Подписанные ReleaseAuthorization и issuer registry имеют окна не более 30 суток, подпись выполняется offline. Context по-прежнему ограничен 300 секундами. Обновление context не переподписывает и не продлевает auth/key, Session, permit или OP proof; нет повторного Base, Genesis, ACTIVE, нового владельца или SQL-прав. Обычный профиль Core и Frozen D2 не меняются. Эта поставка проверена статически; runtime, mounts, systemd и сценарий не запускались.

## Почему обновление необходимо работающему Core

При старте `cli_serve` проверяет release, но проверка доверия также повторяется при каждом `LiveReadinessState::current_inputs`: `DbProbeWorker::spawn → probe_live_db_readiness → migrate::verify_startup_history → verify_installed_release_identity`. На canonical Base заново проверяются context/time, release signature/key/revocation и signed migration history. DB probe ограничен 2 секундами, ожидание его ответа — 3 секундами. При отказе `db_connected=false`, `schema_compatible=false`; readiness выдаёт `STORAGE_UNAVAILABLE` и `SCHEMA_INCOMPATIBLE`.

После expiry `/health/ready` возвращает 503; readiness закрывает contracts, OP entry, bootstrap admission/begin/verify/nomination/bind/status/native FIRST_OWNER, Telegram WebApp/owner-bootstrap/webhook, worker admission и periodic worker ticks. Более ранние Host/Origin/method guards могут вернуть свои коды. Это запрет нового admission, не отмена уже начатого эффекта/UNKNOWN. `/health/live`, `/app/*` и runtime metadata могут остаться доступны и не доказывают READY. Автоматический выход процесса по expiry не требуется: LIVE может сочетаться с закрытыми операциями.

## Общий модуль и точные команды

[ft_restart.sh](../../../deploy/vds/ft_restart.sh) — тонкий shell-wrapper над соседним [ft_context.py](../../../deploy/vds/ft_context.py). Модуль ничего не читает/пишет, не создаёт процессы, mounts или locks при импорте; CLI запускается только под `if __name__ == '__main__'`.

- `renew(context: dict, now: datetime, expires: datetime) -> dict`: оба времени timezone-aware UTC; `now < expires`. Возвращает глубокую копию, меняет только `authoritative_utc=now−1s` и `authoritative_until_utc=min(now+299s, expires)`. Конец исключён. Интервал не более 300 секунд, signed expiry не превышен; невалидное/naive время отвергается. Это преобразователь уже проверенных входов, не замена проверки подписи.
- `replace_context(source: pathlib.Path, target: pathlib.Path)`: source уже записан 0600 в защищённом приватном каталоге; target — существующий отдельный mountpoint, regular 0600. Владельцы root/текущий euid, абсолютные пути без symlinks. Под `flock` выполняет только точный `umount target`, `mount --bind source target`, `mount -o remount,bind,ro target` и проверку read-only. Нет lazy/recursive unmount, изменения propagation или parent mounts. S3 вызывает эти же функции через импорт абсолютного `FT_CONTEXT_MODULE` в своей namespace без systemd; caller сохраняет проверку подписанных inputs и ограничивает источники двумя слотами. Ошибка mount не маскируется.

PUBLIC во всех CLI-командах **только `/etc/genezis/ft-release-public.pem`**, root-owned 0600, с защищёнными родителями, независимо сверенный до установки. Скрипт не принимает другой путь или ключ из renewal/kit. S4 устанавливает этот публичный pin из проверенного внешнего ключа. Приватные ключи на VDS не копируются.

## Обновление каждые 120 секунд

S4 поставляет `genezis-ft-context.service` и `.timer`, S1 включает их и модуль в подписанный kit. Timer каждые 120 секунд запускает от root:

`ft_restart.sh --refresh-context /etc/genezis/ft-release-public.pem`

Это разрешённое автоматическое **обновление context**, без новой подписи, restart, installer или DB-запросов. Проверяются исходный signed KIT inventory и неизменные Core/web/helper/CLI/manifest; действующие подписи и окна auth/key, те же deployment/release/source/migration pins, key/scopes/version, отсутствие отзыва, точный unit без drop-ins. Окна original и текущих signed inputs не превышают 30 суток. Уже истёкшие/отозванные/подменённые inputs закрывают процедуру. `renew` получает минимум signed expiry auth и key; последнее окно context может быть короче 300 секунд. Непроверенное время или clock override не используются.

Для auto и restore дополнительно обязательны подписанные `authorization_id=ft-operator-continuous-v1`, `channel=ft-operator-v1`, `issuer_id=ft-operator-release`. Одних env flags недостаточно для применения continuous режима к обычному install authorization. Stopped renewal сохраняет возможность обычного operator-v1 при его прежних окнах. Обе завершающие Core-проверки получают очищенное окружение с явным `GENEZIS_FT_PROFILE=operator-v1`, включая `--refresh-stopped`: сначала bundle verify с `--release-root`, затем installed verifier без этого аргумента, реально читающий context/read-only mounts. В обоих случаях `--manifest` — литерал `release.json`.

При active unit проверяются MainPID и `/proc/PID/exe` равный установленному Core; открытым fd закрепляется именно его mount namespace. `ProtectSystem=strict` может отделить service view от host. Проверяются исходные auth/registry/context в обоих views; обновляется host context и, если propagation не доставила изменение, только context mount в namespace этого Core. Затем проверяются точные bytes/read-only mounts, прежний MainPID/executable и retained Core `artifact verify --manifest release.json` в том же namespace. Другие сервисы и mounts не затрагиваются. Нет автоматического stop/start/restart/daemon-reload. Успех — `FT_CONTEXT_REFRESHED_NO_RESTART`; следующий `current_inputs` прочитает новое окно. Прочие DB/recovery/session guards сохраняются.

## Старт и reboot без повторной установки

До Core в host namespace S4 `genezis-ft-restore.service` запускает:

`ft_restart.sh --restore /etc/genezis/ft-release-public.pem`

Core может быть inactive/failed **или activating с MainPID=0**: restore не требует только inactive и не входит в ещё не запущенный namespace Core. Уже работающий Core в этом режиме отвергается. Из проверенных неизменных installed release и действующих подписанных auth/registry восстанавливаются отдельные registry/context read-only bind mounts, в том числе после потери mounts при reboot. Существующие target files сохраняются, их отсутствие/подмена — ошибка, не повод установить продукт заново. Доверенный текущий registry берётся из фиксированного защищённого сохранённого источника, если он существует; pins/revocation проверяются также на underlying target, поэтому сохранённый старый pin не отменяет явный отзыв. Окно context строится заново только в пределах валидных signed inputs. Успех — `FT_CONTEXT_RESTORED_CORE_NOT_STARTED`; helper сам Core не запускает. S4 задаёт fail-closed ordering/dependency Core от restore. Не менять clock, не переподписывать автоматически, не проходить Base/ACTIVE повторно; существующие БД, receipt и Session сохраняются.

## Locks, повторные вызовы и число файлов

CLI сериализован неблокирующим `flock` `/var/lib/genezis-platform/config/ft-context.lock`; concurrent вызов получает закрытый отказ. `replace_context` дополнительно использует source-parent `.replace-context.lock`. Locks не требуют постоянного процесса. Protected parent и regular file проверяются, symlinks/чужой owner/неверные permissions отвергаются.

В `config/ft-context-state` постоянно не более двух `context-{0,1}.json`, одного `registry.json` и `.replace-context.lock`. Context чередует два слота; source сохраняется атомарной заменой inode, а не редактированием уже mounted bytes. Имена не зависят от времени и не множатся каждые 120 секунд. Registry сохраняется для restore, пока target bind mount сам по себе не переживает reboot. Временный каталог проверки подписи удаляется; для атомарной записи допускается один transient `.new` на записываемый target. Оставшийся после сбоя `.new`/посторонний файл закрывает следующий вызов до ручного разбора, новые случайные persistent каталоги не создаются. Native mount заменяется после точного unmount, без накопления mount stack.

Повторные context refresh и restore не изменяют signed inventory. Ожидаемый registry digest берётся из текущих проверенных bytes, а не из старого installation context; после signed renewal следующий refresh и reboot используют сохранённый актуальный registry. Нормальная последовательность повторяется с теми же ограниченными filenames. Старые `config/ft-refresh-*` от исторической ручной процедуры не удаляются автоматически: оператор может убрать их только после проверки отсутствия bind references во всех relevant namespaces. Это статическая проверка логики; фактический >300s сценарий принадлежит ROOT/S3.

## После expiry auth/key: сохранённый stopped renewal

Автоматический context refresh/restore откажет; он не продлевает подписанные полномочия. Оператор отдельно получает offline новый signed ReleaseAuthorization и registry для **того же** выпуска и прежних независимо закреплённых key/scopes/version, каждый максимум 30 суток и не длиннее первоначального подписанного окна. Ключ, deployment, manifest/components и другие immutable поля не меняются. Отозванный/заменённый ключ не восстанавливается; это отдельная процедура, не исключение single-owner первой установки.

В защищённом root-owned renewal-каталоге ровно четыре обычных файла 0600: `release-authorization.json`, `release-trust.json`, `SHA256SUMS` ровно для двух JSON и raw Ed25519 `SIGNATURE` точных bytes SHA256SUMS тем же отдельно закреплённым package key. Приватный ключ остаётся offline. Сохранить приватную операторскую копию прежних inputs/mountpoints. После отдельного разрешения вручную остановить только `genezis-ft.service` и вызвать:

`ft_restart.sh --refresh-stopped /ЗАЩИЩЁННЫЙ_RENEWAL /etc/genezis/ft-release-public.pem`

Проверяются original inventory, renewal inventory, фактическая подпись auth и все immutable pins; служба только inactive/failed с MainPID=0. Меняются только рабочий auth и защищённые registry/context, read-only mounts восстанавливаются, native artifact verify обязателен. Успех `FT_REFRESH_VERIFIED_SERVICE_REMAINS_STOPPED`; запуск отдельно, без повторной activation. Эта команда сохраняет прежний ручной путь; непрерывный context-режим требует обе явные переменные окружения.

## Отказ

До mount changes — `FT_REFRESH_REJECTED_UNCHANGED` (возможны только служебные lock/staging files). Ошибка/конкуренция внешнего CLI lock — `FT_CONTEXT_REJECTED_OR_BUSY`. После начала context refresh/restore — `FT_CONTEXT_REFRESH_FAILED_MANUAL_SERVICE_STOP_REQUIRED`; после stopped renewal — `FT_REFRESH_FAILED_KEEP_STOPPED`. Не автоматизировать откат к истёкшему/отозванному доверию. При ошибке работающей службы оператор останавливает только её и восстанавливает точные защищённые inputs/read-only mounts. Restore/ordering должен не допустить запуск Core при неуспехе. Краткий fail-closed интервал при замене mount допустим; нельзя обходить native readiness, выполнять recursive/lazy unmount или менять чужие службы.

Поставка S2 — ровно этот документ, shell-wrapper и Python-модуль. Проверки: shell syntax, Python AST/compile и diff whitespace. Реальных подписей, системных команд из helper, сценария, CI, deployment или VDS-действий не выполнялось.

## Статическая сверка с S4 `26ae6760`

Context и restore units выполняются от root, `PrivateMounts=no`, без filesystem sandbox/CAP bounding, мешающих host mounts; `NoNewPrivileges=yes` не снимает уже имеющиеся root capabilities. Restore упорядочен перед Core через `Requires`/`After`; его MainPID=0/activating допустим для helper. Core с `ProtectSystem=strict` получает root-owned 0600 inputs через `CAP_DAC_READ_SEARCH`; helper не полагается на совпадение namespace. Обе helper-службы задают два env gate и fixed PUBLIC. Timer — 120 секунд, его вызов и restore разделяют `config/ft-context.lock`; S4 не создаёт конкурирующий lock другого имени. Проверка capabilities остаётся статической: выполнение на VDS не проводилось.

После reboot существующие root-owned target files остаются; restore допускает отсутствие mountpoints, создаёт отдельные bind mounts и переводит в ro. Сохранённый подписанный registry проверяется вместе с underlying target и pins, context создаётся заново; БД/receipt не меняются. В signed tree нельзя создавать Python cache: wrapper вызывает `python3 -I -B`. S3 при импорте `FT_CONTEXT_MODULE` также должен передавать Python `-B` (при `-I` переменная PYTHONDONTWRITEBYTECODE не заменяет этот флаг). Не игнорировать неожиданные `.pyc` в inventory и не очищать signed tree автоматически: несовпадение закрывает проверку.

Два обнаруженных остатка требуют изменения их владельцами, S2 их не редактирует: в S4 `26ae6760` install verification передаёт абсолютный `--manifest`, несовместимый с `apps/core/src/main.rs::parse_verify`; нужен литерал `release.json`. В S1 `7ad55e82` packaging добавляет `ft_context.py` только при continuous, но shell-wrapper использует модуль также для сохранённого `--refresh-stopped`; Python-модуль должен поставляться и для этого пути. Поэтому сверка не является заявлением о готовности установки до исправления этих двух точных callsite/package условий.

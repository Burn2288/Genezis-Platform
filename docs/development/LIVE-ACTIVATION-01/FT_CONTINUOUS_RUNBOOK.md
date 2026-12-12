# FUNCTIONAL_TEST continuous operation v1

[Директива](../../auditor/OWNER_DIRECTIVES/FT_CONTINUOUS_OPERATION_v1.md), точная база `92f4686b`. Только явно выбранный operator-v1, не обычный pilot/production и не промышленная готовность. Подписи создаются **вне VDS**. Действительные ReleaseAuthorization и registry ограничены 30 сутками каждый, context остаётся максимум 300 секунд. Автоматика обновляет только context каждые 120 секунд в пределах проверенных неизменных подписанных полномочий. Она не генерирует подписи, не изменяет часы, Genesis, ACTIVE, Base, owner или роли.

## Комплект и первоначальная установка

ROOT/S1 предоставляют новый подписанный kit с принятыми сохранёнными Core/helper/CLI из `49008195735`, раздельным provenance и контрольными суммами; helper/CLI source `2463de698165e48017431c24db96fafc2ea12eb8`, tree `fe813f809633a7a7edcfc1ef7d924572efa05b4c`, источник упаковки учитывать отдельно. Web и canonical SQL — по принятой поставке; ничего заново не собирать в этом S4 проходе. Не заменять файлы внутри старого signed kit. Проверить независимый внешний public key и фактические сроки каждого подписанного входа.

Только для нового continuous комплекта на стороне подписи и при установке явно задать:

```sh
export GENEZIS_FT_PROFILE=operator-v1
export GENEZIS_FT_CONTINUOUS=1
```

Без continuous выбора сохраняется прежний default; нельзя получить 30-дневное окно одной серверной переменной при отсутствии соответствующих подписанных документов. Initial single-owner mode, если нужен, действует только в подготовке/helper по [его runbook](FT_SINGLE_OWNER_RUNBOOK.md); не записывать его в Core ft.env. Реальные подписанные initial inputs, OP/recovery и совпадение runtime файлов до активации сохраняются.

В подписанном inventory обязательны `deploy/vds/ft_restart.sh`, `deploy/vds/ft_context.py`, `deploy/vds/genezis-ft.service`, `deploy/vds/genezis-ft-restore.service`, `deploy/vds/genezis-ft-context.service`, `deploy/vds/genezis-ft-context.timer`. **S1 должен включить дополнительный restore unit в kit** вместе с модулем и timer/service. Installer проверяет полный inventory; неприсутствующий или изменённый файл закрывает установку. S4 не редактирует packager или S2 scripts.

Installer принимает внешний независимо сверенный public key как прежде и после проверки KIT signature закрепляет точные PEM bytes в `/etc/genezis/ft-release-public.pem`, root0600, защищённые root-owned ancestors. При существующем pin разрешает только те же bytes/владельца/права, не подменяет ключ. Приватный ключ подписи не копируется. Выпуск и unit paths должны соответствовать проверенному `current` и signed kit; S2 повторно проверяет их при каждой операции.

Installer копирует четыре подписанных systemd units root0644 и **не** выполняет daemon-reload/enable/start. При явном continuous выборе exclusively создаёт `/etc/genezis/ft-continuous.enabled` root0600 с release ID: это только локальный выбор автоматики, не источник полномочий. Restore/timer/context units имеют `ConditionPathExists` этого маркера. Без него дополнительные units пропускаются, прежний default не запускает обновления. Не создавать маркер вручную как способ обойти проверку пакета. При существующей установке/units/marker и partial failure остановиться для проверки, не затирать файлы и не запускать installer повторно.

Base и первая ACTIVE выполняются только один раз утверждённым helper-порядком. До этого Core не запускать. Не переносить synthetic fixtures, готовые authority/ACTIVE rows или CI signing keys.

## Как устроен systemd порядок

| Unit | Поведение |
|---|---|
| `genezis-ft-restore.service` | Root oneshot, до Core вызывает `ft_restart.sh --restore /etc/genezis/ft-release-public.pem`; восстанавливает mounts/context, не установку. Не остаётся active после завершения, поэтому следующий start Core снова запрашивает проверку. |
| `genezis-ft.service` | `Requires`/`After` restore; остальная изоляция Core сохранена. `Wants` context timer. Core не получает приватные signing keys или initial mode. |
| `genezis-ft-context.timer` | Через 120 секунд после запуска timer и затем каждые 120 секунд; accuracy 1 секунда, без random delay/catch-up. `PartOf` Core: остановка Core останавливает timer. |
| `genezis-ft-context.service` | Root oneshot, только при уже active Core (`Requisite`/`After`), вызывает `ft_restart.sh --refresh-context` с тем же фиксированным PUBLIC. Не запускает и не перезапускает Core/другие службы. |

Root units работают в **host mount namespace** (`PrivateMounts=no`, без `ProtectSystem`, `ProtectHome`, `PrivateTmp`, `RootDirectory` и других создающих mount namespace sandbox-настроек). Нельзя просто перенести restore в sandboxed Core `ExecStartPre`: mounts тогда могут не дойти до нужного namespace. S2 выполняет только проверенные переходы к namespace работающего Core и координирует записи через flock. Root units не получают DB/bot environment file, имеют UMask0077, NoNewPrivileges, CPUQuota25%, MemoryMax256M, TasksMax32, без автоматического restart loop; timeout restore120s/context60s. Допустимы только фиксированные безопасные диагностические коды S2, не private trace.

## Первый старт, перезагрузка и контроль

После отдельного разрешения на установку и завершённой начальной ACTIVE/OP/recovery оператор проверяет часы/NTP, права, подписи/сроки, независимый PUBLIC и совпадение signed units. Только затем выполняет будущие действия (в этом проходе не выполнялись):

```sh
systemctl daemon-reload
systemctl enable genezis-ft.service
systemctl start genezis-ft.service
systemctl status genezis-ft.service genezis-ft-context.timer --no-pager
systemctl list-timers genezis-ft-context.timer --no-pager
```

Restore должен успешно закончиться **до** запуска Core; при его отказе не обходить зависимость. Timer запускается через зависимость Core, отдельно включать независимый timer до первичной активации не требуется. После перезагрузки enabled Core снова вызывает root restore и только после проверки запускается с той же Base/квитанцией. Не выполнять ft_install/ft_base/initial activation/Genesis для reboot. Если mounts исчезли или namespace не соответствует проверенному Core, S2 обязан восстановить только свои проверенные mounts либо отказать.

Проверить локальные live/ready, фактические HTML/assets/runtime, тот же receipt/ACTIVE и рабочую сессию; внешний маршрут открывается только по прежним отдельным условиям. Единственный изолированный сценарий ROOT должен реально ждать более 300 секунд и подтвердить обновлённое ограниченное окно, готовность, запрос/ту же сессию, restart без initial activation, bounded backing files и отказ подменённой подписи. Этот документ не является результатом такого сценария.

При expiry, отзыве, неверной подписи, изменении manifest/компонента или ошибке S2 обновление должно отказать. Timer не является источником authority: readiness/операции Core затем закрываются по действительным gates. Проверить отказ, не менять часы/TTL и не переподписывать на VDS. Для нового периода заранее получить внешнее подписанное разрешение/registry для **того же установленного выпуска**, сверить независимую подпись и неизменность компонентов, применить только поддерживаемую S2 процедуру [FT_RESTART.md](FT_RESTART.md) (`--refresh-stopped` сохранён) в предусмотренном состоянии. Не смешивать renewal с новой установкой или повторной активацией.

Отключение/откат — только GENEZIS Core/timer и его отдельный маршрут, с сохранением БД/секретов/receipt. Xray/VPN, nginx-certbot, ai-shop, tunnel reserve и другие службы не трогать. Не удалять verifier mounts или фиксированный pin для обхода отказа. `production_ready=false`, `achieved_level=NONE`; VDS/GUI/внешний HTTPS в этом проходе не проверялись.

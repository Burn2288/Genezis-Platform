# FUNCTIONAL_TEST continuous operation v1

[Директива](../../auditor/OWNER_DIRECTIVES/FT_CONTINUOUS_OPERATION_v1.md), база обновления provenance `e70b756b`. Только явно выбранный operator-v1, не обычный pilot/production и не промышленная готовность. Подписи создаются **вне VDS**. Действительные ReleaseAuthorization и registry ограничены 30 сутками каждый, context остаётся максимум 300 секунд. Автоматика обновляет только context каждые 120 секунд в пределах проверенных неизменных подписанных полномочий. Она не генерирует подписи, не изменяет часы, Genesis, ACTIVE, Base, owner или роли.

## Комплект и первоначальная установка

Для FT-CONTEXT-REFRESH-FINAL-CONFIRMATION использовать закреплённые компоненты; ничего не пересобирать по этому S4 follow-up:

| Компонент | Истинный build source/tree | Артефакт и проверка |
|---|---|---|
| Continuous Core | `9b1d4dc224087c324c4377fca06f1ec039e1d688` / `6c4c07663e9d38dde5d90efd2c58c7cb80c22523` | run `49017230113`, artifact `16635925201`, SHA256 `1a6a1927908d200dacf58c1498e3a44c0ed7feaa49f8a1788fe2be87955041e1` |
| Helper Base/activation | `5a1d398cd74e0309a7ea8aa1e112d6917af4909b` / `aae9c7a4ad52b09aebb9416cddad912f85f924ee` | Сохранён в том же artifact `16635925201`; исходная сборка run `49013375182`, SHA256 `999166396840cd069848018b2d84dc1873a5381893801949d146831d1e7a7219` |
| Offline CLI | `2463de698165e48017431c24db96fafc2ea12eb8` / `fe813f809633a7a7edcfc1ef7d924572efa05b4c` | Сохранён в том же artifact `16635925201`; исходная сборка run `49008195735`; SHA256 сверить с независимым provenance CLI |
| Web | сохранённый source `6f46b42c2f999e360b8327efe90f902ee7df8d6e` | artifact `16635840389`, run `49017230113`, сверить per-file inventory/hash |

Тот факт, что Core/helper/CLI переданы одним артефактом, не делает их build source одинаковым. В provenance kit раздельно фиксируются фактический build origin и доставка сохранённых helper/CLI. `source_commit`/`source_tree` в inputs.json, release manifest и `kit_source`/`kit_tree` остаются **текущими исходниками самого kit**; не подставлять туда Core source `9b1d4dc2` для маскировки происхождения scripts. Интерфейс inputs.json не меняется: передать `core_sha256` указанного Core, `base_helper_sha256` указанного helper, `initial_trust_cli_sha256` из независимого provenance CLI и прежние пути/поля. Packager сверяет ELF hashes, подписывает inventory и выпускает новую authorization; прежний kit не использовать и ELF под старой подписью не заменять.

SQL сохраняются из `48617983071`. Сохранить проверку compiler-artifact, что Core содержит `ft-continuous` и `ft-provisioning`; комплект CI остаётся только изолированным. Проверка подписей, inventory и запуск общего context-модуля **из нового kit** выполняются ROOT в разрешённой единственной проверке, не этим S4 follow-up. Новый runtime PASS здесь не заявлен. [Порядок подготовки ключей в Windows](FT_WINDOWS_KEYS.md).

Только для нового continuous комплекта на стороне подписи и при установке явно задать:

```sh
export GENEZIS_FT_PROFILE=operator-v1
export GENEZIS_FT_CONTINUOUS=1
```

Continuous authorization обязана иметь `authorization_id=ft-operator-continuous-v1`; installer допускает этот ID только при явном continuous выборе и запрещает его без него. В continuous режиме иной ID также отклоняется. Без continuous выбора сохраняется прежний default; нельзя получить 30-дневное окно одной серверной переменной при отсутствии соответствующих подписанных документов. Initial single-owner mode, если нужен, действует только в подготовке/helper по [его runbook](FT_SINGLE_OWNER_RUNBOOK.md); не записывать его в Core ft.env. Реальные подписанные initial inputs, OP/recovery и совпадение runtime файлов до активации сохраняются.

В подписанном inventory обязательны `deploy/vds/ft_restart.sh`, `deploy/vds/ft_context.py`, `deploy/vds/genezis-ft.service`, `deploy/vds/genezis-ft-restore.service`, `deploy/vds/genezis-ft-context.service`, `deploy/vds/genezis-ft-context.timer`. Installer проверяет полный inventory; неприсутствующий или изменённый файл закрывает установку. Каталоги `KIT/deploy/vds` должны быть доступны root для обхода, shell scripts — исполнимы, `ft_context.py` — читаем. Installer проверяет это до копирования.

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

Фактический порядок после отдельного разрешения владельца:

1. Сверить новый Core и сохранённые helper, CLI и web по независимому provenance; подготовить свежий подписанный kit вне VDS с continuous ID и сроками до 30 суток. Проверить полный inventory, исполнимые shell и читаемый `ft_context.py`.
2. Подготовить на отдельном узле реальные config/digests, pins/permit, OP/recovery, owner/allowlist, TLS и отдельную verify-full БД. До публичного маршрута подтвердить адрес/DNS/сертификат и безопасный SNI/выделенный IPv4 по deployment runbook; соседние службы не менять.
3. Защищённо разместить kit и приватные inputs, выполнить installer с явными profile/continuous переменными и независимым public key. Require `FT_FILES_INSTALLED_NOT_STARTED`; проверить PUBLIC root0600, выбранный marker и signed units. Installer ничего не запускает.
4. На **новой** Base один раз выполнить initialize, затем подписанную initial activation по действующему single-owner/dual порядку. Сверить receipt/ACTIVE, OP/recovery и конечный config. Убрать runtime-доступ к maintenance credential; initial mode не передавать Core.
5. Проверить часы/NTP, действительные подписи/сроки и независимый PUBLIC. Запустить только GENEZIS; restore должен восстановить mounts до Core, timer — обновлять context каждые 120 секунд. На последующих стартах/reboot пункты initialize/activation **не повторяются**.
6. Проверить локальные live/ready, HTML/все assets/runtime и работу timer; затем разрешённый внешний HTTPS, hostname/цепочку сертификата, отсутствие public DB/synthetic endpoints и состояние соседних служб. Только после этого задать URL Mini App в `@GenezisPlatformBot` и открыть реальный Telegram GUI владельцем, подтвердить owner session/основное действие/отказ постороннему и отзыв.

## Изоляция контекста на Linux с shared mounts

Для operator-v1 на хосте с shared propagation до первого старта Core подключить отдельный [unit изоляции](../../../deploy/vds/genezis-ft-isolation.service) из проверенной поставки. Он относится к конфигурации хоста и не меняет подписанное дерево. При замене bind mount ядро может передать новый файл в пространство Core до remount,ro. Байты совпадут, а режим останется rw. Приватный родитель позволяет штатному обновителю заменить файл отдельно в каждом пространстве и проверить ro в обоих.

После установки, пока Core и его таймер остановлены, проверить, что каталог выделен исключительно под context.json и нет чужих вложенных монтирований. Команды выполняются от root из проверенного checkout, один раз для нового узла. Если есть конфликт, остановиться. При перезагрузке зависимость сработает сама.

~~~sh
set -eu
d=/etc/genezis/release-verifier
u=genezis-ft-isolation.service
test "$(systemctl show genezis-ft.service -p ActiveState --value)" = inactive
test "$(systemctl show genezis-ft-context.timer -p ActiveState --value)" = inactive
test ! -e "/etc/systemd/system/$u"
test ! -L "/etc/systemd/system/$u"
test ! -L "$d"
test "$(stat -c %u:%a "$d")" = 0:755
test -f "$d/context.json"
test ! -L "$d/context.json"
install -m644 "deploy/vds/$u" "/etc/systemd/system/$u"
systemctl daemon-reload
systemctl enable "$u"
if mountpoint -q "$d/context.json"; then umount "$d/context.json"; fi
systemctl start "$u"
findmnt -rn -M "$d" -o PROPAGATION | grep -x private
~~~

Запускать Core только через штатный restore, который закрепляет исходные файлы заново. Не добавлять drop-in к genezis-ft.service. При ошибке оставить Core остановленным. После запуска сверить PID, inode и флаг ro через findmnt на хосте и в mount namespace именно этого Core. Дождаться двух автоматических обновлений и проверить readiness после первого 300-секундного окна. Не повторять первичную активацию.

## Запуск после подготовки узла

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

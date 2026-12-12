# Initial trust operator-v1: FT-P01–03

[Директива v1](../../auditor/OWNER_DIRECTIVES/FT_INITIAL_TRUST_CLOSURE_v1.md), база `cb491cad146467c2cab2fb7947eebe99d03ca31f`. Только отдельная Linux feature `ft-provisioning`, `GENEZIS_FT_PROFILE=operator-v1`, pilot, новый deployment и отдельная Base. ROOT собирает `ft-initial-trust` как отдельный offline artifact и обновлённый `ft_base` helper; этот документ не запускает их. Main, VDS, DNS, старые результаты и обычный lifecycle не меняются. Реальное размещение требует отдельного решения владельца.

## Подготовка независимых входов

Сначала выполнить условия [операторского runbook](FT_PROVISIONING_RUNBOOK.md) по TLS, сети, отдельной БД и физическим путям. Для исправленного после сценария `48996686007` комплекта использовать точную смешанную поставку:

| Компонент | Фактический источник | Проверка |
|---|---|---|
| Core | source `17b3397a72093e8a2a436031cc706f02106f0745`, tree `3aa7db63d2b6b9ba9d76d3f3340e0555ef08e023`, run `48996686007` | SHA256 `d0b653a22adabd85e186987a421ded0e1749c24f74528933836ee81647a00d53` |
| Offline CLI | тот же source/tree/run, что Core | SHA256 `30e590f4a373153fefd44133961512e876e6b800a59b27c7e9a1c1a90ce0ff8a` |
| Исправленный Base/activation helper | source `3f0d1e17926098f83dd68d8979483fd178c68df3`, tree `0e97856b6ab3f7d661aee4071f244e834fa0886c` | SHA256 `f136e054747486283d8def02a3a184ebce86d569d6688266913549b3b40fdd7a`, [artifact `16626458870`, run `48997681701`](https://github.com/Burn2288/Genezis-Platform/actions/runs/48997681701/artifacts/16626458870) |
| Сохранённый web | source `6f46b42c2f999e360b8327efe90f902ee7df8d6e`, artifact `16623785288` | Per-file `web_sha256` принятого отчёта |

В `inputs.json` передать `source_commit=3f0d1e17926098f83dd68d8979483fd178c68df3`, `source_tree=0e97856b6ab3f7d661aee4071f244e834fa0886c` для исправленного helper/составного release. `repo` должен содержать соответствующие Cargo/frontend lock и SQL; реализацию исправленного packager взять из текущей проверенной поставки. Packager ограничен этой композицией: проверяет все три SHA256 Core/CLI/helper и точные source/tree helper, пишет отдельное происхождение каждого бинарника. Источник Core/CLI не заменяется source helper, web не приписывается новым Rust-исходникам.

Собрать **новый** комплект с новым release ID, действительными операторскими подписями, свежими authorization и permit для фактического final config/release. Старый kit сценария `48996686007` содержит прежний helper и не используется; не заменять в нём ELF, сохраняя старые inventory/signature/authorization. Для `base_helper` обязательно взять исправленный бинарник ROOT, а не старый из kit, и сверить его SHA отдельно: source-поля сами по себе не доказывают происхождение ELF. Core из предыдущих до `17b3397a` поставок не подходит. Этот follow-up не подтверждает новый runtime PASS; изолированные test keys/OP/config rows не переносить.

Подписант выпуска, Requester и Authorizer имеют независимые реальные Ed25519 ключи; Requester и Authorizer — разные ответственные люди с разными opaque IDs. Отдельный cold ключ остаётся в независимом custody; сюда передаётся только публичная часть. Ни одна команда не генерирует приватный ключ, Telegram owner не становится OP principal по этому признаку. Закрытые seed-файлы подписантов не передавать в комплект, trust directory или на VDS.

Оператор независимо фиксирует `pins.json` с ровно шестью строковыми полями:

```json
{
  "issuer": "STANDARD_BASE64_RAW_ED25519_PUBLIC_32_BYTES",
  "requester": "STANDARD_BASE64_RAW_ED25519_PUBLIC_32_BYTES",
  "authorizer": "STANDARD_BASE64_RAW_ED25519_PUBLIC_32_BYTES",
  "cold": "STANDARD_BASE64_RAW_ED25519_PUBLIC_32_BYTES",
  "requester_id": "requester-operator",
  "authorizer_id": "authorizer-operator"
}
```

Все четыре публичных ключа различны. Pins поступают из независимого доверенного канала, не из самоподписанного загруженного комплекта. Директория `TRUST_INPUT` заранее создана root-owned 0700, файлы 0600, абсолютные пути без symlink и writable ancestors; не использовать `/tmp`. Финальный config также root-owned 0600, config_version=1, pilot, точные deployment/публичный origin/RP/закрытый OP/физические release-пути и policy digests. После подписания не менять ни config, ни pins. Публичный origin остаётся единственным из текущего runbook; дополнительных публичных OP DNS записей не создавать.

`CLI` — абсолютный путь к offline artifact с независимо сверенным SHA256. `CONFIG`, `AUTHORIZATION`, `TRUST_INPUT`, `ISSUER_SEED_FILE`, `REQUESTER_SEED_FILE`, `AUTHORIZER_SEED_FILE` — только пути. Приватный ключ для этой CLI представлен STANDARD base64 ровно 32 байт Ed25519 seed в root-owned файле 0600, вне `TRUST_INPUT`. Это не PKCS8 PEM: ключ подписи release-комплекта для `ft_package.sh` остаётся отдельным PEM-входом. Никаких seed/DSN/токенов в argv, stdout или Git. Импорт/экспорт настоящего ключа выполняет его ответственный хранитель в своём закрытом контуре.

## Permit и раздельные подписи

Сверить реальную подписанную release authorization и независимый release trust до выдачи permit. Сначала выбрать IDs и финальные пути, подготовить config и собрать свежий release-комплект на реальном ключе по следующему разделу. Authorization задаёт тот же release/deployment; `DATABASE` — имя единственной отдельной базы, не DSN. Issuer выпускает случайный permit challenge и его подпись, срок 15 минут по реальным системным часам:

```sh
export GENEZIS_FT_PROFILE=operator-v1
"$CLI" issue --dir "$TRUST_INPUT" --config "$CONFIG" \
  --authorization "$AUTHORIZATION" --database "$DATABASE" --key-file "$ISSUER_SEED_FILE"
```

Requester и Authorizer по отдельности сверяют config, pins, release/deployment/database/challenge и срок permit. Каждый в своём защищённом контуре подписывает одну роль; чужой приватный ключ ему не нужен. Переносить только публичные подписанные файлы, не seed. Файлы challenge/pins/config должны совпадать во всех трёх контурах.

```sh
# Выполняет только ответственный Requester со своим ключом
"$CLI" sign --dir "$TRUST_INPUT" --config "$CONFIG" \
  --role requester --key-file "$REQUESTER_SEED_FILE"
# Отдельно выполняет ответственный Authorizer со своим ключом
"$CLI" sign --dir "$TRUST_INPUT" --config "$CONFIG" \
  --role authorizer --key-file "$AUTHORIZER_SEED_FILE"
```

Команды используют штатный `SignedInstallationPermit` и общий S1 `signing_bytes`: подпись включает role, audience, challenge, permit, все pins и canonical config digest. Нельзя заменять это подписью произвольного JSON. Выходы `permit.json`, `issuer.sig`, `requester.sig`, `authorizer.sig` создаются exclusively, без перезаписи. При expiry/частичном сбое проверить состояние и подготовить новый challenge в новой директории; не стирать потребление или ACTIVE в базе.

## Genuine OP/recovery до installer

```sh
"$CLI" prepare --dir "$TRUST_INPUT" --config "$CONFIG"
"$CLI" verify --dir "$TRUST_INPUT" --config "$CONFIG"
```

S1 `prepare` импортирует подписанную начальную OP trust, S5 `prepare` сохраняет новый genesis recovery и отдельную cold public trust штатными writers. Они не создают Telegram owner, OP session, фиктивные approvals или READY. `prepare` вызывается только на новой установке; существующие выходы не заменяются, partial failure не является разрешением на reset. `verify` перечитывает независимые pins/подписи, OP store и recovery genesis. Все ответы CLI — фиксированные статусы/ошибки, без private trace.

В PRIVATE каталоге installer сохранить эти восемь файлов в `initial-trust/`: `permit.json`, `pins.json`, `issuer.sig`, `requester.sig`, `authorizer.sig`, `op-authority.json`, `recovery.json`, `recovery-trust.json`. Директория root0700, файлы root0600. Три верхнеуровневых обязательных файла PRIVATE `{op-authority.json,recovery.json,recovery-trust.json}` должны быть побайтно теми же выходами `initial-trust/`, а не пустыми или заново созданными файлами. Остальные настоящий bot/session/DB/TLS/owner/allowlist inputs — по основному runbook. OP state содержит внутренний server MAC key и также является приватным входом: весь initial-trust остаётся закрытым, не попадает в публичные артефакты или Git. Никогда не копировать служебную staging-директорию recovery или приватные seed.

## Комплект, установка, Base, ACTIVE

`ft_package.sh` получает дополнительное обязательное поле `initial_trust_cli` — абсолютный путь к проверенному compiled offline CLI. Сохраняет его в `operator/genezis-ft-initial-trust` и SHA256, независимо от `base_helper`. Подготовить пакет до permit issuance, чтобы получить точную authorization, затем завершить подписи и genuine PRIVATE inputs. Подписанный KIT не содержит PRIVATE, pins или seed; initial trust переносится отдельно защищённым каналом. Реестр release и authorization ограничены одним часом; не тратить этот срок на инфраструктурные работы.

Installer проверяет detached KIT signature через независимый public key, затем offline CLI `verify`, совпадение трёх genuine PRIVATE outputs и deployment/config paths **до записи установки**. Он сохраняет только восемь trust-файлов в `/var/lib/genezis-platform/operator/initial-trust/` root0700/0600, OP/recovery runtime-копии — в `config/` UID10001/0600. Проверяет их совпадение повторно; службу не запускает. Подмена OP/recovery после prepare не допускается.

Сначала выполнить прежний вызов packaged `ft_base.sh` с `--action initialize` (это также default для совместимости), root-owned config/auth/CA из `operator/`, действительными readonly verifier mounts и maintenance DB SecretRef. Require `FT_BASE_INITIALIZED=true`: отдельная чистая Base, schema3/APPLIED/INSTALLED. Затем тот же helper/driver, без повторной инициализации:

```sh
export GENEZIS_FT_PROFILE=operator-v1
export GENEZIS_FT_BASE_DRIVER="$ROOT_RELEASE/scripts/release/ft_base.py"
sh "$ROOT_RELEASE/deploy/vds/ft_base.sh" \
  --helper "$ROOT_RELEASE/operator/genezis-ft-base" --helper-sha256 "$BASE_SHA256" \
  --config /var/lib/genezis-platform/operator/ft.pilot.json \
  --authorization /var/lib/genezis-platform/operator/release-authorization.json \
  --release-trust /etc/genezis/release-trust/registry.json \
  --db-ref "$DB_REF" --host "$PGHOST" --port "$PGPORT" --database "$PGDATABASE" \
  --ca /var/lib/genezis-platform/operator/pg-ca.crt \
  --action activate --initial-trust /var/lib/genezis-platform/operator/initial-trust \
  --runtime-dir /var/lib/genezis-platform/config
```

Driver по-прежнему запускает только `operator_initialize --exact --ignored --nocapture`; выбор action через закрытую env. Перед вызовом S2 helper проверяет, что service config и три установленных OP/recovery-файла совпадают с доверенными. S2 `ft_active::activate` повторно проверяет permit/подписи/OP/recovery, release, фактическую canonical migration history, deployment/database/config и в одной транзакции записывает consumption/receipt, revision1/ACTIVE pointer/audit. Успех — `FT_INITIAL_ACTIVE=true`; повтор — `FT_ALREADY_ACTIVE`, не новый permit reset. При неопределённом commit остановиться для проверки результата, без automatic retry.

До consumption отзыв производится удалением/отзывом независимо доверенных pins в **фактической проверяемой установленной директории**, а не только в исходном PRIVATE: это закрывает verify/activation. Не восстанавливать pins из старой копии автоматически. После consumption сохраняются штатные revocation/identity/role epochs; начальные signatures не являются бессрочной OP session. Cold private key не поступает на сервер.

Только после ACTIVE, действительных recovery/OP, правильных digest/bindings и текущих доверенных входов возможен отдельно разрешённый запуск Core и локальные проверки. Удалить runtime-доступ к maintenance credential. Срок context ≤300 секунд не увеличен; использовать действующую процедуру refresh в пределах свежей authorization. Ротация часового release trust и восстановление readonly mounts после reboot остаются отдельными операторскими предпосылками, данный P01–03 проход их не отменяет. Внешний HTTPS/Telegram GUI — по основному runbook после разрешения. Ни offline CLI, ни helper не открывают публичный initial-trust endpoint.

В этом S4 проходе выполнены только статические проверки; compile/type-check и единственный связный сценарий выполняет ROOT после интеграции S1/S2/S5. `production_ready=false`, `achieved_level=NONE`, live GUI не заявлен.

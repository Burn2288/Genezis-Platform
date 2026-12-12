# FT single-owner initial activation v1

[Обязательная директива](../../auditor/OWNER_DIRECTIVES/FT_SINGLE_OWNER_ACTIVATION_v1.md), исходная точка `929b2b2b122e99d178f39f812e12fff684dabcc3`. Только новая изолированная FUNCTIONAL_TEST pilot установка. Это прямое криптографическое разрешение единственного владельца на первую установку, **не независимое согласование**. Исключение не действует для OP после установки, делегирования, восстановления или смены владельца. Старый [двусторонний порядок](FT_INITIAL_TRUST_RUNBOOK.md) сохраняется при отсутствии переменной режима; его requester/authorizer требования не ослаблены. Сроки, cold/release trust, Telegram identity/allowlist, canonical Base, транзакция, receipt и запрет повтора сохраняются.

## Артефакты и три назначения ключей

Core сохраняется из source `17b3397a72093e8a2a436031cc706f02106f0745`, tree `3aa7db63d2b6b9ba9d76d3f3340e0555ef08e023`, run `48996686007`, SHA256 `d0b653a22adabd85e186987a421ded0e1749c24f74528933836ee81647a00d53`. Web — source `6f46b42c2f999e360b8327efe90f902ee7df8d6e`, artifact `16623785288`, per-file `web_sha256` принятого отчёта. Старый web из 48617983071 не подходит; этот архив только для миграций.

ROOT собирает новые helper Base/activation и offline CLI из интегрированного source/tree с single-owner API S1/S5. В inputs.json передать `source_commit`, `source_tree` **этих новых helper/CLI**, пути `base_helper`, `initial_trust_cli` и обязательные `base_helper_sha256`, `initial_trust_cli_sha256` из независимо проверенного внешнего provenance ROOT. Packager проверяет фактические ELF bytes по обоим SHA; прежние фиксированные хеши dual-helper/CLI не применяются к новым бинарникам. Не подставлять хеш непосредственно скачанного неизвестного бинарника вместо доверенного ожидаемого значения. Core hash остаётся фиксированным, отдельное происхождение Core/helper/CLI/web сохраняется. Нужен новый kit/release и действительные подписи/authorization; не заменять ELF внутри прежнего signed kit. Основной runbook размещения применяется к DNS/TLS/изолированной БД/конечным путям, но не заменяет этот новый порядок первоначального разрешения.

Три разные Ed25519 назначения: owner permit issuer, cold recovery, release signing. Сверить их public pins независимо, хранить приватные ключи раздельно; cold private key не передаётся приложению. Release PEM для packager и owner seed-файл для CLI — разные ключи. Ни Requester, ни Authorizer, ни фиктивные OP sessions/grants/roster не создаются. Installer сверяет, что внешний закреплённый release public key не совпадает с owner/cold pins; S1/S5 проверяют разделение owner/cold.

## Явный режим, pins и permit

До подготовки поставить обе переменные **только в операторском процессе**:

```sh
export GENEZIS_FT_PROFILE=operator-v1
export GENEZIS_FT_INITIAL_MODE=single-owner-v1
```

`TRUST_INPUT` — новая защищённая root-owned директория 0700 без symlink/writable ancestors. Pins из независимого доверенного канала, root0600, ровно три строковых поля:

```json
{
  "mode": "single-owner-v1",
  "issuer": "STANDARD_BASE64_RAW_ED25519_OWNER_PUBLIC_32_BYTES",
  "cold": "STANDARD_BASE64_RAW_ED25519_COLD_PUBLIC_32_BYTES"
}
```

Owner и cold различны. Не добавлять requester_id/authorizer_id или requester/authorizer public keys и не создавать их `.sig`. Переменная отсутствует — CLI требует прежние dual pins и независимые подписи; неизвестное/пустое значение или несовпадение pins закрывает доступ, без автоматического fallback. Никакого превращения одного человека в две фиктивные роли.

Сначала согласовать финальный config version1/deployment/database/release, sole public origin/RP и закрытый OP адрес по текущему deployment runbook, пересчитать digest/bindings штатным способом. Новый подписанный kit даст проверяемый release authorization. `CLI` — абсолютный путь к новому offline CLI с независимо закреплённым SHA; `CONFIG`/`AUTHORIZATION` — root0600 пути. Owner key file — STANDARD base64 raw32 Ed25519 seed, root0600 вне trust directory, не PEM; значения не передавать в argv/Git/журнал. Database argument — имя выделенной базы, не DSN. Владелец явно разрешает точные конечные inputs:

```sh
"$CLI" issue --dir "$TRUST_INPUT" --config "$CONFIG" \
  --authorization "$AUTHORIZATION" --database "$DATABASE" --key-file "$OWNER_SEED_FILE"
"$CLI" prepare --dir "$TRUST_INPUT" --config "$CONFIG"
"$CLI" verify --dir "$TRUST_INPUT" --config "$CONFIG"
```

Issue подписывает native InstallationPermit и `issuer.sig` через общий S1 payload с отдельной single-owner аудиторией, режимом, случайным challenge, deployment/release/database/config digest и сроком. Срок permit остаётся 15 минут по реальным OS UTC. `sign` в single-owner всегда отказывает (`FT_TRUST_SIGN_NOT_ALLOWED_SINGLE`); второй подписант не нужен и не имитируется. `prepare`/`verify` используют S1/S5; OP store прежнего формата с защищённой маркой `ft-initial-issuer` и пустым roster, без выдачи полномочий Telegram owner. Cold trust/genesis создаётся исключительно для новой установки, без reset и overwrite. При partial failure остановиться, проверить файлы; не очищать потребление или ACTIVE и не повторять genesis автоматически.

## Installer, Base и одноразовый ACTIVE

Перед installer действительные `op-authority.json`, `recovery.json`, `recovery-trust.json` уже должны существовать и побайтно совпадать с выходами prepare. PRIVATE/initial-trust содержит ровно выбранные шесть inputs: `permit.json`, `pins.json`, `issuer.sig`, `op-authority.json`, `recovery.json`, `recovery-trust.json`; директория root0700, файлы root0600. Остальные настоящие config/TLS/bot/session/DB/owner/allowlist inputs — по основному runbook. OP state с server MAC приватен; не публиковать его с CI/Git artifacts. Никаких owner/cold/release private keys в KIT/PRIVATE initial-trust.

Запускать installer с двумя переменными выше. Он проверяет KIT signature через независимый public key, новый offline CLI SHA, single pins/подпись и OP/recovery до записи установки. В очищенное окружение дочернего `verify` передаётся точный `GENEZIS_FT_INITIAL_MODE`. Сохраняет шесть inputs в state/operator/initial-trust; runtime OP/recovery копии UID10001/0600 сверяет с ними. Без single mode остаются прежние восемь dual inputs и обе независимые подписи. Installer не запускает Core и не создаёт owner/READY.

`GENEZIS_FT_INITIAL_MODE` **не записывать в ft.env или unit Core**: installer отвергает такое содержимое ft.env. Переменная нужна только подготовке и helper, сохранённый Core работает без неё. Profile operator-v1 в службе остаётся обязательным.

С теми же двумя переменными выполнить packaged `ft_base.sh` сначала по старому совместимому вызову `--action initialize` (default), затем `--action activate --initial-trust /var/lib/genezis-platform/operator/initial-trust --runtime-dir /var/lib/genezis-platform/config`. Остальные флаги (`--helper`, доверенный `--helper-sha256`, root operator `--config/--authorization/--ca`, readonly `--release-trust`, maintenance SecretRef и выделенные DB host/port/name) — как в initial-trust runbook. Driver передаст режим в очищенное окружение **только helper**; его exact ignored entry `operator_initialize` не меняется. Base не повторять. Helper сверяет фактические service inputs, S2 повторно проверяет signatures/trust/release/canonical schema3/INSTALLED и транзакционно фиксирует consumption/receipt/revision1/ACTIVE/audit. Повтор закрыт, неопределённый commit требует проверки, не retry.

Отзыв pins до consumption делать в фактически проверяемой установленной директории; удаление только исходной копии не отзывает установленную. После установки это исключение не является OP session или правом на последующие операции: действуют обычные независимые роли, revocation и recovery. Затем убрать runtime доступ к maintenance credential, перед стартом убрать mode из окружения Core и проверить обычные readiness/auth gates. Context ≤300 секунд, часовая release authorization, readonly mounts и отдельная процедура restart/renewal не ослаблены. HTTPS/Telegram GUI и VDS — только после отдельного разрешения владельца; в этом проходе не выполнялись.

S4 выполнил только статические проверки. ROOT интегрирует, компилирует новые helper/CLI и выполняет единственный разрешённый связный сценарий с сохранённым Core; новый PASS здесь не заявлен. `production_ready=false`, `achieved_level=NONE`.

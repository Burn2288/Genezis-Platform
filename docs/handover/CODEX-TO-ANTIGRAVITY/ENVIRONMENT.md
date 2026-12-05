# Фактическое окружение

Срез чтением метаданных/исходников и версий инструментов 2026-12-05. Сборки, тесты, PostgreSQL, Docker containers и demo не запускались. Не читались значения secret stores, cookies, ключей или токенов. Пути ниже — расположение, не секретные значения.

## Windows: где находится проект

Контейнер каталогов: `C:\Users\gorun\Desktop\Genezis_Platform`. Сам этот каталог **не Git repository**; `git status` из него ошибается. Основная актуальная рабочая копия — `C:\Users\gorun\Desktop\Genezis_Platform\.dev12-checkout`. Её имя историческое: она использовалась для DEV12 и затем последовательно DEV13–20.

| Worktree общего репозитория | HEAD до экспорта | Ветка |
|---|---|---|
| `.dev10-checkout` | `d50824b9…` | `dev/dev-10-identity-session` |
| `.dev11-checkout` | `24f4e7f8…` | `dev/dev-11-mfa-recovery` |
| `.dev12-checkout` | `7ed9f89ba58b6977d9866da4ae598e49fc7a2326` | `dev/dev-20-support-tickets` до переключения; теперь ветка экспорта |

`git rev-parse --git-common-dir` из актуального checkout указывает на `C:/Users/gorun/Desktop/Genezis_Platform/.dev10-checkout/.git`; его worktree metadata — `.../.git/worktrees/-dev12-checkout`. Не переносить только `.dev12-checkout` как независимый clone: его `.git` ссылается на общий repository. Для нового клиента на том же ПК открыть существующий checkout. Для другого ПК нужен обычный Git clone/fetch, а не копирование неполного linked worktree.

Наблюдён `refs/remotes/origin/main=77fd5630…`; локальная `refs/heads/main` при инвентаризации не обнаружена. Не создавать/переключать main ради bootstrap. Удалённый main проверен отдельно; рабочая ветка экспорта является потомком принятого DEV20.

Другие каталоги с `.git`-маркером, состояние/ветки которых в этом экспорте **не менялись и не переаттестовывались**:

```text
.d1-checkout               .d1-r1-checkout       .d2-checkout
.dev01-checkout            .dev07-cb-source      .dev07-checkout
.dev07-control             .dev07-next-source    .dev07-r1-source
.dev07-r2-source           .dev08-checkout       .dev08-control
.dev08-source              .dev09-checkout       .dev09-source
.dev09-verifier            .dev10-source-readback
```

Остальные наблюдённые архивы/контроли/выгрузки без `.git`-маркера на верхнем уровне:

```text
.audit-closure-dev05  .ci7  .ci7-cb  .ci7-r1  .ci7-r2  .ci8
.ci9  .ci9-c2  .ci9-c3  .closure-audit-ci  .d1-local-sources
.d2-applicability-9jpyb1i8  .d2-applicability-eaov4k00
.d2-r1-baseline-evidence  .d2-r1-snapshots  .d2-r1-subject
.d2-validation-deps  .dev07-review  .dev08-review  .dev09-review
.dev10-review  audit2-independent-work
```

Это не список для удаления. Содержимое может включать локальные evidence/private traces; не загружать каталоги целиком. Не запускать reset --hard/clean, рекурсивное перемещение/удаление, force push или массовую «очистку» старых checkout.

## Наблюдённые Windows-инструменты

| Инструмент | Факт проверки |
|---|---|
| OS | `Microsoft Windows 10.0.19045` |
| PowerShell | `7.7.0` |
| Git | `2.56.1.windows.1`, `C:\Program Files\Git\cmd\git.exe` |
| GitHub CLI | `2.105.0 (2026-11-17)`, `C:\Program Files\GitHub CLI\gh.exe` |
| Node | `v24.22.3`, `C:\Users\gorun\.cache\codex-runtimes\codex-primary-runtime\dependencies\node\bin\node.exe` |
| Рабочий Python | `3.12.16`, `C:\Users\gorun\.cache\codex-runtimes\codex-primary-runtime\dependencies\python\python.exe` |
| PATH `python`/`py` | WindowsApps alias; `python --version` не смог запуститься. Использовать явно рабочий Python, не считать alias установленным интерпретатором. |
| rustc/cargo/rustup/docker/psql/npm | В текущем Windows PATH не найдены; это не утверждение об отсутствии всех установок вне PATH. |
| wsl.exe | Файл есть; проба `--list --quiet` вернула usage/error, работоспособный Linux distro здесь не подтверждён. Не устанавливался и не запускался. |

Root применял per-command safe.directory, не меняя глобальный Git config:

```powershell
$repo = 'C:/Users/gorun/Desktop/Genezis_Platform/.dev12-checkout'
git -c safe.directory=$repo -C $repo status --short
git -c safe.directory=$repo -C $repo rev-parse HEAD 'HEAD^{tree}'
```

В PowerShell `HEAD^{tree}` заключать в кавычки. Не подставлять JSON.stringify как shell escaping; не помещать секреты в command line, body PR или обычный stdout. У root-каталога нет своего `.git`; имена старых папок не отражают последнюю стадию разработки.

## Linux / прежние Codex Cloud потоки

Метаданные всех пяти прежних потоков: host `durable`, cwd `/workspace`; при экспорте IDLE. По последним сохранённым командам S5 фактическая повторно используемая копия — `/workspace/s5-dev13`, tools/cache:

```text
/workspace/dev01-s5-tools/cargo/bin
/workspace/dev01-s5-tools/cargo
/workspace/dev01-s5-tools/rustup
```

Это наблюдённые пути прежней среды, а не обещание их наличия в Antigravity. Конкретные отдельные clone paths S1–S4 в последней истории не подтверждены; не выдумывать их. Их GitHub-ветки и принятый ROOT candidate достаточны для восстановления. Не переносить приватные cloud cache/session/credential stores. Старые контейнеры не являются deployment или долговременной БД проекта.

Runtime Linux-only использует FD/openat2/proc/FIFO и права POSIX. DEV09 имел отдельно одобренный Linux CLI + независимый Windows readback; это scoped provenance, не основание объявлять Windows заменой Linux native runtime. Antigravity должен иметь свой разрешённый Linux/Docker контур, если последующее задание потребует исполнения; пока его наличие и версии UNKNOWN.

## Rust/Cargo и зависимости

- `rust-toolchain.toml`: channel `1.85.0`, profile minimal. Cargo workspace edition2024, rust-version1.85.0, resolver3.
- Members: `apps/core`, `crates/contracts`, `crates/runtime`. Runtime features: `default=[]`, `dev07-isolated-harness=[]`.
- Большинство функциональных demo доступны только одновременно `target_os=linux`, `debug_assertions`, feature `dev07-isolated-harness`. Release-build отключает debug assertion gate; Windows/default не обязан предоставлять эти entry points.
- Пинованные зависимости: serde1.0.218, serde_json1.0.139/raw_value, num-bigint0.4.6, url2.5.2, ed25519-dalek2.1.1, canonicalizer0.3.0, sha2.10.8, hmac0.12.1, getrandom0.2.17, base64.22.1, chrono.4.39, rustix1.0.8, sqlx.8.3, rustls.23.23, tokio1.43.0. Точные значения/feature sets — Cargo.toml и Cargo.lock; краткая запись версии здесь не заменяет эти файлы.
- Сохранить patches `vendor/sqlx-core`, `vendor/sqlx-postgres`. Не выполнять cargo update/менять lock ради клиента.
- Прежний S5 использовал Cargo `+1.85.0`, отдельный CARGO_TARGET_DIR и CARGO_INCREMENTAL=0; очищал RUSTFLAGS/RUSTDOCFLAGS/RUSTC_WRAPPER/RUSTC_WORKSPACE_WRAPPER для квалификации. `--offline` работал на имеющемся cache, но cache нового клиента не подтверждён.

## PostgreSQL и изолированный runner

Источники: [DEV20 runner](../../development/DEV-20/run_functional.py), [actual API](../../development/DEV-20/stream-4/INTERFACE.md), аналогичные runners DEV11–19. Последний runner:

- host Linux, Python3, Git, Rust/Cargo1.85.0, Docker daemon, openssl CLI; host-версии Docker/Python/OpenSSL прежнего cloud в этом экспорте заново не измерялись;
- PostgreSQL image `postgres:16.8-alpine`; probe image `debian:trixie-slim` (tags из фактически принятого runner; не объявляются immutable image digests);
- `docker network --internal`, уникальные имена `s5-dev20-*`, tmpfs DB/private roots, локальная одноразовая CA/certificate; verify-full TLS, не live DB;
- schemas: `docs/development/DEV-10/migrations/001_isolated_identity_session.sql` и `docs/development/DEV-11/migrations/001_isolated_mfa.sql`; тот же существующий DB aggregate для DEV12–20;
- bootstrap image trust только внутри disposable isolated network. Это не production PostgreSQL security profile;
- probe запускает binary под UID/GID10001; private directories0700/files0600, CA0644. Временные DB/MAC значения генерируются в памяти/закрытых файлах и не входят в пакет;
- build `cargo +1.85.0 test -p genezis-runtime --test dev20_functional --features dev07-isolated-harness --locked --no-run --message-format=json`; затем ровно найденный binary/ignored body в probe;
- сохраняются fixed PASS markers/безопасный summary, cleanup своих containers/network. Полные локальные RESULT/commands/stderr не публикуются. Новая попытка требует нового output dir; существующий каталог runner не перезаписывает.

В этом экспорте контейнеры/БД не создавались. Cleanup=true — факт прежнего accepted functional02, не новый запуск или инвентаризация всех Docker ресурсов.

## Переменные окружения: только имена и безопасные defaults

| Имя | Назначение / default |
|---|---|
| DEV13_SECRET_ROOT | корень закрытого resolver; `/run/dev10-secrets` |
| DEV13_CA_FILE | публичный CA certificate; `/ca.crt` |
| DEV13_DB_HOST | тестовый сетевой alias `dev10-s4-db` |
| DEV13_DB_PORT | `5432` |
| DEV13_DB_NAME | `postgres` |
| DEV14_CUSTODY_ROOT | isolated private bot custody; `/private/byob` |
| CARGO_HOME / RUSTUP_HOME | прежние S5 cache paths выше; не секреты, не portable гарантия |
| PATH | нужен доступ к выбранным git/cargo/python3/docker/openssl; не экспортировать весь старый environment |
| CARGO_TARGET_DIR / CARGO_INCREMENTAL | runner задаёт свежую временную target и0 |
| RUSTFLAGS / RUSTDOCFLAGS / RUSTC_WRAPPER / RUSTC_WORKSPACE_WRAPPER | runner исключает их влияние; не переносить неизвестные wrappers |

Приватные файлы `/run/dev10-secrets/database/1`, `/run/dev10-secrets/dev10_session_mac/1`, bot custody files и cookies **не экспортируются**. Здесь нет их содержимого. GitHub authentication нового клиента настраивается владельцем заново; старые token/cookie/key stores не копируются и не печатаются.

## Способы запуска — справка, НЕ шаг миграции

Ниже команды существуют для последующего отдельно разрешённого задания. При восстановлении контекста их НЕ выполнять.

```sh
# Linux/debug/isolated CLI; требует настоящих закрытых synthetic inputs и setup flow
cargo +1.85.0 run -p genezis-runtime --example dev20_support --features dev07-isolated-harness --locked

# Только после нового задания и фиксации Source, не для повторной истории
python3 docs/development/DEV-20/run_functional.py --repo . \
  --output /tmp/NEW_UNIQUE_DEV20_OUTPUT \
  --schema docs/development/DEV-10/migrations/001_isolated_identity_session.sql \
  --schema docs/development/DEV-11/migrations/001_isolated_mfa.sql --run-once
```

CLI dev20_support принимает JSON lines `{slot,route,command}`: route support/project/rules/automation; project допускает peer_slot. Процесс сначала создаёт private account/session holder, затем требует genuine project/owner/staff flow. Нельзя ожидать, что голый вызов availability на свежем bootstrap без tenant/grants выдаст доступ. JSON-примеры и поля — actual stream4 interface, не public production API. CLI явно выбирает synthetic Friday-after-hours display profile; DB auth/reopen clock при этом настоящий.

`genezis-core serve` не запускает готовый продуктовый listener: это bounded startup prerequisites и fail-closed NOT_READY. Не устранять отсутствующую production authority фиктивными grants/flags ради «запуска сервера».

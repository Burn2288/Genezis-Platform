# Инструкция запуска продукта и тестового стенда GENEZIS-Platform (`FUNCTIONAL_TEST`)

> **Важно (границы контура):** Данная инструкция описывает локальный синтетический стенд уровня **`FUNCTIONAL_TEST`** (первый работающий демонстрационный билд). Внешние Telegram-операции эмулируются синтетическим адаптером (`TELEGRAM_LIVE_GUI_NOT_RUN=true`), платежи/биллинг не подключены (`FC-PLAN-PAYMENTS=PROPOSED`), статус готовности — `production_ready=false`, `achieved_level=NONE`.

---

## 1. Системные требования

- **ОС:** Linux (рекомендуется Ubuntu 24.04 или WSL2 Ubuntu 24.04)
- **Rust:** `1.85.0` (`rustup toolchain install 1.85.0`)
- **Node.js / npm:** `22.14.0` / `10.9.2`
- **PostgreSQL:** `16.8` (или локальный контейнер Docker `postgres:16.8-alpine` с включённым TLS)
- **OpenSSL:** для генерации локального CA и TLS-сертификата PostgreSQL (`verify-full`)
- **Браузер:** Chromium / Chrome (для автоматического или визуального открытия Mini App по HTTP)

---

## 2. Способ А — Полный автоматический прогон стенда (одна команда)

Самый быстрый способ воспроизвести весь билд (`genezis-core --release` + PostgreSQL TLS + Mini App + 10 функциональных сценариев) на Linux / WSL2 — запустить CI-раннер DEV-36 (требуется установленный Docker, Rust 1.85.0, Chromium и OpenSSL):

```bash
python3 docs/development/DEV-36/run_functional.py --out-dir /tmp/genezis-dev36-out
```

Скрипт:
1. Соберёт Mini App (`apps/mini-app/dist`) с проверкой вендорного `telegram-web-app.js`.
2. Выполнит unit-тесты Rust и соберёт release-бинарник `genezis-core`.
3. Поднимет изолированный контейнер PostgreSQL `16.8-alpine` со схемой `dev10_identity` и `dev11_mfa` (`verify-full` TLS).
4. Запустит `genezis-core serve --mode all`, проверит устойчивость состояния после реального `SIGTERM`-перезапуска и сохранит 10 скриншотов в `/tmp/genezis-dev36-out/screenshots/`.

---

## 3. Способ Б — Ручной запуск интерактивного стенда для тестирования в браузере

Чтобы открыть работающий Mini App в браузере и вручную проверять все экраны, роли и сценарии:

### Шаг 1. Сборка Mini App и Core

```bash
cd apps/mini-app
npm ci
npm run build
cd ../..

cargo +1.85.0 build --release --bin genezis-core
```

Исполняемый файл появится в `target/release/genezis-core`.

### Шаг 2. Запуск PostgreSQL с TLS и применение SQL-миграций

Подготовьте базу данных `dev36_core` (логин/пароль по вашему выбору для локального стенда) и примените две обязательные схемы:

1. [`docs/development/DEV-10/migrations/001_isolated_identity_session.sql`](../DEV-10/migrations/001_isolated_identity_session.sql)
2. [`docs/development/DEV-11/migrations/001_isolated_mfa.sql`](../DEV-11/migrations/001_isolated_mfa.sql)

Пример для локального PostgreSQL (`127.0.0.1:5432`):

```bash
export DEV36_DB_DSN="postgresql://postgres:LOCAL_TEST_PASS@127.0.0.1:5432/dev36_core?sslmode=verify-full"
psql "$DEV36_DB_DSN" -f docs/development/DEV-10/migrations/001_isolated_identity_session.sql
psql "$DEV36_DB_DSN" -f docs/development/DEV-11/migrations/001_isolated_mfa.sql
```

> В `genezis-core` подключение к БД передаётся **только через имя переменной окружения** (`--db-ref-env DEV36_DB_DSN`), а не напрямую строкой подключения в аргументах CLI.

### Шаг 3. Создание подписанного release-пакета для локального сервера

В изолированном режиме стенда (`dev07-isolated-harness`) можно использовать готовый тестовый раннер `crates/runtime/tests/dev36_functional.rs` или сгенерировать release-пакет, permit, trust-файл и адаптерный секрет (`secrets_dir`). Для интерактивной ручной сессии проще всего выполнить один из вариантов:

```bash
cargo +1.85.0 test --release -p genezis-runtime --test dev36_functional --features dev07-isolated-harness -- --nocapture
```

Если вы запускаете `genezis-core serve` как самостоятельный демон, точный набор CLI-флагов:

```bash
./target/release/genezis-core serve \
  --mode all \
  --config <path/to/config.json> \
  --release <path/to/signed-release-dir> \
  --release-authorization <path/to/release-auth.json> \
  --release-trust <path/to/release-trust.json> \
  --listen 127.0.0.1:8080 \
  --db-ref-env DEV36_DB_DSN \
  --sslrootcert <path/to/ca.crt> \
  --functional-session-adapter <path/to/adapter-secret.txt> \
  --op-authority-store <path/to/op-authority.json> \
  --deployment-id dep-dev36-functional \
  --bootstrap-secrets-dir <path/to/secrets-dir>
```

Проверка готовности сервера:

```bash
curl -fsS http://127.0.0.1:8080/health/live
curl -fsS http://127.0.0.1:8080/health/ready
```

Обе команды должны вернуть HTTP `200`.

---

## 4. Синтетические тестовые учётные записи (переключение ролей на стенде)

В предзагруженных фикстурах стенда (`proj-alpha`, сообщество `comm-alpha`, ресурс `res-alpha-1`) доступны следующие субъекты:

| Субъект (`subject_id`) | Роль / Назначение в стенде | Доступные экраны и операции |
|---|---|---|
| `subj-dev25-owner` | Владелец (`proj-alpha`) | Полный доступ: настройка проекта, команда, BYOB-бот, формы, очереди, пространства, миграция, правила, защита, поддержка, профиль/handle, тарифы/квоты (`Step-Up`). Без OP-доступа. |
| `subj-dev25-admin` | Администратор (`proj-alpha`) | Административные и модерационные разделы, правила, квоты/планы. |
| `subj-dev25-mod` | Модератор (`proj-alpha`) | Очередь заявок, ручная модерация, оценка детекторов и review, разбор тикетов/апелляций (`INTERNAL`/`PUBLIC` ответы). Запрещены смена тарифов (`403`) и изменение политик защиты (`403`). |
| `subj-dev25-member` | Участник (`proj-alpha`) | Стартовые пространства, анкета/редактирование данных, личные тикеты поддержки и апелляция, добровольный профиль, handle, просмотр квот. Запрещены админ/командные операции (`403`). |
| `subj-dev25-applicant` | Заявитель (`proj-alpha`) | Подача и возобновление заявки на вступление (`onboarding`), просмотр публичного дома сообщества. Внутренние разделы портала закрыты (`404`/`403`). |
| `subj-dev25-owner-diag` | Независимый OP-диагност + владелец | OP Case / OP JIT авторизация (независимый подтверждающий) и чтение отредактированной диагностики (`CR-10.op.case.diagnostics.read.v1`). |
| `subj-dev25-privacy` | OP Privacy / Оператор (`proj-alpha`) | Открытие `OpCase`, запрос `OpJit` (`CR-14.op.jit.request.v1`), проверка приватности/экспорта и чтение диагностики после независимого одобрения. |
| `subj-dev25-foreign` | Владелец чужого проекта (`proj-beta`) | Тест изоляции арендаторов: на ресурсы `proj-alpha` возвращает `404 TENANT_NOT_VISIBLE`. |

Переключение роли в браузерном E2E/стенде выполняется через подписанный синтетический запуск (`POST /v2/auth/browser-launch` с заголовком `X-Functional-Session-Token` из файла `--functional-session-adapter` -> `CR-02.session.establish.v1`).

---

## 5. Проверка перезапуска (сохранение состояния в PostgreSQL)

1. Остановите процесс `genezis-core serve` сигналом `SIGTERM`:
   ```bash
   kill -TERM <PID>
   ```
   Процесс должен завершиться штатно с кодом выхода `0`.
2. Запустите `genezis-core serve` повторно с теми же `--db-ref-env` и `--sslrootcert` (допустим другой `--listen` порт).
3. Обновите страницу в браузере: созданные тикеты, апелляции, OP-кейсы, профили, резервы handle, смена тарифа, правила модерации и аудит-логи полностью сохраняются.

---

## 6. Сброс стенда и частые проблемы

- **Сброс всех данных стенда:** пересоздайте БД `dev36_core` и заново примените 2 SQL-файла миграций (`001_isolated_identity_session.sql` и `001_isolated_mfa.sql`).
- **`HTTP 403 ORIGIN_FORBIDDEN` при POST-запросах:** открывайте UI строго по тому же origin (`http://127.0.0.1:<port>`), на котором слушает `genezis-core`, не смешивайте `localhost` и `127.0.0.1`.
- **`HTTP 403 STEP_UP_REQUIRED`:** чувствительные действия (активация бота, публикация/откат правил, включение/остановка защиты новичков, `handle.reissue.review`, смена тарифного плана) требуют выполнения демо-шага Step-Up подтверждения на экране (кнопка Step-Up в соответствующей панели).
- **`HTTP 409 VERSION_CONFLICT`:** запись обновилась параллельно; нажмите кнопку обновления (`Обновить` / Refresh) на экране, чтобы подгрузить актуальный `expected_version`.

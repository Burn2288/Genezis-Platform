# Инструкция запуска продукта и тестового стенда GENEZIS-Platform (`STAND-01`, `FUNCTIONAL_TEST`)

> **Границы контура и non-claim:** Данная инструкция описывает локальный синтетический стенд **`STAND-01`** уровня **`FUNCTIONAL_TEST`** (первый целостный работающий демонстрационный билд `DEV-25`–`DEV-36`).
> - Внешние Telegram-вызовы эмулируются синтетическим адаптером (`TELEGRAM_LIVE_GUI_NOT_RUN=true`).
> - Защита от рейдов и сигналы модерации работают в режиме **`OBSERVED_ONLY`** (без гарантии выявления всех ботов).
> - Биллинг и оплата отключены (`FC-PLAN-PAYMENTS=PROPOSED`).
> - Формальные статусы: `production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, отложенные позиции сохранены как `DEFERRED={F14-01, F14-02, F17-01, F17-02}`.

---

## 1. Быстрый старт (`STAND-01`) — основные команды жизненного цикла

Автоматический контур **`STAND-01`** одной командой собирает Mini App и `genezis-core`, поднимает изолированный PostgreSQL `16.8-alpine` с TLS (`verify-full`), применяет SQL-миграции (`DEV-10` и `DEV-11`), формирует подписанный release-пакет, запускает постоянно работающий фоновый сервер `genezis-core serve --mode all` и наполняет стенд безопасными синтетическими демо-данными через реальные HTTP-контракты (`scripts/test_stand/seed_demo_data.py`, без обхода авторизации и без реальных ПДн).

### Linux (Ubuntu 24.04 напрямую) или терминал WSL2 Ubuntu 24.04

| Действие | Команда | Что происходит |
| --- | --- | --- |
| **Запуск стенда (`START_TEST_STAND`)** | `bash scripts/test_stand/START_TEST_STAND.sh` | Сборка Mini App и `genezis-core` (если ещё не собраны), запуск PostgreSQL TLS (`genezis-stand01-pg`), миграции, выпуск release-пакета, фоновый старт сервера (`core.pid`), первичное демо-наполнение (`seed_demo_data.py`), проверка `/health/live`, `/health/ready`, `/app/`. Для принудительной пересборки добавьте `--rebuild`. |
| **Остановка стенда (`STOP_TEST_STAND`)** | `bash scripts/test_stand/STOP_TEST_STAND.sh` | Корректная остановка `genezis-core` сигналом `SIGTERM` и остановка контейнера PostgreSQL с сохранением каталога данных `pgdata`. С флагом `--purge` также очищается `pgdata`. |
| **Перезапуск Core с сохранением БД (`RESTART_TEST_STAND`)** | `bash scripts/test_stand/RESTART_TEST_STAND.sh` | Отправляет `SIGTERM` только процессу `genezis-core`, не останавливая PostgreSQL, и поднимает сервер заново. Используется для проверки сохранности данных после перезапуска. |
| **Полный сброс в исходное состояние (`RESET_TEST_STAND`)** | `bash scripts/test_stand/RESET_TEST_STAND.sh` | Останавливает стенд с `--purge`, удаляет рабочую директорию стенда (`$STAND01_DIR`), заново поднимает чистый PostgreSQL и заново прогоняет `START_TEST_STAND` с чистым набором демо-данных. |

### Windows 10/11 (PowerShell 5.1 -> WSL2 Ubuntu 24.04)

| Действие | Команда в PowerShell |
| --- | --- |
| **Запуск (`START_TEST_STAND`)** | `powershell -ExecutionPolicy Bypass -File scripts/test_stand/START_TEST_STAND.ps1` |
| **Остановка (`STOP_TEST_STAND`)** | `powershell -ExecutionPolicy Bypass -File scripts/test_stand/STOP_TEST_STAND.ps1` |
| **Перезапуск (`RESTART_TEST_STAND`)** | `powershell -ExecutionPolicy Bypass -File scripts/test_stand/RESTART_TEST_STAND.ps1` |
| **Сброс (`RESET_TEST_STAND`)** | `powershell -ExecutionPolicy Bypass -File scripts/test_stand/RESET_TEST_STAND.ps1` |

> PowerShell-обёртки автоматически проверяют наличие установленного дистрибутива WSL2, конвертируют путь репозитория через `wsl wslpath -a` и передают управление соответствующему `.sh`-скрипту внутри WSL2. Если WSL2 не установлен, скрипт выведет пошаговую инструкцию установки и завершится с кодом `1`.

---

## 2. Адрес входа и проверка готовности стенда

После успешного завершения `START_TEST_STAND` сервер продолжает работать в фоне. Откройте в браузере (Chrome / Chromium / Edge):

- **Точка входа Mini App:** `http://127.0.0.1:8080/app/`
- **Проверка liveness:** `http://127.0.0.1:8080/health/live` (HTTP `200`)
- **Проверка readiness:** `http://127.0.0.1:8080/health/ready` (HTTP `200`)

### Настраиваемые переменные окружения `STAND-01` (при необходимости)

| Переменная | Значение по умолчанию | Назначение |
| --- | --- | --- |
| `STAND01_PORT` | `8080` | HTTP-порт `genezis-core` (origin `http://127.0.0.1:<port>`) |
| `STAND01_PG_PORT` | `55432` | Локальный TCP-порт PostgreSQL TLS (`127.0.0.1:<port>`) |
| `STAND01_DIR` | `$HOME/.genezis-stand01` | Рабочий каталог стенда (`pgdata`, `tls`, `runtime`, `core.pid`, `core.log`, `demo_seeded.marker`) |
| `STAND01_PG_CONTAINER` | `genezis-stand01-pg` | Имя Docker-контейнера PostgreSQL |
| `STAND01_SKIP_BUILD` | `0` | Установите `1`, чтобы пропустить пересборку Mini App и Rust при уже собранных артефактах |

> **Безопасность:** Пароли БД (`pg_pass.txt`), DSN (`pg.env`) и токены синтетического адаптера (`runtime.env`) хранятся локально с правами `0600` внутри `$STAND01_DIR` и никогда не выводятся в консоль.

---

## 3. Предварительные требования хоста

### Вариант А — Windows 10/11 (рекомендуемая схема через WSL2)

1. Установите **WSL2 с Ubuntu 24.04**:
   ```powershell
   wsl --install -d Ubuntu-24.04
   ```
2. Установите **Docker Desktop for Windows** с включённой интеграцией WSL2 для `Ubuntu-24.04` (либо Docker Engine внутри WSL2).
3. Внутри терминала **Ubuntu 24.04 (WSL2)** убедитесь, что установлены:
   - **Rust `1.85.0`:** `rustup toolchain install 1.85.0`
   - **Node.js `22.14.0` / npm `10.9.2`:** через `nvm` или официальный бинарный дистрибутив
   - **Системные утилиты:** `python3` (`3.10+`), `openssl`, `curl`, `docker`
4. Клонируйте или откройте репозиторий и выполните `START_TEST_STAND.ps1` (из PowerShell) либо `bash scripts/test_stand/START_TEST_STAND.sh` (из терминала WSL2).

### Вариант Б — Прямой запуск на Linux (без WSL2)

- **ОС:** Linux (рекомендуется Ubuntu 24.04 LTS)
- **Обязательные инструменты:** Docker Engine (`postgres:16.8-alpine`), Rust `1.85.0`, Node.js `22.14.0` / npm `10.9.2`, Python `3.10+`, OpenSSL, `curl`, `bash`
- **Браузер:** Chromium / Chrome / Firefox для визуальной работы на `http://127.0.0.1:8080/app/`
- Запуск выполняется напрямую командой `bash scripts/test_stand/START_TEST_STAND.sh`.

---

## 4. Все 12 синтетических персон в выпадающем списке `EntryGate`

На стартовом экране `http://127.0.0.1:8080/app/` (или `/app/entry`) отображается бейдж `SYNTHETIC TEST ADAPTER` и выпадающий список выбора персоны (`persona-select`). Смена роли выполняется **полностью через UI**: нажмите «Выйти» (`logout-btn`) в шапке или на `/app/entry`, выберите нужную персону и нажмите «Войти». Ручные вызовы API или SQL не требуются.

| Персона в списке `EntryGate` | Подпись в UI | `subject_id` | Проект / Сообщество | Назначение и ключевые права на стенде |
| --- | --- | --- | --- | --- |
| `owner` | `owner` | `subj-dev25-owner` | `proj-alpha` / `comm-alpha` | Полный владелец проекта: настройка (`/app/setup`), команда (`/app/team`), формы, аналитика, контроль входа, очередь (`owner override`), пространства, миграция, модерация, редакторы правил (`Step-Up`), детекторы и защита (`Step-Up`), поддержка, профиль/handle (`reissue` + `Step-Up`), тарифы и смена плана (`Step-Up`). **Не имеет OP-контура** (`403 OP_LANE_REQUIRED`). |
| `owner_with_diag` | `owner + diagnostics.read` | `subj-dev25-owner-diag` | `proj-alpha` / `comm-alpha` | Владелец с правом OP-диагностики и **независимый OP-согласующий**: одобряет/отклоняет JIT-запросы от `privacy_agent` (`CR-14.op.jit.decide.v1`), читает отредактированную диагностику (`/app/diagnostics`, `/app/support`). |
| `admin` | `admin` | `subj-dev25-admin` | `proj-alpha` / `comm-alpha` | Администратор `proj-alpha`: настройка, команда, пространства, миграция, модерация, правила, защита, поддержка, планы и квоты. |
| `moderator` | `moderator` | `subj-dev25-mod` | `proj-alpha` / `comm-alpha` | Модератор `proj-alpha`: очередь заявок (`/app/queue`), ручная модерация (`/app/moderation`), оценка детекторов и разбор review (`/app/protection`), командная работа с тикетами и апелляциями (`PUBLIC`/`INTERNAL` ответы на `/app/support`). Запрещены изменение политик защиты, перевыпуск handle, смена тарифа (`403`) и OP-контур (`403 OP_LANE_REQUIRED`). |
| `member` | `member` | `subj-dev25-member` | `proj-alpha` / `comm-alpha` | Участник `proj-alpha`: стартовые пространства (`/app/spaces`), личные обращения и апелляции (`/app/support`, скрыты `INTERNAL`-заметки команды), добровольный профиль и handle (`/app/profile`), просмотр тарифа и квот (`/app/plans`). Административные и командные операции закрыты (`403`). |
| `applicant` | `applicant` | `subj-dev25-applicant` | `proj-alpha` / `comm-alpha` | Заявитель `proj-alpha`: публичный экран сообщества (`/app/community`), подача, сохранение черновика и возобновление анкеты (`/app/onboarding`). Внутренние разделы портала и управления закрыты (`403`/`404`). |
| `foreign_owner` | `foreign tenant owner` | `subj-dev25-foreign` | `proj-beta` / `comm-beta` | Владелец изолированного чужого проекта `proj-beta`. Используется для проверки межтенантной изоляции: попытка доступа к ресурсам `proj-alpha` завершается `404 TENANT_NOT_VISIBLE`. |
| `bootstrap_owner` | `bootstrap owner` | `subj-dev26-boot-owner` | `proj-alpha` / `comm-alpha` | Учётка для проверки ограниченного режима первичного запуска (`/app/bootstrap`, `BOOTSTRAP_RESTRICTED`). Обычные доменные мутации запрещены (`403`). |
| `invitee` | `invitee` | `subj-dev26-invitee` | `proj-alpha` / `comm-alpha` | Приглашённый участник команды для сценария принятия приглашения на `/app/team`. |
| `approver` | `approver` | `subj-dev26-approver` | `proj-alpha` / `comm-alpha` | Независимый второй подтверждающий (`dual-control`) для сценариев делегирования прав и двухстороннего одобрения на `/app/team`. |
| `analytics_only_admin` | `analytics-only admin` | `subj-dev28-analyst` | `proj-alpha` / `comm-analytics` | Администратор с узким правом чтения аналитики источников трафика (`/app/analytics`) без доступа к управлению ролями/правилами. |
| `privacy_agent` | `OP privacy agent` | `subj-dev28-privacy` | `proj-alpha` / `comm-alpha` | Независимый OP-оператор приватности и расследований: открывает `OpCase` по `ticket_id`, запрашивает JIT-доступ на `/app/support` (самосогласование блокируется `403 SELF_APPROVAL_FORBIDDEN`), читает отредактированную диагностику после одобрения `owner_with_diag` и отзывает JIT. |

---

## 5. Автоматическое демо-наполнение и проверка перезапуска

### Что создаёт `seed_demo_data.py` при первом запуске `START_TEST_STAND`

После поднятия сервера `START_TEST_STAND` однократно запускает `scripts/test_stand/seed_demo_data.py` (маркер идемпотентности — `$STAND01_DIR/demo_seeded.marker`):
1. От имени `member` создаёт демонстрационное обращение в поддержку (`Demo: Check starter spaces access`) и опциональный приватный профиль (`PRIVATE`, `published_fields=[]`).
2. От имени `moderator` назначает обращение на себя, добавляет один публичный (`PUBLIC`) ответ и одну скрытую командную (`INTERNAL`) заметку.
3. От имени `owner` проверяет проекцию портала (`CR-19.portal.projection.v1` == `200`).

### Как проверить сохранность данных после перезапуска

1. Создайте или измените данные в UI (например, новое обращение на `/app/support` или смену тарифа на `/app/plans`).
2. Выполните `RESTART_TEST_STAND`:
   ```bash
   bash scripts/test_stand/RESTART_TEST_STAND.sh
   ```
   (Windows: `powershell -ExecutionPolicy Bypass -File scripts/test_stand/RESTART_TEST_STAND.ps1`).
3. Обновите страницу браузера (`F5`): все изменения сохранены в PostgreSQL.
4. Для возврата к чистому исходному состоянию выполните `RESET_TEST_STAND`:
   ```bash
   bash scripts/test_stand/RESET_TEST_STAND.sh
   ```
   (Windows: `powershell -ExecutionPolicy Bypass -File scripts/test_stand/RESET_TEST_STAND.ps1`).

---

## 6. Автоматические регрессионные прогоны (справочно)

Помимо интерактивного стенда `STAND-01`, на Linux / WSL2 доступны полностью автоматические headless-раннеры (сборка + PostgreSQL TLS + headless Chromium CDP + 10 скриншотов):

- **Сквозная интеграционная проверка `DEV-31`–`DEV-36` + автотест жизненного цикла `STAND-01`:**
  ```bash
  python3 docs/development/DEV-31-36-CLOSURE/run_integration.py --out-dir /tmp/genezis-closure36-out
  ```
- **Точечный функциональный прогон портала `DEV-36`:**
  ```bash
  python3 docs/development/DEV-36/run_functional.py --out-dir /tmp/genezis-dev36-out
  ```

---

## 7. Частые проблемы и диагностика

- **На Windows скрипт сообщает об отсутствии WSL2:** выполните `wsl --install -d Ubuntu-24.04`, перезагрузите ПК, установите Docker Desktop (с интеграцией WSL2), Rust `1.85.0` и Node.js `22.14.0` внутри Ubuntu, затем повторите `START_TEST_STAND.ps1`.
- **Порт `8080` или `55432` уже занят:** запустите стенд на свободных портах, задав `STAND01_PORT=8088 STAND01_PG_PORT=55433 bash scripts/test_stand/START_TEST_STAND.sh` и открывайте `http://127.0.0.1:8088/app/`.
- **`HTTP 403 ORIGIN_FORBIDDEN`:** открывайте интерфейс строго по адресу `http://127.0.0.1:<STAND01_PORT>/app/`, не заменяйте `127.0.0.1` на `localhost`.
- **`HTTP 403 STEP_UP_REQUIRED`:** чувствительные действия (публикация/откат правил, запуск/остановка режима защиты, перевыпуск handle, смена тарифа) требуют сначала нажать кнопку Step-Up подтверждения на соответствующей панели.
- **`HTTP 409 VERSION_CONFLICT`:** запись была обновлена из другой вкладки/сессии — нажмите кнопку «Обновить» (`Refresh`) в верхней части экрана и повторите действие.
- **Логи сервера:** при необходимости диагностируйте запуск через `tail -n 100 "$HOME/.genezis-stand01/core.log"`.

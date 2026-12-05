# Настройка Antigravity Swarm (`ROOT + S1–S10`) и GitHub Actions CI

## 1. Статус и исходная база `ANTIGRAVITY-MIGRATION-02`

- **Базовая ветка переноса:** `handover/codex-to-antigravity-2026-12-05` (`468c32f37b3423f824ec7e3d8f0313dd627e69c9`, tree `ad24f9d3841117b17b6a00325f56bc9811f05e48`).
- **Принятая продуктовая база:** DEV-20 (`7ed9f89ba58b6977d9866da4ae598e49fc7a2326`, tree `8313585fd93a31891949f78bbbeff124b45164d4`).
- **Удалённый `main`:** `77fd56309a22e07ee6363128e3b69d2c8b1195ee` (DEV-01–18 `CLOSED_MERGED`, не изменяется).
- **Текущий уровень и границы:**
  - `DEV-21=NOT_STARTED`
  - `current_level=FUNCTIONAL_TEST`
  - `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`
  - `production_ready=false`
  - `achieved_level=NONE`
  - Следующий накопленный рубеж merge — `DEV-24`.
- **Сохранённые отложенные требования (ни один не `PASS`):**
  - `F14-01` — `DEFERRED_TO_LATER_FUNCTIONAL_TEST`
  - `F14-02` — `DEFERRED_TO_LATER_FUNCTIONAL_TEST`
  - `F17-01` — `DEFERRED_TO_STANDARD`
  - `F17-02` — `DEFERRED_TO_LATER_FUNCTIONAL_TEST`

---

## 2. Протокол Swarm `ROOT + S1–S10` в Antigravity IDE 2.9.0

- **Роли и имена:**
  - `ROOT` — координатор роя (единственный главный инженер).
  - Инженерные потоки строго из пула десяти имён: `s1`, `s2`, `s3`, `s4`, `s5`, `s6`, `s7`, `s8`, `s9`, `s10` (`S1–S10`).
  - Дополнительные потоки сверх `s1`–`s10` и пробные агенты запрещены.
- **Условие активации нативного инструмента `swarm`:**
  - В Antigravity IDE `2.9.0` вызов `swarm` разрешён агенту-координатору только после того, как владелец инициировал сессию роя командой `/swarm` в чате проекта `.dev12-checkout`.
  - Без `/swarm` клиент запрещает вызовы `swarm(action="add" | "status" | "models" | ...)`.
- **Порядок создания и рабочие директории (`workspace`):**
  - Для пишущих потоков проверять `workspace: "share"` поверх linked Git worktree (`.dev12-checkout`). Если `share` не поддерживается на linked worktree, использовать штатный изолированный `workspace: "branch"`.
  - Для read-only / интеграционных / проверочных ролей без конкурентной записи допускается `workspace: "inherit"`.
  - Перед любым `kill` все нужные изменения должны быть зафиксированы и опубликованы в GitHub. Для обычной паузы `kill` не используется — потоки остаются в `waiting` (`IDLE`).
- **Сохранение контекстов между заданиями:**
  - Внутри активной сессии `/swarm` потоки после завершения хода переходят в `waiting` (0 токенов в простое) и пробуждаются обращением `@s1`…`@s10` на общей доске с сохранением истории диалога и рабочей копии. После перезапуска клиента состояние `stopped` также восстанавливается упоминанием `@sN`.
- **Обязательный шаблон общего контекста в `brief` при инициализации `s1`–`s10`:**
  1. Назначение `GENEZIS-Platform` (платформа управления Telegram-сообществами с собственным Rust Core: идентичность, сессии, MFA/authority, project/team, BYOB, Inbox/Outbox, RuleSpec, причинные бюджеты, поддержка, дальнейший OP/Mini App контур).
  2. Текущий уровень `FUNCTIONAL_TEST` (приоритет первого связного рабочего тестового билда по директиве 2026-12-04; `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`; `production_ready=false`, `achieved_level=NONE`).
  3. Принятая продуктовая база DEV-20 (`7ed9f89ba58b6977d9866da4ae598e49fc7a2326`) и текущая миграционная ветка.
  4. Обязательные правила `AGENTS.md` (включая раздел `ANTIGRAVITY SWARM — ROOT + S1–S10`, «один физический файл — один редактор», запрет ослабления старых проверок и запрет правки frozen `docs/d2/v2`).
  5. Категорический запрет вложенного ИИ-делегирования: потоку **запрещено** вызывать `swarm` (`add` и др.), `invoke_subagent`, запускать вложенные рои, дочерних ИИ-агентов, дополнительных помощников и ИИ-проверяющих.
  6. Порядок взаимодействия с `ROOT`: ждать назначения от `ROOT`, согласовывать реальные интерфейсы/seams до реализации, отчитываться о реальном коде/коммитах, после завершения переходить в `waiting`/`IDLE`.
  7. GitHub (`https://github.com/Burn2288/Genezis-Platform`) — единственный мост инженерных артефактов.
  8. Запрет самостоятельного перехода к `DEV-21` и любым новым `DEV` без отдельного назначения Главного аудитора через `ROOT`.

---

## 3. GitHub Actions: изолированный Linux CI-контур

### 3.1. Состав CI-обвязки

- Workflow: [`.github/workflows/functional-test-ci.yml`](../../../.github/workflows/functional-test-ci.yml)
- Непродуктовый wrapper: [`scripts/ci/run_functional_ci.py`](../../../scripts/ci/run_functional_ci.py)

### 3.2. Проверенная доступность и ограничения GitHub Actions

По read-only проверке GitHub API (`gh api`, 2026-12-05):

- Репозиторий `Burn2288/Genezis-Platform`: `visibility = public`, `private = false`, `default_branch = main`.
- Actions на уровне репозитория: `enabled = true`, `allowed_actions = all`, `sha_pinning_required = false`.
- Self-hosted runners (`actions/runners`): `0` (используется стандартный GitHub-hosted Linux runner `ubuntu-24.04`).
- Тарификация и квоты: для публичных репозиториев стандартные GitHub-hosted Linux runners предоставляются бесплатно в рамках стандартных лимитов платформы GitHub Actions. Запрос `users/Burn2288/settings/billing/actions` вернул `HTTP 404` из-за отсутствия scope `user` у текущего токена `gh`; настройки billing не изменялись и платные вычисления не запускались.
- **Важное ограничение `workflow_dispatch`:** GitHub регистрирует ручной запуск `workflow_dispatch` в UI/CLI с default branch (`main`). Поскольку `main` заморожен на этапе миграции и не изменяется, workflow подготовлен на ветке `handover/antigravity-swarm-ci-bootstrap` и станет запускаемым через `workflow_dispatch` после включения в `main` (либо переноса на разрешённом merge-рубеже / по отдельному решению владельца).

### 3.3. Гарантии изоляции и безопасности CI

1. **Только ручной `workflow_dispatch`** (никаких `push`/`pull_request`/`schedule` триггеров — исключает случайные или фоновые запуски).
2. **Жёсткая сверка Source до запуска:** `run_functional_ci.py` проверяет точные 40-hex `HEAD` (`source_commit`), `HEAD^{tree}` (`source_tree`), чистоту рабочего дерева, наличие `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` (`channel = "1.85.0"`), `vendor/sqlx-core` и `vendor/sqlx-postgres`.
3. **Проверка окружения Linux:** `rustc +1.85.0`, `cargo +1.85.0`, `python3`, `openssl`, доступность `docker` daemon; очистка `RUSTFLAGS`/`RUSTDOCFLAGS`/`RUSTC_WRAPPER`/`RUSTC_WORKSPACE_WRAPPER`/`PYTHONOPTIMIZE`/`PYTHONPATH`.
4. **Безопасные входы и артефакты:** workflow не использует `secrets.*`, отключает `persist-credentials`, передаёт параметры через `env:` без подстановки в shell-строку, а wrapper выгружает в `ci-published` только `CI_RUN_MANIFEST.json`, проверенный `RESULT_SUMMARY.json` (<= 64 KiB, без ключа `steps`) и отфильтрованный `functional.stdout.txt` (<= 256 KiB). Приватный временный каталог с `RESULT.json` и stderr/build логами удаляется и не публикуется.

# Genezis-Platform

## Навигация

- **[Дорожная карта разработки: задачи 1–36](ROADMAP.md)** — последовательность, зависимости и ссылки на контракты.
- [Карточки задач](docs/roadmap/TASKS.md) — результат, проверяемый выход и документация для каждого номера.
- [Принятая документация D2](https://github.com/Burn2288/Genezis-Platform/tree/5d1c3262e936c5a2bb3f8cdb1743cee099103842/docs/d2/v2).
- [Независимая приёмка D2](https://github.com/Burn2288/Genezis-Platform/tree/5b4cd341bfb829abb09da851877c41a6587d1d2e/docs/auditor/D2-REAUDIT-2026-11-29).
- [Порядок работы агентов](AGENTS.md).

## Состояние

Документарная база принята: `PASS_FOR_D2_DOCUMENTATION_SCOPE`.
Владелец 2026-11-29 разрешил разработку: `DEVELOPMENT_AUTHORIZED_CONTROLLED_PACKAGES`.

**Первый пакет: [DEV-01 — собираемый каркас Core и статическая конфигурация](docs/development/DEV-01/ENGINEER_PROMPT.txt).**

[Распоряжение о начале разработки](docs/auditor/OWNER_DIRECTIVES/2026-11-29_START_DEVELOPMENT_DEV_01.md) снимает прежнее ожидание команды только в рамках контролируемых пакетов. DEV-01 покрывает подготовительную часть задачи1 и первый проход задачи2. Продуктовые задачи ещё не приняты, достигнутые уровни —NONE. Main, live и deployment не входят в первый проход.

Принятые docs/d2/v2 и их аудиторское заключение сохранены без изменений. Все пять потоков работают лично без дополнительных ИИ. Следующий объём определяет аудитор после единого handoff.

## Каркас Core для DEV-01

Из рабочей ветки DEV-01 с Rust 1.85.0 соберите и проверьте workspace:

```sh
cargo build --workspace --release --locked
cargo test --workspace --locked
./target/release/genezis-core --help
./target/release/genezis-core --version
```

Бинарник поддерживает справку и версию. Для неподдерживаемой команды, включая serve, ожидается код 64. Статический загрузчик проверяется тестами Rust. Достигнутый уровень реализации остаётся NONE.

- [Состав workspace и будущие модули](docs/development/DEV-01/WORKSPACE.md)
- [Чистый проверочный прогон](docs/development/DEV-01/evidence/README.md)

# ADR. Наследуемый Core и целевой Rust workspace

**Статус** — `ACCEPTED_UNDER_OWNER_DELEGATION`
**Автор решения и исполнитель выбора** — `CHIEF_ENGINEER_UNDER_OWNER_DELEGATION`
**Подготовка записи** — Genezis_Platform_Stream 1, D2R1
**Дата UTC** — 2026-11-28
**Полномочие** — [OWNER_DELEGATION.md](../../../auditor/D2-REVIEW-2026-11-28-R1/OWNER_DELEGATION.md), пакет `ea3167e7b4751532341fb3df81c72e1861ae2130`.

**D2R1 · CORE-STRATEGY.** Принят вариант B, целевая спецификация и будущая новая реализация с выборочным повторным использованием. Техническая проверка исторического checkout, реализация, сборка и восстановление runtime относятся к будущей отдельно разрешённой работе. Этот ADR задаёт target для D2 независимо от доступности исторического репозитория.

## Что установлено

| Предмет | Статус | Вывод |
| --- | --- | --- |
| CORE FIRST, Rust modular monolith, MOD-01…10 | ACCEPTED | Структурные границы и последовательность сохраняются для любого пути. |
| Архивный handoff и дополнение | REPORTED_BY_SOURCE для работы этого пакета | Независимый аудитор D1 подтвердил байты, покрытие инвентаря и payload hashes. Такой аудит устанавливает целостность входа. Он не подтверждает, что есть Cargo workspace и восстановимый runtime. |
| Исторический checkout и поздние PR | MISSING_EVIDENCE для этого пакета | Legacy repository в handoff указан приватным. Без собственного read-only checkout закреплённого legacy SHA нельзя сослаться на найденные исходники или перенести доказательства. |
| S1-A | REPORTED_BY_SOURCE | Сообщены четыре std-only in-memory crates `genesis-types`, `genesis-identity`, `genesis-tenant-core`, `genesis-foundation`. Узкая локальная синтетика и старые проверки применимы к своим версиям и scope. |
| S1-B | REPORTED_BY_SOURCE | Сообщён in-process HTTP-подобный сценарий. Из него не следует готовый сетевой API. |
| Telegram P0, proxy, operator, Recover | REPORTED_BY_SOURCE | Handoff связывает с PR #9/#11/#12/#13. Последний Recover сообщает `LTO_RECOVERY_UNSAFE` и отсутствие попыток подтверждения/отправки. Успех доставки, очистка и live pilot остаются NOT_PROVEN. |
| Durable execution, Store, Registry, Mini App | NOT_PROVEN | Доказательства полного исполняемого target отсутствуют. PASS_FOR_D1_CORRECTION_SCOPE относится к документам. |

Исторические ссылки и ограничения принимает source register. Для этого ADR использованы публичные проверенные производные и вердикт re-audit. Факт чтения старого кода или нового выполнения тестов здесь не заявляется. [D1 источники](../../../d1/v2/01_SOURCE_REGISTER.md) · [D1 baseline](../../../d1/v2/02_BASELINE_AND_DECISIONS.md) · [Независимый re-audit](../../../auditor/D1-REAUDIT-2026-11-28-R1/AUDIT_REPORT.md)

## Принятый путь и условия повторного использования

**B. Спроектировать target независимо и при продолжающейся недоступности планировать новую реализацию по принятым контрактам.** При новом разрешённом checkout провести ограниченный read-only triage до продуктовой работы. Использовать отдельными изменениями только code units с подтверждённым происхождением, правом на повторное использование и доказанной совместимостью по результату triage. Принятие D2 не разрешает автоматически ни реализацию, ни копирование.

| Вариант | Условие и решение | Последствия |
| --- | --- | --- |
| A. Продолжить восстановленный старый workspace | Полный разрешённый checkout, зафиксированная цепочка версий, подтверждённые лицензии/секреты и воспроизводимый baseline. Выбирать только после анализа разницы с Core target. | Сохраняет пригодные тесты и практический опыт, но переносит ограничения накопленных интерфейсов. Несовместимые storage/auth/Registry требуют изменения до приёмки Core. |
| B. Новый target с выборочным reuse | Допустим при отсутствующем или частичном checkout. Заимствование каждой подходящей единицы проходит отдельное решение и тестовую границу. | Позволяет специфицировать D2 сейчас, устраняет зависимость от недоступных сигнатур. Возможна повторная работа по областям, уже находившимся в исторических ветках. |
| C. Ожидать доступ и отложить Core | Применимо, если владелец связывает дальнейшее развитие с единственным историческим исходником или запрещает новую реализацию. | Сохраняет вероятность широкого повторного использования. Возникает управляемый блок будущего Core, D2 candidate по другим областям сохраняется. |

Triage после новой авторизации: закрепить repository/ref/tree и доступные тестовые артефакты, зафиксировать gaps; сопоставить нетривиальные типы и сценарии со спецификацией; проверить совместимость licence/dependencies и отсутствие секретов в допустимом контуре; составить матрицу `reusable / adapt / replace / unknown` с доказательством для каждого компонента; перед изменением сверить единицу с принятым критерием повторного использования. Реальную сборку и продуктовые испытания ведёт будущий отдельно уполномоченный handoff. При отсутствии checkout действует B без повторного использования.

## Целевая архитектура сборки

Целевой проект использует Cargo workspace, Rust edition 2024 и одну закреплённую версию stable toolchain, выбранную в согласованном build/runpack после сверки совместимости. Backend target — Linux x86-64, один release artifact на commit и lockfile, с support для `ingress` и `worker` process modes. Начальный deployment profile одного процесса соответствует ограничениям пилота, а разделение процессов по нагрузке не меняет ownership. PostgreSQL single-primary обеспечивает общие транзакции и uniqueness. В app target отсутствуют обязательные отдельный message broker и отдельная БД на модуль. Отложенные эффекты проходят PostgreSQL inbox/outbox через MOD-06. Сетевое I/O выполняется async вне transaction scope.

| Workspace area | Contained in | Responsibility |
| --- | --- | --- |
| Composition root | `apps/core` | Modules startup, pool, HTTP mounted Registry, configured execution roles, health/readiness. |
| Public contract types | `crates/contracts` | Shared scoped ID/envelopes/version/validation/error shape. Source of wire schemas follows Stream 3 policy. |
| Core and transactional support | `crates/runtime` | Dispatcher bootstrap, UnitOfWork, role-specific wiring, storage transaction coordination, scheduler and private ports. |
| Domain and adapter crates | `crates/modules/` | Rust boundaries MOD-01…08 and MOD-10 listed in architecture. Source layout may combine several logical boundaries in a crate if private APIs and ownership persist. |
| Frontend artifact | `apps/mini-app` | MOD-09 UI using named contracts. Delivered after Core. |
| Verification assets | `contract-fixtures/` | Future synthetic integration fixtures to implement the documented vectors. No credentials/live effects by default. |

Роли зависимостей backend: Tokio for async, Axum for HTTP, Serde for DTO, SQLx PostgreSQL implementation, rustls for TLS, tracing for structured redacted events. Конкретные версии, system requirements, migration compatibility and release steps сверяет эксплуатационный пакет. Выбор тянет transaction and recovery protocols Stream 3, эксплуатационную смету Stream 4 и A-58/A-59. Перед работами по Core требуется отдельная команда владельца. [Целевая архитектура](../03_ARCHITECTURE.md)

## Действующий конкретный выбор

Выбрать target-first новую реализацию после отдельной команды разработки. Reuse документов/контрактов, adapt совместимых артефактов только после evidence review; исторический code UNKNOWN до законного checkout, автоматического переноса нет.

## Границы записи

Область — CORE-STRATEGY в согласованном scope. Выбор выполнен по OWNER_DELEGATION ea3167e7b4751532341fb3df81c72e1861ae2130; корректирующая запись 2026-11-28T19:56:30.846976+00:00. Источник нормы и хеши первичных файлов: [SOURCE_REGISTER](../SOURCE_REGISTER.md). Реальные значения deployment inputs проверяются до запуска, принятие дизайна не подменяет их фактическое наличие.

Проверенный исторический source: [docs/d2/v1/02_DECISIONS.md, строка 1](https://github.com/Burn2288/Genezis-Platform/blob/3564b6bc4273e6098aec05bdac487e7b91ca189b/docs/d2/v1/02_DECISIONS.md#L1), SHA-256 `d7ffc319c63b8fc68a20b98f2e0b1029f9add5a1527e9a0892a72d5c8da868ac`. Параметры нового решения выше имеют приоритет в пределах делегации.

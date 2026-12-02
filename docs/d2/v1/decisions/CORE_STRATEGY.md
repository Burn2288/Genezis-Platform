# ADR. Наследуемый Core и целевой Rust workspace

**D2-S1-05 · PROPOSED, материальное решение OPEN.** Владелец выбирает стратегию наследования. Техническая проверка исторического checkout, реализация, сборка и восстановление runtime относятся к будущей отдельно разрешённой работе. Этот ADR задаёт target для D2 независимо от доступности исторического репозитория.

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

## Рекомендуемый путь и условия выбора

**B. Спроектировать target независимо и при продолжающейся недоступности предложить новую реализацию по принятым контрактам.** При новом разрешённом checkout провести ограниченный read-only triage до продуктовой работы. Использовать отдельными изменениями только code units с подтверждённым происхождением, правом на повторное использование и доказанной совместимостью по результату triage. Принятие D2 не разрешает автоматически ни реализацию, ни копирование.

| Вариант | Условие и решение | Последствия |
| --- | --- | --- |
| A. Продолжить восстановленный старый workspace | Полный разрешённый checkout, зафиксированная цепочка версий, подтверждённые лицензии/секреты и воспроизводимый baseline. Выбирать только после анализа разницы с Core target. | Сохраняет пригодные тесты и практический опыт, но переносит ограничения накопленных интерфейсов. Несовместимые storage/auth/Registry требуют изменения до приёмки Core. |
| B. Новый target с выборочным reuse | Допустим при отсутствующем или частичном checkout. Заимствование каждой подходящей единицы проходит отдельное решение и тестовую границу. | Позволяет специфицировать D2 сейчас, устраняет зависимость от недоступных сигнатур. Возможна повторная работа по областям, уже находившимся в исторических ветках. |
| C. Ожидать доступ и отложить Core | Применимо, если владелец связывает дальнейшее развитие с единственным историческим исходником или запрещает новую реализацию. | Сохраняет вероятность широкого повторного использования. Возникает управляемый блок будущего Core, D2 candidate по другим областям сохраняется. |

Triage после новой авторизации: закрепить repository/ref/tree и доступные тестовые артефакты, зафиксировать gaps; сопоставить нетривиальные типы и сценарии со спецификацией; проверить совместимость licence/dependencies и отсутствие секретов в допустимом контуре; составить матрицу `reusable / adapt / replace / unknown` с доказательством для каждого компонента; перед изменением согласовать стратегию. Реальную сборку и продуктовые испытания ведёт будущий отдельно уполномоченный handoff. Если checkout не получен, явный выбор B/C остаётся у владельца.

## Конкретный build candidate

Кандидат использует Cargo workspace, Rust edition 2024 и одну закреплённую версию stable toolchain, выбранную в согласованном build/runpack после сверки совместимости. Backend target — Linux x86-64, один release artifact на commit и lockfile, с support для `ingress` и `worker` process modes. Начальный deployment profile одного процесса соответствует ограничениям пилота, а разделение процессов по нагрузке не меняет ownership. PostgreSQL single-primary обеспечивает общие транзакции и uniqueness. В app target отсутствуют обязательные отдельный message broker и отдельная БД на модуль. Отложенные эффекты проходят PostgreSQL inbox/outbox через MOD-06. Сетевое I/O выполняется async вне transaction scope.

| Workspace area | Contained in | Proposed responsibility |
| --- | --- | --- |
| Composition root | `apps/core` | Modules startup, pool, HTTP mounted Registry, configured execution roles, health/readiness. |
| Public contract types | `crates/contracts` | Shared scoped ID/envelopes/version/validation/error shape. Source of wire schemas follows Stream 3 policy. |
| Core and transactional support | `crates/runtime` | Dispatcher bootstrap, UnitOfWork, role-specific wiring, storage transaction coordination, scheduler and private ports. |
| Domain and adapter crates | `crates/modules/` | Rust boundaries MOD-01…08 and MOD-10 listed in architecture. Source layout may combine several logical boundaries in a crate if private APIs and ownership persist. |
| Frontend artifact | `apps/mini-app` | MOD-09 UI using named contracts. Delivered after Core. |
| Verification assets | `contract-fixtures/` | Future synthetic integration fixtures to implement the documented vectors. No credentials/live effects by default. |

Предлагаемые backend dependency roles: Tokio for async, Axum for HTTP, Serde for DTO, SQLx PostgreSQL implementation, rustls for TLS, tracing for structured redacted events. Конкретные версии, system requirements, migration compatibility and release steps сверяет эксплуатационный пакет. Выбор тянет transaction and recovery protocols Stream 3, эксплуатационную смету Stream 4 и A-58/A-59. Рубеж решения владельца — до будущей авторизации работ по Core и до финальных 100% документации при материальном OPEN. [Архитектурный кандидат](../03_ARCHITECTURE.md)

# GENEZIS-Platform — MASTER CONTEXT

Экспорт владельца CODEX → ANTIGRAVITY MIGRATION-01, 2026-12-05, Europe/Kiev. **CODEX_CONTEXT_EXPORT_READY. DEV-21=NOT_STARTED.** Этот пакет переносит контекст, не запускает разработку. Продуктовый код, main и прежние рабочие копии не меняются; новых runtime-прогонов и потоков нет. Все пять прежних инженерных потоков подтверждены IDLE через метаданные клиента.

## С чего начать

1. Этот файл → [IMPLEMENTATION_STATE](IMPLEMENTATION_STATE.md) → [ENVIRONMENT](ENVIRONMENT.md).
2. [SWARM_CONTEXT](SWARM_CONTEXT.md) и [LESSONS_LEARNED](LESSONS_LEARNED.md).
3. [BOOTSTRAP](BOOTSTRAP.md): только восстановление контекста и минимальные read-only проверки.
4. [NEXT_TASK](NEXT_TASK.md): архив полного ранее выданного DEV-21 и его зависимости. Новая миграционная директива имеет приоритет: DEV-21 сейчас не выполнять; новое назначение/подтверждение передаст Главный аудитор после восстановления нового клиента.

## Назначение продукта

GENEZIS-Platform — платформа управления Telegram-сообществами с собственным Core: идентичность, сессии, полномочия, команда проекта, подключаемые владельцем боты (BYOB), события и наблюдаемые факты, правила модерации, причинные бюджеты, исполнение мер и поддержка. Долгосрочный пользовательский интерфейс — Mini App; отдельные эксплуатационные операции имеют самостоятельный OP-контур. Полный каталог функций и зависимости — [ROADMAP](../../../ROADMAP.md), [карточки задач](../../roadmap/TASKS.md), frozen D2.

Номера DEV — инженерные пакеты, а не тождественные номера задач roadmap: DEV-19 соответствует задаче14, DEV-20 задаче15, DEV-21 задаче16. Число принятых пакетов не является измеренной долей готовности GUI/продукта.

## Не потерять текущую цепочку

| Объект | Точная ревизия |
|---|---|
| Репозиторий | https://github.com/Burn2288/Genezis-Platform |
| Удалённый main, DEV-01–18 CLOSED_MERGED | `77fd56309a22e07ee6363128e3b69d2c8b1195ee`, tree `e6551e070e509be009301e7bb89565f1ffffc8b3` |
| Принятый DEV-19 | `78eb9f3a59715ea2e70fea8df79f61d66830c009`, tree `7f4385d2854b8fea8053949d252cbf171375895e` |
| Последняя принятая накопленная поставка DEV-20 | `7ed9f89ba58b6977d9866da4ae598e49fc7a2326`, tree `8313585fd93a31891949f78bbbeff124b45164d4` |
| Выполненный Source DEV-20 | `7cba6652e12bef46c501d23a1a0e4afce9a57a45`, tree `f95c9ab8cd1551dc250ac23963fe36d8d8ba1c0a` |
| Frozen D2 | commit `5d1c3262e936c5a2bb3f8cdb1743cee099103842`; subtree `docs/d2/v2` = `edc8f929ceea476e7a3a269e6417b69d10247f5f` |
| Ветка экспорта | `handover/codex-to-antigravity-2026-12-05`, документарный потомок DEV-20 |

**Не начинать от старого main с потерей DEV-19–20.** Main пока не содержит эти два пакета. Следующий накопленный рубеж merge — DEV-24; текущее поручение не разрешает merge. Точный commit/tree самого экспорта сообщаются владельцу после публикации, без self-SHA в документах.

## Архитектура и стек

Rust workspace: `apps/core`, `crates/contracts`, `crates/runtime`; edition2024, pinned Rust1.85.0, Cargo.lock. Core CLI выполняет проверку установленного release и последовательность startup prerequisites. Наличие `serve` **не означает готовый HTTP-сервер**: listeners/application admission/readiness ещё не реализованы, без настоящего provisioning остаётся NOT_READY.

Contracts: закрытые serde-схемы, OpaqueId и точные логические положительные целые. Runtime: config/release authorization/целостность/Linux FD snapshot → secret resolver/effective config/snapshot lifecycle → PostgreSQL → owned UOW → Registry/Dispatcher/current policy → Identity/Session/MFA/Authority → project_team/BYOB → Inbox → Outbox → rules → rule_automation → support_tickets.

Ключевые зависимости: serde/serde_json с raw_value, num-bigint, Ed25519, SHA256/HMAC, RFC8785 canonicalization, rustix, sqlx0.8.3, rustls, tokio, chrono. Локальные patches `vendor/sqlx-core` и `vendor/sqlx-postgres` — часть принятого источника; не удалять и не обновлять зависимости ради переноса. Точные версии в Cargo.toml/Cargo.lock.

Один PostgreSQL transaction domain. Синтетические функциональные домены сохраняются в существующем locked `MfaState` с `serde(default)` для новых полей, через существующие UOW/audit/receipt. Это ограниченная тестовая агрегатная проекция, не завершённая физическая промышленная схема всех сущностей D2. Не создавать параллельный auth/PG subsystem.

## Обязательные правила

- Приоритетная политика: [FUNCTIONAL_TEST_FIRST_BUILD](../../auditor/OWNER_DIRECTIVES/2026-12-04_FUNCTIONAL_TEST_FIRST_BUILD.md). Цель — первый целостный функциональный тестовый продукт. Согласованный функциональный охват сохраняется, глубина STANDARD/HIGH_PRODUCTION не добавляется автоматически.
- Историческая Codex-схема — ROOT и пять самостоятельных потоков, сейчас все пять IDLE. Последующее прямое распоряжение владельца для Antigravity: **Swarm из 10 самостоятельных потоков, без субагентов у потоков**. Оно заменяет прежний лимит пяти для нового клиента; потоки работают лично, без скрытых AI workers/reviewers. Распределение десяти потоков ещё не назначено, конфигурация клиента не проверена; экспорт не запускает ни старые, ни новые потоки.
- Один физический файл — один редактор. ROOT назначает владение до работы, согласует реальные API/имена, интегрирует и отвечает за один handoff. GitHub — единственный мост артефактов.
- Повторно использовать принятые компоненты. Не ослаблять старые assertions/criteria/guards ради PASS. Не переписывать FAILED/CANCELLED/PARTIAL в успешные; исходная попытка и адресная коррекция остаются отдельно.
- Различать выполненный Source, результаты, итоговый документарный candidate, audit и main. Source публикуется до исполнения; после выполненного Source допускаются только оговорённые документы, иначе применимость затронутых результатов нужно пересмотреть.
- FUNCTIONAL_TEST: один связный минимальный сценарий и один фактический независимый Главный аудитор; S5 — инженерная квалификация, не независимый аудит. `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, а не PASS. Не повторять неизменённые проверки без предметной причины.
- Current verified Session/actor/scope/grant/epochs обязательны; роль, строка UID, HTTP-флаг или сохранённый snapshot не создают authority. Role defaults EMPTY. Не выдавать синтетический fixture за production authority.
- CommitReceipt освобождает закрытое действие только после соответствующего kernel commit. SQL-транзакция не охватывает внешний executor. UNKNOWN — не успех/отказ и не разрешение resend; отменять можно только достоверно unsent.
- Никогда не передавать реальные секреты, cookies, ключи, DB/MAC значения или закрытые traces. Никаких reset --hard/clean/force push/удаления worktrees. Без реального Telegram, production и публичного deployment.

## Текущее состояние и аудит

DEV-01–18 приняты и merged; DEV-19–20 приняты, накоплены над main. DEV-20: [HANDOFF](../../development/DEV-20/HANDOFF.md), [независимый PASS](https://github.com/Burn2288/Genezis-Platform/blob/ffd0f1f8921a3d02820355ebb29256e0cdbd3f99/docs/auditor/DEV-20-FUNCTIONAL-TEST-2026-12-05/AUDIT_REPORT.md). Последний runtime:10/10, build/test/runner0/0/0, тело5.97s, runner64.127s, cleanup=true; первая ошибка SUPPORT_REGISTRY сохранена. Аудитор самостоятельно runtime не повторял, полный локальный trace не проверял.

Действующий независимый чат — «Аудитор Genezis_Platform 7». Он формирует bounded задания, принимает точный кандидат и публикует своё заключение в отдельной GitHub-ветке. ROOT не назначает себе PASS и не заменяет владельца. Отчёт передаётся кратко: exact Source/tree и final commit/tree, actual результаты, имитации/ограничения, ссылки. Аудиторские ответы не разрешают автоматически следующий DEV вопреки текущей директиве владельца.

Старый README всё ещё называет DEV-04 активным; DEV-07 HANDOFF/RESULT и некоторые другие файлы — промежуточные снимки. Утверждение в таком снимке «не принято/следующий DEV запрещён» не отменяет последующую фактическую приёмку и директиву. История не редактируется задним числом; использовать последние scoped verdict/addendum и этот экспорт.

Четыре отложенных пункта сохраняются без PASS: F14-01/F14-02/F17-02 → LATER_FUNCTIONAL_TEST, F17-01 → STANDARD. Исторический OPEN в DEV-18 audit/AUDIT_RECORD снят для merge последующей [GATE_CORRECTION](../../auditor/DEV-13-18_FINAL_MERGE/GATE_CORRECTION_2026-12-04.md), не новым вторым аудитом.

`production_ready=false`; `achieved_level=NONE`. Тестовые CLI/HTTP-примеры и конечные synthetic providers работают в своём scope. Полный Mini App, самостоятельный OP_CASE, live providers, промышленная устойчивость и весь продукт ещё не завершены.

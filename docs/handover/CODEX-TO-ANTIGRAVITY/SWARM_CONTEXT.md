# История пяти потоков Codex и новый Swarm Antigravity из 10 потоков

## Приоритетное изменение владельца для Antigravity

Последующее прямое распоряжение владельца при завершении экспорта: **для Antigravity будет использоваться Swarm из 10 самостоятельных потоков, без субагентов у потоков**. Каждый поток выполняет свою работу лично. ROOT координирует владение файлами, интерфейсы и интеграцию. Разбиение ответственности S1–S10 ещё не утверждено: не выдумывать его по прежним пяти ролям и не создавать новые потоки во время экспорта. Исторический запрет шестого потока заменён для новой схемы этим распоряжением; запрет вложенных агентов сохраняется. Пять прежних Codex-потоков остаются IDLE.

На экспорт 2026-12-05 все пять прежних потоков прочитаны через client metadata и находятся IDLE. Новых инженерных потоков/субагентов не создавалось и не запускалось. Миграция не поручается потокам: документы собирает ROOT.

## Реальная организация

ROOT — главный инженер: получает полное поручение владельца/Главного аудитора, выбирает bounded реализацию, назначает физическое владение, согласует реальные API, интегрирует, фиксирует Source перед run, формирует один handoff. S5 — инженерный тестировщик, не независимый аудитор. Главный аудитор — отдельный существующий чат/автор scoped заключения.

Прежние Codex thread IDs — справочные адреса истории, не секреты и не переносимые AI-процессы/authority:

| Поток / точное имя | Thread ID | Последняя функция DEV20 |
|---|---|---|
| Genezis_Platform_Stream 1 | `6b09de0f-9c64-83ed-b293-91d7b7436047` | canonical model/store/create |
| Genezis_Platform_Stream 2 | `6b09df4a-ced4-83eb-8ee3-346b45201072` | capabilities/current guards/read/messages |
| Genezis_Platform_Stream 3 | `6b09df8f-bdec-83ed-94b8-b8a858f44078` | lifecycle::apply |
| Genezis_Platform_Stream 4 | `6b09dfa8-96d0-83eb-bb63-c471c6eae077` | providers/hours/service/Registry/gateway/CLI |
| Genezis_Platform_Stream 5 | `6b09dff6-1da8-83ed-924c-d4fe64b7e064` | one connected target/runner/results |
| Аудитор Genezis_Platform 7 | `6b117627-3910-83ed-bc58-866912ad3adb` | независимый bounded audit, последующие назначения |

У всех прежних engineering threads host durable/cwd `/workspace`. ROOT работал на Windows в актуальном linked checkout. Их UI/status/cursor API — прежний Codex client, не доказанная возможность Antigravity. Для нового клиента действует схема из10 потоков выше; перенос истории не означает перенос работающих процессов или уже настроенный Swarm. В текущей миграции новые контексты не создавать. Возможность восстановления истории новый инженер фиксирует отдельно как факт/блокер.

## Фактическое владение DEV20

| Редактор | Файлы/граница | Последний checkpoint |
|---|---|---|
| ROOT | ENGINEER_PROMPT/WORK/AGENTS, runtime/lib.rs, интеграция, HANDOFF | accepted `7ed9f89ba58b6977d9866da4ae598e49fc7a2326` |
| S1 | support_tickets/model.rs, store.rs, create.rs | `06b98312fed3a236d8e33379c4d42b4113038e52` |
| S2 | support_tickets/policy.rs/read.rs/messages.rs; необходимое authority/model.rs | `1ad146a6eab1e862eff89bc7dfe6ef448daac52c` |
| S3 | support_tickets/lifecycle.rs | `c462f87997d1a600cc29585bdf9f54cdbb94ef65` |
| S4 | остальные support files, command_dispatch/support.rs и необходимые gateway/demo/Registry bridges, mfa/mod.rs, новый example; явное расширение только NEW FIRST_OWNER producer | `7f1924d0adaf22d71ffd30807ccb9a5eafb0dd37` |
| S5 | tests/dev20_functional.rs, DEV20 runner, stream5 notes/results | compile branch `110aa7081cc65239d132b2a5d5546d52bde1d2a8`; runtime result delivery `fb0197c6d7cf8a09e1628bc1eb42001f4a537e23` |

Ветки `dev/dev-20-stream-1`…`-5` и `dev/dev-20-support-tickets`. Итоговый accepted ROOT уже содержит весь нужный продукт; не собирать проект заново из промежуточных веток. S5 result delivery может быть в отдельной final-run ветке — fetch точного SHA надёжнее догадки об имени branch.

Владение **назначается заново на каждый DEV** по его заданию. Например DEV18: S1 schema, S2 evaluator, S3 budgets, S4 service/CLI, S5 run; DEV19: S1 causal data, S2 ledger, S3 evaluator/Outbox bridge, S4 kill/gateway, S5 run. Не считать, что S2 навсегда owns authority или S4 может менять любой файл.

## Порядок интеграции

1. Прочитать актуальные owner directives и задание целиком; опубликовать его в GitHub, назначить один редактор на файл до параллельной работы.
2. Рано опубликовать реальные canonical types/functions/result shapes. Не писать конкурирующие DTO/helper/policy из-за отсутствующего интерфейса; зависимости явно назвать.
3. Каждый поток лично завершает свой крупный связный результат; нужный compiler/scripts допустим, другие AI workers запрещены. Блокер не повод держать готовые потоки занятыми искусственной работой.
4. ROOT fetch точных published SHA, интегрирует физически раздельные изменения. Предпочитать нормальные merges без force. При разных импортированных копиях peer files выбирать **точный актуальный blob единственного владельца**, не придумывать третий вариант и не откатывать его guard. Затем передать новый общий SHA потребителям.
5. Не повторять compile на незавершённых skeleton API. После реального peer code — необходимые target/CLI/default checks, без полной истории.
6. ROOT публикует exact Source+tree; S5 checkout clean этого Source и один bounded runner. Runner сам делает fresh locked build и одно тело. Исходники/fixtures/expectations во время run не меняются.
7. Результаты — отдельный docs-only потомок Source. Root сверяет diff, читает safe summary/actual stdout, формирует один brief HANDOFF. Фактический FAIL сохраняется; только адресный fix и необходимое подтверждение того же сценария.
8. Один Главный аудитор получает точный final candidate/tree/Source/tree/результаты/ограничения и публикует свой scoped verdict. Нет самоприсвоенного PASS или Audit2 для FUNCTIONAL_TEST. Main изменяется только на разрешённом рубеже/точном owner-approved candidate.

GitHub — мост результатов. Локальные файлы разных cloud sessions не считаются shared filesystem. Сообщение «готово» без actual source/function/commit не интегрируется как завершённое. Отправка задачи в active Codex turn могла вернуть `turn already active`; это **не доставка**. После IDLE отправлялось конкретное продолжение, не создавалась новая сессия. wait_threads иногда возвращал только первый завершённый target: сохранять cursor каждого отдельно и проверять оставшиеся статусы, не терять их.

## Накопленные особенности, полезные преемнику

- **S1** рано фиксирует общие model/data/store. Реальные имена canonical fields имеют приоритет над прежним interface note: DEV19 `Evaluation.initiator`, не authority. S1 helper `store::mutate(... -> Change)` должен переиспользоваться всеми writers, не копироваться.
- **S2** отвечает за current grants/visibility, а не переходы. Для DEV20 eleven actions SESSION, role defaults EMPTY; error type и staff_available должны совпадать у всех потребителей. Были промежуточные переименования availability API и отдельный PolicyError без совместимого MfaError — решены совместным source, не новым auth engine.
- **S3** собирает переходы/whole-plan bridge по actual model+guards. DEV19 ошибочное MfaState.outbox заменено на существующее effect_outbox. В DEV20 один turn завершился общим ответом без callable lifecycle::apply; ROOT обнаружил это по Git, возобновил **тот же** поток с конкретными входами, затем получен compiled c462f879. Проверять результат, не только флаг completed/процент.
- **S4** owns многие integration seams: Registry identity/required policy/handler/ports, current Session gateway, same UOW, demo. Compile не гарантирует, что реальный Registry constructor примет descriptor — DEV20 понадобилась точная identity+policy коррекция и narrow constructor check. S4 не вправе чинить peer policy/model как обход.
- **S5** поддерживает TLS-PG/private runner, genuine actor flows, static route/kind diagnostics и source pinning. DEV19 выявлен старый output16KiB при multi-effect list; DEV20 — SUPPORT_REGISTRY до сценария. Для ticket-only DEV20 runner убрано нерелевантное требование bot-token intake, но реальные DB/MAC/captured surfaces продолжают сканироваться. Старые DEV19 tests не ослаблялись.
- **ROOT** должен держать общий critical path коротким: не изобретать дополнительные квалификации, не заставлять idle потоки писать лишние отчёты, не ждать «вечного active» без проверки actual code. Промежуточный progress — отдельные S1–S5 и weighted общий, не новый продуктовый PASS.

Прежние веса DEV20:25/25/25/10/15; DEV19:25/25/20/15/15. В archived DEV21 другие веса — брать из задания, а не переносить старые. В миграции эти engineering weights не используются: implementation не идёт, DEV21=0%.

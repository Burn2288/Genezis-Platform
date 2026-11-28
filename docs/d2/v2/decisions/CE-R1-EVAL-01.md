# CE-R1-EVAL-01: резерв вычислений перед оценкой

Статус: `ACCEPTED_UNDER_OWNER_DELEGATION`. Автор и исполнитель выбора: `CHIEF_ENGINEER_UNDER_OWNER_DELEGATION`. Дата: 2026-11-28 UTC. Полномочие: [OWNER_DELEGATION](https://github.com/Burn2288/Genezis-Platform/blob/ea3167e7b4751532341fb3df81c72e1861ae2130/docs/auditor/D2-REVIEW-2026-11-28-R1/OWNER_DELEGATION.md). Основание: D2-A05 и первичные SEC-06/RULE-BOUND-01, сохраняющие конечный общий causal budget.

## Варианты и выбор

Рассмотрены локальное вычисление с последующим учётом actual cost и предварительное durable резервирование верхнего предела. Первый вариант присутствовал в раннем S3 `a59c7f980ec550147647bdef509dbd779c8259a9`. При сбое до receipt он допускает повтор фактически выполненных вычислений без сохранённого debit. Учёт capped actual cost после уже выполненного CPU не ограничивает суммарную работу параллельных и повторных исполнителей причинного root.

Выбран предварительный резерв compute upper bound с уникальной evaluation identity и fenced completion. Резерв action/generated-event units производится для целого допустимого плана после вычисления в одной транзакции с plan/outbox. Это разные стадии одного протокола, а не две альтернативные нормы.

## Нормативный алгоритм

1. До запуска interpreter проверить текущие authority, input/rule version, root state/depth/expiry и уникальный evaluation key `(tenant_id,rule_version_id,event_id,mode)`. Сопоставить input digest. Существующий terminal key возвращает разрешённый receipt; active key не запускает второго evaluator. PREVIEW отдельный локальный режим и не создаёт runtime root/reservation/outbox.
2. Для EXECUTE атомарно заблокировать root и создать evaluation/reservation с lease/fence. Зарезервировать верхний предел вычислений —10000units текущего профиля — из общей квоты100000units. Если свободной квоты недостаточно, записать terminal STOPPED с причиной COMPUTE_BUDGET и нулевой работой; interpreter не запускается. В следующей ревизии более точный меньший bound допустим только как доказанный versioned static bound, а не клиентская оценка.
3. Исполнитель может использовать только выданный резерв и соблюдает текущие пределы10ms/1MiB/10000units. Lease expiry не даёт права одновременно запустить повтор с тем же key. Устаревший fence не может опубликовать plan.
4. При доказанном штатном завершении атомарно проверить текущий fence, authority/kill/rule epochs и root; перевести compute hold в measured debit и освободить только доказанно неиспользованный остаток. MATCH допускает лишь целый план в пределах action8/generated-events32 на root: записать terminal evaluation/reservation, plan/items, уникальные correlations и outbox в одном commit. При отказе whole-plan quota, NO_MATCH либо STOPPED сохраняются compute debit и terminal receipt, но action/event allocation и plan/outbox отсутствуют. Никакого частичного выпуска.
5. После сбоя при существующем compute hold, когда исполнение/actual cost достоверно неизвестны, reconciler консервативно списывает весь зарезервированный upper bound и закрывает evaluation STOPPED с recovery reason. Такой key автоматически не вычисляется заново. Запоздалое завершение старого worker отбрасывается по fence/terminal state. Отсутствие heartbeat или истечение lease само по себе не доказывает нулевой расход и не разрешает refund.
6. После terminal commit crash возвращает сохранённый outcome и не создаёт повторных plan/items/Operations. Доказанные независимые действия и возможные внешние отправки никогда не считаются refundable compute orphan. GC сохраняет dedup/closed-root/control markers через replay/backup horizons и все unresolved descendants; поздний event без достаточной causal evidence карантинируется, а не получает новый бюджет.

## Следствия и проверка

При неизвестном результате сбоя может быть потеряна возможность автоматического завершения конкретной evaluation даже если CPU фактически не запускался. Это явная цена конечного общего бюджета; безопасный STOPPED видим в диагностике. Новая ручная оценка требует отдельного разрешённого намерения и текущего остатка квоты, не обхода старого key.

S3 задаёт физические поля held/debited amounts, reservation/evaluation states, lease/fence, unique keys, writers, DDL, constraints и exact atomic sets. S4 задаёт interpreter/causality semantics и security review. S1 синхронизирует архитектуру и parameter references, S2 — видимый STOPPED/recovery, S5 — полные fixtures и независимый документарный walkthrough. Все зависящие нормы должны буквально описывать этот же алгоритм; ранний compute-before-reserve остаётся только в историческом срезе.

Обязательные конечные случаи: одновременная борьба за последний резерв; duplicate active/terminal key; crash до reserve commit, после reserve до compute, во время compute, после compute до commit и после terminal commit; stale-fence completion; NO_MATCH/STOPPED; недостаток whole-plan quota; root GC/late replay. Проверка схем не заменяет эти причинные связи. Runtime/live `NOT_RUN`, реализация не разрешена.

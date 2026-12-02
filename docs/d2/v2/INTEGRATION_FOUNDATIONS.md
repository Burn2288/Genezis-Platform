# D2-CORRECTION-R1: общие основания интеграции

Статус решений: `ACCEPTED_UNDER_OWNER_DELEGATION`. Статус комплекта: `INTEGRATION_IN_PROGRESS`, не итоговая приёмка. Дата: 2026-11-28 UTC. Автор: `CHIEF_ENGINEER_UNDER_OWNER_DELEGATION`. Этот файл сохраняет общие ограничения интеграции; полные действующие варианты и параметры находятся в [реестре решений](02_DECISIONS.md), специальных CE-R1 ADR и предметных главах. Ранняя редакция `DRAFT_INTERFACES_FOR_CROSS_REVIEW` сохранена в Git history и не действует как параллельный кандидат. В частности, compute precharge определён CE-R1-EVAL-01, первый фактор — CE-R1-AUTH-01/02, custody — CE-R1-CUSTODY-01. Наличие этих решений не означает закрытия найденных расхождений в их реализации документами.

Основание полномочий: [OWNER_DELEGATION](https://github.com/Burn2288/Genezis-Platform/blob/ea3167e7b4751532341fb3df81c72e1861ae2130/docs/auditor/D2-REVIEW-2026-11-28-R1/OWNER_DELEGATION.md). Предмет коррекции: `3564b6bc4273e6098aec05bdac487e7b91ca189b`. Прежние нормы сохранены в `docs/d2/v1`; действующий исправленный комплект собирается в `docs/d2/v2` на ветке `docs/d2-correction-r1`.

## Принятый операционный выбор CE-R1-OPS-01

Статус: `ACCEPTED_UNDER_OWNER_DELEGATION`. Выбран рекомендуемый согласованный режим из прежнего DESIGN_CANDIDATE и OWNER_DECISION_PACKET: ежедневная зашифрованная резервная копия в 00:00 UTC, rolling retention 30 суток, целевой RPO 24 часа. Окно поддержки — понедельник–пятница, 07:00 включительно–15:00 исключительно, UTC; праздничных исключений в базовом профиле нет. RTO — четыре рабочих часа в этом окне, отсчитываемые от регистрации инцидента; вне окна счётчик приостанавливается. Это проектная цель будущей эксплуатации, не измеренный SLA. Фактическое отсутствие назначенного доступного оператора отображается отдельно и не скрывается расписанием.

Альтернатива hourly/RPO1h и 10:00–18:00 local отклонена как текущий профиль: она противоречит выбранному совместному кандидату и увеличивает обязательства и стоимость исходного дневного режима. История альтернатив сохраняется только по ссылкам на v1. Риск выбора — до 24 часов допустимой потери и увеличение elapsed recovery вне окна; он должен быть видим в UX, runbooks, предупреждениях и критериях. S1 фиксирует полную индивидуальную decision record, S4 — единственный машинный parameter registry и бюджетные предпосылки, S2 — проекции, S5 — граничные проверки. Никакая инфраструктура этим решением не приобретается.

## Обязательные интерфейсные основания

Эти направления ограничивают разработку исправленной спецификации; точные DTO, ключи, writers и транзакции публикуют ответственные потоки и проверяют соседи. Само это направление не заменяет полного контракта.

| Область | Выбранное направление | Владелец точного контракта | Обязательные рецензенты |
| --- | --- | --- | --- |
| Первичный фактор | Типизированный, ограниченный целью и субъектом, одноразовый bootstrap admission после независимого подтверждения контроля; normal-add и recovery отдельны; все промежуточные доказательства durable | S4 семантика; S3 запись/API | S2, S5 |
| Proof | Дискриминированный `LOCAL_MUTATION` / `EXTERNAL_OPERATION` binding; локальная мутация имеет durable receipt, без фиктивного Telegram Operation | S3 storage/API; S4 security | S2, S5 |
| Состояния | Proof `ACTIVE/BOUND/EXPIRED/REVOKED`; enrollment `PENDING/VERIFIED/EXPIRED/REVOKED`; отключённый BotBinding `DISABLED`; migration plan создаёт `DRAFT`. Projection aliases только явно и вне stored enum | S3 | S2, S4, S5 |
| Privacy | Единый дискриминированный tenant/global-owner scope, exact-scope/revision/generation/sealed manifest; `RESTORE` входит в канонический consumer/ACK enum | S3 | S4, S5 |
| Delivery/evaluation | Durable per-consumer applications, unique event/rule/version/mode evaluation, explicit reservations/leases/commit evidence; S3/S4 выбирают один атомарный алгоритм с bounded compute и action budgets, включая STOPPED/NO_MATCH | S3 storage; S4 algorithm | S5 |
| Anti-flood | Отдельный bounded authoritative detector выдаёт типизированный факт в RuleSpec через общий авторизованный intent path; message identity отлична от текста | S4 algorithm/schema; S3 storage/protocol | S2, S5 |
| Initial spaces | Versioned policy и readback; onboarding замораживает конкретную revision; изменение defaults само не меняет прежние grants | S3 | S2, S4, S5 |
| Migration | Durable aggregate, ограниченный observed cohort snapshot с честной coverage, progress/cursor; lifecycle plan/start/pause/resume/finish/cancel/expiry, отдельные уже отправленные Operations | S3 | S2, S4, S5 |
| Build/run | Однозначный документарный backend + Mini App build/config/start/migration/health/rollback контракт; будущие lock digests не выдумываются | S4; S1 artifact architecture | S3, S5 |

## Границы поставки

Все 105 принятых продуктовых позиций сохраняются с полной смысловой трассой. Типизированные deployment inputs описывают реальные имена назначенных лиц, домены, credentials, приобретённого провайдера и измеренные значения; они не подменяются вымышленными фактами и не становятся бессрочными архитектурными OPEN. Недоступный исторический Core не объявляется восстановленным.

Ветви потоков `docs/d2-r1-stream-1` … `docs/d2-r1-stream-5` публикуют только проверенные обезличенные документы. У каждого изменённого payload должны быть просмотр содержания, проверка чувствительных значений, точный hash/tree и назначение; технические ограничения не обходятся. Главный инженер интегрирует их в одну ветку и один SHA после перекрёстной проверки. Сводка процессов содержит реальные IDs и статусы, не обещание вместимости 36 агентов.

Product implementation, runtime/live, deployment, расходы и merge в main не разрешены. `achieved_level=NONE`. Итоговый кандидат может получить только `READY_FOR_D2_REAUDIT`; независимый PASS принадлежит аудитору. После окончательной независимой приёмки — `DOCUMENTATION_FROZEN_WAITING_OWNER_DEVELOPMENT_COMMAND`.

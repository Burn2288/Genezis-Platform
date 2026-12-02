# CE-R1-AUTH-02: первый фактор приглашённого привилегированного субъекта

Статус: `ACCEPTED_UNDER_OWNER_DELEGATION`. Автор и исполнитель: `CHIEF_ENGINEER_UNDER_OWNER_DELEGATION`. Дата: 2026-11-28 UTC. Полномочие: [OWNER_DELEGATION](https://github.com/Burn2288/Genezis-Platform/blob/ea3167e7b4751532341fb3df81c72e1861ae2130/docs/auditor/D2-REVIEW-2026-11-28-R1/OWNER_DELEGATION.md). Основание: D2-A01, принятые team/delegation/owner-transfer функции, контрпример CE-R1-15 и [рецензия S2](https://github.com/Burn2288/Genezis-Platform/tree/a48ef754938bd25a6d137c8aa09b6fc95e9bbdcd/docs/d2/v2/evidence/streams/stream-2).

## Контрпример и варианты

В существующем ACTIVE tenant новый приглашённый Admin/Moderator или адресат owner transfer может ещё не иметь фактора. INITIAL_OWNER permit требует STAGED проекта; ADDITIONAL требует уже существующего proof; recovery не является первым enrollment. Поэтому положительная трасса, заранее предполагающая готовый factor получателя, не закрывает начало принятого пользовательского пути.

Выбран отдельный ограниченный допуск `INVITED_FIRST_FACTOR` от действующего адресованного TeamInvitation либо OwnerTransfer. Ожидание готового фактора без способа его получить отклонено как незамкнутый контракт. Фиктивные recovery и STAGED проекты отклонены как неправильное использование чужих lifecycle. Общий session-only bypass для произвольного privileged enrollment также не выбран.

## Выбранные предикаты

- Получатель имеет проверенную собственную session/audience и не имеет подходящего ACTIVE фактора. Source — реальный INVITED TeamInvitation либо PENDING_ACCEPTANCE OwnerTransfer, адресованный именно этому субъекту.
- Issuer сохраняет текущие полномочия, ownership/delegation epoch и strong assurance исходного приглашения; обязательные owner-specific independent approvals проверены отдельно. Приглашение не становится самоудостоверяющим клиентским JWT или произвольным nominee ID.
- Permit связывает subject, audience, tenant/project, tagged source kind, source ID/version, issuer identity/epoch, approvals и срок. TTL не более300s и не позже expiry исходного приглашения/transfer/обязательных approvals. Одновременно допускается только один живой permit/enrollment для выбранного источника и субъекта.
- Permit позволяет только регистрацию первого фактора. Он не активирует роль, tenant, transfer, OP identity/JIT или внешний эффект. После VERIFIED фактора пользователь получает fresh proof и отдельно выполняет обычный guarded accept/action/transfer.
- Issue, enrollment begin и factor completion проверяют актуальные source state/version, issuer epoch, expiry/revoke и адресата. Перевыпуск старого source не даёт обойти revoke. При racing consume создаётся один enrollment/factor; same-key replay возвращает видимый исход, другой key не потребляет тот же permit повторно.
- Если source отозван до completion, завершение по этому допуску отклоняется. Если личный factor уже законно создан, последующий revoke приглашения закрывает tenant action/accept, но не удаляет независимый личный factor. Нормальное добавление фактора по существующему proof и lost-all recovery сохраняют свои отдельные условия.

Первый owner продолжает использовать [CE-R1-AUTH-01](CE-R1-AUTH-01.md); для него не требуется фиктивное приглашение от ещё не существующего владельца. Tenant owner не получает права этим механизмом выдавать platform OP capabilities. Обычные member/profile функции не начинают требовать MFA только из-за добавления этого привилегированного пути.

## Артефакты и конечная проверка

S3 задаёт точные tagged API branches в существующих child IDs, физические source references без фиктивного nomination_id, writers, constraints, события, состояния и receipt. S4 задаёт admission/security и recheck; S2 — достижимую UI/browser трассу; S5 проверяет полный типизированный путь и соседние роли. Точные wire names определяются текущими схемами и не угадываются по смысловым сокращениям этого ADR.

Обязательные случаи: zero-factor приглашённый admin; zero-factor owner-transfer recipient; revoked/expired invite; чужой recipient/audience/tenant; устаревший issuer epoch; отсутствие обязательного approval; два одновременных consume; restart до/после commit; revoke после factor creation; отсутствие раннего privileged action. На каждом шаге указывается источник данных и сохраняемый результат. Runtime/live `NOT_RUN`, достигнутый implementation level `NONE`, разработка не разрешена.

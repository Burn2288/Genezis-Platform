# 08 · Контракты и общие типы

Канонические DTO находятся в schemas/ и COMMAND_CATALOG.json. JSON Schema 2020-12 определяет структуры, каталог — authority, транзакции, состояния, эффекты и примеры каждой операции. CR-01…CR-18 остаются семействами D1. Child ID содержит неизменный смысл и версию. Изменение несовместимого поля требует нового vN. Неизвестные поля отклоняются.

## Общий протокол

Каждый child contract использует POST /v1/contracts/{id}, application/json. Query остаётся безопасным чтением несмотря на POST. Session cookie HttpOnly/Secure, мутация требует CSRF header. Scope/client IDs только селекторы. Сервер заново определяет actor, tenant/resource, bot audience, current capabilities, epochs, assurance/approval/JIT. Отсутствующий и скрытый объект дают одинаковый NOT_FOUND. HTTP mapping: 400 INVALID_REQUEST/INVALID_CONTEXT, 401 UNAUTHENTICATED, 403 FORBIDDEN/assurance denial, 404 NOT_FOUND, 409 version/idempotency/state/claim conflict, 429 RATE_LIMITED, 503 unavailable; успешный локальный результат 200, принятая внешняя операция 202. Ошибка никогда не содержит raw initData/token/личный ответ.

Opaque IDs — непустые строки ≤128, version — positive integer, timestamps — RFC3339 UTC Z. Null разрешён только явным type null. Все остальные поля required согласно schema, defaults перечислены отдельно. Непереданный optional не равен null. Параметры page/retention/нормализации — конкретный PROPOSED candidate для синхронизации, не решение владельца.

Idempotency применяется до CAS повторной попытки после auth: тот же ключ и semantic payload возвращает текущее разрешённое состояние исходной мутации; другой payload IDEMPOTENCY_CONFLICT. При потере ответа до/после commit клиент повторяет тот же ключ. До получения Operation ID показывает проверку сохранения решения. Новый proof не прикрепляется автоматически к старому намерению после expiry.

Creation expected_version=1 означает ожидание отсутствия записи; для existing — текущая версия. Это wire convention кандидата. Повтор после отзыва права не выдаёт прежний скрытый payload. Privacy/reissue watermark исключает stale ownership даже при найденном ключе.

## Индекс внешних операций

| Child ID | Вид | Capability | Транзакция и результат |
| --- | --- | --- | --- |
| CR-01.project.create.v1 | mutation | project.create | Tenant + owner capability + audit + idempotency |
| CR-01.project.read.v1 | query | project.read | read snapshot |
| CR-01.project.list.v1 | query | project.list | read snapshot |
| CR-01.binding.stage.v1 | mutation | binding.manage | Binding CAS + epoch + audit + outbox + idempotency |
| CR-01.binding.activate.v1 | mutation | binding.manage | Binding CAS + epoch + audit + outbox + idempotency |
| CR-01.binding.rotate.v1 | mutation | binding.manage | Binding CAS + epoch + audit + outbox + idempotency |
| CR-01.binding.transfer.v1 | mutation | binding.manage | Binding CAS + epoch + audit + outbox + idempotency |
| CR-01.binding.disconnect.v1 | mutation | binding.manage | Binding CAS + epoch + audit + outbox + idempotency |
| CR-01.binding.list.v1 | query | binding.read | read snapshot |
| CR-02.session.establish.v1 | mutation | session.establish | Session + provider proof + audit + idempotency |
| CR-02.session.refresh.v1 | mutation | session.self | Session epoch + audit + idempotency |
| CR-02.session.revoke.v1 | mutation | session.self | Session epoch + audit + idempotency |
| CR-02.session.read.v1 | query | session.self | read authoritative session |
| CR-03.home.read.v1 | query | home.read | consistent read model |
| CR-03.spaces.list.v1 | query | space.list | read snapshot |
| CR-04.onboarding.start.v1 | mutation | onboarding.self | Submission + membership episode + audit + idempotency |
| CR-04.onboarding.resume.v1 | mutation | onboarding.self | Submission + membership episode + audit + idempotency |
| CR-04.form.read.v1 | query | submission.self | read frozen version |
| CR-04.form.publish.v1 | mutation | form.publish | Immutable form version + audit + idempotency |
| CR-05.source.submit.v1 | mutation | submission.self | Submission CAS + self-report + audit + idempotency |
| CR-05.source.read.v1 | query | source.answer.read | read authorized record |
| CR-05.analytics.read.v1 | query | source.aggregate.read | read projection |
| CR-06.access.request.v1 | mutation | access.self | AccessRequest CAS + audit + idempotency |
| CR-06.access.cancel.v1 | mutation | access.self | AccessRequest CAS + audit + idempotency |
| CR-06.access.list.v1 | query | access.read | read snapshot |
| CR-07.request.decide.v1 | mutation | request.decide | Request CAS + grant + audit + outbox + idempotency |
| CR-07.request.override.v1 | mutation | request.override | Request CAS + grant + audit + outbox + idempotency |
| CR-08.grant.grant.v1 | mutation | access.manage | Grant CAS + version watermark + audit + outbox + idempotency |
| CR-08.grant.revoke.v1 | mutation | access.manage | Grant CAS + version watermark + audit + outbox + idempotency |
| CR-08.grant.expire.v1 | mutation | access.manage | Grant CAS + version watermark + audit + outbox + idempotency |
| CR-09.rule.draft.save.v1 | mutation | rule.draft.save | Rule version CAS + audit + idempotency |
| CR-09.rule.preview.v1 | query | rule.preview | Preview read only |
| CR-09.rule.publish.v1 | mutation | rule.publish | Rule version CAS + audit + idempotency |
| CR-09.rule.rollback.v1 | mutation | rule.rollback | Rule version CAS + audit + idempotency |
| CR-09.rule.disable.v1 | mutation | rule.disable | Rule version CAS + audit + idempotency |
| CR-09.rule.list.v1 | query | rule.read | read snapshot |
| CR-10.operation.read.v1 | query | operation.self | read current outcome |
| CR-10.operation.cancel.v1 | mutation | operation.manage | Operation CAS + audit + reconciliation intent + idempotency |
| CR-10.operation.reconcile.v1 | mutation | operation.manage | Operation CAS + audit + reconciliation intent + idempotency |
| CR-11.ticket.create.v1 | mutation | ticket.self | Ticket CAS + message/assignment + audit + idempotency |
| CR-11.ticket.assign.v1 | mutation | ticket.assign | Ticket CAS + message/assignment + audit + idempotency |
| CR-11.ticket.reply.v1 | mutation | ticket.reply | Ticket CAS + message/assignment + audit + idempotency |
| CR-11.ticket.close.v1 | mutation | ticket.close | Ticket CAS + message/assignment + audit + idempotency |
| CR-11.ticket.reopen.v1 | mutation | ticket.reopen | Ticket CAS + message/assignment + audit + idempotency |
| CR-11.ticket.read.v1 | query | ticket.read | read snapshot |
| CR-11.ticket.list.v1 | query | ticket.read | read snapshot |
| CR-12.capability.invite.v1 | mutation | capability.delegate | Capability grant/invitation CAS + revocation graph + audit + idempotency |
| CR-12.capability.accept.v1 | mutation | invitation.accept | Capability grant/invitation CAS + revocation graph + audit + idempotency |
| CR-12.capability.revoke.v1 | mutation | capability.delegate | Capability grant/invitation CAS + revocation graph + audit + idempotency |
| CR-12.team.list.v1 | query | team.read | read snapshot |
| CR-13.submission.correct.v1 | mutation | submission.self_or_privacy_agent | Submission CAS + privacy watermark + invalidation jobs + audit + idempotency |
| CR-13.submission.delete.v1 | mutation | submission.self_or_privacy_agent | Submission CAS + privacy watermark + invalidation jobs + audit + idempotency |
| CR-13.export.request.v1 | mutation | data.export | Export request + audit + outbox + idempotency |
| CR-13.export.read.v1 | query | data.export | read current capability |
| CR-14.assurance.evaluate.v1 | mutation | assurance.self | Challenge/proof/approval/JIT CAS + audit + idempotency |
| CR-14.assurance.establish.v1 | mutation | assurance.self | Challenge/proof/approval/JIT CAS + audit + idempotency |
| CR-14.assurance.approve.v1 | mutation | assurance.self | Challenge/proof/approval/JIT CAS + audit + idempotency |
| CR-14.assurance.revoke.v1 | mutation | assurance.self | Challenge/proof/approval/JIT CAS + audit + idempotency |
| CR-14.assurance.jit.request.v1 | mutation | operator.jit | Challenge/proof/approval/JIT CAS + audit + idempotency |
| CR-14.assurance.jit.close.v1 | mutation | operator.jit | Challenge/proof/approval/JIT CAS + audit + idempotency |
| CR-15.profile.create.v1 | mutation | profile.self | Profile CAS + projection watermark + audit + idempotency |
| CR-15.profile.read.v1 | query | profile.self | read own profile |
| CR-15.profile.update.v1 | mutation | profile.self | Profile CAS + projection watermark + audit + idempotency |
| CR-15.profile.publish.v1 | mutation | profile.self | Profile CAS + projection watermark + audit + idempotency |
| CR-15.profile.unpublish.v1 | mutation | profile.self | Profile CAS + projection watermark + audit + idempotency |
| CR-15.profile.delete.v1 | mutation | profile.self | Profile CAS + projection watermark + audit + idempotency |
| CR-15.profile.lookup.v1 | query | profile.visible | visibility-authorized read |
| CR-16.handle.availability.v1 | query | handle.self | bounded read |
| CR-16.handle.claim.v1 | mutation | handle.self | Authoritative normalized handle unique CAS + profile pointer + audit + idempotency |
| CR-16.handle.release.v1 | mutation | handle.self | Authoritative normalized handle unique CAS + profile pointer + audit + idempotency |
| CR-17.registry.register.v1 | mutation | system.registry.configure | Atomic registry generation publish + audit |
| CR-17.registry.dispatch.v1 | mutation | system.registry.dispatch | Target command own transaction |
| CR-18.rule.evaluate.v1 | mutation | system.rule.evaluate | Execute: evaluation + root quota reservation + plan/outbox atomically. Preview: no durable quota/effect |
| CR-01.resource.update.v1 | mutation | resource.configure | Resource CAS + policy version + audit + idempotency |
| CR-01.settings.read.v1 | query | settings.read | read snapshot |
| CR-01.settings.update.v1 | mutation | settings.configure | Settings CAS + audit + idempotency |
| CR-02.preferences.read.v1 | query | preferences.self | read snapshot |
| CR-02.preferences.update.v1 | mutation | preferences.self | Preference CAS + audit + idempotency |
| CR-03.entitlements.read.v1 | query | entitlements.read | read committed quota snapshot |
| CR-04.form.draft.save.v1 | mutation | form.draft | Draft CAS + audit + idempotency |
| CR-04.form.preview.v1 | query | form.preview | read draft version |
| CR-04.onboarding.draft.save.v1 | mutation | submission.self | Submission draft CAS + audit + idempotency |
| CR-06.migration.plan.v1 | mutation | migration.manage | Migration plan + audit + idempotency |
| CR-06.migration.start.v1 | mutation | migration.manage | Migration CAS + bounded jobs + audit + idempotency |
| CR-06.migration.pause.v1 | mutation | migration.manage | Migration CAS + bounded jobs + audit + idempotency |
| CR-06.migration.resume.v1 | mutation | migration.manage | Migration CAS + bounded jobs + audit + idempotency |
| CR-08.restriction.apply.v1 | mutation | moderation.restrict | Restriction CAS + effective union + audit + outbox + idempotency |
| CR-08.restriction.lift.v1 | mutation | moderation.restrict | Restriction CAS + effective union + audit + outbox + idempotency |
| CR-10.diagnostics.read.v1 | query | diagnostics.read | authorized projection |
| CR-14.assurance.factor.enroll.v1 | mutation | assurance.self | Factor/challenge/handoff CAS + session epoch + audit + idempotency |
| CR-14.assurance.factor.revoke.v1 | mutation | assurance.self | Factor/challenge/handoff CAS + session epoch + audit + idempotency |
| CR-14.assurance.recovery.start.v1 | mutation | assurance.self | Factor/challenge/handoff CAS + session epoch + audit + idempotency |
| CR-14.assurance.browser.start.v1 | mutation | assurance.self | Factor/challenge/handoff CAS + session epoch + audit + idempotency |
| CR-14.assurance.browser.complete.v1 | mutation | assurance.self | Factor/challenge/handoff CAS + session epoch + audit + idempotency |
| CR-11.ticket.start_review.v1 | mutation | ticket.review | Ticket CAS + audit + idempotency + event |
| CR-11.ticket.resolve.v1 | mutation | ticket.resolve | Ticket decision CAS + moderation owner commit plan + intent + outbox + audit + idempotency atomic |
| CR-11.ticket.escalate.v1 | mutation | ticket.escalate | Ticket queue CAS + assignment clear + audit + idempotency |
| CR-11.ticket.link_diagnostic.v1 | mutation | ticket.link_evidence | Ticket link CAS + audit + idempotency |
| CR-11.ticket.list_messages.v1 | query | ticket.read | Read protected message projection |
| CR-11.ticket.list_assignees.v1 | query | ticket.assign | Read eligible local staff projection |
| CR-11.ticket.get_availability.v1 | query | support.availability | Read published support schedule |
| CR-01.binding.read.v1 | query | binding.read | Read scoped latest rights projection |
| CR-03.interests.update.v1 | mutation | interests.self | CommunityPreferences unique tenant/subject/community CAS + audit + idempotency, no AccessGrant or outbox effect. |
| CR-03.interests.read.v1 | query | interests.self | Fresh authorization + current visibility/privacy epoch + consistent scoped read; no domain mutation or external effect. |
| CR-04.form.versions.list.v1 | query | form.configure | Fresh authorization + current visibility/privacy epoch + consistent scoped read; no domain mutation or external effect. |
| CR-08.grant.read.v1 | query | grant.read | Fresh authorization + current visibility/privacy epoch + consistent scoped read; no domain mutation or external effect. |
| CR-08.grant.list.v1 | query | grant.read | Fresh authorization + current visibility/privacy epoch + consistent scoped read; no domain mutation or external effect. |
| CR-10.operation.list.v1 | query | operation.read | Fresh authorization + current visibility/privacy epoch + consistent scoped read; no domain mutation or external effect. |
| CR-11.appeal.review.v1 | mutation | appeal.review | expected_version CAS; semantic payload hash + actor/tenant/operation/idempotency scope; same key/different payload IDEMPOTENCY_CONFLICT; replay visibility rechecked; no direct Telegram effect; failed tx rolls back all local writes |
| CR-12.owner.transfer.v1 | mutation | owner.transfer | Stage OwnershipTransfer + independent approval/proof intent binding + audit + idempotency. No owner reference change until acceptance. |
| CR-13.correction.read.v1 | query | submission.self | Fresh authorization + current visibility/privacy epoch + consistent scoped read; no domain mutation or external effect. |
| CR-14.assurance.read.v1 | query | assurance.self | Fresh authorization + current visibility/privacy epoch + consistent scoped read; no domain mutation or external effect. |
| CR-12.owner.transfer.accept.v1 | mutation | owner.transfer.accept | OwnershipTransfer CAS + tenant owner/ownership epoch + revocation of prior ownership-derived chain + pending invitations cancellation + audit + idempotency atomically. Binding transfer separate. |
| CR-14.assurance.factor.enrollment.begin.v1 | mutation | factor.enroll | Enrollment pending+challenge+audit+idempotency |
| CR-14.assurance.approval.revoke.v1 | mutation | approval.revoke | Approval CAS+revocation audit/event+idempotency |
| CR-14.assurance.jit.decide.v1 | mutation | operator.jit.decide | JIT CAS+immutable approved scope+mandatory audit+idempotency |
| CR-14.assurance.jit.revoke.v1 | mutation | operator.jit.revoke | JIT CAS+revocation event+audit+idempotency |
| CR-14.assurance.recovery.decide.v1 | mutation | security.recovery.decide | Recovery CAS+affected credential/session/proof revocation intent+notifications+audit+idempotency |
| CR-16.handle.reissue.review.v1 | mutation | handle.reissue.review | Reservation review CAS+audit+idempotency |

## Registry и внутренний путь

CR-17.registration принимает доверенный module descriptor из deployment configuration. Descriptor содержит module ID/version, child key/version, request/result/error schema URI, selector resolver, capability/assurance policy ID, allowed port IDs и handler ref. Конфликт key/version отвергает весь generation. Handler(ctx, validated DTO, scoped ports) → DomainCommitPlan либо typed error. Контекст неизменяемый server-derived; порты проверяют scope и capability, лишённые raw DB/secret/external-send полномочий. Только UnitOfWork owner агрегата принимает commit plan. Effect dispatcher независимо повторяет actor/policy/epoch/proof/approval/JIT и права бота.

Пример расширения REG-01: synthetic module MOD-DEMO declares CR-demo.echo.v1, read-only port tenant.settings.read и capability demo.read. Включение descriptor добавляет обработчик без изменения dispatcher; запрос чужого tenant отвергает resolver до handler; попытка внешней отправки отсутствует в port interface. Конфликт регистрации оставляет старый generation активным. Полные descriptor/port lifecycle определены ниже в этом разделе.

## Транзакционные и privacy границы

CR-14 связывает challenge/proof с intent hash и одной доменной мутацией/Operation в той же admission transaction. Approval независим, точно связан с action/target/version/epoch. OP требует отдельную identity и case-bound JIT. Недоступный обязательный audit или фактор закрывает действие. CR-15 profile private default; delete немедленно закрывает public visibility и затем чистит проекции/освобождает handle. CR-16 authoritative unique normalized key; release/reissue новое поколение и cooldown/review. Bare availability не даёт владельца. CR-09/18 preview/runtime имеют одну bounded grammar, но preview не создаёт outbox/durable quota.

## Поля источников и приёмки

Основа — принятый D1 v2 cff2e1bce49084af8aed615217e292dd752ca9ed, CR-01…18, U-01…U-11, AUTH-01/HANDLE-01/REG-01/RULE-BOUND-01, A-01…A-60. Registry extension соответствует A-58; evaluator A-59; proof expiry A-55/A-60; Profile/Handle A-33/A-56/A-57. Реализационные уровни FUNCTIONAL_TEST/STANDARD/HIGH_PRODUCTION определяет Stream 5, все текущие runtime-критерии NOT_RUN.

Внешние пользовательские действия и системные операции перечислены в каталоге. Кандидат не включает billing activation, AI inference или скрытый userbot. Экспорт — защищённый receipt, custody — отдельная закрытая boundary с receipt, raw secret не проходит общий catalog. Синтетические примеры документационные, служба и handlers не реализованы.

## Bootstrap и параметры

CR-02.session.establish.v1 допускает отсутствие cookie только для нового browser-bound launch challenge. Same-origin pre-session cookie и CSRF nonce создаются публичным bootstrap, nonce связывается с Telegram signed context и consume-once challenge. После валидации audience сервер ротирует pre-session в scoped session; исходный токен не логируется. Existing mutations используют обычные session/CSRF gates. Initial-owner независимый bootstrap остаётся отдельным OPEN решением, staged bot сам не удостоверяет своего инициатора.

Локальные таблицы имеют типизированные схемы *.entity.schema.json, согласованные с DATA_DICTIONARY.csv. Registry descriptor и module-port schemas задают закрытые интерфейсы. Событийная схема канонична inline в EVENT_CATALOG.json и не копируется в schemas. rules.schema.json принадлежит потоку 4, это явная интеграционная зависимость.

Кандидат параметров общих DTO: лимит страницы 100/default25, cursor lifetime15m, idempotency retention7d, handle ASCII lowercase 3–24. Все PROPOSED и должны быть синхронизированы с owner packet и нормативной моделью потока 4 до freeze.

## Registry descriptor, ports и lifecycle

Канонические схемы descriptor/port находятся в schemas/registry-descriptor.schema.json и schemas/module-port.schema.json. Допустимые порты модульного монолита: tenant.config.read/write (MOD-01); identity.subject.read и session.verify (MOD-02); telegram.observation.read и effect.intent.append (MOD-03); community.membership.read/write и ticket.read/write (MOD-04); rule.compiled.read и evaluation.plan.append (MOD-05); unit_of_work.commit и operation.enqueue (MOD-06); audit.append_redacted (MOD-07); dto.validate (MOD-08); UI projection.read (MOD-09); locale.bundle.read (MOD-10). Write/commit доступны только владельцу агрегата, остальные модули вызывают публичный scoped интерфейс владельца. Транзакция не даёт handler произвольный SQL. Ни один port не предоставляет raw token, общее cross-tenant чтение или direct external send.

Lifecycle registry: DECLARED → VALIDATED → STAGED → ACTIVE → DRAINING → RETIRED. Проверить JSON Schema descriptor, уникальность command/version, разрешённую зависимость модулей и отсутствие лишних port IDs. Валидировать весь generation до атомарного переключения указателя ACTIVE. Ошибка сохраняет прежний generation. Запрос удерживает generation pin до local commit. При draining новые запросы старого контракта допускаются только в объявленное compatibility окно; ранее поставленные Operation удерживают schema/decision version и актуально проверяют policy. Удаление handler до завершения поддерживаемых запросов запрещено; unsupported version после окна отклоняется до handler. Rollback pointer не восстанавливает отозванные capabilities/epochs и не повторяет внешний эффект.

Пример descriptor — {"command_id":"CR-demo.echo","contract_version":1,"module_id":"MOD-DEMO","request_schema":"demo.request.schema","result_schema":"demo.result.schema","error_schema":"common.error","selector_resolver":"tenant_from_session","capability":"demo.read","assurance_policy":"session","port_ids":["tenant.config.read"],"handler_reference":"demo.echo.v1"}. Для paper extension MOD-DEMO получает ровно read port через утверждённую declaration. Попытка запросить tenant.config.write или telegram.send напрямую отвергает validation. Для разрешённого запроса dispatcher независимо строит tenant context, проверяет demo.read и передаёт read projection. Код dispatcher в примере неизменен. A-58 проверяет этот diff и denial traces при будущей реализации.

## W3 · точная привязка UX

COMMAND_CATALOG.aliases определяет 11 документальных UX aliases. Это единственные альтернативные названия, они не отдельные wire endpoints. Клиент преобразует форму в канонический DTO до вызова; expectedVersion→expected_version находится в общем конверте, *Ref→*_id является селектором и не authority. Полная таблица исправлений находится в evidence/streams/stream-3/W3_CONTRACT_REVIEW.md.

Поддержка использует состояния OPEN→ASSIGNED→IN_REVIEW→RESOLVED→CLOSED и reopen→OPEN, независимую доставку Telegram. CR-11.ticket.resolve.v1 согласует revision меры с Moderation через owner commit plan в одной локальной транзакции; failure CAS отменяет локальное решение целиком. Конкретный внешний эффект создаёт отдельную Operation и может иметь UNKNOWN.

Кандидат P-R1-02 из Stream 1 закрепляет handle длиной 3–24 ASCII, начало буква, нормализация lowercase; OTHER note ≤120 Unicode scalar values. Schema maxLength считает code points, сервер дополнительно отклоняет unpaired surrogate перед валидацией. Эти ограничения PROPOSED и не заменяют обязательную global uniqueness/atomic claim.

## Supplement S5 · закрытие read/lifecycle поверхности

Источник c82c6305640cd2123e6dd21a116ddd64d3829e0d принят в пределах interests, версии форм, чтения grant/Operation, самостоятельного appeal review, передачи владения, статуса correction и assurance. В сохранённом supplement-срезе было113 child operations; текущий каталог119. Принятый supplement и отклонённые упрощения перечислены в evidence/streams/stream-3/SUPPLEMENT_REVIEW.md. Изменённый payload при том же scoped ключе всегда IDEMPOTENCY_CONFLICT; VERSION_CONFLICT только CAS нового намерения.

CR-11.appeal.review.v1 хранит решение в IN_REVIEW без меры и без Telegram effect. CR-11.ticket.resolve.v1 остаётся финальным рассмотрением. Если выбран MODIFY/REVOKE, отдельно проверяет право и версию меры, согласует local commit с её владельцем, затем создаёт отдельную Operation. Независимая санкция сохраняется.

CR-12.owner.transfer.v1 создаёт PENDING_ACCEPTANCE с исходной ownership epoch и адресатом; accept требует verified recipient с fresh intent-bound proof, проверяет независимое одобрение и текущего owner, затем атомарно меняет owner/epoch и инвалидирует зависимую цепочку старого владельца. Передача binding CR-01 остаётся другим процессом.

CR-14.assurance.evaluate.v1 при необходимости независимого одобрения выдаёт APPROVAL_REQUIRED с approval_reference_id, approval_status=PENDING, next_action=REQUEST_APPROVAL. Это защищённая ссылка на запись одобрения, не capability и не proof. Последующее approve проверяет независимого approver и привязку intent/epoch.

## Continuation · proof, audience и delete envelope

Каждый request допускает security_references из common.schema.json: proof_id, approval_ids и jit_id — только opaque selectors. Отсутствие security_references остаётся schema-valid, но не удовлетворяет обязательный proof: защищённая команда получает STEP_UP_REQUIRED до commit. Это semantic denial; схема не исполняет authentication policy. PEP/PDP всегда загружает авторитетные записи и проверяет требуемое независимое approval/JIT; отсутствие ссылки не снимает требования. У query OP-контур также требует JIT при защищённом чтении; tenant-сессия не становится OP.

Proof audience выводится из проверенного BotBinding/приложения и сверяется с исходной сессией. Profile publication использует EXPLICIT_CONTEXT и context_ids по C-INTEGRATED-1. Это правила видимости полей и не authentication audience. Неподтверждённый scope/audience даёт INVALID_CONTEXT без информации о чужих объектах.

Поля proof_id/approval_id в старом owner-transfer input сохранены как совместимость. Они должны совпасть с security_references; конфликт INVALID_REQUEST. Security refs не включаются в domain semantic payload для переопределения идемпотентности: после admission привязка proof/approval к тому же intent/Operation неизменна. Другой ключ не получает право повторно использовать proof. Другой proof при повторе старого ключа не обновляет истёкшее намерение.

Submission correction/delete и Profile delete допускают reason_code; delete также допускает confirmation_ref на серверное подтверждение намерения. Required policy определяется сервером, confirmation не заменяет усиленную аутентификацию, полномочие или approval. Profile delete не удаляет operational identity, submission delete немедленно закрывает ответ и создаёт correction watermark. Legacy UX reasonCode/confirmationRef отображаются только в эти canonical поля. Непереданное поле остаётся отсутствующим, null не принимается.

Численные TTL, factor/provider и новая область mandatory assurance остаются зависимостями S4 и owner decision candidate. Эта редакция формализует уже обязательные проверки и не объявляет неизвестные четыре S4 finding закрытыми.

Worker проверяет тот же proof, уже consumed/bound при admission именно этой Operation. Состояние consumed само по себе не запрещает её продолжение; свежесть, отсутствие отзыва, epochs и точная intent binding остаются обязательными. Повторное потребление для другой Operation запрещено. Истечение после возможной отправки сохраняет UNKNOWN, а до отправки прекращает старое намерение.

Authoritative proof state ACTIVE→BOUND, consumed metadata означает одноразовую привязку. Историческое projection имя CONSUMED — alias BOUND. CR-14 status проекции поддерживают BOUND и не создают второго состояния authority.

## CONT-SEM-08 · свежий commit и idempotency receipt

Проверены все 113 операции. Каждая запись COMMAND_CATALOG.postcondition определяет допустимый post-state, класс version и исключение replay. Свежая мутация существующего агрегата возвращает version=expected_version+1. Чтение возвращает snapshot revision, создание нового агрегата — version1; ancillary update другого агрегата имеет собственный CAS. Resume не создаёт фиктивную ревизию, reconciliation возвращает текущий outcome отдельной Operation. Типизированный старый receipt не становится текущим grant или proof. Если текущие privacy/reissue права запрещают раскрытие, payload receipt подавляется и читается разрешённый статус через read-contract.

JSON Schema проверяет допустимые состояния и положительные revision, но не сравнивает независимые request и response. Поэтому result.version=7 при request.expected_version=7 остаётся schema-valid положительным числом и семантически непригоден для fresh update, которому нужен8. Это проверено документальными relational vectors, не исполнением handler. У existing-mutation результата минимальная новая revision2; version1 как свежий результат существующего изменения отклоняется.

После factor enrollment успех означает ACTIVE проверенного фактора, не pending регистрации. Establish выдаёт ACTIVE proof version1 и challenge_version=expected_version+1; approve возвращает только исход approval, revoke только REVOKED. JIT request остаётся PENDING, close CLOSED. Browser complete возвращает CONFIRMED_ADAPTER_RESPONSE и handoff_state=CONSUMED/handoff_version=expected_version+1; proof здесь не выдаётся. Проверка113 прежних IDs сохранена как исторический evidence; шесть новых lifecycle routes добавлены и проверяются отдельно в final normative evidence.

## Final normative integration · C-INTEGRATED-1

Канонический каталог содержит119 child operations. Шесть новых lifecycle операций замыкают PENDING enrollment begin, approval revoke, JIT decide/revoke, recovery decision и handle reissue review. Завершение enrollment использует существующий CR-14.assurance.factor.enroll.v1 с enrollment_id и trusted receipt; enrollment CAS→VERIFIED и выдача ACTIVE factor version1 атомарны. Дополнительный duplicate complete endpoint не создаётся. Сокращённые S4 IDs разрешаются через COMMAND_CATALOG.aliases с явным переводом полей и REJECT→DECLINE только для approval decision.

Profile create требует notice_version и opt_in=true; приватность по умолчанию сохраняется. Update полей разрешает explicit null для очистки выбранного поля. Publish принимает published_fields и visibility{audience:EXPLICIT_CONTEXT,context_ids:1…32}, а не PUBLIC/TENANT_MEMBERS. Каждый context проверяется сервером при публикации и чтении; explicit publication не создаёт глобальное discovery. Delete требует confirmation=DELETE_PROFILE и возвращает state=DELETION_PENDING как состояние cleanup, profile_state=DISABLED как projection alias немедленного запрета видимости; stored lifecycle DELETION_PENDING, privacy_epoch и operation_id. После cleanup stored profile DELETED. Operational identity/membership отдельно.

CR-14.assurance.read.v1 возвращает record_kind и state одного точного автомата: challenge, proof, approval, JIT, recovery, enrollment либо browser flow. Нельзя объявить proof ACTIVE из PENDING JIT или APPROVED recovery. Status read не создаёт полномочия. Expiry/revoke и current actor/audience/intent/operation epochs проверяются на use, независимо от ранее прочитанного состояния.

Единый PROPOSED профиль S1 937782b: challenge300s/proof120s/approval900s/JIT1800s; Handle3–24 ASCII с первой буквой; root depth4/intent_limit8, дополнительные event32/cost100000 limits. Один limitsVersion, preview/runtime используют byte-identical rules.schema.json из опубликованного S4. Backup30d, delivery/replay admission horizon7d; deletion/revocation marker минимум37d и до завершения всех допустимых restores/очередей, если дольше. Конкретные правила GC и исключения представлены в DATA/DELIVERY, числа остаются PROPOSED. Старые7d backup/24h receipt не являются текущим candidate.

Delete integration clarification: persisted Profile DELETION_PENDING is the authoritative immediate visibility deny. response.profile_state DISABLED is a visibility-only projection alias for S4 semantics, never an alternative persisted deletion state. Completed cleanup persists DELETED.

# 08 · Канонические контракты manifest2

Текущая версия по аудиту ea3167e7b4751532341fb3df81c72e1861ae2130, subject3564b6bc4273e6098aec05bdac487e7b91ca189b и OWNER_DELEGATION. Выбранные инженерные параметры фиксируются CHIEF_ENGINEER_UNDER_OWNER_DELEGATION в реестре S1. Схемы описывают будущую реализацию. Runtime/live NOT_RUN. Источник происхождения предыдущего wire manifest — [D2 v1](https://github.com/Burn2288/Genezis-Platform/tree/3564b6bc4273e6098aec05bdac487e7b91ca189b/docs/d2/v1).

## 1. Транспорт, типы и источник authority

Единый канонический источник DTO — schemas/; COMMAND_CATALOG.json дополняет каждый request/result/error exact authority, capability/assurance, state guards, transaction, idempotency, postcondition и examples. Вызов POST /v2/contracts/{canonical child ID}, Content-Type application/json, X-Contract-Manifest:2. Query остаётся чтением при POST; мутация требует текущую HttpOnly Secure SameSite session и CSRF header. Только bootstrap.session.establish принимает independently verified assertion receipt вместо заранее существующей сессии; pre-session nonce+same-origin CSRF связываются с assertion и потребляются один раз. Manifest1 остаётся в истории; его DTO не смешиваются с manifest2. Семантические CR-01…18/child IDs сохраняются, десять новых child IDs перечислены ниже.

Opaque ID — строка1…128, Version — positive integer; Instant — RFC3339 UTC Z с календарной проверкой. Null только в явном nullable union; отсутствие optional поля не null. Неизвестные поля запрещены. Payload plain Unicode не исполняет HTML/script; unpaired surrogate отклоняется. Source OTHER note <=120 Unicode scalars; handle ASCII lowercase3…24, первая буква, atomic global claim в single-primary. Совместимые additions ограничены существующей optional областью; несовместимый manifest/schema проходит явную новую версию, старые receipts привязаны к своему manifest.

Request ScopeSelector = TENANT{kind,tenant_id,resource_id?} либо GLOBAL_OWNER{kind}. GLOBAL_OWNER не принимает owner UID: субъект выводится из verified session. Authoritative Scope = TENANT{kind,tenant_id} либо GLOBAL_OWNER{kind,owner_subject_id}. Storage mapping: scope_kind=kind; ровно один из tenant_id/global_owner_id, второй NULL. Никаких sentinel tenants. Исходные129 platform-операций имеют scope_policy; текущие146 IDs (исторический d8 cut:143) используют отдельно описанные tenant/GLOBAL_OWNER либо OP realms; client selectors не устанавливают actor, principal, bot audience, ownership или права. Несуществующий/скрытый объект даёт одинаковый NOT_FOUND. Current epochs, revocation/privacy watermarks и PEP/PDP обязательны до раскрытия сохранённого receipt и перед эффектом.

Ошибки определены один раз в common.schema.json#/$defs/Error. INVALID_REQUEST/INVALID_CONTEXT→400; UNAUTHENTICATED→401; FORBIDDEN/STEP_UP_REQUIRED/APPROVAL_REQUIRED/JIT_REQUIRED→403; NOT_FOUND→404; CAS/idempotency/state/claim conflict→409; RATE_LIMITED→429; TEMPORARILY_UNAVAILABLE→503. Локально подтверждённый результат200, accepted external intent202. Diagnostic correlation содержит безопасный ID без initData/tokens/factor material/ответов. Отсутствие proof может быть schema-valid, но получает semantic deny до защищённого commit.

## 2. Идемпотентность, CAS и результаты

Мутация использует key=(authority scope,actor,child ID,manifest,target,idempotency_key). Canonical semantic payload включает цель, ожидаемую версию и входные значения; request_id и security references не дают новое domain intent. Тот же key/payload возвращает original typed receipt после текущей проверки видимости; другой payload — IDEMPOTENCY_CONFLICT. New-key stale version — VERSION_CONFLICT без частичного commit/outbox. Same-key replay не увеличивает version второй раз и не может переиздать handle или поднять отозванный grant. Receipt — исторический результат; текущий статус читается отдельным read contract.

Create expected_version1 — absent-object sentinel, новая aggregate version1. Fresh update существующего aggregate возвращает expected_version+1. Read/resume возвращают current snapshot; reconciliation не выдумывает терминальный outcome. Каждый catalog.postcondition задаёт конкретную version class и исключения. Schema ограничивает форму/состояния, междокументное равенство request.expected_version+1 остаётся отдельным semantic guard. Локальный aggregate/event/audit/receipt/outbox intent commit атомарен; внешняя отправка вне SQL transaction. Возможно отправленный эффект UNKNOWN до сверки, lease expiry не доказывает неотправку.

## 3. Первичный MFA и recovery без цикла

| Шаг | Контракт и сохраняемая основа |
| --- | --- |
| До tenant/BYOB | CR-02.bootstrap.session.establish.v1 принимает opaque verified provider_assertion_receipt_id для configured bootstrap audience. Signature/nonce/expiry/revoke проверяет доверенный adapter. Выдаётся GLOBAL_OWNER session с правами подготовки собственного staged проекта и enrollment admission; community login остаётся BYOB-specific. |
| Проект | CR-01.project.create.v1 создаёт STAGED проект с provisional owner; подготовка не активирует binding и не даёт tenant content/внешних эффектов. |
| Независимый допуск | CR-14.bootstrap.admit.v1 проверяет signed nomination+independent control-review receipts, allowlisted trust registry key/version, два различных verified subjects, reviewer permission и phishing-resistant MFA. Протокол receipt ниже. Создаёт bootstrap_permit ISSUED с claim digests, subject/audience/project/nomination/reviewer/evidence/trust revision, expiry300s. |
| Первый фактор | Existing factor.enrollment.begin admission FIRST_FACTOR потребляет точный fresh permit, создаёт FactorEnrollment PENDING и challenge в одной транзакции. StepUpProof до первого фактора не требуется; узкое исключение не разрешает другие sensitive mutations. |
| Дополнительный фактор | admission ADDITIONAL требует существующий fresh proof, consume через LOCAL_MUTATION receipt. |
| Потеря факторов | recovery.start создаёт PENDING_REVIEW case. recovery.decide хранит первый independent review без выдачи доступа; второй distinct authorized review создаёт APPROVED case и one-use recovery_authorization ISSUED, отзывает затронутые credentials/sessions/proofs. Read authorization показывает только own status. admission RECOVERY потребляет authorization для reenrollment, не выдаёт bypass credential/tenant capability. |
| Завершение | factor.enroll проверяет trusted adapter receipt именно для PENDING enrollment/session/audience/challenge, CAS→VERIFIED и создаёт ACTIVE factor version1 атомарно. Истёкший/отозванный permit, wrong subject/audience, duplicate challenge или racing completion не создают второй фактор. |
| Proof и activation | Только после factor verification establish выдаёт ACTIVE proof; protected activation дополнительно требует независимое approval и текущие права ресурса/бота. Отсутствие approver сохраняет STAGED. |

Trust anchor — versioned deployment reviewer registry с allowlisted issuer key IDs/Ed25519 versions, reviewer subject refs/permissions и независимым phishing-resistant factor. Бounded signed receipt имеет issuer/key_version/nomination_id/nominated_subject/project/audience/reviewer/evidence digest/issued/expiry/nonce. Adapter проверяет signature над RFC8785 canonical claims, max16KiB, issuer current trust/revocation и nonce. Реальные keys/persons/provider audience — типизированные deployment inputs S4, а не выдуманные значения. В public DTO только receipts refs. Permit хранит verified claim digests и trust revision для restart/recheck; unique nomination позволяет лишь один permit/enrollment. First-factor exception и recovery не ослабляют нормальную strong auth.

## 4. Proof binding и authoritative автоматы

Proof ACTIVE/BOUND/EXPIRED/REVOKED; enrollment PENDING/VERIFIED/EXPIRED/REVOKED. INVALID/COMPLETED не authoritative aliases этих автоматов. Status read record_kind выбирает ровно один допустимый enum; proof, approval, factor, JIT и recovery не подменяют друг друга.

При admission fresh protected mutation lock proof+target: проверить actor/audience/action/scope/intent digest/target version/epochs/expiry/revoke/approval/JIT. Для local-only publish создать mutation_receipt со scope, actor, command, intent, payload digest, aggregate id/new revision и commit timestamp; proof BOUND с binding_kind=LOCAL_MUTATION, mutation_receipt_id nonnull, operation_id NULL. Для реального внешнего действия binding_kind=EXTERNAL_OPERATION и обратный XOR. Unbound ACTIVE имеет UNBOUND и обе ссылкиNULL; EXPIRED/REVOKED могут хранить прежнюю binding history. Один proof не связывается с новым key/другой Operation. Same-key повтор не потребляет proof второй раз. Локальный rule.publish не создаёт фиктивную Telegram Operation.

Worker проверяет тот же BOUND proof/Operation и актуальные epochs/approval/JIT. Definitely unsent expiry→EXPIRED, revoke→CANCELLED; возможная старая отправка→UNKNOWN. Browser completion возвращает CONFIRMED_ADAPTER_RESPONSE, consumed handoff и trusted factor receipt; challenge остаётся ISSUED до establish. Это не proof issuance.

## 5. Privacy ACK, scope и restore

Tenant/global-owner Scope одинаков в watermark seal, ACK admission, completion event и read gate. Manifest/ACK subsystem enum SOURCE/PROJECTION/JOBS/CACHE/RESTORE. Точная scope equality включает kind и tenant ID либо protected owner ID; global-profile cleanup не назначается произвольному tenant. Data75-табличная модель хранит sealed consumer set, scope/revision/digest и per-store ACK ID/version/consumer/store-generation/projection identity.

Owner запечатывает непустой manifest текущих registered consumers. Quorum требует exact scope/target/watermark revisions и все required store generations; положительный integer или stale true не доказательство. RESTORE consumer специфичен восстановленному store generation и обязателен перед data delivery/worker resume этого поколения. Новый manifest/epoch после rebuild делает старые ACK неприменимыми. При недоступном ledger scope остаётся закрытым. В completion event/receipt сохраняются exact ACK IDs и manifest identity. Operational UID, optional Profile и CommunityMembership имеют отдельные lifecycle.

## 6. Durable consumers, evaluator и anti-flood

consumer_application unique(scope,consumer_id,event_id) хранит event digest/state/lease/fence/applied timestamp/domain_commit_id. Applied marker и доменный commit в одной транзакции. Commit одного consumer не отмечает другой. Смена digest при прежнем ключе quarantined; retry после сбоя читает exact marker и не повторяет внешний эффект.

rule_evaluation unique(tenant,rule_version,event_id,mode) связывает durable reservation/lease/fence/commit. CE-R1-EVAL-01: E1 под locks TENANT window→RESOURCE window→root→reservation резервирует верхнюю границу10000 compute из root100000 ДО interpreter; action/event holds ещё отсутствуют. E2 проверяет fence/lease/authority, фиксирует measured compute и возвращает только доказанную разницу, затем атомарно размещает полный plan в пределах8 intents/32 events с terminal commit/items/outbox. NO_MATCH/STOPPED или whole-plan quota failure сохраняют compute debit без plan/action/event. Неопределённый crash списывает полный upper bound, terminal STOPPED, без автоматического повторного compute этого ключа; lease expiry не доказывает unused compute и не возвращает его. PREVIEW локален, не пишет runtime reservation/root. Exact persisted counters/commit IDs и unresolved descendants удерживаются37d согласно §13.

Схема RuleSpec — точный опубликованный S4 rules.schema.json, limitsVersion=2. AF-RECEIVE-SLIDING-2 использует verified NEW_MESSAGE, identity(binding_epoch,chat_id,message_id), persisted first_received_at и per-resource ingress_sequence. Cursor обрабатывает последовательность без пропусков. Window=(T−10000ms,T], left boundary исключена; distinct messages с одинаковым текстом считаются отдельно, edits/redelivery не считаются. Crossing5→6 создаёт один episode/review intent; example3 at9.9s+3 at10.1s даёт6. MessageDedup/ModerationWindow/WindowItem/ModerationFact/NoticeSuppression/DetectorCursor сохраняют replay/order/episode и daily community notification suppression. Clock rollback блокирует CLOCK_UNSAFE; bounded overflow не вытесняет принятые события. Точный typed storage/writer §09 и переходы §10, нормы S4 4a3f42e §13.

## 7. Initial spaces и миграция

InitialSpacePolicy publish/read — exact immutable row+ordered items. Publish новый policy ID/revision, Community pointer CAS и local proof receipt атомарны. Старые headers/items не меняются; SUPERSEDED — pointer projection, не переписывание frozen revision. Resource.update маршрутизирует name/entry_mode/initial_space_ids в тот же owner coordinator и возвращает сохранённые policy refs. Onboarding start фиксирует form/rules/initial-policy revisions; resume после restart читает те же refs. При admission одна durable admission_space_grant на tenant/submission/resource: eligible→AccessGrant, ineligible/removed/unsupported→typed DENIED reason без внешней Operation. Новые defaults не переигрывают старые grants и не повышают допуск чужого ресурса.

Migration plan хранит DRAFT, frozen cohort snapshot/entry_generation, observed coverage/unknown, notice/grace/expiry, policy refs и migration_epoch. Plan creation не ограничивает участников. Start/resume проверяют сроки/rights/proof, worker lease/fence и committed cursor. Pause/cancel повышает generation fence, блокирует unsent jobs; ранее возможные эффекты имеют независимые Operations/UNKNOWN. Finish требует все выбранные элементы accounted и отсутствие активной local dispatch работы; неизвестная историческая численность не становится нулём. Read показывает план/cohort/progress/checkpoint и opaque bound cursor. Expiry — internal timer CAS; не дублирует cancel и не удаляет outcome history.

## 8. Registry и владельцы портов

Registry key=(manifest,child ID,version). Trusted static module descriptor задаёт request/result/error schemas, selector resolver, capability/assurance и scoped ports. Duplicate/conflicting generation отвергается целиком. Единый dispatcher строит authority, применяет admission, идемпотентность/версию и ограничения; handler получает validated DTO и immutable server context. Read/write ports ограничены владельцем агрегата, raw SQL/secrets/direct-send отсутствуют. Intent идёт только через UnitOfWork/effect gate. Новый synthetic descriptor добавляется без изменения dispatcher; неизвестный key/version и попытка bypass отвергаются. Generation activation атомарна, draining requests удерживают свой manifest/schema, актуальные revocation checks не pin-ятся старой конфигурацией.

Сущности/DDL/typed writers находятся в §09 и DATA_DICTIONARY/INTERNAL_PROTOCOLS. Полный разрешённый граф состояний §10/STATE_TRANSITIONS; Telegram/BYOB §11; auth/privacy/evaluator/config нормы S4. Конечные A01…A08 vectors и source mappings — evidence/streams/stream-3. Field/token/rules schema conformance не считается реализацией приложения.

## 9. Индекс canonical операций


| Child ID | Mode | Owner / capability | Scope |
| --- | --- | --- | --- |
| CR-01.project.create.v1 | mutation | MOD-01 / project.create | GLOBAL_OWNER |
| CR-01.project.read.v1 | query | MOD-01 / project.read | TENANT |
| CR-01.project.list.v1 | query | MOD-01 / project.list | GLOBAL_OWNER |
| CR-01.binding.stage.v1 | mutation | MOD-01 / binding.manage | TENANT |
| CR-01.binding.activate.v1 | mutation | MOD-01 / binding.manage | TENANT |
| CR-01.binding.rotate.v1 | mutation | MOD-01 / binding.manage | TENANT |
| CR-01.binding.transfer.v1 | mutation | MOD-01 / binding.manage | TENANT |
| CR-01.binding.disconnect.v1 | mutation | MOD-01 / binding.manage | TENANT |
| CR-01.binding.list.v1 | query | MOD-01 / binding.read | TENANT |
| CR-02.session.establish.v1 | mutation | MOD-02 / session.establish | TENANT,GLOBAL_OWNER |
| CR-02.session.refresh.v1 | mutation | MOD-02 / session.self | TENANT,GLOBAL_OWNER |
| CR-02.session.revoke.v1 | mutation | MOD-02 / session.self | TENANT,GLOBAL_OWNER |
| CR-02.session.read.v1 | query | MOD-02 / session.self | TENANT,GLOBAL_OWNER |
| CR-03.home.read.v1 | query | MOD-04 / home.read | TENANT |
| CR-03.spaces.list.v1 | query | MOD-04 / space.list | TENANT |
| CR-04.onboarding.start.v1 | mutation | MOD-04 / onboarding.self | TENANT |
| CR-04.onboarding.resume.v1 | mutation | MOD-04 / onboarding.self | TENANT |
| CR-04.form.read.v1 | query | MOD-04 / submission.self | TENANT |
| CR-04.form.publish.v1 | mutation | MOD-04 / form.publish | TENANT |
| CR-05.source.submit.v1 | mutation | MOD-04 / submission.self | TENANT |
| CR-05.source.read.v1 | query | MOD-04 / source.answer.read | TENANT |
| CR-05.analytics.read.v1 | query | MOD-04 / source.aggregate.read | TENANT |
| CR-06.access.request.v1 | mutation | MOD-04 / access.self | TENANT |
| CR-06.access.cancel.v1 | mutation | MOD-04 / access.self | TENANT |
| CR-06.access.list.v1 | query | MOD-04 / access.read | TENANT |
| CR-07.request.decide.v1 | mutation | MOD-04 / request.decide | TENANT |
| CR-07.request.override.v1 | mutation | MOD-04 / request.override | TENANT |
| CR-08.grant.grant.v1 | mutation | MOD-04 / access.manage | TENANT |
| CR-08.grant.revoke.v1 | mutation | MOD-04 / access.manage | TENANT |
| CR-08.grant.expire.v1 | mutation | MOD-04 / access.manage | TENANT |
| CR-09.rule.draft.save.v1 | mutation | MOD-05 / rule.draft.save | TENANT |
| CR-09.rule.preview.v1 | query | MOD-05 / rule.preview | TENANT |
| CR-09.rule.publish.v1 | mutation | MOD-05 / rule.publish | TENANT |
| CR-09.rule.rollback.v1 | mutation | MOD-05 / rule.rollback | TENANT |
| CR-09.rule.disable.v1 | mutation | MOD-05 / rule.disable | TENANT |
| CR-09.rule.list.v1 | query | MOD-05 / rule.read | TENANT |
| CR-10.operation.read.v1 | query | MOD-06 / operation.self | TENANT |
| CR-10.operation.cancel.v1 | mutation | MOD-06 / operation.manage | TENANT |
| CR-10.operation.reconcile.v1 | mutation | MOD-06 / operation.manage | TENANT |
| CR-11.ticket.create.v1 | mutation | MOD-04 / ticket.self | TENANT |
| CR-11.ticket.assign.v1 | mutation | MOD-04 / ticket.assign | TENANT |
| CR-11.ticket.reply.v1 | mutation | MOD-04 / ticket.reply | TENANT |
| CR-11.ticket.close.v1 | mutation | MOD-04 / ticket.close | TENANT |
| CR-11.ticket.reopen.v1 | mutation | MOD-04 / ticket.reopen | TENANT |
| CR-11.ticket.read.v1 | query | MOD-04 / ticket.read | TENANT |
| CR-11.ticket.list.v1 | query | MOD-04 / ticket.read | TENANT |
| CR-12.capability.invite.v1 | mutation | MOD-02 / capability.delegate | TENANT |
| CR-12.capability.accept.v1 | mutation | MOD-02 / invitation.accept | TENANT |
| CR-12.capability.revoke.v1 | mutation | MOD-02 / capability.delegate | TENANT |
| CR-12.team.list.v1 | query | MOD-02 / team.read | TENANT |
| CR-13.submission.correct.v1 | mutation | MOD-04 / submission.self_or_privacy_agent | TENANT |
| CR-13.submission.delete.v1 | mutation | MOD-04 / submission.self_or_privacy_agent | TENANT |
| CR-13.export.request.v1 | mutation | MOD-04 / data.export | TENANT |
| CR-13.export.read.v1 | query | MOD-04 / data.export | TENANT |
| CR-14.assurance.evaluate.v1 | mutation | MOD-02 / assurance.self | TENANT,GLOBAL_OWNER |
| CR-14.assurance.establish.v1 | mutation | MOD-02 / assurance.self | TENANT,GLOBAL_OWNER |
| CR-14.assurance.approve.v1 | mutation | MOD-02 / assurance.self | TENANT,GLOBAL_OWNER |
| CR-14.assurance.revoke.v1 | mutation | MOD-02 / assurance.self | TENANT,GLOBAL_OWNER |
| CR-14.assurance.jit.request.v1 | mutation | MOD-02 / operator.jit | TENANT,GLOBAL_OWNER |
| CR-14.assurance.jit.close.v1 | mutation | MOD-02 / operator.jit | TENANT,GLOBAL_OWNER |
| CR-15.profile.create.v1 | mutation | MOD-02 / profile.self | GLOBAL_OWNER |
| CR-15.profile.read.v1 | query | MOD-02 / profile.self | GLOBAL_OWNER |
| CR-15.profile.update.v1 | mutation | MOD-02 / profile.self | GLOBAL_OWNER |
| CR-15.profile.publish.v1 | mutation | MOD-02 / profile.self | GLOBAL_OWNER |
| CR-15.profile.unpublish.v1 | mutation | MOD-02 / profile.self | GLOBAL_OWNER |
| CR-15.profile.delete.v1 | mutation | MOD-02 / profile.self | GLOBAL_OWNER |
| CR-15.profile.lookup.v1 | query | MOD-02 / profile.visible | GLOBAL_OWNER |
| CR-16.handle.availability.v1 | query | MOD-02 / handle.self | GLOBAL_OWNER |
| CR-16.handle.claim.v1 | mutation | MOD-02 / handle.self | GLOBAL_OWNER |
| CR-16.handle.release.v1 | mutation | MOD-02 / handle.self | GLOBAL_OWNER |
| CR-17.registry.register.v1 | mutation | MOD-06 / system.registry.configure | TENANT |
| CR-17.registry.dispatch.v1 | mutation | MOD-06 / system.registry.dispatch | TENANT |
| CR-18.rule.evaluate.v1 | mutation | MOD-05 / system.rule.evaluate | TENANT |
| CR-01.resource.update.v1 | mutation | MOD-01 / resource.configure | TENANT |
| CR-01.settings.read.v1 | query | MOD-01 / settings.read (SETTINGS) or moderation.protection.read (PROTECTION) | TENANT |
| CR-01.settings.update.v1 | mutation | MOD-01 / settings.configure | TENANT |
| CR-02.preferences.read.v1 | query | MOD-02 / preferences.self | TENANT,GLOBAL_OWNER |
| CR-02.preferences.update.v1 | mutation | MOD-02 / preferences.self | TENANT,GLOBAL_OWNER |
| CR-03.entitlements.read.v1 | query | MOD-04 / entitlements.read | TENANT |
| CR-04.form.draft.save.v1 | mutation | MOD-04 / form.draft | TENANT |
| CR-04.form.preview.v1 | query | MOD-04 / form.preview | TENANT |
| CR-04.onboarding.draft.save.v1 | mutation | MOD-04 / submission.self | TENANT |
| CR-06.migration.plan.v1 | discriminated | MOD-04 / migration.manage | TENANT |
| CR-06.migration.start.v1 | mutation | MOD-04 / migration.manage | TENANT |
| CR-06.migration.pause.v1 | mutation | MOD-04 / migration.manage | TENANT |
| CR-06.migration.resume.v1 | mutation | MOD-04 / migration.manage | TENANT |
| CR-08.restriction.apply.v1 | mutation | MOD-04 / moderation.restrict | TENANT |
| CR-08.restriction.lift.v1 | mutation | MOD-04 / moderation.restrict | TENANT |
| CR-10.diagnostics.read.v1 | query | MOD-06 / diagnostics.read | TENANT |
| CR-14.assurance.factor.enroll.v1 | mutation | MOD-02 / assurance.self | GLOBAL_OWNER |
| CR-14.assurance.factor.revoke.v1 | mutation | MOD-02 / assurance.self | GLOBAL_OWNER |
| CR-14.assurance.recovery.start.v1 | mutation | MOD-02 / assurance.self | GLOBAL_OWNER |
| CR-14.assurance.browser.start.v1 | mutation | MOD-02 / assurance.self | TENANT,GLOBAL_OWNER |
| CR-14.assurance.browser.complete.v1 | mutation | MOD-02 / assurance.self | TENANT,GLOBAL_OWNER |
| CR-11.ticket.start_review.v1 | mutation | MOD-04 / ticket.review | TENANT |
| CR-11.ticket.resolve.v1 | mutation | MOD-04 / ticket.resolve | TENANT |
| CR-11.ticket.escalate.v1 | mutation | MOD-04 / ticket.escalate | TENANT |
| CR-11.ticket.link_diagnostic.v1 | mutation | MOD-04 / ticket.link_evidence | TENANT |
| CR-11.ticket.list_messages.v1 | query | MOD-04 / ticket.read | TENANT |
| CR-11.ticket.list_assignees.v1 | query | MOD-04 / ticket.assign | TENANT |
| CR-11.ticket.get_availability.v1 | query | MOD-04 / support.availability | TENANT |
| CR-01.binding.read.v1 | query | MOD-03 / binding.read | TENANT |
| CR-03.interests.update.v1 | mutation | MOD-04 / interests.self | TENANT |
| CR-03.interests.read.v1 | query | MOD-04 / interests.self | TENANT |
| CR-04.form.versions.list.v1 | query | MOD-04 / form.configure | TENANT |
| CR-08.grant.read.v1 | query | MOD-04 / grant.read | TENANT |
| CR-08.grant.list.v1 | query | MOD-04 / grant.read | TENANT |
| CR-10.operation.list.v1 | query | MOD-07 / operation.read | TENANT |
| CR-11.appeal.review.v1 | mutation | MOD-04 / appeal.review | TENANT |
| CR-12.owner.transfer.v1 | mutation | MOD-01 / owner.transfer | TENANT |
| CR-13.correction.read.v1 | query | MOD-04 / submission.self | TENANT |
| CR-14.assurance.read.v1 | query | MOD-02 / assurance.self | TENANT,GLOBAL_OWNER |
| CR-12.owner.transfer.accept.v1 | mutation | MOD-01 / owner.transfer.accept | TENANT |
| CR-14.assurance.factor.enrollment.begin.v1 | mutation | MOD-02 / factor.enroll | GLOBAL_OWNER |
| CR-14.assurance.approval.revoke.v1 | mutation | MOD-02 / approval.revoke | TENANT,GLOBAL_OWNER |
| CR-14.assurance.jit.decide.v1 | mutation | MOD-02 / operator.jit.decide | TENANT,GLOBAL_OWNER |
| CR-14.assurance.jit.revoke.v1 | mutation | MOD-02 / operator.jit.revoke | TENANT,GLOBAL_OWNER |
| CR-14.assurance.recovery.decide.v1 | mutation | MOD-02 / security.recovery.decide | GLOBAL_OWNER |
| CR-16.handle.reissue.review.v1 | mutation | MOD-02 / handle.reissue.review | GLOBAL_OWNER |
| CR-02.bootstrap.session.establish.v1 | mutation | MOD-02 / bootstrap.identity.establish | GLOBAL_OWNER |
| CR-14.bootstrap.admit.v1 | mutation | MOD-02 / bootstrap.first_factor.admit | GLOBAL_OWNER |
| CR-14.assurance.recovery.authorization.read.v1 | query | MOD-02 / recovery.authorization.self | GLOBAL_OWNER |
| CR-01.initial_spaces.publish.v1 | mutation | MOD-01 / community.initial_spaces.publish | TENANT |
| CR-01.initial_spaces.read.v1 | query | MOD-01 / community.initial_spaces.read | TENANT |
| CR-06.migration.cancel.v1 | mutation | MOD-04 / migration.manage | TENANT |
| CR-06.migration.finish.v1 | mutation | MOD-04 / migration.manage | TENANT |
| CR-06.migration.read.v1 | query | MOD-04 / migration.read | TENANT |
| CR-01.custody.intake.v1 | mutation / SECRET_INTAKE | MOD-01 orchestrator; MOD-03 sealed store / binding.manage | TENANT |
| CR-01.custody.status.v1 | query / NORMAL | MOD-01 orchestrator; MOD-03 safe read / binding.custody.status.read | TENANT |


Migration request branch PREVIEW разрешает только session-authorized selectors/schedule: без expected_version/idempotency/security references, DRAFT/cohort/campaign не создаётся. COMMIT требует current signed purpose-bound preview_token, bilingual instruction, STEP_UP, CAS/idempotency и создаёт DRAFT. Start ACTIVATE допускает только DRAFT; AUTHORIZE_ENFORCEMENT допускает RUNNING после grace с отдельным proof intent и fresh preview. Read preview_for выдаёт token к exact campaign/version/binding/eligibility watermark; resume также требует preview и сбрасывает enforcement authorization. Signed preview не заменяет proof.

Restricted bootstrap.session требует durable signed nomination receipt и возвращает BOOTSTRAP_RESTRICTED session. project.create создаёт только STAGED tenant и provisional nomination claim; ACTIVE owner capability/tenant reads/external effects до factor-backed activation отсутствуют. Enrollment PENDING — выбранное chief integration spelling; S4 table ISSUED в enrollment трактуется superseded spelling, permit остаётся ISSUED. Source OTHER120; draft deadline=last committed write+7d, read/resume не продлевает.


### CE-R1-11 shared configuration CAS

Both initial_spaces.publish and resource.update CONFIGURE require input.expected_policy_revision, the current Community.version shared configuration token. It is not immutable InitialSpacePolicy.version1. Both writers lock that Community row, compare the token, replace its current pointer and increment Community.version atomically with their own target CAS. Reading resource version6 cannot authorize overwriting a newer policy pointer: B changes Community3→4, stale A using3 gets VERSION_CONFLICT even if resource remains6. No policy/item/resource write survives that failure. InitialSpaces read result.version is the shared Community token.

### WEBAUTHN-NETWORK-1 reachable browser ceremony

Existing enrollment.begin returns closed public_key_creation_options (challenge,RP,user,algorithms,UV,resident key,timeout,excluded credential IDs). Browser calls navigator.credentials.create with those options and posts raw base64url id/rawId/clientDataJSON/attestationObject to the authenticator_response branch of existing factor.enroll. Existing assurance.evaluate CHALLENGE returns nonnull public_key_request_options; navigator.credentials.get response id/rawId/clientDataJSON/authenticatorData/signature/userHandle posts to existing assurance.establish. No new or hidden HTTP route is required. Only the trusted server adapter validates RP/origin/challenge/type/signature/UV/counter/session/subject/audience, caps entire response16KiB and generates the immutable verified receipt. Existing receipt branch is for a previously server-owned adapter result with identical guards. Raw authenticator material is never common audit/event data. Invalid or expired ceremony returns FACTOR_REJECTED/INVALID_ARGUMENT without factor/proof creation; an exact accepted replay resolves the existing receipt, while a new intent cannot reuse consumed challenge. Deployment RP/IdP values remain typed installation inputs.

Proof status read includes binding: null for ACTIVE or unbound terminal history, LOCAL_MUTATION{mutation_receipt_id} XOR EXTERNAL_OPERATION{operation_id} for BOUND and bound EXPIRED/REVOKED history. Revocation/expiry never erases the immutable historical binding. The entity flat discriminator obeys the same XOR in every state.

### Current material decision map

Handle normalization/version1/cooldown30d+independent review follow S4 65ccb76. Ticket reopen uses selected7days after closed_at. Entitlements read authoritative current Plan/EntitlementGrant and S1/S4 quotas without a future approval gate. Ownership transfer remains staged until independently assured recipient acceptance; initial owner uses the restricted bootstrap path above. Pagination default25/max100/cursor15min is accepted under delegation. These individual decisions replace historical proposal language; credential candidates, form previews and Registry candidate validation retain their ordinary technical meaning.


FIRST_OWNER activation is the closed intent branch on CR-01.binding.activate.v1, using GLOBAL_OWNER restricted nominated session, project_id/bootstrap_permit_id/verified_enrollment_id and required proof+independent approval. Under one UnitOfWork tenant STAGED→ACTIVE CAS+1, new owner grant ACTIVEv1, session BOOTSTRAP→ACTIVE CAS+1 and proof LOCAL_MUTATION receipt commit atomically. It does not activate a bot binding or create an external Operation. Result exposes distinct tenant version/state, owner_capability_version/state, session_version/state and mutation receipt; ordinary BINDING intent remains TENANT-scoped rights-verified activation.

Capability acceptance returns newly created grant version1 and invitation_version=old invitation+1. capability.revoke has disjoint CAPABILITY/INVITATION target_kind selectors. Pending INVITATION cancellation serializes against acceptance on the invitation row, requires current issuer/scoped management and protected-role assurance, and returns that invitation REVOKED/version+1 without a phantom grant. Capability revocation additionally cascades descendant authority and pending invitations.


Draft save version classes are explicit: form.draft.save and rule.draft.save input/result write_mode CREATE selects absent identity, expected_version1 sentinel and new DRAFTversion1; UPDATE selects existing DRAFT and returns CAS old+1>=2. Create conflicts with existing identity; update cannot silently create. form.publish requires existing DRAFT form_id, publishes that same aggregate old+1 and freezes content; it does not fabricate an ABSENT publication target. Access grant.grant returns newly created GRANTEDversion1. These target-specific version rules replace generic mutation+1 assumptions.


### Invited privileged first-factor admission

CR-14.bootstrap.admit keeps two disjoint kind branches. FIRST_OWNER uses its existing signed nomination/control evidence and bootstrap_permit. INVITED_FIRST_FACTOR accepts source {kind:TEAM_INVITATION|OWNER_TRANSFER,parent_id,parent_version,issuer_epoch}; authenticated recipient/audience and independently approved protected role are resolved from current parent. Active tenant, addressed recipient, current issuer strong assurance/delegation/approval and zero active local factors are mandatory. Issue writes distinct invited_factor_permit ISSUEDv1 with expiry=min(now+300s,parent expiry), no nomination, staged project or lost-factor recovery fiction.

Existing enrollment.begin admission {kind:INVITED_FIRST_FACTOR,invited_permit_id} consumes that distinct permit; persisted factor_enrollment.admission_kind is mandatory and selects one of four exclusive source references. At issue, begin and completion recheck parent recipient/audience/version/issuer epoch/approval/authority/expiry. Completion yields VERIFIED enrollment and independent ACTIVE factor, no tenant privilege. Parent revoke before completion blocks factor issue; after completion factor remains an independent credential, but parent accept/action stays denied. Privileged capability.accept requires fresh factor-backed intent proof and independent approval before ACTIVE grant; owner-transfer acceptance similarly requires fresh recipient proof. Own admission status is the only new read permission; no tenant configuration/content read is granted by enrollment. Full positive and negative documentary fixtures: R1_AUTH02_VECTORS and unchanged S5 scope replay.

AutomationWindow.scope_kind is quota locality RESOURCE|TENANT, always within tenant_id. It is not AuthorityScope; GLOBAL_OWNER is rejected, and no nullable privacy/global-owner XOR applies. Privacy/session/consumer/receipt/preferences scope fields retain TENANT|GLOBAL_OWNER. Both original S5 full RESOURCE/TENANT instances are validated unchanged.

Delivery retry defaults max_attempts5 including initial attempt1, configuration hard ceiling10. Before attempt n>=2 use delays[minimum(n−2,4)] from [1,5,30,120,600]seconds; default5 attempts uses first four delays, hard10 repeats600 tail. Only current-authorized proven-unsent retry is allowed. UNKNOWN requires reconciliation, never this schedule. Provider retry_after may defer within deadline without increasing attempts. attempt_number is integer1..10; exhaustion yields terminal failure/manual review, not a new root.


## CE-R1-16 · isolated dynamic custody

Narrative-vector source disposition: `R1-A01-ADDITIONAL-RECOVERY` describes recovery of local product Identity factors; its historical OP label is superseded by the separate current OP/provider trust realm. A product RecoveryAuthorization cannot recover or appoint OP authority. `R1-A02-LOCAL-CONSUME` forbids a fabricated external Operation/effect-outbox item at the local publish commit. It does not prohibit the `RulePublished.v1` domain event already required by ST-038 or its atomic domain-event persistence/delivery. Later independently authorized event consumers retain their own admission/transaction rules. The vector file preserves both original texts and explicit source dispositions; runtime remains NOT_RUN.

Exactly `CR-01.custody.intake.v1` and `CR-01.resource.control.verify.v1` are allowlisted SECRET_INTAKE children. Registry requires each exact child’s own closed `secret_intake_policy`; marking another child SECRET_INTAKE, marking either child NORMAL, omitting its policy or substituting the other child’s policy is invalid. Existing nonsecret descriptors with omitted lane retain NORMAL compatibility. Select the exact descriptor and isolated parser before generic body parsing/capture; raw token never reaches an ordinary module handler. Custody intake exposes only `sealed_handler_input` after its bounded encrypted-persistence/sealing protocol. Resource control uses its distinct `EPHEMERAL_HANDLE_ONLY` policy from RESOURCE_ADMISSION.md: process-memory handle, bounded provider reads/deadline, no SQL/ciphertext persistence and no forwarding into custody. A successful control observation is not a custody receipt. Each child uses its exact `POST /v2/contracts/{command_id}` manifest2 path; no hidden endpoint or general secret-intake route is introduced. The following custody-specific lifecycle applies only to custody.intake; resource control retains its separately typed lifecycle.

Require same-origin HTTPS Origin+server-bound X-CSRF-Token, verified Secure HttpOnly session/audience, binding.manage, current resource control evidence, fresh purpose/resource/binding/version/credential-epoch/intent-bound strong proof and applicable independent approval. STAGE is bounded authorized setup after first-factor admission; restricted initial bootstrap session is denied. Token possession/getMe bot identity does not establish resource ownership. ROTATE must preserve intended current bot identity. Reject duplicate JSON keys, compression, unknown fields and body>4096bytes before persistence. Token is write-only ASCII1..256bytes in JSON body only; no URL/query/header/analytics/draft/error/provider-URL logging. UI clears field. Synthetic schema example is not a provider credential.

T0 atomically writes encrypted PENDING_VALIDATION sealed_credential and custody_intake, keyed-MAC identity, external SEALED nonce-reservation projection, safe audit/idempotency and a REAL intake admission MutationReceipt; proof ACTIVE→BOUND LOCAL_MUTATION points to this real receipt before any getMe I/O. Intake may return PENDING_VALIDATION with no usable custody_receipt_id. Worker leases/fences the same intake, validates getMe outside SQL and clears transient plaintext. T1 obtains externally resealed verified-bot ciphertext outside SQL, rechecks SAME bound proof/admission receipt/current control/session/credential epochs and external seal, then atomically publishes STAGED credential+ISSUED custody receipt+VERIFIED intake. No second proof consumption. Provider uncertainty gives RETRYABLE_VALIDATION/CREDENTIAL_UNVERIFIED with no usable receipt, not membership UNKNOWN; failure never frees the already committed proof binding. Wrong bot rotation preserves prior credential.

CR-01.custody.status.v1 is a NORMAL read, not a secret-read capability. Current actor/session/audience/scope must match own intake; foreign/hidden returns neutral NOT_FOUND. It consumes no proof, performs no Telegram getMe, decrypt or mutation; current signed custodian publication status may be read for conservative readiness. original_request_id maps the persisted scoped unique custody_intake.original_request_id; custody_receipt_id maps the same owned intake. Safe DTO separates intake state/version, nullable custody receipt ID/state/current version, verified bot identity, credential version and expiry. PENDING_VALIDATION/VERIFYING/RETRYABLE_VALIDATION/REJECTED/EXPIRED/REVOKED remain distinguishable without exposing provider errors or secret metadata. VERIFIED history may contain consumed/expired/revoked receipt; it never grants reuse.

Stage and rotate accept canonical custody_receipt_id only, never raw token, client credential_ref or client bot_id. Server resolves through MOD-03 custody port and CAS-consumes ISSUED receipt with exact tenant/actor/audience/purpose/intent/resource/binding/version/epoch/control/expiry checks. Rotate switches local current credential and fences/revokes old local reference atomically; provider-side token invalidation is separately confirmed. Dynamic ciphertext writes use restricted MOD-03 store, never write mounted deployment KEK files. Exact four custody entity schemas and four IP write schemas mirror §09. AES-GCM ReserveNonce/Encrypt/Seal is owned by the independently current S4 CUSTODY-LEDGER-1 custodian outside SQL. Local nonce rows are projections only; exact external reservation/key/material/store-generation references accompany ciphertext. Failed SQL publication burns its allocation. Expiry/revoke prevents resolution before purge/restore; safe status recovers lost response without token re-entry.

Stage A established the bounded interface. Current stage-B complete public/internal/entity/branch fixtures and reproducible checks are in CE16B_CONTRACT_CHECKS.json and checks/check_stage_b_contracts.py. They execute documentary schema/accounting checks only; no product handler, real credential, SQL or provider call is executed.


## Stage-B current protection, evaluator and custody closure

resource.update has disjoint CONFIGURE, PROTECTION_START and PROTECTION_STOP intents. CONFIGURE retains ResourceCAS+shared Community.version policy token. START requires moderation.protection.manage+AUTH01, reads locked Resource.version via envelope expected_version and latest generation via expected_mode_generation, creates a NEW ProtectionModeversion1/generationprevious+1 without incrementing Resource.version. STOP compares selected Mode.version/generation, commits same-mode STOPPEDversion+1 and unsent generation fence; authorized terminal replay keeps version unchanged. settings.read viewPROTECTION requires moderation.protection.read and returns resource_version,last_generation,current_mode/history with closed expiry/coverage/counter fields; omitted view retains SETTINGS. These protection branches preserve their original IDs. CE22 now adds explicit resource register/control.verify/read described in RESOURCE_ADMISSION.md.

Protection records are ProtectionMode,NewcomerObservation,ProtectionFact,ProtectionModeItem with source-baseline97entity/1265field coverage (current99entity/1333field inventory below). Verified join history is committed independently of mode; facts require current ACTIVE exactgeneration and nonexpired episode. Count100/minute1000/mode yields LIMITED with no additional individual fact or intent. Newcomer kind NEWCOMER_PROTECTION_REVIEW is distinct from flood count/window facts. NoticeSuppression FLOOD/PROTECTION keys use rolling next_eligible_at=last_accepted_at+24h; UTC date is secondary only, UNKNOWN never refunds. E1 RESERVED schema explicitly forbids action/event allocations, actual/refund/plan and requires unproven completion; E2 settles exact proven accounting, ambiguous COMMITTED/CLOSED retains upper charge without refund. Pre-budget STOPPED EvaluationCommit has nullreservation,zerocharge/allocations and nullplan. Dynamic accounting equality is checked in finite phase vectors rather than falsely claimed as a JSON Schema cross-field feature.

Before external nonce/seal calls the trusted adapter uses custody-prepare-port.schema.json: custody.prepare.admit/status with strict signed PrepareCase,MAC/keyversion,scope/actor/audience/proofintent/epochs and stable candidate/payload IDs. No raw token/preimage enters that port. One current case per proof/intent,10prepares/subject/rolling60s,2live/resource,expiry=min(proofexpiry,now+300s); uncertain allocation/seal is burned/quarantined, never automatic newcandidate/version. LocalT0 verifies the signed current exactcase and epochs and publishes real admission/proofbinding. Published S4 7a8c8d4daec600afb48b1dab4c146dda4eba5fb6 adopts the external PrepareCase inventory and verified continuation. Exact source definitions are imported in custody-preparation-continuation.schema.json; their synthetic vectors do not implement the custodian.

Root CE-R1-CUSTODY-01 at5ab1c8a controls custody retention: candidate expiry<=T0+300seconds; published receipt expiry=min(publication+300seconds,intake expiry). Never-activated unused/failed/revoked candidate ciphertext is purged after earlier terminal invalidation or expiry by scan<=60seconds, giving hard live candidate deadline<=created_at+360seconds. ACTIVE credentials are excluded from candidate/orphan purge; a previously ACTIVE credential later revoked receives revoked_at expiry and purge by revoked_at+60seconds, never its old candidate deadline. Immediate authority denial is independent of cleanup. Minimal nonsecret tombstones remain>=37days and all unresolved/restore references; immutable encrypted backups retain30days under current restore/key-revocation barriers. A missed live purge deadline is a reportable breach, not authority extension. The prior24-hour unused-ciphertext policy is superseded.


## Post-B root corrections CE17–19 and source provenance

privacy-checkpoint completion_request.current_store_generations includes RESTORE. Completion requires exact sealed nonempty consumers, target/scope/watermark revisions and current store generations. Full TENANT and GLOBAL_OWNER vectors contain allfive lanes; a RESTORE generation mismatch leaves confirmed=false/affected reads closed even when SOURCE/PROJECTION/JOBS/CACHE are applied. Boolean flags or stale ACKs cannot reopen a restored store.

Trusted internal contexts identify dispatch_origin, selected canonical command_id,contract_version1 and manifest_version2 from the Registry descriptor. Direct REGISTRY context must name an actual current child; internal service/verified-ingress contexts carry null command/version instead of a fabricated public root. The idempotency writer accepts Registry context only. Source selectors never copy CR17 input.command_id. Tagged scope/actor/child/version/target/key uniqueness is nullsafe; absent create uses canonical null target_key and is reserved atomically before allocate/commit. Client request IDs or random receipt PKs do not define replay uniqueness. SECRET_INTAKE checks private keyed MAC before replay; common digest excludes raw token.

AuthChallenge.scope and StepUpProof.scope hold a closed ChallengeIntentScope: server-resolved tagged scope,canonical action/child+versions,typed target/mode/version,immutable intent identity,payload commitment,computed intent digest,applicable epoch snapshots and deadline. No undeclared Intent table is assumed. evaluate input.intent_hash is only a payload commitment. For the declared finite normalizer, intent_digest=SHA256(RFC8785({actor_id,audience,admitted_scope_snapshot})), where snapshot includes the candidate commitment and all immutable admitted fields except intent_digest itself. Actual protected canonical NONSECRET input must hash to payload_commitment before proof binding; selectors/hash never confer authority. Custody proof covers only purpose/resource/bindingversion/credentialepoch/control/opaque intent metadata; raw token/plain token hash is excluded, and later private keyed MAC distinguishes secret payloads. Proof copies the admitted challenge digest. Session/membership/binding/identity epoch changes deny use; they never refresh a proof snapshot. Nonapplicable membership/binding dimensions are explicitly null, GLOBAL_OWNER subject comes only from server identity. TeamInvitation.capabilities stores closed action/resource/expiry permission entries, preserving narrowed delegation for acceptance.

### Exact custody verified continuation

The S4 PrepareCase remains version1 for initial encrypted payload. Confirm T0_PARENT with the actual local admission MutationReceipt before getMe; parent must be externally PUBLISHED. Persist prepare_ref at localT0. The trusted getMe verifier signs the exact GetMeVerificationAttestation over v1 credential/reservation/local receipt/bot/context; persist that entire immutable body BEFORE external verification.record append, so lost ACK replays the same bytes. CustodyVerifiedPrepareRequest then obtains exactly one PreparePhase VERIFIED_RESEAL credentialversion2/payloadid; persist verified_phase_ref BEFORE its external ReserveNonce/Encrypt/Seal. Lost admit reply reuses stored parent+attestation and returns the same phase. LocalT1 uses the same bound proof and commits v2 ciphertext plus ISSUED receipt; confirm T1_VERIFIED_PHASE with the actual custody receipt afterwards. Imported GetMeVerificationAttestation,PreparePhase,VerifiedPrepare and Confirm request/result/error definitions are unchanged S4 shapes, not new local records or public children. Initial unbound STAGE maps the server-owned CREATE absent-binding branch to prospective external binding_epoch1/expected_version1; proof snapshot N/A remains null, and locked absence/version guards still apply.

Public custody results separate SQL intake state from current usability. VERIFIED+ISSUED with external phase still SEALED/confirmation pending returns receipt_usable=false/readinessEXTERNAL_CONFIRMATION_PENDING; only current PUBLISHED parent+phase and valid scope/epochs/expiry can return READY/true. External unavailability remains notready. Consumed/expired/revoked history is TERMINAL/false. This safe projection never replaces the independent consume barrier. The three durable source fields prepare_ref,verification_attestation,verified_phase_ref make every continuation replay addressable without token re-entry or a hidden tuple lookup.


## Current personal CE22 / OP / source integration

The preserved d8 source cut contained143 public IDs (129 prior children,10 exact OP children,3 resource admission/read children and1 GLOBAL_OWNER profile deletion status read). Current catalog has146: it additionally includes the protected export-download receipt producer and2 exact OP_CASE readers; these are accepted-function source closures, not new product scope. RESOURCE_ADMISSION.md owns the reachable logical first-primary/same-tenant R2 setup→independent provider control protocol, exact schemas/writers/CAS/receipt/read/UNKNOWN/restore boundaries. OP_INTEGRATION.md imports exact S4 b32429d healthy-entry and separate cold-restore sources, with a closed OP_AUTH/OP_CASE transport and no tenant/install inheritance. SEMANTIC_SOURCE_CORRECTIONS.md names all14 S5 dispositions and the S2 projection/UX deltas. Current data/state/event inventories supersede historical count statements. No105-feature scope expansion, runtime/SQL/provider/crypto/live/deploy/independent acceptance is claimed.

Ordinary startup, OP login/proof, product reads/mutations, workers and independent bootstrap apply exact COLD_RESTORE DOC-P04: current NORMAL head/control/generation and common prerequisites; genesis fence0/NULL case/NULL lease needs no nonexistent ACK; any post-cold fence>=1 requires retained COMPLETED case/exact target/current-generation signed ACK and all final receipt/privacy/consumer/key/UNKNOWN/invalidation barriers. All other combinations deny. Cold records/leases/proofs are distinct and outside application backup; no restored local OP/tenant token grants recovery authority.


## Current cold-genesis predicate (S4 34f4a806)

Ordinary readiness requires current external RecoveryControl NORMAL and matching head/control generation. Exact initial genesis NORMAL/fence0/case=NULL/lease=NULL has no restored target and requires no nonexistent RecoveryReadyAck; verified installation/config/schema/current authority gates still apply. After any fence>=1, NORMAL additionally requires retained completed case and exact current-generation target RecoveryReadyAck. RESTORE_LOCKED/REOPEN_PENDING, missing authority or stale ACK denies. No import/reset may return a used control to genesis. This explicit branch supersedes earlier unconditional ACK wording in this document.


## D2-RESUME-01 common security interface preview

Semantic source: S4 preview3d98f0279461010759d1ccc9b2d27fbe74bf9883, evidence/stream-4/resume-01/INTERFACE_PREVIEW.md. Exactly two assigned-case read children supplement the existing four OP_CASE mutations: CR-14.assurance.jit.read.v1 and CR-10.op.case.diagnostics.read.v1. They use POST /v2/op/contracts/{exact child} on op_public_origin, private current OpSession stripped before handler, no tenant/install cookie or deployment-JIT inheritance. A separate read descriptor branch uses CURRENT_OP_SESSION_AND_ASSIGNED_CASE_READ; the four existing mutation proof bindings are unchanged. Own assigned-case PENDING/terminal/no-grant status is reachable without ACTIVE JIT. Diagnostics additionally needs OPEN case, exact current ACTIVE approved product JitGrant with diagnostics.read and operation/resource inside both subsets. Fixed owner reader returns closed redacted fields only, at most10 rows and8192bytes; every cursor page reauthorizes current case/grant/session/privacy. Required security read audit failure denies. No product mutation/proof consumption/new grant/Operation/outbox occurs.

Bootstrap public selectors stay unchanged. The private COORD-provider-binding.v1 and COORD-session.v1 receive bootstrap_receipt:VerifiedTelegramBootstrapReceipt only when trusted_context.command_id is CR-02.bootstrap.session.establish.v1. The same primary UOW consumes the exact final verifier receipt once and creates/resolves Identity, VERIFIED TELEGRAM ProviderBinding, nomination and restricted Session with audit/dedup. Normal verified BYOB initData remains a distinct source arm. Provider evidence is S4's nonce-bound Telegram Login RS256 signed profile.id under fixed issuer/JWKS/client/current policy, not legacy HMAC treated as nonce-bound, OIDC sub, client UID, getMe or generic signed internal identity. S4 owns the private receipt/schema/store/verifier/replay security semantics; these common refs require its exact source and final readback before completion.


Current security source is S4 673a987ed51926452e4e9a107049bc1e5fb7e191 (OP_S3_DELTA.md D2-RESUME-01), superseding the earlier interface preview. Full private dependencies are included byte-exact; actual common source integration is not independent acceptance.

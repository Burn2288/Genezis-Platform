# RuleSpec и bounded evaluator

D2-S4-04. Нормы ACCEPTED — RULE-BOUND-01, MOD-05, SEC-06, единая семантика SIMPLE/ADVANCED. Candidate параметров ниже PROPOSED, решение интегратора и Q-14/Q-16. Источник — BASELINE_EXCERPTS EX-08/09 на 3516eb4c6c9bd5ae500489d87fc3ab6a779dc6fd и принятый D1 cff2e1bce49084af8aed615217e292dd752ca9ed.

RuleSpec хранит ruleId, tenantId, resourceId, version, enabled, trigger, predicate, actions и limitsVersion. Все ID opaque string 1..128, version positive integer. Никакой клиентский selector не даёт полномочий. Единственный владелец — Moderation. Уникальный ключ (tenantId, ruleId, version), immutable published versions, current pointer обновляется CAS. Поля неизвестной схемы запрещены. Авторитетные actor, scope и эпохи вычисляются общим dispatcher.

## Candidate языка и лимитов

Predicate — ограниченное дерево all/any/not, eq, contains, in, regex. Поля разрешены только event.type, event.text, event.contentType и subject.isNewcomer, полученные разрешённым портом. Отсутствующее поле даёт false, not(false) даёт true. Сравнение строк exact Unicode, contains literal case-sensitive. Regex — RE2-compatible bounded engine, backreferences/lookaround запрещены. Внешние запросы, импорт, код, доступ к credentials, часам и глобальному профилю запрещены. Действия — warn, review, restrict с целочисленным durationSeconds и измерением sendMessages. Scope темы ограничивает выбор входа, а мера применяется только при поддержке ресурса.

Candidate limitsVersion=1: JSON input 65536 bytes UTF-8, text 4096 UTF-8 bytes, rule 32768 bytes, 128 predicate nodes, depth 8, 16 actions, regex 256 UTF-8 bytes, in list 32 strings по 128 scalars. Runtime 10000 logical units и 10 ms monotonic deadline, 1 MiB evaluator memory. eq/contains стоят 1+число просматриваемых scalars, regex 10+число обработанных engine transitions. Все операции обязаны иметь инструментируемую конечную стоимость. Корневая цепочка ограничена depth 4, 8 action intents и 100000 units. Эти численные значения PROPOSED, наличие ограничений ACCEPTED.

## Операции

Общий request несёт contractId, requestId, idempotencyKey для мутации, tenantId/resourceId как selectors и expectedVersion. HTTP candidate POST /v1/rules/{ruleId}/{action}, Content-Type application/json, серверная session cookie. Result имеет requestId, status, ruleVersion, evaluationId или operationId при внешнем намерении. Error имеет code, retryable, correlationId, без сырого входа. Невидимый и отсутствующий объект — NOT_FOUND. Остальные ошибки INVALID_ARGUMENT, VERSION_CONFLICT, FORBIDDEN, STEP_UP_REQUIRED, RULE_INVALID, RULE_BUDGET_EXCEEDED, RULE_RECURSION_BLOCKED, RULE_DISABLED, TEMPORARILY_UNAVAILABLE.

| ID | Request additions | Authority / tx / result |
| --- | --- | --- |
| CR-09.draft.v1 | spec, expectedVersion | rules.draft; CAS draft + audit, version+1. |
| CR-09.preview.v1 | spec, sampleEventId | rules.preview и право читать sample; никаких изменений кроме redacted audit/evaluation record; status MATCH/NO_MATCH/STOPPED, proposedActions только после полного успеха. |
| CR-09.publish.v1 | draftVersion, expectedVersion, stepUpProofRef | rules.publish, AUTH-01; compile, проверка прав и обеспечимости; атомарно published immutable version + current pointer + audit + RulePublished outbox. |
| CR-09.rollback.v1 | sourceVersion, expectedVersion, stepUpProofRef | Те же проверки publish; новая версия с копией содержимого source, никакой автоматической отмены прежних мер. |
| CR-09.disable.v1 | expectedVersion, reasonCode | rules.disable, scoped operator JIT при OP; CAS enabled=false + revocation watermark + audit. Неотправленные intents блокируются runner. |
| CR-18.evaluate.v1 | ruleId, ruleVersion, eventId, causeRootId, mode=RUNTIME | Только доверенный ingress/dispatcher. Проверить scope/поколение и enabled; загрузить bounded snapshot. Успех атомарно evaluation + plan + causal reservation + audit/outbox; failure evaluation STOPPED без плана. |

CR-18 causal context создаётся сервером для внешнего ingress. Производное событие наследует root, depth, path и root budget. Клиент не задаёт root authority. Пара (ruleId,version) повторно на активном пути запрещена. В одной транзакции root ledger резервирует стоимость и число выходов CAS/lock, включая параллельные ветви. Не хватает квоты — весь текущий план отбрасывается. Успешные предыдущие evaluations остаются отдельными фактами. Evaluator возвращает allowlisted intent, runner заново проверяет права, правило, epoch, ограничения и proof. Возможная отправка даёт UNKNOWN до сверки.

Idempotency для мутаций — tenant/actor/contract/target/key, semantic payload hash, candidate retention 7 days PROPOSED. Повтор после проверки текущей видимости возвращает прежний результат. Другой payload — IDEMPOTENCY_CONFLICT. Evaluate dedup — tenant/ruleVersion/eventId/mode, marker и plan атомарны. Restore сначала применяет выключения и revocation watermarks. Потеря хранилища до commit даёт retryable отказ без принятого эффекта.

Пример request — {"contractId":"CR-18.evaluate.v1","requestId":"req1","ruleId":"r1","ruleVersion":1,"eventId":"e1","causeRootId":"root1","mode":"RUNTIME"}. Событие message с text="sale" и predicate contains(event.text,"sale") даёт MATCH, один warn intent. Повтор e1 возвращает прежний evaluation после проверки scope. Цепочка r1→r2→r1 с новыми eventId даёт RULE_RECURSION_BLOCKED, ноль intents текущей оценки. Превышение 10000 units даёт RULE_BUDGET_EXCEEDED, ноль текущих intents. Повтор с другим payload — IDEMPOTENCY_CONFLICT. Эти примеры являются документальными векторами, продуктовый runtime NOT_RUN.

A-59 покрывает размер, regex, глубину, параллельную квоту, цикл, kill switch и отсутствие частичного плана. FUNCTIONAL_TEST использует synthetic event/clock/effect adapter; STANDARD проверяет durable reservation/restart/revoke; HIGH_PRODUCTION — ограниченную нагрузку, tenant isolation и измеренный worst-case cost. Пороговые значения утверждаются до исполнения соответствующего уровня.

## Типы и конверты child operations

Candidate transport mappings below are PROPOSED. All timestamps are RFC3339 UTC ending Z. OpaqueId is a nonempty string of at most 128 characters. PositiveVersion is integer >=1. No optional field accepts null. Every object rejects unknown properties. Text lengths count Unicode scalars; byte limits are checked on original UTF-8 before JSON parsing.

RequestContext is server-owned and never accepted as body authority. It contains actorId, actorKind HUMAN/SYSTEM/OP, tenantId, resourceId, botAudience, sessionEpoch, capabilityEpoch, bindingEpoch and correlationId. A tenant/resource route selects an object to check. Subject, roles, MFA assurance, approvals and JIT are derived from authenticated authoritative records.

MutationHeader contains requestId OpaqueId, idempotencyKey OpaqueId, expectedVersion PositiveVersion. Create draft uses expectedVersion=1 against an explicit empty aggregate initialized at version 1 and returns version 2. A missing aggregate is created only through the owner configuration operation; draft mutation never implicitly creates tenant ownership. Error envelope contains requestId, code string enum below, retryable boolean, correlationId OpaqueId. details may contain only fieldPath string <=128 and limitName enum; no source text, tenant ownership or hidden-object identifiers.

| Child ID / transport | Exact body beyond route ruleId | Success response |
| --- | --- | --- |
| CR-09.draft.v1 / PUT /v1/rules/{ruleId}/draft | MutationHeader + spec RuleSpec | requestId, status=DRAFT_SAVED, draftVersion PositiveVersion, ruleId. Stored draft may contain only structurally and statically valid schema; enabled does not activate it. |
| CR-09.preview.v1 / POST /v1/rules/{ruleId}/preview | requestId, draftVersion PositiveVersion, sampleEventId OpaqueId | requestId, evaluationId OpaqueId, status=MATCH/NO_MATCH/STOPPED, reasonCode enum or absent on success, proposedActions array <=16, consumedUnits integer >=0, inputVersion PositiveVersion. proposedActions empty for NO_MATCH/STOPPED. |
| CR-09.publish.v1 / POST /v1/rules/{ruleId}/publish | MutationHeader + draftVersion PositiveVersion + stepUpProofRef OpaqueId | requestId, status=PUBLISHED, ruleId, publishedVersion PositiveVersion. There is no external effect or external operation ID from publication itself. |
| CR-09.rollback.v1 / POST /v1/rules/{ruleId}/rollback | MutationHeader + sourceVersion PositiveVersion + stepUpProofRef OpaqueId | requestId, status=PUBLISHED, ruleId, publishedVersion PositiveVersion, copiedFromVersion PositiveVersion. New version always exceeds current. |
| CR-09.disable.v1 / POST /v1/rules/{ruleId}/disable | MutationHeader + reasonCode OPERATOR_STOP/BUDGET_FAULT/INCIDENT | requestId, status=DISABLED, ruleId, ruleVersion PositiveVersion, revocationWatermark PositiveVersion. No automatic reversal of applied effects. |
| CR-18.evaluate.v1 / internal Moderation.evaluate | requestId, ruleId OpaqueId, ruleVersion PositiveVersion, eventId OpaqueId, causeRootId OpaqueId, mode=RUNTIME | requestId, evaluationId OpaqueId, status=MATCH/NO_MATCH/STOPPED, reasonCode if STOPPED, planId OpaqueId only for MATCH with nonempty plan, consumedUnits integer >=0. Effect IDs are obtained from the persisted plan items after authorized dispatch. |

The earlier preview input shorthand spec is superseded by draftVersion in this table. Preview always evaluates the selected saved immutable draft snapshot, eliminating divergence between reviewed and published bytes. Semantic payload includes contract ID/version, rule route, expected/draft/source versions and normalized body excluding requestId. A new requestId with the same key and semantic payload remains a replay. The proof reference is bound to the stored operation intent fingerprint and cannot be swapped to change that intent.

## Authority and exact failures

| Condition | Code / retryable | Side effect |
| --- | --- | --- |
| Invalid JSON, unknown property, over-limit bytes or wrong type | INVALID_ARGUMENT / false | No record accepted. |
| Unknown or hidden tenant/resource/rule/sample/source version | NOT_FOUND / false | Same public shape and bounded response path. |
| Existing visible object, actor lacks action right | FORBIDDEN / false | No mutation; redacted denial audit when storage available. |
| Publication without proof or with expired proof | STEP_UP_REQUIRED or STEP_UP_EXPIRED / false | No publication. |
| Wrong proof actor/audience/intent, revoked proof or JIT | FORBIDDEN / false | No mutation; no proof detail. |
| expectedVersion differs | VERSION_CONFLICT / false | No aggregate change; caller rereads allowed current state. |
| Reused key with different semantic payload | IDEMPOTENCY_CONFLICT / false | Original result remains authoritative. |
| Forbidden operator/action, unsupported regex or static complexity | RULE_INVALID / false | Draft/publication rejected, previous current version retained. |
| Dynamic computational or root quota exceeded | RULE_BUDGET_EXCEEDED / false | Evaluation STOPPED, zero current intents. |
| Repeated rule/version in causal path or missing trusted provenance | RULE_RECURSION_BLOCKED / false | Evaluation STOPPED, zero current intents. |
| Disabled version/watermark conflict | RULE_DISABLED / false | No new plan, pending plans invalidated by runner. |
| Authoritative storage, audit, quota ledger or proof unavailable | TEMPORARILY_UNAVAILABLE / true | No new accepted mutation or execution plan. |

Stopped evaluation is a successful request envelope with STOPPED and reasonCode because an authoritative evaluation record exists. Pre-admission failures use the error envelope. Preview deadline exhaustion similarly returns STOPPED if that record is durably committed. If durable outcome cannot be confirmed, caller retries the same request identity and obtains its admitted outcome; no claim of an external UNKNOWN is made by evaluator alone.

## Authoritative records and transactions

| Record / owner | Fields and keys | Lifecycle |
| --- | --- | --- |
| RuleAggregate / Moderation | PK tenantId,ruleId; resourceId, aggregateVersion, draftVersion, currentPublishedVersion optional, enabled, revocationWatermark, updatedAt | Aggregate CAS serializes publish/rollback/disable. resourceId cannot change within an aggregate. |
| RuleVersion / Moderation | PK tenantId,ruleId,version; spec, specHash SHA256 hex64, compilerVersion PositiveVersion, limitsVersion, authorId, createdAt, state DRAFT/PUBLISHED | Immutable snapshot. Published reference requires completed validation. |
| Evaluation / Moderation | PK tenantId,evaluationId; unique tenantId,ruleId,ruleVersion,eventId,mode for runtime; inputSnapshotRef, causeRootId, state, consumedUnits, reasonCode optional, planId optional, createdAt | PENDING becomes MATCH/NO_MATCH/STOPPED atomically with audit and plan. Failed uncommitted attempts may rerun under the same identity. |
| CausalRootLedger / Moderation | PK tenantId,causeRootId; originIngressId, maxUnits, reservedUnits, maxEvents, reservedEvents, expiresAt, state OPEN/CLOSED | Root created from verified ingress once. All descendants share quota. Closed roots reject new descendants. |
| Plan / Moderation | PK tenantId,planId; evaluationId unique, ruleVersion, rootId, state READY/DISABLED/DISPATCHED, createdAt | Contains bounded items with index 0..15, action DTO, target scope and decision fingerprint. Each item receives an external Operation only at durable runner admission. |
| RuleAudit / Audit | eventId, aggregate ref/version, actor ref, contract ID, correlationId, reasonCode, timestamp | Redacted, scoped; no raw message or full regex/input copied into generic diagnostic feed. |

Publish transaction locks aggregate and validates expectedVersion, current actor/proof/approval and selected draft hash. It inserts immutable published version, changes current pointer/version, records proof-to-intent binding, audit and RulePublished outbox in one commit. Rollback has the same transaction with source snapshot copied into a new revision. Disable atomically advances aggregate and revocation watermark, records audit and RuleDisabled. Existing runner items reference version and watermark and recheck before sending.

Evaluate transaction begins with a scoped immutable input snapshot and version. The evaluator computes a tentative plan within local bounds. Commit locks root ledger, verifies root state/depth/path/current rule watermark, checks remaining shared quota, reserves actual units and outgoing events, writes Evaluation final state, Plan items and EvaluationCompleted outbox plus audit. Parallel evaluations cannot oversubscribe root budget. If remaining quota is insufficient, commit stores STOPPED without plan and charges bounded consumed computation to prevent free repeated work. Saturation closes the root. NO_MATCH also charges consumed units. Preview uses a distinct local preview budget and no runtime causal quota or domain outbox.

Candidate expiry policy PROPOSED: root ledger stays OPEN for at most 24 hours from verified origin. New descendants cannot extend expiresAt. Closed ledger, dedup markers and evaluation result metadata retained 7 days; raw authorized input snapshot retained at most 24 hours, shorter where source privacy policy requires. Garbage collection may remove input before redacted metadata. Before removing a root, persist a closed-root marker through the longest accepted delivery/replay horizon. Late replay without its marker is rejected and routed for manual review rather than receiving a fresh budget. Policy values require Q-13/Q-16 approval and coordination with durable inbox retention.

## Event envelopes and external correlation

RulePublished.v1, RuleDisabled.v1 and EvaluationCompleted.v1 contain eventId OpaqueId, schemaVersion=1, tenantId, resourceId, aggregateId, aggregateVersion PositiveVersion, correlationId, causationId, occurredAt UTC, and payload restricted to ruleId/version, evaluationId, status/reason and planId when present. Producer Moderation; consumers Audit, runner and scoped projections. Delivery at least once through outbox; consumers deduplicate tenantId/eventId. Per-aggregate version orders mutations; cross-aggregate arrival order creates no authority. Unknown event schema version is parked in bounded manual queue without executing effects. Replay rechecks current visibility and revocation before rebuilding projections or dispatching.

A Telegram event is assigned a causal root only by verified ingress with binding epoch. A message that resembles a bot output cannot be treated as a proven callback or descendant by text matching. Correlation uses stored attempt/provider identifiers where available. If an observation may be a consequence of an own external effect and causal linkage is uncertain, quarantine it from effect-producing automation. It may update an authorized observation/read model or enter manual review, but receives no fresh automation root and cannot replenish the exhausted chain budget. Only a verified independent ingress event may create a new root. Candidate additional per-resource automation ceiling is PROPOSED: 100 effect intents and 1000000 evaluator units per fixed UTC minute, shared atomically across all roots; exhaustion suppresses new plans until the next window, without retry fan-out. Per-tenant candidate ceiling is 1000 effect intents and 10000000 units per UTC minute. Both ceilings apply in addition to per-root budgets, with zero partial current plan on failure. Uncertain observations remain quarantined until evidence proves independence or a specifically authorized manual action supplies a new reviewed intent. No observation may resurrect a closed action intent. A possibly sent warn/restrict effect belongs to runner Operation/Attempt, with UNKNOWN on ambiguous delivery. Evaluation MATCH remains a local fact and does not assert Telegram success.

## Concrete conformance vectors

Valid RuleSpec example is recorded in schemas validation below. Request CR-09.publish.v1 with draftVersion=3 and expectedVersion=5 succeeds as publishedVersion=6 only with current rules.publish and proof bound to this exact intent. Concurrent second request expectedVersion=5 returns VERSION_CONFLICT and does not create version 7. Rollback sourceVersion=2 at currentVersion=6 creates version 7 and leaves effects of versions 2..6 untouched. Disable while a plan is READY advances watermark and makes runner refuse unsent items. If an attempt already may have sent, disable cannot turn UNKNOWN into proven absence.

Semantic-negative vectors: contains(subject.isNewcomer,"true") returns RULE_INVALID because boolean field forbids text operator; restrict without duration/dimension is schema-invalid; regex with backreference is RULE_INVALID at compile; 129 total nodes is RULE_INVALID even if JSON Schema individually accepts branch lengths; a trusted chain repeated r1/version1 returns RULE_RECURSION_BLOCKED despite changed eventId. With root remainingEvents=1, two concurrent plans of one event yield one reservation and one STOPPED. A disabled version evaluated after restore returns RULE_DISABLED before any action plan.

Document validation performed with Python jsonschema Draft202012Validator 4.26.0. Meta-schema check succeeded; the valid RuleSpec above accepted. Five negative schema vectors rejected: unknown field, nonpositive version, restrict missing duration, boolean text operator, ID too long. These checks validate documentation/schema only. Semantic budgets and race vectors remain NOT_RUN product checks.

Valid JSON fixture

```json
{
  "ruleId": "r1",
  "tenantId": "t1",
  "resourceId": "chat1",
  "version": 1,
  "enabled": true,
  "trigger": "MESSAGE",
  "predicate": {
    "op": "contains",
    "field": "event.text",
    "value": "sale"
  },
  "actions": [
    {
      "type": "warn"
    }
  ],
  "limitsVersion": 1
}
```


Final shared PROPOSED candidate P-R1-04: at most16 rules per evaluation batch, causal depth4 and8 committed action intents per root. Per-rule evaluation is the atomic no-partial-plan unit. Fields inspected by regex are at most4096 UTF-8 bytes, pattern256 bytes. Ledger counts action intents, not provider callback events. Canonical wire mapping is CR-09.rule.* and CR-18.rule.evaluate.v1 in S3 dba61c5. S4 short IDs above are draft aliases. Root quota, cost and GC parameter reconciliation remains D2-W3-S4-04 OPEN.

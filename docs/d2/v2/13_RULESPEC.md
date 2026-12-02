# RuleSpec, stateful moderation and durable bounded evaluation

This is the current normative rules layer for D2 correction R1, replacing §13 v1. Source snapshot `ea3167e` and accepted D1 `cff2e1bce49084af8aed615217e292dd752ca9ed` preserve RULE-BOUND-01, MOD-05, SEC-06, U-06 and FC-MOD-ANTI-FLOOD. OWNER_DELEGATION permits chief engineer selection of recommended documentary parameters. The parameter set RULES-2 below is selected for integration under that delegation, with status ACCEPTED_UNDER_OWNER_DELEGATION. It does not claim that the owner personally selected these values. Real deployment identities, credentials and measured performance are deployment inputs.

Physical entity schemas, DDL, public command schemas and state tables are maintained by Stream 3. [RULES_DELTA](evidence/stream-4/RULES_DELTA.md) supplies their exact semantic input. Those physical artifacts must implement the records and transactions specified here. This document defines semantic requirements and mapping rather than a parallel API authority. All product/runtime/live checks remain NOT_RUN.

## Types, owners and authority

MOD-05 Moderation owns RuleAggregate, immutable RuleVersion, DetectorPolicy, ModerationWindow/Item, MessageDedup, ModerationFact and NoticeSuppression, plus evaluator language and semantic result. MOD-06 owns durable CausalRoot,EvaluationReservation,EvaluationCommit,RuleEvaluation/Plan persistence and ConsumerApplication,Outbox,Operation/Attempt delivery records through its ledger/transaction ports. MOD-05 requests these transactions through declared scoped interfaces; the MOD-06 coordinator supplies one UnitOfWork across each stated atomic set. Exact physical entity ownership follows Stream 3 mapping. This dependency is a one-way port call and creates no module compile cycle. Identity/Authorization owns capability, proof, approval and JIT. An allowlisted action plan crosses to Delivery through a scoped port; evaluator has no direct Telegram or SQL-global port.

Opaque IDs are strings 1..128. Versions and lease epochs are integers >=1. Counts and units are integers >=0. UTC timestamps use RFC3339 with Z and millisecond precision. Optional means absent; null is allowed only where explicitly indicated in storage mapping. Client tenant/resource/rule IDs are selectors. Dispatcher derives actor, tenant, resource, audience, active epochs and capabilities from verified context. Hidden and absent objects yield the same NOT_FOUND shape. Published versions are immutable. CAS serializes draft/publication/disable against aggregate version.

Canonical child operation names remain CR-09.rule.draft.save.v1, CR-09.rule.preview.v1, CR-09.rule.publish.v1, CR-09.rule.rollback.v1, CR-09.rule.disable.v1, CR-09.rule.list.v1 and CR-18.rule.evaluate.v1. Their request/result/error wire definitions remain in COMMAND_CATALOG and schemas maintained by Stream 3. Earlier short CR-09.* aliases are historical. CR-18 mode values are PREVIEW and EXECUTE. PREVIEW cannot publish a plan or external effect.

## RULES-2 selected limits

| Limit | Value and unit |
| --- | --- |
| JSON ingress input / RuleSpec | 65536 / 32768 UTF-8 bytes before parse |
| Message text inspected | 4096 UTF-8 bytes; reject/truncate only in verified normalizer with explicit text_truncated fact; regex never sees larger text |
| Rule tree / nesting / action list | 128 total nodes / depth8 including leaf /16 actions |
| Rule batch | At most16 rules for one input; per-rule evaluation is whole-plan atomic unit |
| Pattern / in-list |256 UTF-8 bytes /32 strings of at most128 scalars |
| Evaluation computation |10000 instrumented units,10ms monotonic deadline,1MiB allocation ceiling |
| Root limits |100000 units,8 action intents,32 generated events,depth4,24h lifetime from verified root creation |
| Resource automation ceiling |100 intents and1000000 units per fixed UTC minute |
| Tenant automation ceiling |1000 intents and10000000 units per fixed UTC minute |
| Reservation lease |30s from database clock; no heartbeat extension beyond root expiry |
| Root/evaluation/reservation/commit/plan admission tombstones |37 days minimum after root closure, covering30-day backup plus7-day replay; longer until all descendants terminal |
| Message/result request dedup |7 days from first ingress; restore retains37-day closed-root/commit barriers |
| Authorized raw input snapshot |At most24h, earlier privacy deletion wins |
| Detector default |More than5 distinct observed messages in10s; review rather than automatic ban |
| Detector active keys |10000 subject/resource keys per resource;128 message items per key |
| Notification suppression |At most1 flood notice per subject/Community/rolling86400seconds; UTC-date key is secondary dedup only |

All limits apply in SIMPLE, ADVANCED, preview and execution. Budget increases require a new limitsVersion and scoped publication. Queue capacity and ordinary dedup are additional controls. Physical saturation never silently disables limits or creates a new causal root.

## Canonical RuleSpec

[Schema](schemas/rules.schema.json) defines the closed document. Fields are ruleId,tenantId,resourceId,version,enabled,trigger,predicate,actions,limitsVersion. Trigger is MESSAGE, JOIN_OBSERVED or MODERATION_FACT. Fields available to predicates are event.type, event.text, event.contentType, subject.isNewcomer, fact.kind, fact.count, fact.notificationEligible. Only ModerationFact producer may populate fact fields. A client payload with these names has no authority. Missing leaf field returns false; boolean not applies to that result. Numeric gt/gte/lt/lte compare exact nonnegative integers, no string coercion. eq on boolean requires boolean; text eq/contains/in/regex require text-compatible operands. Unicode text comparison is exact and case-sensitive. Regex uses RE2-compatible bounded execution with no lookaround/backreferences, imports, network, arbitrary code or access to credentials/clocks/global profiles. Schema handles shape/types; compiler additionally checks tree-wide limits, byte lengths, trigger/field compatibility and RE2 syntax.

Allowlisted actions are warn, review and restrict. Restrict requires durationSeconds1..2592000 and dimension=sendMessages; warn/review forbid duration and dimension. Every action resolves current scope and policy before intent admission. Subject is obtained from verified event/fact. The policy may never choose another tenant or subject via message text. Topic scope selects eligible observations; execution capability still depends on the resource-level Telegram operation.

Default anti-flood preset has trigger MODERATION_FACT, predicate all(eq(fact.kind,"FLOOD_THRESHOLD_EXCEEDED"),gt(fact.count,5)), action review. Review admission is unique per detector episode, not per delivery. A separate warn preset additionally requires fact.notificationEligible=true. Same typed fact may drive these two authorized plans, charged to the original root and shared ceilings. Configuration exceptions are a versioned allowlist of scoped subject IDs approved by rule publisher; no exception follows from username, silence, account ID magnitude, language or bot suspicion.

## Stateful anti-flood producer

Selected algorithm AF-RECEIVE-SLIDING-2 uses an observed receive-time sliding window. Writer IP-moderation.flood.observe.v1 is MOD05 inside MOD06 UnitOfWork. Inputs are verified NEW_MESSAGE observations only. Message identity is (binding_epoch,chat_id,message_id); update_id is transport dedup only. Edits, service updates and repeated delivery cannot count as another message. Distinct message IDs with identical text count separately. Authenticated normalizer derives tenant/resource/subject/community and rejects caller-supplied authority.

Persist these exact records: MessageDedup unique(tenant,resource,binding_epoch,chat_id,message_id), first_received_at UTC, ingress_sequence monotonic per resource, fingerprint of original message identity/content, fact_id and expires_at; ModerationWindow unique(tenant,resource,subject,policy_revision), version,watermark_at,threshold_active,episode_version,paused_until nullable,state ACTIVE/OVERFLOW; WindowItem unique(window key,message identity), first_received_at,ingress_sequence; ModerationFact unique(tenant,window key,source message identity),count,window_start_exclusive,watermark_at,episode_version,kind,notification_eligible,causal_root_id; NoticeSuppression unique(tenant,community,subject,FLOOD,UTC_date),claimed_fact_id. Internal ingress ordering cursor per resource persists last processed ingress_sequence. These records store no raw message text.

At verified ingress, atomically assign first_received_at from DB UTC and ingress_sequence. Re-delivery keeps original values. Same message arriving as edit is ignored for counting even when update_id differs. A conflicting redelivery is quarantined rather than counted. Event-provider timestamp is provenance only and never repositions receive-time observations. Clock skew/backward movement is detected against persisted watermark and blocks detector admission with CLOCK_UNSAFE until corrected; no timestamp fabricated by client.

Process new observations in persisted ingress_sequence order per resource. Worker may parallelize different resources, while resource cursor and subject-window lock serialize each applicable commit. If a sequence is delayed, later observations wait in bounded durable ingress queue; they do not skip it and later reinterpret history. If the head cannot be processed before its input expires, record terminal LATE_IGNORED/quarantine then advance cursor atomically, with no effect. Replay older than7-day accepted ingress horizon is rejected, not counted as fresh. Queue overflow rejects new admission before ACK; accepted observations are never evicted to manufacture capacity.

For each observation set T=first_received_at, evict WindowItems with time<=T−10000ms, then insert the new unique message. Count items satisfying (T−10000ms,T], including current message. At equal timestamps ingress_sequence supplies tie order. Counts1…5 are BELOW_THRESHOLD. Crossing5→6 creates FLOOD_THRESHOLD_EXCEEDED and a new episode_version; continuing above5 retains that episode, with only one review intent key per(window,episode,REVIEW). Falling to<=5 after eviction resets threshold_active. Thus3 messages at9.9s and3 at10.1s produce count6 at10.1s and one flood episode, regardless of fixed clock buckets.

One transaction commits message dedup, window/items CAS, resource cursor, immutable fact, suppression claim, minimal audit and fact outbox. Failure before commit changes none; restart resumes the same cursor and returns the same committed fact on duplicate. Concurrent sixth/seventh observations become ordered counts6/7 with one episode review. Fact counts are server-owned; RuleSpec predicate reads only the stored typed fact.

Threshold fact notificationEligible is a preliminary safe snapshot only. Final notice admission locks durable SuppressionState unique(tenant,community,subject,FLOOD),requires now>=next_eligible_at and atomically advances last_accepted_at=now,next_eligible_at=now+86400s with the authorized intent/outbox. It may additionally claim NoticeSuppression UTC-date key for duplicate protection. The rolling state spans resources,episodes and policy versions; midnight never refreshes eligibility. Successful admission does not prove Telegram delivery. Failure/UNKNOWN never automatically releases the rolling barrier. Notification and review pass ordinary bounded evaluator/runner gates and current policy; independent sanctions survive onboarding completion.

Bounded state:128 retained observations per subject/resource and10000 active keys/resource. Next distinct observation at full128 produces OVERFLOW, pauses that key10s, emits one review fact per pause generation and no automated restriction/warning. Repeated input during pause is dedup-recorded with overflow outcome, not accumulated without bound. After pause expiry clear old items and start a fresh bounded episode; message dedup survives. New key at resource capacity returns RESOURCE_DETECTOR_CAPACITY with one aggregate diagnostic/minute and no silent eviction of another active subject. Idle window GC is allowed after12s from last receive and no pending application, under the same lock. Retain message/fact dedup7d and minimum37d control fences through all still-admissible restores/unresolved descendants.

Boundary vectors: first versus sixth identical-text distinct messages; duplicate update and edit of sixth;3 at9.9s+3 at10.1s; message exactly10s after oldest excludes it; same timestamp six messages serializes by sequence; reverse worker delivery waits for sequence; restart before/after fact commit counts once; stale7d observation never opens new window; overflow/restart keeps pause/suppression; cross-subject/resource isolation and one community/rolling86400s notice across midnight. These are documentary expected outcomes, runtime NOT_RUN.

## Typed facts and physical integration records

The following mappings are required for S3 physical artifacts. Each row has immutable key fields; writer uses scoped internal ports. No untyped metadata substitutes for them.

| Record | Required fields, keys and writer |
| --- | --- |
| DetectorPolicy | PK(tenant_id,resource_id,version); window_ms=10000,threshold=5,clock=OBSERVED_RECEIVE_TIME,max_items=128,active_key_limit=10000,notice_type=FLOOD,exceptions array scoped IDs<=128,limits_version=2. Writer rule publication CAS. |
| ModerationWindow | PK(tenant_id,resource_id,subject_id,detector_policy_version); version,watermark_at,last_ingress_sequence,state ACTIVE/OVERFLOW,paused_until nullable,count,threshold_active bool,episode_version>=0,episode_id nullable,updated_at. Writer detector F. |
| WindowItem | PK(window key,provider_message_key); first_received_at,ingress_sequence,source_event_id,expires_at. FK window; delete under window lock. Writer F. |
| MessageDedup | PK(tenant_id,resource_id,binding_epoch,provider_message_key); fingerprint hex64,source_event_id,fact_id,first_received_at,expires_at. Fingerprint excludes delivery envelope ID. Writer F. |
| NoticeSuppression | PK(tenant_id,community_id,subject_id,notice_type,utc_date); claimed_fact_id,created_at,expires_at. Secondary daily dedup only. Writer fact/admission coordinator; expiry UTC date+7d. |
| SuppressionState | PK(tenant_id,community_id,subject_id,notice_kind FLOOD/PROTECTION/ONBOARDING); version,last_accepted_at nullable,next_eligible_at,last_intent_id nullable,expires_at. Common admission writer CAS; rolling86400s, retained through replay/restore/unresolved effects. |
| ModerationFact | PK(tenant_id,fact_id); UNIQUE(tenant_id,resource_id,subject_id,detector_policy_version,source_event_id,kind); schema_version=1,resource_id,community_id,subject_id,source_event_id,observed_at,watermark_at,window_start_exclusive,count0..128,threshold=5,window_ms=10000,kind BELOW_THRESHOLD/FLOOD_THRESHOLD_EXCEEDED/LATE_IGNORED/OVERFLOW/EXEMPT,notification_eligible,episode_id nullable,causal_root_id,created_at. Writer F, immutable. |
| RuleEvaluation | PK(tenant_id,evaluation_id); UNIQUE(tenant_id,rule_id,rule_version,event_id,mode); root_id,rule_id,rule_version,event_id,mode PREVIEW/EXECUTE,input_snapshot_ref,state READY/EVALUATING/PLANNED/STOPPED,reason_code nullable,consumed_units,plan_id nullable,reservation_id nullable,commit_id nullable,created_at; semantic MATCH/NO_MATCH/STOPPED is read from EvaluationCommit, never inferred from PLANNED alone. Writer MOD-06 E/R coordinator below. |
| CausalRoot | PK(tenant_id,root_id); version,origin_ingress_id,provenance VERIFIED_EXTERNAL/DERIVED/MANUAL_REVIEWED,created_at,expires_at,state OPEN/CLOSED,depth_limit=4,units_limit=100000,units_reserved,units_charged,intents_limit=8,intents_committed,events_limit=32,events_committed,closed_at nullable. Writer MOD-06 coordinator using verified ingress or E/R request. |
| EvaluationReservation | PK(tenant_id,reservation_id); UNIQUE evaluation_id; root_id,rule_id,rule_version,event_id,mode via linked evaluation,compute_upper_bound=10000,compute_units=upper,compute_debited=upper-refunded,compute_refunded,completion_proven,actual_compute_units nullable,state RESERVED/COMMITTED/CLOSED,lease_owner,fencing_token,lease_until,tenant_window_id,resource_window_id,created_at; commit correlation through unique EvaluationCommit.reservation_id. Writer MOD-06 E/R coordinator, CAS(state,lease_epoch). |
| EvaluationCommit | PK(tenant_id,commit_id); UNIQUE evaluation_id,reservation_id; status MATCH/NO_MATCH/STOPPED,actual_units,committed_intents,committed_events via linked settled EvaluationReservation.event_units,plan_id nullable,completed_event_id,audit_event_id,committed_at. Writer MOD-06 E/R coordinator atomically with outcome. |
| Plan / PlanItem | Plan PK(tenant_id,plan_id), UNIQUE evaluation_id; rule/version,root,commit_id,state READY/DISABLED/DISPATCHED. Item PK(plan_id,index0..15),typed action,target resource/subject,intent_fingerprint,state READY/ADMITTED/CANCELLED,external_operation_id nullable. Writer MOD-06 evaluation commit coordinator then runner admission. |
| AutomationWindow | PK(tenant_id,scope_kind RESOURCE/TENANT,scope_id,minute_start); version,units_reserved,units_charged,intents_reserved,intents_committed,expires_at. Writer MOD-06 E/R coordinator locks both scope rows. |

Producer emits ModerationFactRecorded.v1 only from F outbox. Envelope includes event_id,schema_version=1,tenant_id,resource_id,aggregate_id=fact_id,aggregate_version=1,correlation_id,causation_id=source_event_id,occurred_at and typed payload fact_id,kind,count,threshold,window_ms,watermark_at,notification_eligible,episode_id nullable. Authorized evaluator reads the immutable fact, not caller-supplied counts. ConsumerApplication `(tenant,event_id,consumer_id)` marks completion separately per consumer so partial fan-out resumes only missing consumers. F creates domain fact/outbox once. RuleEvaluation uniqueness independently prevents duplicate evaluation even if consumer application is retried. ConsumerApplication commit markers follow the same minimum37-day backup-plus-replay retention and cannot be removed while any dependent event application remains incomplete.

## One durable evaluator protocol

CE-R1-EVAL-01 on dcf8551 is authoritative. EXECUTE E1 dedups exact(tenant_id,rule_id,rule_version,event_id,mode) and digest, locks root/windows, reserves compute upper bound10000 of root100000, creates durable evaluation/reservation lease/fence before interpreter. No action/event hold at E1. Active duplicate does not launch another evaluator; terminal duplicate returns authorized receipt. PREVIEW is local-only.

E2 verifies current fence/lease/root/authority/kill epochs. It settles measured compute, refunds only proven unused compute, then reserves the complete MATCH action/event plan (root8 intents/32 generated events) atomically with terminal receipt, plan/items/correlations/outbox. Any whole-plan quota failure, NO_MATCH or STOPPED commits compute debit and terminal outcome with zero action/event allocation and no plan or effect/domain outbox. Concurrent quota losers cannot publish partial plans.

Recovery R1 on uncertain compute after crash charges full held upper bound, closes that evaluation STOPPED and never automatically reruns its key. Stale completion cannot commit. Postterminal replay never creates another plan. Use identical locks TENANT window→RESOURCE window→root→reservation. Missing/expired heartbeat never proves zero compute. Action/event allocations occur only in successful E2; there is no orphan action hold to refund after precompute crash. Retain exact holds/debits/commit IDs/fences through37d and unresolved descendants/restore horizons. Physical fields, constraints and typed writers remain S3 integration obligations.

Finite traces cover last compute hold race, active duplicate, each crash boundary before/after reserve/compute/terminal commit, stale fence, NO_MATCH/STOPPED, whole-plan quota refusal and late root replay. This replaces earlier E1 action/event pre-reservation and compute-before-reserve variants.

## Retention, restore and causal boundaries

Root expires24h after creation. A root closes on exhausted computation/intents or expiry; descendants cannot extend it. Terminal reservation,EvaluationCommit,root closed tombstone,rule-evaluation dedup and PlanItem admission receipts retain at least37d after root close (30-day backup plus7-day replay), and longer until every descendant/reservation/plan item is terminal or represented by a retained authoritative Operation. GC requires no RESERVED reservations, all plan items terminal or represented by retained external Operations and no unacknowledged consumer application. Root tombstone rejects late replay. Events beyond7d trusted-ingress replay horizon require manual reviewed intent rather than recreation. AutomationWindow expires7d after minute end; short minute reset never refunds prior reservations into a new window. A lease begun in one minute settles against that exact persisted minute. Raw input may be purged sooner while outcome and non-PII correlation remain.

Restore first applies current privacy/session/binding/rule revocations and root/commit tombstones before allowing evaluation or runner admission. Restored expired leases go through R1 and never resume compute. Committed evaluations only replay authorized projections, never regenerate plans. Missing root/commit completeness closes affected automation and requires manual reconciliation. Restore cannot invent a new root for an old event.

Own Telegram effects use stored provider/attempt correlation when available. If an observation may be caused by an own external effect but linkage is uncertain, quarantine it from effect-producing automation: no fresh root, no refreshed quota. Authorized read model update/manual diagnosis is allowed. Only proven independent ingress creates a root. A specifically authorized reviewed manual intent may create a new MANUAL_REVIEWED root, with its own audit and shared ceilings. Text resemblance and new provider event ID alone do not prove independence. Local evaluation MATCH proves only a plan; external warn/restrict outcomes belong to Delivery Operation/Attempt and may be UNKNOWN.

## Commands, failures and events

Rule mutation requires exact scoped capability; publish/rollback and sensitive disable require AUTH-01 proof bound to a local mutation receipt and current version. OP requires separate identity, phishing-resistant MFA,case-bound JIT and mandatory audit. Draft/preview rights do not imply publication. Publish transaction stores immutable RuleVersion,current pointer,local proof binding,idempotency receipt,audit and outbox together. Rollback creates a new version from old snapshot. Disable advances watermark and emits RuleDisabled. No external Operation is fabricated for local publication. list/read use authorized pagination snapshot and disclose only scoped rule projections.

CR-18.rule.evaluate.v1 accepts request_id,scope,input{rule_id,rule_version,event_id,causal_root_id,mode},idempotency_key and expected_version under the canonical schema. Mode PREVIEW checks preview right and read access to snapshot; EXECUTE only trusted system ingress under system.rule.evaluate. Selectors never override source fact scope. Result refers to evaluation_id and typed plan reference only if MATCH with nonempty committed plan; external operation IDs are available from PlanItem admission separately. Errors include INVALID_ARGUMENT,NOT_FOUND,FORBIDDEN,VERSION_CONFLICT,IDEMPOTENCY_CONFLICT,STEP_UP_REQUIRED,STEP_UP_EXPIRED,RULE_INVALID,RULE_BUDGET_EXCEEDED,RULE_RECURSION_BLOCKED,RULE_DISABLED,TEMPORARILY_UNAVAILABLE. Error detail contains only field path/limit category/correlation. A durable STOPPED evaluation is a result with reason; pre-admission unavailable storage is retryable error. Authoritative audit failure blocks protected mutation and effect admission.

All domain events carry opaque event_id,schema_version,scope,aggregate/version,correlation/causation and UTC occurred_at. RulePublished,RuleDisabled and ModerationFactRecorded are produced from their atomic outbox transactions. EvaluationCompleted is produced only by a successful MATCH E2 transaction when included in its whole generated-event allocation. NO_MATCH/STOPPED persist terminal receipt and minimal local audit, with no domain/effect outbox; status reads expose their outcome. At-least-once delivery uses per-consumer application receipt and event dedup. Unknown schema version is parked in bounded manual queue without applying effects. Generic logs omit message text,rule sample content,credentials,profiles and raw proof.

## Finite documentary traces and future tests

| Vector | Inputs and persisted path | Required outcome |
| --- | --- | --- |
| AF-01 threshold | Same subject/resource messages at0,1,2,3,4,5s,distinct provider keys | Counts1..6; first5 BELOW, sixth threshold fact and one episode review. |
| AF-02 boundary | Messages at0 and10s | At10s interval(0,10] excludes first. |
| AF-03 duplicate/text | Redeliver key m6 with same fingerprint; separate m7 with identical text | m6 returns original fact, no count; m7 increments. |
| AF-04 receive sequence | Provider timestamp8s or7.999s,first_received_at10s; resource ingress sequence42 | Both use receive-time10s; provider time does not reposition window. Delayed sequence42 blocks43 until42 committed or terminal LATE_IGNORED. |
| AF-05 concurrency/restart | Two accepted distinct keys race for sixth slot; commit first, crash before response, replay | Lock serializes counts6/7; one episode review, same fact on replay after restart. |
| AF-06 isolation/suppression | Same subject in two resources; two threshold episodes same Community/day | Separate counts; only first eligible flood notice per subject/Community/rolling86400seconds, including23:59→00:01 denial. |
| AF-07 overflow |129 distinct retained keys before eviction | At capacity pause10s,one overflow review, no approximate count or auto-restriction. |
| EV-01 reserve race | Root available10000 units, two E1 requests | One reservation; other STOPPED before compute. |
| EV-02 crash before E2 | E1 reserves10000 compute only; crash; lease expires | R1 charges10000,zero action/event allocation,final STOPPED receipt; stale worker denied. |
| EV-03 crash after E2 | E2 commit MATCH with plan; response lost | Retry finds same commit and plan; no new charge/plan. |
| EV-04 NO_MATCH | E1 reserves10000;compute uses300;E2 NO_MATCH | Charge300,refund9700,zero plan/intents. |
| EV-05 fan-out | Consumer A ACK,Consumer B absent; process restarts | Replay only B; evaluation unique key prevents second plan. |
| EV-06 loop | r1→r2→r1,new event IDs | RULE_RECURSION_BLOCKED despite changed IDs. |
| EV-07 closed root replay | Root tombstone retained,late duplicate | Reject root recreation; manual route,zero plan. |
| EV-08 ambiguous own event | Possible own Telegram callback without trusted linkage | Quarantine; no independent root or quota refresh. |

Schema validation checks fixtures only. FUNCTIONAL_TEST implements synthetic clocks/provider/effect ports later; STANDARD validates durable transactions/crash/CAS; HIGH_PRODUCTION measures bounded costs,tenant isolation and quotas under authorized load. A-42 covers anti-flood boundary/dedup; A-59 covers evaluator budgets/recursion/kill switch. All product execution is NOT_RUN.

## Schema conformance fixtures

The RuleSpec and typed producer fact below are synthetic and schema-valid. Fact snake_case is the storage/event shape. The trusted snapshot maps count→fact.count,kind→fact.kind,notification_eligible→fact.notificationEligible. Producer scope and source references are mandatory; the evaluator never trusts a client-created copy.

```json
{
  "ruleId": "rule-flood",
  "tenantId": "tenant-fixture",
  "resourceId": "resource-fixture",
  "version": 1,
  "enabled": true,
  "trigger": "MODERATION_FACT",
  "predicate": {
    "op": "all",
    "args": [
      {
        "op": "eq",
        "field": "fact.kind",
        "value": "FLOOD_THRESHOLD_EXCEEDED"
      },
      {
        "op": "gt",
        "field": "fact.count",
        "value": 5
      }
    ]
  },
  "actions": [
    {
      "type": "review"
    }
  ],
  "limitsVersion": 2
}
```

```json
{
  "fact_id": "fact_id-fixture",
  "tenant_id": "tenant_id-fixture",
  "resource_id": "resource_id-fixture",
  "community_id": "community_id-fixture",
  "subject_id": "subject_id-fixture",
  "source_event_id": "source_event_id-fixture",
  "causal_root_id": "causal_root_id-fixture",
  "schema_version": 1,
  "kind": "FLOOD_THRESHOLD_EXCEEDED",
  "count": 6,
  "threshold": 5,
  "window_ms": 10000,
  "notification_eligible": true,
  "episode_id": "episode-fixture",
  "observed_at": "2026-11-28T12:00:05.000Z",
  "watermark_at": "2026-11-28T12:00:05.000Z",
  "window_start_exclusive": "2026-11-28T11:59:55.000Z",
  "created_at": "2026-11-28T12:00:05.000Z"
}
```

## Stateful newcomer and raid protection — MOD-PROTECT-2

Selected accepted-scope implementation is bounded manual scoped protection, supplemented by verified newcomer observations. It does not claim automatic detection of every raid. An administrator with moderation.protection.manage and fresh intent-bound proof activates a resource mode after previewing scope, review-only effect, duration and coverage. Source is an explicit authenticated command, not an inferred bot score. Mode defaults to 900 seconds, permitted60…3600; automatic extension is forbidden. Existing generic configuration publication may carry this typed mode only if its canonical request explicitly names it; otherwise S3 must add named start/read/stop contracts. A missing route remains a delivery gap, never an implicit hidden UI operation.

ProtectionMode record: PK(tenant_id,resource_id,mode_id); version>=1, generation>=1, state ACTIVE/STOPPED/EXPIRED, activated_by protected subject, activation_mutation_receipt_id, policy_revision, activated_at/expires_at UTC, reason_code MANUAL_RAID/NEWCOMER_REVIEW, coverage OBSERVED_ONLY/LIMITED, fact_count0..1000,current_minute_start UTC,current_minute_fact_count0..100, stopped_at nullable. Unique ACTIVE mode per resource. Coordinator MOD05 selects semantics; MOD06 commits owner CAS, audit and source event. Start consumes LOCAL_MUTATION proof exactly once and activates one generation; stop/expiry CAS the same generation and block unsent dependent intents. Renew is a new explicit start after prior generation terminal. Maximum one start/minute/resource; overflow returns RATE_LIMITED without state change.

NewcomerObservation record: PK(tenant_id,resource_id,subject_id,membership_episode_id); binding_epoch, verified_join_event_id, observed_join_at UTC, first_received_at UTC, newcomer_until=observed_join_at+86400s, source_revision. Only verified Telegram join transition or explicitly verified admission observation may create the episode. Dedup unique(binding_epoch,resource_id,provider_join_event_key); repeated updates do not reset first_join or extend newcomer_until. Leave/rejoin creates a distinct observed membership episode and current capability policy is reevaluated. Missing prehistory remains UNKNOWN, never “newcomer” solely because no row exists. A future join timestamp beyond received_at+2s is quarantined; old valid joins may establish history, but do not create an immediate effect outside current active mode/time.

ProtectionFact record: PK(tenant_id,fact_id); unique(mode_id,generation,membership_episode_id,NEWCOMER_REVIEW); mode_revision, tenant/resource/subject, observed_at, expires_at=min(mode.expires_at,newcomer_until), kind NEWCOMER_PROTECTION_REVIEW, coverage OBSERVED_ONLY, source_join_event_id, causal_root_id, notification_eligible boolean. Writer IP-moderation.protection.observe.v1 locks mode and episode, verifies active generation, now<both expiries and current source/binding/privacy epochs, dedups fact and commits fact/outbox/consumer marker atomically. It emits review intent only; automatic ban/mute based on suspicion is absent. RuleSpec MODERATION_FACT predicate eq(fact.kind,"NEWCOMER_PROTECTION_REVIEW") routes through the same bounded evaluator, common permissions and independent sanction handling. No raw message/profile/IP required.

Resource protection generates at most100 facts/minute and1000 total per mode. On exhaustion mark mode coverage LIMITED, preserve mode expiry, emit one aggregate diagnostic/review reference per minute, and stop individual intent production; never silently extend/evict tracked episodes. Record fact_count and current minute quota under same resource lock. Durable ProtectionModeItem uniqueness prevents second review after restart. Per-subject/community notification suppression uses SuppressionState notice_kind PROTECTION and optional NoticeSuppression daily duplicate key, separately from FLOOD; at most one notice per rolling86400seconds, with UTC-day key as additional dedup only. User access remains determined by current grants and Telegram observations, not the existence of a protection fact.

Before runner admission and before external effect, verify exact mode_id/generation ACTIVE, current time<expires_at, fact expiry, scope and authority. A stop racing with dispatch blocks proven-unsent work; possible prior send remains UNKNOWN. Restart reads persisted mode/episode/fact/quota/suppression, expires modes by DB UTC and never recreates a mode from an old event. Retain non-content mode/fact/dedup/terminal-generation barriers at least37d and until dependent UNKNOWN/restore horizons end. Privacy deletion suppresses personal episode/fact projection; minimal non-identifying admission fences cannot reidentify a deleted identity.

Finite vectors: mode start at12:00 duration900 expires exactly12:15 (exclusive); observed episode before24h threshold produces one review, unknown history produces none; duplicate join gives same fact; identical two subject names with different verified IDs produce distinct scoped facts; concurrent stop and observation yields either committed fact later fenced or no fact, never unfenced effect; restart at12:16 keeps mode expired; old generation event cannot activate new mode; quota1001st total yields LIMITED with no additional individual intent. These are future semantic tests NOT_RUN.

## Distinct generated-event budget

Generated events and action intents have independent root budgets. RULES-2 root events_limit=32 and events_committed are separate from intents_limit=8 and computation100000. Count each new derived domain event once at durable producer commit, keyed(root_id,producer_commit_id,event_index); transport redelivery does not charge again. E1 reserves compute only; E2 atomically checks and commits complete generated-event/action allocations with the plan. Exceeding any dimension stops the entire current plan. Lease expiry burns uncertain compute under reservation CAS. E1 holds no event or intent allocation, so R1 releases none; only successful E2 commits event/intent allocations. A committed event allocation is not released on message acknowledgment. No alias may map event_limit to intent_limit. Physical schema/writer and field-vector IDs must retain both obligations. Terminal event-budget fences follow37d and unresolved-descendant retention.

AF-RECEIVE-SLIDING-2 is the only detector window algorithm. Provider event time never controls it. No late_ms parameter or provider-event-time acceptance interval exists in this revision.

## Protection mode integration contracts

IP-moderation.protection.start.v1 takes server context plus resource_id selector,duration_seconds integer60..3600 default900,reason_code MANUAL_RAID/NEWCOMER_REVIEW,expected_version>=1,local_mutation_id and protected proof reference. It requires moderation.protection.manage and AUTH-01. Under the resource lock it verifies no ACTIVE generation,rate limit and proof local binding, then commits ProtectionMode ACTIVE,mutation receipt,audit and ModeActivated outbox together. Return mode_id,version,generation,state=ACTIVE,expires_at,coverage=OBSERVED_ONLY. Wrong scope is NOT_FOUND; stale version VERSION_CONFLICT; insufficient proof STEP_UP_REQUIRED; active generation ALREADY_ACTIVE; start quota RATE_LIMITED. Repeated same semantic key returns the same visible receipt. These are semantic internal protocols; S3 supplies canonical public child operations and schemas without relying on a generic hidden writer.

IP-moderation.protection.read.v1 requires scoped moderation.protection.read and returns current typed mode or no active generation with terminal history cursor. It does not expose subject list without separate scoped review capability. IP-moderation.protection.stop.v1 takes mode_id,generation,expected_version,reason_code and local mutation identity. Authorized stop CAS ACTIVE→STOPPED,version+1,stopped_at=DB UTC and generation revocation fence,receipt/audit/outbox together. Internal IP-moderation.protection.expire.v1 applies ACTIVE→EXPIRED exactly when DB now>=expires_at, with the same generation fence. Stop on a terminal generation is an idempotent terminal read after authorization, never a restart. Worker read/admission compares exact mode generation and expiry on every dependent action.

ProtectionFact is distinct from flood ModerationFact: neither count nor window fields are forged for a newcomer event. Trusted evaluator maps its kind and notification_eligible only; numeric fact.count is missing and its leaf evaluates false. The fact schema is NewcomerProtectionFact. Coverage on fact captures OBSERVED_ONLY or LIMITED at creation. All stored state fields,including quotas,current UTC minute and generation,must be mapped by S3. S3 a59 fixed-bucket/compute-before-reserve variants are historical; current3bced1b1 implements receive-sliding and CE-R1-EVAL-01.

## Rolling notification bound

All at-most-one/24h reminder and protection/flood notice obligations use durable SuppressionState unique(tenant,community,subject,notice_kind), version,last_accepted_at,next_eligible_at. The scheduler locks/CASes this row and accepts only now>=next_eligible_at; acceptance sets next_eligible_at=now+86400s atomically with the admitted intent. UTC-date uniqueness is an additional duplicate guard and cannot authorize a second notice at midnight. An accepted23:59 notice denies00:01 next day. UNKNOWN or failure does not refund the eligibility. Restart/restore preserves current suppression and revocation before sending.

## Physical lifecycle mapping checked on S3 07595d0

EvaluationReservation has exactly RESERVED→COMMITTED→CLOSED. RESERVED means durable upper-bound computation liability at E1. COMMITTED means accounting finalized for MATCH,NO_MATCH or STOPPED and exact terminal receipt retained. CLOSED requires all associated plan items terminal and no unresolved possible send; it does not erase charges or authorize replay. Lease expiry and ambiguous computation produce semantic STOPPED and reservation COMMITTED with full upper charge, never a stored reservation EXPIRED/ABORTED. Pre-admission capacity refusal creates no reservation and no charge. RuleEvaluation physical READY/EVALUATING/PLANNED/STOPPED maps to admitted execution workflow; receipt.status determines semantic MATCH/NO_MATCH/STOPPED. There is no physical RuleEvaluation.COMMITTED/RESERVED value.

CausalRoot physical max_compute_units=100000,reserved_compute_units holds total current liability (pending full upper charges plus finalized retained compute debits),intent_limit=8,intents_reserved carries committed action allocations,max_events=32,reserved_events carries committed generated-event allocations. The two latter counters are zero for a new root and E1 never increments them. E2 increments complete allocations only on MATCH; these historical field names do not create separate precompute action/event holds. compute_refunded is changed only by proven completion in the same fenced terminal transaction. EvaluationCommit.committed event count is resolved through its nonnull reservation_id to reservation.event_units; no invented standalone committed_events field is required.

S3 closure evidence confirms exact persisted detector_cursor/message/window facts,receive-time ordering,no fixed-bucket writes,original-minute references,distinct root max_events/intent_limit and reservation CLOSED vocabulary. On current3bced1b1 literal writer,zero-charge receipt,protection physical mapping and rolling notice findings are closed in the bounded documentary scope recorded in RULES_DELTA.

## Automation quota kind is distinct from authorization scope

AutomationWindow.scope_kind has the closed enum RESOURCE/TENANT. It is a storage discriminator, not AuthorityScope and never GLOBAL_OWNER. For RESOURCE,scope_id is the verified resource ID and its tenant ownership is checked against the mandatory tenant_id. For TENANT,scope_id equals tenant_id. The trusted coordinator constructs both rows from the same authorized event scope. A global Profile/owner operation cannot create an automation quota row by relabeling its authority scope; absent supported resource automation context is rejected. E1 always requires both compatible rows before compute reservation. This typing is necessary for the selected per-resource and per-tenant ceilings and their deterministic lock order.

Current integration review on S3 `7acb11f7b73805eaa06f368495461db70f12c4cb` closes the prior AutomationWindowKind and retry propagation findings. RESOURCE/TENANT accounting types now differ correctly from TENANT/GLOBAL_OWNER authority types. The remaining integration defects are literal reservation writer precharge assignment, zero-budget receipt representation and typed protection/newcomer physical mapping; exact full-instance controls and current statuses are in RULES_DELTA. Earlier a59/07595/766 observations identify historical snapshots, not renewed OPEN status for corrected scope/retry.

Current S3 StageA ef8e1648 custody topology is one PostgreSQL transaction domain with restricted ciphertext schema; canonical surface is Registry129, intake encrypted PENDING_VALIDATION before getMe and caller-scoped safe status. External CUSTODY-LEDGER-1 remains the independently current nonce/key/revocation authority, local nonce counter a signed-head projection only. No rules evaluator acquires a secret/custody port from this integration. Exact StageA review and retained rule findings are in RULES_DELTA.

## Current reverse review on Stage B

Exact S3 `3bced1b1685152710aaab829ff0eb1aceaf4f396` now supplies the phase-specific precharge writer,zero-reservation STOPPED receipt,typed protection records/producer/states/control branches and rolling FLOOD/PROTECTION suppression. Independent complete-instance checks and literal source review close the earlier three P1 and rolling-notice P2 within documentary scope. Earlier07595/766/7ac/ef findings are historical snapshots. Current physical mappings for ProtectionMode,NewcomerObservation,ProtectionFact,ProtectionModeItem and notice_suppression are authoritative through S3 artifacts; S4 schema definitions remain semantic producer shapes and do not substitute for them.

Stage-B custody statements retaining24h purge are superseded by chief5ab1 selected CUSTODY300/60/360. This rules review does not adopt24h as current custody authority. Operational PrepareCase and trust/inventory binding remain Operations editor integration work,with no rules evaluator secret access introduced.

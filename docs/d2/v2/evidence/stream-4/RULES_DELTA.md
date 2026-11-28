# D2-R1 current rules delta

Editor Stream4. Current normative §13 selects AF-RECEIVE-SLIDING-2 and CE-R1-EVAL-01 (chief dcf8551). This file replaces earlier draft event-time and E1 action-hold variants. Physical entity/data/API ownership remains S3. MOD05 owns semantics/detector state; MOD06 owns durable ledger/delivery transactions through one UnitOfWork.

## Anti-flood

Observed **receive-time sliding** interval(T−10000ms,T], threshold>5, order persisted ingress_sequence/resource. Provider event timestamp is provenance only; no late_ms bound and no fixed bucket detector. Verified NEW_MESSAGE identity(binding_epoch,chat_id,message_id); update_id only transport dedup. Repeated/edit delivery cannot count; identical text distinct IDs counts. DB first_received_at and sequence fixed once. Cursor serialization waits for missing accepted sequence; expired head terminal LATE_IGNORED/quarantine permits cursor advance. Sixth/seventh concurrency yields6/7 and one review episode. Notification once/subject/Community/UTC date. Overflow128 pauses10s,10000 active keys/resource; no approximate eviction. Restart preserves window/items,MessageDedup,fact,episode,suppression and cursor.

S3 mapping required: DetectorPolicy.clock=OBSERVED_RECEIVE_TIME; ModerationWindow.watermark_at,last_ingress_sequence,threshold_active,episode_version; WindowItem.first_received_at/ingress_sequence (not provider-event time); MessageDedup unique tenant/resource/binding/message with fact reference; resource ingress cursor; NoticeSuppression unique tenant/community/subject/type/UTCdate; immutable ModerationFact typed kind/count/threshold/window/watermark/notification/episode/root. Full fields/writers/keys in §13. S3 a59 fixed-bucket implementation text remains an integration gap until replaced.

## Evaluator

E1 reserves **compute only**10000 units before interpreter,root100000. It inserts exact evaluation dedup(tenant,rule_id,rule_version,event_id,mode),reservation lease/fence. No action/event hold at E1. E2 settles compute and atomically commits complete plan allocations against root8 intents/32 generated events plus shared scope ceilings. NO_MATCH/STOPPED/quota loser charges compute,zero action/event allocation,no plan/domain-effect outbox. Crash uncertainty burns maximum held compute; releases no nonexistent action hold; terminal receipt and CAS prevent recompute/stale completion. Same lock order TENANT minute window→RESOURCE minute window→root→reservation. S3 a59 compute-before-reserve and reservation max_intents fields must be replaced/mapped explicitly.

Required records: RuleEvaluation with event/mode dedup; CausalRoot units_limit/reserved/charged,intents_limit/committed,events_limit/committed; EvaluationReservation held_compute_units,lease owner/epoch/expiry,state,actual_units,commit_id; EvaluationCommit unique evaluation/reservation with exact result/plan/event refs; Plan/Item with commit correlation/admission identity; ConsumerApplication independent per-consumer receipt. Root/evaluation/reservation/commit/plan/consumer fences retain>=37d (backup30+replay7) and unresolved descendants. Own Telegram ambiguous effects quarantine without fresh root.

## Newcomer/raid parity

MOD-PROTECT-2 is an authenticated scoped manual review-only mode,default900s,range60..3600,expiry exclusive and no automatic extension. Typed ProtectionMode with generation,expiry,coverage OBSERVED_ONLY/LIMITED,minute/total counters; verified NewcomerObservation episode with24h eligibility; NewcomerProtectionFact unique(mode,generation,episode). Start/read/stop/expiry semantic protocols and exact authority/tx/results in §13. Review path uses same bounded evaluator and runner. Unknown prehistory produces no inferred newcomer. Quota100 facts/minute,1000/mode yields LIMITED then stops individual intent production; one protection notice/day. Stop/expiry/restart fence exact generation. S3 must expose named public children and physical writers/closed states; generic hidden mutation is insufficient.

## Document checks

Read full current §13/schema. Removed residual AF-04 event-time boundary,max_intents reservation and action/event refund contradictions. Schema meta-valid;2 existing synthetic fixtures accepted;newcomer fact positive accepted and impossible date/extra count rejected using explicit UTC calendar checker. Added semantic schemas ProtectionMode/NewcomerObservation alongside NewcomerProtectionFact. Static secret scan found no credential patterns or real deployment settings. Product runtime NOT_RUN. No Git publication by this child.

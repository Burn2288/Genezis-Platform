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

## Recheck S3 07595d0ec7151a2a3a88334879e193da2c9c6ed4

Checked current §§09/10,closed entity schemas,IP writer assignments and STATE_TRANSITIONS. Detector/storage closure: detector_policy/moderation_window/window_item/message_dedup/moderation_fact/notice_suppression/detector_cursor now exist with named writers; §09 final AF section adopts receive-time sliding and original sequence,uniqueness indexes,count6 crossing and community/day suppression. Fixed-bucket rows explicitly historical. CE final prose and ST-142/143/192/193/198 adopt compute-before-work,original minute rows,terminal receipt and RESERVED→COMMITTED→CLOSED. Root max_events/reserved_events are separate from intent_limit/intents_reserved. Own §13 table now uses the physical lifecycle and exact alias mapping.

Remaining exact findings for S3:

| ID | Priority/place | Required correction and closure check | Status |
| --- | --- | --- | --- |
| S4-07595-01 | P1 IP-evaluation-reservation.write.v1 writes.compute_units and compute_debited | Current assignments say completed measured compute and min(measured,remaining root capacity). Replace with phase-specific: E1 compute_units=compute_upper_bound,compute_debited=upper,refunded0,actualNULL; E2 compute_debited=upper-refunded=proven actual; ambiguous R upper,refunded0. Never cap post-work charge to remaining capacity. action_units/event_units exactly0 at E1,nonzero only successful whole-plan E2. Check writer fixture for10000 hold,300 actual and ambiguous10000. | OPEN |
| S4-07595-02 | P1 §09 insufficient-capacity receipt vs evaluation_commit.entity | Pre-admission budget refusal promises STOPPED/no reservation/zero-charge receipt; evaluation_commit requires nonnull reservation_id. Specify one typed zero-reservation receipt mapping or explicitly route to a different declared receipt record. Do not fabricate a charged reservation to satisfy nonnull. Check insufficient root budget yields schema-valid stored evaluation+receipt with no compute. | OPEN |
| S4-07595-03 | P1 protection_mode.entity/IP-protection-mode.write and newcomer facts | Mode physical schema only has id/version/tenant/resource/policy_revision/activated_by/starts_at/expires_at/state. It lacks declared generation,coverage LIMITED and minute/total fact counters or explicit mapping; no NewcomerObservation/ProtectionFact durable mapping found. Add complete fields/records or exact existing-record projection,writer and unique(mode,generation,episode) key. Define typed public/config input mapping for manual mode start/read/stop (current generic resource.update reference alone is insufficient if schema lacks those inputs). Check stop/restart/1001st fact and stale generation. | OPEN |
| S4-07595-04 | P2 read-model/reminder fence | §09 explicitly separates reminder first delay3600s,next eligibility24h and deadline from FLOOD community/day suppression. Keep this closure and add PROTECTION notice-type writer path with its own suppression key when newcomer store integration lands. No shared generic cooldown may alias the three policies. | PARTIAL, reminder/flood semantics closed; protection writer pending03 |

No code/runtime/Git publication by child. This evidence is an exact document review,not execution of S3 transaction code.

## Final security recheck: S3 766a681, S5 994211e, chief 5b85af8

Read current chief integration context and exact S3 rules/evaluator/protection records and writer assignments. Prior findings01…03 persist in both S3 766a681 and chief5b85af8: reservation writer still assigns compute_debited=min(measured,remaining) and compute_units=completed cost; zero-budget EvaluationCommit still requires reservation_id; ProtectionMode remains without generation/coverage/counters and no explicit newcomer fact/observation physical mapping. Correct CE prose does not repair these literal writer/schema mismatches. No new claim of closure is made.

S4-766-01 / P1, matching S5 S3-R1-08: automation_window.entity.scope_kind is incorrectly TENANT/GLOBAL_OWNER, inherited from AuthorityScope. Selected E1 needs TENANT/RESOURCE. Direct Draft202012Validator property counterexample on exact766a681 bytes confirms RESOURCE rejected,GLOBAL_OWNER accepted,TENANT accepted. Required correction is a separate AutomationWindowKind enum RESOURCE/TENANT in entity/field dictionary/DDL/writer/fixtures; tenant_id always mandatory,RESOURCE scope_id belongs to that tenant,TENANT scope_id equals tenant_id. Foreign resource and global-owner kind denied. §13 now states this distinct typing explicitly. Status OPEN, S3 editor.

Six-package assessment within this child review:

| Package | Relevant evidence and limit | Assessment |
| --- | --- | --- |
| D2-S4-01 auth | Chief5b85af8 adds first-owner/invited factor context; full auth lifecycle belongs parent/auth editor. Rule local publication proof is kept local-only. | This review does not independently close full auth package. |
| D2-S4-02 permissions/isolation | Quota kind must differ from AuthorityScope; exact RESOURCE positive currently fails and GLOBAL_OWNER passes. | OPEN integration findingS4-766-01. |
| D2-S4-03 privacy/identity/data | No new Profile/Handle change reviewed here. Evaluator/detector retention and37d restore fences preserved. | Scope-limited review, no new privacy closure claim. |
| D2-S4-04 RuleSpec/evaluator | Receive-time detector and CE durable protocol prose/states are aligned; exact precharge writer,zero-budget receipt and automation kind remain incompatible. | PARTIAL pending01/02/S4-766-01. |
| D2-S4-05 abuse/secret custody | Manual newcomer/raid review-only semantics,expiry,generation/quota/suppression are specified; corresponding physical protection stores/writers incomplete. | PARTIAL pending03; no new secret payload introduced. |
| D2-S4-06 operations/recovery | Original minute settlement,37d fences,uncertain-own-effect quarantine and independent event/intent counters preserved. Build/support runpack not re-audited by this child. | Recovery semantics reviewed; full operations closure remains parent responsibility. |

No manifest edits and no Git publication. This recheck uses local exact committed files and document validation only. Product/runtime/live tests NOT_RUN. Child processes launched by this child:0.

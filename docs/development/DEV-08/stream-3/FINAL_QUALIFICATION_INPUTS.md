# S3 engineering reading of final qualification inputs

Read-only source review, NOT independent audit or execution PASS. No tests, CI,
collector execution or historical investigation rerun. No foreign source edited.

Input roles: S5 test/harness source **9c5694964d8522b8a6d6f32315897dc99efda047**,
tree **0f1d99ef804c9d65d61f39b3cb9188aa5f802507**. This S5 branch does NOT contain
idempotency.rs or API_SEAMS.md; do not attribute those product inputs to this SHA.
Comparison contract: API_SEAMS at **181f292c944a62e7e794e2e96db05ec6fa232e53**,
lines43–52. Own implementation: idempotency.rs at
**dabc1344c701018473834a2d6174f4973b643a15**,
tree dc8ce3227248b1f7e275001e8ce1c447f863ca9d. This is a source-role comparison,
not a new qualified composition. All references below refer to exact named inputs.

Abbreviations (all under docs/development/DEV-08): cases=fixtures/native_cases.json;
driver=qualification/dev08_native_driver.py; facts=qualification/dev08_native_facts.py;
observer=qualification/dev08_observer.py; collector=qualification/dev08_collect.py.
Native=crates/runtime/tests/dev08_transaction_real.rs. Ranges identify relevant
assertions, not a claim that those assertions actually executed in this review.

## Case → assertion map

| Case / source | Concrete assertion path | Source-level coverage |
| --- | --- | --- |
| G-original-replay, cases:252–288 | Native:41–49 sequential create→update→same create; facts:38–39 requires two committed sets/current version2; facts:53–56 binds exact semantic tuple/digest/saved result; facts:63 requires original receipt and replay version1 | Original saved receipt/version survives later CAS; no extra committed atomic set. |
| H-payload-conflict, cases:290–319 | facts:23 exact IdempotencyConflict multiset; facts:30,38–39 one new committed result/record version1; observer:25–35 requires complete unique linked set | Same key/NULL target/child, changed value rejected; committed result cardinality preserved. This is not full per-operation snapshot equality (gap1). |
| I-concurrent-identical, cases:321–346 | Native:26–32 opens two actual connections and barrier; Native:48 tokio::join; facts:21 checks barrier marker; facts:64 one receipt and replay flags [false,true]; facts:38 one set | Real two-session simultaneous attempts, one aggregate/receipt. Actual server UNIQUE wait is not independently asserted (gap3). |
| I-concurrent-conflict, cases:348–375 | Same two-session path; facts:23 requires IdempotencyConflict, facts:30/38 exactly one committed result; facts:53–62 binds actual winning digest/record | Concurrent same semantic key/different value has one committed winner. |
| G-revoked-replay, cases:607–639 | Native:42–45 pauses before replay; driver:51–59 operator snapshot→revoked=true→snapshot→release; facts:23 ReplayDenied; facts:42–46 isolates operator table changes, one committed set remains | Fresh revocation denial after existing receipt, not receipt-as-authority. Full post-denial immutability remains gap1. |
| G-deleted-replay, cases:641–673 | Same phase barrier and operator deleted=true; facts:23 ReplayDenied; observer:27 exact closed result keys | Deleted fixture scope denied; no cached personal-field delivery. No partial-field redaction claim: closed fixture result has no arbitrary personal content and denial is permitted. |
| G-restore-denied, cases:675–707 | Same operator barrier, restore_ready=false; facts:23 ReplayDenied; facts:42–46 requires final authority equals operator-after | Existing receipt cannot override current restore fence. |
| G-expired-replay, cases:709–741 | driver:58 moves created/updated to8days ago and expiry to1day ago; facts:23 RetentionExpired; facts:38 retains one receipt/set | Expired identity refused and not replaced by another successful mutation. Exact boundary and no-extension immutability remain gaps1/2. |
| Ordinary admitted cases | facts:56 requires expires_at-created_at=7days, except expired operator fixture; facts:12–14 independently recomputes exact expected integer digest | Exact604800s interval and canonical digest comparison; not proof of frozen original admission time across replay. |
| M-denied, cases:558–580 | driver:43 allowed=false; facts:23 ReplayDenied and facts:37 complete before==after | Actual authority denial before any successful mutation, full unchanged database for this single-operation case. |
| M-semantic-scope-separation, cases:901–947 | Four same-key creates in TENANT_A/B,OWNER_A/B; facts:38 expected four records/results; facts:53–55 matches exact tagged scope/actor/child/version/NULL target/key | Tenant/global-owner partitioning and NULL-safe absent-create uniqueness exercised; no empty target substituted. |
| M-semantic-actor-separation, cases:949–979 | Same scope/key, actorsA/B; facts:38 two records/results; facts:53–55 exact actor predicate | Actor namespace partitioning. |
| Production authority, every native case | Native:51–54 requires product authority error/NotAttempted and prints kind; facts:19 requires exact AuthorityUnavailable NotAttempted | Product authority cannot be conferred by fixture replay or result. |
| C-claim-obligation/C-rollback/C-drop | cases:25–120; facts:28–30/37–38 unchanged or zero committed sets; observer:25 only durable COMMITTED and35 no orphan atomic set | No durable successful claim/result on rollback/drop. This does not specifically force a second same-key waiter after winner rollback (gap3). |
| Retained regressions | collector:12–15 invokes unchanged retained collector, Counter inclusion and exact old isolated calls/counts; collector:22–23 combines old/new separately; collector:31–32 exact16 requirement rows | Existing acceptance is consumed and checked on bound source, not reassigned from history by this reading. No rerun here. |

Shared evidence guards: driver:14–16 pins actual consumed bytes; driver:72–79 checks
backend absence and invokes independent facts. observer:5–10 captures complete six
tables in one PG snapshot; observer:12–19/55–63 checks DB/PG16.8/row keys/exact
column sets and UTC fields. observer:25–35 verifies closed result and complete
receipt/audit/event/claim/scope/actor/version linkage, preventing duplicate/orphan
sets. facts:67–95 pins source/tree, exact case definitions, finite output inventory,
actual native exit/identity and cleanup. collector:8–17/34–37 checks source/program
hashes, invokes semantic native validation and checks all delivered hashes. These
are substantive assertions, not merely producer PASS strings.

## Concrete remaining coverage gaps at this S5 SHA

1. **Replay/refusal immutability and retention nonextension are not fully asserted.**
   facts:40–46 compares final authority with operator-after but does not compare
   other runtime tables in operator-after vs final snapshot. The loop at43–44
   compares operator-before to operator-after only (operator isolation). These
   replay specs have unchanged=false (cases:634,668,702,736); facts:37 therefore
   does not assert full unchanged state for the denied replay. A write to receipt
   timestamps after the operator barrier can survive current count/link checks.
   G-original-replay has no snapshot between its update and final replay; facts:56
   checks only final seven-day interval. Moving created_at and expires_at together
   on replay preserves that interval and can evade it. Minimal closure: snapshot
   immediately before final replay and compare ALL six tables after replay/denial;
   for operator cases the existing operator-after snapshot is already available.
   This directly addresses API_SEAMS:52 "no replay extension/reclaim" and
   09_DATA:2248 serialized original result/current replay semantics.

2. **Exact retention edge and missing/expired authority are not native witnesses.**
   Only expiry setup is driver:58's8days/1day-back adjustment; authority seeds at
   driver:41 all expire in1day. No case mutates authority expiry/removes its row,
   and no case tests just-inside/exact604800s receipt boundary. Positive seven-day
   interval and well-expired denial are covered; exact time comparison/missing
   authority paths in own source:464,526 are not qualified by these scenarios.
   Add bounded DB-clock/source-controlled edge cases if Chief requires those paths
   before freeze; do not label the current8day fixture as exact boundary evidence.

3. **The server wait/re-read and rollback-winner recovery paths are not forced.**
   Native:28–29/48 synchronizes connected tasks before execution, and facts:21
   checks that marker. There is no assertion that one backend actually waits on
   the semantic UNIQUE conflict while the other's claim is uncommitted. Serial
   scheduling after the barrier can satisfy current I assertions. Also no I case
   rolls back the first same-key claimant then observes a waiting loser proceed.
   API_SEAMS:52's READ COMMITTED lock/re-read implementation is present in own
   source:495–554, but deterministic branch evidence needs an actual bounded lock
   hold and server wait observation, not just a client barrier. Existing I coverage
   remains useful real two-session concurrency, not a mock; this is its precise limit.

4. **Native same-key changed expected-version and child partition are absent.**
   H-payload-conflict varies value only. D-stale (cases:121–161) uses different
   keys D-good/D-stale and proves CAS conflict, not IdempotencyConflict for a changed
   expected version under the SAME update key/target. G-original-replay's update
   uses G-fresh, so it does not witness same-key separation by trusted child.
   Minimal cases: commit update keyK at expected1, repeat K/same target/value with
   expected2→IdempotencyConflict; and fixed Create/Update descriptors using same
   key with appropriate targets→separate identities. Contractversion is correctly
   asserted as1 at facts:54; no unsupported version2 or product Registry should be
   invented just to add a positive version partition test.

These are engineering evidence gaps, not a new independent product finding or a
request to expand into Registry/OP authority. Current source behavior implements
no result redaction beyond safe closed fields plus denial; that is compatible with
the fixture scope and must not be advertised as full product privacy implementation.
No own/foreign source change was made in this assignment. No successful execution
was inferred from source assertions; Chief decides qualification disposition.

## State

Assigned read-only mapping delivered; S3 stops after publication as requested.
No progress weight added for an independent audit (none performed). DEV08 last
locally confirmed10% [██░░░░░░░░░░░░░░░░░░], delta0; S3 prior65%
[█████████████░░░░░░░] with this reading COMPLETE; S1/S2/S4/S5 current percentages
and states not reassessed. Main/D2 untouched; no tests/CI/DEV09/deployment.

## Exact read inputs (Git blob + SHA-256)

| Revision | Path | Blob | SHA-256 |
|---|---|---|---|
| 9c5694964d8522b8a6d6f32315897dc99efda047 | crates/runtime/tests/dev08_transaction_real.rs | 2d6cd300621a9a7d984909f8a045dc5f6685cd26 | c9585c1a894d131e76050eb345848402f533b5dbcfa23344acd84a59e0da5834 |
| 9c5694964d8522b8a6d6f32315897dc99efda047 | docs/development/DEV-08/fixtures/native_cases.json | dc70454679df3797efe875b0cb8ad736b7955e26 | 1c213e5014286a3d32888fec66404ad57079de16e3d50b352dc890ace6f3159d |
| 9c5694964d8522b8a6d6f32315897dc99efda047 | docs/development/DEV-08/qualification/dev08_native_driver.py | 7dd0e71a096a5e8bfbbe6c02020040fbc09c0d94 | 7ea7d22aad786aa0656ab9ad4813d0ba5a1984d7350acb0ebeb0c4f23b4febf5 |
| 9c5694964d8522b8a6d6f32315897dc99efda047 | docs/development/DEV-08/qualification/dev08_native_facts.py | 3998f3f548795c2db4ec9e4c41b11f64e13d30f3 | c8b0fce2b48d10785c23df2d02bb6e953df84d660bd877b6253c561099017916 |
| 9c5694964d8522b8a6d6f32315897dc99efda047 | docs/development/DEV-08/qualification/dev08_observer.py | 8e1e2cc9ef2096aad99efd1cde4c3ee84aaeb0b2 | d1f62c9dbe986a2a378a2263ef8385e9d38e0fb21ecf85054c0246d307cc3be4 |
| 9c5694964d8522b8a6d6f32315897dc99efda047 | docs/development/DEV-08/qualification/dev08_collect.py | a1a19697204e76bf32ce22c58a454298a9ce246c | b113e4f23dfaf74ab44e925400a8c9f031fa18304e566c61f08b7263d76d7edb |
| 9c5694964d8522b8a6d6f32315897dc99efda047 | docs/development/DEV-08/qualification/dev08_inventory.py | c32453cb3b2bda626d6336cee9ade58284eaf573 | 567ac4c85124ff62815311054661a13d4589a0dee3bac1988fea7a67e3e46f10 |
| 9c5694964d8522b8a6d6f32315897dc99efda047 | docs/development/DEV-08/qualification/dev08_selfcheck.py | bd2237748dee48868602a07c4bd19c129d15fe01 | 48d19f5b0da894f31ca6c019023ce42c82bfedf0c1e296f03b8de650b3004155 |
| 181f292c944a62e7e794e2e96db05ec6fa232e53 | docs/development/DEV-08/API_SEAMS.md | 2e96b4750c4f1a66564b7908ed5d56e122b04c72 | 0b74254e00ecabeb5cccae8f9dbde6279245d5a69c0b19fb5501741a1ac4a229 |
| dabc1344c701018473834a2d6174f4973b643a15 | crates/runtime/src/postgres/idempotency.rs | aaed45e1a83e2a4cc8fd3c858e97dc30d190c769 | e121062f4ced14656d70aa45d809caf5039bb48f7c7524cb47f44f1221f8d434 |

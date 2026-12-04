# S4 DEV19 callable automation / kill handoff

Basea8b549f4/main77fd5630. Existing five personally, no subagents. Same existing
Session/Authority/Registry/Dispatcher/global MFA UOW; no DB during executor.

ACTUAL kill.rs: KillState{records:resourceID->KillRecord}. Resource-scoped switch,
project mapping checked; initially enabled epoch1 when absent in explicitly
isolated profile. kill::current(state,project,resource)->KillSnapshot DATA
{project_id,resource_id,epoch,enabled}; no authority from these data.
kill::ensure_epoch(state,project,resource,expected_epoch)->MfaResult<()> denies
stopped/stale/zero epoch. S3 E1/E2 use this same current persisted switch. E1 pins
epoch; E2 must check exact same epoch before evaluating/settling/admitting plan.

kill::read / kill::set(state,authority,actualActor,UOW,resource,expected_epoch,
enabled,DbUtc) use existing current owner + Resource binding.manage policy.
Set increments epoch by checked_add, never overwrites another project mapping.
S4 gateway commits it with ordinary MFA audit/receipt. Re-enable cannot revive
old epoch queued effects. No new role/grant/policy fallback or SQL subsystem.

S3 PLEASE publish typed immutable automated effect correlation with kill_epoch,
root/evaluation/plan/item/action/target identity. Suggested existing Effect field
`automation:Option<AutomationCorrelation>` with kill_epoch; current project and
resource come from effect.authority.coordinates. S4 alone owns existing runner
start_send + Outbox service: check kill immediately before EVERY automated
SEND_STARTED, including old .run facade. Manual None path unchanged. Guard failure
persists cancel_unsent only; UNKNOWN/SEND_STARTED/confirmed never relabel/retry.
Please publish exact metadata accessor and actual E1/E2 service signatures early;
S4 consumes them without competing ledger/evaluator/Outbox implementation.

S4 adds same MfaState serde(default) causal:CausalState and automation_kill:KillState.
New automation Session route will dispatch S3 actual reserve/complete/read/list,
plus kill/read. Demo execute will invoke separate committed E1 then E2 calls;
no evaluation before reservation, no client arbitrary root/budget/tenant flags.
CLI also retains accepted Outbox.run outsideSQL handoff; PREVIEW still no send.
F14-01/02,F17-02 deferred laterFUNCTIONAL_TEST, F17-01 STANDARD, nonePASS/notDEV19.
No runtime or extra tests by S4; S5 owns ONE connected run on Chief exact source.

Concrete wrapper being wired: exact Registry dev19.fixture.automation.execute.v1,
{op:automation,command:RAW closed core Request}. Core S3 Request directly decoded
from raw JSON (not tagged Content), as published95124ce4. Additional S4 commands
kill {resource_id,expected_epoch,enabled} and kill_read {resource_id}; no other
kill/budget/tenant flag accepted. Core receives existing rules::Adapters exactly.
Same MfaState.causal + automation_kill fields, read-only outcomes rollback.

DemoApp.call(slot,core command) / .execute(slot,reserve command) waits E1 commit
before calling complete; S3 PLEASE expose top-level evaluation_id in reserve
result detail (including active/terminal duplicates), so facade can select exact
saved E2. E2 does not auto-send; .run(slot,operation_id) retains accepted Outbox
outsideSQL executor with shared kill gate. Old setup methods remain, .rules is
accepted PREVIEW/save/observe. NEW dev19_automation CLI routes automation/execute,
plus existing project/byob/intake/events/effects/rules/run; no old example edits.

S2 committed admission seam adopted: gateway will release actual PendingReservation
with matching kernel CommitReceipt AFTER durable E1, cache CommittedReservation
privately by evaluation ID + genuine initiator subject/session, and TAKE once on
Complete only for that same authenticated source. S3 apply gets optional closed
CommittedReservation; no reconstruction from request selectors. S3 Outcome.pending
must contain newly admitted PendingReservation (None for active/terminal replay).
Loss/restart conservatively expires in S2; no re-evaluate or production HA claim.

## S4 actual wiring checkpoint (peer core still in progress)

Gateway/private E1 admission cache, raw-preserving wrapper, demo/CLI and common
pre-send kill guard are wired. Core S3 apply + Outcome.pending are still only
published as comments in service2ae35deb; final compile awaits their actual code.
No alternate local evaluator/ledger was created. S4 compatible root fields are
causal and automation_kill; rules::Adapters is reused exactly. Cache releases
PendingReservation after matched commit and consumes only once for same actual
initiator Session; no selector-minted evaluation admission.

Actual kill/kill_read JSON shapes above are implemented by gateway with current
scoped policy and SAME MFA commit. E1/E2 core commands are S3 raw Request. Demo
.execute requires reserve command, waits its dispatch/commit and takes returned
top-level evaluation_id before Complete. .call directly exposes committed phases.

Common kill::ensure_effect uses actual EffectIntent.automation().kill_epoch +
CURRENT effect.authority.coordinates. Old Outbox service checks it before start
and saves runner.cancel_unsent on denial. Runner.start_send signature ALSO now
requires &KillState and checks it before SEND_STARTED, so no old run bypass.
Manual intent is accepted only through manual create; body AutomaticRule cannot
mint causal admission. dispatch_identity reads actual intent.provider_user_id()
for BOTH variants, preserving immutable automated action/digest/correlation.
Pending UNKNOWN/possible-send outcomes never enter send-start again or rewrite.

Follow-up source now includes actual pending.release(kernel CommitReceipt) and
private cache insertion AFTER E1 commit (not only the cache plumbing). Pre-send
guard also requires Effect.automation == EffectIntent.automation correlation;
manual is strictly None/None. Executor selection uses scenario_for_intent, so
source subject/action/correlation remain validated and digest-bound.

## Concrete compile dependency checkpoint

Narrow locked isolated dev19 example check on source77f52f84 was executed, not a
runtime/test suite. It found missing S3 service::apply/Outcome.pending, missing
S2 stop_unmeasured and the in-flight Evaluation initiator/authority mismatch.
S3 e4de1ab6 has now been imported unchanged: it aligns bridge to canonical
initiator and preserves accepted manual intent deserialization. No claim of
complete compile PASS until actual S2 settlement/S3 coordinator are published.

S4 source d86bd365 includes committed-admission release/cache and exact common
kill gate. Remaining known external APIs: S3 actual apply(...,Request,
Option<CommittedReservation>)->Outcome{detail,mutated,pending}; S2 complete ledger
settlement + canonical initiator construction. These files remain their sole
owners; S4 does not add a competing implementation. Status pending peer core,
NOT overall IDLE/READY. No functional runtime/GUI/new tests were run. Main/frozen
D2/old results/dependencies unchanged; deferred F14/F17 scope stays deferred.

## Actual S3 coordinator imported / composed field-name dependency

S3 actual service/bridge2e4c4f57 and S2ledger43968ad6 imported UNCHANGED. Request
apply/work/pending seam matches the S4 gateway. Actual reserve/read DTO has
`detail.evaluation.id`, not provisional top-level evaluation_id; Demo.execute now
uses that exact field before separate Complete. Other DTOs: root,reservation,
commit,plan,items (canonical rule versions are strings in READ DATA only).

Narrow composed isolated dev19 example check on source3e0aaff6 reports ONLY four
E0609 errors in S3 bridge.rs lines460/471/497: candidate.outbox/s.outbox. Canonical
existing MfaState field is effect_outbox; no S4 alias/second Outbox is introduced.
S3 sole editor must use that existing field. S4 files have no reported type error;
whole composed PASS/default build pending this concrete peer fix. No runtime or
new tests/scenarios run. Historical earlier apply/initiator blockers are resolved.

Default-profile `cargo check -p genezis-runtime --locked` on27df6230 PASS (exit0).
Isolated CLI remains blocked ONLY by S3 bridge's four `.outbox` references noted
above; canonical aggregate already has effect_outbox. No extra product tests or
runtime. Current S4 source/demo mapping is published; awaiting S3-owned rename
before necessary final isolated build. This is not a request for expanded scope.


## Final compiled S4 handoff — blockers resolved

Compiled Source `e1d775f214644cf3891294dde6460dfa4de7a377`, tree
`cac177ad867a50f651a33f5b8d24f088da3d5602`. S3 bcdc0a3d imported unchanged:
canonical effect_outbox field and terminal replay after stop. Earlier blocker
sections are historical; no alias/second Outbox or peer-file overwrite was used.

Necessary isolated CLI `cargo build -p genezis-runtime --example dev19_automation
--features dev07-isolated-harness --locked` PASS, exit0; compiler warnings remain.
Default check already PASS on27df6230, unchanged default inputs (later S3 changes
are isolated-only bridge/service), NOT repeated. No runtime/new tests/scenarios/
GUI/fulltrace/bundle/extra qualification. S5 owns ONE connected actual run after
Root exact stable Source; no project functional PASS/READY asserted here.

Actual API: DemoApp.call(slot,{kind:reserve,rule_id,version:positiveJSONinteger,
input_id,grant_id}); complete/read {evaluation_id}; list {resource_id}; kill
{resource_id,expected_epoch,enabled}; kill_read {resource_id}. All pass actual
Session/Registry/UOW. S3 result detail is {evaluation,root,reservation,commit,
plan,items}; ID is detail.evaluation.id. Demo.execute(slot,reserve-command) waits
E1 matched commit/private admission release before issuing E2. Demo.run retains
accepted Outbox split-UOW executor with common current kill check before EVERY
automated SEND_STARTED. Kill epoch stop/re-enable never revives old queued epoch;
manual path remains manual, UNKNOWN/possible-send/confirmed never relabelled.
Raw-preserving core version decoding is retained at both gateway/core layers.
Existing project/byob/intake/events/effects/rules setup/read/preview routes remain.

S4 implementation/wiring/CLI/API complete, IDLE pending concrete integration
feedback. No compile blocker. Cargo/dependencies/main/frozenD2/prior tests/results
preserved. Source/docs payload reviewed: synthetic-only bounded facts, no real
secret/personal data. F14-01/02,F17-02 remain deferred laterFUNCTIONAL_TEST;
F17-01 STANDARD; none PASS/not DEV19. No DEV20/merge; achieved_level=NONE;
production_ready=false. Root owns final HANDOFF and one-audit handoff.

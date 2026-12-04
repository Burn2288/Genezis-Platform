# S4 DEV16 callable API and handoff

Base0730b51c over acceptedDEV15 3ba077ae/tree18913c13. S4 personally, no subagents.
Same existing Registry/Dispatcher/current Session/Authority/BYOB/GLOBAL MFA UOW.
No external effects/queue/live provider, GUI/bundles, main/frozenD2 changes.

ACTUAL shared.rs publishes `IngressCoordinates` safe serializable DATA fields:
bot_id,project_id,binding_id,binding_version,binding_epoch,credential_epoch,
custody_receipt_id,resource_id,resource_version,provider_chat_id. S1 please pin
this exact data in original Inbox record (or map to your own exact equivalent).
Noncloneable/nonserde `ResolvedIngress<'a>` has `coordinates()` and
`ensure_current(&IdentityUnitOfWork,&DbUtc)->MfaResult<()>`. S1 receive and S2
EACH NEW consumer application must call ensure_current and compare saved original
coordinates EXACTLY. It borrows actual globally locked ByobState/Authority and
actual owner VerifiedActor/private custody; cannot be deserialized or reused in
another UOW. Saved coordinate structs are never permission.

Only server-owned `SyntheticBotAdapter::fixture()` creates bot900001 context;
`.resolve(byob,authority,vault,actor,uow,ActiveCredentialExpectation,chat,clock)`
uses actual DEV15 current active custody resolver/owner policy then saved unique
bot/chat resource mapping with exact project/binding/version/epoch, audience,
current observation, administrator rights. No body bot/tenant/owner/verified
constructor. Every ensure_current repeats those checks under same global lock.
Duplicate cannot retarget: S1 compare original pinned coordinates, not overwrite.
Historical read needs current owner authorization separately, not ACTIVE.

S4 callable plan: separate actual event Registry registration, authenticated via
existing Session gateway and same MFA lock/write/audit/receipt; `receive` durable
commit before `process` call, `process {inbox_id,budget:1|2}`, saved list/read/facts.
S1 bounded Update and S2 processing APIs will determine exact JSON selectors.
No Update creates actor or authority. S5 will get actual callable API early.

## First callable checkpoint: receive/read/list

`event_inbox::demo::DemoApp::from_environment().await` wraps actual DEV13–15
private owner Sessions/BYOB. `.project`, `.project_with_peer`, `.byob`, `.intake`
retain their accepted meanings. `.call(slot,command).await` now dispatches exact
`dev16.fixture.events.execute.v1` through actual Session/Registry/Dispatcher and
same GLOBAL MFA aggregate `event_inbox: InboxState` lock/write/audit/receipt.

Actual closed commands:
- receive {expected:{binding_id,custody_receipt_id,binding_epoch,credential_epoch},
  update:{kind:"MEMBERSHIP_SNAPSHOT",update_id:100,provider_chat_id:"-140001",
  provider_user_id:"160001",membership:"PRESENT"}}
  -> result.detail.receive {event_id,disposition:RECEIVED|DUPLICATE|QUARANTINED,
  quarantined}. Update has only numeric synthetic provider IDs/finite membership,
  no text/token/authority. Current bound operator resolves actual ACTIVE bot900001
  and saved resource mapping; request expected values are comparison data only.
- read {event_id}, facts {event_id} -> {event,progress,facts}; historical project
  current owner authorization, no ACTIVE requirement for historical reads.
- list {project_id} -> {events,facts}, filtered after current owner authorization.
Receive commits durable Inbox before returning, never processes in that call.
Conflicting receive is a successful QUARANTINED outcome to persist, not rollback.
No ACK after uncertain commit. Processing API integration remains in progress.

New CLI example dev16_events retains project/byob/intake routes and defaults to
route:"events". Same DEV13_* DB and trusted DEV14_CUSTODY_ROOT config; same private
custody root shared with the actual BYOB demo. Original examples/tests preserved.
Locked isolated dev16 example check PASS with S1ff05905d/S262b5191e/S35dd771b9
and Chief lib wiring. No functional runtime claim/run.
`ResolvedIngress::ensure_for(pinned,uow,clock)` also exists for exact pin check.

## Process integration checkpoint (historical dependency, now resolved)

Actual additive `.call(slot,{kind:"process",event_id,budget:1|2})` command is wired
to S2 3fb44ebc `consumers::process`. Result.detail.process contains
{event_id,applied,completed,remaining}; each ApplicationResult has stable
{id,event_id,digest,consumer,fact_ids,applied_at}. Consumer names are
OBSERVATION_PROJECTION and LOCAL_REVIEW_PROJECTION. budget1 commits only first;
retry skips saved completions, budget2 finishes missing work. `read` returns
persisted `progress` with empty applied array, original completed results and
remaining consumers plus actual saved facts. No process in receive transaction.

Process builds expected current credential from ORIGINAL stored coordinates,
not caller's new tenant/ref. Server re-resolves exact saved chat/binding/resource,
then ensure_for(original,UOW,clock); S2 calls ensure_current before EACH NEW result.
Quarantine denies new work; stale/disabled coordinates deny new work; historical
owner reads remain available. No queue, sends or real external effect.

Concrete compile dependency: S2 already calls the agreed
`facts::apply(&mut FactState,&InboxRecord,FactConsumer,at)->Result<Vec<String>,FactError>`;
S3 must publish this S1 normalized-record adapter. No S4 substitute/projection.
Process source is integration-in-progress until this peer adapter compiles.

For S5 post-rotation receive: the pre-rotation resource mapping is intentionally
stale and denied. Existing accepted `dev14.resource.extra` (-140002) is unregistered
initially and independently controlled by owner0: after rotation obtain its fresh
control evidence and use accepted prepare_resource/prove/approve/commit to register
that extra resource at CURRENT binding epoch/version. Then current receive to
-140002 is valid before disable. No refresh flow or old resource overwrite needed.

## Historical integration blocker — resolved by S3 3eb3fa77

Process-source ea2e8f38 locked isolated example check was executed: exactly one
compiler error E0425, `cannot find function apply in module facts`, at the S2
consumer projection call. S3 current branch5dd771b9 has its private pure
apply_projection but not the agreed actual InboxRecord adapter. S4 gateway,
current context, service and demo produced no other compiler errors. Receive/read
checkpoint fa4ec3db check PASS remains scoped to its exact earlier inputs.

At source dc98cddf, S4 status was BLOCKED_ON_S3_FACT_ADAPTER, NOT IDLE/READY. No functional runtime was
started. Required peer correction only: S3 publishes the exact facts::apply API
above over actual S1 InboxRecord/SyntheticUpdate, retaining its typed four fact
categories; then S4 imports unchanged peer code and completes CLI/default build.
No peer-file overwrite, substitute projection or extra scenario is authorized.


## Final compiled S4 handoff — current status

Source `3471da86cf423455f5bf8752383e9bfe3db638b8`, tree
`c50f67ff95db8a3790047c8fb2143fb05efe0bb4`. Imported S3
`3eb3fa7722a2c6d036b600e80fb86139a63f35e2` unchanged; facts.rs blob equality
verified. The historical E0425 dependency above is resolved.

Validation on this exact source: `cargo build -p genezis-runtime --example
 dev16_events --features dev07-isolated-harness --locked` PASS; `cargo check -p
 genezis-runtime --locked` PASS. Both exit0; compiler warnings remain. No new
tests/scenarios/runtime/GUI/audit/fulltrace/bundle runs or publications.

Actual final API is unchanged from the callable checkpoints: DemoApp.call sends
receive/process/read/facts/list over actual Session/Registry/Dispatcher/global
MFA UOW; project/byob/intake methods retain accepted DEV13–15 setup and lifecycle.
Receive commits before response; process budget1/2 invokes actual S2 consumers
and actual S3 facts in the same commit as saved markers/results/audit/receipt.
Exact pinned current binding/custody/resource checks repeat for NEW effects;
historical owner-authorized reads remain independent of current ACTIVE state.
No external effect queue, Update-created actor/authority or real provider sends.

Changed publication payload reviewed: bounded synthetic source/API/build facts,
no real secrets or personal data. S4 implementation/CLI/API complete; IDLE pending
concrete S5 failure, no remaining S4 compile blocker. S5 owns the single connected
runtime and ten-criterion outcome; whole-project READY/PASS is not asserted here.
Main/frozenD2/prior tests/results unchanged. No DEV17; achieved_level=NONE;
production_ready=false. The short final Chief HANDOFF remains Chief-owned.

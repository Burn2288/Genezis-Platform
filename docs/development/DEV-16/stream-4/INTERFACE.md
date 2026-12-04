# S4 DEV16 early concrete context seam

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

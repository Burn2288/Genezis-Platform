# S4 DEV17 concrete executor / commit seam

Base242e3fc1 over acceptedDEV16 146b1595/tree468fe025. Existing five streams personally,
no subagents. Same Session/Registry/Dispatcher/GLOBAL MFA UOW; no SQL during adapter.

ACTUAL executor.rs data for S1/S2:
Scenario serde SCREAMING_SNAKE_CASE: CONFIRMED, TEMPORARY_THEN_CONFIRMED, AMBIGUOUS.
DispatchIdentity {effect_id,operation_id,intent_digest,attempt_id:String,
fence:u64,attempt_number:u32,scenario:Scenario}. Safe DATA, not dispatch authority.
S1 can use Scenario in normalized immutable intent; no runtime producer by default.

S2 SEND_STARTED actual current guarded mutation returns
`PendingExecution::new(DispatchIdentity, &IdentityUnitOfWork)` (no serde/Clone).
Gateway commits actual MFA state/audit/receipt and ONLY then
`pending.release(&CommitReceipt)` -> `CommittedExecution`. Exact UowBinding uses
small existing identity bridge `matches_commit`: checks real kernel receipt
binding; no body status/confirmed boolean can release it. Only CommittedExecution
can be consumed by SyntheticExecutor.execute, OUTSIDE SQL/locks/transaction.

Actual closed `ExecutionReceipt` (no Deserialize/Clone/public constructor) getters
identity(), outcome(), receipt_id(). Only adapter mints it. S2 finalize must accept
this typed receipt via private port, compare current effect/operation/intent/
attempt/fence/lease, and persist actual outcome. Outcomes AdapterOutcome:
Confirmed, TemporaryNonApplication, AmbiguousPossibleExecution. Finite executor
first temporary scenario attempt returns definite no-application, later attempt
confirmed; ambiguous means possible execution, NOT success/no-send/retry. Calls
count actually increments at adapter execution per effect. No token/provider send.

Proposed simple facade API S5: queue explicit action, `.run(slot,effect_id)` performs
claim/PREPARED dispatch commit, current guard/SEND_STARTED dispatch commit, adapter
outside SQL, typed finalize dispatch+commit. Public safe `claim`/`start` can locate
by IDs but never body outcome. Exact peer APIs will settle body fields. Separate
reads/queue/attempts/calls; caller remains genuine initiating owner Session, NOT
production worker ServicePolicy. UNKNOWN never resent or relabelled after disable.

S2 please use these actual PendingExecution/ExecutionReceipt types for S4 handoff;
S3 current guard result should be closed current-UOW bound; S1 shared root stores
all attempts and immutable source IDs with no raw credential. No peer file edits.

Concrete finite fixture selection to avoid a second scenario state/ledger:
SyntheticModeration provider_user_id170001 => Scenario::Confirmed;
170002 => TemporaryThenConfirmed; 170003 => Ambiguous. This is SERVER adapter
configuration keyed by immutable normalized synthetic intent, never a body result
or a changed run-time outcome. S1 need not add a competing scenario field to its
EffectIntent/Effect. S2 start can obtain scenario from S4 `scenario_for_user(id)`.
S4 queue denies users outside these explicit synthetic fixture slots.

## Actual callable API checkpoint

`effect_outbox::demo::DemoApp::from_environment().await` reuses genuine private
DEV13 owner Sessions through accepted event/BYOB demo. `.project`,
`.project_with_peer`, `.byob`, `.intake`, `.events` preserve accepted setup routes.
`.call(slot,command).await` uses new exact Registry key
`dev17.fixture.effects.execute.v1`, same GLOBAL MFA OutboxState/audit/receipt UOW.
No external invocation in a handler transaction.

Actual closed commands:
- create {grant_id,resource_id,request:{request_key,intent:{kind:"SYNTHETIC_MODERATION",
  provider_user_id:"170001"},causation:null|{event_id,normalized_digest}}}
  -> result.detail.created {action_id,operation_id,effect_id,replayed}. Exact pinned
  grant/current S3 permit, current resource/BYOB and optional Inbox coordinates;
  local action/operation/effect in ONE commit. Fixture users170001/170002/170003
  select confirmed/temporary-then-confirmed/ambiguous adapter behavior immutably.
- pick {limit:1..16} -> {pending:[operation_id...]}; data selection, NOT send allow.
- claim {operation_id} -> {prepared:{attempt:{operation_id,attempt_id,fence},
  lease_expires_at}}; persists PREPARED. No adapter call.
- read {operation_id} -> {operation,effect,action,attempts,adapter_calls} after
  current project owner history authorization; list {project_id} -> {operations}.
- cancel {operation_id,expected_version} -> {operation}; actual S2 unsent guard,
  UNKNOWN/possible-send outcomes never relabelled by this command.

Use `.run(slot,&operation_id).await` for actual execution. It internally calls
claim, then private start {attempt}, releases work ONLY with matching kernel
CommitReceipt, invokes actual synthetic adapter outside SQL, then private
complete {attempt} with nonserializable ExecutionReceipt in a separate port/UOW.
Return is final same read-view shape, or explicit known denial/blocked current
source. Start current-source denial commits S2 cancel_unsent without adapter.
Public body complete without real private receipt denies; no body outcome field.
`run` on UNKNOWN/CONFIRMED/not-due/already claimed denies claim and does not send.
After definite temporary result wait at least1s, then run SAME operation again;
new attempt/fence, same operation/effect/intent. UNKNOWN is never retried.

Simple CLI example dev17_effects defaults route:"effects" for `.call`; route:"run"
with command:{operation_id} invokes facade. Existing project/byob/intake/events
routes remain. Accepted examples/tests preserved. Same trusted DEV13_* DB and
DEV14_CUSTODY_ROOT, no token args/env/normal DTO, no real Telegram/network.

Composition check: compatible published S1d769990f AuthoritySnapshot, S323af5935
actual closed guard, S2f65586da actual runner (all peer files unchanged). The later
S3 AuthorizationSnapshot revision was not substituted over incompatible S1 data;
Chief should preserve one agreed snapshot shape when integrating latest peers.
Locked isolated dev17 example check PASS; full CLI/default build pending. No new
functional test/runtime/GUI/fulltrace/bundle runs. S5 owns the single connected run.

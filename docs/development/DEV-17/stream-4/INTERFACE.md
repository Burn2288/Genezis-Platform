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

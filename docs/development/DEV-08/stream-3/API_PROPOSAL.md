# S3 concrete API proposal — pending Chief common seams/ownership

Physical planned code: crates/runtime/src/postgres/idempotency.rs (S3 only).
Tests may be an inline private test module in that file; no new physical test path
requested yet. S1 owns postgres/uow.rs/module wiring; S2 owns version type; S4 owns
audit completion and safety. Existing dependencies already include serde_json,
serde_json_canonicalizer/SHA256/SQLx/chrono; no Cargo/lock/vendor change proposed.
Everything below is proposed crate-internal API, NOT implemented/public authority.
Names UnitOfWork/Version/TxError need Chief reconciliation, not auditor approval.

## Closed inputs and outputs

```rust
pub(crate) enum ReplayScope { Tenant(OpaqueId), GlobalOwner(OpaqueId) }
pub(crate) enum ReplayTarget { AbsentCreate, Existing(ResolvedTarget) }
pub(crate) struct SelectedReplayContext { /* private trusted actor/scope/child/version/lane */ }
pub(crate) struct CanonicalMutation { /* private validated nonsecret request bytes + exact expected version/target */ }
pub(crate) struct StoredChildResult { /* private validated child-safe schema result */ }
pub(crate) struct ReplayResult { /* private current-visible/redacted result, safe getter only */ }
pub(crate) struct ReplayClaim { /* private UOW identity/key/digest/completion obligation */ }
pub(crate) struct ReplayCandidate { /* private stored result; no raw getter */ }
pub(crate) enum ClaimOutcome { Claimed(ReplayClaim), Existing(ReplayCandidate) }
pub(crate) enum IdempotencyError {
    AuthorityUnavailable, UnsupportedLane, InvalidRequest, Conflict,
    RetentionExpired, ReplayDenied, Busy, StorageUnavailable, InvalidReceipt,
}
```

OpaqueId is existing contracts type; S2's Version models exact supported DB version,
never floating. ResolvedTarget is a closed child-specific canonical identity, not
user concatenation. SelectedReplayContext has NO production constructor from
IDs/bools/arrays; the future real Registry/owner port is its only production
producer. Neither enum itself nor a well-shaped row is authorization. Fixture
factory below is isolated and cannot construct a product authority type.

```rust
// S3 idempotency.rs, borrowing S1's sole existing transaction.
pub(crate) async fn claim(
    uow: &mut UnitOfWork<'_>, context: &SelectedReplayContext,
    request: &CanonicalMutation,
) -> Result<ClaimOutcome, IdempotencyError>;
pub(crate) async fn complete(
    uow: &mut UnitOfWork<'_>, claim: ReplayClaim,
    result: StoredChildResult,
) -> Result<(), IdempotencyError>;
pub(crate) async fn revalidate_replay(
    uow: &mut UnitOfWork<'_>, context: &SelectedReplayContext,
    candidate: ReplayCandidate,
) -> Result<ReplayResult, IdempotencyError>;
// No product producer available: returns AuthorityUnavailable BEFORE DB access.
pub(crate) fn production_context() -> Result<SelectedReplayContext, IdempotencyError>;
```

The apparent production signatures stay closed until real prerequisites exist;
production_context is explicit denial, not a way to initialize trusted authority.
No external plugin/caller implementation of a generic authorization trait. Current
visibility/epoch/privacy checks must use a sealed concrete owner adapter inside
revalidate_replay, not callback returning bool. With no product adapter it returns
AuthorityUnavailable and no stored result escapes. A fixture-only adapter reads
actual fixture authority/privacy rows under the SAME UOW, emits only fixture safe
result, and cannot be selected by production_context. Candidate bound to UOW,
context/key/digest; cross-UOW/context completion/replay denied and UOW poisoned.
ReplayResult returned to an executor is not externally deliverable before S1's
confirmed commit; no uncommitted success/output leaks. On commit uncertainty S1
returns unknown/unavailable and caller retries same key, not new intent blindly.

## Shared UOW obligations required from S1/S4

Proposal for S1 internal primitives (S1 sole editor, not duplicate transaction):

```rust
impl UnitOfWork<'_> {
    pub(crate) fn connection_mut(&mut self) -> Result<&mut sqlx::PgConnection, TxError>;
    pub(crate) fn mark_rollback_only(&mut self);
    // Register/resolve sealed completion obligations; commit rejects any pending
    // claim/audit obligation, including claim token drop without complete.
}
```

S3 stores an uncommitted semantic reservation before business mutation, using
INSERT ON CONFLICT on the exact D2 null-safe unique index followed by lock/re-read.
A transient CLAIMED row may exist only inside the same uncommitted TX (09_DATA
storage has state text; entity schema permits durable COMMITTED only). `complete`
sets exact safe result/COMMITTED and resolves the matching UOW obligation; if Chief
chooses no transient state, equivalent row reservation must still precede create.
Do not add a separately committed PENDING receipt or a new durable state/API.
S1 commit guard must reject unresolved claims; errors/drop poison/rollback entire
TX. If S1 cannot enforce this closed lifecycle, claim mutation remains disabled
rather than silently persisting provisional rows. Obligations are prerequisite
seam requirements, not invented implemented features.

Audit/result/main CAS writes all use this exact UOW. S4 audit failure prevents
commit and receipt success, never commits an error placeholder. No independent
S3 transaction/connection/commit. Unique winner reread uses READ COMMITTED semantics
or S1 explicitly handles serialization failure with full rollback/new admission;
REPEATABLE READ stale-snapshot reread cannot be treated as missing winning row.
No auto SQL retry inside an aborted TX. One bounded UOW deadline applies to waiting.
Expired record not reused. Receipt IDs server-owned CSPRNG; DB time computes
created/expiry; replay does not update timestamps/version/expiry. No cleanup DDL.

## Isolated seam for qualification (proposal, no new feature yet)

Reuse existing nondefault debug-only dev07-isolated-harness if Chief accepts;
release guard already exists. Fixed fixture descriptor whitelist maps to selected
catalog child/version1 with explicit synthetic context, NEVER product admission.
Expose only a consuming operation wrapper such as:

```rust
pub async fn exercise_idempotent_fixture(
    connection: PostgresConnection, request: FixtureMutationRequest,
) -> Result<FixtureCommittedOutcome, FixtureError>;
```

This wrapper owns S1 UOW, fixed fixture table operations, S2 CAS, S4 audit and S3
claim/complete/replay validation. No raw SQL string/table name/actor authority bool
provided by caller. Fixture request may vary synthetic key/payload/expected version
and choose finite fixture cases; those values are not trusted production identity.
Fixture setup DDL only via S5 disposable operator, no product migration/phase0 edit.
Fixture authority/privacy state is actual SQL rows, not mocked reauthorization.
Exact public fixture wrapper ownership/signature must be consolidated by Chief
(S1 orchestration/S5 consumer), not duplicated by four streams.

## Finite acceptance/fixture plan A–P (not results)

| Group | Proposed actual evidence and source requirement |
| --- | --- |
| A | Locked exact-source build/default+feature; no extra dependency, preserved D2; task3 dependency review. |
| B | Single UOW fixture mutation+audit+COMMITTED result visible together after actual commit; TX-01/ST-182. |
| C | Failure before complete and dropped claim: rollback removes aggregate/claim/audit; 09_DATA:2248. |
| D | Change expected version under same semantic key → Conflict, no writes; new key stale CAS → version conflict; X-06. |
| E/F | Two real PG sessions CAS race; loser has no receipt success/audit partial row; X-06. S2/S5 own primary CAS proof. |
| G | Same validated canonical request (reordered JSON keys, changed request_id) returns saved actual safe result, no mutation/audit duplicate. Recheck all current gates. |
| H | Changed input/selector/target/expected version yields conflict under same key where key identity unchanged; target changes its partition as specified, cannot masquerade as same-key replay. |
| I | Concurrent same-key absent-create NULL: one aggregate/result; loser committed replay or bounded retry. Winner rollback permits new claimant; no random-ID serialization shortcut. TENANT/GLOBAL_OWNER/actor/child/version partitions distinct. Empty actual target invalid. |
| J | Mandatory audit insertion fails: no aggregate/receipt success survives; S4 primary evidence. |
| K | Persisted child-safe result/receipt reflects exact winning mutation and audit same commit, not reconstructed response. |
| L | Commit acknowledgment lost: no asserted success; retry same key resolves recorded outcome without second execution. S1 fault test, no fake unknown→success. |
| M | Production context unavailable; client command/scope spoof rejected; unsupported SECRET_INTAKE/OP/bootstrap unavailable; saved receipt grants no capability. |
| N | Raw key/input/result/SQLx diagnostics absent from Debug/errors/logs. Privacy row deletes field → replay redacts it; revoked scope → general denial without leaking record existence. |
| O | Existing release→deployment→secret→TLS→RO startup authority denial unchanged; no implicit DDL. |
| P | Preserve290 ordinary/11 isolated names/160 executions and68+21+8+2 rows; old regressions/256–257 invariant; expensive full run only integrated source. |

Additional finite time controls: before604800s replay allowed only with current
checks; exact expiry denies; replay never extends expiry; retained-expired record
is not auto-reclaimed. Fixture clock controls must be explicit SQL setup, not
sleep7days or replace production authoritative time. Restore watermark unavailable
→ deny. Tampered digest/result/expiry/state/context binding → safe InvalidReceipt.

## Scope and next dependency

This completes S3's first connected task: normative review+concrete seam proposal,
not full idempotency implementation. Chief must fix common types/physical ownership
and commit obligations before source edits; no renewed auditor permission sought.
Suggested S3 result weights for later Chief adoption:10 review/seams,55 closed
implementation,25 actual scoped tests,10 integrated delivery. No implementation
credit claimed now. Overall DEV08 remains centrally uncredited0; S1/S2/S4/S5
progress/status unknown here. S3 ACTIVE, ready for common seam reconciliation.
No full Registry/dispatcher/installer/ConfigController/sessions/Telegram/DEV09.
achieved_level=NONE; production_ready=false.

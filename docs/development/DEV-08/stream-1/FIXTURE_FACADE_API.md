# S1 fixed isolated facade contract — initial source checkpoint

Only all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"). Existing feature, no Cargo edits. S1 owns unit_of_work/isolated.rs; external code has no UOW/SQL/authority constructor. Tables are approved public.dev08_fixture_* names. No reliance on earlier dev08_fixture.* projection. All normal execution uses actual S3 claim/revalidation, S2 create/CAS, S4 audit/result/completion. PendingOutput releases safe fields only after S1 confirmed commit+cleanup.

## Fixed nonsecret request

Re-export S3 FixtureScope::{TenantA,TenantB,GlobalOwnerA,GlobalOwnerB}, FixtureActor::{ActorA,ActorB}. S3 maps these to fixed synthetic identities, not supplied production actor/scope. FixtureOperation::{Create,Update}; request constructors `create(scope,actor,key:String,value:i64)` and `update(scope,actor,key:String,target:String,expected_version:String,value:i64)` return Result<FixtureTransactionRequest,TransactionError>. Create uses absent target/expected1; update uses exact positive expected version parsed by S3. Nonsecret payload is exactly signed i64 value; S3's canonical digest contains value_exact string, target, expected_version_exact string and contract_version1 using pinned JCS/SHA256. Physical record stores only resulting payload_sha256 per S2. Never arbitrary JSON/SQL/table/event/authorization bool. Constructor normalizes/validates with S3 CanonicalMutation before starting SQL. No Debug of request/key/target/payload.

`with_fault(self, FixtureFault)->Self` selects finite fixture behavior, never a production grant. Planned variants: None, RollbackAfterMutation, DropAfterMutation, DropClaim, DropObligationBeforeCommit, StatementErrorBeforeCommit, SwallowedStatementErrorBeforeCommit, WaitDuringQuery, CancelDuringQuery. Real audit refusal/deferred-constraint failure/COMMIT ACK-loss and close failure are externally induced by S5's constrained operator/PG proxy; the normal facade does not simulate their success/uncertainty. Deadline comes from supplied absolute Instant, no stage reset.

## Exact entry/results

```rust
pub async fn execute_fixture(connection: PostgresConnection,
    request: FixtureTransactionRequest, deadline: Instant)
    -> Result<FixtureTransactionResult,TransactionError>;
pub enum FixtureTransactionResult {
    Committed(FixtureCommittedOutcome), RolledBack, DroppedWithoutCommit,
}
impl FixtureCommittedOutcome {
    pub fn receipt_id(&self)->&str;
    pub fn aggregate_id(&self)->&str;
    pub fn aggregate_version(&self)->i64;
    pub fn is_replay(&self)->bool;
}
```

Only Committed has safe output fields. RolledBack follows actual checked rollback+close; DroppedWithoutCommit means socket ownership dropped, not acknowledged rollback or synchronous server cleanup. All errors withhold output, including CommitConfirmedCleanupFailed (durability remains Confirmed in typed status). Cancellation is not returned as a successful rollback or Connected enum. S5 observes actual durable state/backend cleanup independently.

Cross-completion needs two separately supplied owned connections, not an internally minted subsystem. Additional closed facade probe proposed: `probe_cross_completion(connection:PostgresConnection, other:PostgresConnection, request:FixtureTransactionRequest, deadline:Instant)->Result<FixtureTransactionResult,TransactionError>`; it prepares a genuine S4 completion on first UOW, passes it to second UOW's consuming commit, and rolls back first. Expected typed mismatch with no success; no caller completion factory. Chief may route this as a dedicated fixed test case. Both connections supplied through accepted DEV07 path.

## Actual peer checkpoint reconciliation

S4 b577d7f6 implements RequiredCompletion::pending_output(&mut UnitOfWork) and PendingOutput::confirmed_result(&CommitReceipt)->(receipt_id,aggregate_id,version). Facade will retain pending_output before commit and call confirmed_result after it. S3 025cce20 currently publishes types only, old ClaimObligation/register_claim and getters payload_sha256/record_id/version/mutation_receipt_id/audit_event_id, while approved S4 expects unified CompletionObligation and payload_digest/aggregate_id/aggregate_version/receipt_id/audit_id. S1 does not edit S3; exact compatibility request is to add read-only getter aliases and adopt approved obligation methods, retaining actual semantics. Actual claim/complete/revalidate implementations remain a dependency. S2 3762a4a1 record_version exists; actual cas.rs pending.

This early contract/code checkpoint is preparatory, not compiled/actual PG evidence. Real peer code must be composed before a pass. S5 can now implement requests and observer expectations without duplicating orchestration or selecting arbitrary SQL. S1 continues lifecycle/compile work personally; no full CI, new sessions or foreign edits.

## Final implemented composition update

Both execute_fixture and probe_cross_completion are now real source. The earlier pending-peer paragraph is historical: S2 44a0ba10, S3 8f743152 and S4 61e1691a resolve those spellings, and actual composed feature check has passed. No peer changes were authored by S1. Core request/getter/fault names above are implemented unchanged; fixture request/result/outcome Debug is redacted. Wrong-scope completion returns ScopeMismatch, dropped completion obligation returns CompletionRequired, explicit query cancellation/deadline returns DeadlineExceeded (no success output). SQL statement division-by-zero maps fixed StorageUnavailable; swallowed-server-error probe reaches commit preflight and cannot gain a receipt. Physical audit denial and deferred constraints are real external PG conditions, not fake fault flags.

Call probe_cross_completion with a new-key normal request and two separately owned accepted connections. It prepares genuine completion on first UOW, attempts commit on the second and explicitly rolls back first. Ordinary execute_fixture errors attempt bounded rollback and consuming close; post-COMMIT uncertain/cleanup failures are handled by consuming S1 commit without normal output. Cancellation after a completed result is not relabelled cancellation; S5 must synchronize actual injected faults/observer facts.

WaitDuringQuery executes actual SELECT pg_sleep(60) after a new replay claim, bounded by the original supplied deadline. CancelDuringQuery cancels the borrowed run future at min(original deadline,now+50ms); the StorageAwait guard destroys its connection even though UOW temporarily remains owned by facade. This earlier cutoff is explicit debug-fault behavior, not a renewed production stage budget. DropAfterMutation drops UOW rather than reporting rollback acknowledgment. RollbackAfterMutation returns RolledBack only after checked rollback and close. Existing replay accepts Fault::None only, freshly revalidates and commits its read transaction, without fabricated mutation/audit.

Default build cannot reach isolated module; there is no raw SQL callback, arbitrary schema/event/JSON or production actor/scope initializer in facade. Parent UOW is crate-private and production authority function remains unconditional denial. Closed nonsecret payload contract is now consistent with actual S3 canonical fixture implementation. Real PG/injected-ACK-loss/cleanup observations still belong to S5 qualification; compilation/unit checks do not replace them.

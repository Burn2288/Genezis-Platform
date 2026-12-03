# DEV-08 approved common API seams — Chief decision, 2026-12-03

Status: APPROVED_FOR_IMPLEMENTATION within the complete existing assignment. All five published normative proposals reviewed. No auditor type-name permission gate. This document resolves alternative names in proposals. No production authorization is invented. Rust visibility below is crate-internal storage; public isolated adapters exist only under all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"). Existing feature/release prohibition is reused, Cargo/lock/vendor unchanged.

## S1 sole transaction owner

Module unit_of_work.rs; optional owned subfile unit_of_work/isolated.rs. Owns PostgresConnection, READ COMMITTED manual transaction, absolute tokio::time::Instant deadline, private Arc identity, poison and completion obligations. No borrowed self-reference, unsafe erasure, second connection subsystem or public raw SQL handle. connection.rs need not change. No external I/O while SQL locks held. Every local SQL await and terminal cleanup uses the same absolute deadline.

Approved names: UnitOfWork, TransactionBinding, CompletionObligation, TransactionError, TransactionErrorKind, CommitStatus, CommitReceipt, RollbackReceipt. S1 proposal's error kinds are accepted plus InvalidRequest, PhysicalRepresentationUnavailable, ReplayDenied, RetentionExpired, InvalidReceipt, Busy, BindingMismatch if required. Error/Debug redacted; no driver source, request text, keys, SQL or values. Fixed internal SQLSTATE classification only. Production require_product_transaction_authority always returns AuthorityUnavailable/NotAttempted before DB access.

```rust
impl UnitOfWork {
    async fn begin_isolated(connection: PostgresConnection, deadline: Instant) -> Result<Self, TransactionError>;
    fn binding(&self) -> TransactionBinding;
    fn matches_binding(&self, binding: &TransactionBinding) -> bool;
    fn deadline(&self) -> Instant;
    fn fail(&mut self, reason: TransactionErrorKind);
    fn storage_connection(&mut self) -> Result<&mut sqlx::PgConnection, TransactionError>;
    fn register_obligation(&mut self) -> Result<CompletionObligation, TransactionError>;
    fn resolve_obligation(&mut self, obligation: CompletionObligation) -> Result<(), TransactionError>;
    async fn commit(self, completion: transaction_audit::RequiredCompletion) -> Result<CommitReceipt, TransactionError>;
    async fn rollback(self) -> Result<RollbackReceipt, TransactionError>;
}
```

S1 may add fixed safe constructors/classifier and binding accessors to these types needed by sibling storage, records their exact signatures immediately in stream-1/IMPLEMENTED_API.md. Obligation fields private, no Clone/serde; identity checked on resolution. Dropped claim/mutation leaves unresolved obligation, so swallowed logical errors cannot lead to commit. All conflicts/validation/storage errors poison current UoW. No savepoint escape. commit rejects poison, outstanding obligations, foreign completion or expired deadline, checks live transaction before COMMIT to avoid PG's aborted-transaction COMMIT→ROLLBACK false success. Only confirmed COMMIT yields receipt. Uncertain transport/timeout after transmission is NotConfirmed, never rollback or blind retry. Confirmed COMMIT followed by close failure preserves Confirmed knowledge with typed error. Drop/cancellation consumes/destroys socket ownership, not a fictional acknowledged rollback.

## S2 versions and fixed record writer

record_version.rs owns public logical RecordVersion backed by existing PositiveInteger without new cap; PgRecordVersion is checked positive bigint projection only. Logical value beyond bigint remains valid but this adapter returns PhysicalRepresentationUnavailable without SQL mutation. MAX−1→MAX works; matching MAX cannot increment; stale MAX is conflict after proving current state. No float/narrowing/silent clamp or changed D2 DDL.

cas.rs owns PendingMutation (reconciles proposed PendingRecordVersion), with private same-TX binding, semantic claim ID, actual aggregate ID, actual post-version, payload digest and mandatory-audit CompletionObligation. Exposes crate-only read-only getters and consuming obligation extraction for S4, no public success constructor/Clone. Fixed scope predicate comes from S3's closed claim context. No caller SQL identifiers or authority bool.

```rust
async fn create_probe_record(uow: &mut UnitOfWork, claim: &idempotency::ReplayClaim) -> Result<PendingMutation, TransactionError>;
async fn compare_and_swap_probe_record(uow: &mut UnitOfWork, claim: &idempotency::ReplayClaim) -> Result<PendingMutation, TransactionError>;
```

S3 claim supplies scope, target, exact expected version and validated payload_sha256; no second trusted context is manufactured. Create is absent-target mode only, actual record ID allocated by pg_catalog.gen_random_uuid() after semantic claim; no user-chosen fake row ID for absent create. Update uses exact existing target/expected version. Fixed parameterized INSERT/UPDATE on public.dev08_fixture_record; zero rows never success; same-scope locked classification differentiates conflict/missing/physical exhaustion without leaking actual values. S2 registers mandatory-audit obligation on mutation. All failures poison UoW. No independent commit/connection.

## S3 idempotency and fresh replay validation

SelectedReplayContext, CanonicalMutation, ReplayClaim, ReplayCandidate, ClaimOutcome, PendingResult, ReplayResult owned by S3. Context has no active production constructor; fixture constructor maps finite synthetic descriptors, never client-supplied product authority. Exact semantic tuple: tagged TENANT/GLOBAL_OWNER scope, actor, trusted selected child, contract version, canonical nullable target, key. Empty existing target invalid. Canonical request includes validated nonsecret input, target and exact expected version. Context/claim exposes crate-only immutable getters for S2/S4. Canonicalization uses existing pinned JCS/SHA implementation and precise accepted integer policy; do not silently round. Returned result is closed fixture schema, not arbitrary supplied JSON.

```rust
async fn claim(uow: &mut UnitOfWork, context: &SelectedReplayContext, request: &CanonicalMutation) -> Result<ClaimOutcome, TransactionError>;
// ClaimOutcome::Claimed(ReplayClaim), Existing(ReplayCandidate)
async fn complete(uow: &mut UnitOfWork, claim: ReplayClaim, audited: &transaction_audit::AuditedMutation) -> Result<PendingResult, TransactionError>;
async fn revalidate_replay(uow: &mut UnitOfWork, candidate: ReplayCandidate) -> Result<ReplayResult, TransactionError>;
```

Claim registers unresolved obligation and reserves semantic UNIQUE before aggregate creation; INSERT ON CONFLICT then lock/re-read at READ COMMITTED. No separately committed pending state; durable record COMMITTED only. complete verifies same TX/claim/audited receipt and persists exact closed result, then resolves claim obligation. Retention7days/604800s from actual DB-created time, no replay extension/reclaim of expired identity. Replay returns original receipt/version, freshly validates actual fixture authority/privacy/restore rows under same TX locks; revoked/deleted/unavailable scope denied/redacted. Receipt grants no authority. Cross-TX/key/result/digest mismatches poison. Production remains unavailable. No generic caller-provided authorization callbacks/trait implementation.

## S4 mandatory audit and completion

transaction_audit.rs owns AuditedMutation, RequiredCompletion. Closed same-TX typed result/receipt metadata; fields private, no Clone/serde/public-from-IDs constructor. S4 derives exact audit/event/receipt from actual PendingMutation and ReplayClaim and writes fixed SQL inside same UoW. Fixed synthetic safe metadata only, no generic user JSON/event name/OP variant. Product scope TENANT/GLOBAL_OWNER never becomes OP authority.

```rust
async fn record_required_audit(uow: &mut UnitOfWork, mutation: &cas::PendingMutation, claim: &idempotency::ReplayClaim) -> Result<AuditedMutation, TransactionError>;
fn bind_outcome(uow: &mut UnitOfWork, mutation: cas::PendingMutation, audited: AuditedMutation, result: idempotency::PendingResult) -> Result<RequiredCompletion, TransactionError>;
fn prepare_replay(uow: &mut UnitOfWork, replay: idempotency::ReplayResult) -> Result<RequiredCompletion, TransactionError>;
impl RequiredCompletion { fn binding(&self) -> &TransactionBinding; }
```

record_required_audit creates mutation_receipt, required audit and fixed declared domain event, with exact scope/actor/selected child/aggregate/post-version/semantic-claim references. AuditedMutation exposes a closed safe stored result for S3, not client JSON. bind_outcome consumes pending tokens, checks binding and stored receipt/result/audit identity and resolves S2 mandatory-audit obligation. Any audit/local-binding failure poisons whole UoW. prepare_replay is read-only validated existing-result branch, not fabricated mutation/audit. Both hold safe output until matching CommitReceipt. Full product proof/outbox/OP_CASE/ConfigController contracts remain outside scope; never claim fixture schema is product installer delivery.

## Single isolated facade and fixture schema

S1 alone owns feature-gated unit_of_work::isolated::execute_fixture(PostgresConnection, FixtureTransactionRequest, Instant) -> Result<FixtureTransactionResult,TransactionError>. It orchestrates S3 claim→S2 create/CAS→S4 required audit/receipt/event→S3complete→S4bind→S1commit→safe output. Replay uses fresh S3 validation→S4prepare_replay→confirmed read transaction commit→original safe output. No public raw SQL, handler closure, arbitrary table, bool permit, no success before receipt. Finite explicit fault enum is debug fixture behavior, never production authority. Request/context/test-case types can be owned by their source module and re-exported by facade; document exact implemented getters promptly for S5. Choose fixed synthetic identities/child descriptors and safe payload contract, not full Registry. Any signature adjustment within these semantics is coordinated through Chief, not guessed independently.

S5 owns exact schema.sql. Common physical tables agreed: public.dev08_fixture_record(scope_kind,scope_id,record_id,version,payload_sha256); public.dev08_fixture_idempotency_record (D2 idempotency fields and exact null-safe semantic UNIQUE/XOR/target constraints); public.dev08_fixture_mutation_receipt (D2 receipt fields); public.dev08_fixture_audit_event (D2 audit fields); public.dev08_fixture_event (fixed typed fixture event/ref); public.dev08_fixture_authority (finite synthetic descriptor/current visibility/revocation/privacy/restore facts, never product authority). S5 publishes columns/checks/FKs/indexes as a fixed consumed input, S1–S4 align SQL before integration. Discriminator/IDs/version/timestamps retain D2 meaning; fixture-only technical columns explicitly labelled. No product schema migration/phase0 change. SQLx storage handle visible only to crate storage, all external integration calls through fixed facade plus independent privileged S5 observer.

S5 concurrency uses real separate PG16.8 sessions, deterministic bounded barriers/locks; L loss-of-ack requires actual proxy/server fault and independent durable-state observer, no mock or assumed rollback. All result rows requirementID/normative/expected/actual/exit/evidence/exactsource. Preserve290 ordinary Counter,11 names/160 calls,68+21+8+2 rows and every old program byte; new wrapper invokes old qualification with truthful new source binding, no spoof source or weakening counts. Final full locked qualification only after integrated freeze; source/control/delivery separate, all consumed inputs pinned. Report-only carriers do not rerun product tests.

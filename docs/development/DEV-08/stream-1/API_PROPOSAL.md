# S1 proposed exact transaction seam — for Chief reconciliation

Base e235e7c64d75cbc8a2023b845ddb889b8168989c. Proposal only, not implemented or permission to edit another stream's files. Ownership: S1 unit_of_work.rs and module declarations; connection.rs additive edits only if a concrete need emerges. Preferred design needs no connection.rs edit, dependency/feature/vendor change or second connection system. Chief owns AGENTS.md and aggregate decisions. S2–S4 proposals must be reconciled before implementation.

## Visibility and ownership

All active UnitOfWork types and operations are crate-internal to postgres storage/coordinator. Export no raw connection or generic SQL executor to handlers or downstream crates. The trusted storage implementation may use private SQL access; that is implementation plumbing, not an authorization API. No installed-release observation, fixture boolean, arbitrary actor string or audit receipt grants production permission.

Store owned existing PostgresConnection and private transaction state, inherited absolute deadline, private Arc identity and poison status. No borrowed Transaction stored alongside connection, no unsafe lifetime erasure, no pool and no detached cleanup. State transition: owned connection → BEGIN acknowledged → ACTIVE → consumed COMMIT/ROLLBACK. On any nonterminal drop/cancellation, socket ownership is destroyed; PostgreSQL release is eventual. Manual fixed transaction control is chosen because SQLx0.8.3 cannot store a bare owned PgConnection in Transaction without a pool/self-reference (see normative review). Do not mix manual BEGIN with SQLx borrowed nested transactions/savepoints in these ports.

Proposed exact signatures below use std/tokio/sqlx already present. They are module-private or pub(super) within postgres, not public SDK signatures. RequiredCompletion is S4's opaque type proposed here; its final name is Chief's routine reconciliation decision.

```rust
use super::PostgresConnection;
use tokio::time::Instant;

pub(super) struct UnitOfWork { /* all fields private */ }
pub(super) struct TransactionBinding { /* private Arc identity, no Clone derive */ }
pub(super) struct CommitReceipt { /* private binding, no external authority */ }
pub(super) struct RollbackReceipt { /* private terminal marker */ }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CommitStatus { NotAttempted, Rejected, NotConfirmed, Confirmed }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransactionErrorKind {
    AuthorityUnavailable, InvalidState, ScopeMismatch, CompletionRequired,
    VersionConflict, IdempotencyConflict, RequiredAuditUnavailable,
    SerializationFailure, Deadlock, ConstraintViolation, PermissionDenied,
    DeadlineExceeded, StorageUnavailable, CommitNotConfirmed,
    CommitRejected, CommitConfirmedCleanupFailed,
}
pub struct TransactionError { /* private kind, status; no sqlx::Error/payload */ }
impl TransactionError {
    pub fn kind(&self) -> TransactionErrorKind;
    pub fn commit_status(&self) -> CommitStatus;
}

impl UnitOfWork {
    // No equivalent active production constructor until real authority exists.
    #[cfg(all(feature="dev07-isolated-harness", debug_assertions, target_os="linux"))]
    pub(super) async fn begin_isolated(
        connection: PostgresConnection,
        deadline: Instant,
    ) -> Result<Self, TransactionError>;

    pub(super) fn binding(&self) -> TransactionBinding;
    pub(super) fn matches_binding(&self, binding: &TransactionBinding) -> bool;
    pub(super) fn fail(&mut self, reason: TransactionErrorKind);

    // Trusted fixed storage implementations ONLY. No public raw SQL method.
    pub(super) fn storage_connection(
        &mut self,
    ) -> Result<&mut sqlx::PgConnection, TransactionError>;

    pub(super) async fn commit(
        self,
        completion: super::transaction_audit::RequiredCompletion,
    ) -> Result<CommitReceipt, TransactionError>;
    pub(super) async fn rollback(self) -> Result<RollbackReceipt, TransactionError>;
}

// A production-facing denial may be exposed without exposing an active context.
pub fn require_product_transaction_authority() -> Result<(), TransactionError>;
// Always Err(AuthorityUnavailable), CommitStatus::NotAttempted in DEV08.
```

Implement constant redacted Display/Debug for TransactionError; do not attach sqlx::Error as source or stringify database detail. Distinct fixed SQLSTATE classes (40001,40P01,23xxx,42501,57014) can map to closed kinds; unknown errors map StorageUnavailable. A serialization/deadlock error before commit does not automatically retry the admitted request. After COMMIT is sent, transport failure/cancellation/timeout is NotConfirmed regardless of tempting SQLSTATE heuristics. Definitive server rejection can be Rejected when actually established. Deadline before sending COMMIT is NotAttempted. CommitStatus is durability knowledge, not permission.

## Completion and S2/S3/S4 integration

S2 fixed CAS functions take &mut UnitOfWork, typed scope/aggregate identity and expected RecordVersion; they return typed pending version changes, never a public success receipt. S3 claim/replay functions take that same &mut UnitOfWork and exact tagged replay identity/canonical request. No separate database transaction or lock session. On business conflict they call fail before propagating their typed error; on SQL error they likewise poison the whole UOW. No partial success via savepoints. Scope authorization is not manufactured by this type; synthetic scope is fixture-only.

S4 owns the opaque RequiredCompletion: private fields, no public constructor, Clone, serde or from-bool/from-row-list. It is minted only after the actual required audit, mutation receipt and staged result writes have succeeded on that UOW. It retains that scope binding; a crate-internal read-only binding accessor lets S1 compare identity. Proposed exact bridge on S4:

```rust
impl RequiredCompletion {
    pub(super) fn binding(&self) -> &super::unit_of_work::TransactionBinding;
}
// S4's closed typed complete_* function returns RequiredCompletion after actual SQL.
// Typed mutation/result/audit inputs belong to S4's proposal; no arbitrary JSON audit.
```

S1 commit rejects wrong binding, poisoned UOW, missing completion or expired deadline. S4 does not pass caller-owned success back to the handler before a CommitReceipt exists. S4 coordinator may retain a pending typed result locally and release it only after matching confirmed commit. CommitReceipt cannot be fabricated from a SQL row or detached completion and is not actor/proof/OP authority. Committed replay can have a separate closed read-result path with current eligibility; do not force a new protected mutation/audit on replay unless its D2 port requires it.

Using a single S4 completion permits the narrow DEV08 fixture atomic set. It does not certify every future product audit/event/proof contract; those need their owner ports. If Chief prefers an S1-owned sealed completion bridge, keep the same unforgeable same-UOW check and have a single trusted coordinator mint it after real S4 writes. Never replace it with commit(bool) or a caller list of alleged audit IDs.

## Commit protocol and uncertainty

1. Consume context; verify same binding, active/unpoisoned state and deadline. Execute a fixed preflight query on the still-active transaction before COMMIT to reject PostgreSQL's failed-transaction state. Ports cannot run transaction-control SQL; arbitrary external caller SQL is absent. Any SQL error, logical conflict or mandatory audit failure poisons the context and prevents commit.
2. A plain Ok for COMMIT after a swallowed statement error is unsafe because PostgreSQL may have executed ROLLBACK instead. Add a real PG L probe that attempts this and verifies no CommitReceipt. Preflight plus poison invariant is required, not comments claiming SQLx protects it.
3. Mark commit-attempted before await. Await fixed COMMIT under the inherited deadline. Only acknowledged COMMIT on the valid transaction can become Confirmed. Deferred constraint rejection yields no receipt. IO loss/timeout after transmission is CommitNotConfirmed; do not say rolled back, replay blindly or issue a second mutation. Cancellation exposes no success value.
4. Consume/close connection using that SAME deadline. Only successful COMMIT plus checked close returns CommitReceipt. If COMMIT was acknowledged but close fails, return CommitConfirmedCleanupFailed with CommitStatus::Confirmed and withhold the normal result. This explicitly preserves durable knowledge rather than claiming rollback. Recovery must read the exact receipt with current eligibility; no automatic compensation or retry is added.
5. Rollback consumes UOW, executes and checks ROLLBACK then consuming close within that same deadline. A rollback receipt is emitted only after both succeed. Failed cleanup destroys ownership and returns fixed error; cancellation has no successful rollback receipt. On known precommit errors attempt bounded rollback and close; after ambiguous COMMIT do not assert rollback resolves durability.

Operational deadline is inherited from the coordinator, not reset per SQL/rollback/close; S5 can use a documented 30s fixture budget. Do not copy startup's 30s into a new universal D2 mutation expiry. Dropping UOW is a socket-release fallback, not an async rollback acknowledgement. No open transaction returned for reuse on any terminal path. No network/Telegram/custody calls inside transaction; bridge ports contain only local storage operations.

## Isolated external test surface

Existing feature dev07-isolated-harness is already nondefault and forbidden in nondebug builds by migration.rs; reuse it with explicit debug_assertions/Linux guards, without Cargo edits. S5's external integration test cannot call pub(super) UOW directly. S1 will expose a feature-gated isolated facade after common seam approval. Proposed form:

```rust
#[cfg(all(feature="dev07-isolated-harness", debug_assertions, target_os="linux"))]
pub mod isolated {
    // Closed request/result enums agreed with S2/S3/S4/S5. No raw SQL/connection getter.
    pub async fn execute_fixture(
        connection: super::super::PostgresConnection,
        request: FixtureTransactionRequest,
        deadline: tokio::time::Instant,
    ) -> Result<FixtureTransactionResult, super::TransactionError>;
}
```

Request/result enum variants are fixture composition seams to be fixed by Chief with S5 after S2–S4 typed inputs are known; no undefined generic production grant is used to unblock them. Fixed fixture operations cover create/CAS/replay/audit failure/explicit rollback, while S5's privileged observer provisions fixture tables and reads actual durable facts. Concurrent calls own different connections and use bounded barriers/real locks; no freeform SQL or arbitrary public UOW closure. Commit-loss testing must distinguish known failure from indeterminate acknowledgement, with separate observer state. This final facade enum definition is the concrete remaining seam dependency, not an auditor approval gate or reason to stop independent fixture planning.

## S1 implementation/evidence plan after Chief common seam

Own unit_of_work.rs with inline tests and module wiring; preserve accepted connection.rs unless a precise additive need is identified. No source edits in this delivery. Prepare real-PG B/C/L probes for valid commit, explicit rollback, dropped transaction, SQL error followed by commit attempt, deferred commit failure, deadline and connection loss. Verify typed receipt cannot be constructed externally and completion from a second UOW is rejected. S5 owns all integration test/fixture files and expensive integrated qualification; S1 does not edit them or rerun historic tests now.

Current deliverable is normative/API proposal only. No tests run, no implementation score, no authority or achieved-level claim. Chief can select/reconcile these signatures and proceed within existing DEV08 authorization without asking the auditor for type names. Main and frozen D2 remain unchanged; DEV09/merge/deployment remain outside scope.

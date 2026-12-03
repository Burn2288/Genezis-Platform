# S1 shared API checkpoint — implementation in progress

Chief authorized implementing the owned UnitOfWork and exact lifecycle in this existing S1 session. This checkpoint publishes actual unit_of_work.rs, not mock success stubs. It is not a composed build or completed integration claim. No connection.rs/Cargo/vendor/old input changed. Module export is Linux-gated. Production require_product_transaction_authority always returns AuthorityUnavailable.

## Exact shared types/methods now in source

All active types are pub(crate), fields private: UnitOfWork, TransactionBinding, ClaimObligation, MutationObligation, CommitReceipt, RollbackReceipt. Public error types remain closed/redacted TransactionError, TransactionErrorKind, CommitStatus from API_PROPOSAL. TransactionError::new(kind) is crate-private; kind()/commit_status() are read-only. No SQLx error text/source is retained.

- begin_isolated(PostgresConnection, Instant) -> Result<UnitOfWork, TransactionError>, existing dev07-isolated-harness + debug_assertions + Linux only; manual BEGIN READ COMMITTED then local pg_catalog search path.
- binding() -> TransactionBinding; matches_binding(&TransactionBinding) -> bool. TransactionBinding::matches(&Self) -> bool uses private Arc identity, not caller IDs. No Clone derive.
- fail(&mut self, TransactionErrorKind), deadline() -> Instant, storage_connection(&mut self) -> Result<&mut PgConnection,TransactionError>. Raw method is trusted storage plumbing only; all asynchronous SQL MUST use run, never an externally exposed SQL facade.
- async run<T,F>(&mut self,F) -> Result<T,TransactionError> where F: for<'a> FnOnce(&'a mut PgConnection) -> Pin<Box<dyn Future<Output=Result<T,sqlx::Error>> + Send + 'a>>. Owned captured SQL parameters recommended. Every SQL operation shares original deadline. SQL error poisons; timeout destroys connection. Cancellation guard also destroys connection if this borrowed run future is dropped while UOW survives; in-flight poison blocks commit.
- register_claim() -> Result<ClaimObligation,TransactionError>; S3 owns token in ClaimToken. resolve_claim(ClaimObligation) -> Result<(),TransactionError> called by S3 complete only after actual same-TX result persistence.
- register_mutation() -> Result<MutationObligation,TransactionError>; S2 owns token in PendingMutation, transfers to S4. resolve_mutation(MutationObligation) -> Result<(),TransactionError> called by S4 bind only after audit/receipt/event/result integrity checks. Tokens have no public constructor/Clone. Internal UOW outstanding sets survive token drop and block commit.
- require_complete() -> Result<(),TransactionError> rejects unresolved obligations and poisons; intended for final S4/coordinator integrity check.
- async commit(self, super::transaction_audit::RequiredCompletion) -> Result<CommitReceipt,TransactionError>. Requires S4 RequiredCompletion::binding(&self)->&TransactionBinding on mutation AND validated replay branches. Binding/poison/obligations checked before SQL. A preflight SELECT1 rejects an aborted transaction; no no-argument commit or bool escape. Cleanup shares original deadline.
- async rollback(self) -> Result<RollbackReceipt,TransactionError>. Bypasses business poison for checked ROLLBACK and consuming close; never returns reusable connection. CommitReceipt::matches_binding is crate-private; not production authority.

Visibility is the trusted postgres/coordinator implementation boundary. Rust cannot restrict pub(crate) method usage to arbitrary sibling file names; sole-editor/closed port ownership enforces that S3 resolves claims and S4 resolves mutations. No public client can obtain or instantiate tokens. Do not give tokens or SQL references to feature handlers.

## Required peer integration

S4: implement opaque RequiredCompletion with private same-TX binding and mutation/replay branches. prepare_replay accepts only S3 validated ReplayResult; do not fabricate mutation/audit for existing replay. Bind completion only after real integrity checks; resolve mutation obligation there. S3: register claim on new reservation, keep token even across intermediate values, resolve it only after complete's SQL. S2: register mutation obligation around fixed mutation, hand token to S4. Every port uses run with fixed parameterized SQL; every local error calls fail. No savepoint/transaction-control SQL or swallowed failure.

Compilation currently depends on S4 transaction_audit module/type (not yet implemented in this S1 branch); no dummy completion type is supplied. Names above are an actual shared API for immediate Chief integration. Facade/orchestration is the remaining S1 work; its new isolated.rs subfile is explicitly authorized by Chief. No full qualification or historic test repetition now. Current deadline protocol does not assert synchronous PostgreSQL cleanup; commit uncertainty never becomes rollback or success.

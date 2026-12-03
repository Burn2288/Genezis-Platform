# S1 exact implemented shared API (in progress)

Chief common seam 181f292c944a62e7e794e2e96db05ec6fa232e53 was read. It supersedes the first checkpoint's separate ClaimObligation/MutationObligation names: the source now uses the approved single sealed CompletionObligation with register_obligation()/resolve_obligation(). Each owner retains its own token (S3 claim; S2 mutation transferred to S4); same-scope identity and unique outstanding token number checked on consumption. Dropped tokens remain outstanding and block commit. No public obligation constructor/Clone/serde.

Exact actual S1 types: UnitOfWork, TransactionBinding, CompletionObligation, CommitReceipt, RollbackReceipt are pub(crate), private fields. Error/Kind/CommitStatus public and redacted. Added approved error kinds InvalidRequest, PhysicalRepresentationUnavailable, ReplayDenied, RetentionExpired, InvalidReceipt, Busy, BindingMismatch. TransactionError::new(TransactionErrorKind) -> Self is pub(crate); kind(), commit_status() public. TransactionBinding::matches(&Self)->bool is pub(crate). CommitReceipt::matches_binding(&TransactionBinding)->bool is pub(crate).

Exact UOW signatures are Chief API_SEAMS, with these implemented additions:

```rust
pub(crate) type StorageFuture<'a,T> = Pin<Box<dyn Future<Output=Result<T,sqlx::Error>> + Send + 'a>>;
impl UnitOfWork {
    pub(crate) async fn run<T,F>(&mut self, operation:F) -> Result<T,TransactionError>
    where F: for<'a> FnOnce(&'a mut sqlx::PgConnection) -> StorageFuture<'a,T>;
    pub(crate) fn require_complete(&mut self) -> Result<(),TransactionError>;
}
```

All peers use run for every async SQL, with owned captured parameters. storage_connection is trusted internal plumbing only, never an externally returned SQL handle. run uses the inherited deadline, poisons on errors, and a cancellation guard destroys its owned connection even if the caller retains UOW after dropping a borrowed SQL future. All logical conflicts/binding/validation failures also call fail; no savepoint or transaction-control SQL through peer ports. S4 completion remains required on mutation and validated existing-replay branches, with binding() returning &TransactionBinding. No dummy S4 completion or fake replay implementation supplied.

Module declarations for record_version/cas/idempotency/transaction_audit are now owned S1 wiring, ready for actual peer source integration. Missing peer files/types are an expected current compile dependency, not a successful build claim. Actual previous checkpoint cargo check exit101 E0433 (missing transaction_audit) is preserved. No production-active constructor, no connection.rs/Cargo/vendor changes. Facade/orchestration remains pending actual common S2/S3/S4 port types, not duplicated in S1. Five pure state/error unit checks prepared; runtime tests not claimed run until dependencies compile. rustfmt unavailable in current1.85 toolchain; no formatting success claimed.

## Actual-peer composition update

Actual S2 44a0ba10/S3 8f743152/S4 61e1691a were merged without editing their files into separate engineering check branch dev/dev-08-s1-check. The S1 feature facade compiles there; first five UOW tests passed. Final evidence records exact composed source, owner hashes and commands; no source subset or mock S4 type is used. Formatting is now performed using installed rustfmt1.85 component in task-owned /tmp toolchain. Earlier missing-module/rustfmt statements remain historical attempt records.

The facade exposes only execute_fixture, probe_cross_completion, closed selectors/request/fault/result/getters described in FIXTURE_FACADE_API.md. It returns S4 PendingOutput only through matching CommitReceipt after actual successful COMMIT plus close. Default/nondebug active entry remains unavailable. All own source edits are unit_of_work.rs, unit_of_work/isolated.rs and postgres/mod.rs; connection/Cargo/vendor/legacy files are unchanged.

# DEV-08 S5 API proposal and qualification contract

PROPOSED_FOR_CHIEF_SEAMS; these Rust names are a concrete proposal, not existing code or normative names assigned by the auditor. No source implementation changed. Chief may reconcile names with S1–S4; no further auditor naming/organizational gate is requested. Normative bindings are in NORMATIVE_REVIEW.md.

## Proposed closed storage seams

Module `genezis_runtime::postgres::transaction` (S1) owns `UnitOfWork<'c>`, `TransactionContext<'tx>`, `TransactionError`, and `CommitReceipt<T>`; context/receipt fields and all constructors are private. Raw SQL/connection is accessible only inside selected fixed storage implementations. The lifetime/visibility below is normative for the proposal; exact Rust borrow-checking is to be compiled by S1 before freeze.

```rust
// S1, crate-internal closed storage coordinator; not a handler-facing authority API.
pub(crate) async fn begin<'c>(
    connection: &'c mut PostgresConnection,
    admission: &VerifiedTransactionAdmission,
) -> Result<UnitOfWork<'c>, TransactionError>;
impl UnitOfWork<'_> {
    pub(crate) fn context(&mut self) -> TransactionContext<'_>;
    pub(crate) async fn commit<T>(self, staged: StagedOutcome<T>)
        -> Result<CommitReceipt<T>, TransactionError>;
    pub(crate) async fn rollback(self) -> Result<(), TransactionError>;
}
```

`VerifiedTransactionAdmission` is an opaque future owner-verified token, with no public from_scope/from_bool/JSON constructor. If prerequisites cannot produce it, production begin is inaccessible or returns AuthorityUnavailable. S1 does not implement full Identity/Registry/OP. `StagedOutcome<T>` is an opaque S4-integrity result that cannot be constructed by a caller from just T. All failure/drop paths roll back/close and consume poisoned context; commit error is TransactionError::CommitUnconfirmed, never CommitReceipt. No automatic retry of ambiguous commit. Cancellation/Drop cleanup must have an explicit documented connection disposal path.

S2 proposed module `genezis_runtime::postgres::record_version`, owning `RecordVersion`, `CasTarget`, `CasChange`, `CasReceipt`, `VersionError`:

```rust
pub(crate) async fn compare_and_swap(
    tx: &mut TransactionContext<'_>, target: &CasTarget,
    expected: &RecordVersion, change: &CasChange,
) -> Result<CasReceipt, TransactionError>;
```

Targets and changes are fixed typed owner variants, not caller table/column/SQL strings. Row scope is mandatory in predicate. `RecordVersion` preserves exact positive mathematical value (existing `genezis_contracts::PositiveInteger` is a comparison/parsing candidate, not an already implemented successor API). S2 must define exact checked successor and physical-column mapping; do not silently clamp/cast. Test >2^53 exactness and applicable physical bound with explicit unavailable/storage-range error, not a new global version maximum. A stale expected version yields VersionConflict without partial writes.

S3 proposed module `genezis_runtime::postgres::idempotency`, owning `SemanticKey`, `SemanticDigest`, `ReplayDecision`, `ReplayVisibility`:

```rust
pub(crate) async fn claim_or_replay(
    tx: &mut TransactionContext<'_>, key: &SemanticKey,
    digest: &SemanticDigest, current: &ReplayVisibility,
) -> Result<ReplayDecision, TransactionError>;
```

Key fields are the exact D2 tuple; trusted child/contract/scope/actor are owner-derived. Canonicalization/digest is checked before TX mutation; expected version/target are included. ReplayVisibility is opaque and checked against current authoritative rows inside TX before delivery. ReplayDecision distinguishes Claimed / AuthorizedReplay / Pending; no client-supplied authorization bool. Semantic unique key claim precedes absent-create, handles NULL target and rejects empty target. COMMITTED result, event/audit and aggregate commit together. Retention uses trusted server clock and7-day contract. Result is typed safe/redacted data, not raw request JSON.

S4 proposed module `genezis_runtime::postgres::required_audit`, owning `RequiredAudit`, `MutationReceipt`, `StagedOutcome<T>`:

```rust
pub(crate) async fn record_required_audit(
    tx: &mut TransactionContext<'_>, mutation: &MutationReceipt,
    audit: &RequiredAudit,
) -> Result<AuditReceipt, TransactionError>;
pub(crate) async fn stage_outcome<T: SafeStoredResult>(
    tx: &mut TransactionContext<'_>, mutation: MutationReceipt,
    audit: AuditReceipt, result: T,
) -> Result<StagedOutcome<T>, TransactionError>;
```

Receipt must bind the same scope/actor/command/target/version/transaction and required registered event; an audit from another transaction is rejected. S1/S4 must decide an opaque transaction identity/lifetime marker so staged outcomes cannot cross contexts. No public `SafeStoredResult` blanket impl for arbitrary user data. Mandatory-audit failure aborts all protected writes. Full product audit/ConfigController/proof consumption is outside scope; missing genuine authority stays denied.

## S1–S4 → S5 test boundary

Integration test `crates/runtime/tests/dev08_transaction_real.rs` cannot import pub(crate) APIs. Proposal: reuse existing debug-only `dev07-isolated-harness` gate (already forbidden in non-debug builds; no Cargo change by S5) for one public fixed facade under `genezis_runtime::postgres::transaction::isolated`:

```rust
pub async fn run_fixture(
    connection: &mut PostgresConnection,
    scenario: FixtureScenario,
) -> Result<FixtureOutcome, FixtureFailure>;
```

S1 owns facade and private orchestrator, invoking real S2/S3/S4 storage paths in one UoW. `FixtureScenario` is a closed enum of approved cases; no arbitrary SQL/DSN/role/table/scope minting API. Input setup is bounded fixed fixtures and synthetic server-context facts only; optional deterministic failure injection is an enum, debug-only. S5 supplies independent observations through operator SQL and checks actual receipts/versions/rows, never trusts FixtureOutcome alone. Production module exports neither facade nor token constructors. Compile-time negative checks must prove gate behavior and raw-context visibility. Chief must assign facade file ownership to S1; S5 only owns new integration test, DEV08 fixture/qualification/evidence and its new workflow.

## A–P exact candidate matrix

All requirements below are DEV08 engineering IDs, linked to frozen normative bindings in NORMATIVE_REVIEW. Every case is currently NOT_RUN. Fixtures are in `fixtures/S5_QUALIFICATION_DESIGN.json`; scenario labels are proposed, not frozen enum names.

| Group / ID | Scenario / expected real evidence | Normative binding |
| --- | --- | --- |
| A DEV08-A01 | Clean locked workspace build; no old input changes; non-debug isolated feature denied. | DEV08-EVIDENCE |
| B DEV08-B01 | One commit: exactly one aggregate change/version bump and linked event/audit/mutation/idempotency result; confirmed receipt only after commit. | DEV08-UOW/AUDIT |
| C DEV08-C01 | Explicit error and dropped/cancelled UoW leave all atomic-set tables unchanged; connection cleanup verified. | DEV08-UOW |
| D DEV08-D01 | Stale expected n after n+1: VersionConflict; no aggregate/receipt/audit/event delta for rejected attempt. | DEV08-VERSION |
| E DEV08-E01 | Two independent PG sessions/barrier, same n: one winner, one conflict or bounded declared retry; exactly one n+1. | DEV08-VERSION |
| F DEV08-F01 | Successful fresh retry reads n+1 then CAS n+2; combined intended updates preserved, failed attempts leave no partial writes. | DEV08-VERSION |
| G DEV08-G01 | Same semantic key/digest returns original receipt and version after later update; reauthorization checked; no duplicate writes. Expired/revoked replay denied. | DEV08-IDEM/REPLAY |
| H DEV08-H01 | Same key, changed payload/expected version/target digest: conflict, no second mutation. Distinct scope/actor/child/contract remain separate admitted namespaces. | DEV08-IDEM |
| I DEV08-I01 | Concurrent identical absent-create requests contend on exact semantic UNIQUE key including NULL target; one aggregate/result; loser replay or bounded pending; empty target rejected. | DEV08-IDEM |
| J DEV08-J01 | Actual PG audit write failure through fixed test fault: mutation/event/receipt/result roll back; no success. | DEV08-AUDIT |
| K DEV08-K01 | Join all outcome links by exact scope/actor/child/target/version and transaction; cross-transaction audit receipt rejected. | DEV08-UOW/AUDIT |
| L DEV08-L01 | PG transaction abort plus dropped commit acknowledgement via bounded isolated fault; no false CommitReceipt or safe-to-retry claim. Later authorized replay resolves state without blind rerun. | DEV08-UOW/IDEM |
| M DEV08-M01 | Public/private visibility checks, wrong scope/actor/OP/tenant and forged fixture-token attempts; production authority absent => denial. No arbitrary SQL facade. | DEV08-UOW/OP |
| N DEV08-N01 | Secret/payload canaries in input/PG error path absent from Debug/Display/stdout/stderr/raw delivery; privacy guard mutation fails closed. | DEV08-AUDIT/EVIDENCE |
| O DEV08-O01 | Accepted installed startup still PrerequisitesVerified/DatabaseAuthorityUnavailable, ready false and no published snapshot; cleanup preserved. | Task2 dependency |
| P DEV08-P01 | Exact old290 Counter/11 names/160 calls/68+21+8+2 rows; retained 256/257, real SqlFailed rollback and DEV01–06 regressions on final source. | DEV08-EVIDENCE |

E/I/L need a bounded deterministic barrier/fault contract from S1–S4 before execution. If commit-ack fault is impossible through selected seam, report precise unresolved criterion; do not label a definite rollback as ambiguous commit or mark L PASS from a mock.

## Qualification source/control/delivery contracts

Independent fixed fixtures use two synthetic tagged scopes, two actors, two trusted child/contract identities, one absent target and existing target, version1/2/3 and >2^53 exact tokens; no real user data. No production capability is represented by those literals. Fixed setup creates test-owned tables with exact constraints; it is not an accepted migration or installer. Owner APIs must operate on agreed fixed tables; avoid schema divergence between harness and implementation.

Source: exact Git SHA/tree + pinned full consumed program/fixture bytes, modes, blobs; frozen D2 exact hash. Control: separate immutable source-bound manifest, finite cases/outputs, expected regressions, tool/image identities and command policy. Native actual outputs bind case/source/tree/exit/UTC/duration and pass counters; collector independently checks DB snapshots/links and names/counts. Reject duplicates/missing/extra paths, wrong sources, forged PASS, changed counts, incomplete/truncated snapshots, replayed wrong-case evidence and residual resources.

Delivery: guarded complete raw files, hashes excluding self, cleanup/private-staging absence and resource inventory. Reporting carrier identifies Source/Control/Delivery and applicability. Repeating read-only collector does not repeat native qualification. Changes to implementation/fixtures invalidate applicability; report-only changes do not. New DEV08 output prefix/workflow must not overwrite DEV07 historical evidence/control/runner or weaken its expectations. Full necessary qualification occurs once after integration, not now.

Progress: local S5 weights fixed before completion: review/proposal20; fixtures/harness25; targeted integration35; final qualification/delivery20. This publication completes only first20% of S5. Overall DEV08 remains0% confirmed here until Chief accepts aggregate baseline/seams10. S1–S4 have no results confirmed here. achieved_level=NONE; production_ready=false. S5 continues independent preparation and consumes Chief seams when published; no renewed permission requested.

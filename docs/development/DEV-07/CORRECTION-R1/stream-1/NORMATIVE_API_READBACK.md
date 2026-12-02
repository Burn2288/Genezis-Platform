# S1 R1 readback — connection ownership, fencing and cleanup

DEV07-A2-01 only. Exact Chief bootstrap e7c086c7a54193a20e9d2d152ba66e11d67d02ef, historical product X7 47b4d2a5f5d2adaad8f8f586b62a15f5de82e567. This is a proposal/readback, **not** approved production implementation or an auditor verdict. Source inputs and hashes are in READBACK.json. Only own report paths changed.

## Normative scope and preserved boundaries

Frozen BUILD_RUN_CONFIG §§3/6 and OPERATIONAL_STORAGE require connection/TLS then compatible schema/migration state, no implicit DDL, actual atomic migration SQL/APPLIED metadata and deployment-scoped migration coordination. R1 corrects the accepted additive migration→physical catalog→ledger→startup composition, retaining exact eight phase0 checks and rejecting unknown/missing/drifted/future objects. An APPLIED row or a caller's object list is not a proof. The R1 matrix additionally requires real concurrency denial and read-only/cleanup facts (T08/T10).

Keep current release→deployment→one SecretPort resolution→TLS order. Current ConnectionParameters uses the reviewed env-free SQLx constructor, exact host/port/database selection, exclusive provisioned CA VerifyFull, disabled statement logging and closed credential/options/connection Debug. R1 requires no change to driver, TLS, dependencies/lock/vendor, module exports or credential interpretation. Neither a connection nor a physical observation attests signed DB descriptor authority.

Production `apply_next=AuthorityUnavailable` and `ProductionAdmission=DescriptorAuthorityUnavailable` remain unconditional. PrerequisitesVerified may describe an observed compatible state only; final DatabaseAuthorityUnavailable, no READY/listeners/snapshot publication remain. Old tests/counters and phase0.sql are untouched. Historical R1-T01 reproduction is S5's gated actual test on X7, not a new S1 run.

## Existing lifecycle facts relevant to the seam

`PostgresConnection` privately owns Option<PgConnection>, has no public raw connection getter/pool/Clone. `connection_mut` is crate-private. connect owns parameters across its30s timeout and discards driver diagnostic text; close consumes the wrapper and takes the PgConnection into an owned graceful close future. SQLx PgConnection close sends Terminate/shuts down its stream. Cancellation drops that owned future/socket. This does not assert that PostgreSQL observes peer loss instantaneously during a network fault.

SQLx Transaction Drop only starts/queues rollback for the next asynchronous connection operation. It is not a synchronous completed rollback, and rollback never releases a **session** advisory lock. Thus a borrowed transaction/connection returned to a caller or pool cannot be the cancellation cleanup design for a session fence. Existing S4 startup uses one overall30s deadline and consumes/closes its connection after ordinary outcome; the corrected ownership must preserve that budget, including cleanup, not reset a fresh30s at every stage.

## Concrete proposed minimal API

Physical paths stay within declared owners: S3 migration.rs, S2 inspection.rs, S4 startup.rs. No S1 production path additions proposed. Names below are a concrete shape for Chief/S2/S3/S4 agreement, not authority types:

```rust
// S3 migration.rs — all fields private, no public constructor/Clone/Debug data.
pub(crate) struct StartupObservationScope<'r> {
    // owns PostgresConnection, borrows exact VerifiedInstalledRelease,
    // keeps fixed migration key and private fence/transaction state
}
impl<'r> StartupObservationScope<'r> {
    pub(crate) async fn begin(
        connection: PostgresConnection,
        release: &'r VerifiedInstalledRelease,
        deadline: tokio::time::Instant,
    ) -> Result<Self, MigrationError>;
    // Short mutable borrow for S2/S3 physical queries only; never public.
    pub(crate) fn connection_mut(&mut self)
        -> Result<&mut sqlx::PgConnection, MigrationError>;
    pub(crate) fn release(&self) -> &'r VerifiedInstalledRelease;
    pub(crate) async fn finish(self) -> Result<(), MigrationError>;
}
// S2 observes within scope, no begin/commit on a separate session/snapshot.
pub(crate) async fn observe_phase0_catalog(
    scope: &mut StartupObservationScope<'_>, request: &InspectionRequest,
) -> Result<ObservedCatalog, InspectionError>;
// S3 private-construction prefix; no from_rows/from_names/public bool API.
pub(crate) async fn verify_applied_prefix(
    scope: &mut StartupObservationScope<'_>,
) -> Result<AppliedPrefix, MigrationError>;
// S2 compares observed phase0 + actual supported signed applied effects.
// Prefer consuming combined scope orchestration below so results cannot mix DBs.
pub(crate) async fn inspect_startup_database(
    connection: PostgresConnection, release: &VerifiedInstalledRelease,
    request: &InspectionRequest, deadline: tokio::time::Instant,
) -> Result<StartupObservation, MigrationError>;
```

S2 owns exact observation/result/error names; signature adaptations are expected at common seam approval. The essential outer signature **consumes** PostgresConnection. S4 calls one combined internal operation rather than composing standalone inspection and a later independent ledger transaction. S3's orchestration must ensure an AppliedPrefix can only be used with its same owned scope/database/release; do not allow passing a detached proof between arbitrary scope instances merely because both share the same Rust type/lifetime. Keeping prefix creation+catalog comparison private inside the consuming function is smaller and stronger than a transferable proof API. It can return bounded owned observation data only after successful cleanup, never a connection/Transaction/borrowed Row/stream or positive authority token.

An implementation can use short raw borrows plus explicit BEGIN/ROLLBACK on the owned wrapper to avoid a self-referential struct. A self-borrowing `Transaction<'_>` stored beside its owner is unnecessary and must not be implemented with unsafe lifetime extension. Owned raw PgConnection extraction is not needed; the existing crate-private accessor suffices. A public PostgresConnection accessor or new authority constructor is neither needed nor approved.

## Fence-before-snapshot requirements

1. Consume the established TLS connection before the first await that can acquire a fence. The future itself owns it even before scope construction completes.
2. Derive exactly the existing deployment/fixed-lane key; do not change executor exclusive xact lock/timeout30s. Acquire a conflicting **shared session** advisory fence before BEGIN/any retained data snapshot. Use bounded waiting or a try-lock loop under the existing deadline; no caller-selected arbitrary key/bool. Track one successful acquisition, not recursive uncounted locks.
3. Only after that fence succeeds start REPEATABLE READ READ ONLY and set fixed pg_catalog search path. Queries for catalog, phase0/identity/privilege and ledger/applied effects all use this same session+transaction. Acquiring a transaction-level lock via SELECT inside an already selected snapshot is not equivalent: the first lock statement may select the old snapshot before waiting for a writer.
4. Shared session fence conflicts with the normative writer's existing exclusive transaction advisory key for the entire assessment. This fences cooperating normative writers, not arbitrary superuser DDL. It does not create an atomic distributed/currentness guarantee after the scope closes.
5. If a writer owns the lock, timeout/refusal must not report PrerequisitesVerified. A writer that completes before the reader acquires the fence must be observed using a newly selected snapshot after the fence.

## Success, errors and cancellation

Normal success: complete read-only assessment; explicit ROLLBACK; explicit `pg_advisory_unlock_shared` exactly once with checked true result; consuming close; only then return positive observation. On query/schema/ledger failure, do not return a retained borrowed connection. Attempt the same bounded cleanup; if rollback/unlock fails or state is ambiguous, destroy the owned connection. Never reuse the session as though cleanup succeeded. Cancellation at any await—including acquisition, BEGIN, catalog reads, rollback/unlock or close—drops the complete owned connection so no application session with a fence can escape. No custom Drop that spawns an unbounded cleanup task or blocks a runtime thread is necessary.

SQLx rollback Drop queuing is at most fallback; it cannot justify a claim of completed session unlock. Disconnection causes PostgreSQL transaction rollback/session-lock release when the server observes it, not synchronously at Rust Drop. T08/T10 should use actual backend/pg_locks observations with bounded eventual cleanup and preserve failures; no assumption of immediate release under partition. Startup must not report positive prerequisites merely because assessment passed if required cleanup errored. Keep final unavailability reason and safe fixed errors; never include raw SQLx errors, DSN, credentials or release/deployment values.

## Review/acceptance checklist for the later exact diff

- TLS/credential and connection implementation bytes unchanged, no second secret read.
- Same fixed deployment/lane lock, fence acquired before snapshot; no lock SQL after stale snapshot selection passed off as equivalent.
- Single consistent physical+ledger view and exact same release; sealed applied-prefix cannot be transplanted or caller-constructed.
- Unknown/missing/drifted/future objects denied; phase0/profile/deployment/checksum/restored-state checks retained.
- Ordinary success/error/timeout and dropped future do not leak a borrowed session, transaction or recursive fence; cleanup checked before positive result.
- Existing production authority refusals, timeout budget and source allowlist preserved.
- S5 actual R1-T01/02/08/10 required; no mock or source review substitutes for those executions.

## Status / reporting

Published readback is S1's first completed artifact; implemented-diff cross-review remains pending exact owner source and Chief gates. No R1-T01/fullCI run by S1. Proposed S1 accounting for this report task:30% published normative/readback,50% exact implemented-diff cross-review,20% final evidence/cleanup assessment. This accounting is a proposal for Chief, not a global weighted completion claim. Overall R1 floor remains0% until Chief accepts the common baseline/seam result; historical DEV07 engineering100 is not reused. S2/S3/S4/S5 percentages remain unassessed here; five-stream summary belongs Chief.

S1 authored original connection/TLS/dependency implementation, disclosed as overlap. This is engineering cross-review of other owners' transaction/startup seam, not independent audit1/2. Await exact common-seam approval, historical reproduction acceptance and implemented diff; no production edit authorized in this stream.

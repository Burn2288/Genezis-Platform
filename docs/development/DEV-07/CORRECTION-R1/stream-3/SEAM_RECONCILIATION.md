# S3 agreement with Chief seam reconciliation

Status: AGREED_DESIGN_ONLY; production gate remains CLOSED pending Chief acceptance
of actual S5 R1-T01 and explicit implementation approval. This supersedes the
single combined S2-call proposal and missing deadline in S3 API_READBACK.md.
Inputs reviewed: S1 40c93181d7369cef1d48d1e4660f22debd94db5c,
S2 adad0dfc68387f7ee1ffbf7867bf291126d75546,
S3 bec398b9f7c2aa767bd7696412f6e2a33d63b5f9 and Chief's reconciliation directive.
No substantive objection; no production changes or new physical paths needed.

## Exact S3 types/signatures

All below live only in S3-owned crates/runtime/src/postgres/migration.rs,
crate-internal/Linux as existing VerifiedInstalledRelease. All fields private.
`Result<T>` below is existing alias to Result<T, MigrationError>.

```rust
pub(crate) struct ObservationBinding { /* private Arc<()> identity */ }
pub(crate) struct SchemaObservation<'release> {
    // owned PostgresConnection, exact &'release VerifiedInstalledRelease,
    // private ObservationBinding, deadline, TX/fence state,
    // Option<VerifiedAppliedPrefix<'release>>
}
pub(crate) struct VerifiedAppliedPrefix<'release> {
    // same release reference, SchemaInspection, Vec<AppliedTableEffect>
}
impl<'release> SchemaObservation<'release> {
    pub(crate) async fn begin(
        connection: PostgresConnection,
        release: &'release VerifiedInstalledRelease,
        deadline: tokio::time::Instant,
    ) -> Result<Self>;
    pub(crate) fn connection_mut(&mut self) -> Result<&mut sqlx::PgConnection>;
    pub(crate) fn binding(&self) -> ObservationBinding;
    pub(crate) fn matches_binding(&self, binding: &ObservationBinding) -> bool;
    pub(crate) async fn verify_applied_prefix(&mut self) -> Result<()>;
    pub(crate) fn applied_prefix(&self)
        -> Result<&VerifiedAppliedPrefix<'release>>;
    pub(crate) async fn close(self) -> Result<()>;
}
```

Binding construction is private to S3; binding() copies only the same private Arc
identity, matches_binding uses Arc::ptr_eq. No caller-selected identity, serialized
hash, global counter, raw DB pointer or authority. S2 can retain the opaque returned
binding; it cannot create one. Scope ownership ties that identity to exactly one
connection/transaction/release; it is never reused. No public Clone/Deserialize or
raw Debug for proof, scope or binding. Effects/getters and enum remain EXACT S3
API_READBACK.md names: AppliedTableEffect, AppliedColumnEffect,
AppliedColumnType::{BigInt,Integer,Text,Boolean}; schema/name/columns and
name/column_type/not_null/primary_key. Effective PK nullability included.

Prefix constructor stays private; no owned prefix escapes, no separate prefix
argument is accepted by S2. verify_applied_prefix clears any retained proof before
attempting actual checks and fills it only after all checks and supported effect
interpretation pass. Failed/repeated verification cannot expose a previous proof.
No release getter or caller-supplied release is needed for verification.

## Accepted S2 and S4 seams

S2 alone edits inspection.rs and its tests:

```rust
pub(crate) async fn observe_in_scope(
    scope: &mut SchemaObservation<'_>, request: &InspectionRequest,
) -> Result<CatalogObservation, InspectionError>;
pub(crate) fn validate_applied_catalog(
    scope: &SchemaObservation<'_>, observation: CatalogObservation,
) -> Result<DatabaseInspection, InspectionError>;
```

CatalogObservation has private binding/full collected facts, with phase0_exact()
and is_blank(). It is not a final positive decision. Validation consumes it,
checks matches_binding, then obtains retained proof through scope.applied_prefix().
No SQL or detached prefix acceptance during validation. Request deployment/checksum
must agree with the same real lineage; request is not a proof. Physical S2 catalog
facts include every relevant object and actual privileges; deferred completeness
is distinct from actual unverified privilege coverage. Never clear foreign issues.

S4 alone changes existing startup.rs path: begin → observe → preserve original
blank/invalid-phase0 denial without querying an invalid ledger → verify prefix →
validate catalog → existing identity/privilege/state/compatibility checks → close →
only then PrerequisitesVerified/DatabaseAuthorityUnavailable. On failure attempt
bounded close without promoting progress. No parallel startup or new authority.

## Exact fixed error mapping (no new enum variants)

- Shared try-fence false: MigrationError::InProgress.
- Observation deadline expiry, unavailable/closed connection, query failure,
  rollback/unlock/close failure or unlock false: MigrationError::StorageUnavailable.
  Existing LockTimeout remains the executor's real30s lock error, not a new
  observation budget classification.
- applied_prefix before successful verification: MigrationError::InvalidLedger.
- Actual ledger errors preserve their existing variants, including stale/progress,
  checksum/history/sequence/timestamp and IncompatibleSchema; unsupported parsed
  effects use UnsupportedSql, transaction control uses TransactionControl and
  nontransactional flags use NonTransactional.
- S2 scope/facts binding mismatch or missing retained proof: existing
  InspectionError::InvalidRequest. S2 IO/timeout/limit mapping retains existing
  ConnectionClosed/QueryFailed/Timeout/ObservationLimit as appropriate. Structural
  mismatch remains existing DatabaseInspection state/issues, not an IO success
  marker or a new authority type.
- S4 maps StorageUnavailable to DatabaseUnavailable, InProgress/StaleNeedsInspection
  to MigrationInProgress, IncompatibleSchema to SchemaIncompatible and other
  migration errors to MigrationInvalid, preserving old startup categories.

## Ordering, cleanup and preserved behavior

Try shared SESSION fence on existing deployment/fixed migration lane before BEGIN;
then one REPEATABLE READ READ ONLY transaction for catalog/identity/privileges and
ledger. No stale snapshot selected before a waiting lock. No waiting loop or new
30s budget: supplied original startup deadline covers operations AND cleanup.
Normal completion and errors attempt ROLLBACK, checked unlock, consuming close;
rollback/unlock failure still closes. Cancellation drops the owned connection even
before begin finishes; no pooled/borrowed session escapes. Server release occurs
when disconnect is observed, not synchronously at Rust Drop. No spawned cleanup.
No positive prerequisites after cleanup failure or timeout. S1 review and real S5
concurrency/cleanup evidence remain required.

Exact existing standalone APIs, phase0 checks, parser EXECUTION acceptance,
executor key/exclusive xact lock/30s/atomic SQL+APPLIED/per-step rollback/signed suffix
and production denial remain unchanged. Structural observation may fail closed on
unsupported/nonrepresentable effects without expanding or weakening executor SQL.
Full inventory supplies applied history; current plan suffix supplies permission
only. No SQL is executed to derive expected schema. No new dependencies/exports.

Done: published exact agreement and errors. Current: gate. Remaining: gated
implementation, targeted tests, frozen full qualification and delivery. R1 overall
confirmed floor0%, delta0pp; S1/S2/S3/S4/S5 confirmed floors0/0/0/0/0 (other chats'
current work unassessed). Historical engineering100 separate. Audit1/audit2 remain
CORRECTIONS_REQUIRED; achieved_level=NONE; production_ready=false; DEV08 prohibited.

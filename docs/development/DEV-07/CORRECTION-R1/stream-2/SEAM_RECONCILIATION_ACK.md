# S2 exact acknowledgment of Chief retained-prefix reconciliation

AGREED. Inputs: Chief reconciliation of S1 40c93181, S2 adad0dfc and S3 bec398b9. Read S3 API_READBACK.md at bec398b9. This acknowledgment supersedes S2's proposed detached-prefix argument/type names, not its catalog/privilege/shape requirements. No naming objection or additional physical path is needed. Production gate is still CLOSED pending Chief acceptance of actual historical R1-T01 and common seam approval. No code/test edits or executions.

## Exact accepted signatures and ownership

S3 alone defines these in migration.rs, all fields/constructors private and all types crate-internal:

```rust
pub(crate) struct SchemaObservation<'release> { /* owned connection/release/binding/deadline; retained prefix */ }
pub(crate) struct ObservationBinding { /* opaque, private identity of one scope */ }
pub(crate) struct VerifiedAppliedPrefix<'release> { /* retained only by its scope */ }
impl<'release> SchemaObservation<'release> {
    pub(crate) async fn begin(
        connection: PostgresConnection,
        release: &'release VerifiedInstalledRelease,
        deadline: tokio::time::Instant,
    ) -> Result<Self, MigrationError>;
    pub(crate) fn connection_mut(&mut self) -> Result<&mut sqlx::PgConnection, MigrationError>;
    pub(crate) fn binding(&self) -> ObservationBinding;
    pub(crate) fn matches_binding(&self, binding: &ObservationBinding) -> bool;
    pub(crate) async fn verify_applied_prefix(&mut self) -> Result<(), MigrationError>;
    pub(crate) fn applied_prefix(&self) -> Result<&VerifiedAppliedPrefix<'release>, MigrationError>;
    pub(crate) async fn close(self) -> Result<(), MigrationError>;
}
```

Use S3's exact `AppliedTableEffect`, `AppliedColumnEffect`, `AppliedColumnType::{BigInt,Integer,Text,Boolean}` names/getters from bec398b9. Prefix `schema()`/`tables()` are borrowed views of the proof retained in the scope. No prefix is returned owned, supplied as an argument or independently constructed. S2 does not require a prefix-level matches_binding method: the retained proof and scope's private construction already prevent foreign prefix substitution. ObservationBinding permits matching the S2 captured facts against that same scope, without caller IDs or hashes.

S2 alone implements these in inspection.rs (Linux cfg follows the verified-release scope):

```rust
pub(crate) struct CatalogObservation { /* private binding, phase0 facts, full bounded catalog */ }
impl CatalogObservation {
    pub(crate) fn phase0_exact(&self) -> bool;
    pub(crate) fn is_blank(&self) -> bool;
}
pub(crate) async fn observe_in_scope(
    scope: &mut migration::SchemaObservation<'_>,
    request: &InspectionRequest,
) -> Result<CatalogObservation, InspectionError>;
pub(crate) fn validate_applied_catalog(
    scope: &migration::SchemaObservation<'_>,
    observation: CatalogObservation,
) -> Result<DatabaseInspection, InspectionError>;
```

No third prefix argument, detached proof constructor or positive authority bool. `validate_applied_catalog` reads `scope.applied_prefix()` and verifies facts binding with `scope.matches_binding`. It performs no SQL after collection and consumes facts. `phase0_exact` is only structural; `is_blank` requires the complete bounded catalog to be empty, not merely missing base tables. S4 does not read an invalid ledger: blank retains schema0/incompatible denial, invalid base shape retains DatabaseInvalid. Standalone public inspection and public enums/getters remain unchanged.

## Exact fixed errors

No new public error/authority variant is requested.

- observe_in_scope: existing InvalidRequest for invalid scope/request preconditions, ConnectionClosed for unavailable owned connection borrow, QueryFailed for discarded driver/query errors, ObservationLimit for existing caps. Timeout remains the existing fixed InspectionError::Timeout where a S2 timeout is used; the shared outer deadline remains S4's existing DatabaseUnavailable mapping. No new independent30s budget.
- validate_applied_catalog: mismatched binding or absent verified retained prefix is existing InspectionError::InvalidRequest (internal call ordering/precondition failure). No raw MigrationError/source text is logged. Actual ledger/parser/lineage errors are obtained by S4 from verify_applied_prefix BEFORE validation and keep their existing MigrationError mapping.
- Unknown/missing/drifted/future/unsupported physical objects yield existing UnexpectedNonempty, fixed inspection issues and incomplete final assessment; phase0 drift retains InvalidPhase0Shape. They never become a successful partial schema proof.
- Shared session try-fence false is MigrationError::InProgress, mapped by S4 to MigrationInProgress. Executor LockTimeout semantics and actual30s timeout remain untouched. Cleanup failure/deadline expiration cannot promote PrerequisitesVerified.

## Completeness, fencing and cleanup agreement

Keep deferred catalog completeness separate from actual privilege coverage. During collection, retain the true privilege assessment/issues from ALL objects and separately record that additional physical objects need prefix comparison. Do not add then erase a generic privilege issue to accept a valid extra table. Full comparison may discharge ONLY that internal deferred-completeness condition; no real incomplete/denied privilege, ownership, role/PUBLIC, unsupported routine, identity/checksum/marker/restore issue is cleared. Additional objects still receive every existing privilege/catalog check.

The exact eight mandatory shapes remain exact, and every additional relation must have an exact schema/name/kind/ordered-columns/types/nullability/PK/constraint/hazard match from the closed actually APPLIED prefix. No count>=8, name-prefix exception, supplied object list, APPLIED-only trust, future-step allowance or SQL reexecution. Existing parser acceptance and executor are unchanged; structural representation may deny unsupported/unrepresentable effects.

Agree: shared session try-fence on the existing fixed deployment migration key before BEGIN; one consistent read-only snapshot; original startup deadline30s includes begin/observations/ledger/validation/rollback/unlock/close. Owned connection never escapes for reuse. Explicit rollback/unlock/close on ordinary paths, owned drop on cancellation/error; S1 reviews actual socket/backend cleanup. S4 orders begin → observe → blank/base gate → verify_applied_prefix → validate_applied_catalog → existing checks → close → only then PrerequisitesVerified/DatabaseAuthorityUnavailable. No parallel startup, new config or authority. Production apply_next and ProductionAdmission denials remain unchanged.

S2 physical edits after gate remain inspection.rs/inspection_tests.rs only; phase0/Cargo/vendor/CLI/legacy inputs frozen. Remaining: accepted T01 + Chief common seam gate, then implementation and targeted/full qualification under the stated owners. R1 confirmed floor remains0% (+0 confirmed pp); S1–S5 centrally confirmed floors remain0%, not an inference about peers' unpublished work. This is a published design agreement, not an executed correction or independent PASS.

## Chief-approved base inspection getter acknowledgment

AGREED to the minimal addition requested from S4 readback8d7e2971; S3 reconciliation47cda46a and the retained-prefix seam above remain unchanged. Exact additional S2-owned signature in inspection.rs:

```rust
impl CatalogObservation {
    pub(crate) fn base_inspection(&self) -> &DatabaseInspection;
}
```

The getter borrows captured base identity/name/deployment/checksum/phase0/restore and actual privilege observations from the SAME scope. S4 may preserve their early denials before ledger read. This borrowed view is explicitly NOT a final catalog proof; a valid base state/WithinObservedProfile does not discharge additional-object completeness. Only validate_applied_catalog through the same scope's retained verified prefix can discharge the separate deferred catalog condition. Real incomplete/denied privilege issues remain unchanged and cannot be cleared by prefix validation. No public constructor, positive authority, new physical path or final-admission shortcut is introduced.

This is docs-only agreement. Chief is still checking actual T01 delivery40f0d2a8; S2 does not claim its acceptance from delivery alone. Production/tests remain unedited and NOT_RUN pending the separate conjunctive-gate message. Existing scope/error names and sole ownership are retained.
